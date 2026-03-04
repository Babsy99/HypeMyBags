//! Fixed-point rounding helpers.

use rust_decimal::Decimal;

/// Floor `x` to `scale` decimal places without floating-point.
///
/// ```text
/// floor_to_scale(0.47641734, 5)  →  0.47641   (truncates, never rounds up)
/// floor_to_scale(1.99999,    2)  →  1.99
/// floor_to_scale(-0.47641,   5)  →  -0.47641  (floor toward -∞)
/// ```
///
/// Safe for `scale` ≤ 19 (`10^19 < u64::MAX`).
pub fn floor_to_scale(x: Decimal, scale: u32) -> Decimal {
    // Clamp scale to 19 to prevent 10u64.pow(n) overflow.
    // 10^19 fits in u64; 10^20 does not.
    let scale = scale.min(19);
    let pow10 = Decimal::from(10u64.pow(scale));
    (x * pow10).floor() / pow10
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;

    #[test]
    fn truncates_not_rounds() {
        assert_eq!(floor_to_scale(dec!(0.476417341), 5), dec!(0.47641));
    }

    #[test]
    fn already_at_boundary() {
        assert_eq!(floor_to_scale(dec!(0.47641), 5), dec!(0.47641));
    }

    #[test]
    fn whole_number() {
        assert_eq!(floor_to_scale(dec!(5), 5), dec!(5));
    }

    #[test]
    fn negative_floors_toward_minus_inf() {
        assert_eq!(floor_to_scale(dec!(-0.476417), 5), dec!(-0.47642));
    }

    #[test]
    fn scale_zero() {
        assert_eq!(floor_to_scale(dec!(3.9), 0), dec!(3));
    }
}
