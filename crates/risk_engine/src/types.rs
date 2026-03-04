//! Public types for the risk engine.

use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

// ─── Enums ────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Direction {
    #[serde(rename = "LONG")]
    Long,
    #[serde(rename = "SHORT")]
    Short,
}

// ─── Request ──────────────────────────────────────────────────────────────────

/// Trade planning request.
///
/// All monetary values are in plain USDC (e.g. `"110000"` = $110,000).
/// `fee_bps` and `slippage_bps` are **tenths-of-basis-point, one-way per side**.
/// e.g. `"35"` = 3.5 bps = 0.035% per side.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CalcRequest {
    /// Total account equity in USDC.
    pub equity_usdc: Decimal,
    /// Maximum loss acceptable on this trade in USDC.
    pub risk_budget_usdc: Decimal,
    /// Intended fill price in USDC.
    pub entry_px: Decimal,
    /// Stop-loss price in USDC.
    pub stop_px: Decimal,
    pub direction: Direction,
    /// One-way taker fee in tenths-of-bp (e.g. `"35"` = 3.5 bps per side).
    pub fee_bps: Decimal,
    /// One-way slippage estimate in tenths-of-bp (e.g. `"10"` = 1 bp per side).
    pub slippage_bps: Decimal,
    /// Leverage for margin + liquidation estimates. `None` skips those fields.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub leverage: Option<u32>,
    /// Asset size decimal places (default: 5 for BTC → 0.00001 BTC min step).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sz_decimals: Option<u32>,
}

// ─── Response ─────────────────────────────────────────────────────────────────

/// Trade planning response.
///
/// All monetary values are in plain USDC, serialised as Decimal strings.
/// Optional fields are omitted from JSON when `None`.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub struct CalcResponse {
    /// Position size in base asset units (e.g. BTC), floored to `sz_decimals`.
    pub units: Decimal,
    /// Notional value in USDC (`units × entry_px`).
    pub notional_usdc: Decimal,
    /// Estimated margin required in USDC (`notional / leverage`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub margin_required_est: Option<Decimal>,
    /// Absolute |entry − stop| distance in USDC.
    pub stop_distance: Decimal,
    /// 1R take-profit price.
    pub tp_1r: Decimal,
    /// 2R take-profit price.
    pub tp_2r: Decimal,
    /// 3R take-profit price.
    pub tp_3r: Decimal,
    /// Break-even price (covers full round-trip fee + slippage).
    pub breakeven_price: Decimal,
    /// Estimated liquidation price (isolated margin, approximate).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub liquidation_price_est: Option<Decimal>,
    /// Distance from stop to liquidation as % of entry.
    /// Positive ⇒ stop fires before liquidation (safe).
    /// Negative ⇒ liquidation occurs before stop (dangerous — check leverage).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub liquidation_buffer_pct: Option<Decimal>,
    /// Validation warnings (invalid stop, tight stop, high leverage, …).
    pub warnings: Vec<String>,
    /// Model assumptions the caller should be aware of.
    pub assumptions: Vec<String>,
}

// ─── Test fixture ─────────────────────────────────────────────────────────────

/// Fixture schema for golden-vector tests.
#[derive(Debug, Deserialize)]
pub struct RiskFixture {
    pub id: String,
    pub description: String,
    pub inputs: CalcRequest,
    pub expected: CalcResponse,
}
