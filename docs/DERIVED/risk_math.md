# Risk Math — Deterministic Formulas

All arithmetic uses **integer or fixed-point math** unless explicitly noted. No floats.
Monetary values are denominated in USDC. Sizes are in base asset units.
Last compiled: 2026-03-03

---

## Section 1 — Inputs

| Symbol | Type | Unit | Description |
|--------|------|------|-------------|
| `equity` | integer (scaled) | USDC × 1e6 | Total account value (withdrawable + unrealised PnL) |
| `risk_budget` | integer (scaled) | USDC × 1e6 | Max loss acceptable on this trade (derived from equity × risk_pct) |
| `entry` | integer (scaled) | USDC × 1e6 | Intended fill price (use markPx or worst-case slippage price) |
| `stop` | integer (scaled) | USDC × 1e6 | Stop-loss price |
| `direction` | enum | — | `LONG` or `SHORT` |
| `fee_bps` | integer | tenths of bp | One-way (per-side) taker fee — e.g. 35 = 3.5 bps = 0.035% per side (verify current taker rate from official fees page — **TODO**) |
| `slippage_bps` | integer | tenths of bp | One-way (per-side) slippage estimate; set conservatively from `impactPxs` spread |
| `funding_rate` | integer (scaled) | rate × 1e9 | Current 1h funding rate; used for holding-cost estimate only |

> **Scaling convention throughout this file:** monetary values are in USDC with 6 decimal places (1 USDC = 1,000,000 units). Rates are scaled to 1e9. All division uses integer truncation (floor) unless a rounding section specifies otherwise.

---

## Section 2 — Position Sizing

### 2.1 Stop Distance

```
// For LONG:  stop is below entry
stop_dist = entry - stop          // always positive; LONG: entry > stop

// For SHORT: stop is above entry
stop_dist = stop - entry          // always positive; SHORT: stop > entry

// Assert stop_dist > 0 before proceeding
```

### 2.2 One-Way Exit Cost Per Unit

One-way cost (fee + slippage) to exit one base unit of the position at the entry price.

```
// 1 tenth-of-bp = 0.1 bp = 0.001% = 0.00001 as a decimal fraction
// Correct divisor for tenths-of-bp: 100_000
//
// cost_per_unit is in USDC × 1e6 (same scale as entry)

cost_per_unit = entry * (fee_bps + slippage_bps) / 100_000
```

### 2.3 Units (Position Size) — Closed-Form

Solving `total_loss = risk_budget` where total loss = price-move loss + exit cost:

```
// ALGEBRAIC PROOF:
//   total_loss = units × stop_dist + units × cost_per_unit
//              = units × (stop_dist + cost_per_unit)
//   Constraint: total_loss = risk_budget
//   Solving:    units = risk_budget / (stop_dist + cost_per_unit)   ← exact, no iteration
//
// Dimensionality check (USDC×1e6 throughout):
//   risk_budget   — USDC×1e6
//   stop_dist     — USDC×1e6 per base unit
//   cost_per_unit — USDC×1e6 per base unit
//   → units_raw   = (USDC×1e6) / (USDC×1e6 / unit) = pure base units  ✓
//
// cost_per_unit models the exit-leg only (taker fee + slippage on close).
// Entry fees are a sunk cost at fill time and do NOT affect position size.

units_raw = risk_budget / (stop_dist + cost_per_unit)
// units_raw is in pure base asset units (USDC×1e6 / USDC×1e6 per unit = dimensionless)

// Then apply lot-size rounding (see Section 6)
units = floor_to_step(units_raw, sz_step)
```

### 2.4 Notional

```
notional = units * entry / PRECISION
// PRECISION = 1e6 (cancel the USDC scaling on entry)
```

### 2.5 Required Margin

```
// leverage is an integer (e.g. 10 for 10×)
margin_required = notional / leverage
```

> **TODO**: Exact lot step and `szDecimals` for BTC must be fetched from `{"type":"meta"}` response field `universe[0].szDecimals`. See `docs/official/02-api.md` → Tick and lot size. Currently `szDecimals=5` for BTC → min step = 0.00001 BTC.

