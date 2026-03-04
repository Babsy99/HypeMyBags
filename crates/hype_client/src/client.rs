//! Hyperliquid read-only client with exponential-backoff retry.

use std::time::Duration;

use rust_decimal::Decimal;
use rust_decimal::prelude::*;
use serde_json::json;
use tracing::{instrument, warn};

use crate::account::ClearinghouseState;
use crate::types::{
    AssetCtx, BinanceTicker, BtcSnapshot, ClientError, L2BookResponse,
    MetaAndAssetCtxsResponse,
};

// ─── Constants ────────────────────────────────────────────────────────────────

const HL_BASE: &str     = "https://api.hyperliquid.xyz";
const BINANCE_BASE: &str = "https://api.binance.com";

const MAX_RETRIES: u32      = 3;
const BASE_BACKOFF_MS: u64  = 500;
const REQUEST_TIMEOUT_SECS: u64 = 10;

// ─── Client ───────────────────────────────────────────────────────────────────

/// Read-only Hyperliquid market data client.
#[derive(Debug, Clone)]
pub struct HypeClient {
    http: reqwest::Client,
}

impl HypeClient {
    pub fn new() -> Result<Self, ClientError> {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(REQUEST_TIMEOUT_SECS))
            .user_agent("HypeMyBags/0.1")
            .build()
            .map_err(ClientError::Http)?;
        Ok(Self { http })
    }

    // ── Public API ────────────────────────────────────────────────────────────

    /// Fetch a live BTC-PERP snapshot (mark, oracle, funding, bid/ask, Binance).
    #[instrument(skip(self), name = "btc_snapshot")]
    pub async fn btc_snapshot(&self) -> Result<BtcSnapshot, ClientError> {
        // Run HL calls in parallel; Binance is best-effort
        let (meta_res, l2_res) = tokio::join!(
            self.meta_and_asset_ctxs(),
            self.l2_book("BTC"),
        );

        let meta = meta_res?;
        let l2   = l2_res?;

        // BTC is always asset index 0 on Hyperliquid mainnet.
        // Verify at startup if this assumption changes.
        let ctx: &AssetCtx = meta.1.first()
            .ok_or_else(|| ClientError::Shape("assetCtxs is empty".into()))?;

        let mark_px   = parse_decimal(&ctx.mark_px,   "markPx")?;
        let oracle_px = parse_decimal(&ctx.oracle_px, "oraclePx")?;
        let funding   = parse_decimal(&ctx.funding,   "funding")?;

        // Best bid/ask from L2 book
        let best_bid = l2.levels.first()
            .and_then(|bids| bids.first())
            .map(|l| parse_decimal(&l.px, "best_bid"))
            .transpose()?
            .unwrap_or(mark_px);
        let best_ask = l2.levels.get(1)
            .and_then(|asks| asks.first())
            .map(|l| parse_decimal(&l.px, "best_ask"))
            .transpose()?
            .unwrap_or(mark_px);

        let spread = (best_ask - best_bid).normalize();

        // Binance spot (best-effort; failure doesn't fail the whole snapshot)
        let binance_result = self.binance_btc_price().await;
        if let Err(ref e) = binance_result {
            warn!("Binance fetch failed (non-fatal): {e}");
        }
        let binance_spot_px = binance_result.ok();

        let hundred = Decimal::from(100u32);
        let hl_binance_dislocation_pct = binance_spot_px.map(|bp| {
            ((mark_px - bp) / bp * hundred).round_dp(4).normalize()
        });

        let fetched_at = chrono_now_utc();

        Ok(BtcSnapshot {
            mark_px,
            oracle_px,
            funding_rate: funding,
            best_bid,
            best_ask,
            spread,
            binance_spot_px,
            hl_binance_dislocation_pct,
            fetched_at,
        })
    }

    /// Fetch the full clearing-house state for an address (positions + margin).
    #[instrument(skip(self), name = "clearinghouse_state")]
    pub async fn clearinghouse_state(
        &self,
        address: &str,
    ) -> Result<ClearinghouseState, ClientError> {
        let body = json!({ "type": "clearinghouseState", "user": address });
        let raw = self.post_info_with_retry(&body).await?;
        serde_json::from_value(raw)
            .map_err(|e| ClientError::Json(format!("clearinghouseState: {e}")))
    }

    // ── Internal helpers ──────────────────────────────────────────────────────

    async fn meta_and_asset_ctxs(&self) -> Result<MetaAndAssetCtxsResponse, ClientError> {
        let body = json!({ "type": "metaAndAssetCtxs" });
        let raw  = self.post_info_with_retry(&body).await?;
        serde_json::from_value(raw)
            .map_err(|e| ClientError::Json(format!("metaAndAssetCtxs: {e}")))
    }

    async fn l2_book(&self, coin: &str) -> Result<L2BookResponse, ClientError> {
        let body = json!({ "type": "l2Book", "coin": coin });
        let raw  = self.post_info_with_retry(&body).await?;
        serde_json::from_value(raw)
            .map_err(|e| ClientError::Json(format!("l2Book: {e}")))
    }

    async fn binance_btc_price(&self) -> Result<Decimal, ClientError> {
        let url = format!("{BINANCE_BASE}/api/v3/ticker/price?symbol=BTCUSDT");
        let resp: BinanceTicker = self.http.get(&url).send().await?.json().await?;
        parse_decimal(&resp.price, "binance_price")
    }

    /// POST to /info with exponential-backoff retry.
    pub(crate) async fn post_info_with_retry(
        &self,
        body: &serde_json::Value,
    ) -> Result<serde_json::Value, ClientError> {
        let url = format!("{HL_BASE}/info");
        let mut last_err = String::new();

        for attempt in 1..=MAX_RETRIES {
            match self.http.post(&url).json(body).send().await {
                Ok(resp) if resp.status().is_success() => {
                    return resp
                        .json::<serde_json::Value>()
                        .await
                        .map_err(|e| ClientError::Json(e.to_string()));
                }
                Ok(resp) => {
                    last_err = format!("HTTP {}", resp.status());
                    warn!("HL /info attempt {attempt}/{MAX_RETRIES} failed: {last_err}");
                }
                Err(e) => {
                    last_err = e.to_string();
                    warn!("HL /info attempt {attempt}/{MAX_RETRIES} error: {last_err}");
                }
            }

            if attempt < MAX_RETRIES {
                let delay = BASE_BACKOFF_MS * (1 << (attempt - 1));
                tokio::time::sleep(Duration::from_millis(delay)).await;
            }
        }

        Err(ClientError::Exhausted {
            attempts:   MAX_RETRIES,
            last_error: last_err,
        })
    }
}


