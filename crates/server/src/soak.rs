//! Soak test harness -- enabled with `cargo run -p server --features soak`.
//!
//! **Phases:**
//!   1. Randomised request bombardment against `/api/calc`
//!   2. Periodic runtime metrics logging (every 30 s)
//!   3. Graceful shutdown stress (3 start/stop cycles under load)
//!   4. Structured summary report
//!
//! **Invariants validated per response:**
//!   - HTTP 200
//!   - JSON parse success
//!   - If `liquidation_price_est` is `None` -> buffer fields absent
//!   - If `liquidation_price_est` is present -> `total_loss <= budget + $0.01`
//!   - No panics / unwrap failures

use std::str::FromStr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::extract::Request;
use axum::http::HeaderName;
use axum::middleware::{self, Next};
use axum::routing::{get, post};
use axum::Router;
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use reqwest::Client;
use rust_decimal::Decimal;
use serde_json::{json, Value};
use sysinfo::System;
use tokio::sync::watch;
use tower_http::cors::{Any, CorsLayer};
use tower_http::request_id::{MakeRequestUuid, PropagateRequestIdLayer, SetRequestIdLayer};
use tower_http::trace::TraceLayer;
use tracing::{error, info, warn};

use hype_client::HypeClient;

use crate::state::{AlertState, AppConfig, AppState};

// -- Configuration ------------------------------------------------------------

/// Port for the soak-test server (avoids collision with normal dev server).
const SOAK_PORT: u16 = 3099;
/// Phase 1 bombardment duration in seconds.
const PHASE1_DURATION_SECS: u64 = 180;
/// Duration of each Phase 3 cycle in seconds.
const PHASE3_CYCLE_SECS: u64 = 40;
/// Number of start/stop cycles in Phase 3.
const PHASE3_CYCLES: usize = 3;
/// Metrics log interval in seconds (Phase 2).
const METRICS_INTERVAL_SECS: u64 = 30;
/// Number of concurrent request tasks.
const CONCURRENCY: usize = 4;

// -- Metrics ------------------------------------------------------------------

struct SoakMetrics {
    total_requests:         AtomicU64,
    failures:               AtomicU64,
    invariant_violations:   AtomicU64,
    server_requests_served: AtomicU64,
    peak_memory_kb:         AtomicU64,
    shutdown_successes:     AtomicU64,
    shutdown_failures:      AtomicU64,
}

impl SoakMetrics {
    fn new() -> Self {
        Self {
            total_requests:         AtomicU64::new(0),
            failures:               AtomicU64::new(0),
            invariant_violations:   AtomicU64::new(0),
            server_requests_served: AtomicU64::new(0),
            peak_memory_kb:         AtomicU64::new(0),
            shutdown_successes:     AtomicU64::new(0),
            shutdown_failures:      AtomicU64::new(0),
        }
    }
}

// -- Entry point --------------------------------------------------------------

/// Run the full soak test suite. Called from `main()` when `soak` feature is active.
pub async fn run() -> Result<(), Box<dyn std::error::Error>> {
    info!("================================================================");
    info!("  SOAK TEST SUITE -- Operational Validation");
    info!("================================================================");

    let metrics = Arc::new(SoakMetrics::new());
    let suite_start = Instant::now();

    // -- Phase 1 + 2 ---------------------------------------------------------
    info!(">> Phase 1+2: Request bombardment + metrics ({PHASE1_DURATION_SECS}s, {CONCURRENCY} workers)");

    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let server_counter = Arc::new(AtomicU64::new(0));
    let server_handle = tokio::spawn(start_soak_server(shutdown_rx, server_counter.clone()));

    wait_for_server().await?;
    info!("soak server ready on 127.0.0.1:{SOAK_PORT}");

    // Spawn periodic metrics logger (Phase 2)
    let m_log = metrics.clone();
    let sc_log = server_counter.clone();
    let metrics_handle = tokio::spawn(metrics_logger(m_log, sc_log, suite_start));

    // Run Phase 1 bombardment
    bombardment(&metrics, PHASE1_DURATION_SECS).await;

    // Snapshot server-side counter
    metrics.server_requests_served.store(
        server_counter.load(Ordering::Relaxed),
        Ordering::Relaxed,
    );

    // Stop metrics logger + server
    metrics_handle.abort();
    let _ = shutdown_tx.send(true);
    match tokio::time::timeout(Duration::from_secs(10), server_handle).await {
        Ok(Ok(Ok(()))) => {
            info!("Phase 1 server stopped cleanly");
            metrics.shutdown_successes.fetch_add(1, Ordering::Relaxed);
        }
        other => {
            warn!("Phase 1 server stop result: {other:?}");
            metrics.shutdown_failures.fetch_add(1, Ordering::Relaxed);
        }
    }

    // Brief pause to release TCP port
    tokio::time::sleep(Duration::from_millis(500)).await;

    // -- Phase 3 --------------------------------------------------------------
    info!(">> Phase 3: Shutdown stress ({PHASE3_CYCLES} cycles x {PHASE3_CYCLE_SECS}s)");
    shutdown_stress(&metrics).await;

    // -- Phase 4 --------------------------------------------------------------
    let elapsed = suite_start.elapsed();
    print_report(&metrics, elapsed);

    Ok(())
}

