# Architecture Layers

HypeMyBags enforces strict layering to prevent coupling between concerns.
Each layer has explicit responsibilities and forbidden dependencies.

---

## Layer 1 — risk_engine

**Purpose:** Pure deterministic BTC-PERP risk math.

- No I/O (no network, no file system, no environment variables)
- No external runtime dependencies (no tokio, no async)
- All math uses `rust_decimal::Decimal` — no floating-point types
- Deterministic: identical inputs always produce identical outputs
- Breaking changes require a version bump
- Golden-vector test fixtures enforce numeric stability

**Forbidden imports:**

- `server` crate
- `hype_client` crate
- `tokio`
- `reqwest`

---

## Layer 2 — market_stream

**Purpose:** External I/O adapter for Hyperliquid WebSocket data.

- Owns the WebSocket connection lifecycle (connect, subscribe, reconnect)
- Publishes `LiveSnapshot` via lock-free `ArcSwapOption`
- Delegates derived computation to `DerivedEngine` (Layer 3)
- No business logic — no alerts, no risk math, no position sizing
- No `.unwrap()` / `.expect()` — all error paths use `match` + structured logging

**Forbidden imports:**

- `risk_engine`
- `crate::alerts`
- `crate::routes`

---

## Layer 3 — derived

**Purpose:** Read-only analytical transformations of the live snapshot.

- Computes spread regime, volatility, micro-trend from price history
- Owns the rolling window buffer internally (`DerivedEngine`)
- All math uses `rust_decimal::Decimal` — no floating-point types
- No external I/O (no network, no file system)
- No alert triggering
- No persistence
- No background tasks
- Deterministic: identical input sequences produce identical output

**Forbidden imports:**

- `risk_engine`
- `hype_client`
- `crate::alerts`

---

## Layer 4 — routes

**Purpose:** HTTP presentation layer.

- Reads from shared state (`AppState`)
- Formats responses as JSON
- No computation beyond formatting (rounding, string conversion)
- No direct external I/O beyond receiving the HTTP request
- Returns appropriate HTTP status codes (503 for missing data)

---

## Forbidden Couplings

| From | To | Status | Reason |
|---|---|---|---|
| derived | risk_engine | Forbidden | Derived analytics are independent of position sizing |
| risk_engine | market_stream | Forbidden | Risk engine is pure math, no I/O |
| risk_engine | server | Forbidden | Risk engine has zero server dependencies |
| alerts | derived | Forbidden | Alert thresholds are config-driven, not derived-metric-driven |
| market_stream | risk_engine | Forbidden | Stream adapter has no business logic |
| market_stream | alerts | Forbidden | Stream adapter has no alert logic |
| derived | hype_client | Forbidden | Derived module has no external I/O |
| derived | alerts | Forbidden | Derived module does not trigger alerts |

---

## Enforcement

Layer isolation is enforced by:

1. **Cargo.toml dependencies** — `risk_engine` has zero dependency on `server`
2. **Compile-time source checks** — `layer_checks.rs` scans source files for forbidden imports
3. **No-float guard** — `derived.rs` is scanned for `f32`/`f64` type annotations and casts
4. **Deterministic stability tests** — golden-vector fixtures in both `risk_engine` and `derived`
