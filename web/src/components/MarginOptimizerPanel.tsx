import { useState } from 'react';
import { AlertTriangle, Target, Sliders, ChevronDown, ChevronRight } from 'lucide-react';
import type { PortfolioPosition } from '../lib/portfolio';
import {
  addMarginOptions,
  reduceLeverageOptions,
  partialCloseOptions,
  roundSuggestionAmount,
  fmtPriceShort,
  smartMarginRecommendation,
  marginForTargetLiqPx,
  leverageForTargetLiqPx,
  liqPxForPosition,
} from '../lib/portfolio';

interface MarginOptimizerPanelProps {
  position: PortfolioPosition;
}

// ── Severity helpers ─────────────────────────────────────────────────────────

function severityColor(severity: string): string {
  switch (severity) {
    case 'critical': return 'text-danger';
    case 'high':     return 'text-warning';
    case 'moderate': return 'text-accent';
    default:         return 'text-success';
  }
}

function severityBgClass(severity: string): string {
  switch (severity) {
    case 'critical': return 'bg-danger/10 border-danger/30';
    case 'high':     return 'bg-warning/10 border-warning/30';
    case 'moderate': return 'bg-accent/10 border-accent/30';
    default:         return 'bg-success/10 border-success/30';
  }
}

function severityLabel(severity: string): string {
  switch (severity) {
    case 'critical': return 'CRITICAL';
    case 'high':     return 'HIGH RISK';
    case 'moderate': return 'MODERATE';
    default:         return 'HEALTHY';
  }
}

// ── Quick Options Card ────────────────────────────────────────────────────────

function QuickOptionsCard({ title, items }: { title: string; items: string[] }) {
  return (
    <div className="rounded border border-border-default p-2 space-y-1">
      <p className="text-[10px] font-semibold text-text-secondary uppercase tracking-wider">{title}</p>
      {items.map((label, i) => (
        <p key={i} className="text-xs text-text-primary">{label}</p>
      ))}
    </div>
  );
}

// ── Main Component ────────────────────────────────────────────────────────────

