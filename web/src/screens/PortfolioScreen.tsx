import { useState, useEffect, useCallback, useMemo } from 'react';
import { RefreshCw, Trash2, Lock, AlertTriangle, Download } from 'lucide-react';
import { PositionForm }              from '../components/PositionForm';
import { PortfolioAggregatePanel }   from '../components/PortfolioAggregate';
import { LiquidationClusterPanel }   from '../components/LiquidationClusterPanel';
import { PositionRiskCard, RiskStatusBadge } from '../components/PositionRiskCard';
import { LockedCard }                from '../components/LockedCard';
import { AlertsConfigPanel }         from '../components/AlertsConfigPanel';
import { fetchAllMids, fetchAccountPositions } from '../lib/api';
import {
  loadPositions,
  savePositions,
  loadEquity,
  saveEquity,
  loadAddress,
  saveAddress,
  addPosition,
  removePosition,
  computeAggregate,
  clusterPositions,
  computePositionRisk,
  fmtPriceShort,
} from '../lib/portfolio';
import type { PortfolioPosition } from '../lib/portfolio';
import type { PositionDto } from '../types/api';
import type { PlannerPrefill } from '../App';

interface PortfolioScreenProps {
  pro:              boolean;
  onUpgrade:        () => void;
  onOpenInPlanner?: (prefill: PlannerPrefill) => void;
}

// ── Per-row component (enables useMemo for risk computation) ─────────────────

function PositionRow({
  pos,
  isExpanded,
  onToggle,
  onRemove,
  onOpenInPlanner,
}: {
  pos:              PortfolioPosition;
  isExpanded:       boolean;
  onToggle:         () => void;
  onRemove:         () => void;
  onOpenInPlanner:  () => void;
}) {
  const mark = pos.markPx ?? pos.entryPx;
  const isCross = pos.marginType === 'cross';

  const risk = useMemo(() => computePositionRisk(pos, mark), [pos, mark]);

  // PnL: prefer HL-reported for imported, else compute.
  const pnl = (pos.imported && pos.hlUnrealizedPnl != null)
    ? pos.hlUnrealizedPnl
    : pos.direction === 'LONG'
      ? (mark - pos.entryPx) * pos.size
      : (pos.entryPx - mark) * pos.size;

  return (
    <>
      <tr
        onClick={onToggle}
        className={`border-b border-border-default cursor-pointer transition-colors ${
          isExpanded ? 'bg-accent/5 border-b-transparent' : 'hover:bg-bg-surface/50'
        }`}
      >
        <td className="px-3 py-2">
          <div className="flex items-center gap-1.5">
            <span className="font-medium text-text-primary">{pos.coin}</span>
            <span className={`text-[10px] px-1 rounded ${
              pos.direction === 'LONG'
                ? 'bg-success/10 text-success'
                : 'bg-danger/10 text-danger'
            }`}>{pos.direction}</span>
            <span className="text-text-secondary/50">{pos.leverage}×</span>
            {isCross && (
              <span className="text-[10px] px-1 rounded bg-warning/10 text-warning">cross</span>
            )}
          </div>
        </td>
        <td className="text-right px-2 py-2 font-mono tabular-nums text-text-primary">{pos.size.toFixed(4)}</td>
        <td className="text-right px-2 py-2 font-mono tabular-nums text-text-secondary">{fmtPriceShort(pos.entryPx)}</td>
        <td className="text-right px-2 py-2 font-mono tabular-nums text-text-primary">
          {pos.markPx ? fmtPriceShort(pos.markPx) : <span className="text-text-secondary/40">—</span>}
        </td>
        <td className={`text-right px-2 py-2 font-mono tabular-nums ${pnl >= 0 ? 'text-success' : 'text-danger'}`}>
          {pnl >= 0 ? '+' : ''}${Math.abs(pnl).toLocaleString('en-US', { maximumFractionDigits: 0 })}
        </td>
        <td className="text-right px-2 py-2 font-mono tabular-nums text-text-secondary">
          {isCross ? (
            <span className="text-text-secondary/40 text-[10px]">N/A</span>
          ) : risk.liqPx != null ? (
            <>
              {fmtPriceShort(risk.liqPx)}
              <span className="text-text-secondary/40">
                {pos.imported ? ' (HL)' : '~'}
              </span>
            </>
          ) : (
            <span className="text-text-secondary/40">—</span>
          )}
        </td>
        <td className="text-right px-2 py-2">
          <RiskStatusBadge severity={risk.severity} />
        </td>
        <td className="px-2 py-2">
          <button
            type="button"
            onClick={e => { e.stopPropagation(); onRemove(); }}
            className="text-text-secondary/40 hover:text-danger transition-colors"
          >
            <Trash2 size={12} />
          </button>
        </td>
      </tr>

      {/* Expandable risk card */}
      {isExpanded && (
        <PositionRiskCard
          position={pos}
          risk={risk}
          onOpenInPlanner={onOpenInPlanner}
        />
      )}
    </>
  );
}

