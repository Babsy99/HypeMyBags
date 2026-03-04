//! GET /api/market/derived — derived market intelligence from live stream.

use std::sync::Arc;

use axum::{extract::State, response::IntoResponse, Json};
use serde_json::json;
use tracing::instrument;

use crate::error::AppError;
use crate::state::AppState;

/// GET /api/market/derived
///
/// Returns derived analytics computed from the live WebSocket stream.
/// Returns 503 if no snapshot / derived metrics are available.
///
/// All decimal values are serialised as strings.
#[instrument(skip_all)]
pub async fn handler(
    State(state): State<Arc<AppState>>,
) -> Result<impl IntoResponse, AppError> {
    let guard = state.market_stream.derived.load();
    let derived = match guard.as_ref() {
        Some(d) => d,
        None => {
            return Err(AppError::ServiceUnavailable(
                "no derived metrics available".into(),
            ));
        }
    };

    let age_ms = derived.computed_at.elapsed().as_millis() as u64;

    Ok(Json(json!({
        "mid_price":                  derived.mid_price.normalize().to_string(),
        "spread_bps":                 derived.spread_bps.normalize().to_string(),
        "spread_regime":              derived.spread_regime,
        "short_term_volatility_bps":  derived.short_term_volatility_bps.normalize().to_string(),
        "volatility_regime":          derived.volatility_regime,
        "micro_trend":                derived.micro_trend,
        "age_ms":                     age_ms,
    })))
}
