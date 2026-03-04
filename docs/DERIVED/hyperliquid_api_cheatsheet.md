# Hyperliquid API Cheatsheet

Compiled from `docs/official/` and `docs/guides/`. All request/response examples are taken verbatim from the scraped official docs.
Last compiled: 2026-03-03

---

## 1. Base URLs

| Environment | Base URL |
|-------------|----------|
| **Mainnet** | `https://api.hyperliquid.xyz` |
| **Testnet** | `https://api.hyperliquid-testnet.xyz` |

All examples below use mainnet. Swap the domain for testnet.

---

## 2. Main Endpoints

| Endpoint | Method | Purpose |
|----------|--------|---------|
| `/info` | `POST` | Read-only market and account queries |
| `/exchange` | `POST` | Signed trading actions (order, cancel, modify, etc.) |
| WebSocket `wss://api.hyperliquid.xyz/ws` | WS | Real-time subscriptions (trades, orderbook, user events) |

**Headers required for all calls:**
```
Content-Type: application/json
```

---

## 3. Info Endpoints — BTC Perp Market Data

All info calls share the same URL: `POST https://api.hyperliquid.xyz/info`

### 3.1 All Mid Prices

```json
// Request
{"type": "allMids"}

// Response (excerpt)
{
    "BTC": "113377.0",
    "ETH": "2986.3"
}
```
> If the book is empty, the last trade price is used as fallback.

---

### 3.2 Perp Metadata + Asset Contexts (mark price, oracle, funding, OI)

Returns `[metadata, [assetCtx, ...]]` — one `assetCtx` per asset in `universe` order. BTC is index `0`.

```json
// Request
{"type": "metaAndAssetCtxs"}

// Response shape
[
  {
    "universe": [
      {"name": "BTC", "szDecimals": 5, "maxLeverage": 50},
      {"name": "ETH", "szDecimals": 4, "maxLeverage": 50}
    ],
    "marginTables": [...]
  },
  [
    {
      "dayNtlVlm":  "1169046.29406",
      "funding":    "0.0000125",       // current 1h funding rate
      "impactPxs":  ["14.3047", "14.3444"],
      "markPx":     "14.3161",
      "midPx":      "14.314",
      "openInterest": "688.11",
      "oraclePx":   "14.32",
      "premium":    "0.00031774",
      "prevDayPx":  "15.322"
    },
    ...
  ]
]
```

**Key fields for BTC (index 0 in the second array):**

| Field | Meaning |
|-------|---------|
| `markPx` | Mark price used for PnL and liquidation |
| `oraclePx` | Oracle / index price |
| `funding` | Current hourly funding rate (positive = longs pay shorts) |
| `midPx` | Mid of best bid / best ask |
| `impactPxs` | `[bid_impact_px, ask_impact_px]` — price for 20,000 USDC impact (BTC/ETH) |
| `openInterest` | Open interest in base units |

---

### 3.3 Perp Metadata Only

```json
// Request
{"type": "meta"}

// Response
{
    "universe": [
      {"name": "BTC", "szDecimals": 5, "maxLeverage": 50},
      ...
    ],
    "marginTables": [...]
}
```
> Use `universe[i].name` to map asset names to indices. BTC asset index = position in array.

---

### 3.4 L2 Order Book Snapshot

Returns up to **20 levels per side**.

```json
// Request
{
  "type": "l2Book",
  "coin": "BTC",
  "nSigFigs": null     // null = full precision; or 2,3,4,5 to aggregate
}

// Response
{
  "coin": "BTC",
  "time": 1754450974231,
  "levels": [
    [
      {"px": "113377.0", "sz": "7.6699", "n": 17},   // bids[0] = best bid
      {"px": "113376.0", "sz": "4.13714", "n": 8},
      ...
    ],
    [
      {"px": "113378.0", "sz": "2.1",  "n": 4},       // asks[0] = best ask
      ...
    ]
  ]
}
```
> `levels[0]` = bids (descending), `levels[1]` = asks (ascending). `n` = number of orders at that level.

---

### 3.5 Historical Funding Rates

```json
// Request
{
  "type": "fundingHistory",
  "coin": "BTC",
  "startTime": 1683849600000,   // ms, inclusive
  "endTime":   1683936000000    // ms, optional — defaults to now
}

// Response
[
  {
    "coin": "BTC",
    "fundingRate": "-0.00022196",
    "premium": "-0.00052196",
    "time": 1683849600076
  }
]
```

