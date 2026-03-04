//! Deterministic unit tests for the risk engine.
//!
//! Each test deserialises a fixture, runs `calculate()`, and asserts exact
//! `Decimal` equality on every numeric output — no epsilon comparisons.
//!
//! Run: `cargo test -p risk_engine`

use risk_engine::{calculate, floor_to_scale, CalcRequest, Direction, RiskFixture};
use rust_decimal::Decimal;
use rust_decimal_macros::dec;

// ─── Fixture helper ────────────────────────────────────────────────────────────

fn load_fixture(path: &str) -> RiskFixture {
    let json = std::fs::read_to_string(path)
        .unwrap_or_else(|e| panic!("cannot read fixture '{path}': {e}"));
    serde_json::from_str(&json)
        .unwrap_or_else(|e| panic!("fixture parse error in '{path}': {e}"))
}

// ─── Vector 001 — BTC LONG ────────────────────────────────────────────────────

#[test]
fn test_risk_vector_001_numeric() {
    let f   = load_fixture("tests/fixtures/risk_vector_001.json");
    let got = calculate(&f.inputs);
    let exp = &f.expected;

    // Primary sizing outputs
    assert_eq!(got.units,              exp.units,              "units");
    assert_eq!(got.notional_usdc,      exp.notional_usdc,      "notional_usdc");
    assert_eq!(got.stop_distance,      exp.stop_distance,      "stop_distance");

    // Margin (leverage supplied in fixture)
    assert_eq!(
        got.margin_required_est,
        exp.margin_required_est,
        "margin_required_est"
    );

    // TP ladder
    assert_eq!(got.tp_1r,          exp.tp_1r,          "tp_1r");
    assert_eq!(got.tp_2r,          exp.tp_2r,          "tp_2r");
    assert_eq!(got.tp_3r,          exp.tp_3r,          "tp_3r");
    assert_eq!(got.breakeven_price, exp.breakeven_price, "breakeven_price");

    // Liquidation (isolated estimate)
    assert_eq!(
        got.liquidation_price_est,
        exp.liquidation_price_est,
        "liquidation_price_est"
    );

    // Buffer — compare at 4 dp (repeating decimal; engine rounds to 4 dp)
    let got_buf = got
        .liquidation_buffer_pct
        .expect("liquidation_buffer_pct should be Some when leverage is set");
    let exp_buf = exp
        .liquidation_buffer_pct
        .expect("fixture must include liquidation_buffer_pct");
    assert_eq!(got_buf, exp_buf, "liquidation_buffer_pct");

    // No warnings expected for this valid input
    assert!(
        got.warnings.is_empty(),
        "unexpected warnings: {:?}",
        got.warnings
    );
}

// ─── Risk-at-stop verification ────────────────────────────────────────────────

#[test]
fn test_risk_at_stop_within_one_cent() {
    let f   = load_fixture("tests/fixtures/risk_vector_001.json");
    let got = calculate(&f.inputs);

    let combined_bps = f.inputs.fee_bps + f.inputs.slippage_bps;
    let hundred_k    = Decimal::from(100_000u32);

    let price_loss = got.stop_distance * got.units;
    let exit_cost  = got.notional_usdc * combined_bps / hundred_k;
    let total_loss = price_loss + exit_cost;
    let diff       = (f.inputs.risk_budget_usdc - total_loss).abs();

    assert!(
        diff < dec!(0.01),
        "risk_at_stop={total_loss} deviates {diff} from budget={} (limit: $0.01)",
        f.inputs.risk_budget_usdc,
    );
}

// ─── Edge cases ───────────────────────────────────────────────────────────────

