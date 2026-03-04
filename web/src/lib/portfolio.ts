// ── Portfolio library ─────────────────────────────────────────────────────────
//
// Pure, deterministic math for portfolio-level risk metrics.
// No I/O. No React. No side-effects (except localStorage CRUD helpers).
//
// All dollar amounts are plain JS numbers (display-only; never fed back to the
// server as Decimal inputs).

// ── Constants ─────────────────────────────────────────────────────────────────

/** Maintenance margin fraction for BTC at max leverage (1 / (2 × 50)). */
export const MMF = 0.01;

/** Cluster positions within this fraction of the anchor liq price. */
export const CLUSTER_THRESHOLD_PCT = 0.02;

/** Fraction of portfolio gross notional at which a cluster is "high concentration". */
const CONCENTRATION_THRESHOLD = 0.40;

/** localStorage key for portfolio positions. */
const POSITIONS_KEY = 'hmb_portfolio_positions';

/** localStorage key for account equity (USDC string). */
const EQUITY_KEY = 'hmb_portfolio_equity';

/** localStorage key for HL address. */
const ADDRESS_KEY = 'hmb_address';

// ── Types ─────────────────────────────────────────────────────────────────────

export interface PortfolioPosition {
  /** Stable ID (timestamp-based, generated at creation). */
  id: string;
  /** Coin ticker, e.g. "BTC", "ETH". */
  coin: string;
  /** Position size in coin units (positive). */
  size: number;
  /** Entry price in USDC. */
  entryPx: number;
  /** Isolated leverage (e.g. 10). */
  leverage: number;
  direction: 'LONG' | 'SHORT';
  /** ISO string of when this position was added to the portfolio. */
  addedAt: string;
  /** Live mid price from /api/market/all-mids (populated at runtime, not persisted). */
  markPx?: number;
  // ── Optional HL import fields (do NOT affect existing math) ────────────
  /** "isolated" or "cross". Only present on imported positions. */
  marginType?: 'isolated' | 'cross';
  /** HL-reported liquidation price. Null for cross-margin. */
  hlLiquidationPx?: number | null;
  /** HL-reported margin used (USDC). */
  hlMarginUsed?: number;
  /** HL-reported unrealized PnL (USDC). */
  hlUnrealizedPnl?: number;
  /** True when this position was imported from HL (not manually entered). */
  imported?: boolean;
}

export interface PortfolioAggregate {
  /** Σ |size × mark| — gross notional regardless of direction. */
  grossNotional: number;
  /** |Σ (sign × size × mark)| — net notional (LONG–SHORT offset). */
  netNotional: number;
  /** Gross notional / account equity. Null if no equity set. */
  effectiveLeverageGross: number | null;
  /** Net notional / account equity. Null if no equity set. */
  effectiveLeverageNet: number | null;
  /** Account equity used for leverage calculations. */
  accountEquity: number | null;
  /** Estimated total isolated margin used / account equity. Null if no equity. */
  marginUtilization: number | null;
}

export interface LiquidationCluster {
  /** Liquidation price of the first (lowest) position in the cluster — the anchor. */
  anchorPx: number;
  /** Minimum liq_px among positions in this cluster. */
  minLiqPx: number;
  /** Maximum liq_px among positions in this cluster. */
  maxLiqPx: number;
  /** Number of positions in the cluster. */
  count: number;
  /** Combined gross notional of positions in this cluster (USDC). */
  grossNotional: number;
  /** Fraction of total portfolio gross notional in this cluster (0–1). */
  notionalPct: number;
  /** True when notionalPct > 40% — high concentration warning. */
  highConcentration: boolean;
}

export interface MarginOptAddOption {
  /** Additional margin to deposit (USDC). */
  deltaMargin: number;
  /** Estimated new liquidation price after adding margin. */
  newLiqPx: number;
  /** New liquidation buffer % (distance from mark to liq as % of mark). */
  newBufferPct: number;
}

