import { useState } from 'react';
import { ChevronDown, ChevronRight, Copy, BookmarkPlus, AlertTriangle, Lock } from 'lucide-react';
import { LockedCard } from './LockedCard';
import type { CalcRequest, CalcResponse, DerivedMetrics, EvaluateResponse, ScenariosResponse } from '../types/api';
import { track } from '../lib/telemetry';
import {
  marginForTargetLiqPx,
  leverageForTargetLiqPx,
  roundSuggestionAmount,
  fmtPriceShort,
} from '../lib/portfolio';

// ── Shared derived-values type ───────────────────────────────────────────────

export interface ResultsDerived {
  liqBufLow:      boolean;
  bufPct:         number;
  entryPx:        number;
  size:           number;
  notional:       number;
  leverage:       number;
  isLong:         boolean;
  marginInitial:  number | null;
  gapPnl:         number;
  gapMarginLeft:  number | null;
  gapMarginPct:   number | null;
  wipePct:        number | null;
  sigmaFloorHit:  boolean;
  sigmaMovesAway: number | null;
}

// ── Compute shared derived values ────────────────────────────────────────────

export function computeResultsDerived(
  request:        CalcRequest,
  response:       CalcResponse,
  evaluate:       EvaluateResponse | null,
  derivedMetrics: DerivedMetrics | null,
): ResultsDerived {
  const bufPct    = parseFloat(response.liquidation_buffer_pct);
  const liqBufLow = bufPct < 5;

  const entryPx  = parseFloat(request.entry_px);
  const size     = parseFloat(response.units);
  const notional = parseFloat(response.notional_usdc);
  const leverage = request.leverage;
  const isLong   = request.direction === 'LONG';

  const marginInitial = leverage > 0 ? notional / leverage : null;

  const markPx     = entryPx;
  const gapShocked = isLong ? markPx * 0.95 : markPx * 1.05;
  const gapPnl     = isLong
    ? (gapShocked - entryPx) * size
    : (entryPx - gapShocked) * size;
  const gapMarginLeft = marginInitial !== null
    ? Math.max(0, Math.min(marginInitial, marginInitial + gapPnl))
    : null;
  const gapMarginPct = marginInitial !== null && marginInitial > 0
    ? (gapMarginLeft! / marginInitial) * 100
    : null;

  const MMF     = 0.01;
  const wipePct = leverage > 0 ? Math.max((1 / leverage) - MMF, 0) * 100 : null;

  const sigmaBps      = derivedMetrics ? parseFloat(derivedMetrics.short_term_volatility_bps) : null;
  const sigmaFloorHit = sigmaBps === null || isNaN(sigmaBps) || sigmaBps < 5.0;
  const sigmaMovesAway: number | null = (() => {
    if (sigmaFloorHit) return null;
    const liqDistPctFraction = evaluate
      ? parseFloat(evaluate.position.liquidation_distance_pct)
      : null;
    if (liqDistPctFraction === null || isNaN(liqDistPctFraction)) return null;
    const sigmaPct = sigmaBps! / 10000;
    return sigmaPct > 0 ? liqDistPctFraction / sigmaPct : null;
  })();

  return {
    liqBufLow, bufPct, entryPx, size, notional, leverage, isLong,
    marginInitial, gapPnl, gapMarginLeft, gapMarginPct, wipePct,
    sigmaFloorHit, sigmaMovesAway,
  };
}

// ── Formatters ───────────────────────────────────────────────────────────────

function fmtPrice(val: string): string {
  const n = parseFloat(val);
  if (isNaN(n)) return val;
  return '$' + n.toLocaleString('en-US', { minimumFractionDigits: 2, maximumFractionDigits: 2 });
}

function fmtBtc(val: string): string {
  const n = parseFloat(val);
  if (isNaN(n)) return val;
  return n.toFixed(5) + ' BTC';
}

function fmtPct(val: string): string {
  const n = parseFloat(val);
  if (isNaN(n)) return val;
  return n.toFixed(4) + '%';
}