export function MarginOptimizerPanel({ position }: MarginOptimizerPanelProps) {
  const [targetInput, setTargetInput] = useState('');
  const [quickOpen, setQuickOpen]     = useState(false);

  const mark       = position.markPx ?? position.entryPx;
  const currentLiq = liqPxForPosition(position);
  const rec        = smartMarginRecommendation(position);

  // ── Custom target calculation ──────────────────────────────────────────────
  const targetPx      = parseFloat(targetInput);
  const targetValid   = !isNaN(targetPx) && targetPx > 0;
  const targetMargin  = targetValid ? marginForTargetLiqPx(position, targetPx)    : null;
  const targetLev     = targetValid ? leverageForTargetLiqPx(position, targetPx)  : null;
  const targetError   = targetValid && !targetMargin && !targetLev
    ? (position.direction === 'LONG'
        ? 'Target must be below mark price and achievable at ≥ 1× leverage'
        : 'Target must be above mark price and achievable at ≥ 1× leverage')
    : null;

  // ── Quick options (existing logic) ─────────────────────────────────────────
  const addOpts   = addMarginOptions(position);
  const levOpts   = reduceLeverageOptions(position);
  const closeOpts = partialCloseOptions(position);

  const addLabels = addOpts.map(opt => {
    const pct = (opt.deltaMargin / ((position.size * mark) / position.leverage) * 100).toFixed(0);
    return `Add ${roundSuggestionAmount(opt.deltaMargin)} (+${pct}%) → liq ~${fmtPriceShort(opt.newLiqPx)} (buffer: ${opt.newBufferPct.toFixed(1)}%)`;
  });

  const levLabels = levOpts.length > 0
    ? levOpts.map(opt =>
        `Reduce to ${opt.targetLeverage}× → liq ~${fmtPriceShort(opt.newLiqPx)}, free ${roundSuggestionAmount(opt.capitalFreed)}`
      )
    : ['Leverage already near minimum — no reduction options.'];

  const closeLabels = closeOpts.map(opt => {
    const pct = (opt.closePct * 100).toFixed(0);
    return `Close ${pct}% → ${opt.newSize.toFixed(4)} ${position.coin}, free ${roundSuggestionAmount(opt.marginFreed)}`;
  });

  return (
    <div className="bg-bg-card rounded-lg p-3 border border-border-default space-y-3">
      {/* Header */}
      <div className="flex items-center justify-between">
        <h3 className="text-xs font-semibold text-text-secondary uppercase tracking-wider">
          Margin Optimizer — {position.coin} {position.direction}
        </h3>
      </div>

      {/* Current Status */}
      <div className="flex items-center justify-between text-xs">
        <span className="text-text-secondary">Current Liquidation</span>
        <span className="font-mono font-medium text-text-primary">{fmtPriceShort(currentLiq)}</span>
      </div>
      {rec && (
        <div className="flex items-center justify-between text-xs">
          <span className="text-text-secondary">Current Buffer</span>
          <span className="flex items-center gap-1.5">
            <span className={`font-mono font-medium ${severityColor(rec.severity)}`}>
              {rec.currentBufferPct.toFixed(1)}%
            </span>
            <span className={`text-[10px] font-semibold px-1.5 py-0.5 rounded ${severityBgClass(rec.severity)} border`}>
              {severityLabel(rec.severity)}
            </span>
          </span>
        </div>
      )}

      {/* Smart Recommendation */}
      {rec && rec.severity !== 'healthy' && (
        <div className={`rounded-lg p-3 border ${severityBgClass(rec.severity)} space-y-2`}>
          <div className="flex items-center gap-1.5">
            <AlertTriangle size={12} className={severityColor(rec.severity)} />
            <p className="text-xs font-semibold text-text-primary">Recommendation</p>
          </div>
          <p className="text-xs text-text-secondary">
            Move liquidation to <span className="font-mono text-text-primary">{fmtPriceShort(rec.suggestedLiqPx)}</span>
            {' '}({rec.newBufferPct.toFixed(0)}% buffer)
          </p>
          <div className="space-y-1">
            {rec.addMarginAmount > 0 && (
              <p className="text-xs text-text-primary">
                <span className="text-accent font-semibold">Option A:</span>{' '}
                Add <span className="font-mono font-medium">{roundSuggestionAmount(rec.addMarginAmount)}</span> margin
              </p>
            )}
            {rec.alternativeLeverage !== null && (
              <p className="text-xs text-text-primary">
                <span className="text-accent font-semibold">Option B:</span>{' '}
                Reduce leverage to <span className="font-mono font-medium">{rec.alternativeLeverage.toFixed(1)}×</span>
              </p>
            )}
          </div>
        </div>
      )}

      {rec && rec.severity === 'healthy' && (
        <div className="rounded-lg p-2.5 border bg-success/10 border-success/30">
          <p className="text-xs text-success flex items-center gap-1.5">
            <span className="text-sm">✓</span>
            Position is healthy — buffer above 15%
          </p>
        </div>
      )}

      {/* Custom Target */}
      <div className="rounded-lg border border-border-default p-3 space-y-2">
        <div className="flex items-center gap-1.5">
          <Target size={12} className="text-accent" />
          <p className="text-[10px] font-semibold text-text-secondary uppercase tracking-wider">Custom Target</p>
        </div>
        <div className="flex items-center gap-2">
          <span className="text-xs text-text-secondary whitespace-nowrap">Target Liq Price</span>
          <input
            type="text"
            inputMode="decimal"
            value={targetInput}
            onChange={(e) => setTargetInput(e.target.value)}
            placeholder={fmtPriceShort(position.direction === 'LONG' ? currentLiq * 0.95 : currentLiq * 1.05).replace('$', '')}
            className="flex-1 bg-bg-surface border border-border-default rounded px-2 py-1.5 text-xs text-text-primary font-mono placeholder-text-secondary/40 focus:outline-none focus:border-accent"
          />
        </div>
        {targetError && (
          <p className="text-[10px] text-danger">{targetError}</p>
        )}
        {targetMargin && (
          <p className="text-xs text-text-primary">
            → Add <span className="font-mono font-medium text-accent">{roundSuggestionAmount(targetMargin.deltaMargin)}</span>
            {' '}margin (buffer: {targetMargin.newBufferPct.toFixed(1)}%)
          </p>
        )}
        {targetLev && (
          <p className="text-xs text-text-primary">
            → Or reduce leverage to <span className="font-mono font-medium text-accent">{targetLev.targetLeverage.toFixed(1)}×</span>
            {targetLev.capitalChange > 0
              ? ` (need ${roundSuggestionAmount(targetLev.capitalChange)} more)`
              : ` (frees ${roundSuggestionAmount(Math.abs(targetLev.capitalChange))})`}
          </p>
        )}
      </div>

      {/* Quick Options (collapsible) */}
      <div className="rounded-lg border border-border-default overflow-hidden">
        <button
          type="button"
          onClick={() => setQuickOpen(o => !o)}
          className="w-full flex items-center justify-between px-3 py-2 text-[10px] font-semibold text-text-secondary uppercase tracking-wider hover:text-text-primary transition-colors"
        >
          <span className="flex items-center gap-1.5">
            <Sliders size={11} />
            Quick Options
          </span>
          {quickOpen ? <ChevronDown size={12} /> : <ChevronRight size={12} />}
        </button>
        {quickOpen && (
          <div className="px-3 pb-3 space-y-2 border-t border-border-default pt-2">
            <QuickOptionsCard title="A. Add Margin" items={addLabels} />
            <QuickOptionsCard title="B. Reduce Leverage" items={levLabels} />
            <QuickOptionsCard title="C. Partial Close" items={closeLabels} />
          </div>
        )}
      </div>

      <p className="text-[10px] text-text-secondary/50 italic leading-relaxed">
        ESTIMATE — ISOLATED MARGIN APPROXIMATION. No execution. Suggestions only.
        Cross-margin users: actual numbers differ — adjust via HL.
      </p>
    </div>
  );
}
