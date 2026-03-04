//! WebSocket streaming adapter for Hyperliquid public market data.
//!
//! Maintains a lock-free in-memory snapshot of BTC-PERP mark price and
//! top-of-book bid/ask via [`ArcSwapOption`]. The snapshot is cleared on
//! disconnect — stale data is never served.
//!
//! **Subscriptions:**
//! - `allMids` — extracts `data.mids.BTC` as `mark_px` (mid price, mark proxy)
//! - `bbo` (coin: BTC) — extracts best bid/ask from `data.bbo`
//!
//! **No business logic lives here.** No alerts. No risk math. No writes to risk_engine.

use std::collections::HashMap;
use std::str::FromStr;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use arc_swap::ArcSwapOption;
use futures_util::{SinkExt, StreamExt};
use rust_decimal::Decimal;
use serde_json::{json, Value};
use tokio_tungstenite::tungstenite::protocol::WebSocketConfig;
use tokio_tungstenite::tungstenite::Message;
use tracing::{error, info, warn};

use crate::derived::DerivedMetrics;

// -- Configuration ------------------------------------------------------------

const WS_URL: &str = "wss://api.hyperliquid.xyz/ws";
const BASE_RECONNECT_MS: u64 = 1_000;
const MAX_RECONNECT_MS: u64 = 30_000;
/// Maximum WebSocket frame size: 4 MB.
const MAX_FRAME_SIZE: usize = 4 * 1024 * 1024;
/// Snapshot staleness threshold (detection only).
const STALE_THRESHOLD_MS: u64 = 5_000;

// -- Public types -------------------------------------------------------------

/// Snapshot of mid prices for all perpetual assets from the allMids WS channel.
///
/// `mids` is wrapped in `Arc` so that cloning `AllMidsSnapshot` (which happens
/// when `ArcSwapOption` publishes a new guard) never copies the map — only the
/// `Arc` reference count is bumped.
#[derive(Debug, Clone)]
pub struct AllMidsSnapshot {
    /// Coin → mid-price string (preserves exchange precision, e.g. "110000.0").
    /// Shared read-only; updated atomically by replacing the outer `Arc`.
    pub mids: Arc<HashMap<String, String>>,
    /// Wall-clock instant of the last successful update.
    pub updated_at: Instant,
}

/// Point-in-time snapshot of live BTC market data.
/// Only published when all three price fields are present.
#[derive(Debug, Clone)]
pub struct LiveSnapshot {
    /// Mid price from `allMids` (mark proxy — not the exchange mark price).
    pub mark_px: Decimal,
    /// Best bid from `bbo` subscription.
    pub best_bid: Decimal,
    /// Best ask from `bbo` subscription.
    pub best_ask: Decimal,
    /// Instant of the last successful update.
    pub updated_at: Instant,
}

/// Shared state for the market WebSocket stream.
/// All reads are lock-free via [`ArcSwapOption`] and atomics.
pub struct MarketStreamState {
    /// Current snapshot. `None` when disconnected or before first full update.
    pub snapshot: ArcSwapOption<LiveSnapshot>,
    /// `true` while the WebSocket is connected and subscribed.
    pub connected: AtomicBool,
    /// Total valid message frames received across all sessions.
    pub messages_received: AtomicU64,
    /// Total JSON or Decimal parse failures across all sessions.
    pub parse_errors: AtomicU64,
    /// Total reconnect attempts (incremented before each connect_and_run).
    pub reconnect_count: AtomicU64,
    /// Human-readable reason for the most recent disconnect. `None` before first disconnect.
    pub last_disconnect_reason: ArcSwapOption<String>,
    /// Latest derived market intelligence. `None` before first complete snapshot.
    pub derived: ArcSwapOption<DerivedMetrics>,
    /// Latest all-mids snapshot. `None` before first allMids message is received.
    pub all_mids: ArcSwapOption<AllMidsSnapshot>,
}

impl MarketStreamState {
    pub fn new() -> Self {
        Self {
            snapshot: ArcSwapOption::empty(),
            connected: AtomicBool::new(false),
            messages_received: AtomicU64::new(0),
            parse_errors: AtomicU64::new(0),
            reconnect_count: AtomicU64::new(0),
            last_disconnect_reason: ArcSwapOption::empty(),
            derived: ArcSwapOption::empty(),
            all_mids: ArcSwapOption::empty(),
        }
    }
}

// -- Spawn entry point --------------------------------------------------------

/// Spawn the WebSocket stream as a background task.
/// Reconnects automatically on disconnect with exponential backoff.
pub fn spawn(state: Arc<MarketStreamState>) -> tokio::task::JoinHandle<()> {
    tokio::spawn(stream_loop(state))
}