function fmtUsdc(val: string): string {
  const n = parseFloat(val);
  if (isNaN(n)) return val;
  return '$' + n.toLocaleString('en-US', { minimumFractionDigits: 2, maximumFractionDigits: 2 });
}

function fmtTenthsBps(val: string): string {
  const n = parseFloat(val);
  if (isNaN(n)) return val;
  return (n / 10).toFixed(1) + ' bps';
}

// ── Risk colour helpers ──────────────────────────────────────────────────────

function riskBadgeClass(risk: string): string {
  switch (risk) {
    case 'Low':      return 'bg-success/15 text-success border border-success/30';
    case 'Elevated': return 'bg-warning/15 text-warning border border-warning/30';
    case 'High':     return 'bg-danger/15 text-danger border border-danger/30';
    case 'Critical': return 'bg-danger/25 text-danger border border-danger/50';
    default:         return 'bg-bg-surface text-text-secondary border border-border-default';
  }
}

function bufferTextClass(pct: number): string {
  if (pct > 15) return 'text-success';
  if (pct >= 5)  return 'text-warning';
  return 'text-danger';
}

// ── Primitives ───────────────────────────────────────────────────────────────

interface RowProps {
  label:       string;
  value:       string;
  highlight?:  boolean;
  warn?:       boolean;
  valueClass?: string;
}

function Row({ label, value, highlight, warn, valueClass }: RowProps) {
  return (
    <div className="flex items-center justify-between py-0.5">
      <span className="text-xs text-text-secondary">{label}</span>
      <span
        className={`text-sm font-mono tabular-nums font-medium ${
          valueClass ?? (warn ? 'text-danger' : highlight ? 'text-accent' : 'text-text-primary')
        }`}
      >
        {value}
      </span>
    </div>
  );
}

interface SectionProps {
  title:    string;
  action?:  React.ReactNode;
  children: React.ReactNode;
}

function Section({ title, action, children }: SectionProps) {
  return (
    <div className="bg-bg-card rounded-xl p-2.5 border border-border-default">
      <div className="flex items-center justify-between mb-1">
        <h3 className="text-xs font-semibold text-text-secondary uppercase tracking-wider">{title}</h3>
        {action}
      </div>
      <div className="divide-y divide-border-default">{children}</div>
    </div>
  );
}

// ── Exported section components ──────────────────────────────────────────────

/** Full-width warnings banner. */
export function WarningsSection({ warnings }: { warnings: string[] }) {
  if (warnings.length === 0) return null;
  return (
    <div className="space-y-2">
      {warnings.map((w, i) => (
        <div
          key={i}
          className="flex items-start gap-2 rounded-xl bg-warning/10 border border-warning/30 px-3 py-2"
        >
          <AlertTriangle size={14} className="text-warning mt-0.5 shrink-0" />
          <span className="text-xs text-warning">{w}</span>
        </div>
      ))}
    </div>
  );
}

/** Position card: Units, Notional, Margin. */
export function PositionSection({ response }: { response: CalcResponse }) {
  return (
    <Section title="Position">
      <Row label="Units"                  value={fmtBtc(response.units)}                highlight />
      <Row label="Notional"               value={fmtUsdc(response.notional_usdc)} />
      <Row label="Margin Required (est.)" value={fmtUsdc(response.margin_required_est)} />
    </Section>
  );
}

/** Exit Levels — compact horizontal table on wider screens. */
export function ExitLevelsSection({ response }: { response: CalcResponse }) {
  const levels = [
    { label: 'Stop Dist.',  value: fmtUsdc(response.stop_distance) },
    { label: 'Break-even',  value: fmtPrice(response.breakeven_price) },
    { label: '1R TP',       value: fmtPrice(response.tp_1r),  highlight: true },
    { label: '2R TP',       value: fmtPrice(response.tp_2r),  highlight: true },
    { label: '3R TP',       value: fmtPrice(response.tp_3r),  highlight: true },
  ];

  return (
    <div className="bg-bg-card rounded-xl p-2.5 border border-border-default">
      <h3 className="text-xs font-semibold text-text-secondary uppercase tracking-wider mb-1">Exit Levels</h3>
      <div className="grid grid-cols-3 sm:grid-cols-5 gap-3">
        {levels.map(({ label, value, highlight }) => (
          <div key={label} className="text-center">
            <div className="text-[10px] text-text-secondary mb-0.5">{label}</div>
            <div className={`text-sm font-mono tabular-nums font-semibold ${highlight ? 'text-accent' : 'text-text-primary'}`}>
              {value}
            </div>
          </div>
        ))}
      </div>
    </div>
  );
}

