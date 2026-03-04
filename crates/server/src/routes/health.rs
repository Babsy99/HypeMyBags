use std::sync::Arc;

use axum::{extract::State, Json};
use serde_json::{json, Value};
use tracing::instrument;

use crate::state::AppState;

/// GET /api/health
///
/// Returns server health including market stream status and telemetry.
///
/// `market_stream_connected`: true while the WebSocket is connected and subscribed.
/// `market_snapshot_age_ms`: milliseconds since last snapshot update, or `null` if no snapshot.
/// `market_stream_metrics`: cumulative counters for messages, parse errors, reconnects.
#[instrument(skip_all)]
pub async fn handler(State(state): State<Arc<AppState>>) -> Json<Value> {
    use std::sync::atomic::Ordering;

    let uptime = state.started_at.elapsed().as_secs();

    let stream_connected = state
        .market_stream
        .connected
        .load(Ordering::Relaxed);

    let snapshot_age_ms: Option<u64> = state
        .market_stream
        .snapshot
        .load()
        .as_ref()
        .map(|s| s.updated_at.elapsed().as_millis() as u64);

    let messages_received = state.market_stream.messages_received.load(Ordering::Relaxed);
    let parse_errors = state.market_stream.parse_errors.load(Ordering::Relaxed);
    let reconnect_count = state.market_stream.reconnect_count.load(Ordering::Relaxed);
    let snapshot_present = state.market_stream.snapshot.load().is_some();

    Json(json!({
        "status":                    "ok",
        "version":                   env!("CARGO_PKG_VERSION"),
        "uptime_seconds":            uptime,
        "market_stream_connected":   stream_connected,
        "market_snapshot_age_ms":    snapshot_age_ms,
        "market_stream_metrics": {
            "messages_received": messages_received,
            "parse_errors":      parse_errors,
            "reconnect_count":   reconnect_count,
            "snapshot_present":  snapshot_present,
        },
    }))
}
