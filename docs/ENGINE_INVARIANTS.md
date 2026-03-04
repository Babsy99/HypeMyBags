# Engine Invariants

Frozen contract for HypeMyBags v0.1.0.
Any violation of these invariants is a regression.

---

## 1. Determinism Rules

`risk_engine::calculate()` is fully deterministic for a given `CalcRequest`.

| Rule | Enforcement |
|---|---|
| All math uses `rust_decimal::Decimal` (128-bit fixed-point) | No `f32`/`f64` imports in `risk_engine/src/` |
| Zero floating-point in the calculation path | Compile-time: crate has no float deps |
| Zero randomness | No `rand` dependency in `risk_engine` |
| Zero I/O | No `tokio`, `reqwest`, `std::fs`, `std::net` in `risk_engine` |
| Position size is floored (truncated), never rounded up | `floor_to_scale()` with `Decimal::floor()` |
| `floor_to_scale` clamps scale to 19 | Prevents `10u64.pow(n)` overflow at `n >= 20` |
| Golden vectors lock numeric outputs | `tests/fixtures/risk_vector_001.json` through `003.json` |
| Any change to numeric outputs is a breaking change | Fixture update + review required |

### Golden Vectors

| Vector | Scenario | Key outputs |
|---|---|---|
| 001 | BTC LONG, entry=$110k, stop=$109k, risk=$500, 10x | units=0.47641, liq=100100, buffer=8.0909% |
| 002 | BTC SHORT, entry=$110k, stop=$111k, risk=$500, 10x | units=0.47641, liq=119900, buffer=8.0909% |
| 003 | BTC LONG, entry=$110k, stop=$109.8k, risk=$500, 40x | units=2.00400, liq=108350, buffer=1.3182% |

All three are hand-computed (not code-derived). Derivation steps are in each fixture's `description` field.

---

## 2. Budget Invariant

```
total_loss_at_stop <= risk_budget_usdc + $0.01
```

Where:
```
cost_per_unit = entry_px * (fee_bps + slippage_bps) / 100,000
total_loss    = units * (stop_distance + cost_per_unit)
```

### Why the $0.01 tolerance exists

Position size is computed as:
```
units_raw = risk_budget / (stop_distance + cost_per_unit)
units     = floor(units_raw, sz_decimals)
```

Floor truncation always produces `units <= units_raw`, so `total_loss <= risk_budget` strictly.
The $0.01 tolerance accounts for Decimal rounding edge cases at extreme scale values
where intermediate arithmetic may introduce sub-cent divergence. In practice, observed
loss is always strictly below budget. The tolerance is a safety margin for the property test,
not an expected gap.

Validated by:
- `test_property_loss_at_stop_bounded_by_budget` (100 randomised inputs)
- Soak harness (2.1M+ requests, zero violations)

---

## 3. Liquidation Guardrail

### Computation boundaries

| Condition | Behavior |
|---|---|
| `leverage > BTC_MAX_LEVERAGE` (50) | `liquidation_price_est = None`, `liquidation_buffer_pct = None` |
| `leverage > BTC_MAX_LEVERAGE` | INVALID warning pushed |
| `leverage` not provided | Both liq fields are `None` (no warning) |
| Liq estimate exists AND `buffer < 0` | DANGER warning pushed |
| Liq estimate exists AND `buffer >= 0` | No DANGER warning |

### Formula (isolated margin, approximate)

```
imf    = 1 / leverage
mmf    = 1 / (2 * BTC_MAX_LEVERAGE)

LONG:  liq_px = entry * (1 - imf + mmf)
SHORT: liq_px = entry * (1 + imf - mmf)

buffer = (stop - liq) / entry * 100%    [LONG]
buffer = (liq - stop) / entry * 100%    [SHORT]
```

### What the estimate is NOT

- Not the clearinghouse liquidation price (use `clearinghouseState.position.liquidationPx`)
- Not valid for cross-margin or multi-position accounts
- Not valid above `BTC_MAX_LEVERAGE` (hence the skip)

### UI contract

- Liquidation price is prefixed with "~" to indicate estimate
- Caveat text is always displayed alongside the value
- `None` is rendered as "N/A"

---

## 4. Alert State Machine Guarantees

Each alert key (`funding_rate`, `spread`, `dislocation`) maintains an independent phase:

```
Idle     + breach  -->  Fire  -->  Fired { at }
Fired    + breach  -->  Suppress
Fired    + clear   -->  Cooldown { at }
Cooldown + expired + breach  -->  Fire  -->  Fired { at }
Cooldown + expired + clear   -->  Idle
Cooldown + not expired       -->  Suppress
```

### Invariants

| Guarantee | Mechanism |
|---|---|
| No duplicate firing during sustained breach | `Fired + breach = Suppress` |
| Explicit re-arm after cooldown | `Cooldown + expired + breach = Fire` |
| Independent per-key tracking | `HashMap<String, AlertPhase>` |
| Cooldown duration configurable | `AlertState::with_cooldown()` (test-only constructor) |
| Default cooldown: 60 seconds | `DEFAULT_COOLDOWN_SECS = 60` |
| `evaluate()` is the single decision point | Caller fires webhook only on `AlertAction::Fire` |

Validated by 5 unit tests covering all state transitions.

---

## 5. Production Binary Guarantees

| Guarantee | Mechanism |
|---|---|
| Soak harness excluded from default build | `#[cfg(feature = "soak")]` on module + deps are `optional = true` |
| `rand` and `sysinfo` not compiled in production | Only enabled by `--features soak` |
| `cargo build --workspace` produces clean binary | Zero soak code in output |
| `cargo test --workspace` runs no soak code | Feature not in default |
| Graceful shutdown within 5 seconds | `shutdown_signal()` spawns watchdog: `sleep(5s)` then `process::exit(0)` |
| Request tracing via UUID | `SetRequestIdLayer` + `PropagateRequestIdLayer` on `x-request-id` |
| Health endpoint returns version + uptime | `GET /api/health` -> `{"status":"ok","version":"0.1.0","uptime_seconds":N}` |
| No `.expect()` in server startup path | `HypeClient::new()` returns `Result`, propagated with `?` |

---

## 6. Input Validation Guards

`calculate()` returns a zero-position response with an INVALID warning for:

| Condition | Warning |
|---|---|
| `entry_px <= 0` | INVALID: entry_px must be positive |
| `entry_px == stop_px` | INVALID: stop_px must differ from entry_px |
| `equity_usdc <= 0` | INVALID: equity_usdc must be positive |
| `leverage == Some(0)` | INVALID: leverage must be >= 1 |
| `stop_distance <= 0` (wrong side) | INVALID: Stop price must be BELOW/ABOVE entry |
| `risk_budget_usdc <= 0` | INVALID: risk_budget_usdc must be positive |

The server never returns HTTP 500 for invalid inputs. All validation errors are HTTP 200 with warnings in the response body.