---

### 3.6 Predicted Funding Rates (cross-venue)

```json
// Request
{"type": "predictedFundings"}

// Response (excerpt)
[
  [
    "BTC",
    [
      ["HlPerp",   {"fundingRate": "0.0000125", "nextFundingTime": 1733958000000}],
      ["BinPerp",  {"fundingRate": "0.0001",    "nextFundingTime": 1733961600000}],
      ["BybitPerp",{"fundingRate": "0.0001",    "nextFundingTime": 1733961600000}]
    ]
  ],
  ...
]
```
> Note: Only supported for the first perp dex (not HIP-3 dexes).

---

### 3.7 User Account State (clearinghouse)

```json
// Request
{
  "type": "clearinghouseState",
  "user": "0xYOUR_ADDRESS"
}

// Response (excerpt)
{
  "assetPositions": [
    {
      "position": {
        "coin": "ETH",
        "entryPx": "2986.3",
        "liquidationPx": "2866.26936529",
        "marginUsed": "4.967826",
        "szi": "0.0335",          // signed size: positive=long, negative=short
        "unrealizedPnl": "-0.0134",
        "leverage": {"type": "isolated", "value": 20},
        "maxLeverage": 50,
        "positionValue": "100.02765"
      },
      "type": "oneWay"
    }
  ],
  "marginSummary": {
    "accountValue": "13109.482328",
    "totalMarginUsed": "4.967826",
    "totalNtlPos": "100.02765",
    "totalRawUsd": "13009.454678"
  },
  "withdrawable": "13104.514502"
}
```

---

### 3.8 User Funding History

```json
// Request
{
  "type": "userFunding",
  "user": "0xYOUR_ADDRESS",
  "startTime": 1681200000000,
  "endTime":   1681300000000
}

// Response
[
  {
    "delta": {
      "coin": "ETH",
      "fundingRate": "0.0000417",
      "szi": "49.1477",
      "type": "funding",
      "usdc": "-3.625312"
    },
    "hash": "0xa166e...",
    "time": 1681222254710
  }
]
```

---

### 3.9 User Rate Limits

```json
// Request
{
  "type": "userRateLimit",
  "user": "0xYOUR_ADDRESS"
}

// Response
{
  "cumVlm": "2854574.593578",
  "nRequestsUsed": 2890,
  "nRequestsCap": 2864574,
  "nRequestsSurplus": 0
}
```

---

### 3.10 Order Status

```json
// Request
{
  "type": "orderStatus",
  "user": "0xYOUR_ADDRESS",
  "oid": 91490942          // uint64 oid or "0x..." cloid hex string
}

// Response
{
  "status": "order",
  "order": {
    "order": {
      "coin": "ETH", "side": "A", "limitPx": "2412.7", "sz": "0.0",
      "oid": 1, "timestamp": 1724361546645, "tif": "FrontendMarket"
    },
    "status": "filled",        // see status table below
    "statusTimestamp": 1724361546645
  }
}
```

**Order status values:**

| Status | Meaning |
|--------|---------|
| `open` | Resting on book |
| `filled` | Fully filled |
| `canceled` | Canceled by user |
| `triggered` | Trigger order fired |
| `rejected` | Rejected at placement |
| `marginCanceled` | Insufficient margin |
| `tickRejected` | Invalid tick price |
| `minTradeNtlRejected` | Notional below $10 minimum |
| `badAloPxRejected` | Post-only would match immediately |
| `iocCancelRejected` | IOC found no liquidity |
| `marketOrderNoLiquidityRejected` | No liquidity for market order |

---

## 4. Exchange Endpoint — Trading Actions

All exchange calls: `POST https://api.hyperliquid.xyz/exchange`

**Required top-level fields for every action:**

| Field | Type | Notes |
|-------|------|-------|
| `action` | Object | Action-specific payload (see below) |
| `nonce` | Number | **Recommended: current timestamp in milliseconds** |
| `signature` | Object | EIP-712 signature — see Python SDK for signing code |
| `vaultAddress` | String | Optional — set if trading on behalf of sub-account or vault |
| `expiresAfter` | Number | Optional timestamp (ms) after which the action is rejected |