```
// ═══════════════════════════════════════════════════════════════════════════
// WORKED EXAMPLE — BTC LONG (Section 2 full walkthrough)
// Fixed-point scaling as defined above. funding_rate = 0 (excluded).
// ═══════════════════════════════════════════════════════════════════════════
//
// INPUTS:
//   entry          = 110_000_000_000   ($110,000 × 1e6)
//   stop           = 109_000_000_000   ($109,000 × 1e6)
//   risk_budget    =     500_000_000   ($500 × 1e6)
//   fee_bps        = 35                (one-way taker, tenths-of-bp)
//   slippage_bps   = 10                (one-way, tenths-of-bp)
//   leverage       = 10
//   max_leverage   = 50                (BTC — from contract specs)
//
// ── STEP 1 — DERIVED VALUES ─────────────────────────────────────────────────
//
//   stop_dist         = 110_000_000_000 - 109_000_000_000
//                     = 1_000_000_000                         (= $1,000)
//
//   cost_per_unit     = 110_000_000_000 × (35 + 10) / 100_000
//                     = 110_000_000_000 × 45 / 100_000
//                     = 49_500_000                            (= $49.50 per BTC, exit side)
//
//   effective_stop    = 1_000_000_000 + 49_500_000
//                     = 1_049_500_000                         (= $1,049.50)
//
//   units_raw         = 500_000_000 / 1_049_500_000 = 0.47641734... BTC
//   units (floored)   = floor(0.47641734 × 1e5) / 1e5
//                     = 47641 / 1e5
//                     = 0.47641 BTC
//
// ── STEP 2 — NOTIONAL + MARGIN ──────────────────────────────────────────────
//
//   notional          = 0.47641 × 110_000_000_000 / 1_000_000
//                     = 0.47641 × $110,000
//                     = $52,405.10
//
//   margin_required   = $52,405.10 / 10 = $5,240.51
//
// ── STEP 3 — 1R TARGET + BREAK-EVEN ────────────────────────────────────────
//
//   tp_1R             = 110_000_000_000 + 1_000_000_000 = 111_000_000_000  (= $111,000)
//
//   be_move           = 110_000_000_000 × (2 × (35 + 10)) / 100_000
//                     = 110_000_000_000 × 90 / 100_000
//                     = 99_000_000                            (= $99.00)
//
//   be_price_long     = 110_000_000_000 + 99_000_000 = 110_099_000_000  (= $110,099)
//
// ── STEP 4 — LIQUIDATION ESTIMATE (isolated, approximate) ───────────────────
//
//   imf               = 1_000_000 / 10          = 100_000   (= 10%)
//   mmf               = 1_000_000 / (2 × 50)   =  10_000   (= 1%)
//
//   liq_px_long       = 110_000_000_000 × (1_000_000 - 100_000 + 10_000) / 1_000_000
//                     = 110_000_000_000 × 910_000 / 1_000_000
//                     = 100_100_000_000                      (= $100,100)
//
//   liq_dist_usdc     = $110,000 - $100,100 = $9,900
//   liq_dist_pct      = 9,900 / 110,000 × 100 = 9.0%        (= imf - mmf = 10% - 1%)
//
// ── RISK VERIFICATION ────────────────────────────────────────────────────────
//
//   price_loss_at_stop = $1,000 × 0.47641           = $476.41
//   exit_cost          = $52,405.10 × 45 / 100_000  =  $23.58
//   total_loss_at_stop = $476.41 + $23.58            = $499.99  ✓ (target $500; $0.01 from flooring)
```

---

## Section 3 — R-Multiple TP Ladder

Define `R` as the dollar risk in this trade (= `stop_dist × units`).

```
R = stop_dist * units    // in USDC × 1e6 (stop_dist in USDC×1e6/unit × pure units)
// To express R in plain USDC: R_usd = R / 1_000_000
```

### 3.1 LONG TP Prices

```
// Price move for 1R = R / units = stop_dist
// TP at nR: price must move n × stop_dist above entry

tp_1R = entry + 1 * stop_dist
tp_2R = entry + 2 * stop_dist
tp_3R = entry + 3 * stop_dist
```

### 3.2 SHORT TP Prices

```
// For shorts, price must fall n × stop_dist below entry

tp_1R = entry - 1 * stop_dist
tp_2R = entry - 2 * stop_dist
tp_3R = entry - 3 * stop_dist
```

### 3.3 PnL at Each TP Level (before fees)

```
// Gross PnL at nR TP (for size `units`)
pnl_gross_1R = stop_dist * units / PRECISION
pnl_gross_2R = 2 * stop_dist * units / PRECISION
pnl_gross_3R = 3 * stop_dist * units / PRECISION
```

### 3.4 Net PnL at Each TP Level (after fees + slippage)

