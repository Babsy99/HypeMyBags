use std::sync::Arc;

use axum::{extract::State, response::IntoResponse, Json};
use tracing::{error, instrument};

use crate::error::AppError;
use crate::state::AppState;

/// GET /api/market/btc
///
/// Returns a live BTC-PERP snapshot from Hyperliquid + Binance spot price.
/// All decimal values are serialised as strings.
#[instrument(skip_all)]
pub async fn handler(
    State(state): State<Arc<AppState>>,
) -> Result<impl IntoResponse, AppError> {
    state
        .hype_client
        .btc_snapshot()
        .await
        .map(Json)
        .map_err(|e| {
            error!(error = %e, "market fetch error");
            AppError::Internal(format!("market data unavailable: {e}"))
        })
}