> **UNKNOWN/VERIFY**: Exact signature construction (domain, type hash, encoding) is not fully documented in the scraped pages. See `official/02-api.md` → Signing link and the Python SDK source.

---

### 4.1 Place Order

```json
// Request body
{
  "action": {
    "type": "order",
    "orders": [
      {
        "a": 0,              // asset index (BTC=0, ETH=1; from meta universe)
        "b": true,           // isBuy: true=buy/long, false=sell/short
        "p": "30000.0",      // price (string)
        "s": "0.02",         // size in base units (string)
        "r": false,          // reduceOnly
        "t": {
          "limit": {
            "tif": "Gtc"     // "Gtc" | "Ioc" | "Alo" (post-only)
          }
          // OR for trigger/TP/SL:
          // "trigger": {
          //   "isMarket": false,
          //   "triggerPx": "29000.0",
          //   "tpsl": "sl"   // "tp" | "sl"
          // }
        },
        "c": null            // optional cloid: "0x1234567890abcdef1234567890abcdef"
      }
    ],
    "grouping": "na",        // "na" | "normalTpsl" | "positionTpsl"
    "builder": null          // optional: {"b": "0xBUILDER_ADDR", "f": 10}
  },
  "nonce": 1700000000000,
  "signature": { ... }
}

// Response — resting
{
  "status": "ok",
  "response": {
    "type": "order",
    "data": {"statuses": [{"resting": {"oid": 77738308}}]}
  }
}

// Response — filled
{
  "status": "ok",
  "response": {
    "type": "order",
    "data": {"statuses": [{"filled": {"totalSz": "0.02", "avgPx": "1891.4", "oid": 77747314}}]}
  }
}

// Response — error
{
  "status": "ok",
  "response": {
    "type": "order",
    "data": {"statuses": [{"error": "Order must have minimum value of $10."}]}
  }
}
```

**Order field key:**

| Key | Field | Type |
|-----|-------|------|
| `a` | asset | Number (index from `meta`) |
| `b` | isBuy | Boolean |
| `p` | price | String |
| `s` | size | String |
| `r` | reduceOnly | Boolean |
| `t` | type | Object |
| `c` | cloid | String or null (128-bit hex) |

**TIF options:**

| TIF | Behaviour |
|-----|-----------|
| `Gtc` | Good-til-canceled — rests until filled or canceled |
| `Ioc` | Immediate-or-cancel — unfilled portion canceled |
| `Alo` | Add-liquidity-only (post-only) — canceled if it would match |

---

### 4.2 Cancel Order(s) by OID

```json
// Request
{
  "action": {
    "type": "cancel",
    "cancels": [
      {"a": 0, "o": 91490942}    // a=asset, o=oid
    ]
  },
  "nonce": 1700000000000,
  "signature": { ... }
}

// Response — success
{
  "status": "ok",
  "response": {
    "type": "cancel",
    "data": {"statuses": ["success"]}
  }
}

// Response — error
{
  "status": "ok",
  "response": {
    "type": "cancel",
    "data": {"statuses": [{"error": "Order was never placed, already canceled, or filled."}]}
  }
}
```

---

### 4.3 Cancel Order(s) by Client Order ID (cloid)

```json
// Request
{
  "action": {
    "type": "cancelByCloid",
    "cancels": [
      {"asset": 0, "cloid": "0x1234567890abcdef1234567890abcdef"}
    ]
  },
  "nonce": 1700000000000,
  "signature": { ... }
}
```

---

### 4.4 Modify an Order

```json
// Request
{
  "action": {
    "type": "modify",
    "oid": 91490942,           // uint64 or cloid hex string
    "order": {
      "a": 0,
      "b": true,
      "p": "31000.0",          // new price
      "s": "0.02",             // new size
      "r": false,
      "t": {"limit": {"tif": "Gtc"}}
    }
  },
  "nonce": 1700000000000,
  "signature": { ... }
}
```

---

### 4.5 Batch Modify (batchModify)

```json
// Request
{
  "action": {
    "type": "batchModify",
    "modifies": [
      {
        "oid": 91490942,
        "order": {"a": 0, "b": true, "p": "31000.0", "s": "0.02",
                  "r": false, "t": {"limit": {"tif": "Gtc"}}}
      }
    ]
  },
  "nonce": 1700000000000,
  "signature": { ... }
}
```

---

### 4.6 Schedule Cancel (Dead Man's Switch)

