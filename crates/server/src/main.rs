//! HypeMyBags API server.
//!
//! Run: `cargo run -p server`
//! Env vars (all optional):
//!   PORT                    (default: 3000)
//!   DISCORD_WEBHOOK_URL
//!   OPENCLAW_WEBHOOK_URL
//!   ALERT_LIQ_BUFFER_PCT    (default: 5.0  — warn when buffer < this %)
//!   ALERT_FUNDING_RATE      (default: 0.0005 — warn when hourly rate > this)
//!   ALERT_SPREAD_PCT        (default: 0.05  — warn when spread/mid > this %)
//!   ALERT_DISLOCATION_PCT   (default: 0.5   — warn when |HL-Binance|/Binance > this %)

mod alerts;
mod derived;
mod error;
#[cfg(test)]
mod layer_checks;
mod market_stream;
mod routes;
#[cfg(feature = "soak")]
mod soak;
mod state;

use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::http::HeaderName;
use axum::{routing::{get, post}, Router};
use dashmap::DashMap;
use tower_http::cors::{Any, CorsLayer};
use tower_http::request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer};
use tower_http::services::{ServeDir, ServeFile};
use tower_http::trace::TraceLayer;
use tracing::info;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

use hype_client::HypeClient;

use crate::state::{AlertState, AppConfig, AppState};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Tracing
    tracing_subscriber::registry()
        .with(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .with(tracing_subscriber::fmt::layer())
        .init();

    // When built with --features soak, run the soak test suite and exit.
    #[cfg(feature = "soak")]
    {
        return soak::run().await.map_err(Into::into);
    }

    #[allow(unreachable_code)]
    let config = AppConfig::from_env();
    let port   = std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse::<u16>().ok())
        .unwrap_or(3000);

    // Startup config log — structured fields, no secrets leaked.
    info!(
        port               = port,
        discord_webhook    = config.discord_webhook_url.is_some(),
        openclaw_webhook   = config.openclaw_webhook_url.is_some(),
        liq_buffer_pct     = %config.liq_buffer_warn_pct,
        funding_rate_warn  = %config.funding_warn_rate,
        spread_warn_pct    = %config.spread_warn_pct,
        dislocation_pct    = %config.dislocation_warn_pct,
        version            = env!("CARGO_PKG_VERSION"),
        "HypeMyBags server starting"
    );

    let market_stream = Arc::new(market_stream::MarketStreamState::new());
    market_stream::spawn(market_stream.clone());

    let state = Arc::new(AppState {
        hype_client:   Arc::new(HypeClient::new()?),
        alert_state:   Arc::new(tokio::sync::Mutex::new(AlertState::default())),
        config:        Arc::new(config),
        started_at:    Instant::now(),
        market_stream,
        address_cache: DashMap::new(),
    });

    // Background sweep: evict stale address cache entries every 60s.
    {
        let sweep_state = state.clone();
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_secs(60));
            loop {
                interval.tick().await;
                sweep_state.address_cache.retain(|_, (_, ts)| ts.elapsed().as_secs() < 60);
            }
        });
    }

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    let x_request_id = HeaderName::from_static("x-request-id");

    // Middleware ordering: SetRequestId → TraceLayer → CORS → Router
    let app = Router::new()
        .route("/api/health",       get(routes::health::handler))
        .route("/api/market/btc",           get(routes::market::handler))
        .route("/api/market/live",          get(routes::live::handler))
        .route("/api/market/stream-status", get(routes::stream_status::handler))
        .route("/api/market/derived",       get(routes::derived::handler))
        .route("/api/market/all-mids",      get(routes::all_mids::handler))
        .route("/api/calc",                 post(routes::calc::handler))
        .route("/api/position/health",      post(routes::position::handler))
        .route("/api/position/evaluate",    post(routes::evaluate::handler))
        .route("/api/position/scenarios",   post(routes::scenarios::handler))
        .route("/api/alerts/test",  post(routes::alerts::test_handler))
        .route("/api/account/positions", post(routes::account::handler))
        .fallback_service(ServeDir::new("web/dist")
            .not_found_service(ServeFile::new("web/dist/index.html")))
        .layer(cors)
        .layer(PropagateRequestIdLayer::new(x_request_id.clone()))
        .layer(TraceLayer::new_for_http())
        .layer(SetRequestIdLayer::new(x_request_id, MakeRequestUuid))
        .with_state(state);

    let addr = format!("0.0.0.0:{port}");
    info!(addr = %addr, "listening");
    let listener = tokio::net::TcpListener::bind(&addr).await?;

    // Graceful shutdown: drain in-flight requests for up to 5 seconds after signal.
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    info!("server stopped");
    Ok(())
}

async fn shutdown_signal() {
    tokio::signal::ctrl_c().await.ok();
    info!("shutdown signal received, draining connections (5s timeout)...");
    // Spawn a watchdog: if graceful drain takes longer than 5 seconds, force exit.
    tokio::spawn(async {
        tokio::time::sleep(Duration::from_secs(5)).await;
        tracing::warn!("graceful shutdown timeout, forcing exit");
        std::process::exit(0);
    });
}
