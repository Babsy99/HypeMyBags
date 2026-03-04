//! POST /api/position/scenarios — scenario grid evaluation across mark-price shocks.
//!
//! Sweeps a leveraged long position over a caller-supplied set of basis-point
//! shocks and returns per-row risk evaluations and narratives. All computation
//! is delegated to the pure `position_scenarios` crate; this module only handles
//! HTTP parsing, validation, and JSON serialisation.
//!
//! Returns 400 for invalid inputs (zero base mark, empty steps, shocks that
//! produce non-positive marks, bad leverage). Never touches the live stream.

use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use rust_decimal::Decimal;
use serde::Deserialize;
use serde_json::json;

use position_evaluator::MarketRegimeContext;
use position_model::PositionInput;
use position_scenarios::{evaluate_scenarios, ScenarioError, ScenarioSpec, ShockMode};
use risk_engine::liquidation::BTC_MAX_LEVERAGE;
use risk_engine::Direction;

use crate::state::AppState;

// -- Request DTOs -------------------------------------------------------------

fn default_direction() -> Direction {
    Direction::Long
}

/// Position fields (mark_price is not part of the request; base_mark_px is the anchor).
#[derive(Deserialize)]
pub struct PositionDto {
    pub entry_price: Decimal,
    pub size:        Decimal,
    pub leverage:    Decimal,
    pub stop_price:  Option<Decimal>,
    /// Trade direction. Defaults to `Long` when omitted (backward-compatible).
    #[serde(default = "default_direction")]
    pub direction:   Direction,
}

/// Optional market regime context supplied by the caller.
///
/// Strings must match exactly: `"High"` / `"Wide"` (case-sensitive).
/// Unrecognised values are treated as false.
#[derive(Deserialize)]
pub struct RegimeDto {
    pub volatility_regime: Option<String>,
    pub spread_regime:     Option<String>,
    #[allow(dead_code)]
    pub micro_trend:       Option<String>, // accepted but unused (evaluator doesn't consume it)
}

/// Full request body for `POST /api/position/scenarios`.
#[derive(Deserialize)]
pub struct ScenariosRequest {
    pub position:        PositionDto,
    /// Shock anchor (string-encoded Decimal, e.g. `"110000"`).
    pub base_mark_px:    Decimal,
    /// Ordered list of shocks in basis points, e.g. `[-200,-100,0,100,200]`.
    pub shock_steps_bps: Vec<i64>,
    /// Optional market regime context.
    pub regime:          Option<RegimeDto>,
}

// -- Validation ---------------------------------------------------------------

fn validation_error(error: &str, message: impl Into<String>) -> Response {
    (
        StatusCode::BAD_REQUEST,
        Json(json!({ "error": error, "message": message.into() })),
    )
        .into_response()
}

fn validate(req: &ScenariosRequest) -> Result<(), Response> {
    if req.position.entry_price <= Decimal::ZERO {
        return Err(validation_error("invalid_entry_price", "Entry price must be positive"));
    }
    if req.position.size <= Decimal::ZERO {
        return Err(validation_error("invalid_size", "Size must be positive"));
    }
    let max = Decimal::from(BTC_MAX_LEVERAGE);
    if req.position.leverage < Decimal::ONE || req.position.leverage > max {
        return Err(validation_error(
            "invalid_leverage",
            format!("Leverage must be between 1 and {BTC_MAX_LEVERAGE}"),
        ));
    }
    if req.base_mark_px <= Decimal::ZERO {
        return Err(validation_error("invalid_base_mark_px", "base_mark_px must be positive"));
    }
    if req.shock_steps_bps.is_empty() {
        return Err(validation_error("empty_steps", "shock_steps_bps must not be empty"));
    }
    Ok(())
}

// -- Regime parsing -----------------------------------------------------------

/// Convert optional `RegimeDto` into an optional `MarketRegimeContext`.
fn parse_regime(dto: Option<&RegimeDto>) -> Option<MarketRegimeContext> {
    dto.map(|r| MarketRegimeContext {
        high_volatility: r.volatility_regime.as_deref() == Some("High"),
        wide_spread:     r.spread_regime.as_deref()     == Some("Wide"),
    })
}

// -- Handler ------------------------------------------------------------------

