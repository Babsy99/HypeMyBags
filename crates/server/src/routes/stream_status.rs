//! GET /api/market/stream-status — isolated diagnostics for the WebSocket stream.

use std::sync::atomic::Ordering;
use std::sync::Arc;

use axum::{extract::State, Json};
use serde_json::{json, Value};
use tracing::instrument;

use crate::state::AppState;

/// GET /api/market/stream-status
///
/// Returns stream-layer diagnostics independent of business endpoints.
///
/// All values are atomic reads — no locks, no panics.
#[instrument(skip_all)]
pub async fn handler(State(state): State<Arc<AppState>>) -> Json<Value> {
    let connected = state
        .market_stream
        .connected
        .load(Ordering::Relaxed);

    let reconnect_count = state
        .market_stream
        .reconnect_count
        .load(Ordering::Relaxed);

    let messages_received = state
        .market_stream
        .messages_received
        .load(Ordering::Relaxed);

    let parse_errors = state
        .market_stream
        .parse_errors
        .load(Ordering::Relaxed);

    let snapshot_age_ms: Option<u64> = state
        .market_stream
        .snapshot
        .load()
        .as_ref()
        .map(|s| s.updated_at.elapsed().as_millis() as u64);

    let last_disconnect_reason: Option<String> = state
        .market_stream
        .last_disconnect_reason
        .load()
        .as_ref()
        .map(|s| s.as_ref().clone());

    Json(json!({
        "connected":              connected,
        "reconnect_count":        reconnect_count,
        "messages_received":      messages_received,
        "parse_errors":           parse_errors,
        "snapshot_age_ms":        snapshot_age_ms,
        "last_disconnect_reason": last_disconnect_reason,
    }))
}