#[test]
fn test_stop_above_entry_on_long_generates_invalid_warning() {
    let req = CalcRequest {
        equity_usdc:      dec!(10000),
        risk_budget_usdc: dec!(500),
        entry_px:         dec!(110000),
        stop_px:          dec!(111000), // ABOVE entry — invalid for LONG
        direction:        Direction::Long,
        fee_bps:          dec!(35),
        slippage_bps:     dec!(10),
        leverage:         Some(10),
        sz_decimals:      Some(5),
    };
    let got = calculate(&req);
    assert_eq!(got.units, Decimal::ZERO, "invalid input must yield zero units");
    assert!(
        got.warnings.iter().any(|w| w.contains("INVALID")),
        "missing INVALID warning: {:?}",
        got.warnings
    );
}

#[test]
fn test_zero_risk_budget_generates_warning() {
    let req = CalcRequest {
        equity_usdc:      dec!(10000),
        risk_budget_usdc: Decimal::ZERO,
        entry_px:         dec!(110000),
        stop_px:          dec!(109000),
        direction:        Direction::Long,
        fee_bps:          dec!(35),
        slippage_bps:     dec!(10),
        leverage:         Some(10),
        sz_decimals:      Some(5),
    };
    let got = calculate(&req);
    assert_eq!(got.units, Decimal::ZERO);
    assert!(got.warnings.iter().any(|w| w.contains("INVALID")));
}

#[test]
fn test_tight_stop_generates_warning() {
    // 0.01% stop — well below the 0.1% threshold
    let req = CalcRequest {
        equity_usdc:      dec!(10000),
        risk_budget_usdc: dec!(500),
        entry_px:         dec!(110000),
        stop_px:          dec!(109989), // ~$11 = 0.01% stop
        direction:        Direction::Long,
        fee_bps:          dec!(35),
        slippage_bps:     dec!(10),
        leverage:         Some(10),
        sz_decimals:      Some(5),
    };
    let got = calculate(&req);
    assert!(
        got.warnings.iter().any(|w| w.contains("TIGHT STOP")),
        "expected TIGHT STOP warning: {:?}",
        got.warnings
    );
}

#[test]
fn test_extremely_high_leverage_generates_warning() {
    let req = CalcRequest {
        equity_usdc:      dec!(10000),
        risk_budget_usdc: dec!(500),
        entry_px:         dec!(110000),
        stop_px:          dec!(109000),
        direction:        Direction::Long,
        fee_bps:          dec!(35),
        slippage_bps:     dec!(10),
        leverage:         Some(50),
        sz_decimals:      Some(5),
    };
    let got = calculate(&req);
    assert!(
        got.warnings.iter().any(|w| w.contains("HIGH LEVERAGE")),
        "expected HIGH LEVERAGE warning: {:?}",
        got.warnings
    );
}

#[test]
fn test_short_direction_tps_below_entry() {
    let req = CalcRequest {
        equity_usdc:      dec!(10000),
        risk_budget_usdc: dec!(500),
        entry_px:         dec!(110000),
        stop_px:          dec!(111000), // above for short
        direction:        Direction::Short,
        fee_bps:          dec!(35),
        slippage_bps:     dec!(10),
        leverage:         Some(10),
        sz_decimals:      Some(5),
    };
    let got = calculate(&req);
    assert!(got.tp_1r < req.entry_px, "SHORT tp_1r should be below entry");
    assert!(got.tp_2r < got.tp_1r,    "SHORT tp_2r should be below tp_1r");
    assert!(got.tp_3r < got.tp_2r,    "SHORT tp_3r should be below tp_2r");
    assert!(got.breakeven_price < req.entry_px, "SHORT break-even should be below entry");
}

#[test]
fn test_no_leverage_omits_optional_fields() {
    let req = CalcRequest {
        equity_usdc:      dec!(10000),
        risk_budget_usdc: dec!(500),
        entry_px:         dec!(110000),
        stop_px:          dec!(109000),
        direction:        Direction::Long,
        fee_bps:          dec!(35),
        slippage_bps:     dec!(10),
        leverage:         None,
        sz_decimals:      None,
    };
    let got = calculate(&req);
    assert!(got.margin_required_est.is_none(),    "margin should be None");
    assert!(got.liquidation_price_est.is_none(),  "liq_px should be None");
    assert!(got.liquidation_buffer_pct.is_none(), "liq_buf should be None");
    assert!(got.units > Decimal::ZERO, "units must be positive");
}