/// POST /api/position/scenarios
///
/// Evaluates a leveraged long position across a mark-price shock grid.
///
/// # Request
///
/// ```json
/// {
///   "position":        { "entry_price": "65000", "size": "0.1", "leverage": "10" },
///   "base_mark_px":    "65000",
///   "shock_steps_bps": [-200, -100, -50, 0, 50, 100, 200],
///   "regime":          { "volatility_regime": "High", "spread_regime": "Normal" }
/// }
/// ```
///
/// # Response (200)
///
/// ```json
/// {
///   "base_mark_px": "65000",
///   "rows": [
///     {
///       "shock_bps": -200,
///       "mark_px":   "63700",
///       "risk_level": "Critical",
///       "flags":     { "liquidation_risk": "Critical", "volatility_risk": "Elevated", "spread_risk": "Low" },
///       "narrative_summary": "Liquidation risk is imminent.",
///       "narrative_action":  "Reduce leverage immediately or add margin."
///     }
///   ]
/// }
/// ```
///
/// # Errors
///
/// | Status | Condition |
/// |--------|-----------|
/// | 400    | Invalid position fields, zero/negative base_mark_px, empty steps, shock produces ≤0 mark |
pub async fn handler(
    State(_state): State<Arc<AppState>>,
    Json(req): Json<ScenariosRequest>,
) -> Result<Json<serde_json::Value>, Response> {
    validate(&req)?;

    let regime = parse_regime(req.regime.as_ref());

    // Build base position input. mark_price is overridden per scenario row
    // inside evaluate_scenarios; we pass base_mark_px as a safe placeholder.
    let position_input = PositionInput {
        entry_price: req.position.entry_price,
        size:        req.position.size,
        leverage:    req.position.leverage,
        mark_price:  req.base_mark_px,
        stop_price:  req.position.stop_price,
    };

    let spec = ScenarioSpec {
        shock_mode:      ShockMode::Percent,
        shock_steps_bps: req.shock_steps_bps,
        direction:       req.position.direction,
    };

    let grid = evaluate_scenarios(&position_input, req.base_mark_px, regime, &spec)
        .map_err(|e| match e {
            ScenarioError::InvalidBaseMark       => validation_error("invalid_base_mark_px", e.to_string()),
            ScenarioError::EmptySteps            => validation_error("empty_steps",          e.to_string()),
            ScenarioError::InvalidShockedMark(_) => validation_error("invalid_shocked_mark", e.to_string()),
        })?;

    let rows: Vec<serde_json::Value> = grid.rows.iter().map(|row| {
        json!({
            "shock_bps":        row.shock_bps,
            "mark_px":          row.mark_px.normalize().to_string(),
            "risk_level":       row.evaluation.overall_risk.to_string(),
            "flags": {
                "liquidation_risk": row.evaluation.liquidation_risk.to_string(),
                "volatility_risk":  row.evaluation.volatility_risk.to_string(),
                "spread_risk":      row.evaluation.spread_risk.to_string(),
            },
            "narrative_summary":    row.narrative_summary,
            "narrative_action":     row.narrative_action,
            // PnL and margin fields: null only in degenerate zero-size/zero-leverage cases
            "shock_pnl":            row.shock_pnl.map(|v| v.normalize().to_string()),
            "margin_remaining_est": row.margin_remaining_est.map(|v| v.normalize().to_string()),
        })
    }).collect();

    Ok(Json(json!({
        "base_mark_px": grid.base_mark_px.normalize().to_string(),
        "rows": rows,
    })))
}

