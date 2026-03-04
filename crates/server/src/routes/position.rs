use std::sync::Arc;

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::json;

use position_model::{evaluate_position, PositionInput};
use risk_engine::liquidation::BTC_MAX_LEVERAGE;

use crate::error::AppError;
use crate::state::AppState;

// -- Request/Response ---------------------------------------------------------

/// Inbound request for position health evaluation.
#[derive(Deserialize)]
pub struct PositionHealthRequest {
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

/// Position health response.
#[derive(Debug, Serialize)]
pub struct PositionResponse {
    pub unrealized_pnl: Decimal,
    pub pnl_percent: Decimal,
    pub liquidation_price: Decimal,
    pub liquidation_distance_abs: Decimal,
    pub liquidation_distance_pct: Decimal,
    pub risk_to_capital: Option<Decimal>,
}

// -- Validation ---------------------------------------------------------------

/// Build a structured 400 response: `{ "error": "...", "message": "..." }`.
fn validation_error(error: &str, message: impl Into<String>) -> Response {
    (
        StatusCode::BAD_REQUEST,
        Json(json!({ "error": error, "message": message.into() })),
    )
        .into_response()
}

fn validate(req: &PositionHealthRequest) -> Result<(), Response> {
    if req.entry_price <= Decimal::ZERO {
        return Err(validation_error(
            "invalid_entry_price",
            "Entry price must be positive",
        ));
    }
    if req.size <= Decimal::ZERO {
        return Err(validation_error(
            "invalid_size",
            "Size must be positive",
        ));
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

/// POST /api/position/health
///
/// Calculates real-time health metrics for a leveraged long position.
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
/// `mark_price` and `stop_price` are optional. When `mark_price` is omitted
/// the current BTC mark price from the live WebSocket stream is used;
/// returns 503 if no snapshot is available.
///
/// # Response (200)
///
/// ```json
/// {
///   "unrealized_pnl": "20",
///   "pnl_percent": "0.003076923076923076923",
///   "liquidation_price": "59100",
///   "liquidation_distance_abs": "6100",
///   "liquidation_distance_pct": "0.09355828220858895...",
///   "risk_to_capital": "0.07975460122699386..."
/// }
/// ```
///
/// # Errors
///
/// | Status | Condition |
/// |--------|-----------|
/// | 400    | Invalid input (leverage, size, entry_price, mark_price) |
/// | 503    | No live market snapshot and `mark_price` not provided |
pub async fn handler(
    State(state): State<Arc<AppState>>,
    Json(req): Json<PositionHealthRequest>,
) -> Result<Json<PositionResponse>, Response> {
    validate(&req)?;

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

    let input = PositionInput {
        entry_price: req.entry_price,
        size: req.size,
        leverage: req.leverage,
        mark_price,
        stop_price: req.stop_price,
    };

    let health = evaluate_position(&input);

    Ok(Json(PositionResponse {
        unrealized_pnl: health.unrealized_pnl,
        pnl_percent: health.pnl_percent,
        liquidation_price: health.liquidation_price,
        liquidation_distance_abs: health.liquidation_distance_abs,
        liquidation_distance_pct: health.liquidation_distance_percent,
        risk_to_capital: health.risk_to_stop_percent,
    }))
}

// -- Tests --------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::str::FromStr;
    use std::time::Instant;

    use crate::market_stream::MarketStreamState;
    use crate::state::{AlertState, AppConfig};

    fn d(s: &str) -> Decimal {
        Decimal::from_str(s).unwrap()
    }

    fn valid_request() -> PositionHealthRequest {
        PositionHealthRequest {
            entry_price: d("65000"),
            size: d("0.1"),
            leverage: d("10"),
            stop_price: Some(d("60000")),
            mark_price: Some(d("65200")),
        }
    }

    /// Valid request → 200 with all contract fields present.
    #[tokio::test]
    async fn success_returns_200_with_required_fields() {
        let market_stream = Arc::new(MarketStreamState::new());
        let state = Arc::new(AppState {
            hype_client: Arc::new(hype_client::HypeClient::new().unwrap()),
            alert_state: Arc::new(tokio::sync::Mutex::new(AlertState::default())),
            config: Arc::new(AppConfig::from_env()),
            started_at: Instant::now(),
            market_stream,
            address_cache: dashmap::DashMap::new(),
        });

        // mark_price provided in request → no live snapshot needed.
        let result = handler(State(state), Json(valid_request())).await;
        assert!(result.is_ok(), "expected Ok, got Err");

        let Json(resp) = result.unwrap();
        let json = serde_json::to_value(&resp).unwrap();

        for field in [
            "unrealized_pnl",
            "liquidation_price",
            "liquidation_distance_abs",
            "liquidation_distance_pct",
            "risk_to_capital",
        ] {
            assert!(json.get(field).is_some(), "missing field: {field}");
        }
    }

    /// leverage = 0 → 400.
    #[test]
    fn rejects_zero_leverage() {
        let mut req = valid_request();
        req.leverage = Decimal::ZERO;
        assert!(validate(&req).is_err());
    }

    /// size = -1 → 400.
    #[test]
    fn rejects_negative_size() {
        let mut req = valid_request();
        req.size = d("-1");
        assert!(validate(&req).is_err());
    }

    fn make_state(market_stream: Arc<MarketStreamState>) -> Arc<AppState> {
        Arc::new(AppState {
            hype_client: Arc::new(hype_client::HypeClient::new().unwrap()),
            alert_state: Arc::new(tokio::sync::Mutex::new(AlertState::default())),
            config: Arc::new(AppConfig::from_env()),
            started_at: Instant::now(),
            market_stream,
            address_cache: dashmap::DashMap::new(),
        })
    }

    /// No mark_price in request + live snapshot present → 200 with liq fields.
    #[tokio::test]
    async fn missing_mark_price_uses_live_snapshot() {
        use std::sync::Arc as StdArc;
        use crate::market_stream::LiveSnapshot;

        let market_stream = Arc::new(MarketStreamState::new());
        market_stream.snapshot.store(Some(StdArc::new(LiveSnapshot {
            mark_px: d("65200"),
            best_bid: d("65199"),
            best_ask: d("65201"),
            updated_at: Instant::now(),
        })));

        let req = PositionHealthRequest {
            entry_price: d("65000"),
            size: d("0.1"),
            leverage: d("10"),
            stop_price: None,
            mark_price: None,
        };

        let result = handler(State(make_state(market_stream)), Json(req)).await;
        assert!(result.is_ok(), "expected 200 when snapshot present");

        let Json(resp) = result.unwrap();
        let json = serde_json::to_value(&resp).unwrap();
        assert!(json.get("liquidation_price").is_some(), "missing field: liquidation_price");
        assert!(json.get("liquidation_distance_abs").is_some(), "missing field: liquidation_distance_abs");
    }

    /// No mark_price in request + no snapshot → 503.
    #[tokio::test]
    async fn missing_mark_price_and_no_snapshot_returns_503() {
        let market_stream = Arc::new(MarketStreamState::new()); // snapshot is None

        let req = PositionHealthRequest {
            entry_price: d("65000"),
            size: d("0.1"),
            leverage: d("10"),
            stop_price: None,
            mark_price: None,
        };

        let result = handler(State(make_state(market_stream)), Json(req)).await;
        assert!(result.is_err(), "expected Err when no snapshot");
        assert_eq!(result.unwrap_err().status(), StatusCode::SERVICE_UNAVAILABLE);
    }
}
