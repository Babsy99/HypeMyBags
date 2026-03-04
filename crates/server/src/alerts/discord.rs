//! Discord webhook + OpenClaw alert sender.
//!
//! OpenClaw is treated as a webhook-compatible endpoint (same JSON schema as
//! Discord). Set OPENCLAW_WEBHOOK_URL to enable.
//!
//! Rate-limiting is enforced in the routes layer via AlertState.

use reqwest::Client;
use serde_json::json;
use tracing::debug;

static CLIENT: std::sync::OnceLock<Result<Client, String>> = std::sync::OnceLock::new();

/// Get the cached HTTP client, or initialize it once.
/// Returns `Err(String)` if the client builder fails (e.g. TLS init error).
fn http() -> Result<&'static Client, String> {
    CLIENT
        .get_or_init(|| {
            Client::builder()
                .timeout(std::time::Duration::from_secs(10))
                .user_agent("HypeMyBags-Alerts/0.1")
                .build()
                .map_err(|e| format!("alert HTTP client init failed: {e}"))
        })
        .as_ref()
        .map_err(|e| e.clone())
}

/// POST a Discord-style embed to `webhook_url`.
///
/// Both Discord webhooks and OpenClaw accept `{"content": "..."}`.
pub async fn send_discord_alert(webhook_url: &str, message: &str) -> Result<(), String> {
    debug!("sending alert to webhook: {message}");
    let body = json!({ "content": message });
    let resp = http()?
        .post(webhook_url)
        .json(&body)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        tracing::warn!("webhook returned {status}: {text}");
    }
    Ok(())
}