export interface MarginOptLevOption {
  /** Target leverage (integer). */
  targetLeverage: number;
  /** Estimated new liquidation price at target leverage. */
  newLiqPx: number;
  /** Estimated capital freed (USDC). */
  capitalFreed: number;
}

export interface MarginOptCloseOption {
  /** Fraction to close (0.25 / 0.50 / 0.75). */
  closePct: number;
  /** Position size remaining after partial close (coin units). */
  newSize: number;
  /** Estimated margin freed (USDC). */
  marginFreed: number;
}

export interface TargetMarginResult {
  /** Additional margin to deposit (USDC). */
  deltaMargin: number;
  /** New liquidation buffer % after adding margin. */
  newBufferPct: number;
}

export interface TargetLeverageResult {
  /** Target leverage to achieve the desired liq price. */
  targetLeverage: number;
  /** Change in capital required (positive = need more margin, negative = freed). */
  capitalChange: number;
}

export interface SmartRecommendation {
  /** Current estimated liquidation price. */
  currentLiqPx: number;
  /** Suggested safer liquidation price. */
  suggestedLiqPx: number;
  /** Exact USDC to add for the suggested target. */
  addMarginAmount: number;
  /** Alternative: reduce to this leverage instead. */
  alternativeLeverage: number | null;
  /** Current buffer % (distance from mark to liq). */
  currentBufferPct: number;
  /** Buffer % after applying the suggestion. */
  newBufferPct: number;
  /** Severity: 'critical' | 'high' | 'moderate' | 'healthy'. */
  severity: 'critical' | 'high' | 'moderate' | 'healthy';
}

// ── Liquidation price helpers ─────────────────────────────────────────────────

/** Estimate isolated-margin liquidation price for a LONG position.
 *  Formula: entry × (1 − IMF + MMF)  where IMF = 1/leverage. */
export function liqPxLong(entryPx: number, leverage: number): number {
  const imf = 1 / leverage;
  return entryPx * (1 - imf + MMF);
}

/** Estimate isolated-margin liquidation price for a SHORT position.
 *  Formula: entry × (1 + IMF − MMF)  where IMF = 1/leverage. */
export function liqPxShort(entryPx: number, leverage: number): number {
  const imf = 1 / leverage;
  return entryPx * (1 + imf - MMF);
}

/** Estimate liquidation price for a position, dispatching on direction. */
export function liqPxForPosition(pos: Pick<PortfolioPosition, 'entryPx' | 'leverage' | 'direction'>): number {
  return pos.direction === 'LONG'
    ? liqPxLong(pos.entryPx, pos.leverage)
    : liqPxShort(pos.entryPx, pos.leverage);
}

// ── Aggregate totals ──────────────────────────────────────────────────────────

/** Compute portfolio-level aggregate metrics (effective leverage, margin utilization). */
export function computeAggregate(
  positions: PortfolioPosition[],
  accountEquity: number | null,
): PortfolioAggregate {
  let grossNotional = 0;
  let netRaw = 0;
  let totalMarginUsed = 0;

  for (const pos of positions) {
    const mark = pos.markPx ?? pos.entryPx;
    const notional = pos.size * mark;
    grossNotional += notional;
    netRaw += pos.direction === 'LONG' ? notional : -notional;
    totalMarginUsed += notional / pos.leverage;
  }

  const netNotional = Math.abs(netRaw);

  let effectiveLeverageGross: number | null = null;
  let effectiveLeverageNet: number | null = null;
  let marginUtilization: number | null = null;

  if (accountEquity !== null && accountEquity > 0) {
    effectiveLeverageGross = grossNotional / accountEquity;
    effectiveLeverageNet   = netNotional   / accountEquity;
    marginUtilization      = totalMarginUsed / accountEquity;
  }

  return {
    grossNotional,
    netNotional,
    effectiveLeverageGross,
    effectiveLeverageNet,
    accountEquity,
    marginUtilization,
  };
}