```
// ACCOUNTING MODEL: Entry cost is assumed deducted at fill time (sunk cost).
// TP math models incremental exit PnL only — from fill price to TP price.
// For true inception-to-exit net PnL, subtract entry_cost separately:
//   entry_cost = notional × (fee_bps + slippage_bps) / 100_000
//
// notional is in plain USDC (= units × entry / 1_000_000, from Section 2.4)
// One-way cost rate = (fee_bps + slippage_bps) / 100_000

exit_cost = notional * (fee_bps + slippage_bps) / 100_000

// Note: pnl_net_nR below deducts exit cost only. Entry cost (also exit_cost) is
// a sunk cost not reflected here. For true inception-to-exit net PnL, also subtract
// an equal entry_cost = notional × (fee_bps + slippage_bps) / 100_000.
pnl_net_1R = pnl_gross_1R - exit_cost
pnl_net_2R = pnl_gross_2R - exit_cost
pnl_net_3R = pnl_gross_3R - exit_cost
```

---

## Section 4 — Break-Even Move

The break-even price is the price at which the trade covers all entry + exit fees and slippage.

```
// fee_bps and slippage_bps are each one-way (per-side) in tenths-of-bp
// Round trip = 2× (entry side + exit side)

total_cost_bps = 2 * (fee_bps + slippage_bps)   // round trip, in tenths-of-bp

// Break-even move in USDC×1e6 (same scale as entry)
// Divisor 100_000 for tenths-of-bp: 1 unit = 0.1 bp = 0.001% = 1/100_000
be_move = entry * total_cost_bps / 100_000

// Break-even prices
be_price_long  = entry + be_move
be_price_short = entry - be_move
```

> Break-even move as a fraction of entry: `total_cost_bps / 100_000`.
> For BTC at typical fee_bps=35 + slippage_bps=10 per side: total_cost_bps = 90, rate = 90/100_000 = 0.09% = 9 bps round-trip — about $99 per $110k BTC.

---

## Section 5 — Liquidation Estimate

> **⚠ ESTIMATE ONLY.** The exact liquidation formula depends on margin mode (cross vs isolated), account-level margin summary, and the maintenance margin fraction for the specific asset. The official docs confirm maintenance margin = half of maximum initial margin fraction, but the full formula also depends on total cross-margin exposure and other open positions. Treat this as an approximation for isolated margin only.

### 5.1 Assumptions

- Isolated margin mode.
- No other positions on the account.
- `leverage` = user-set leverage (integer).
- Maintenance margin fraction: `mmf = 1 / (2 * max_leverage)` per contract specs (`official/06-contract-specifications.md`). For BTC max_leverage=50: `mmf = 0.01` (1%).
- No builder fees or cumulative funding considered in this estimate.

### 5.2 LONG Liquidation Estimate

```
// Initial margin fraction = 1 / leverage
imf = 1_000_000 / leverage   // scaled to 1e6

// Maintenance margin fraction (1e6 scale)
// For BTC: mmf = 10_000 (1% = 0.01)
// TODO: fetch max_leverage per asset from meta.universe[i].maxLeverage
//       then mmf = 1_000_000 / (2 * max_leverage)
mmf = 1_000_000 / (2 * max_leverage)

// Liquidation price (approximate, isolated)
// Price at which margin_used = maintenance_margin_required
//
// For long: liq_px ≈ entry × (1 - imf + mmf)
// In scaled integer form:
liq_px_long = entry * (1_000_000 - imf + mmf) / 1_000_000
```

### 5.3 SHORT Liquidation Estimate

```
// For short: liq_px ≈ entry × (1 + imf - mmf)
liq_px_short = entry * (1_000_000 + imf - mmf) / 1_000_000
```

### 5.4 Distance to Liquidation

```
// LONG
liq_dist_long  = entry - liq_px_long
// As a fraction of entry: (imf - mmf) = (1/leverage - 1/(2*max_leverage))

// SHORT
liq_dist_short = liq_px_short - entry
```

### 5.5 Official Reference

- Contract specs: `docs/official/06-contract-specifications.md` (maintenance margin = half of maximum initial margin fraction).
- Margining details (full formula): `https://hyperliquid.gitbook.io/hyperliquid-docs/trading/margining` (**TODO**: scrape this page and add to docs).
- `clearinghouseState` response includes the actual `liquidationPx` per position — **use this as the authoritative value at runtime**, not the estimate above.

---

## Section 6 — Rounding Rules

### 6.1 Price (tick size)

```
// Round price to the nearest valid tick
// tick_size: smallest price increment for the asset
// TODO: fetch from official tick-and-lot-size page
//       https://hyperliquid.gitbook.io/hyperliquid-docs/for-developers/api/tick-and-lot-size
//       Add to docs/official/ after scraping

// Rounding mode for LIMIT orders: round toward less aggressive price
//   BUY  limit: round DOWN  (floor)
//   SELL limit: round UP    (ceiling)
// This ensures post-only orders don't cross the spread on tick rounding.

price_rounded_buy  = floor(price / tick_size) * tick_size
price_rounded_sell = ceil(price  / tick_size) * tick_size
```

