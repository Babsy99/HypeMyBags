//! Derived market intelligence — read-only analytics computed from the live stream.
//!
//! **Isolation rules:**
//! - Does not modify the snapshot.
//! - Does not touch risk_engine.
//! - No alert triggering.
//! - No persistence.
//! - No background tasks.
//! - No blocking locks.

use std::collections::VecDeque;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use rust_decimal::Decimal;
use serde::Serialize;

use crate::market_stream::LiveSnapshot;

// -- Configuration ------------------------------------------------------------

/// Maximum number of mid prices retained in the rolling window.
const WINDOW_CAPACITY: usize = 200;
/// Number of recent samples used for short-term volatility.
const VOLATILITY_SAMPLES: usize = 50;
/// Number of recent samples used for micro-trend detection.
const TREND_SAMPLES: usize = 20;

// Spread regime thresholds (bps).
const SPREAD_TIGHT_THRESHOLD: u32 = 1;
const SPREAD_WIDE_THRESHOLD: u32 = 5;

// Volatility regime thresholds (bps).
const VOL_LOW_THRESHOLD: u32 = 1;
const VOL_HIGH_THRESHOLD: u32 = 5;

// -- Public types -------------------------------------------------------------

/// Point-in-time derived analytics computed from the live stream snapshot.
#[derive(Debug, Clone)]
pub struct DerivedMetrics {
    /// Current mid price (mark proxy from `allMids`).
    pub mid_price: Decimal,
    /// Spread in basis points: (ask - bid) / mid * 10000.
    pub spread_bps: Decimal,
    /// Spread classification.
    pub spread_regime: SpreadRegime,
    /// Short-term volatility in basis points (mean absolute delta).
    pub short_term_volatility_bps: Decimal,
    /// Volatility classification.
    pub volatility_regime: VolatilityRegime,
    /// Directional micro-trend from recent price action.
    pub micro_trend: MicroTrend,
    /// When these metrics were computed.
    pub computed_at: Instant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum SpreadRegime {
    Tight,
    Normal,
    Wide,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum VolatilityRegime {
    Low,
    Normal,
    High,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum MicroTrend {
    Up,
    Down,
    Flat,
}

// -- DerivedEngine (private implementation) -----------------------------------

/// Encapsulated engine for derived market intelligence.
///
/// Owns the rolling window buffer behind a [`Mutex`]. Thread-safe:
/// single writer (stream task), never contended in practice.
/// Not exposed outside this module — accessed only through the public API
/// functions below.
struct DerivedEngine {
    computer: Mutex<DerivedComputer>,
}

impl DerivedEngine {
    fn new() -> Self {
        Self {
            computer: Mutex::new(DerivedComputer::new()),
        }
    }

    fn compute_from_snapshot(&self, snapshot: &LiveSnapshot) -> DerivedMetrics {
        let mut computer = self.computer.lock().expect("derived lock poisoned");
        computer.update(snapshot)
    }

    fn reset(&self) {
        let mut computer = self.computer.lock().expect("derived lock poisoned");
        *computer = DerivedComputer::new();
    }
}

// -- Public API ---------------------------------------------------------------

/// Module-level engine instance. Initialised once on first call; lives for the
/// process lifetime. `OnceLock` is safe here: `DerivedEngine` is `Sync`
/// because it wraps `Mutex<DerivedComputer>`.
static ENGINE: OnceLock<DerivedEngine> = OnceLock::new();

/// Compute derived metrics from a live snapshot, updating the rolling window.
///
/// The sole public entry point for derived computation. All rolling-buffer
/// state is encapsulated inside this module — no derived state is held by the
/// caller.
pub fn compute_from_snapshot(snapshot: &LiveSnapshot) -> DerivedMetrics {
    ENGINE.get_or_init(DerivedEngine::new).compute_from_snapshot(snapshot)
}

/// Clear the rolling window on WebSocket disconnect.
///
/// Avoids mixing stale price history from a previous session with fresh data
/// after reconnect. Crate-private: only the stream adapter calls this.
/// No-op if the engine has never been initialised.
pub(crate) fn reset_for_disconnect() {
    if let Some(engine) = ENGINE.get() {
        engine.reset();
    }
}

// -- DerivedComputer (private) ------------------------------------------------

/// Internal stateful compute engine.
///
/// Maintains a fixed-size circular buffer of recent mid prices.
/// Not exposed outside this module — accessed only through [`DerivedEngine`].
struct DerivedComputer {
    mids: VecDeque<Decimal>,
}

impl DerivedComputer {
    fn new() -> Self {
        Self {
            mids: VecDeque::with_capacity(WINDOW_CAPACITY),
        }
    }

    /// Ingest a new snapshot and produce updated derived metrics.
    fn update(&mut self, snapshot: &LiveSnapshot) -> DerivedMetrics {
        // Rolling window: push new mid, evict oldest if over capacity.
        self.mids.push_back(snapshot.mark_px);
        if self.mids.len() > WINDOW_CAPACITY {
            self.mids.pop_front();
        }

        let mid = snapshot.mark_px;

        // Spread: (ask - bid) / mid * 10000
        let spread_bps = if mid.is_zero() {
            Decimal::ZERO
        } else {
            ((snapshot.best_ask - snapshot.best_bid) / mid * Decimal::from(10_000u32))
                .round_dp(2)
        };
        let spread_regime = classify_spread(spread_bps);

        // Volatility
        let short_term_volatility_bps = compute_volatility(&self.mids, VOLATILITY_SAMPLES);
        let volatility_regime = classify_volatility(short_term_volatility_bps);

        // Micro trend
        let micro_trend = compute_micro_trend(&self.mids, TREND_SAMPLES);

        DerivedMetrics {
            mid_price: mid,
            spread_bps,
            spread_regime,
            short_term_volatility_bps,
            volatility_regime,
            micro_trend,
            computed_at: Instant::now(),
        }
    }
}

// -- Internal helpers ---------------------------------------------------------

/// Mean absolute delta over the last `n` samples, expressed in basis points.
///
/// `vol_bps = mean(|mid[i] - mid[i-1]| / mid[i]) * 10000`
///
/// Returns `Decimal::ZERO` if fewer than 2 samples are available.
fn compute_volatility(mids: &VecDeque<Decimal>, n: usize) -> Decimal {
    let len = mids.len();
    if len < 2 {
        return Decimal::ZERO;
    }

    let start = if len > n { len - n } else { 0 };
    let window_len = len - start;
    if window_len < 2 {
        return Decimal::ZERO;
    }

    let mut sum = Decimal::ZERO;
    let mut count = 0u32;

    for i in (start + 1)..len {
        let prev = mids[i - 1];
        let curr = mids[i];
        if curr.is_zero() {
            continue;
        }
        let delta = (curr - prev).abs();
        sum += delta / curr;
        count += 1;
    }

    if count == 0 {
        return Decimal::ZERO;
    }

    (sum / Decimal::from(count) * Decimal::from(10_000u32)).round_dp(4)
}

/// Classify spread into regime buckets.
fn classify_spread(spread_bps: Decimal) -> SpreadRegime {
    if spread_bps < Decimal::from(SPREAD_TIGHT_THRESHOLD) {
        SpreadRegime::Tight
    } else if spread_bps <= Decimal::from(SPREAD_WIDE_THRESHOLD) {
        SpreadRegime::Normal
    } else {
        SpreadRegime::Wide
    }
}

/// Classify volatility into regime buckets.
fn classify_volatility(vol_bps: Decimal) -> VolatilityRegime {
    if vol_bps < Decimal::from(VOL_LOW_THRESHOLD) {
        VolatilityRegime::Low
    } else if vol_bps <= Decimal::from(VOL_HIGH_THRESHOLD) {
        VolatilityRegime::Normal
    } else {
        VolatilityRegime::High
    }
}

/// Compute micro-trend direction via simple linear regression.
///
/// Fits a line to the last `n` mid prices and classifies the slope
/// relative to mean price. Threshold: +/-0.5 bps per sample.
fn compute_micro_trend(mids: &VecDeque<Decimal>, n: usize) -> MicroTrend {
    let len = mids.len();
    if len < 2 {
        return MicroTrend::Flat;
    }

    let start = if len > n { len - n } else { 0 };
    let count = len - start;
    if count < 2 {
        return MicroTrend::Flat;
    }

    // Simple linear regression: y = a + b*x
    // slope b = (n*Sxy - Sx*Sy) / (n*Sx2 - (Sx)^2)
    let mut sum_x = Decimal::ZERO;
    let mut sum_y = Decimal::ZERO;
    let mut sum_xy = Decimal::ZERO;
    let mut sum_x2 = Decimal::ZERO;

    for (i, mid) in mids.range(start..).enumerate() {
        let x = Decimal::from(i as u32);
        let y = *mid;
        sum_x += x;
        sum_y += y;
        sum_xy += x * y;
        sum_x2 += x * x;
    }

    let n_dec = Decimal::from(count as u32);
    let denom = n_dec * sum_x2 - sum_x * sum_x;
    if denom.is_zero() {
        return MicroTrend::Flat;
    }

    let slope = (n_dec * sum_xy - sum_x * sum_y) / denom;

    // Normalize slope to bps relative to mean price.
    let mean_price = sum_y / n_dec;
    if mean_price.is_zero() {
        return MicroTrend::Flat;
    }

    let slope_bps = slope / mean_price * Decimal::from(10_000u32);
    let threshold = Decimal::new(5, 1); // 0.5

    if slope_bps > threshold {
        MicroTrend::Up
    } else if slope_bps < -threshold {
        MicroTrend::Down
    } else {
        MicroTrend::Flat
    }
}

// -- Tests --------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::str::FromStr;

    fn snap(mark: &str, bid: &str, ask: &str) -> LiveSnapshot {
        LiveSnapshot {
            mark_px: Decimal::from_str(mark).unwrap(),
            best_bid: Decimal::from_str(bid).unwrap(),
            best_ask: Decimal::from_str(ask).unwrap(),
            updated_at: Instant::now(),
        }
    }

    #[test]
    fn spread_regime_tight() {
        assert_eq!(classify_spread(Decimal::new(5, 1)), SpreadRegime::Tight); // 0.5 bps
    }

    #[test]
    fn spread_regime_normal() {
        assert_eq!(classify_spread(Decimal::from(1u32)), SpreadRegime::Normal);
        assert_eq!(classify_spread(Decimal::from(3u32)), SpreadRegime::Normal);
        assert_eq!(classify_spread(Decimal::from(5u32)), SpreadRegime::Normal);
    }

    #[test]
    fn spread_regime_wide() {
        assert_eq!(classify_spread(Decimal::new(51, 1)), SpreadRegime::Wide); // 5.1 bps
    }

    #[test]
    fn volatility_regime_low() {
        assert_eq!(classify_volatility(Decimal::new(5, 1)), VolatilityRegime::Low); // 0.5 bps
    }

    #[test]
    fn volatility_regime_normal() {
        assert_eq!(classify_volatility(Decimal::from(1u32)), VolatilityRegime::Normal);
        assert_eq!(classify_volatility(Decimal::from(5u32)), VolatilityRegime::Normal);
    }

    #[test]
    fn volatility_regime_high() {
        assert_eq!(classify_volatility(Decimal::new(51, 1)), VolatilityRegime::High); // 5.1 bps
    }

    #[test]
    fn volatility_zero_on_single_sample() {
        let mut mids = VecDeque::new();
        mids.push_back(Decimal::from(80000u32));
        assert_eq!(compute_volatility(&mids, 50), Decimal::ZERO);
    }

    #[test]
    fn volatility_zero_on_empty() {
        let mids = VecDeque::new();
        assert_eq!(compute_volatility(&mids, 50), Decimal::ZERO);
    }

    #[test]
    fn volatility_nonzero_on_movement() {
        let mut mids = VecDeque::new();
        mids.push_back(Decimal::from(80000u32));
        mids.push_back(Decimal::from(80010u32));
        mids.push_back(Decimal::from(79990u32));
        let vol = compute_volatility(&mids, 50);
        assert!(vol > Decimal::ZERO, "volatility should be > 0 with price movement");
    }

    #[test]
    fn volatility_respects_window_limit() {
        // Fill 10 samples with zero movement, then 3 with movement.
        // With n=3, only the last 3 should be considered.
        let mut mids = VecDeque::new();
        for _ in 0..10 {
            mids.push_back(Decimal::from(80000u32));
        }
        mids.push_back(Decimal::from(80010u32));
        mids.push_back(Decimal::from(80020u32));
        mids.push_back(Decimal::from(80030u32));

        let vol_full = compute_volatility(&mids, 100); // includes flat region
        let vol_tail = compute_volatility(&mids, 3);   // only moving region
        // Tail-only vol should be >= full-window vol (less dilution by flat region).
        assert!(vol_tail >= vol_full);
    }

    #[test]
    fn micro_trend_flat_insufficient_data() {
        let mids = VecDeque::new();
        assert_eq!(compute_micro_trend(&mids, 20), MicroTrend::Flat);

        let mut mids = VecDeque::new();
        mids.push_back(Decimal::from(80000u32));
        assert_eq!(compute_micro_trend(&mids, 20), MicroTrend::Flat);
    }

    #[test]
    fn micro_trend_up() {
        let mut mids = VecDeque::new();
        for i in 0..20u32 {
            mids.push_back(Decimal::from(80000u32 + i * 100));
        }
        assert_eq!(compute_micro_trend(&mids, 20), MicroTrend::Up);
    }

    #[test]
    fn micro_trend_down() {
        let mut mids = VecDeque::new();
        for i in 0..20u32 {
            mids.push_back(Decimal::from(80000u32 - i * 100));
        }
        assert_eq!(compute_micro_trend(&mids, 20), MicroTrend::Down);
    }

    #[test]
    fn micro_trend_flat_on_constant() {
        let mut mids = VecDeque::new();
        for _ in 0..20 {
            mids.push_back(Decimal::from(80000u32));
        }
        assert_eq!(compute_micro_trend(&mids, 20), MicroTrend::Flat);
    }

    #[test]
    fn computer_first_update() {
        let mut computer = DerivedComputer::new();
        let snapshot = snap("85000", "84999.5", "85000.5");
        let derived = computer.update(&snapshot);

        assert_eq!(derived.mid_price, Decimal::from(85000u32));
        assert!(derived.spread_bps > Decimal::ZERO);
        // Single sample -> volatility is 0, trend is flat.
        assert_eq!(derived.short_term_volatility_bps, Decimal::ZERO);
        assert_eq!(derived.volatility_regime, VolatilityRegime::Low);
        assert_eq!(derived.micro_trend, MicroTrend::Flat);
    }

    #[test]
    fn computer_window_bounded() {
        let mut computer = DerivedComputer::new();
        for i in 0..(WINDOW_CAPACITY + 50) {
            let px = 80000 + (i as u32);
            let px_str = px.to_string();
            let bid = (px - 1).to_string();
            let ask = (px + 1).to_string();
            computer.update(&snap(&px_str, &bid, &ask));
        }
        assert_eq!(computer.mids.len(), WINDOW_CAPACITY);
    }

    #[test]
    fn spread_zero_when_mid_zero() {
        let mut computer = DerivedComputer::new();
        let snapshot = snap("0", "0", "0");
        let derived = computer.update(&snapshot);
        assert_eq!(derived.spread_bps, Decimal::ZERO);
    }

    // -- Deterministic stability golden vectors ---------------------------

    /// Flat market: identical snapshots must produce exact deterministic output.
    #[test]
    fn golden_vector_flat_market() {
        let engine = DerivedEngine::new();

        // Feed 12 identical snapshots.
        for _ in 0..12 {
            engine.compute_from_snapshot(&LiveSnapshot {
                mark_px: Decimal::from(100_000u32),
                best_bid: Decimal::from(99_999u32),
                best_ask: Decimal::from(100_001u32),
                updated_at: Instant::now(),
            });
        }

        let result = engine.compute_from_snapshot(&LiveSnapshot {
            mark_px: Decimal::from(100_000u32),
            best_bid: Decimal::from(99_999u32),
            best_ask: Decimal::from(100_001u32),
            updated_at: Instant::now(),
        });

        // Exact values for a perfectly flat market.
        assert_eq!(result.mid_price, Decimal::from(100_000u32));
        assert_eq!(result.spread_bps, Decimal::new(20, 2)); // 0.20 bps
        assert_eq!(result.spread_regime, SpreadRegime::Tight);
        assert_eq!(result.short_term_volatility_bps, Decimal::ZERO);
        assert_eq!(result.volatility_regime, VolatilityRegime::Low);
        assert_eq!(result.micro_trend, MicroTrend::Flat);
    }

    /// Trending market: linearly increasing prices must yield Up trend + High vol.
    #[test]
    fn golden_vector_trending_market() {
        let engine = DerivedEngine::new();

        // 20 linearly increasing snapshots: 100000, 100100, 100200, ...
        let mut last = None;
        for i in 0..20u32 {
            let px = Decimal::from(100_000u32 + i * 100);
            last = Some(engine.compute_from_snapshot(&LiveSnapshot {
                mark_px: px,
                best_bid: px - Decimal::ONE,
                best_ask: px + Decimal::ONE,
                updated_at: Instant::now(),
            }));
        }

        let result = last.unwrap();
        assert_eq!(result.micro_trend, MicroTrend::Up);
        assert!(result.short_term_volatility_bps > Decimal::ZERO);
        assert_eq!(result.spread_regime, SpreadRegime::Tight);
        // ~9.9 bps per step → High volatility regime.
        assert_eq!(result.volatility_regime, VolatilityRegime::High);
    }

    /// Engine reset must clear rolling window and produce fresh-start behaviour.
    #[test]
    fn engine_reset_clears_state() {
        let engine = DerivedEngine::new();

        // Build up history with trending data.
        for i in 0..20u32 {
            let px = Decimal::from(80_000u32 + i * 100);
            engine.compute_from_snapshot(&LiveSnapshot {
                mark_px: px,
                best_bid: px - Decimal::ONE,
                best_ask: px + Decimal::ONE,
                updated_at: Instant::now(),
            });
        }

        // Reset.
        engine.reset();

        // First snapshot after reset: single sample → zero vol, flat trend.
        let result = engine.compute_from_snapshot(&LiveSnapshot {
            mark_px: Decimal::from(90_000u32),
            best_bid: Decimal::from(89_999u32),
            best_ask: Decimal::from(90_001u32),
            updated_at: Instant::now(),
        });

        assert_eq!(result.short_term_volatility_bps, Decimal::ZERO);
        assert_eq!(result.micro_trend, MicroTrend::Flat);
    }
}