```json
// Set a scheduled cancel-all at a future time
{
  "action": {
    "type": "scheduleCancel",
    "time": 1700005000000      // ms; must be >= current + 5 seconds
    // omit "time" to clear the scheduled cancel
  },
  "nonce": 1700000000000,
  "signature": { ... }
}
```
> Max 10 triggers per day, reset at 00:00 UTC. Cancels all open orders when triggered.

---

### 4.7 Update Leverage

```json
{
  "action": {
    "type": "updateLeverage",
    "asset": 0,
    "isCross": true,    // true=cross margin, false=isolated
    "leverage": 10
  },
  "nonce": 1700000000000,
  "signature": { ... }
}
```

---

## 5. Asset Indexing

- **Perpetuals**: asset = index of asset in `universe` array from `{"type":"meta"}` response.
  - BTC = `0`, ETH = `1` (as of scraped docs; **verify** against live `meta` response — order can change).
- **Spot**: asset = `10000 + spotIndex` where `spotIndex` is position in `spotMeta.universe`.
- For API order sizing, use `szDecimals` from `meta.universe[i].szDecimals` to determine precision.
  - BTC: `szDecimals = 5` (i.e., min size step = 0.00001 BTC).
  - ETH: `szDecimals = 4`.

---

## 6. Auth, Nonces, and API Wallets

### Nonces
- **Nonce = current timestamp in milliseconds** (recommended, from official docs).
- Nonces must be strictly increasing per account — using ms timestamps handles this naturally.
- Invalid or replayed nonces will be rejected.

### Signing
- All `/exchange` actions require an EIP-712 signature over the action payload.
- **UNKNOWN/VERIFY**: Full signing details (domain separator, type strings, struct encoding) are referenced in the official docs but not fully expanded in the scraped pages. Use the **Python SDK** (`hyperliquid-python-sdk`) as the canonical signing implementation reference. See: `official/02-api.md` → Signing link.

### API Wallets
- Created via: Hyperliquid App → More → API → enter name + paste wallet address → Generate → Authorize.
- API wallet can **trade** on behalf of the main account but **cannot withdraw funds**.
- Use API wallet's private key in scripts; pass the main account address in the payload where required.
- If API wallet doesn't exist or lacks collateral, returns error: `"User or API Wallet does not exist"`.

### Sub-accounts and Vaults
- Sub-accounts and vaults have no private keys.
- Sign with the master account and set `vaultAddress` to the sub-account/vault address.

---

## 7. Rate Limits

> **UNKNOWN/VERIFY**: Specific numeric rate limit values (requests/second, per-IP limits) are referenced in official docs but were not fully captured in the scraped pages. The full rate limit page is at: `https://hyperliquid.gitbook.io/hyperliquid-docs/for-developers/api/rate-limits-and-user-limits`

**What is documented:**
- Rate limits are **per-address** (not per-IP only). Query current usage via `userRateLimit`.
- `nRequestsCap` in `userRateLimit` response is the current cap for the address.
- Actions with stale `expiresAfter` consume **5x** the usual address-based rate limit weight.
- Perpetuals info endpoints have rate limit weights — see official docs "Rate limits section" referenced in `official/04-perpetuals.md`.

**Guidance from guides:**
- Use testnet for all development.
- Implement exponential backoff on transient failures.
- Batch cancels (`"cancels": [...]`) and batch modifies (`"modifies": [...]`) to reduce request count.
- Monitor `nRequestsUsed` / `nRequestsCap` and throttle proactively.

---

## 8. WebSocket

```
wss://api.hyperliquid.xyz/ws          // mainnet
wss://api.hyperliquid-testnet.xyz/ws  // testnet
```

Subscribe example:
```json
{"method": "subscribe", "subscription": {"type": "trades", "coin": "BTC"}}
```

Available subscription types (from guides — **UNKNOWN/VERIFY** full list against official websocket docs):
- `trades` — live trades for a coin
- `l2Book` — orderbook updates
- User events (fills, order updates) — requires auth
- Notifications

---

## 9. Contract Specifications (BTC Perp)

