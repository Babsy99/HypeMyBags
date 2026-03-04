//! Shared application state and configuration.
//!
//! ## Alert re-arm state machine
//!
//! Each alert key maintains an independent phase:
//!
//! ```text
//! Idle     + breach → Fire → Fired { at }
//! Fired    + breach → Suppress
//! Fired    + clear  → Cooldown { at }
//! Cooldown + expired + breach → Fire → Fired { at }
//! Cooldown + expired + clear  → Idle
//! Cooldown + not expired      → Suppress
//! ```
//!
//! Cooldown duration is configurable for testability.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use dashmap::DashMap;
use rust_decimal::Decimal;
use rust_decimal::prelude::*;
use tokio::sync::Mutex;

use hype_client::{ClearinghouseState, HypeClient};

use crate::market_stream::MarketStreamState;

// ─── AppState ─────────────────────────────────────────────────────────────────

pub struct AppState {
    pub hype_client:   Arc<HypeClient>,
    pub alert_state:   Arc<Mutex<AlertState>>,
    pub config:        Arc<AppConfig>,
    pub started_at:    Instant,
    pub market_stream: Arc<MarketStreamState>,
    /// Per-address clearing-house state cache (TTL managed by background sweep).
    pub address_cache: DashMap<String, (ClearinghouseState, Instant)>,
}

// ─── Alert state machine ──────────────────────────────────────────────────────

/// Default cooldown duration: 60 seconds.
pub const DEFAULT_COOLDOWN_SECS: u64 = 60;

/// Phase of a single alert key.
#[derive(Debug, Clone)]
#[allow(dead_code)] // `Fired::at` is retained for observability / future use.
enum AlertPhase {
    /// No recent activity — ready to fire.
    Idle,
    /// Alert was fired at `at`. Subsequent breaches are suppressed until cleared.
    Fired { at: Instant },
    /// Breach cleared; waiting for cooldown to expire before re-arming.
    Cooldown { at: Instant },
}

/// Action returned by `AlertState::evaluate()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlertAction {
    /// Caller should fire the alert.
    Fire,
    /// Alert is suppressed (recently fired or in cooldown).
    Suppress,
    /// No breach — nothing to do.
    Noop,
}

pub struct AlertState {
    /// Per-key phase tracking.
    phases: HashMap<String, AlertPhase>,
    /// Cooldown duration (configurable for tests).
    cooldown: Duration,
}

impl Default for AlertState {
    fn default() -> Self {
        Self {
            phases:   HashMap::new(),
            cooldown: Duration::from_secs(DEFAULT_COOLDOWN_SECS),
        }
    }
}

impl AlertState {
    /// Create with a custom cooldown duration (useful for testing).
    #[cfg(test)]
    pub fn with_cooldown(cooldown: Duration) -> Self {
        Self {
            phases: HashMap::new(),
            cooldown,
        }
    }

    /// Evaluate an alert key and return the action the caller should take.
    ///
    /// - `key`:      unique identifier for the alert (e.g. "funding_rate").
    /// - `breached`: true if the condition is currently breaching its threshold.
    ///
    /// The caller must only fire the webhook when this returns `AlertAction::Fire`.
    pub fn evaluate(&mut self, key: &str, breached: bool) -> AlertAction {
        let now = Instant::now();
        let phase = self.phases.get(key).cloned().unwrap_or(AlertPhase::Idle);

        let (next, action) = match phase {
            AlertPhase::Idle => {
                if breached {
                    (AlertPhase::Fired { at: now }, AlertAction::Fire)
                } else {
                    (AlertPhase::Idle, AlertAction::Noop)
                }
            }
            AlertPhase::Fired { .. } => {
                if breached {
                    // Sustained breach — suppress duplicate.
                    (phase, AlertAction::Suppress)
                } else {
                    // Breach cleared — enter cooldown.
                    (AlertPhase::Cooldown { at: now }, AlertAction::Suppress)
                }
            }
            AlertPhase::Cooldown { at } => {
                if now.duration_since(at) >= self.cooldown {
                    // Cooldown expired — re-arm.
                    if breached {
                        (AlertPhase::Fired { at: now }, AlertAction::Fire)
                    } else {
                        (AlertPhase::Idle, AlertAction::Noop)
                    }
                } else {
                    // Still cooling down.
                    (phase, AlertAction::Suppress)
                }
            }
        };

        self.phases.insert(key.to_string(), next);
        action
    }
}

