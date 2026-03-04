import { useState } from 'react';
import { ChevronDown, ChevronRight, ExternalLink } from 'lucide-react';
import { MarginOptimizerPanel } from './MarginOptimizerPanel';
import type { PortfolioPosition, PositionRiskDerived } from '../lib/portfolio';
import { fmtPriceShort, roundSuggestionAmount } from '../lib/portfolio';

// ── Risk Status Badge ────────────────────────────────────────────────────────

const SEVERITY_CONFIG = {
  healthy:  { label: 'SAFE',     cls: 'bg-success/15 text-success border-success/30' },
  moderate: { label: 'WATCH',    cls: 'bg-warning/15 text-warning border-warning/30' },
  high:     { label: 'HIGH',     cls: 'bg-danger/15 text-danger border-danger/30' },
  critical: { label: 'CRITICAL', cls: 'bg-danger/25 text-danger border-danger/50' },
} as const;

export function RiskStatusBadge({ severity }: { severity: PositionRiskDerived['severity'] }) {
  if (!severity) return null;
  const { label, cls } = SEVERITY_CONFIG[severity];
  return (
    <span className={`text-[10px] font-semibold px-1.5 py-0.5 rounded border ${cls}`}>
      {label}
    </span>
  );
}

// ── Helpers ──────────────────────────────────────────────────────────────────

function bufferColorClass(pct: number | null): string {
  if (pct === null) return 'text-text-secondary';
  if (pct > 15) return 'text-success';
  if (pct >= 10) return 'text-warning';
  if (pct >= 5)  return 'text-danger/80';
  return 'text-danger';
}

function fmtUsd(n: number): string {
  const abs = Math.abs(n);
  const str = '$' + abs.toLocaleString('en-US', { minimumFractionDigits: 0, maximumFractionDigits: 0 });
  return n < 0 ? '-' + str : str;
}

function fmtSignedUsd(n: number): string {
  const prefix = n >= 0 ? '+' : '';
  return prefix + fmtUsd(n);
}

// ── Main Component ───────────────────────────────────────────────────────────

interface PositionRiskCardProps {
  position:        PortfolioPosition;
  risk:            PositionRiskDerived;
  onOpenInPlanner: () => void;
}