// -- Tests --------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::str::FromStr;
    use std::sync::Arc;
    use std::time::Instant;

    use crate::market_stream::MarketStreamState;
    use crate::state::{AlertState, AppConfig, AppState};

    fn d(s: &str) -> Decimal {
        Decimal::from_str(s).unwrap()
    }

    fn make_state() -> Arc<AppState> {
        Arc::new(AppState {
            hype_client:   Arc::new(hype_client::HypeClient::new().unwrap()),
            alert_state:   Arc::new(tokio::sync::Mutex::new(AlertState::default())),
            config:        Arc::new(AppConfig::from_env()),
            started_at:    Instant::now(),
            market_stream: Arc::new(MarketStreamState::new()),
            address_cache: dashmap::DashMap::new(),
        })
    }

    fn valid_request() -> ScenariosRequest {
        ScenariosRequest {
            position: PositionDto {
                entry_price: d("65000"),
                size:        d("0.1"),
                leverage:    d("10"),
                stop_price:  None,
                direction:   Direction::Long,
            },
            base_mark_px:    d("65000"),
            shock_steps_bps: vec![-200, -100, -50, 0, 50, 100, 200],
            regime:          None,
        }
    }

    /// 7 shock steps → 7 rows, each with required fields.
    #[tokio::test]
    async fn success_case_returns_7_rows() {
        let result = handler(State(make_state()), Json(valid_request())).await;
        assert!(result.is_ok(), "expected Ok, got {:?}", result.err());

        let Json(body) = result.unwrap();
        let rows = body["rows"].as_array().expect("rows must be an array");
        assert_eq!(rows.len(), 7, "expected 7 rows for 7 shock steps");

        for (i, row) in rows.iter().enumerate() {
            assert!(row["shock_bps"].is_number(),  "row {i}: shock_bps missing");
            assert!(row["mark_px"].is_string(),    "row {i}: mark_px missing");
            assert!(row["risk_level"].is_string(), "row {i}: risk_level missing");
            assert!(row["flags"].is_object(),      "row {i}: flags missing");
            assert!(row["narrative_summary"].is_string(), "row {i}: narrative_summary missing");
            // New fields: shock_pnl and margin_remaining_est must be present (non-null for valid inputs)
            assert!(row["shock_pnl"].is_string(),
                "row {i}: shock_pnl must be a string (valid position has size > 0)");
            assert!(row["margin_remaining_est"].is_string(),
                "row {i}: margin_remaining_est must be a string (valid position has leverage > 0)");
        }
        assert!(body["base_mark_px"].is_string(), "base_mark_px missing from response");
    }

    /// base_mark_px = 0 → 400 Bad Request.
    #[tokio::test]
    async fn invalid_base_mark_rejected() {
        let mut req = valid_request();
        req.base_mark_px = d("0");

        let result = handler(State(make_state()), Json(req)).await;
        assert!(result.is_err(), "expected Err for zero base_mark_px");
        assert_eq!(result.unwrap_err().status(), StatusCode::BAD_REQUEST);
    }

    /// Empty shock_steps_bps → 400 Bad Request.
    #[tokio::test]
    async fn empty_steps_rejected() {
        let mut req = valid_request();
        req.shock_steps_bps = vec![];

        let result = handler(State(make_state()), Json(req)).await;
        assert!(result.is_err(), "expected Err for empty steps");
        assert_eq!(result.unwrap_err().status(), StatusCode::BAD_REQUEST);
    }

    /// Regression: shock_bps = 0 must produce identical risk_level, liquidation_risk,
    /// and narrative_summary as POST /api/position/evaluate for the same position.
    ///
    /// This test locks the single-source-of-truth contract: both endpoints share
    /// the same threshold constants (via `position_scenarios`) and the same
    /// evaluation path, so their outputs must never diverge at zero shock.
    #[tokio::test]
    async fn zero_shock_matches_evaluate_endpoint() {
        use crate::derived::{DerivedMetrics, MicroTrend, SpreadRegime, VolatilityRegime};
        use crate::market_stream::MarketStreamState;
        use crate::routes::evaluate::{
            handler as evaluate_handler, PositionEvaluateRequest,
        };

        // Helper: build AppState with a caller-supplied stream.
        fn make_state_with_stream(market_stream: Arc<MarketStreamState>) -> Arc<AppState> {
            Arc::new(AppState {
                hype_client:   Arc::new(hype_client::HypeClient::new().unwrap()),
                alert_state:   Arc::new(tokio::sync::Mutex::new(AlertState::default())),
                config:        Arc::new(AppConfig::from_env()),
                started_at:    Instant::now(),
                market_stream,
                address_cache: dashmap::DashMap::new(),
            })
        }

        // Shared stream: Normal/Normal regime; mark = 65_000.
        let stream = Arc::new(MarketStreamState::new());
        stream.derived.store(Some(Arc::new(DerivedMetrics {
            mid_price:                 d("65000"),
            spread_bps:                d("0.3"),
            spread_regime:             SpreadRegime::Normal,
            short_term_volatility_bps: d("2"),
            volatility_regime:         VolatilityRegime::Normal,
            micro_trend:               MicroTrend::Flat,
            computed_at:               Instant::now(),
        })));

        // ── /api/position/evaluate ────────────────────────────────────────
        let eval_req = PositionEvaluateRequest {
            entry_price: d("65000"),
            size:        d("0.1"),
            leverage:    d("10"),
            stop_price:  None,
            mark_price:  Some(d("65000")),
        };
        let Json(eval_body) = evaluate_handler(
            State(make_state_with_stream(stream.clone())),
            Json(eval_req),
        )
        .await
        .expect("evaluate must succeed");

        // ── /api/position/scenarios shock_bps = 0 ────────────────────────
        let scen_req = ScenariosRequest {
            position: PositionDto {
                entry_price: d("65000"),
                size:        d("0.1"),
                leverage:    d("10"),
                stop_price:  None,
                direction:   Direction::Long,
            },
            base_mark_px:    d("65000"),
            shock_steps_bps: vec![0],
            regime:          None, // no caller-supplied override → plain flags
        };
        let Json(scen_body) = handler(
            State(make_state_with_stream(stream.clone())),
            Json(scen_req),
        )
        .await
        .expect("scenarios must succeed");

        // overall_risk must match
        let eval_risk = eval_body["risk"]["overall_risk"].as_str().unwrap();
        let scen_risk = scen_body["rows"][0]["risk_level"].as_str().unwrap();
        assert_eq!(
            eval_risk, scen_risk,
            "overall_risk diverged: evaluate={eval_risk:?}  scenarios={scen_risk:?}",
        );

        // liquidation_risk must match
        let eval_liq_risk = eval_body["risk"]["liquidation_risk"].as_str().unwrap();
        let scen_liq_risk = scen_body["rows"][0]["flags"]["liquidation_risk"].as_str().unwrap();
        assert_eq!(
            eval_liq_risk, scen_liq_risk,
            "liquidation_risk diverged: evaluate={eval_liq_risk:?}  scenarios={scen_liq_risk:?}",
        );

        // narrative_summary must match
        let eval_narr = eval_body["narrative_summary"].as_str().unwrap();
        let scen_narr = scen_body["rows"][0]["narrative_summary"].as_str().unwrap();
        assert_eq!(
            eval_narr, scen_narr,
            "narrative_summary diverged: evaluate={eval_narr:?}  scenarios={scen_narr:?}",
        );
    }
}