// -- Internal: reconnect loop -------------------------------------------------

async fn stream_loop(state: Arc<MarketStreamState>) {
    let mut backoff_ms = BASE_RECONNECT_MS;

    loop {
        state.reconnect_count.fetch_add(1, Ordering::Relaxed);

        match connect_and_run(&state).await {
            Ok(()) => {
                // Clean close from server side; reset backoff.
                info!(event = "ws_clean_close", "WebSocket closed cleanly");
                state
                    .last_disconnect_reason
                    .store(Some(Arc::new("clean_close".to_string())));
                backoff_ms = BASE_RECONNECT_MS;
            }
            Err(e) => {
                let reason = format!("{e}");
                error!(event = "ws_error", error = %e, "WebSocket session failed");
                state
                    .last_disconnect_reason
                    .store(Some(Arc::new(reason)));
            }
        }

        // Mark disconnected and clear stale data.
        state.connected.store(false, Ordering::SeqCst);
        state.snapshot.store(None);
        state.derived.store(None);
        state.all_mids.store(None);
        crate::derived::reset_for_disconnect();

        info!(event = "ws_reconnect_wait", backoff_ms, "reconnecting");
        tokio::time::sleep(Duration::from_millis(backoff_ms)).await;
        backoff_ms = (backoff_ms * 2).min(MAX_RECONNECT_MS);
    }
}

// -- Internal: single connection lifecycle ------------------------------------

/// Partial state accumulated from individual channel updates.
/// A full snapshot is only published when all three fields are `Some`.
struct PartialSnapshot {
    mark_px: Option<Decimal>,
    best_bid: Option<Decimal>,
    best_ask: Option<Decimal>,
}

impl PartialSnapshot {
    fn new() -> Self {
        Self {
            mark_px: None,
            best_bid: None,
            best_ask: None,
        }
    }

    /// Try to produce a complete snapshot. Returns `None` if any field is missing.
    fn try_complete(&self) -> Option<LiveSnapshot> {
        match (self.mark_px, self.best_bid, self.best_ask) {
            (Some(mark), Some(bid), Some(ask)) => Some(LiveSnapshot {
                mark_px: mark,
                best_bid: bid,
                best_ask: ask,
                updated_at: Instant::now(),
            }),
            _ => None,
        }
    }
}

async fn connect_and_run(
    state: &Arc<MarketStreamState>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let ws_config = WebSocketConfig {
        max_frame_size: Some(MAX_FRAME_SIZE),
        ..Default::default()
    };

    let (ws_stream, _response) =
        tokio_tungstenite::connect_async_with_config(WS_URL, Some(ws_config), false).await?;

    let (mut write, mut read) = ws_stream.split();

    info!(event = "ws_connected", url = WS_URL, "WebSocket connected");

    // Subscribe to allMids (mark/mid price for all coins).
    let sub_mids = json!({
        "method": "subscribe",
        "subscription": { "type": "allMids" }
    });
    write
        .send(Message::Text(sub_mids.to_string()))
        .await?;

    // Subscribe to BTC BBO (best bid/offer).
    let sub_bbo = json!({
        "method": "subscribe",
        "subscription": { "type": "bbo", "coin": "BTC" }
    });
    write
        .send(Message::Text(sub_bbo.to_string()))
        .await?;

    // Mark connected only after subscriptions are sent.
    state.connected.store(true, Ordering::SeqCst);
    info!(event = "ws_subscribed", "subscribed to allMids + BTC bbo");

    let mut partial = PartialSnapshot::new();

    while let Some(msg_result) = read.next().await {
        match msg_result {
            Ok(Message::Text(text)) => {
                state.messages_received.fetch_add(1, Ordering::Relaxed);
                handle_text_message(state, &mut partial, &text);
                check_staleness(state);
            }
            Ok(Message::Ping(data)) => {
                if let Err(e) = write.send(Message::Pong(data)).await {
                    warn!(event = "ws_pong_failed", error = %e, "failed to send pong");
                    break;
                }
            }
            Ok(Message::Close(_)) => {
                info!(event = "ws_server_close", "server sent close frame");
                break;
            }
            Err(e) => {
                error!(event = "ws_read_error", error = %e, "read error");
                break;
            }
            _ => {
                // Binary, Pong, Frame — ignore.
            }
        }
    }

    Ok(())
}

// -- Internal: message dispatch -----------------------------------------------