// ─── floor_to_scale unit tests ────────────────────────────────────────────────

#[test]
fn floor_to_scale_truncates() {
    assert_eq!(floor_to_scale(dec!(0.476417341), 5), dec!(0.47641));
}

#[test]
fn floor_to_scale_negative_floors_toward_minus_inf() {
    assert_eq!(floor_to_scale(dec!(-0.476417), 5), dec!(-0.47642));
}

// ═════════════════════════════════════════════════════════════════════════════
// P1 — Production failure hardening tests
// ═════════════════════════════════════════════════════════════════════════════

#[test]
fn test_entry_px_zero_generates_invalid_warning() {
    let req = CalcRequest {
        equity_usdc:      dec!(100000),
        risk_budget_usdc: dec!(500),
        entry_px:         Decimal::ZERO,
        stop_px:          dec!(109000),
        direction:        Direction::Long,
        fee_bps:          dec!(35),
        slippage_bps:     dec!(10),
        leverage:         Some(10),
        sz_decimals:      Some(5),
    };
    let got = calculate(&req);
    assert_eq!(got.units, Decimal::ZERO);
    assert!(
        got.warnings.iter().any(|w| w.contains("INVALID") && w.contains("entry_px")),
        "expected INVALID entry_px warning: {:?}",
        got.warnings
    );
}

#[test]
fn test_stop_px_equals_entry_generates_invalid_warning() {
    let req = CalcRequest {
        equity_usdc:      dec!(100000),
        risk_budget_usdc: dec!(500),
        entry_px:         dec!(110000),
        stop_px:          dec!(110000), // same as entry — risk per unit = 0
        direction:        Direction::Long,
        fee_bps:          dec!(35),
        slippage_bps:     dec!(10),
        leverage:         Some(10),
        sz_decimals:      Some(5),
    };
    let got = calculate(&req);
    assert_eq!(got.units, Decimal::ZERO);
    assert!(
        got.warnings.iter().any(|w| w.contains("INVALID") && w.contains("stop_px")),
        "expected INVALID stop_px warning: {:?}",
        got.warnings
    );
}

#[test]
fn test_leverage_zero_generates_invalid_warning() {
    let req = CalcRequest {
        equity_usdc:      dec!(100000),
        risk_budget_usdc: dec!(500),
        entry_px:         dec!(110000),
        stop_px:          dec!(109000),
        direction:        Direction::Long,
        fee_bps:          dec!(35),
        slippage_bps:     dec!(10),
        leverage:         Some(0),
        sz_decimals:      Some(5),
    };
    let got = calculate(&req);
    assert_eq!(got.units, Decimal::ZERO);
    assert!(
        got.warnings.iter().any(|w| w.contains("INVALID") && w.contains("leverage")),
        "expected INVALID leverage warning: {:?}",
        got.warnings
    );
}

#[test]
fn test_sz_decimals_overflow_clamped() {
    // sz_decimals = 25 would cause 10^25 > u64::MAX panic without the clamp.
    // With clamp to 19, this must not panic.
    let req = CalcRequest {
        equity_usdc:      dec!(100000),
        risk_budget_usdc: dec!(500),
        entry_px:         dec!(110000),
        stop_px:          dec!(109000),
        direction:        Direction::Long,
        fee_bps:          dec!(35),
        slippage_bps:     dec!(10),
        leverage:         Some(10),
        sz_decimals:      Some(25),
    };
    let got = calculate(&req); // must not panic
    assert!(got.units >= Decimal::ZERO, "units should be non-negative");
}

// ═════════════════════════════════════════════════════════════════════════════
// P2 — Determinism lock: golden vector 002 (BTC SHORT)
// ═════════════════════════════════════════════════════════════════════════════