/** Risk section: Liquidation, buffer, σ-moves, margin rec, narrative. */
export function RiskSection({
  request, response, evaluate, derived,
}: {
  request:  CalcRequest;
  response: CalcResponse;
  evaluate: EvaluateResponse | null;
  derived:  ResultsDerived;
}) {
  const { bufPct, liqBufLow, entryPx, size, leverage, isLong, sigmaFloorHit, sigmaMovesAway } = derived;

  const riskBadge = evaluate?.risk?.overall_risk ? (
    <span className={`px-2 py-0.5 text-xs font-semibold rounded ${riskBadgeClass(evaluate.risk.overall_risk)}`}>
      {evaluate.risk.overall_risk}
    </span>
  ) : null;

  return (
    <Section title="Risk" action={riskBadge}>
      <Row
        label="Liquidation (est.)"
        value={response.liquidation_price_est ? '~' + fmtPrice(response.liquidation_price_est) : 'N/A'}
        warn={liqBufLow}
      />

      {evaluate?.position.liquidation_distance_abs && (
        <Row
          label="Liquidation Distance"
          value={(() => {
            const abs = parseFloat(evaluate.position.liquidation_distance_abs);
            const pctFrac = parseFloat(evaluate.position.liquidation_distance_pct);
            const absStr = isNaN(abs) ? '—' : fmtUsdc(evaluate.position.liquidation_distance_abs);
            const pctStr = isNaN(pctFrac) ? '' : ` (${(pctFrac * 100).toFixed(2)}%)`;
            return absStr + pctStr;
          })()}
        />
      )}

      {!sigmaFloorHit && sigmaMovesAway !== null ? (
        <div className="flex items-center justify-between py-0.5">
          <span className="text-xs text-text-secondary">Volatility σ-moves</span>
          <span className="text-sm font-mono tabular-nums font-medium text-text-primary">
            ~{sigmaMovesAway.toFixed(1)} σ away
          </span>
        </div>
      ) : (
        evaluate && (
          <p className="text-[10px] text-text-secondary/50 italic py-0.5">
            σ-moves unavailable — see Gap Risk.
          </p>
        )
      )}

      <Row
        label="Liquidation Buffer"
        value={response.liquidation_buffer_pct ? fmtPct(response.liquidation_buffer_pct) : 'N/A'}
        valueClass={isNaN(bufPct) ? undefined : bufferTextClass(bufPct)}
      />

      {/* Compact margin optimizer recommendation */}
      {(() => {
        const liqPxEst = response.liquidation_price_est ? parseFloat(response.liquidation_price_est) : null;
        if (liqPxEst === null || isNaN(liqPxEst) || isNaN(bufPct)) return null;

        const syntheticPos = {
          id: 'planner', coin: 'BTC', size, entryPx, leverage,
          direction: request.direction as 'LONG' | 'SHORT',
          addedAt: '', markPx: entryPx,
        };

        const targetBufferPct = bufPct < 5 ? 10 : bufPct < 10 ? 15 : bufPct < 15 ? 20 : 0;
        if (targetBufferPct === 0) return null;

        const suggestedLiqPx = isLong
          ? entryPx * (1 - targetBufferPct / 100)
          : entryPx * (1 + targetBufferPct / 100);

        const marginResult = marginForTargetLiqPx(syntheticPos, suggestedLiqPx);
        const levResult    = leverageForTargetLiqPx(syntheticPos, suggestedLiqPx);
        if (!marginResult && !levResult) return null;

        return (
          <div className="py-0.5">
            <p className="text-xs text-accent">
              → {marginResult
                  ? `Add ${roundSuggestionAmount(marginResult.deltaMargin)} to move liq to ${fmtPriceShort(suggestedLiqPx)} (${targetBufferPct}% buffer)`
                  : levResult
                  ? `Reduce to ${levResult.targetLeverage.toFixed(1)}× to move liq to ${fmtPriceShort(suggestedLiqPx)} (${targetBufferPct}% buffer)`
                  : ''}
            </p>
            {marginResult && levResult && (
              <p className="text-[10px] text-text-secondary mt-0.5">
                or reduce leverage to {levResult.targetLeverage.toFixed(1)}×
              </p>
            )}
          </div>
        );
      })()}

      {evaluate?.narrative_summary && (
        <div className="pt-1.5 pb-0.5">
          <p className="text-xs text-text-secondary leading-relaxed">
            {evaluate.narrative_summary}
          </p>
          {evaluate.narrative_action && (
            <p className="text-xs text-accent mt-0.5">{evaluate.narrative_action}</p>
          )}
        </div>
      )}

      <p className="text-[10px] text-text-secondary/60 mt-1 italic">
        Isolated margin estimate only — use clearinghouse liquidationPx at runtime
      </p>

      {liqBufLow && (
        <div className="flex items-start gap-2 mt-1.5 rounded bg-danger/10 border border-danger/20 px-2 py-1.5">
          <AlertTriangle size={12} className="text-danger mt-0.5 shrink-0" />
          <span className="text-xs text-danger">Liquidation buffer is below 5% — very high risk</span>
        </div>
      )}
    </Section>
  );
}