| Parameter | Value |
|-----------|-------|
| Instrument type | Linear perpetual |
| Contract unit | 1 unit of underlying spot asset |
| Margining | USDC collateral, USDT-denominated (quanto) |
| Oracle | Hyperliquid robust price index (USDT-denominated for BTC) |
| Funding | Every hour (8760x / year) |
| Initial margin | 1 / leverage |
| Maintenance margin | Half of max initial margin fraction |
| Max leverage | 50x (BTC) |
| Funding impact notional | 20,000 USDC (BTC and ETH) |
| Max market order | $15,000,000 (for max leverage ≥ 25) |
| Max limit order | 10× max market order |
| Tick / lot size | **TODO** — see `official/02-api.md` → Tick and lot size link for exact BTC values |

---

## 10. Python SDK Quick Reference

```python
from hyperliquid.info import Info
from hyperliquid.exchange import Exchange
from hyperliquid.utils import constants

# Info (no auth needed for public data)
info = Info(constants.MAINNET_API_URL, skip_ws=True)
meta = info.meta()                         # universe + margin tables
mids = info.all_mids()                     # dict of {coin: mid_price_str}
state = info.user_state("0xADDRESS")       # positions, margins

# Exchange (requires private key)
exchange = Exchange("0xACCOUNT_ADDR", "PRIVATE_KEY",
                    base_url=constants.MAINNET_API_URL)
result = exchange.order("BTC", True, 0.02, 30000.0, {"limit": {"tif": "Gtc"}})
```

---

## 11. Common Error Messages

| Error | Likely Cause |
|-------|-------------|
| `"Order must have minimum value of $10."` | Notional too small |
| `"Order was never placed, already canceled, or filled."` | Stale cancel |
| `"User or API Wallet does not exist"` | Bad key or no collateral |
| `"Insufficient margin"` | Not enough USDC deposited |
| `"Asset not found"` | Wrong asset index — re-fetch `meta` |
| `"tickRejected"` | Price violates tick size rules |

---

## VALIDATION NOTES
*Added 2026-03-03 during structured validation pass.*

### Ambiguities / Minor Issues (No Content Changed)

**1. Nonce "strictly increasing" claim not sourced**
- Cheatsheet (Section 6) states: *"Nonces must be strictly increasing per account."*
- Official scraped docs (`05-exchange-endpoint.md`) only say: *"Recommended to use the current timestamp in milliseconds."* No strict-monotonic requirement is stated.
- **Action**: Label should read **UNKNOWN/VERIFY** until confirmed against the Nonces and API Wallets page (`https://hyperliquid.gitbook.io/hyperliquid-docs/for-developers/api/nonces-and-api-wallets`, not yet scraped).

**2. Some actions require nonce to match inside action body**
- For `usdSend`, `approveAgent`, and related actions, the scraped source shows the `nonce` field inside the `action` object must **match** the outer `nonce` field. This constraint is not mentioned in the cheatsheet.
- **Action**: When documenting those actions in full, add: `"nonce"` inside action = same value as outer `nonce`.

**3. Duplicate UNKNOWN/VERIFY on signing**
- The signing caveat appears twice: in the Section 4 intro (line ~344) and again in Section 6 (line ~588). Identical content. Minor redundancy; both instances are correct.

**4. Order status table is partial**
- The cheatsheet lists 11 order statuses. The official docs contain 22+ values, including: `vaultWithdrawalCanceled`, `openInterestCapCanceled`, `selfTradeCanceled`, `reduceOnlyCanceled`, `siblingFilledCanceled`, `delistedCanceled`, `liquidatedCanceled`, `scheduledCancel`, `perpMarginRejected`, `reduceOnlyRejected`, `badTriggerPxRejected`, `positionIncreaseAtOpenInterestCapRejected`, `tooAggressiveAtOpenInterestCapRejected`, `oracleRejected`, `perpMaxPositionRejected`, and others.
- The table is intentionally selective (most common cases). Full list: `docs/official/03-info-endpoint.md` lines ~606–724.

### Confirmed Correct

- All info endpoint `type` strings match `docs/official/03-info-endpoint.md` and `docs/official/04-perpetuals.md`.
- All exchange `action.type` strings match `docs/official/05-exchange-endpoint.md`.
- BTC asset index=0, ETH=1 are correctly marked **verify against live `meta`** (not hardcoded).
- Base URLs, WebSocket URLs, and Content-Type header all confirmed against scraped source.
- Rate-limit section correctly states numeric values are **UNKNOWN/VERIFY** and references the official rate-limits page.
- All UNKNOWN/VERIFY and TODO markers are preserved.