> **TODO**: BTC tick size — see `docs/official/02-api.md` → Tick and lot size.

### 6.2 Size (lot step)

```
// szDecimals from meta: BTC = 5, ETH = 4
// sz_step = 10^(-szDecimals) as a fixed-point factor

// Always FLOOR size to valid step (reduces position, avoids rejection)
sz_step_btc = 1          // 0.00001 BTC in units of 1e-5
units_floored = floor(units_raw / sz_step_btc) * sz_step_btc
```

### 6.3 Minimum Order Notional

- Minimum order value: **$10 USD** (per official exchange endpoint error response).
- `notional` from Section 2.4 is in **plain USDC** (after dividing by PRECISION = 1e6).
- Always verify `notional >= 10` (plain USDC) before submitting.

### 6.4 Decimal Precision for API Strings

All price (`p`) and size (`s`) fields in the exchange endpoint must be submitted as **strings**, not numbers.

```
// Convert fixed-point integer back to decimal string for API submission
// price in USDC × 1e6 → format as string with 1 decimal place for BTC
// (BTC trades in whole dollar ticks — verify tick size)

// size in 1e5 BTC units → format with 5 decimal places
btc_size_string = format(units_floored, ".5f")
btc_price_string = format(price_rounded / 1_000_000.0, ".1f")   // verify tick precision
```

> **UNKNOWN/VERIFY**: Exact number of price decimal places required varies by asset and tick size. Submitting excess decimals may result in `tickRejected`. Fetch tick size from official docs before hardcoding.

---

## Section 7 — Funding Cost Estimate

Estimate funding cost for holding a position for `n_hours`:

```
// Hourly funding cost (positive = long pays, negative = long receives)
// funding_rate is scaled to 1e9 (e.g. 0.0000125 → 12500)

funding_cost_per_hour = notional * funding_rate / 1_000_000_000

// For n hours
funding_cost_total = funding_cost_per_hour * n_hours
```

> Source: funding rate from `metaAndAssetCtxs` response field `funding`. Charged every 1 hour.
> Funding impact notional for BTC/ETH = 20,000 USDC (from `docs/official/06-contract-specifications.md`).

---

## Section 8 — Parameter Reference (TODOs)

| Parameter | Status | Source |
|-----------|--------|--------|
| BTC tick size (price) | **TODO** | `docs/official/02-api.md` → Tick and lot size |
| BTC lot step (size) | Known: `szDecimals=5` (0.00001) | `metaAndAssetCtxs` live response |
| BTC max leverage | Known: 50 | `docs/official/06-contract-specifications.md` |
| Taker fee rate | **TODO/VERIFY** | `https://hyperliquid.gitbook.io/hyperliquid-docs/trading/fees` |
| Maker fee rate | **TODO/VERIFY** | Same fees page |
| Maintenance margin formula (cross mode) | **UNKNOWN/VERIFY** | `https://hyperliquid.gitbook.io/hyperliquid-docs/trading/margining` |
| Liquidation formula (full, cross margin) | **UNKNOWN/VERIFY** | Margining docs page (not yet scraped) |
| Rate limit numeric values | **TODO/VERIFY** | `docs/official/02-api.md` → Rate limits link |

---

## Section 9 — Numeric Stress Test (Deterministic Example)

BTC LONG trade. All values computed deterministically per formulas above.

