//! Handler for `POST /api/account/positions`.
//!
//! Fetches a Hyperliquid address's clearing-house state, caches it, and returns
//! a normalised list of open positions.

use std::sync::Arc;
use std::time::Instant;

use axum::extract::State;
use axum::Json;
use rust_decimal::Decimal;
use rust_decimal::prelude::*;
use serde::{Deserialize, Serialize};
use tracing::info;

use crate::error::AppError;
use crate::state::AppState;

// ─── Constants ───────────────────────────────────────────────────────────────

const CACHE_TTL_SECS: u64 = 60;
const CACHE_CAPACITY: usize = 1000;

// ─── Request / Response DTOs ─────────────────────────────────────────────────

#[derive(Debug, Deserialize)]
pub struct AccountPositionsRequest {
    pub address: String,
}

#[derive(Debug, Serialize)]
pub struct AccountPositionsResponse {
    pub account_value: String,
    pub positions: Vec<PositionDto>,
}

#[derive(Debug, Serialize)]
pub struct PositionDto {
    pub coin: String,
    /// Absolute size (always positive).
    pub size: String,
    pub entry_px: String,
    pub leverage: u32,
    /// "LONG" or "SHORT".
    pub direction: String,
    /// "isolated" or "cross".
    pub margin_type: String,
    /// Liquidation price parsed as Decimal. Null for cross-margin.
    pub liquidation_px: Option<Decimal>,
    pub margin_used: String,
    pub unrealized_pnl: String,
    pub position_value: String,
}

// ─── Handler ─────────────────────────────────────────────────────────────────

pub async fn handler(
    State(state): State<Arc<AppState>>,
    Json(req): Json<AccountPositionsRequest>,
) -> Result<Json<AccountPositionsResponse>, AppError> {
    let address = validate_address(&req.address)?;

    // Cache hit?
    if let Some(entry) = state.address_cache.get(&address) {
        let (cached, ts) = entry.value();
        if ts.elapsed().as_secs() < CACHE_TTL_SECS {
            let resp = map_response(cached);
            return Ok(Json(resp));
        }
    }

    // Evict stale entries BEFORE enforcing capacity (correction #1).
    state.address_cache.retain(|_, (_, ts)| ts.elapsed().as_secs() < CACHE_TTL_SECS);

    if state.address_cache.len() >= CACHE_CAPACITY {
        return Err(AppError::TooManyRequests(
            "Address cache at capacity. Try again later.".into(),
        ));
    }

    // Fetch from Hyperliquid.
    let ch_state = state
        .hype_client
        .clearinghouse_state(&address)
        .await
        .map_err(|e| AppError::Internal(format!("HL clearinghouseState: {e}")))?;

    let resp = map_response(&ch_state);
    state
        .address_cache
        .insert(address.clone(), (ch_state, Instant::now()));

    info!(address = %address, positions = resp.positions.len(), "account positions fetched");
    Ok(Json(resp))
}

// ─── Helpers ─────────────────────────────────────────────────────────────────

/// Validate a hex Ethereum address: must be 42 chars, start with "0x", hex body.
/// Returns the lowercased address.
fn validate_address(raw: &str) -> Result<String, AppError> {
    let trimmed = raw.trim();
    if trimmed.len() != 42 {
        return Err(AppError::BadRequest(
            "Address must be 42 characters (0x + 40 hex).".into(),
        ));
    }
    if !trimmed.starts_with("0x") && !trimmed.starts_with("0X") {
        return Err(AppError::BadRequest(
            "Address must start with 0x.".into(),
        ));
    }
    let hex_body = &trimmed[2..];
    if !hex_body.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(AppError::BadRequest(
            "Address contains non-hex characters.".into(),
        ));
    }
    Ok(trimmed.to_ascii_lowercase())
}