// -- Server lifecycle ---------------------------------------------------------

async fn start_soak_server(
    shutdown_rx: watch::Receiver<bool>,
    request_counter: Arc<AtomicU64>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let config = AppConfig::from_env();
    let state = Arc::new(AppState {
        hype_client:   Arc::new(HypeClient::new()?),
        alert_state:   Arc::new(tokio::sync::Mutex::new(AlertState::default())),
        config:        Arc::new(config),
        started_at:    Instant::now(),
        market_stream: Arc::new(crate::market_stream::MarketStreamState::new()),
        address_cache: dashmap::DashMap::new(),
    });

    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);
    let x_request_id = HeaderName::from_static("x-request-id");

    let counter = request_counter;
    let app = Router::new()
        .route("/api/health", get(crate::routes::health::handler))
        .route("/api/calc",   post(crate::routes::calc::handler))
        .layer(middleware::from_fn(move |req: Request, next: Next| {
            let c = counter.clone();
            async move {
                c.fetch_add(1, Ordering::Relaxed);
                next.run(req).await
            }
        }))
        .layer(cors)
        .layer(PropagateRequestIdLayer::new(x_request_id.clone()))
        .layer(TraceLayer::new_for_http())
        .layer(SetRequestIdLayer::new(x_request_id, MakeRequestUuid))
        .with_state(state);

    let listener = tokio::net::TcpListener::bind(format!("127.0.0.1:{SOAK_PORT}")).await?;

    axum::serve(listener, app)
        .with_graceful_shutdown(async move {
            let mut rx = shutdown_rx;
            while !*rx.borrow() {
                if rx.changed().await.is_err() {
                    break;
                }
            }
        })
        .await?;

    Ok(())
}

