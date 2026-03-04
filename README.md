# HypeMyBags

Hyperliquid perpetuals trade-planning tool.

Enter entry, stop, and risk budget → get position size, TP ladder, break-even, and liquidation estimate. Live BTC market data card. Save and export plans. Mobile-first PWA installable from your phone's browser.

---

## Architecture

```
HypeMyBags/
├── crates/
│   ├── risk_engine/   — deterministic position-sizing math (rust_decimal, no f64)
│   ├── hype_client/   — read-only Hyperliquid + Binance market data client
│   └── server/        — Axum REST API (4 endpoints, CORS, Discord alerts)
├── web/               — React + Vite + TypeScript + Tailwind PWA (3 screens)
└── docs/DERIVED/      — risk_math.md: full formula derivation + worked example
```

No wallet. No private keys. No execution. Read-only market data + local math only.

---

## Quick Start

### Prerequisites

- Rust stable (≥ 1.75) — `rustup update stable`
- Node.js ≥ 18 + npm

### 1 — Clone and configure

```bash
git clone <repo>
cd HypeMyBags
cp .env.example .env
# Edit .env if you want Discord alerts or a non-3000 port
```

### 2 — Run the API server

```bash
cargo run -p server
# Listening on http://0.0.0.0:3000
```

### 3 — Run the web app

```bash
cd web
cp ../.env.example .env.local   # or create manually: VITE_API_BASE_URL=http://localhost:3000
npm install
npm run dev
# Open http://localhost:5173
```

---

## API Endpoints

| Method | Path | Description |
|--------|------|-------------|
| `GET` | `/api/health` | Liveness check — returns `{"status":"ok","version":"0.1.0"}` |
| `GET` | `/api/market/btc` | Live BTC-PERP snapshot (mark, oracle, funding, bid/ask, Binance) |
| `POST` | `/api/calc` | Trade calculator — accepts `CalcRequest`, returns `CalcResponse` |
| `POST` | `/api/alerts/test` | Fetch live market, evaluate alert conditions, fire to webhook |

### POST /api/calc — example

```bash
curl -s -X POST http://localhost:3000/api/calc \
  -H 'Content-Type: application/json' \
  -d '{
    "equity_usdc":      "100000",
    "risk_budget_usdc": "500",
    "entry_px":         "110000",
    "stop_px":          "109000",
    "direction":        "LONG",
    "fee_bps":          "35",
    "slippage_bps":     "10",
    "leverage":         10,
    "sz_decimals":      5
  }' | jq .
```

`fee_bps` and `slippage_bps` are **tenths-of-basis-point per side** (`"35"` = 3.5 bps = 0.035%).

---

## Tests

```bash
# All risk_engine tests (15 total — 5 unit + 10 integration)
cargo test -p risk_engine

# Full workspace
cargo test --workspace
```

---

## Configuration

All server config is via environment variables. See [`.env.example`](.env.example) for the full list with defaults and comments.

---

## Formulas

Full derivation, algebraic proof, worked numeric example, and validation notes:
[`docs/DERIVED/risk_math.md`](docs/DERIVED/risk_math.md)

Key formula (closed-form, no iteration):

```
units = risk_budget / (|entry − stop| + entry × combined_bps / 100_000)
```

Position size is **floored** (never rounded up) to `sz_decimals` decimal places.

---

## Security Model

- **No wallet, no private keys, no transaction signing.**
- Market data is read-only from public Hyperliquid and Binance endpoints.
- No user accounts, no authentication, no persistent database.
- All calculations run locally in the browser or server process.
- CORS is open (`*`) — this is a local-first dev tool.