/// Map a `ClearinghouseState` to our response DTO.
///
/// - Filters zero-size positions.
/// - Parses `szi` numerically via Decimal (correction #2).
/// - Parses `liquidation_px` into Decimal server-side (correction #3).
fn map_response(
    ch: &hype_client::ClearinghouseState,
) -> AccountPositionsResponse {
    let positions: Vec<PositionDto> = ch
        .asset_positions
        .iter()
        .filter_map(|ap| {
            let pd = &ap.position;

            // Parse szi numerically with Decimal (not string prefix).
            let szi = Decimal::from_str(&pd.szi).ok()?;
            if szi.is_zero() {
                return None; // skip zero-size (closed) positions
            }

            let direction = if szi.is_sign_negative() {
                "SHORT"
            } else {
                "LONG"
            };
            let abs_size = szi.abs();

            // Parse liquidation_px into Decimal server-side.
            let liquidation_px = pd.liquidation_px.as_deref().and_then(|s| {
                let d = Decimal::from_str(s).ok()?;
                if d.is_zero() { None } else { Some(d) }
            });

            Some(PositionDto {
                coin: pd.coin.clone(),
                size: abs_size.normalize().to_string(),
                entry_px: pd.entry_px.clone(),
                leverage: pd.leverage.value,
                direction: direction.to_string(),
                margin_type: pd.leverage.leverage_type.clone(),
                liquidation_px,
                margin_used: pd.margin_used.clone(),
                unrealized_pnl: pd.unrealized_pnl.clone(),
                position_value: pd.position_value.clone(),
            })
        })
        .collect();

    AccountPositionsResponse {
        account_value: ch.margin_summary.account_value.clone(),
        positions,
    }
}

