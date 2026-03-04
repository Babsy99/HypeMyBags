import { AlertTriangle } from 'lucide-react';
import type { LiquidationCluster } from '../lib/portfolio';
import { fmtNotional, fmtPriceShort, fmtPct1 } from '../lib/portfolio';
import { LiquidationHeatmap } from './LiquidationHeatmap';

interface LiquidationClusterPanelProps {
  clusters: LiquidationCluster[];
  markPx?: number;
  userLiqPx?: number;
}

export function LiquidationClusterPanel({ clusters, markPx, userLiqPx }: LiquidationClusterPanelProps) {
  if (clusters.length === 0) {
    return (
      <div className="bg-bg-card rounded-xl p-3 border border-border-default">
        <h3 className="text-xs font-semibold text-text-secondary uppercase tracking-wider mb-2">Liquidation Clustering</h3>
        <p className="text-xs text-text-secondary italic">No positions — add positions above.</p>
      </div>
    );
  }

  return (
    <div className="bg-bg-card rounded-xl p-3 border border-border-default space-y-2">
      <h3 className="text-xs font-semibold text-text-secondary uppercase tracking-wider">Liquidation Clustering</h3>

      {/* Visual heatmap — only when 2+ clusters */}
      {clusters.length >= 2 && (
        <LiquidationHeatmap clusters={clusters} markPx={markPx} userLiqPx={userLiqPx} />
      )}

      {/* Text-based cluster detail list */}
      <div className="space-y-1.5">
        {clusters.map((cl, i) => (
          <div
            key={i}
            className={`rounded-lg p-2 text-xs border ${
              cl.highConcentration
                ? 'border-danger/40 bg-danger/5'
                : 'border-border-default bg-bg-surface'
            }`}
          >
            <div className="flex items-start justify-between gap-2">
              <span className="text-text-primary">
                {cl.count} position{cl.count !== 1 ? 's' : ''}
                {' '}({fmtNotional(cl.grossNotional)}, {fmtPct1(cl.notionalPct)} of portfolio)
                {' '}near {fmtPriceShort(cl.anchorPx)} ± 2%
              </span>
              {cl.highConcentration && (
                <span className="flex items-center gap-1 text-danger whitespace-nowrap font-medium shrink-0">
                  <AlertTriangle size={11} />
                  HIGH CONCENTRATION
                </span>
              )}
            </div>
            {cl.minLiqPx !== cl.maxLiqPx && (
              <p className="text-text-secondary/60 mt-0.5">
                Range: {fmtPriceShort(cl.minLiqPx)} – {fmtPriceShort(cl.maxLiqPx)}
              </p>
            )}
            {cl.highConcentration && (
              <p className="text-danger/70 mt-0.5 italic">
                {(cl.notionalPct * 100).toFixed(0)}% of portfolio notional liquidates near this price
              </p>
            )}
          </div>
        ))}
      </div>

      <p className="text-[10px] text-text-secondary/50 italic">
        HEURISTIC — informational only, actual HL liquidation sequence may differ
      </p>
    </div>
  );
}