#[test]
fn test_risk_vector_002_numeric() {
    let f   = load_fixture("tests/fixtures/risk_vector_002.json");
    let got = calculate(&f.inputs);
    let exp = &f.expected;

    assert_eq!(got.units,              exp.units,              "units");
    assert_eq!(got.notional_usdc,      exp.notional_usdc,      "notional_usdc");
    assert_eq!(got.stop_distance,      exp.stop_distance,      "stop_distance");
    assert_eq!(got.margin_required_est, exp.margin_required_est, "margin_required_est");
    assert_eq!(got.tp_1r,              exp.tp_1r,              "tp_1r");
    assert_eq!(got.tp_2r,              exp.tp_2r,              "tp_2r");
    assert_eq!(got.tp_3r,              exp.tp_3r,              "tp_3r");
    assert_eq!(got.breakeven_price,    exp.breakeven_price,    "breakeven_price");
    assert_eq!(got.liquidation_price_est, exp.liquidation_price_est, "liquidation_price_est");

    let got_buf = got.liquidation_buffer_pct.expect("liq_buffer should be Some");
    let exp_buf = exp.liquidation_buffer_pct.expect("fixture must include liq_buffer");
    assert_eq!(got_buf, exp_buf, "liquidation_buffer_pct");

    assert!(
        got.warnings.is_empty(),
        "unexpected warnings: {:?}",
        got.warnings
    );
}

// ═════════════════════════════════════════════════════════════════════════════
// P2 — Determinism lock: golden vector 003 (high-leverage edge case)
// ═════════════════════════════════════════════════════════════════════════════

#[test]
fn test_risk_vector_003_numeric() {
    let f   = load_fixture("tests/fixtures/risk_vector_003.json");
    let got = calculate(&f.inputs);
    let exp = &f.expected;

    // Exact numeric equality on all fields
    assert_eq!(got.units,              exp.units,              "units");
    assert_eq!(got.notional_usdc,      exp.notional_usdc,      "notional_usdc");
    assert_eq!(got.stop_distance,      exp.stop_distance,      "stop_distance");
    assert_eq!(got.margin_required_est, exp.margin_required_est, "margin_required_est");
    assert_eq!(got.tp_1r,              exp.tp_1r,              "tp_1r");
    assert_eq!(got.tp_2r,              exp.tp_2r,              "tp_2r");
    assert_eq!(got.tp_3r,              exp.tp_3r,              "tp_3r");
    assert_eq!(got.breakeven_price,    exp.breakeven_price,    "breakeven_price");
    assert_eq!(got.liquidation_price_est, exp.liquidation_price_est, "liquidation_price_est");

    let got_buf = got.liquidation_buffer_pct.expect("liq_buffer should be Some");
    let exp_buf = exp.liquidation_buffer_pct.expect("fixture must include liq_buffer");
    assert_eq!(got_buf, exp_buf, "liquidation_buffer_pct");

    // This fixture triggers HIGH LEVERAGE (40x > 20x) and LARGE POSITION warnings
    assert_eq!(got.warnings.len(), 2, "expected 2 warnings: {:?}", got.warnings);
    assert!(
        got.warnings.iter().any(|w| w.contains("LARGE POSITION")),
        "expected LARGE POSITION warning: {:?}",
        got.warnings
    );
    assert!(
        got.warnings.iter().any(|w| w.contains("HIGH LEVERAGE")),
        "expected HIGH LEVERAGE warning: {:?}",
        got.warnings
    );
}

// ═════════════════════════════════════════════════════════════════════════════
// P2 — Determinism lock: property-based sanity test
// ═════════════════════════════════════════════════════════════════════════════

