use std::sync::Arc;

use axum::{extract::State, response::IntoResponse, Json};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use tracing::{info, instrument, warn};

use crate::alerts::discord::send_discord_alert;
use crate::error::AppError;
use crate::state::{AlertAction, AppState};

#[derive(Deserialize)]
pub struct TestAlertRequest {
    /// Optional override webhook URL for this test (falls back to env config).
    pub webhook_url: Option<String>,
}

#[derive(Serialize)]
pub struct AlertTestResponse {
    pub fired:   Vec<String>,
    pub skipped: Vec<String>,
    pub errors:  Vec<String>,
}

/// POST /api/alerts/test
///
/// Fetches live market data, evaluates all alert conditions, and fires
/// any that breach their thresholds (subject to the re-arm state machine).
#[instrument(skip_all)]
pub async fn test_handler(
    State(state): State<Arc<AppState>>,
    Json(body): Json<TestAlertRequest>,
) -> Result<impl IntoResponse, AppError> {
    // Fetch snapshot (non-fatal if it fails)
    let snapshot = match state.hype_client.btc_snapshot().await {
        Ok(s)  => s,
        Err(e) => {
            warn!("alert test: market fetch failed: {e}");
            return Ok(Json(AlertTestResponse {
                fired:   vec![],
                skipped: vec![],
                errors:  vec![format!("market fetch failed: {e}")],
            }));
        }
    };

    let cfg = &state.config;
    let mut alert_state = state.alert_state.lock().await;

    let mut fired   = Vec::new();
    let mut skipped = Vec::new();
    let mut errors  = Vec::new();

    let hundred = Decimal::from(100u32);

    // Determine webhook URL
    let webhook = body.webhook_url
        .as_deref()
        .or(cfg.discord_webhook_url.as_deref());

    // ── Alert 1: Liquidation buffer (requires a position — skip in test) ─────
    // This alert is normally driven by an active position from a CalcResponse.
    // In the test endpoint, we simulate with a placeholder.
    skipped.push("liq_buffer (no active position in test)".to_string());

    // ── Alert 2: Funding rate ─────────────────────────────────────────────────
    {
        let rate     = snapshot.funding_rate.abs();
        let key      = "funding_rate";
        let breached = rate > cfg.funding_warn_rate;

        match alert_state.evaluate(key, breached) {
            AlertAction::Fire => {
                let sign_str = if snapshot.funding_rate > Decimal::ZERO { "+" } else { "-" };
                let msg = format!(
                    "🔴 **Funding Rate Alert** — BTC-PERP hourly rate is {sign_str}{rate:.6}\n\
                     Threshold: {:.6}",
                    cfg.funding_warn_rate
                );
                info!("{key} alert firing");
                match maybe_send(webhook, key, &msg).await {
                    Ok(_)  => fired.push(key.to_string()),
                    Err(e) => errors.push(format!("{key}: {e}")),
                }
            }
            AlertAction::Suppress => {
                skipped.push(format!("{key} (suppressed)"));
            }
            AlertAction::Noop => { /* no breach, nothing to do */ }
        }
    }

    // ── Alert 3: Spread ───────────────────────────────────────────────────────
    {
        let mid = (snapshot.best_bid + snapshot.best_ask) / Decimal::from(2u32);
        if mid > Decimal::ZERO {
            let spread_pct = snapshot.spread / mid * hundred;
            let key        = "spread";
            let breached   = spread_pct > cfg.spread_warn_pct;

            match alert_state.evaluate(key, breached) {
                AlertAction::Fire => {
                    let msg = format!(
                        "⚠️ **Spread Alert** — BTC-PERP spread is {spread_pct:.4}%\n\
                         Bid: {} / Ask: {} / Threshold: {:.4}%",
                        snapshot.best_bid, snapshot.best_ask, cfg.spread_warn_pct
                    );
                    info!("{key} alert firing");
                    match maybe_send(webhook, key, &msg).await {
                        Ok(_)  => fired.push(key.to_string()),
                        Err(e) => errors.push(format!("{key}: {e}")),
                    }
                }
                AlertAction::Suppress => {
                    skipped.push(format!("{key} (suppressed)"));
                }
                AlertAction::Noop => {}
            }
        }
    }

    // ── Alert 4: HL–Binance dislocation ──────────────────────────────────────
    {
        if let Some(disl) = snapshot.hl_binance_dislocation_pct {
            let key      = "dislocation";
            let breached = disl.abs() > cfg.dislocation_warn_pct;

            match alert_state.evaluate(key, breached) {
                AlertAction::Fire => {
                    let dir = if disl > Decimal::ZERO { "premium" } else { "discount" };
                    let msg = format!(
                        "📊 **Dislocation Alert** — HL mark is {disl:.4}% vs Binance spot ({dir})\n\
                         Mark: {} / Binance: {} / Threshold: ±{:.2}%",
                        snapshot.mark_px,
                        snapshot.binance_spot_px.unwrap_or(Decimal::ZERO),
                        cfg.dislocation_warn_pct,
                    );
                    info!("{key} alert firing");
                    match maybe_send(webhook, key, &msg).await {
                        Ok(_)  => fired.push(key.to_string()),
                        Err(e) => errors.push(format!("{key}: {e}")),
                    }
                }
                AlertAction::Suppress => {
                    skipped.push(format!("{key} (suppressed)"));
                }
                AlertAction::Noop => {}
            }
        }
    }

    // Also forward to OpenClaw webhook if configured
    if let Some(oc_url) = cfg.openclaw_webhook_url.as_deref() {
        if !fired.is_empty() {
            let summary = format!("HypeMyBags alerts: {}", fired.join(", "));
            if let Err(e) = send_discord_alert(oc_url, &summary).await {
                errors.push(format!("openclaw: {e}"));
            }
        }
    }

    info!(
        fired  = ?fired,
        skipped = ?skipped,
        errors  = ?errors,
        "alert test complete"
    );

    Ok(Json(AlertTestResponse { fired, skipped, errors }))
}

/// Send an alert to a webhook if a URL is provided; no-op if None.
async fn maybe_send(webhook: Option<&str>, _key: &str, message: &str) -> Result<(), String> {
    match webhook {
        Some(url) => send_discord_alert(url, message)
            .await
            .map_err(|e| e.to_string()),
        None => {
            info!("no webhook configured — alert message would be: {message}");
            Ok(())
        }
    }
}