// ─── Utilities ────────────────────────────────────────────────────────────────

fn parse_decimal(s: &str, field: &str) -> Result<Decimal, ClientError> {
    Decimal::from_str(s)
        .map_err(|e| ClientError::Shape(format!("field '{field}': cannot parse '{s}' as Decimal: {e}")))
}

/// Current UTC time in RFC-3339 format without pulling in `chrono`.
/// Uses std::time as fallback.
fn chrono_now_utc() -> String {
    // Use std::time::SystemTime for a lightweight timestamp.
    use std::time::{SystemTime, UNIX_EPOCH};
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    // Format as "YYYY-MM-DDTHH:MM:SSZ" from unix seconds
    let s  = secs;
    let ss = s % 60;
    let m  = s / 60;
    let mm = m % 60;
    let h  = m / 60;
    let hh = h % 24;
    let days = h / 24;
    // Days since epoch → date (Gregorian, simplified)
    let (y, mo, d) = days_to_ymd(days);
    format!("{y:04}-{mo:02}-{d:02}T{hh:02}:{mm:02}:{ss:02}Z")
}

/// Convert days-since-epoch to (year, month, day). Good enough for timestamps.
fn days_to_ymd(mut d: u64) -> (u64, u64, u64) {
    d += 719_468; // shift to proleptic Gregorian epoch (1 Jan 0000)
    let era = d / 146_097;
    let doe = d % 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y   = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp  = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let mo  = if mp < 10 { mp + 3 } else { mp - 9 };
    let yr  = if mo <= 2 { y + 1 } else { y };
    (yr, mo, day)
}