// ── Liquidation clustering ────────────────────────────────────────────────────

/**
 * Group positions into liquidation price clusters.
 *
 * Algorithm (plan §4.5):
 * 1. Sort by liq_px ascending.
 * 2. Start a cluster with the first position as the anchor.
 * 3. A subsequent position joins the current cluster when
 *    |liq_i − anchor| / anchor ≤ CLUSTER_THRESHOLD_PCT.
 * 4. Otherwise open a new cluster with that position as anchor.
 */
export function clusterPositions(
  positions: PortfolioPosition[],
): LiquidationCluster[] {
  if (positions.length === 0) return [];

  // Compute liq_px and notional for each position.
  const items = positions.map(pos => ({
    pos,
    liqPx:    liqPxForPosition(pos),
    notional: pos.size * (pos.markPx ?? pos.entryPx),
  }));

  // Sort by liqPx ascending.
  items.sort((a, b) => a.liqPx - b.liqPx);

  // Compute total GROSS notional (Σ |size × mark|, sign-free) for the
  // concentration denominator.  Must not use net notional — LONG/SHORT offsets
  // would understate cluster weight and suppress the concentration warning.
  const totalNotional = items.reduce((s, i) => s + i.notional, 0);

  const clusters: LiquidationCluster[] = [];
  let current: typeof items = [];

  for (const item of items) {
    if (current.length === 0) {
      current.push(item);
    } else {
      const anchor = current[0].liqPx; // anchor = first element's liq_px
      if (Math.abs(item.liqPx - anchor) / anchor <= CLUSTER_THRESHOLD_PCT) {
        current.push(item);
      } else {
        clusters.push(buildCluster(current, totalNotional));
        current = [item];
      }
    }
  }
  if (current.length > 0) {
    clusters.push(buildCluster(current, totalNotional));
  }

  return clusters;
}

function buildCluster(
  items: { pos: PortfolioPosition; liqPx: number; notional: number }[],
  totalNotional: number,
): LiquidationCluster {
  const liqPxs   = items.map(i => i.liqPx);
  const notional = items.reduce((s, i) => s + i.notional, 0);
  const notPct   = totalNotional > 0 ? notional / totalNotional : 0;
  return {
    anchorPx:         items[0].liqPx,
    minLiqPx:         Math.min(...liqPxs),
    maxLiqPx:         Math.max(...liqPxs),
    count:            items.length,
    grossNotional:    notional,
    notionalPct:      notPct,
    highConcentration: notPct > CONCENTRATION_THRESHOLD,
  };
}

// ── Margin Optimizer ──────────────────────────────────────────────────────────

/** Option A: Add margin (at +10%, +25%, +50% of current initial margin). */
export function addMarginOptions(pos: PortfolioPosition): MarginOptAddOption[] {
  const mark         = pos.markPx ?? pos.entryPx;
  const notional     = pos.size * mark;
  const currentMargin = notional / pos.leverage;
  const deltas        = [0.10, 0.25, 0.50];

  return deltas.map(d => {
    const deltaM    = currentMargin * d;
    const newMargin = currentMargin + deltaM;
    const newImf    = newMargin / notional;
    const newLiqPx  = pos.direction === 'LONG'
      ? pos.entryPx * (1 - newImf + MMF)
      : pos.entryPx * (1 + newImf - MMF);
    const newBufferPct = pos.direction === 'LONG'
      ? ((mark - newLiqPx) / mark) * 100
      : ((newLiqPx - mark) / mark) * 100;
    return { deltaMargin: deltaM, newLiqPx, newBufferPct };
  });
}

