//! GET /api/market/live — live BTC market snapshot from WebSocket stream.

use std::sync::Arc;

use axum::{extract::State, response::IntoResponse, Json};
use rust_decimal::Decimal;
use serde_json::json;
use tracing::instrument;

use crate::error::AppError;
use crate::state::AppState;

/// GET /api/market/live
///
/// Returns a live BTC-PERP snapshot from the WebSocket stream.
/// Returns 503 if no snapshot is available (stream not connected or no data yet).
///
/// `mark_px` is the mid price from Hyperliquid `allMids` (mark proxy).
/// All decimal values are serialised as strings.
#[instrument(skip_all)]
pub async fn handler(
    State(state): State<Arc<AppState>>,
) -> Result<impl IntoResponse, AppError> {
    let guard = state.market_stream.snapshot.load();
    let snap = match guard.as_ref() {
        Some(s) => s,
        None => {
            return Err(AppError::ServiceUnavailable(
                "no market snapshot available".into(),
            ));
        }
    };

    let age_ms = snap.updated_at.elapsed().as_millis() as u64;

    let mid = (snap.best_bid + snap.best_ask) / Decimal::from(2u32);
    let spread_bps = if mid > Decimal::ZERO {
        let raw = (snap.best_ask - snap.best_bid) / mid * Decimal::from(10_000u32);
        raw.round_dp(2)
    } else {
        Decimal::ZERO
    };

    Ok(Json(json!({
        "mark_px":    snap.mark_px.normalize().to_string(),
        "best_bid":   snap.best_bid.normalize().to_string(),
        "best_ask":   snap.best_ask.normalize().to_string(),
        "spread_bps": spread_bps.normalize().to_string(),
        "age_ms":     age_ms,
    })))
}