fn handle_text_message(
    state: &Arc<MarketStreamState>,
    partial: &mut PartialSnapshot,
    text: &str,
) {
    let msg: Value = match serde_json::from_str(text) {
        Ok(v) => v,
        Err(e) => {
            state.parse_errors.fetch_add(1, Ordering::Relaxed);
            warn!(event = "ws_json_parse_error", error = %e, "invalid JSON from WebSocket");
            return;
        }
    };

    let channel = match msg.get("channel").and_then(|v| v.as_str()) {
        Some(c) => c,
        None => return, // Not a channel message (e.g. subscription ack).
    };

    match channel {
        "allMids" => handle_all_mids(state, partial, &msg),
        "bbo" => handle_bbo(state, partial, &msg),
        _ => {} // Unknown channel — ignore.
    }
}

fn handle_all_mids(
    state: &Arc<MarketStreamState>,
    partial: &mut PartialSnapshot,
    msg: &Value,
) {
    let btc_mid_str = match msg.pointer("/data/mids/BTC").and_then(|v| v.as_str()) {
        Some(s) => s,
        None => return, // BTC not in mids (shouldn't happen, but safe).
    };

    let mid = match Decimal::from_str(btc_mid_str) {
        Ok(d) => d,
        Err(e) => {
            state.parse_errors.fetch_add(1, Ordering::Relaxed);
            warn!(event = "ws_decimal_parse_error", field = "allMids.BTC", error = %e);
            return;
        }
    };

    partial.mark_px = Some(mid);

    // Cache the full mids map for /api/market/all-mids.
    // Wrap in Arc so that cloning AllMidsSnapshot only bumps the reference count.
    if let Some(mids_obj) = msg.pointer("/data/mids").and_then(|v| v.as_object()) {
        let mids: HashMap<String, String> = mids_obj
            .iter()
            .filter_map(|(k, v)| v.as_str().map(|s| (k.clone(), s.to_owned())))
            .collect();
        state.all_mids.store(Some(Arc::new(AllMidsSnapshot {
            mids:       Arc::new(mids),
            updated_at: Instant::now(),
        })));
    }

    maybe_publish(state, partial);
}

fn handle_bbo(
    state: &Arc<MarketStreamState>,
    partial: &mut PartialSnapshot,
    msg: &Value,
) {
    let bbo = match msg.pointer("/data/bbo").and_then(|v| v.as_array()) {
        Some(arr) if arr.len() >= 2 => arr,
        _ => return,
    };

    let bid_str = match bbo[0].get("px").and_then(|v| v.as_str()) {
        Some(s) => s,
        None => return,
    };
    let ask_str = match bbo[1].get("px").and_then(|v| v.as_str()) {
        Some(s) => s,
        None => return,
    };

    let bid = match Decimal::from_str(bid_str) {
        Ok(d) => d,
        Err(e) => {
            state.parse_errors.fetch_add(1, Ordering::Relaxed);
            warn!(event = "ws_decimal_parse_error", field = "bbo.bid", error = %e);
            return;
        }
    };
    let ask = match Decimal::from_str(ask_str) {
        Ok(d) => d,
        Err(e) => {
            state.parse_errors.fetch_add(1, Ordering::Relaxed);
            warn!(event = "ws_decimal_parse_error", field = "bbo.ask", error = %e);
            return;
        }
    };

    partial.best_bid = Some(bid);
    partial.best_ask = Some(ask);
    maybe_publish(state, partial);
}

/// Publish a full snapshot if all three fields are present.
/// Never publishes partial state. Delegates derived computation to [`crate::derived::compute_from_snapshot`].
fn maybe_publish(state: &Arc<MarketStreamState>, partial: &PartialSnapshot) {
    if let Some(snap) = partial.try_complete() {
        let derived = crate::derived::compute_from_snapshot(&snap);
        state.snapshot.store(Some(Arc::new(snap)));
        state.derived.store(Some(Arc::new(derived)));
    }
}

/// Phase 3 — Snapshot staleness detection (not enforcement).
/// Logs a warning if the stream is connected but the snapshot is older than
/// `STALE_THRESHOLD_MS`. Does NOT clear the snapshot — that is the caller's
/// or reconnect loop's responsibility.
fn check_staleness(state: &Arc<MarketStreamState>) {
    if !state.connected.load(Ordering::Relaxed) {
        return;
    }
    let age_ms = match state.snapshot.load().as_ref() {
        Some(s) => s.updated_at.elapsed().as_millis() as u64,
        None => return, // No snapshot yet — nothing to check.
    };
    if age_ms > STALE_THRESHOLD_MS {
        warn!(
            event = "stale_snapshot",
            age_ms,
            threshold_ms = STALE_THRESHOLD_MS,
            "snapshot age exceeds staleness threshold"
        );
    }
}