/** Option B: Reduce leverage (to 2×, 5×, or 10× — only values below current). */
export function reduceLeverageOptions(pos: PortfolioPosition): MarginOptLevOption[] {
  const mark     = pos.markPx ?? pos.entryPx;
  const notional = pos.size * mark;
  // Use fixed absolute targets rather than relative offsets.
  // Only offer targets that are strictly below the current leverage so every
  // suggestion meaningfully reduces risk.
  const targets  = [2, 5, 10]
    .filter(n => n < pos.leverage)
    .sort((a, b) => b - a); // descending: largest target first (smallest cut first)

  return targets.map(t => {
    const newImf    = 1 / t;
    const newLiqPx  = pos.direction === 'LONG'
      ? pos.entryPx * (1 - newImf + MMF)
      : pos.entryPx * (1 + newImf - MMF);
    const capitalFreed = notional * (1 / pos.leverage - 1 / t);
    return { targetLeverage: t, newLiqPx, capitalFreed };
  });
}

/** Option C: Partial close (25%, 50%, 75% of size). */
export function partialCloseOptions(pos: PortfolioPosition): MarginOptCloseOption[] {
  const mark         = pos.markPx ?? pos.entryPx;
  const notional     = pos.size * mark;
  const currentMargin = notional / pos.leverage;
  const closePcts     = [0.25, 0.50, 0.75];

  return closePcts.map(pct => ({
    closePct:    pct,
    newSize:     pos.size * (1 - pct),
    marginFreed: currentMargin * pct,
  }));
}

// ── Target-Based Margin Optimizer ─────────────────────────────────────────────

/**
 * Reverse calculation: given a target liquidation price, compute how much
 * additional margin is needed.
 *
 * Supports both LONG and SHORT positions.
 *
 * Guardrails:
 * - LONG target must be < markPx (liq is below market)
 * - SHORT target must be > markPx (liq is above market)
 * - deltaMargin must be > 0 (target not already met)
 * - newMargin must be ≤ notional (leverage ≥ 1×)
 */
export function marginForTargetLiqPx(
  pos: PortfolioPosition,
  targetLiqPx: number,
  mmf: number = MMF,
): TargetMarginResult | null {
  const mark     = pos.markPx ?? pos.entryPx;
  const notional = pos.size * mark;
  const currentMargin = notional / pos.leverage;

  // Guardrail: reject impossible targets relative to mark price
  if (pos.direction === 'LONG'  && targetLiqPx >= mark) return null;
  if (pos.direction === 'SHORT' && targetLiqPx <= mark) return null;
  if (targetLiqPx <= 0) return null;

  // Solve for newMargin from liq price formula
  let newMargin: number;
  if (pos.direction === 'LONG') {
    // liqPx = entry × (1 - newMargin/notional + mmf)
    // newMargin = notional × (1 - targetLiqPx/entry + mmf)
    newMargin = notional * (1 - targetLiqPx / pos.entryPx + mmf);
  } else {
    // liqPx = entry × (1 + newMargin/notional - mmf)
    // newMargin = notional × (targetLiqPx/entry - 1 + mmf)
    newMargin = notional * (targetLiqPx / pos.entryPx - 1 + mmf);
  }

  // Guardrail: prevent margin > notional (leverage < 1×)
  if (newMargin > notional) return null;

  const deltaMargin = newMargin - currentMargin;

  // Guardrail: clamp — if delta ≤ 0, target is already met or invalid
  if (deltaMargin <= 0) return null;

  const newBufferPct = pos.direction === 'LONG'
    ? ((mark - targetLiqPx) / mark) * 100
    : ((targetLiqPx - mark) / mark) * 100;

  return { deltaMargin, newBufferPct };
}

/**
 * Reverse calculation: what leverage achieves a target liquidation price?
 *
 * Supports both LONG and SHORT positions.
 *
 * Guardrails:
 * - Same directional validation as marginForTargetLiqPx
 * - Reject leverage < 1×
 */
