//! Core trade-planning calculations.
//!
//! All arithmetic uses [`rust_decimal::Decimal`] — no f64.
//! Formula references: `docs/DERIVED/risk_math.md`.

// ─── DETERMINISM CONTRACT ────────────────────────────────────────────────────
// Every output of calculate() is fully deterministic for a given CalcRequest.
//   - All arithmetic uses rust_decimal::Decimal (128-bit fixed-point).
//   - Zero floating-point (f32/f64) anywhere in the calculation path.
//   - Zero randomness. Zero external I/O.
//   - Position size is FLOORED (truncated), never rounded up.
//   - Output locked by golden-vector fixtures in tests/fixtures/*.json.
//   - Any change to numeric outputs is considered a breaking change.
//     Changing output MUST update the fixtures AND pass review.
// ─────────────────────────────────────────────────────────────────────────────

use rust_decimal::prelude::*;
use rust_decimal::Decimal;

use crate::liquidation::BTC_MAX_LEVERAGE;
use crate::rounding::floor_to_scale;
use crate::types::{CalcRequest, CalcResponse, Direction};

// ─── Constants ────────────────────────────────────────────────────────────────

/// Default size decimal places (BTC = 5 → 0.00001 min step).
const DEFAULT_SZ_DECIMALS: u32 = 5;

/// Warn if stop distance is below 0.1% of entry.
const MIN_STOP_FRACTION: &str = "0.001";

/// Warn if notional exceeds 80% of equity.
const MAX_NOTIONAL_EQUITY_RATIO: &str = "0.80";

/// Warn if leverage exceeds this value.
const WARN_LEVERAGE: u32 = 20;

/// Round liquidation buffer to this many decimal places.
const LIQ_BUFFER_DP: u32 = 4;

// ─── Public entry point ───────────────────────────────────────────────────────