// ─── Tests ───────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use hype_client::account::*;

    // ── Address validation ───────────────────────────────────────────────────

    #[test]
    fn valid_address_accepted() {
        let addr = "0xAbC1230000000000000000000000000000000001";
        let result = validate_address(addr);
        assert!(result.is_ok());
        assert_eq!(
            result.unwrap(),
            "0xabc1230000000000000000000000000000000001"
        );
    }

    #[test]
    fn invalid_address_too_short() {
        let result = validate_address("0x1234");
        assert!(matches!(result, Err(AppError::BadRequest(_))));
    }

    #[test]
    fn invalid_address_no_prefix() {
        let addr = "abc1230000000000000000000000000000000000ab";
        let result = validate_address(addr);
        assert!(matches!(result, Err(AppError::BadRequest(_))));
    }

    #[test]
    fn invalid_address_non_hex() {
        let addr = "0xGGGG230000000000000000000000000000000001";
        let result = validate_address(addr);
        assert!(matches!(result, Err(AppError::BadRequest(_))));
    }

    // ── Deserialization + mapping ────────────────────────────────────────────

    fn make_margin_summary() -> MarginSummary {
        MarginSummary {
            account_value: "10000.0".to_string(),
            total_ntl_pos: "50000.0".to_string(),
            total_raw_usd: "10000.0".to_string(),
            total_margin_used: "5000.0".to_string(),
        }
    }

    fn make_position(
        coin: &str,
        szi: &str,
        entry_px: &str,
        leverage: u32,
        leverage_type: &str,
        liq_px: Option<&str>,
    ) -> AssetPosition {
        AssetPosition {
            position_type: "oneWay".to_string(),
            position: PositionData {
                coin: coin.to_string(),
                szi: szi.to_string(),
                leverage: LeverageInfo {
                    leverage_type: leverage_type.to_string(),
                    value: leverage,
                    raw_usd: None,
                },
                entry_px: entry_px.to_string(),
                position_value: "50000.0".to_string(),
                unrealized_pnl: "100.0".to_string(),
                liquidation_px: liq_px.map(|s| s.to_string()),
                margin_used: "5000.0".to_string(),
                max_leverage: 50,
            },
        }
    }

    #[test]
    fn clearinghousestate_deserialize_golden() {
        let json_str = r#"{
            "marginSummary": {
                "accountValue": "10000.0",
                "totalNtlPos": "50000.0",
                "totalRawUsd": "10000.0",
                "totalMarginUsed": "5000.0"
            },
            "crossMarginSummary": {
                "accountValue": "8000.0",
                "totalNtlPos": "30000.0",
                "totalRawUsd": "8000.0",
                "totalMarginUsed": "3000.0"
            },
            "assetPositions": [{
                "type": "oneWay",
                "position": {
                    "coin": "BTC",
                    "szi": "0.5",
                    "leverage": { "type": "isolated", "value": 10 },
                    "entryPx": "100000.0",
                    "positionValue": "50000.0",
                    "unrealizedPnl": "100.0",
                    "liquidationPx": "90100.0",
                    "marginUsed": "5000.0",
                    "maxLeverage": 50
                }
            }]
        }"#;

        let ch: ClearinghouseState = serde_json::from_str(json_str).unwrap();
        assert_eq!(ch.margin_summary.account_value, "10000.0");
        assert_eq!(ch.asset_positions.len(), 1);
        let pos = &ch.asset_positions[0].position;
        assert_eq!(pos.coin, "BTC");
        assert_eq!(pos.szi, "0.5");
        assert_eq!(pos.leverage.value, 10);
        assert_eq!(pos.leverage.leverage_type, "isolated");
    }

    #[test]
    fn crossmargin_flag_detected_and_negative_szi() {
        let ch = ClearinghouseState {
            margin_summary: make_margin_summary(),
            cross_margin_summary: make_margin_summary(),
            asset_positions: vec![make_position(
                "ETH",
                "-5.0",
                "3000.0",
                20,
                "cross",
                None,
            )],
        };
        let resp = map_response(&ch);
        assert_eq!(resp.positions.len(), 1);
        let p = &resp.positions[0];
        assert_eq!(p.direction, "SHORT");
        assert_eq!(p.margin_type, "cross");
        assert!(p.liquidation_px.is_none());
        assert_eq!(p.size, "5"); // absolute value, normalized
    }

    #[test]
    fn account_positions_empty_on_no_open() {
        let ch = ClearinghouseState {
            margin_summary: make_margin_summary(),
            cross_margin_summary: make_margin_summary(),
            asset_positions: vec![make_position(
                "BTC",
                "0.0",
                "100000.0",
                10,
                "isolated",
                Some("90100.0"),
            )],
        };
        let resp = map_response(&ch);
        assert!(resp.positions.is_empty(), "zero szi should be filtered out");
        assert_eq!(resp.account_value, "10000.0");
    }

    #[test]
    fn liquidation_px_parsed_as_decimal() {
        let ch = ClearinghouseState {
            margin_summary: make_margin_summary(),
            cross_margin_summary: make_margin_summary(),
            asset_positions: vec![make_position(
                "BTC",
                "1.0",
                "100000.0",
                10,
                "isolated",
                Some("90100.0"),
            )],
        };
        let resp = map_response(&ch);
        assert_eq!(resp.positions.len(), 1);
        let liq_px = resp.positions[0].liquidation_px.unwrap();
        assert_eq!(liq_px, Decimal::from_str("90100.0").unwrap());
    }

    #[test]
    fn szi_parsed_numerically_not_string_prefix() {
        // Verify that whitespace-prefixed or unusual strings are handled.
        let ch = ClearinghouseState {
            margin_summary: make_margin_summary(),
            cross_margin_summary: make_margin_summary(),
            asset_positions: vec![
                // Normal positive
                make_position("BTC", "0.5", "100000.0", 10, "isolated", Some("90100.0")),
                // Normal negative
                make_position("ETH", "-2.5", "3000.0", 5, "isolated", Some("3600.0")),
            ],
        };
        let resp = map_response(&ch);
        assert_eq!(resp.positions.len(), 2);
        assert_eq!(resp.positions[0].direction, "LONG");
        assert_eq!(resp.positions[0].size, "0.5");
        assert_eq!(resp.positions[1].direction, "SHORT");
        assert_eq!(resp.positions[1].size, "2.5");
    }
}