/** Gap Risk section: Wipe distance, shock PnL, margin remaining. */
export function GapRiskSection({ derived }: { derived: ResultsDerived }) {
  const { wipePct, gapPnl, gapMarginLeft, gapMarginPct } = derived;

  return (
    <div className="bg-bg-card rounded-xl p-2.5 border border-border-default">
      <h3 className="text-xs font-semibold text-text-secondary uppercase tracking-wider mb-1">Gap Risk</h3>
      <div className="divide-y divide-border-default">
        {wipePct !== null && (
          <div className="flex items-center justify-between py-0.5">
            <span className="text-xs text-text-secondary">Wipe Distance</span>
            <span className={`text-sm font-mono tabular-nums font-medium ${wipePct < 1 ? 'text-danger' : wipePct < 5 ? 'text-warning' : 'text-text-primary'}`}>
              {wipePct < 0.05 ? '< 0.1%' : wipePct.toFixed(1) + '%'}
            </span>
          </div>
        )}
        <div className="flex items-center justify-between py-0.5">
          <span className="text-xs text-text-secondary">-5% instant shock PnL</span>
          <span className={`text-sm font-mono tabular-nums font-medium ${gapPnl < 0 ? 'text-danger' : 'text-success'}`}>
            {gapPnl >= 0 ? '+' : ''}{fmtUsdc(gapPnl.toFixed(2))}
          </span>
        </div>
        {gapMarginLeft !== null && gapMarginPct !== null && (
          <div className="flex items-center justify-between py-0.5">
            <span className="text-xs text-text-secondary">Margin Left (est.)</span>
            <span className={`text-sm font-mono tabular-nums font-medium ${bufferTextClass(gapMarginPct)}`}>
              {fmtUsdc(gapMarginLeft.toFixed(2))} ({gapMarginPct.toFixed(0)}%)
            </span>
          </div>
        )}
      </div>
      <p className="text-[10px] text-text-secondary/60 mt-1 italic leading-relaxed">
        ESTIMATE — ISOLATED MARGIN APPROXIMATION.{' '}
        In Planner: mark_px ≈ entry_px. Cross-margin users: actual margin differs.
      </p>
      {wipePct !== null && (
        <p className="text-[10px] text-text-secondary/50 mt-0.5 italic">
          Wipe Distance: isolated margin estimate. Price move from entry to zero initial margin.
        </p>
      )}
    </div>
  );
}