export function PositionRiskCard({ position, risk, onOpenInPlanner }: PositionRiskCardProps) {
  const [showOptimizer, setShowOptimizer] = useState(false);
  const isCross = position.marginType === 'cross';

  // Cross-margin fallback
  if (isCross) {
    return (
      <tr>
        <td colSpan={8} className="p-0">
          <div className="bg-bg-surface/50 mx-1 mb-1 p-2.5 border-x border-b border-border-default rounded-b-lg space-y-2">
            <p className="text-xs text-text-secondary italic">
              Cross-margin — liquidation estimates unavailable. Gap risk below is approximate.
            </p>
            {/* Gap risk is still valid for cross-margin (PnL math is the same) */}
            <div className="grid grid-cols-2 gap-2 text-xs">
              <div>
                <span className="text-text-secondary">-5% Shock PnL</span>
                <div className={`font-mono tabular-nums font-medium mt-0.5 ${risk.gapShockPnl < 0 ? 'text-danger' : 'text-success'}`}>
                  {fmtSignedUsd(risk.gapShockPnl)}
                </div>
              </div>
              <div>
                <span className="text-text-secondary">Notional</span>
                <div className="font-mono tabular-nums font-medium mt-0.5 text-text-primary">
                  {fmtUsd(risk.notional)}
                </div>
              </div>
            </div>
            <button
              type="button"
              onClick={e => { e.stopPropagation(); onOpenInPlanner(); }}
              className="flex items-center gap-1 text-xs text-accent hover:text-accent/80 transition-colors"
            >
              <ExternalLink size={11} />
              Open in Planner
            </button>
          </div>
        </td>
      </tr>
    );
  }

  const rec = risk.recommendation;

  return (
    <tr>
      <td colSpan={8} className="p-0">
        <div className="bg-bg-surface/50 mx-1 mb-1 p-2.5 border-x border-b border-border-default rounded-b-lg space-y-2">

          {/* ── Risk Summary ── */}
          <div className="flex items-center justify-between">
            <div className="flex items-center gap-4 text-xs">
              <div>
                <span className="text-text-secondary">Liquidation</span>
                <span className="ml-1.5 font-mono tabular-nums font-medium text-text-primary">
                  {risk.liqPx != null ? fmtPriceShort(risk.liqPx) : '--'}
                </span>
              </div>
              <div>
                <span className="text-text-secondary">Buffer</span>
                <span className={`ml-1.5 font-mono tabular-nums font-medium ${bufferColorClass(risk.bufferPct)}`}>
                  {risk.bufferPct != null ? risk.bufferPct.toFixed(1) + '%' : '--'}
                </span>
              </div>
            </div>
            <RiskStatusBadge severity={risk.severity} />
          </div>

          {/* ── Recommendation (action first) ── */}
          {rec && rec.severity !== 'healthy' && (
            <div className="text-xs">
              <p className="text-accent">
                → Add {roundSuggestionAmount(rec.addMarginAmount)} to move liq to {fmtPriceShort(rec.suggestedLiqPx)} ({rec.newBufferPct.toFixed(0)}% buffer)
              </p>
              {rec.alternativeLeverage != null && (
                <p className="text-text-secondary mt-0.5">
                  or reduce leverage to {rec.alternativeLeverage.toFixed(1)}×
                </p>
              )}
            </div>
          )}
          {rec && rec.severity === 'healthy' && (
            <p className="text-xs text-success">✓ Buffer is healthy — no action needed</p>
          )}

          {/* ── Gap Risk (analytics second) ── */}
          <div className="grid grid-cols-3 gap-2 text-xs">
            {risk.wipeDist != null && (
              <div>
                <div className="text-text-secondary">Wipe Dist</div>
                <div className={`font-mono tabular-nums font-medium mt-0.5 ${
                  risk.wipeDist < 1 ? 'text-danger' : risk.wipeDist < 5 ? 'text-warning' : 'text-text-primary'
                }`}>
                  {risk.wipeDist < 0.05 ? '< 0.1%' : risk.wipeDist.toFixed(1) + '%'}
                </div>
              </div>
            )}
            <div>
              <div className="text-text-secondary">-5% Shock PnL</div>
              <div className={`font-mono tabular-nums font-medium mt-0.5 ${risk.gapShockPnl < 0 ? 'text-danger' : 'text-success'}`}>
                {fmtSignedUsd(risk.gapShockPnl)}
              </div>
            </div>
            {risk.gapMarginLeft != null && risk.gapMarginPct != null && (
              <div>
                <div className="text-text-secondary">Margin Left</div>
                <div className={`font-mono tabular-nums font-medium mt-0.5 ${bufferColorClass(risk.gapMarginPct)}`}>
                  {fmtUsd(risk.gapMarginLeft)} ({risk.gapMarginPct.toFixed(0)}%)
                </div>
              </div>
            )}
          </div>

          {/* ── Actions ── */}
          <div className="flex items-center justify-between pt-1 border-t border-border-default">
            <button
              type="button"
              onClick={e => { e.stopPropagation(); setShowOptimizer(o => !o); }}
              className="flex items-center gap-1 text-xs text-text-secondary hover:text-text-primary transition-colors"
            >
              {showOptimizer ? <ChevronDown size={12} /> : <ChevronRight size={12} />}
              Margin Optimizer
            </button>
            <button
              type="button"
              onClick={e => { e.stopPropagation(); onOpenInPlanner(); }}
              className="flex items-center gap-1 text-xs text-accent hover:text-accent/80 transition-colors"
            >
              <ExternalLink size={11} />
              Open in Planner
            </button>
          </div>

          {/* ── Embedded Margin Optimizer (collapsible) ── */}
          {showOptimizer && (
            <div onClick={e => e.stopPropagation()}>
              <MarginOptimizerPanel position={position} />
            </div>
          )}
        </div>
      </td>
    </tr>
  );
}