export function leverageForTargetLiqPx(
  pos: PortfolioPosition,
  targetLiqPx: number,
  mmf: number = MMF,
): TargetLeverageResult | null {
  const mark     = pos.markPx ?? pos.entryPx;
  const notional = pos.size * mark;

  // Guardrail: reject impossible targets relative to mark price
  if (pos.direction === 'LONG'  && targetLiqPx >= mark) return null;
  if (pos.direction === 'SHORT' && targetLiqPx <= mark) return null;
  if (targetLiqPx <= 0) return null;

  // Solve for leverage from liq price formula
  let targetLeverage: number;
  if (pos.direction === 'LONG') {
    // liqPx = entry × (1 - 1/lev + mmf)
    // 1/lev = 1 + mmf - targetLiqPx/entry
    const invLev = 1 + mmf - targetLiqPx / pos.entryPx;
    if (invLev <= 0) return null;
    targetLeverage = 1 / invLev;
  } else {
    // liqPx = entry × (1 + 1/lev - mmf)
    // 1/lev = targetLiqPx/entry - 1 + mmf
    const invLev = targetLiqPx / pos.entryPx - 1 + mmf;
    if (invLev <= 0) return null;
    targetLeverage = 1 / invLev;
  }

  // Guardrail: reject leverage < 1×
  if (targetLeverage < 1) return null;

  // Capital change: difference in margin at new vs current leverage
  const newMargin     = notional / targetLeverage;
  const currentMargin = notional / pos.leverage;
  const capitalChange = newMargin - currentMargin;

  return { targetLeverage: Math.round(targetLeverage * 10) / 10, capitalChange };
}

/**
 * Smart recommendation: automatically suggest the optimal margin adjustment
 * based on current buffer severity.
 *
 * Returns null if the position is cross-margin (can't estimate liq).
 */
export function smartMarginRecommendation(
  pos: PortfolioPosition,
  mmf: number = MMF,
): SmartRecommendation | null {
  if (pos.marginType === 'cross') return null;

  const mark        = pos.markPx ?? pos.entryPx;
  const currentLiqPx = liqPxForPosition(pos);

  // Current buffer: distance from mark to liq as % of mark
  const currentBufferPct = pos.direction === 'LONG'
    ? ((mark - currentLiqPx) / mark) * 100
    : ((currentLiqPx - mark) / mark) * 100;

  // Determine severity and target buffer
  let severity: SmartRecommendation['severity'];
  let targetBufferPct: number;
  if (currentBufferPct < 5) {
    severity = 'critical';
    targetBufferPct = 10;
  } else if (currentBufferPct < 10) {
    severity = 'high';
    targetBufferPct = 15;
  } else if (currentBufferPct < 15) {
    severity = 'moderate';
    targetBufferPct = 20;
  } else {
    severity = 'healthy';
    targetBufferPct = currentBufferPct; // no change needed
  }

  // Compute suggested liq price from target buffer
  const suggestedLiqPx = pos.direction === 'LONG'
    ? mark * (1 - targetBufferPct / 100)
    : mark * (1 + targetBufferPct / 100);

  // Get margin needed for that target (may be null if position is already safe)
  const marginResult = severity !== 'healthy'
    ? marginForTargetLiqPx(pos, suggestedLiqPx, mmf)
    : null;
  const leverageResult = severity !== 'healthy'
    ? leverageForTargetLiqPx(pos, suggestedLiqPx, mmf)
    : null;

  return {
    currentLiqPx,
    suggestedLiqPx,
    addMarginAmount: marginResult?.deltaMargin ?? 0,
    alternativeLeverage: leverageResult?.targetLeverage ?? null,
    currentBufferPct,
    newBufferPct: severity !== 'healthy' ? targetBufferPct : currentBufferPct,
    severity,
  };
}

// ── R6 Rounding: suggestion dollar display ────────────────────────────────────

/**
 * R6 rounding for margin optimizer suggestions.
 * ≥ $500 → round to nearest $100, < $500 → round to nearest $50.
 * Prefix "~$".
 */
export function roundSuggestionAmount(amount: number): string {
  const abs     = Math.abs(amount);
  const rounded = abs >= 500
    ? Math.round(abs / 100) * 100
    : Math.round(abs / 50)  * 50;
  return '~$' + rounded.toLocaleString('en-US');
}

