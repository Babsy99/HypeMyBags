import type { PortfolioAggregate } from '../lib/portfolio';
import { fmtNotional } from '../lib/portfolio';

interface PortfolioAggregateProps {
  aggregate:     PortfolioAggregate;
  equity:        number | null;
  onEquityChange: (v: number | null) => void;
}

function LevCell({ val }: { val: number | null }) {
  if (val === null) return <span className="text-text-secondary">—</span>;
  const n = val.toFixed(2);
  const cls = val > 10 ? 'text-danger' : val > 5 ? 'text-warning' : 'text-success';
  return <span className={cls}>{n}×</span>;
}

function UtilCell({ val }: { val: number | null }) {
  if (val === null) return <span className="text-text-secondary">—</span>;
  const pct = val * 100;
  const cls = pct > 80 ? 'text-danger' : pct > 50 ? 'text-warning' : 'text-success';
  return <span className={cls}>{pct.toFixed(1)}%</span>;
}

export function PortfolioAggregatePanel({ aggregate, equity, onEquityChange }: PortfolioAggregateProps) {
  function handleEquityInput(e: React.ChangeEvent<HTMLInputElement>) {
    const v = parseFloat(e.target.value);
    onEquityChange(isNaN(v) || v <= 0 ? null : v);
  }

  return (
    <div className="bg-bg-card rounded-xl p-3 border border-border-default space-y-3">
      <h3 className="text-xs font-semibold text-text-secondary uppercase tracking-wider">Portfolio Aggregate</h3>

      <div className="grid grid-cols-2 gap-x-4 gap-y-1.5 text-xs">
        <span className="text-text-secondary">Gross Notional</span>
        <span className="text-text-primary font-mono text-right">{fmtNotional(aggregate.grossNotional)}</span>

        <span className="text-text-secondary">Net Notional</span>
        <span className="text-text-primary font-mono text-right">{fmtNotional(aggregate.netNotional)}</span>

        <span className="text-text-secondary">Eff. Leverage (gross)</span>
        <span className="text-right"><LevCell val={aggregate.effectiveLeverageGross} /></span>

        <span className="text-text-secondary">Eff. Leverage (net)</span>
        <span className="text-right"><LevCell val={aggregate.effectiveLeverageNet} /></span>

        <span className="text-text-secondary">Margin Utilization</span>
        <span className="text-right"><UtilCell val={aggregate.marginUtilization} /></span>
      </div>

      {/* Account Equity input */}
      <div className="flex items-center gap-2 pt-1 border-t border-border-default">
        <label className="text-xs text-text-secondary whitespace-nowrap">Account Equity ($)</label>
        <input
          type="number"
          value={equity ?? ''}
          onChange={handleEquityInput}
          placeholder="e.g. 10000"
          min="1"
          step="any"
          className="flex-1 bg-bg-surface border border-border-default rounded px-2 py-1 text-xs text-text-primary font-mono focus:outline-none focus:ring-1 focus:ring-accent"
        />
        <span className="text-[10px] text-text-secondary/60 italic whitespace-nowrap">(manually entered)</span>
      </div>

      <p className="text-[10px] text-text-secondary/50 italic leading-relaxed">
        HEURISTIC — gross long+short, not cross-margin adjusted
      </p>
    </div>
  );
}
