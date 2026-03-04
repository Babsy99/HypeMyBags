//! GET /api/market/all-mids — live mid prices for all perpetual assets.
//!
//! Reads from the in-memory `AllMidsSnapshot` maintained by the WebSocket
//! market stream. Returns 503 when no snapshot is available (stream offline
//! or not yet connected) or when the snapshot is older than
//! [`STALE_LIMIT_MS`] (stream connected but data has stopped flowing).

use std::sync::Arc;

use axum::{extract::State, response::IntoResponse, Json};
use serde_json::{json, Map, Value};

use crate::error::AppError;
use crate::state::AppState;

/// Age ceiling for the allMids snapshot.  Data older than this is treated as
/// stale and causes a 503 response, preventing callers from acting on prices
/// that may have diverged significantly from the live market.
const STALE_LIMIT_MS: u64 = 10_000;

/// GET /api/market/all-mids
///
/// Returns the latest mid prices for all perpetual assets received via the
/// live WebSocket `allMids` subscription.
///
/// # Response (200)
///
/// ```json
/// { "mids": { "BTC": "110000.0", "ETH": "3400.5", … }, "age_ms": 142 }
/// ```
///
/// # Errors
///
/// | Status | Condition |
/// |--------|-----------|
/// | 503    | WebSocket stream offline or not yet connected |
/// | 503    | Snapshot older than 10 seconds (stream stale) |
pub async fn handler(
    State(state): State<Arc<AppState>>,
) -> Result<impl IntoResponse, AppError> {
    match state.market_stream.all_mids.load_full() {
        Some(snapshot) => {
            let age_ms = snapshot.updated_at.elapsed().as_millis() as u64;

            // Reject stale data: if the snapshot has not been refreshed within
            // STALE_LIMIT_MS the stream is likely frozen or disconnected.
            if age_ms > STALE_LIMIT_MS {
                return Err(AppError::ServiceUnavailable(
                    "market stream stale".into(),
                ));
            }

            let mids: Map<String, Value> = snapshot
                .mids
                .iter()
                .map(|(k, v)| (k.clone(), Value::String(v.clone())))
                .collect();
            Ok(Json(json!({
                "mids":   mids,
                "age_ms": age_ms,
            })))
        }
        None => Err(AppError::ServiceUnavailable(
            "allMids stream not yet available".into(),
        )),
    }
}
