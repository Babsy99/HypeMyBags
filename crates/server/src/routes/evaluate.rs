//! POST /api/position/evaluate — position health + risk evaluation.
//!
//! Combines:
//! - [`position_model::evaluate_position`] for P&L and liquidation metrics.
//! - [`position_evaluator::evaluate_risk`] for categorical risk classification.
//! - Live [`DerivedMetrics`] from the WebSocket stream for market context.
//!
//! Returns 503 when required live data is unavailable.

use std::str::FromStr;
use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use rust_decimal::Decimal;
use serde::Deserialize;
use serde_json::json;

use position_evaluator::{evaluate_risk, generate_regime_aware_narrative, MarketRegimeContext};
use position_model::{evaluate_position, PositionInput};
use position_scenarios::{LIQ_THRESHOLD_CRITICAL, LIQ_THRESHOLD_HIGH};
use risk_engine::liquidation::BTC_MAX_LEVERAGE;

use crate::derived::{SpreadRegime, VolatilityRegime};
use crate::error::AppError;
use crate::state::AppState;

// -- Request ------------------------------------------------------------------

/// Inbound request for position evaluation.
#[derive(Deserialize)]
pub struct PositionEvaluateRequest {
    /// Entry price of the position. Must be positive.
    pub entry_price: Decimal,
    /// Position size in base currency. Must be positive.
    pub size: Decimal,
    /// Leverage multiplier (1–50).
    pub leverage: Decimal,
    /// Optional stop-loss price.
    pub stop_price: Option<Decimal>,
    /// Override mark price. Falls back to live BTC snapshot if omitted.
    pub mark_price: Option<Decimal>,
}

// -- Validation ---------------------------------------------------------------

fn validation_error(error: &str, message: impl Into<String>) -> Response {
    (
        StatusCode::BAD_REQUEST,
        Json(json!({ "error": error, "message": message.into() })),
    )
        .into_response()
}

fn validate(req: &PositionEvaluateRequest) -> Result<(), Response> {
    if req.entry_price <= Decimal::ZERO {
        return Err(validation_error(
            "invalid_entry_price",
            "Entry price must be positive",
        ));
    }
    if req.size <= Decimal::ZERO {
        return Err(validation_error("invalid_size", "Size must be positive"));
    }
    let max = Decimal::from(BTC_MAX_LEVERAGE);
    if req.leverage < Decimal::ONE || req.leverage > max {
        return Err(validation_error(
            "invalid_leverage",
            format!("Leverage must be between 1 and {BTC_MAX_LEVERAGE}"),
        ));
    }
    if let Some(mp) = req.mark_price {
        if mp <= Decimal::ZERO {
            return Err(validation_error(
                "invalid_mark_price",
                "Mark price must be positive",
            ));
        }
    }
    Ok(())
}

// -- Handler ------------------------------------------------------------------

