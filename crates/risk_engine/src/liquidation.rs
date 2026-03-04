//! Liquidation price estimation — pure, deterministic, Decimal-only.
//!
//! Provides a standalone helper for computing the estimated liquidation
//! price for isolated-margin positions. The same formula is used by
//! [`crate::calc::calculate`]; this module exists so downstream crates
//! can obtain a liquidation estimate without constructing a full
//! [`crate::types::CalcRequest`].

use rust_decimal::Decimal;

/// BTC maximum leverage (from contract specs). Used for MMF.
/// TODO: fetch per-asset from `meta.universe[i].maxLeverage` at runtime.
pub const BTC_MAX_LEVERAGE: u32 = 50;

/// Estimate the liquidation price for a **long** isolated-margin position.
///
/// Returns `None` if `leverage` is `0` or exceeds [`BTC_MAX_LEVERAGE`].
///
/// Formula: `entry_px × (1 − IMF + MMF)`
/// where `IMF = 1 / leverage`, `MMF = 1 / (2 × BTC_MAX_LEVERAGE)`.
///
/// This is the same formula used in [`crate::calc::calculate`] §5.
/// Deterministic: identical inputs always produce identical output.
pub fn estimate_liquidation_price(entry_px: Decimal, leverage: u32) -> Option<Decimal> {
    if leverage == 0 || leverage > BTC_MAX_LEVERAGE {
        return None;
    }
    let lev = Decimal::from(leverage);
    let imf = Decimal::ONE / lev;
    let mmf = Decimal::ONE / (Decimal::from(2u32) * Decimal::from(BTC_MAX_LEVERAGE));
    let liq_px = entry_px * (Decimal::ONE - imf + mmf);
    Some(liq_px.normalize())
}

/// Estimate the liquidation price for a **short** isolated-margin position.
///
/// Returns `None` if `leverage` is `0` or exceeds [`BTC_MAX_LEVERAGE`].
///
/// Formula: `entry_px × (1 + IMF − MMF)`
/// where `IMF = 1 / leverage`, `MMF = 1 / (2 × BTC_MAX_LEVERAGE)`.
///
/// Deterministic: identical inputs always produce identical output.
pub fn estimate_liquidation_price_short(entry_px: Decimal, leverage: u32) -> Option<Decimal> {
    if leverage == 0 || leverage > BTC_MAX_LEVERAGE {
        return None;
    }
    let lev = Decimal::from(leverage);
    let imf = Decimal::ONE / lev;
    let mmf = Decimal::ONE / (Decimal::from(2u32) * Decimal::from(BTC_MAX_LEVERAGE));
    let liq_px = entry_px * (Decimal::ONE + imf - mmf);
    Some(liq_px.normalize())
}

// -- Tests --------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn returns_none_for_zero_leverage() {
        assert_eq!(estimate_liquidation_price(Decimal::from(100_000u32), 0), None);
    }

    #[test]
    fn returns_none_above_max_leverage() {
        assert_eq!(estimate_liquidation_price(Decimal::from(100_000u32), 51), None);
    }

    #[test]
    fn returns_some_at_max_leverage() {
        assert!(estimate_liquidation_price(Decimal::from(100_000u32), 50).is_some());
    }

    #[test]
    fn liq_below_entry_for_long() {
        let entry = Decimal::from(100_000u32);
        let liq = estimate_liquidation_price(entry, 5).unwrap();
        assert!(liq < entry);
        assert!(liq > Decimal::ZERO);
    }

    #[test]
    fn deterministic_across_calls() {
        let a = estimate_liquidation_price(Decimal::from(85_000u32), 10);
        let b = estimate_liquidation_price(Decimal::from(85_000u32), 10);
        assert_eq!(a, b);
    }

    // -- SHORT liquidation price tests ----------------------------------------

    #[test]
    fn liq_above_entry_for_short() {
        let entry = Decimal::from(100_000u32);
        let liq = estimate_liquidation_price_short(entry, 10).unwrap();
        assert!(liq > entry, "SHORT liq must be above entry");
    }

    #[test]
    fn returns_none_for_zero_leverage_short() {
        assert_eq!(estimate_liquidation_price_short(Decimal::from(100_000u32), 0), None);
    }

    #[test]
    fn returns_none_above_max_leverage_short() {
        assert_eq!(estimate_liquidation_price_short(Decimal::from(100_000u32), 51), None);
    }

    #[test]
    fn long_and_short_liq_symmetric_about_entry() {
        // long_liq  = entry × (1 − IMF + MMF)
        // short_liq = entry × (1 + IMF − MMF)
        // long_liq + short_liq = entry × ((1 − IMF + MMF) + (1 + IMF − MMF))
        //                      = entry × 2            (symmetric)
        let entry    = Decimal::from(100_000u32);
        let leverage = 10u32;
        let long_liq  = estimate_liquidation_price(entry, leverage).unwrap();
        let short_liq = estimate_liquidation_price_short(entry, leverage).unwrap();
        let two_entry = entry * Decimal::from(2u32);
        assert_eq!(
            long_liq + short_liq,
            two_entry,
            "long_liq + short_liq must equal 2 × entry (symmetric)"
        );
    }
}
