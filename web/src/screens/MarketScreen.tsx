import { useMarket } from '../hooks/useMarket';
import { MarketCard } from '../components/MarketCard';

interface MarketScreenProps {
  onUseAsEntry: (price: string) => void;
}

export function MarketScreen({ onUseAsEntry }: MarketScreenProps) {
  const { data, loading, error, lastUpdatedSecs, refetch } = useMarket();

  return (
    <div className="space-y-4">
      {/* Title with live indicator */}
      <div className="flex items-center gap-2">
        <h1 className="text-lg font-bold text-text-primary">BTC Market</h1>
        {data && !loading && (
          <span className="flex items-center gap-1.5 text-[10px] text-success bg-success/10 border border-success/30 rounded-full px-2 py-0.5">
            <span className="w-1.5 h-1.5 rounded-full bg-success animate-pulse" />
            Live
          </span>
        )}
      </div>

      <MarketCard
        data={data}
        loading={loading}
        error={error}
        lastUpdatedSecs={lastUpdatedSecs}
        onUseAsEntry={onUseAsEntry}
        onRetry={refetch}
      />

      {/* How to use — connects Market → Planner → Portfolio */}
      <div className="bg-bg-card rounded-xl border border-border-default p-4 space-y-2">
        <h3 className="text-xs font-semibold text-text-secondary uppercase tracking-wider">
          How to use
        </h3>
        <ul className="text-xs text-text-secondary space-y-1.5">
          <li className="flex items-start gap-2">
            <span className="text-accent font-semibold">1.</span>
            Check current BTC market conditions — funding, spread, and dislocation
          </li>
          <li className="flex items-start gap-2">
            <span className="text-accent font-semibold">2.</span>
            Click &ldquo;Use as Entry&rdquo; to pre-fill the Planner with live mark price
          </li>
          <li className="flex items-start gap-2">
            <span className="text-accent font-semibold">3.</span>
            Configure alerts in the Portfolio tab to get Discord notifications when conditions change
          </li>
        </ul>
      </div>
    </div>
  );
}