// ── Pro view ──────────────────────────────────────────────────────────────────

function PortfolioProView({ onOpenInPlanner }: { onOpenInPlanner?: (prefill: PlannerPrefill) => void }) {
  const [positions, setPositions] = useState<PortfolioPosition[]>(loadPositions);
  const [equity, setEquity]       = useState<number | null>(loadEquity);
  const [loading, setLoading]     = useState(false);
  const [midsAge, setMidsAge]     = useState<number | null>(null);
  const [selectedId, setSelectedId] = useState<string | null>(null);

  // HL address import state.
  const [hlAddress, setHlAddress]       = useState<string>(loadAddress() ?? '');
  const [importing, setImporting]       = useState(false);
  const [importError, setImportError]   = useState<string | null>(null);
  const [hasCrossMargin, setHasCrossMargin] = useState(false);

  // Refresh live marks from allMids endpoint.
  const refreshMids = useCallback(async () => {
    setLoading(true);
    try {
      const res = await fetchAllMids();
      setPositions(prev =>
        prev.map(pos => {
          const mid = res.mids[pos.coin];
          return mid ? { ...pos, markPx: parseFloat(mid) } : pos;
        })
      );
      setMidsAge(res.age_ms);
    } catch {
      // Stream offline — silently keep existing marks.
    } finally {
      setLoading(false);
    }
  }, []);

  // Auto-refresh on mount and when positions change.
  useEffect(() => {
    if (positions.length > 0) void refreshMids();
  }, []); // eslint-disable-line react-hooks/exhaustive-deps

  // Detect cross-margin in current positions.
  useEffect(() => {
    setHasCrossMargin(positions.some(p => p.marginType === 'cross'));
  }, [positions]);

  async function handleImport() {
    const addr = hlAddress.trim();
    if (!/^0x[0-9a-fA-F]{40}$/.test(addr)) {
      setImportError('Invalid address. Must be 0x + 40 hex characters.');
      return;
    }
    setImporting(true);
    setImportError(null);
    try {
      const res = await fetchAccountPositions(addr);
      saveAddress(addr);

      // Map DTO → PortfolioPosition
      const imported: PortfolioPosition[] = res.positions.map((p: PositionDto, i: number) => ({
        id:              `hl-${Date.now()}-${i}`,
        coin:            p.coin,
        size:            parseFloat(p.size),
        entryPx:         parseFloat(p.entry_px),
        leverage:        p.leverage,
        direction:       p.direction,
        addedAt:         new Date().toISOString(),
        imported:        true,
        marginType:      p.margin_type,
        hlLiquidationPx: p.liquidation_px != null ? parseFloat(p.liquidation_px) : null,
        hlMarginUsed:    parseFloat(p.margin_used),
        hlUnrealizedPnl: parseFloat(p.unrealized_pnl),
      }));

      setPositions(imported);
      savePositions(imported);

      // Auto-fill equity from account_value.
      const eqVal = parseFloat(res.account_value);
      if (!isNaN(eqVal) && eqVal > 0) {
        setEquity(eqVal);
        saveEquity(eqVal);
      }

      setSelectedId(null);
      void refreshMids();
    } catch (err) {
      setImportError(err instanceof Error ? err.message : 'Import failed');
    } finally {
      setImporting(false);
    }
  }

  function handleAdd(pos: Omit<PortfolioPosition, 'id' | 'addedAt'>) {
    const updated = addPosition(positions, pos);
    setPositions(updated);
    // Immediately try to fill markPx for the new coin.
    void refreshMids();
  }

  function handleRemove(id: string) {
    const updated = removePosition(positions, id);
    setPositions(updated);
    if (selectedId === id) setSelectedId(null);
  }

  function handleEquityChange(v: number | null) {
    setEquity(v);
    saveEquity(v);
  }

  const aggregate = computeAggregate(positions, equity);
  const clusters  = clusterPositions(positions);

  // Selected position's liq price for heatmap overlay
  const selPos = positions.find(p => p.id === selectedId) ?? null;
  const selLiqPx = selPos && selPos.marginType !== 'cross'
    ? computePositionRisk(selPos, selPos.markPx ?? selPos.entryPx).liqPx ?? undefined
    : undefined;

  return (
    <div className="space-y-4">
      {/* Header */}
      <div className="flex items-center justify-between">
        <p className="text-xs text-text-secondary">
          {positions.length} position{positions.length !== 1 ? 's' : ''}
          {midsAge !== null && (
            <span className="ml-2 text-text-secondary/50">
              · marks {midsAge < 2000 ? 'live' : `${(midsAge / 1000).toFixed(0)}s old`}
            </span>
          )}
        </p>
        <button
          type="button"
          onClick={() => void refreshMids()}
          disabled={loading}
          className="flex items-center gap-1 text-xs text-accent hover:text-accent/80 disabled:opacity-50 transition-colors"
        >
          <RefreshCw size={12} className={loading ? 'animate-spin' : ''} />
          Refresh marks
        </button>
      </div>

      {/* HL Address Import */}
      <div className="bg-bg-card rounded-xl p-3 border border-border-default space-y-2">
        <div className="flex items-center gap-1.5">
          <Download size={12} className="text-text-secondary" />
          <span className="text-xs font-semibold text-text-secondary uppercase tracking-wider">Import from Hyperliquid</span>
        </div>
        <div className="flex items-center gap-2">
          <input
            type="text"
            value={hlAddress}
            onChange={e => setHlAddress(e.target.value)}
            placeholder="0x..."
            className="flex-1 min-w-0 bg-bg-surface border border-border-default rounded px-2 py-1 text-xs text-text-primary font-mono focus:outline-none focus:ring-1 focus:ring-accent"
          />
          <button
            type="button"
            onClick={() => void handleImport()}
            disabled={importing || !hlAddress.trim()}
            className="px-3 py-1 text-xs font-medium bg-accent text-white rounded hover:bg-accent/80 disabled:opacity-50 transition-colors"
          >
            {importing ? 'Importing…' : 'Import'}
          </button>
        </div>
        {importError && (
          <p className="text-[10px] text-danger">{importError}</p>
        )}
        <p className="text-[10px] text-text-secondary/50 italic">
          Read-only. Address saved locally only. Replaces current positions.
        </p>
      </div>

      {/* Cross-margin warning */}
      {hasCrossMargin && (
        <div className="flex items-start gap-2 p-3 bg-warning/10 border border-warning/30 rounded-xl">
          <AlertTriangle size={14} className="text-warning shrink-0 mt-0.5" />
          <p className="text-xs text-warning">
            Cross-margin positions detected. Liquidation estimates and Margin Optimizer are suppressed for cross-margin positions.
          </p>
        </div>
      )}

      {/* Add Position Form */}
      <PositionForm onAdd={handleAdd} />

      {/* Positions Table */}
      {positions.length > 0 && (
        <div className="bg-bg-card rounded-xl border border-border-default overflow-hidden">
          <table className="w-full text-xs">
            <thead>
              <tr className="border-b border-border-default text-text-secondary">
                <th className="text-left px-3 py-2">Coin</th>
                <th className="text-right px-2 py-2">Size</th>
                <th className="text-right px-2 py-2">Entry</th>
                <th className="text-right px-2 py-2">Mark</th>
                <th className="text-right px-2 py-2">PnL</th>
                <th className="text-right px-2 py-2">Liq~</th>
                <th className="text-right px-2 py-2">Risk</th>
                <th className="px-2 py-2" />
              </tr>
            </thead>
            <tbody>
              {positions.map(pos => (
                <PositionRow
                  key={pos.id}
                  pos={pos}
                  isExpanded={pos.id === selectedId}
                  onToggle={() => setSelectedId(pos.id === selectedId ? null : pos.id)}
                  onRemove={() => handleRemove(pos.id)}
                  onOpenInPlanner={() => {
                    if (onOpenInPlanner) {
                      const mark = pos.markPx ?? pos.entryPx;
                      onOpenInPlanner({
                        entry_px:  String(mark),
                        leverage:  String(pos.leverage),
                        direction: pos.direction,
                        size:      String(pos.size),
                      });
                    }
                  }}
                />
              ))}
            </tbody>
          </table>
          <p className="px-3 py-2 text-[10px] text-text-secondary/40 italic border-t border-border-default">
            {positions.some(p => p.imported)
              ? 'Imported from Hyperliquid. Click a row to expand risk console.'
              : 'Liq~ is an estimate (isolated margin). Click a row to expand risk console.'}
          </p>
        </div>
      )}

      {/* Aggregate */}
      {positions.length > 0 && (
        <PortfolioAggregatePanel
          aggregate={aggregate}
          equity={equity}
          onEquityChange={handleEquityChange}
        />
      )}

      {/* Liquidation Clusters */}
      {positions.length >= 2 && (() => {
        // Compute a representative mark price (weighted average or first BTC position)
        const btcPos = positions.find(p => p.coin === 'BTC' && p.markPx);
        const repMarkPx = btcPos?.markPx ?? positions.find(p => p.markPx)?.markPx;
        return (
          <LiquidationClusterPanel
            clusters={clusters}
            markPx={repMarkPx}
            userLiqPx={selLiqPx}
          />
        );
      })()}

      {/* Alerts Config — always visible in Pro view */}
      <AlertsConfigPanel />

      {positions.length === 0 && (
        <div className="text-center py-8 text-text-secondary text-sm">
          Add positions above to analyse your portfolio risk.
        </div>
      )}
    </div>
  );
}

// ── Screen wrapper (gates Free users) ────────────────────────────────────────

export function PortfolioScreen({ pro, onUpgrade, onOpenInPlanner }: PortfolioScreenProps) {
  return (
    <div className="space-y-4">
      <div className="flex items-center justify-between">
        <h1 className="text-lg font-bold text-text-primary">Portfolio</h1>
        {!pro && (
          <span className="flex items-center gap-1 text-xs text-text-secondary">
            <Lock size={11} />
            Pro feature
          </span>
        )}
      </div>

      {pro ? (
        <PortfolioProView onOpenInPlanner={onOpenInPlanner} />
      ) : (
        <div className="space-y-3">
          <LockedCard
            title="Portfolio Risk"
            description="Track multiple positions, see aggregate leverage, and spot liquidation clusters."
            pro={false}
            onClick={onUpgrade}
          />
          <LockedCard
            title="Margin Optimizer"
            description="Get add-margin, reduce-leverage, and partial-close suggestions for each position."
            pro={false}
            onClick={onUpgrade}
          />
        </div>
      )}
    </div>
  );
}
