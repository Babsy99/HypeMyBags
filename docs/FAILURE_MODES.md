# Failure Modes

Enumeration of every failure domain in HypeMyBags v0.1.0 and how the system responds.

---

## Handled Failure Domains

### 1. Invalid User Input

| Trigger | System response | HTTP | Panics? |
|---|---|---|---|
| `entry_px <= 0` | INVALID warning + `zero_response` | 200 | No |
| `entry_px == stop_px` | INVALID warning + `zero_response` | 200 | No |
| `equity_usdc <= 0` | INVALID warning + `zero_response` | 200 | No |
| `risk_budget_usdc <= 0` | INVALID warning + `zero_response` | 200 | No |
| `leverage == Some(0)` | INVALID warning + `zero_response` | 200 | No |
| Stop on wrong side of entry | INVALID warning + `zero_response` | 200 | No |
| `sz_decimals > 19` | Clamped to 19 silently | 200 | No |
| Malformed JSON body | Axum deserialization error | 422 | No |

`zero_response` returns `units=0`, `notional_usdc=0`, all optional fields `None`, TP prices equal to entry.

### 2. Leverage Overflow

| Trigger | System response |
|---|---|
| `leverage > BTC_MAX_LEVERAGE` (50) | INVALID warning, `liquidation_price_est = None`, `liquidation_buffer_pct = None` |
| `leverage > WARN_LEVERAGE` (20) | HIGH LEVERAGE advisory warning |

Liquidation formula is not evaluated above max leverage because it produces mathematically unsound results.

### 3. External API Failure (Hyperliquid / Binance)

| Component | Failure mode | System response |
|---|---|---|
| `HypeClient::new()` | reqwest client build fails | `Err(ClientError::Http)` propagated to caller |
| HL `/info` endpoint | HTTP error or timeout | Retried 3x with exponential backoff (500ms base) |
| HL `/info` endpoint | All retries exhausted | `Err(ClientError::Exhausted)` propagated |
| HL response shape | Missing fields / parse error | `Err(ClientError::Shape)` or `Err(ClientError::Json)` |
| Binance ticker | Any failure | Non-fatal: `binance_spot_px = None`, `hl_binance_dislocation_pct = None` |
| `GET /api/market/btc` | Any `ClientError` | HTTP 500 with `"market data unavailable: {error}"` |

The server never panics on external API failure. All errors are `Result`-propagated.

### 4. Webhook Failure (Discord)

| Failure mode | System response |
|---|---|
| No webhook URL configured | Alert message logged, no HTTP call, no error |
| HTTP error sending to Discord | Error string collected in `AlertTestResponse.errors` |
| OpenClaw webhook failure | Error string collected in `AlertTestResponse.errors` |

Webhook failures never crash the server. They are logged and returned in the response.

### 5. Shutdown Signal

| Event | System response |
|---|---|
| `Ctrl+C` / SIGINT received | Graceful drain: stop accepting new connections, finish in-flight |
| Drain takes < 5 seconds | Clean exit |
| Drain takes >= 5 seconds | Watchdog fires `std::process::exit(0)` |

### 6. Port Binding Failure

| Failure mode | System response |
|---|---|
| Port already in use | `TcpListener::bind()` returns `Err`, propagated to `main()`, process exits |

---

## Explicit Non-Guarantees

The system does **NOT** guarantee:

### Liquidation Price Accuracy

The liquidation estimate uses a simplified isolated-margin formula:
```
LONG:  liq = entry * (1 - 1/leverage + 1/(2 * max_leverage))
SHORT: liq = entry * (1 + 1/leverage - 1/(2 * max_leverage))
```

This does **not** account for:
- Cross-margin mode
- Multiple open positions
- Funding payments accrued since position open
- ADL (auto-deleveraging) queue position
- Dynamic maintenance margin adjustments

The authoritative liquidation price is `clearinghouseState.position.liquidationPx` from the Hyperliquid API.

### Real-Time Market Synchronization

- Market data is fetched on demand (per-request), not streamed
- No WebSocket connection; no order book depth beyond L2 top-of-book
- Binance spot price may lag HL mark price by the request round-trip time
- Dislocation percentage is a point-in-time snapshot, not a continuous monitor

### Clearinghouse Margin Parity

- Margin required estimate (`notional / leverage`) is approximate
- Hyperliquid's actual margin requirement depends on:
  - Unrealised PnL of existing positions
  - Cross-margin collateral pool
  - Account-level maintenance margin
  - Position size tier (large position surcharges)
- The estimate is directionally correct but not exchange-authoritative

### Fee Accuracy

- Fee and slippage inputs are user-provided, not fetched from the exchange
- Actual taker fees depend on account fee tier (VIP level, referral rebates)
- Slippage varies with order size, book depth, and market conditions
- The model uses a fixed one-way cost; real execution may differ

### Alert Delivery

- Discord webhook delivery is best-effort, not guaranteed
- No retry on webhook failure (single attempt per fire)
- No persistence of alert history across server restarts
- Alert state machine resets to `Idle` on process restart

---

## Panic Inventory

The following are the **only** uses of `.unwrap()` in production code paths:

| Location | Expression | Why it cannot fail |
|---|---|---|
| `calc.rs` | `Decimal::from_str("0.001").unwrap()` | Constant string, always valid |
| `calc.rs` | `Decimal::from_str("0.80").unwrap()` | Constant string, always valid |
| `state.rs` | `Decimal::from_str(default).unwrap()` | Hardcoded default strings ("5.0", "0.0005", "0.05", "0.5") |

There are zero `.expect()` calls in the server startup path. `HypeClient::new()` returns `Result` and is propagated with `?`.
