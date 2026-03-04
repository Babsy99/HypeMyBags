//! Typed structs for Hyperliquid + Binance API responses.

use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

// ─── Public output ────────────────────────────────────────────────────────────

/// Live BTC-PERP market snapshot.
/// All prices in plain USDC; rates are raw fractions (not %).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BtcSnapshot {
    /// Hyperliquid mark price.
    pub mark_px: Decimal,
    /// Hyperliquid oracle price.
    pub oracle_px: Decimal,
    /// Current 1-hour funding rate (positive = longs pay; e.g. 0.0000125).
    pub funding_rate: Decimal,
    /// Best bid on Hyperliquid L2 book.
    pub best_bid: Decimal,
    /// Best ask on Hyperliquid L2 book.
    pub best_ask: Decimal,
    /// Absolute spread (best_ask − best_bid).
    pub spread: Decimal,
    /// Binance spot price (BTCUSDT). None if Binance fetch failed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub binance_spot_px: Option<Decimal>,
    /// (mark_px − binance_spot_px) / binance_spot_px × 100.
    /// Positive = HL mark is above Binance spot (contango).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hl_binance_dislocation_pct: Option<Decimal>,
    /// RFC-3339 timestamp of this snapshot.
    pub fetched_at: String,
}

// ─── Error ────────────────────────────────────────────────────────────────────

#[derive(Debug, thiserror::Error)]
pub enum ClientError {
    #[error("HTTP error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("JSON parse error: {0}")]
    Json(String),
    #[error("Unexpected response shape: {0}")]
    Shape(String),
    #[error("All retries exhausted after {attempts} attempts: {last_error}")]
    Exhausted { attempts: u32, last_error: String },
}

// ─── Hyperliquid raw response types ──────────────────────────────────────────

/// Response from `{"type": "metaAndAssetCtxs"}`.
/// A JSON array: `[MetaPayload, [AssetCtx, ...]]`.
#[derive(Debug, Deserialize)]
pub struct MetaAndAssetCtxsResponse(pub MetaPayload, pub Vec<AssetCtx>);

#[derive(Debug, Deserialize)]
pub struct MetaPayload {
    pub universe: Vec<UniverseAsset>,
}

#[derive(Debug, Deserialize)]
pub struct UniverseAsset {
    pub name: String,
    #[serde(rename = "szDecimals")]
    pub sz_decimals: u32,
    #[serde(rename = "maxLeverage")]
    pub max_leverage: u32,
}

/// Per-asset context from `metaAndAssetCtxs`.
#[derive(Debug, Deserialize)]
pub struct AssetCtx {
    #[serde(rename = "markPx")]
    pub mark_px: String,
    #[serde(rename = "oraclePx")]
    pub oracle_px: String,
    pub funding: String,
    /// [best_bid_impact_px, best_ask_impact_px]
    #[serde(rename = "impactPxs")]
    pub impact_pxs: Option<Vec<String>>,
}

/// Response from `{"type": "l2Book", "coin": "BTC"}`.
#[derive(Debug, Deserialize)]
pub struct L2BookResponse {
    pub coin: String,
    pub time: u64,
    /// `levels[0]` = bids (descending), `levels[1]` = asks (ascending).
    pub levels: Vec<Vec<BookLevel>>,
}

#[derive(Debug, Deserialize)]
pub struct BookLevel {
    pub px: String,
    pub sz: String,
    pub n: u32,
}

/// Binance ticker response.
#[derive(Debug, Deserialize)]
pub struct BinanceTicker {
    pub symbol: String,
    pub price: String,
}