/** Stress Test section: shock scenario table. */
export function StressTestSection({
  scenarios, derived, pro, shockMaxPct, onShockChange,
}: {
  scenarios:     ScenariosResponse | null;
  derived:       ResultsDerived;
  pro:           boolean;
  shockMaxPct:   number;
  onShockChange: (pct: number) => void;
}) {
  const { marginInitial, isLong } = derived;
  if (!scenarios || scenarios.rows.length === 0) return null;

  return (
    <Section title="Stress Test">
      {pro && (
        <div className="flex items-center gap-3 py-1.5">
          <label className="text-xs text-text-secondary whitespace-nowrap">Max shock</label>
          <input
            type="range"
            min={1} max={20} step={1}
            value={shockMaxPct}
            onChange={(e) => { track('shock_changed'); onShockChange(parseInt(e.target.value, 10)); }}
            className="flex-1 accent-accent h-1"
          />
          <span className="text-xs font-mono tabular-nums text-accent min-w-[3ch] text-right">
            {shockMaxPct}%
          </span>
        </div>
      )}

      <div className="grid grid-cols-[40px_1fr_1fr_auto] gap-x-1.5 py-0.5 border-b border-border-default">
        <span className="text-[10px] font-semibold text-text-secondary/70 uppercase">Shock</span>
        <span className="text-[10px] font-semibold text-text-secondary/70 uppercase text-right">PnL</span>
        <span className="text-[10px] font-semibold text-text-secondary/70 uppercase text-right">Margin Left</span>
        <span className="text-[10px] font-semibold text-text-secondary/70 uppercase text-right">Risk</span>
      </div>

      {scenarios.rows.map((row) => {
        const dir    = row.shock_bps < 0 ? '▼' : '▲';
        const absBps = Math.abs(row.shock_bps);
        const absPct = (absBps / 100).toFixed(1);

        const pnl  = row.shock_pnl !== null ? parseFloat(row.shock_pnl) : null;
        const mRem = row.margin_remaining_est !== null ? parseFloat(row.margin_remaining_est) : null;
        const mPct = mRem !== null && marginInitial !== null && marginInitial > 0
          ? (mRem / marginInitial) * 100
          : null;

        const pnlStr = pnl === null ? '—'
          : (pnl < 0 ? '-' : '+') + '$' + Math.abs(pnl).toLocaleString('en-US', { maximumFractionDigits: 0 });
        const mRemStr = mRem === null || mPct === null ? '—'
          : '$' + mRem.toLocaleString('en-US', { maximumFractionDigits: 0 }) + ' (' + mPct.toFixed(0) + '%)';

        const isAdverse = isLong ? row.shock_bps < 0 : row.shock_bps > 0;

        return (
          <div key={row.shock_bps} className="grid grid-cols-[40px_1fr_1fr_auto] gap-x-1.5 items-center py-0.5">
            <span className={`text-xs font-mono tabular-nums ${isAdverse ? 'text-danger' : 'text-success'}`}>
              {dir}{absPct}%
            </span>
            <span className={`text-xs font-mono tabular-nums text-right ${
              pnl === null ? 'text-text-secondary/40'
                : pnl < 0 ? 'text-danger' : 'text-success'
            }`}>
              {pnlStr}
            </span>
            <span className={`text-xs font-mono tabular-nums text-right ${
              mPct === null ? 'text-text-secondary/40'
                : mPct < 20 ? 'text-danger' : mPct < 50 ? 'text-warning' : 'text-success'
            }`}>
              {mRemStr}
            </span>
            <span className={`text-xs font-semibold px-2 py-0.5 rounded ${riskBadgeClass(row.risk_level)}`}>
              {row.risk_level}
            </span>
          </div>
        );
      })}

      <p className="text-[10px] text-text-secondary/50 italic pt-1">
        Total PnL from entry. (est., isolated margin — cross-margin differs)
      </p>
    </Section>
  );
}

