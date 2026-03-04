//! Types for the Hyperliquid `clearinghouseState` response.
//!
//! POST `https://api.hyperliquid.xyz/info` with
//! `{"type":"clearinghouseState","user":"0x..."}` returns the full margin
//! and position state for an address. No signing required — public read-only.

use serde::{Deserialize, Serialize};

/// Top-level response from `clearinghouseState`.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClearinghouseState {
    pub margin_summary: MarginSummary,
    pub cross_margin_summary: MarginSummary,
    pub asset_positions: Vec<AssetPosition>,
}

/// Account-level margin totals (used for both isolated and cross summaries).
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MarginSummary {
    pub account_value: String,
    pub total_ntl_pos: String,
    pub total_raw_usd: String,
    pub total_margin_used: String,
}

/// Wrapper around a single position entry.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct AssetPosition {
    /// Always "oneWay" on current HL.
    #[serde(rename = "type")]
    pub position_type: String,
    pub position: PositionData,
}

/// Inner position data — all numeric fields as strings (matching HL API format).
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PositionData {
    pub coin: String,
    /// Signed size: positive = LONG, negative = SHORT.
    pub szi: String,
    pub leverage: LeverageInfo,
    pub entry_px: String,
    pub position_value: String,
    pub unrealized_pnl: String,
    /// Liquidation price (isolated-margin positions). Absent/null for cross-margin.
    pub liquidation_px: Option<String>,
    pub margin_used: String,
    pub max_leverage: u32,
}

/// Leverage configuration for a position.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LeverageInfo {
    /// "isolated" or "cross"
    #[serde(rename = "type")]
    pub leverage_type: String,
    pub value: u32,
    pub raw_usd: Option<String>,
}