/** Format a price in short form: "$110,000" (no decimals for large prices). */
export function fmtPriceShort(px: number): string {
  return '$' + Math.round(px).toLocaleString('en-US');
}

/** Format a notional value: "$142,000" */
export function fmtNotional(usdc: number): string {
  return '$' + Math.round(usdc).toLocaleString('en-US');
}

/** Format a percentage with 1 decimal: "12.3%" */
export function fmtPct1(frac: number): string {
  return (frac * 100).toFixed(1) + '%';
}

// ── LocalStorage CRUD ─────────────────────────────────────────────────────────

/** Versioned wrapper for the positions payload. */
interface PositionsPayload {
  version: 1;
  positions: PortfolioPosition[];
}

/**
 * Load saved portfolio positions from localStorage.
 *
 * Schema (current): `{ version: 1, positions: [...] }`
 * Backward compat:  if the stored value is a bare array (pre-versioning),
 *                   it is treated as `version: 1` automatically.
 */
export function loadPositions(): PortfolioPosition[] {
  try {
    const raw = localStorage.getItem(POSITIONS_KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw) as unknown;
    // Backward compat: bare array written before versioning was introduced.
    if (Array.isArray(parsed)) return parsed as PortfolioPosition[];
    // Current versioned schema.
    if (
      typeof parsed === 'object' &&
      parsed !== null &&
      'version' in parsed &&
      'positions' in parsed
    ) {
      return (parsed as PositionsPayload).positions;
    }
    return [];
  } catch {
    return [];
  }
}

/**
 * Persist positions to localStorage using the versioned schema
 * `{ version: 1, positions: [...] }`.
 */
export function savePositions(positions: PortfolioPosition[]): void {
  try {
    const payload: PositionsPayload = { version: 1, positions };
    localStorage.setItem(POSITIONS_KEY, JSON.stringify(payload));
  } catch { /* noop */ }
}

/** Append a new position; returns updated list. */
export function addPosition(
  existing: PortfolioPosition[],
  pos: Omit<PortfolioPosition, 'id' | 'addedAt'>,
): PortfolioPosition[] {
  const newPos: PortfolioPosition = {
    ...pos,
    id:      String(Date.now()),
    addedAt: new Date().toISOString(),
  };
  const updated = [...existing, newPos];
  savePositions(updated);
  return updated;
}

/** Remove a position by id; returns updated list. */
export function removePosition(existing: PortfolioPosition[], id: string): PortfolioPosition[] {
  const updated = existing.filter(p => p.id !== id);
  savePositions(updated);
  return updated;
}

/** Load saved account equity from localStorage. */
export function loadEquity(): number | null {
  try {
    const raw = localStorage.getItem(EQUITY_KEY);
    if (!raw) return null;
    const n = parseFloat(raw);
    return isNaN(n) ? null : n;
  } catch {
    return null;
  }
}

/** Persist account equity to localStorage. */
export function saveEquity(equity: number | null): void {
  try {
    if (equity === null) {
      localStorage.removeItem(EQUITY_KEY);
    } else {
      localStorage.setItem(EQUITY_KEY, String(equity));
    }
  } catch { /* noop */ }
}

// ── Address persistence ──────────────────────────────────────────────────────

/** Load saved HL address from localStorage. */
export function loadAddress(): string | null {
  try {
    return localStorage.getItem(ADDRESS_KEY) || null;
  } catch {
    return null;
  }
}

/** Persist HL address to localStorage. */
export function saveAddress(address: string | null): void {
  try {
    if (address === null) {
      localStorage.removeItem(ADDRESS_KEY);
    } else {
      localStorage.setItem(ADDRESS_KEY, address);
    }
  } catch { /* noop */ }
}

// ── Wipe Distance ─────────────────────────────────────────────────────────────