/// POST /api/position/evaluate
///
/// Evaluates a leveraged long position and classifies its risk level using
/// live market context (volatility regime, spread regime).
///
/// # Request
///
/// ```json
/// {
///   "entry_price": "65000",
///   "size": "0.1",
///   "leverage": "10",
///   "mark_price": "65200",
///   "stop_price": "60000"
/// }
/// ```
///
/// `mark_price` is optional — falls back to the live BTC snapshot when omitted.
/// `stop_price` is optional — `risk_to_capital` is `null` when omitted.
///
/// # Response (200)
///
/// ```json
/// {
///   "position": {
///     "unrealized_pnl": "20",
///     "pnl_percent": "0.003...",
///     "liquidation_price": "59100",
///     "liquidation_distance_abs": "6100",
///     "liquidation_distance_pct": "0.0935...",
///     "risk_to_capital": "0.0797..."
///   },
///   "risk": {
///     "liquidation_risk": "Low",
///     "volatility_risk": "Low",
///     "spread_risk": "Low",
///     "overall_risk": "Low"
///   }
/// }
/// ```
///
/// # Errors
///
/// | Status | Condition |
/// |--------|-----------|
/// | 400    | Invalid input (entry_price, size, leverage, mark_price) |
/// | 503    | No live snapshot (mark_price omitted) or no derived metrics |
pub async fn handler(
    State(state): State<Arc<AppState>>,
    Json(req): Json<PositionEvaluateRequest>,
) -> Result<Json<serde_json::Value>, Response> {
    validate(&req)?;

    // Resolve mark price: request field → live snapshot → 503.
    let mark_price = match req.mark_price {
        Some(mp) => mp,
        None => {
            let guard = state.market_stream.snapshot.load();
            match guard.as_ref() {
                Some(s) => s.mark_px,
                None => {
                    return Err(AppError::ServiceUnavailable(
                        "no live market snapshot available".into(),
                    )
                    .into_response());
                }
            }
        }
    };

    // Require derived metrics for market context.
    let derived_guard = state.market_stream.derived.load();
    let derived = match derived_guard.as_ref() {
        Some(d) => d,
        None => {
            return Err(AppError::ServiceUnavailable(
                "no derived metrics available".into(),
            )
            .into_response());
        }
    };

    // Convert regime enums to boolean flags.
    let volatility_high = derived.volatility_regime == VolatilityRegime::High;
    let spread_wide     = derived.spread_regime     == SpreadRegime::Wide;

    // Evaluate position health.
    let health = evaluate_position(&PositionInput {
        entry_price: req.entry_price,
        size:        req.size,
        leverage:    req.leverage,
        mark_price,
        stop_price:  req.stop_price,
    });

    // Evaluate risk classification.
    let liq_high     = Decimal::from_str(LIQ_THRESHOLD_HIGH).unwrap();
    let liq_critical = Decimal::from_str(LIQ_THRESHOLD_CRITICAL).unwrap();
    let evaluation   = evaluate_risk(&health, liq_high, liq_critical, volatility_high, spread_wide);
    let regime       = Some(MarketRegimeContext { high_volatility: volatility_high, wide_spread: spread_wide });
    let narrative    = generate_regime_aware_narrative(&evaluation, regime);

    Ok(Json(json!({
        "position": {
            "unrealized_pnl":          health.unrealized_pnl.normalize().to_string(),
            "pnl_percent":             health.pnl_percent.normalize().to_string(),
            "liquidation_price":       health.liquidation_price.normalize().to_string(),
            "liquidation_distance_abs": health.liquidation_distance_abs.normalize().to_string(),
            "liquidation_distance_pct": health.liquidation_distance_percent.normalize().to_string(),
            "risk_to_capital":          health.risk_to_stop_percent.map(|d| d.normalize().to_string()),
        },
        "risk": {
            "liquidation_risk": evaluation.liquidation_risk.to_string(),
            "volatility_risk":  evaluation.volatility_risk.to_string(),
            "spread_risk":      evaluation.spread_risk.to_string(),
            "overall_risk":     evaluation.overall_risk.to_string(),
        },
        "narrative_summary": narrative.summary.to_string(),
        "narrative_action":  narrative.recommended_action.map(str::to_string),
    })))
}