```
// ── INPUTS ──────────────────────────────────────────────────────────────────
entry          = $110,000   → 110_000_000_000  (USDC×1e6)
stop           = $109,000   → 109_000_000_000  (USDC×1e6)
risk_budget    = $500       →     500_000_000  (USDC×1e6)
fee_bps        = 35         (tenths-of-bp, one-way taker)
slippage_bps   = 10         (tenths-of-bp, one-way)
leverage       = 10         (isolated)
max_leverage   = 50         (BTC — from contract specs)
szDecimals     = 5          (BTC — 0.00001 BTC min step)

// ── SECTION 2.1 — Stop Distance ─────────────────────────────────────────────
stop_dist = 110_000_000_000 - 109_000_000_000 = 1_000_000_000   (= $1,000)

// ── SECTION 2.2 — Cost Per Unit ─────────────────────────────────────────────
cost_per_unit = 110_000_000_000 × (35 + 10) / 100_000
              = 110_000_000_000 × 45 / 100_000
              = 49_500_000   (= $49.50 per BTC, exit side)

// ── SECTION 2.3 — Units (Closed-Form) ───────────────────────────────────────
denominator = 1_000_000_000 + 49_500_000 = 1_049_500_000   (= $1,049.50)
units_raw   = 500_000_000 / 1_049_500_000 = 0.47641734... BTC
units       = floor to 0.00001 BTC → 0.47641 BTC   (integer: 47641 in 1e-5 units)

// ── SECTION 2.4 — Notional ──────────────────────────────────────────────────
notional = 0.47641 × $110,000 = $52,405.10

// ── SECTION 2.5 — Margin Required ───────────────────────────────────────────
margin_required = $52,405.10 / 10 = $5,240.51

// ── SECTION 4 — Break-Even ──────────────────────────────────────────────────
total_cost_bps = 2 × (35 + 10) = 90 tenths-of-bp   (= 9 bps round-trip = 0.09%)
be_move        = 110_000_000_000 × 90 / 100_000 = $99.00
be_price_long  = $110,000 + $99 = $110,099

// ── SECTION 3.1 — 1R TP Price ───────────────────────────────────────────────
tp_1R = $110,000 + $1,000 = $111,000

// ── SECTION 5.2 — Liquidation Estimate (isolated, approximate) ──────────────
imf = 1_000_000 / 10   = 100_000   (= 10%)
mmf = 1_000_000 / 100  =  10_000   (= 1%;  max_leverage=50 → 2×50=100)
liq_px_long = 110_000_000_000 × (1_000_000 - 100_000 + 10_000) / 1_000_000
            = 110_000_000_000 × 910_000 / 1_000_000
            = $100,100   (liq distance = $9,900 below entry)

// ── RISK VERIFICATION ────────────────────────────────────────────────────────
price_loss_at_stop = $1,000 × 0.47641         = $476.41
exit_cost          = $52,405.10 × 45/100_000  = $23.58
total_loss_at_stop = $476.41 + $23.58         = $499.99   ✓ (≈ $500; $0.01 from flooring units)
```

> Risk check passes to within $0.01 — entirely explained by flooring 0.47641734 → 0.47641.
> Liquidation ($100,100) is well below stop ($109,000) with 10× leverage. ✓

---

## VALIDATION NOTES
*Added 2026-03-03 during structured validation pass.*

### Bugs Fixed in This Pass

| # | Section | Issue | Fix Applied |
|---|---------|-------|-------------|
| 1 | Section 1 — `fee_bps` | Label said "Round-trip fee … per side" — self-contradictory; also example `70 = 7 bps` was wrong with old divisor | Changed to "One-way (per-side)" with example `35 = 3.5 bps` |
| 2 | Sections 2.2, 3.4, 4 | Divisor `1_000_000` undercosted fees by 10×. For tenths-of-bp, correct divisor is `100_000` (verified: `35 / 100_000 = 3.5 bps ✓`) | All cost divisors changed to `100_000` |
| 3 | Sections 2.2 + 2.3 | Circular reference: `risk_budget_adj` depended on `units`, `units` depended on `risk_budget_adj` | Replaced with closed-form: `units = risk_budget / (stop_dist + cost_per_unit)` — proven exact, no iteration required |
| 4 | Section 6.3 | Min-notional check used `10_000_000` (USDC×1e6), but `notional` is in plain USDC after the `/PRECISION` in Section 2.4 — off by 6 orders of magnitude | Changed to `notional >= 10` (plain USDC) |
| 5 | Section 3 — R definition | Comment claimed "both factors cancel to give USDC" — incorrect; `stop_dist × units` is in USDC×1e6, not plain USDC | Fixed comment; added explicit `/1_000_000` for plain-USD conversion |
| 6 | Section 4 — BE example | Example `0.009%` and `$10 per $110k BTC` used old divisor | Updated to `0.09%`, `9 bps round-trip`, `~$99 per $110k BTC` |

### Known Limitations (Not Fixed — Acceptable)

- **pnl_net (Section 3.4)** only deducts exit cost; does not deduct entry cost. For true inception-to-TP net PnL, caller should subtract an additional `entry_cost = notional × (fee_bps + slippage_bps) / 100_000`. Added inline comment.
- **Liquidation estimate (Section 5)** is valid for isolated margin only with no other open positions. Runtime code must use `clearinghouseState.position.liquidationPx` as the authoritative value.
- **TP exit price approximation (Section 3.4)**: `exit_cost` uses `notional` (at entry price), not the actual TP-price notional. For small R-multiples on BTC this difference is negligible; for multi-R targets it slightly understates exit cost.