/// Poll `/api/health` until the server responds (max 5 s).
async fn wait_for_server() -> Result<(), Box<dyn std::error::Error>> {
    let client = Client::new();
    let url = format!("http://127.0.0.1:{SOAK_PORT}/api/health");
    for _ in 0..50 {
        if client.get(&url).send().await.is_ok() {
            return Ok(());
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    Err("soak server did not start within 5 s".into())
}

// -- Phase 1: Bombardment ----------------------------------------------------

async fn bombardment(metrics: &Arc<SoakMetrics>, duration_secs: u64) {
    let deadline = Instant::now() + Duration::from_secs(duration_secs);
    let client = Client::new();
    let url = format!("http://127.0.0.1:{SOAK_PORT}/api/calc");

    let mut handles = Vec::new();
    for worker_id in 0..CONCURRENCY {
        let m = metrics.clone();
        let c = client.clone();
        let u = url.clone();
        handles.push(tokio::spawn(async move {
            let mut rng = StdRng::from_entropy();
            let mut local_ok: u64 = 0;
            let mut local_fail: u64 = 0;

            while Instant::now() < deadline {
                let req_body = random_calc_request(&mut rng);
                m.total_requests.fetch_add(1, Ordering::Relaxed);

                match send_and_validate(&c, &u, &req_body).await {
                    Ok(violations) => {
                        if violations.is_empty() {
                            local_ok += 1;
                        } else {
                            for v in &violations {
                                warn!(worker = worker_id, violation = %v, "invariant violation");
                            }
                            m.invariant_violations
                                .fetch_add(violations.len() as u64, Ordering::Relaxed);
                            local_ok += 1; // request completed, just had violations
                        }
                    }
                    Err(e) => {
                        m.failures.fetch_add(1, Ordering::Relaxed);
                        local_fail += 1;
                        // Log sparingly to avoid flooding
                        if local_fail % 100 == 1 {
                            warn!(worker = worker_id, error = %e, "request failure");
                        }
                    }
                }
            }
            info!(worker = worker_id, ok = local_ok, fail = local_fail, "worker finished");
        }));
    }

    for h in handles {
        let _ = h.await;
    }
}

/// Send a single `/api/calc` request and validate the response.
/// Returns `Ok(violations)` on HTTP 200 + valid JSON, `Err` otherwise.
async fn send_and_validate(
    client: &Client,
    url: &str,
    request: &Value,
) -> Result<Vec<String>, String> {
    let resp = client
        .post(url)
        .json(request)
        .send()
        .await
        .map_err(|e| format!("HTTP error: {e}"))?;

    if resp.status().as_u16() != 200 {
        return Err(format!("HTTP {}", resp.status()));
    }

    let body: Value = resp
        .json()
        .await
        .map_err(|e| format!("JSON parse error: {e}"))?;

    Ok(validate_response(&body, request))
}

// -- Phase 2: Metrics logger --------------------------------------------------

async fn metrics_logger(
    metrics: Arc<SoakMetrics>,
    server_counter: Arc<AtomicU64>,
    start: Instant,
) {
    let mut interval = tokio::time::interval(Duration::from_secs(METRICS_INTERVAL_SECS));
    loop {
        interval.tick().await;
        let mem_kb = get_memory_kb();

        // Update peak (atomic max)
        metrics.peak_memory_kb.fetch_max(mem_kb, Ordering::Relaxed);

        info!(
            uptime_seconds        = start.elapsed().as_secs(),
            total_requests_served = server_counter.load(Ordering::Relaxed),
            total_soak_requests   = metrics.total_requests.load(Ordering::Relaxed),
            failures              = metrics.failures.load(Ordering::Relaxed),
            invariant_violations  = metrics.invariant_violations.load(Ordering::Relaxed),
            memory_kb             = mem_kb,
            "soak metrics snapshot"
        );
    }
}

fn get_memory_kb() -> u64 {
    let pid = match sysinfo::get_current_pid() {
        Ok(p) => p,
        Err(_) => return 0,
    };
    let mut sys = System::new();
    sys.refresh_process(pid);
    sys.process(pid).map(|p| p.memory() / 1024).unwrap_or(0)
}

// -- Phase 3: Shutdown stress -------------------------------------------------

async fn shutdown_stress(metrics: &Arc<SoakMetrics>) {
    for cycle in 1..=PHASE3_CYCLES {
        info!(cycle, "shutdown stress: starting server");

        let (shutdown_tx, shutdown_rx) = watch::channel(false);
        let counter = Arc::new(AtomicU64::new(0));
        let server_handle = tokio::spawn(start_soak_server(shutdown_rx, counter.clone()));

        match wait_for_server().await {
            Ok(_) => info!(cycle, "server started"),
            Err(e) => {
                error!(cycle, error = %e, "server failed to start");
                metrics.shutdown_failures.fetch_add(1, Ordering::Relaxed);
                continue;
            }
        }

        // Hammer requests for the cycle duration
        bombardment(metrics, PHASE3_CYCLE_SECS).await;

        // Trigger shutdown
        info!(cycle, "sending shutdown signal");
        let _ = shutdown_tx.send(true);

        // Verify clean stop within 10 s
        match tokio::time::timeout(Duration::from_secs(10), server_handle).await {
            Ok(Ok(Ok(()))) => {
                info!(cycle, "clean shutdown");
                metrics.shutdown_successes.fetch_add(1, Ordering::Relaxed);
            }
            Ok(Ok(Err(e))) => {
                error!(cycle, error = %e, "server error during shutdown");
                metrics.shutdown_failures.fetch_add(1, Ordering::Relaxed);
            }
            Ok(Err(e)) => {
                error!(cycle, error = %e, "server task panicked");
                metrics.shutdown_failures.fetch_add(1, Ordering::Relaxed);
            }
            Err(_) => {
                error!(cycle, "shutdown timed out (>10 s) -- HANG detected");
                metrics.shutdown_failures.fetch_add(1, Ordering::Relaxed);
            }
        }

        // Brief pause to release TCP port before next cycle
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
}

// -- Phase 4: Report ----------------------------------------------------------

fn print_report(metrics: &SoakMetrics, elapsed: Duration) {
    let total      = metrics.total_requests.load(Ordering::Relaxed);
    let failures   = metrics.failures.load(Ordering::Relaxed);
    let violations = metrics.invariant_violations.load(Ordering::Relaxed);
    let served     = metrics.server_requests_served.load(Ordering::Relaxed);
    let peak_mem   = metrics.peak_memory_kb.load(Ordering::Relaxed);
    let shut_ok    = metrics.shutdown_successes.load(Ordering::Relaxed);
    let shut_fail  = metrics.shutdown_failures.load(Ordering::Relaxed);
    let rps        = if elapsed.as_secs() > 0 { total / elapsed.as_secs() } else { total };

    let pass = failures == 0 && violations == 0 && shut_fail == 0;

    info!("================================================================");
    info!("  SOAK TEST REPORT");
    info!("================================================================");
    info!("  Duration:              {:.1}s",    elapsed.as_secs_f64());
    info!("  Requests sent:         {total}");
    info!("  Requests served (P1):  {served}");
    info!("  Throughput:            ~{rps} req/s");
    info!("  Failures:              {failures}");
    info!("  Invariant violations:  {violations}");
    info!("  Peak memory:           {peak_mem} KB ({:.1} MB)", peak_mem as f64 / 1024.0);
    info!("  Shutdown successes:    {shut_ok}/{}", shut_ok + shut_fail);
    info!("  Shutdown failures:     {shut_fail}");
    info!("----------------------------------------------------------------");
    if pass {
        info!("  RESULT: PASS -- all invariants held, no failures");
    } else {
        error!("  RESULT: FAIL");
        if failures > 0   { error!("    -> {failures} request failures"); }
        if violations > 0 { error!("    -> {violations} invariant violations"); }
        if shut_fail > 0  { error!("    -> {shut_fail} shutdown failures"); }
    }
    info!("================================================================");
}

// -- Random request generation ------------------------------------------------

fn random_calc_request(rng: &mut impl Rng) -> Value {
    let direction = if rng.gen_bool(0.5) { "LONG" } else { "SHORT" };
    let entry_px: f64  = rng.gen_range(10_000.0..200_000.0);
    let stop_pct: f64  = rng.gen_range(0.001..0.03); // 0.1% -- 3%
    let stop_px = match direction {
        "LONG" => entry_px * (1.0 - stop_pct),
        _      => entry_px * (1.0 + stop_pct),
    };
    let risk: f64      = rng.gen_range(100.0..2000.0);
    let equity: f64    = risk * rng.gen_range(10.0..200.0);
    let leverage: u32  = rng.gen_range(1..=50);
    let sz_decimals: u32 = rng.gen_range(0..=8);
    let fee_bps: u32     = rng.gen_range(25..50);   // 2.5 -- 5.0 bps
    let slippage_bps: u32 = rng.gen_range(5..20);   // 0.5 -- 2.0 bps

    json!({
        "equity_usdc":      format!("{equity:.2}"),
        "risk_budget_usdc": format!("{risk:.2}"),
        "entry_px":         format!("{entry_px:.2}"),
        "stop_px":          format!("{stop_px:.2}"),
        "direction":        direction,
        "fee_bps":          format!("{fee_bps}"),
        "slippage_bps":     format!("{slippage_bps}"),
        "leverage":         leverage,
        "sz_decimals":      sz_decimals,
    })
}

// -- Response validation ------------------------------------------------------

fn validate_response(response: &Value, request: &Value) -> Vec<String> {
    let mut violations = Vec::new();

    // Helper: extract a Decimal from a JSON value (string or number).
    let dec = |obj: &Value, key: &str| -> Option<Decimal> {
        obj.get(key).and_then(|v| match v {
            Value::String(s) => Decimal::from_str(s).ok(),
            Value::Number(n) => Decimal::from_str(&n.to_string()).ok(),
            _ => None,
        })
    };

    // -- Liq-field consistency ------------------------------------------------
    let has_liq_price = response
        .get("liquidation_price_est")
        .map(|v| !v.is_null())
        .unwrap_or(false);
    let has_liq_buffer = response
        .get("liquidation_buffer_pct")
        .map(|v| !v.is_null())
        .unwrap_or(false);

    if has_liq_price != has_liq_buffer {
        violations.push(format!(
            "liq field mismatch: price_present={has_liq_price}, buffer_present={has_liq_buffer}"
        ));
    }

    // -- Budget invariant: total_loss <= budget + $0.01 -----------------------
    //
    // loss_at_stop = units * (stop_distance + cost_per_unit)
    // where cost_per_unit = entry_px * combined_bps / 100,000   (one-way exit)
    //
    // Since units = floor(budget / (stop_distance + cost_per_unit)),
    // total_loss is always <= budget.  The $0.01 tolerance accounts for
    // Decimal rounding edge cases at extreme scale values.
    if let (Some(units), Some(stop_dist), Some(budget), Some(entry), Some(fee), Some(slip)) = (
        dec(response, "units"),
        dec(response, "stop_distance"),
        dec(request, "risk_budget_usdc"),
        dec(request, "entry_px"),
        dec(request, "fee_bps"),
        dec(request, "slippage_bps"),
    ) {
        if units > Decimal::ZERO && stop_dist > Decimal::ZERO {
            let hundred_k = Decimal::from(100_000u32);
            let cost_per_unit = entry * (fee + slip) / hundred_k;
            let total_loss = units * (stop_dist + cost_per_unit);
            let tolerance = Decimal::new(1, 2); // $0.01

            if total_loss > budget + tolerance {
                violations.push(format!(
                    "budget breach: loss={total_loss} > budget+0.01={}",
                    budget + tolerance,
                ));
            }
        }
    }

    violations
}