// -- Tests --------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::str::FromStr;
    use std::sync::Arc;
    use std::time::Instant;

    use crate::derived::{DerivedMetrics, MicroTrend, SpreadRegime, VolatilityRegime};
    use crate::market_stream::{LiveSnapshot, MarketStreamState};
    use crate::state::{AlertState, AppConfig, AppState};

    fn d(s: &str) -> Decimal {
        Decimal::from_str(s).unwrap()
    }

    fn make_state(market_stream: Arc<MarketStreamState>) -> Arc<AppState> {
        Arc::new(AppState {
            hype_client:   Arc::new(hype_client::HypeClient::new().unwrap()),
            alert_state:   Arc::new(tokio::sync::Mutex::new(AlertState::default())),
            config:        Arc::new(AppConfig::from_env()),
            started_at:    Instant::now(),
            market_stream,
            address_cache: dashmap::DashMap::new(),
        })
    }

    fn mock_snapshot(mark: &str) -> LiveSnapshot {
        let p = d(mark);
        LiveSnapshot {
            mark_px:    p,
            best_bid:   p - d("1"),
            best_ask:   p + d("1"),
            updated_at: Instant::now(),
        }
    }

    fn mock_derived(vol: VolatilityRegime, spread: SpreadRegime) -> DerivedMetrics {
        DerivedMetrics {
            mid_price:                  d("65200"),
            spread_bps:                 d("0.3"),
            spread_regime:              spread,
            short_term_volatility_bps:  d("2"),
            volatility_regime:          vol,
            micro_trend:                MicroTrend::Flat,
            computed_at:                Instant::now(),
        }
    }

    /// Happy path: snapshot + derived present, mark_price in request → 200.
    #[tokio::test]
    async fn success_returns_position_and_risk() {
        let stream = Arc::new(MarketStreamState::new());
        stream.snapshot.store(Some(Arc::new(mock_snapshot("65200"))));
        stream.derived.store(Some(Arc::new(mock_derived(
            VolatilityRegime::Normal,
            SpreadRegime::Normal,
        ))));

        let req = PositionEvaluateRequest {
            entry_price: d("65000"),
            size:        d("0.1"),
            leverage:    d("10"),
            stop_price:  Some(d("60000")),
            mark_price:  Some(d("65200")),
        };

        let result = handler(State(make_state(stream)), Json(req)).await;
        assert!(result.is_ok(), "expected Ok, got {:?}", result.err());

        let Json(body) = result.unwrap();
        assert!(body["position"]["liquidation_price"].is_string(), "missing liquidation_price");
        assert!(body["risk"]["overall_risk"].is_string(), "missing overall_risk");
        assert!(body["risk"]["liquidation_risk"].is_string(), "missing liquidation_risk");
        assert!(body["risk"]["volatility_risk"].is_string(), "missing volatility_risk");
        assert!(body["risk"]["spread_risk"].is_string(), "missing spread_risk");
    }

    /// No snapshot + no mark_price in request → 503.
    #[tokio::test]
    async fn missing_snapshot_returns_503() {
        let stream = Arc::new(MarketStreamState::new()); // snapshot is None

        // Store derived so it's not the derived that causes 503
        stream.derived.store(Some(Arc::new(mock_derived(
            VolatilityRegime::Normal,
            SpreadRegime::Normal,
        ))));

        let req = PositionEvaluateRequest {
            entry_price: d("65000"),
            size:        d("0.1"),
            leverage:    d("10"),
            stop_price:  None,
            mark_price:  None, // omitted → must fall back to snapshot
        };

        let result = handler(State(make_state(stream)), Json(req)).await;
        assert!(result.is_err(), "expected Err when no snapshot");
        assert_eq!(
            result.unwrap_err().status(),
            StatusCode::SERVICE_UNAVAILABLE,
        );
    }

    /// Critical liquidation scenario → narrative_summary present and Critical.
    ///
    /// Uses 10× leverage and a mark price just 1 % above the liquidation price
    /// (~91 k) so `liquidation_distance_percent` falls inside the critical
    /// threshold (≤ 3 %).
    #[tokio::test]
    async fn critical_case_includes_narrative_summary() {
        let stream = Arc::new(MarketStreamState::new());
        stream.derived.store(Some(Arc::new(mock_derived(
            VolatilityRegime::Normal,
            SpreadRegime::Normal,
        ))));

        // liq ≈ 91_000 for 10× at entry 100_000; mark at 91_000 × 1.01 ≈ 91_910
        // distance ≈ 910 / 91_910 ≈ 0.99 % — well below the 3 % critical threshold.
        let mark = d("91910");
        let req = PositionEvaluateRequest {
            entry_price: d("100000"),
            size:        d("0.1"),
            leverage:    d("10"),
            stop_price:  None,
            mark_price:  Some(mark),
        };

        let result = handler(State(make_state(stream)), Json(req)).await;
        assert!(result.is_ok(), "expected Ok, got {:?}", result.err());

        let Json(body) = result.unwrap();
        assert!(body["narrative_summary"].is_string(), "missing narrative_summary");
        assert_eq!(
            body["narrative_summary"].as_str().unwrap(),
            "Liquidation risk is imminent.",
            "expected Critical narrative",
        );
        assert_eq!(body["risk"]["overall_risk"].as_str().unwrap(), "Critical");
    }

    /// High liquidation risk + VolatilityRegime::High → regime-aware volatility narrative.
    ///
    /// Mark price is set ~6 % above the estimated liquidation price (~91 k) so
    /// `liquidation_distance_percent` ≈ 5.9 % — between the critical (3 %) and
    /// high (10 %) thresholds → `overall_risk = High`.  With high volatility the
    /// regime-aware function should override to the volatility-specific summary.
    #[tokio::test]
    async fn high_volatility_regime_overrides_narrative() {
        let stream = Arc::new(MarketStreamState::new());
        stream.derived.store(Some(Arc::new(mock_derived(
            VolatilityRegime::High,
            SpreadRegime::Normal,
        ))));

        // liq ≈ 91_000 for 10× at entry 100_000; mark 6 % above liq ≈ 96_460
        let req = PositionEvaluateRequest {
            entry_price: d("100000"),
            size:        d("0.1"),
            leverage:    d("10"),
            stop_price:  None,
            mark_price:  Some(d("96460")),
        };

        let result = handler(State(make_state(stream)), Json(req)).await;
        assert!(result.is_ok(), "expected Ok, got {:?}", result.err());

        let Json(body) = result.unwrap();
        assert_eq!(body["risk"]["overall_risk"].as_str().unwrap(), "High");
        assert_eq!(
            body["narrative_summary"].as_str().unwrap(),
            "High volatility is amplifying liquidation sensitivity.",
            "expected regime-aware volatility narrative",
        );
        assert!(body["narrative_action"].is_string(), "expected narrative_action to be present");
    }

    /// Snapshot present but no derived metrics → 503.
    #[tokio::test]
    async fn missing_derived_returns_503() {
        let stream = Arc::new(MarketStreamState::new());
        stream.snapshot.store(Some(Arc::new(mock_snapshot("65200"))));
        // derived is None (not stored)

        let req = PositionEvaluateRequest {
            entry_price: d("65000"),
            size:        d("0.1"),
            leverage:    d("10"),
            stop_price:  None,
            mark_price:  Some(d("65200")), // provide mark so snapshot isn't the issue
        };

        let result = handler(State(make_state(stream)), Json(req)).await;
        assert!(result.is_err(), "expected Err when no derived");
        assert_eq!(
            result.unwrap_err().status(),
            StatusCode::SERVICE_UNAVAILABLE,
        );
    }
}
