import { RefreshCw, TrendingUp, TrendingDown } from 'lucide-react';
import type { BtcSnapshot } from '../types/api';

interface MarketCardProps {
  data: BtcSnapshot | null;
  loading: boolean;
  error: string | null;
  lastUpdatedSecs: number;
  onUseAsEntry: (price: string) => void;
  onRetry: () => void;
}

function fmtPrice(val: string): string {
  const n = parseFloat(val);
  if (isNaN(n)) return val;
  return '$' + n.toLocaleString('en-US', { minimumFractionDigits: 2, maximumFractionDigits: 2 });
}

function fmtFundingRate(val: string): { text: string; isPositive: boolean } {
  const n = parseFloat(val);
  if (isNaN(n)) return { text: val, isPositive: true };
  const pct = (n * 100).toFixed(4);
  const sign = n >= 0 ? '+' : '';
  const hourly = (n * 100).toFixed(4);
  return {
    text: `${sign}${pct}% / hr (${sign}${hourly}%)`,
    isPositive: n >= 0,
  };
}

function fmtAnnualFunding(val: string): string {
  const n = parseFloat(val);
  if (isNaN(n)) return val;
  const annual = n * 8760 * 100;
  const sign = annual >= 0 ? '+' : '';
  return `${sign}${annual.toFixed(2)}% annually`;
}

function SkeletonLine({ wide }: { wide?: boolean }) {
  return (
    <div
      className={`h-4 bg-bg-surface rounded animate-pulse ${wide ? 'w-3/4' : 'w-1/2'}`}
    />
  );
}

interface DataRowProps {
  label: string;
  value: string;
  colorClass?: string;
}

function DataRow({ label, value, colorClass }: DataRowProps) {
  return (
    <div className="flex items-center justify-between py-1.5">
      <span className="text-xs text-text-secondary">{label}</span>
      <span className={`text-sm font-mono font-medium ${colorClass ?? 'text-text-primary'}`}>{value}</span>
    </div>
  );
}

export function MarketCard({ data, loading, error, lastUpdatedSecs, onUseAsEntry, onRetry }: MarketCardProps) {
  if (error) {
    return (
      <div className="bg-bg-card rounded-xl border border-border-default p-5 space-y-3">
        <div className="flex items-center gap-2 text-danger text-sm">
          <TrendingDown size={16} />
          Failed to load market data
        </div>
        <p className="text-xs text-text-secondary">{error}</p>
        <button
          type="button"
          onClick={onRetry}
          className="flex items-center gap-2 text-sm text-accent hover:text-amber-400 transition-colors"
        >
          <RefreshCw size={14} />
          Retry
        </button>
      </div>
    );
  }

  if (loading && !data) {
    return (
      <div className="bg-bg-card rounded-xl border border-border-default p-5 space-y-4">
        <div className="h-10 w-48 bg-bg-surface rounded animate-pulse" />
        <div className="space-y-3">
          {[1, 2, 3, 4, 5].map((i) => (
            <div key={i} className="flex justify-between items-center">
              <SkeletonLine />
              <SkeletonLine wide />
            </div>
          ))}
        </div>
      </div>
    );
  }

  if (!data) return null;

  const funding = fmtFundingRate(data.funding_rate);
  const dislocPct = parseFloat(data.hl_binance_dislocation_pct);
  const dislocColor = Math.abs(dislocPct) > 0.1 ? 'text-warning' : 'text-text-primary';

  return (
    <div className="bg-bg-card rounded-xl border border-border-default p-5 space-y-4">
      {/* Mark price header */}
      <div>
        <p className="text-xs text-text-secondary mb-1 flex items-center gap-1">
          <TrendingUp size={12} />
          BTC/USDC Mark Price
        </p>
        <div className="flex items-end gap-2">
          <span className="text-3xl font-bold font-mono text-text-primary tracking-tight">
            {fmtPrice(data.mark_px)}
          </span>
          {loading && (
            <span className="text-xs text-text-secondary mb-1 animate-pulse">updating...</span>
          )}
        </div>
      </div>

      {/* Data rows */}
      <div className="divide-y divide-border-default">
        <DataRow label="Oracle Price" value={fmtPrice(data.oracle_px)} />
        <DataRow
          label="Funding Rate"
          value={funding.text}
          colorClass={funding.isPositive ? 'text-success' : 'text-danger'}
        />
        <DataRow
          label="Annual Funding (est.)"
          value={fmtAnnualFunding(data.funding_rate)}
          colorClass={parseFloat(data.funding_rate) >= 0 ? 'text-success' : 'text-danger'}
        />
        <DataRow label="Spread" value={`$${parseFloat(data.spread).toFixed(2)}`} />
        <DataRow label="Best Bid" value={fmtPrice(data.best_bid)} />
        <DataRow label="Best Ask" value={fmtPrice(data.best_ask)} />
        <DataRow label="Binance Spot" value={fmtPrice(data.binance_spot_px)} />
        <DataRow
          label="HL/Binance Dislocation"
          value={`${parseFloat(data.hl_binance_dislocation_pct).toFixed(4)}%`}
          colorClass={dislocColor}
        />
      </div>

      {/* Use as Entry button */}
      <button
        type="button"
        onClick={() => onUseAsEntry(data.mark_px)}
        className="w-full bg-accent text-bg-base font-bold py-2.5 rounded-xl text-sm hover:bg-amber-400 shadow-glow-sm hover:shadow-glow-md transition-all"
      >
        Use as Entry →
      </button>

      {/* Last updated */}
      <p className="text-xs text-text-secondary text-center">
        Last updated: {lastUpdatedSecs}s ago
      </p>
    </div>
  );
}