// ─── AppConfig ────────────────────────────────────────────────────────────────

pub struct AppConfig {
    pub discord_webhook_url:   Option<String>,
    pub openclaw_webhook_url:  Option<String>,
    /// Alert when liquidation buffer < this percent (default 5.0).
    /// TODO: used once a live position feed is wired to the alert loop.
    #[allow(dead_code)]
    pub liq_buffer_warn_pct:   Decimal,
    /// Alert when hourly funding rate > this absolute value (default 0.0005).
    pub funding_warn_rate:     Decimal,
    /// Alert when spread/mid > this percent (default 0.05).
    pub spread_warn_pct:       Decimal,
    /// Alert when |HL-Binance|/Binance > this percent (default 0.5).
    pub dislocation_warn_pct:  Decimal,
}

impl AppConfig {
    pub fn from_env() -> Self {
        Self {
            discord_webhook_url:  std::env::var("DISCORD_WEBHOOK_URL").ok(),
            openclaw_webhook_url: std::env::var("OPENCLAW_WEBHOOK_URL").ok(),
            liq_buffer_warn_pct:  env_decimal("ALERT_LIQ_BUFFER_PCT",   "5.0"),
            funding_warn_rate:    env_decimal("ALERT_FUNDING_RATE",      "0.0005"),
            spread_warn_pct:      env_decimal("ALERT_SPREAD_PCT",        "0.05"),
            dislocation_warn_pct: env_decimal("ALERT_DISLOCATION_PCT",   "0.5"),
        }
    }
}

fn env_decimal(key: &str, default: &str) -> Decimal {
    std::env::var(key)
        .ok()
        .and_then(|v| Decimal::from_str(&v).ok())
        .unwrap_or_else(|| Decimal::from_str(default).unwrap())
}

// ─── Tests ────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// Helper: create an AlertState with a very short cooldown for testing.
    fn test_state(cooldown_ms: u64) -> AlertState {
        AlertState::with_cooldown(Duration::from_millis(cooldown_ms))
    }

    #[test]
    fn idle_breach_fires() {
        let mut s = test_state(1000);
        let action = s.evaluate("funding", true);
        assert_eq!(action, AlertAction::Fire, "idle + breach should fire");
    }

    #[test]
    fn sustained_breach_suppresses() {
        let mut s = test_state(1000);
        assert_eq!(s.evaluate("funding", true), AlertAction::Fire);
        // Second call with breach still active → suppress.
        assert_eq!(s.evaluate("funding", true), AlertAction::Suppress);
        // Third call too — still suppress.
        assert_eq!(s.evaluate("funding", true), AlertAction::Suppress);
    }

    #[test]
    fn no_breach_is_noop() {
        let mut s = test_state(1000);
        assert_eq!(s.evaluate("funding", false), AlertAction::Noop);
        // Still noop on repeated calls with no breach.
        assert_eq!(s.evaluate("funding", false), AlertAction::Noop);
    }

    #[test]
    fn breach_clear_breach_within_cooldown_suppresses() {
        let mut s = test_state(60_000); // 60s cooldown
        // Fire initial breach.
        assert_eq!(s.evaluate("spread", true), AlertAction::Fire);
        // Breach clears → transitions to Cooldown.
        assert_eq!(s.evaluate("spread", false), AlertAction::Suppress);
        // Breach again within cooldown → suppress (not re-armed yet).
        assert_eq!(s.evaluate("spread", true), AlertAction::Suppress);
    }

    #[test]
    fn cooldown_expires_then_breach_fires_again() {
        let mut s = test_state(10); // 10ms cooldown
        // Fire initial breach.
        assert_eq!(s.evaluate("dislocation", true), AlertAction::Fire);
        // Clear → enter cooldown.
        assert_eq!(s.evaluate("dislocation", false), AlertAction::Suppress);
        // Wait for cooldown to expire.
        std::thread::sleep(Duration::from_millis(20));
        // Breach again after cooldown → should fire (re-armed).
        assert_eq!(s.evaluate("dislocation", true), AlertAction::Fire);
    }
}