#[test]
fn test_property_loss_at_stop_bounded_by_budget() {
    // For any valid LONG input, total_loss_at_stop <= risk_budget.
    // +$0.01 tolerance: floor truncation on units means actual loss is
    // strictly <= budget. The $0.01 accounts for the maximum rounding
    // gap: 1 unit-of-least-precision × entry_px.
    let hundred_k = Decimal::from(100_000u32);

    for entry in [50_000u32, 100_000, 110_000, 200_000].map(Decimal::from) {
        for stop_offset in [100u32, 500, 1000, 5000].map(Decimal::from) {
            for budget in [100u32, 500, 1000].map(Decimal::from) {
                let req = CalcRequest {
                    equity_usdc:      dec!(1000000), // large equity to avoid LARGE POSITION noise
                    risk_budget_usdc: budget,
                    entry_px:         entry,
                    stop_px:          entry - stop_offset,
                    direction:        Direction::Long,
                    fee_bps:          dec!(35),
                    slippage_bps:     dec!(10),
                    leverage:         Some(10),
                    sz_decimals:      Some(5),
                };
                let got = calculate(&req);
                if got.units > Decimal::ZERO {
                    let combined_bps = req.fee_bps + req.slippage_bps;
                    let price_loss = got.stop_distance * got.units;
                    let exit_cost  = got.notional_usdc * combined_bps / hundred_k;
                    let total_loss = price_loss + exit_cost;
                    assert!(
                        total_loss <= budget + dec!(0.01),
                        "loss {total_loss} > budget {budget} for entry={entry} offset={stop_offset}"
                    );
                }
            }
        }
    }
}

// ═════════════════════════════════════════════════════════════════════════════
// P3 — Liquidation guardrail clarity tests
// ═════════════════════════════════════════════════════════════════════════════

#[test]
fn test_negative_liq_buffer_triggers_danger_warning() {
    // At 50x: imf=2%, mmf=1%. liq_px = 110000 × (1 − 0.02 + 0.01) = 108900.
    // Stop at 108000 is BELOW liq_px → buffer is negative → DANGER fires.
    let req = CalcRequest {
        equity_usdc:      dec!(100000),
        risk_budget_usdc: dec!(100),
        entry_px:         dec!(110000),
        stop_px:          dec!(108000),
        direction:        Direction::Long,
        fee_bps:          dec!(35),
        slippage_bps:     dec!(10),
        leverage:         Some(50),
        sz_decimals:      Some(5),
    };
    let got = calculate(&req);
    assert!(
        got.warnings.iter().any(|w| w.contains("DANGER")),
        "expected DANGER warning for negative liq buffer: {:?}",
        got.warnings
    );
    assert!(
        got.liquidation_buffer_pct.unwrap() < Decimal::ZERO,
        "liq buffer should be negative, got: {:?}",
        got.liquidation_buffer_pct
    );
}

#[test]
fn test_leverage_above_max_skips_liq_estimate() {
    // leverage=51 exceeds BTC_MAX_LEVERAGE=50 → liq fields should be None.
    let req = CalcRequest {
        equity_usdc:      dec!(100000),
        risk_budget_usdc: dec!(500),
        entry_px:         dec!(110000),
        stop_px:          dec!(109000),
        direction:        Direction::Long,
        fee_bps:          dec!(35),
        slippage_bps:     dec!(10),
        leverage:         Some(51),
        sz_decimals:      Some(5),
    };
    let got = calculate(&req);
    assert!(
        got.warnings.iter().any(|w| w.contains("INVALID") && w.contains("maximum")),
        "expected INVALID max leverage warning: {:?}",
        got.warnings
    );
    assert!(
        got.liquidation_price_est.is_none(),
        "liq_price_est should be None when leverage > max, got: {:?}",
        got.liquidation_price_est
    );
    assert!(
        got.liquidation_buffer_pct.is_none(),
        "liq_buffer_pct should be None when leverage > max, got: {:?}",
        got.liquidation_buffer_pct
    );
    // Position sizing itself should still work
    assert!(got.units > Decimal::ZERO, "units must still be positive");
    assert!(got.margin_required_est.is_some(), "margin should still compute");
}