/// Compute all risk outputs for a trade plan.
///
/// Implements `docs/DERIVED/risk_math.md` §2–§5.
/// Never panics on user input; invalid inputs generate `warnings` and a
/// zero-position response.
pub fn calculate(req: &CalcRequest) -> CalcResponse {
    let hundred_k = Decimal::from(100_000u32);
    let two       = Decimal::from(2u32);
    let three     = Decimal::from(3u32);
    let hundred   = Decimal::from(100u32);
    let sz_dec    = req.sz_decimals.unwrap_or(DEFAULT_SZ_DECIMALS);

    // ── Input validation (prevents division-by-zero / overflow panics) ──────
    if req.entry_px <= Decimal::ZERO {
        let warnings = vec!["INVALID: entry_px must be positive.".into()];
        let assumptions = build_assumptions(sz_dec);
        return zero_response(req, Decimal::ZERO, warnings, assumptions);
    }

    if req.entry_px == req.stop_px {
        let warnings = vec!["INVALID: stop_px must differ from entry_px (risk per unit = 0).".into()];
        let assumptions = build_assumptions(sz_dec);
        return zero_response(req, Decimal::ZERO, warnings, assumptions);
    }

    if req.equity_usdc <= Decimal::ZERO {
        let warnings = vec!["INVALID: equity_usdc must be positive.".into()];
        let assumptions = build_assumptions(sz_dec);
        return zero_response(req, Decimal::ZERO, warnings, assumptions);
    }

    if let Some(0) = req.leverage {
        let warnings = vec!["INVALID: leverage must be >= 1.".into()];
        let assumptions = build_assumptions(sz_dec);
        return zero_response(req, Decimal::ZERO, warnings, assumptions);
    }

    let mut warnings   = Vec::<String>::new();
    let assumptions    = build_assumptions(sz_dec);

    // ── §2.1 — Stop distance ─────────────────────────────────────────────────
    let stop_distance = match req.direction {
        Direction::Long  => req.entry_px - req.stop_px,
        Direction::Short => req.stop_px  - req.entry_px,
    };

    if stop_distance <= Decimal::ZERO {
        let msg = match req.direction {
            Direction::Long  => "Stop price must be BELOW entry for LONG.",
            Direction::Short => "Stop price must be ABOVE entry for SHORT.",
        };
        warnings.push(format!("INVALID: {msg}"));
        return zero_response(req, stop_distance, warnings, assumptions);
    }

    // Warn on tight stop (< 0.1% of entry)
    let min_stop = req.entry_px * Decimal::from_str(MIN_STOP_FRACTION).unwrap();
    if stop_distance < min_stop {
        let pct = (stop_distance / req.entry_px * hundred).round_dp(3);
        warnings.push(format!(
            "TIGHT STOP: {pct}% is below the 0.1% minimum suggestion. \
             Widen stop or reduce size to avoid noise-stop-outs."
        ));
    }

    if req.risk_budget_usdc <= Decimal::ZERO {
        warnings.push("INVALID: risk_budget_usdc must be positive.".into());
        return zero_response(req, stop_distance, warnings, assumptions);
    }

    // ── §2.2 — One-way exit cost per base unit ───────────────────────────────
    // Divisor 100_000: 1 tenth-of-bp = 0.001% = 1/100_000
    let combined_bps  = req.fee_bps + req.slippage_bps;
    let cost_per_unit = req.entry_px * combined_bps / hundred_k;

    // ── §2.3 — Closed-form position size (no iteration) ─────────────────────
    // units = risk_budget / (stop_distance + cost_per_unit)
    let denominator = stop_distance + cost_per_unit;
    let units_raw   = req.risk_budget_usdc / denominator;
    let units       = floor_to_scale(units_raw, sz_dec);

    // ── §2.4 — Notional ──────────────────────────────────────────────────────
    let notional_usdc = (units * req.entry_px).normalize();

    // Large-position warning
    let max_ratio = Decimal::from_str(MAX_NOTIONAL_EQUITY_RATIO).unwrap();
    if notional_usdc > req.equity_usdc * max_ratio {
        let pct = (notional_usdc / req.equity_usdc * hundred).round_dp(1);
        warnings.push(format!(
            "LARGE POSITION: Notional is {pct}% of equity (threshold: 80%). \
             Consider reducing risk budget or leverage."
        ));
    }

    // ── §2.5 — Margin required ───────────────────────────────────────────────
    let leverage_dec = req.leverage.map(Decimal::from);

    // Track whether leverage exceeds the asset's max (liquidation estimate invalid above max)
    let mut lev_exceeds_max = false;

    if let Some(lev) = req.leverage {
        if lev > BTC_MAX_LEVERAGE {
            lev_exceeds_max = true;
            warnings.push(format!(
                "INVALID: leverage {lev}× exceeds BTC maximum of {BTC_MAX_LEVERAGE}×. \
                 Liquidation estimate is not valid above max leverage."
            ));
        }
        if lev > WARN_LEVERAGE {
            warnings.push(format!(
                "HIGH LEVERAGE: {lev}× exceeds recommended maximum of {WARN_LEVERAGE}×. \
                 Liquidation risk is elevated."
            ));
        }
    }

    let margin_required_est = leverage_dec.map(|lev| (notional_usdc / lev).normalize());

    // ── §3 — R-multiple TP prices ────────────────────────────────────────────
    let (tp_1r, tp_2r, tp_3r) = match req.direction {
        Direction::Long => (
            req.entry_px + stop_distance,
            req.entry_px + stop_distance * two,
            req.entry_px + stop_distance * three,
        ),
        Direction::Short => (
            req.entry_px - stop_distance,
            req.entry_px - stop_distance * two,
            req.entry_px - stop_distance * three,
        ),
    };

    // ── §4 — Break-even price ────────────────────────────────────────────────
    // Round trip = 2× one-way (entry side + exit side)
    let total_cost_bps  = two * combined_bps;
    let be_move         = req.entry_px * total_cost_bps / hundred_k;
    let breakeven_price = match req.direction {
        Direction::Long  => req.entry_px + be_move,
        Direction::Short => req.entry_px - be_move,
    };

    // ── §5 — Liquidation estimate (isolated margin) ──────────────────────────
    // Skip computation entirely when leverage exceeds BTC_MAX_LEVERAGE
    // (formula produces mathematically unsound results above max).
    let (liquidation_price_est, liquidation_buffer_pct) = match leverage_dec {
        Some(lev) if !lev_exceeds_max => {
            // imf = 1/leverage;  mmf = 1/(2 × max_leverage)
            let imf    = Decimal::ONE / lev;
            let mmf    = Decimal::ONE / (two * Decimal::from(BTC_MAX_LEVERAGE));
            let liq_px = match req.direction {
                Direction::Long  => req.entry_px * (Decimal::ONE - imf + mmf),
                Direction::Short => req.entry_px * (Decimal::ONE + imf - mmf),
            };
            // Buffer = (stop − liq) / entry × 100%
            // Positive: stop fires before liquidation (normal/safe).
            // Negative: liquidation fires before stop (dangerous).
            let buf_raw = match req.direction {
                Direction::Long  => (req.stop_px - liq_px) / req.entry_px * hundred,
                Direction::Short => (liq_px - req.stop_px) / req.entry_px * hundred,
            };
            if buf_raw < Decimal::ZERO {
                warnings.push(
                    "DANGER: Estimated liquidation price is more aggressive than stop. \
                     Position may be force-liquidated before stop triggers. \
                     Reduce leverage or widen stop."
                    .into(),
                );
            }
            (
                Some(liq_px.normalize()),
                Some(buf_raw.round_dp(LIQ_BUFFER_DP).normalize()),
            )
        }
        _ => (None, None),
    };

    CalcResponse {
        units:                  units.normalize(),
        notional_usdc,
        margin_required_est,
        stop_distance:          stop_distance.normalize(),
        tp_1r:                  tp_1r.normalize(),
        tp_2r:                  tp_2r.normalize(),
        tp_3r:                  tp_3r.normalize(),
        breakeven_price:        breakeven_price.normalize(),
        liquidation_price_est,
        liquidation_buffer_pct,
        warnings,
        assumptions,
    }
}