/**
 * Wipe distance: % price move from entry to zero initial margin.
 * Formula: max(IMF − MMF, 0) × 100 where IMF = 1/leverage.
 * Returns null if leverage ≤ 0.
 */
export function wipePct(leverage: number): number | null {
  if (leverage <= 0) return null;
  const imf = 1 / leverage;
  return Math.max(imf - MMF, 0) * 100;
}

// ── Position Risk (shared engine for Portfolio) ──────────────────────────────

export interface PositionRiskDerived {
  /** Estimated liq price (null for cross-margin). */
  liqPx: number | null;
  /** Buffer %: direction-aware distance from mark to liq. Null for cross. */
  bufferPct: number | null;
  /** Risk severity based on buffer thresholds. Null for cross. */
  severity: 'critical' | 'high' | 'moderate' | 'healthy' | null;
  /** Wipe distance %: max(1/lev − MMF, 0) × 100. */
  wipeDist: number | null;
  /** PnL under ±5% instant shock (uses notional, not margin). */
  gapShockPnl: number;
  /** Margin remaining after shock, clamped [0, marginInitial]. Null if no margin calc. */
  gapMarginLeft: number | null;
  /** Margin remaining as % of initial. Null if no margin calc. */
  gapMarginPct: number | null;
  /** Initial margin estimate: notional / leverage. */
  marginInitial: number;
  /** Notional exposure: size × markPx. */
  notional: number;
  /** Smart margin recommendation (reuses existing function). */
  recommendation: SmartRecommendation | null;
}

/**
 * Compute risk metrics for a live position.
 * Same math as Planner's computeResultsDerived(), but adapted for PortfolioPosition.
 *
 * @param pos  — the position data
 * @param markPx — explicit live mid price (never reads pos.markPx to avoid stale data)
 */
export function computePositionRisk(
  pos: PortfolioPosition,
  markPx: number,
): PositionRiskDerived {
  const isCross = pos.marginType === 'cross';
  const isLong  = pos.direction === 'LONG';
  const notional      = pos.size * markPx;
  const marginInitial = pos.leverage > 0 ? notional / pos.leverage : 0;

  // Liq price: cross → null, imported isolated → HL value, manual → estimate
  const liqPx: number | null = isCross
    ? null
    : (pos.imported && pos.hlLiquidationPx != null)
      ? pos.hlLiquidationPx
      : liqPxForPosition(pos);

  // Buffer % — direction-correct, clamped to 0
  const bufferPct: number | null = liqPx != null
    ? Math.max(
        isLong
          ? ((markPx - liqPx) / markPx) * 100
          : ((liqPx - markPx) / markPx) * 100,
        0,
      )
    : null;

  // Severity from buffer thresholds
  let severity: PositionRiskDerived['severity'] = null;
  if (bufferPct !== null) {
    if (bufferPct < 5)        severity = 'critical';
    else if (bufferPct < 10)  severity = 'high';
    else if (bufferPct < 15)  severity = 'moderate';
    else                      severity = 'healthy';
  }

  // Wipe distance
  const wipeDist = wipePct(pos.leverage);

  // Gap risk: ±5% shock using notional exposure
  const gapShocked  = isLong ? markPx * 0.95 : markPx * 1.05;
  const gapShockPnl = isLong
    ? (gapShocked - markPx) * pos.size
    : (markPx - gapShocked) * pos.size;
  const gapMarginLeft = marginInitial > 0
    ? Math.max(0, Math.min(marginInitial, marginInitial + gapShockPnl))
    : null;
  const gapMarginPct = marginInitial > 0 && gapMarginLeft !== null
    ? (gapMarginLeft / marginInitial) * 100
    : null;

  // Recommendation (reuses existing function — works with pos.markPx)
  const posWithMark = { ...pos, markPx };
  const recommendation = smartMarginRecommendation(posWithMark);

  return {
    liqPx, bufferPct, severity, wipeDist,
    gapShockPnl, gapMarginLeft, gapMarginPct,
    marginInitial, notional, recommendation,
  };
}