/** Collapsible Assumptions section. */
export function AssumptionsSection({
  assumptions, feeBps, slippageBps,
}: {
  assumptions:  string[];
  feeBps:       string;
  slippageBps:  string;
}) {
  const [open, setOpen] = useState(false);
  if (assumptions.length === 0) return null;

  return (
    <div className="bg-bg-card rounded-xl border border-border-default overflow-hidden">
      <button
        type="button"
        onClick={() => setOpen((o) => !o)}
        className="w-full flex items-center justify-between px-3 py-2 text-xs font-semibold text-text-secondary uppercase tracking-wider hover:text-text-primary transition-colors"
      >
        Assumptions
        {open ? <ChevronDown size={14} /> : <ChevronRight size={14} />}
      </button>
      {open && (
        <div className="px-3 pb-3 space-y-1 border-t border-border-default pt-2">
          {assumptions.map((a, i) => (
            <p key={i} className="text-xs text-text-secondary">{a}</p>
          ))}
          <p className="text-xs text-text-secondary/70">
            Fee: {fmtTenthsBps(feeBps)} · Slippage: {fmtTenthsBps(slippageBps)}
            <span className="ml-1 text-text-secondary/50">(× 0.1 bps per unit)</span>
          </p>
        </div>
      )}
    </div>
  );
}

/** Save Plan / Copy JSON action bar. */
export function ActionsSection({
  request, response, pro, onSave, onUpgrade,
}: {
  request:   CalcRequest;
  response:  CalcResponse;
  pro:       boolean;
  onSave:    (req: CalcRequest, res: CalcResponse) => void;
  onUpgrade: () => void;
}) {
  const [copied, setCopied] = useState(false);

  function handleCopy() {
    const payload = JSON.stringify({ request, response }, null, 2);
    void navigator.clipboard.writeText(payload).then(() => {
      setCopied(true);
      setTimeout(() => setCopied(false), 2000);
    });
  }

  return (
    <div className="flex gap-2">
      <button
        type="button"
        onClick={() => { if (pro) onSave(request, response); else onUpgrade(); }}
        className={`flex-1 flex items-center justify-center gap-2 font-semibold py-2.5 rounded-xl text-sm transition-colors ${
          pro
            ? 'bg-accent/10 border border-accent/30 text-accent hover:bg-accent/20'
            : 'bg-bg-surface border border-border-default text-text-secondary/40 hover:text-text-secondary/60'
        }`}
        title={pro ? undefined : 'Upgrade to Pro to save plans'}
      >
        {pro ? <BookmarkPlus size={16} /> : <Lock size={14} />}
        Save Plan
        {!pro && <span className="text-[10px] ml-1 opacity-60">Pro</span>}
      </button>
      <button
        type="button"
        onClick={() => { if (pro) handleCopy(); else onUpgrade(); }}
        className={`flex items-center justify-center gap-2 font-semibold py-2.5 px-4 rounded-xl text-sm transition-colors ${
          pro
            ? 'bg-bg-card border border-border-default text-text-secondary hover:text-text-primary hover:border-accent'
            : 'bg-bg-surface border border-border-default text-text-secondary/40 hover:text-text-secondary/60'
        }`}
        title={pro ? undefined : 'Upgrade to Pro to export JSON'}
      >
        {pro ? <Copy size={16} /> : <Lock size={14} />}
        {copied ? 'Copied!' : 'Copy JSON'}
        {!pro && <span className="text-[10px] ml-1 opacity-60">Pro</span>}
      </button>
    </div>
  );
}

/** Pro-only coming-soon feature placeholders. */
export function LockedCards({
  pro, onUpgrade,
}: {
  pro:       boolean;
  onUpgrade: () => void;
}) {
  return (
    <>
      <LockedCard
        title="Multi-Position Comparison"
        description="Compare risk across multiple open positions. Aggregate exposure and correlation analysis."
        pro={pro}
        onClick={!pro ? onUpgrade : undefined}
      />
      <LockedCard
        title="Funding-Adjusted Liquidation"
        description="Incorporate live funding rate into liquidation price estimates for more accurate risk assessment."
        pro={pro}
        onClick={!pro ? onUpgrade : undefined}
      />
    </>
  );
}