// ─── Helpers ──────────────────────────────────────────────────────────────────

fn build_assumptions(sz_dec: u32) -> Vec<String> {
    vec![
        "Liquidation price is an ESTIMATE for isolated margin with no other open positions. \
         Use clearinghouseState.position.liquidationPx as the authoritative runtime value."
            .into(),
        "Exit cost is modelled at entry price, not TP price. \
         Difference is negligible for small R-multiples."
            .into(),
        "Entry fees are treated as sunk cost at fill time and are not included in position sizing."
            .into(),
        format!(
            "Size is floored (truncated) to {sz_dec} decimal places — never rounded up."
        ),
        format!(
            "BTC max leverage hardcoded at {BTC_MAX_LEVERAGE}× for MMF. \
             Fetch per-asset from meta.universe[i].maxLeverage at runtime."
        ),
    ]
}

fn zero_response(
    req: &CalcRequest,
    stop_distance: Decimal,
    warnings: Vec<String>,
    assumptions: Vec<String>,
) -> CalcResponse {
    let entry = req.entry_px;
    CalcResponse {
        units:                  Decimal::ZERO,
        notional_usdc:          Decimal::ZERO,
        margin_required_est:    None,
        stop_distance:          stop_distance.normalize(),
        tp_1r:                  entry,
        tp_2r:                  entry,
        tp_3r:                  entry,
        breakeven_price:        entry,
        liquidation_price_est:  None,
        liquidation_buffer_pct: None,
        warnings,
        assumptions,
    }
}
