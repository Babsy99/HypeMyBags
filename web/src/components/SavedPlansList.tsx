import { useState } from 'react';
import { X, ChevronDown, ChevronRight, Download, BookMarked } from 'lucide-react';
import type { SavedPlan } from '../types/api';
import { deletePlan, exportCsv } from '../lib/storage';

interface SavedPlansListProps {
  plans: SavedPlan[];
  onDeleted: (id: string) => void;
  onNavigateToPlanner: () => void;
}

function fmtPrice(val: string): string {
  const n = parseFloat(val);
  if (isNaN(n)) return val;
  return '$' + n.toLocaleString('en-US', { minimumFractionDigits: 2, maximumFractionDigits: 2 });
}

function fmtUsdc(val: string): string {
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

function fmtDate(iso: string): string {
  try {
    return new Date(iso).toLocaleString('en-US', {
      month: 'short',
      day: 'numeric',
      year: 'numeric',
      hour: '2-digit',
      minute: '2-digit',
    });
  } catch {
    return iso;
  }
}

interface PlanCardProps {
  plan: SavedPlan;
  onDelete: () => void;
}

function PlanCard({ plan, onDelete }: PlanCardProps) {
  const [expanded, setExpanded] = useState(false);
  const req = plan.request;
  const res = plan.response;
  const isLong = req.direction === 'LONG';
  const liqLow = parseFloat(res.liquidation_buffer_pct) < 5;

  return (
    <div className="bg-bg-card rounded-xl border border-border-default overflow-hidden">
      {/* Header */}
      <div className="flex items-start justify-between p-3 gap-2">
        <div className="min-w-0 flex-1">
          <div className="flex items-center gap-2 mb-1">
            <span
              className={`text-xs font-bold px-2 py-0.5 rounded ${
                isLong
                  ? 'bg-success/20 text-success border border-success/30'
                  : 'bg-danger/20 text-danger border border-danger/30'
              }`}
            >
              {req.direction}
            </span>
            <span className="text-xs text-text-secondary truncate">{fmtDate(plan.savedAt)}</span>
          </div>
          <div className="grid grid-cols-2 gap-x-4 gap-y-0.5">
            <div className="text-xs text-text-secondary">
              Entry: <span className="font-mono text-text-primary">{fmtPrice(req.entry_px)}</span>
            </div>
            <div className="text-xs text-text-secondary">
              Stop: <span className="font-mono text-text-primary">{fmtPrice(req.stop_px)}</span>
            </div>
            <div className="text-xs text-text-secondary">
              Units: <span className="font-mono text-text-primary">{fmtBtc(res.units)}</span>
            </div>
            <div className="text-xs text-text-secondary">
              Notional: <span className="font-mono text-text-primary">{fmtUsdc(res.notional_usdc)}</span>
            </div>
            <div className="text-xs text-text-secondary">
              Risk: <span className="font-mono text-text-primary">{fmtUsdc(req.risk_budget_usdc)}</span>
            </div>
            <div className="text-xs text-text-secondary">
              Leverage: <span className="font-mono text-text-primary">{req.leverage}x</span>
            </div>
          </div>
        </div>
        <button
          type="button"
          onClick={onDelete}
          className="text-text-secondary hover:text-danger transition-colors shrink-0 p-1"
          aria-label="Delete plan"
        >
          <X size={16} />
        </button>
      </div>

      {/* Expand toggle */}
      <button
        type="button"
        onClick={() => setExpanded((e) => !e)}
        className="w-full flex items-center justify-between px-3 py-2 border-t border-border-default text-xs text-text-secondary hover:text-text-primary transition-colors"
      >
        <span>Full Details</span>
        {expanded ? <ChevronDown size={13} /> : <ChevronRight size={13} />}
      </button>

      {expanded && (
        <div className="px-3 pb-3 border-t border-border-default space-y-1 pt-2">
          <div className="grid grid-cols-2 gap-x-4 gap-y-1">
            <Detail label="Margin Required" value={fmtUsdc(res.margin_required_est)} />
            <Detail label="Stop Distance" value={fmtUsdc(res.stop_distance)} />
            <Detail label="Break-even" value={fmtPrice(res.breakeven_price)} />
            <Detail label="1R TP" value={fmtPrice(res.tp_1r)} />
            <Detail label="2R TP" value={fmtPrice(res.tp_2r)} />
            <Detail label="3R TP" value={fmtPrice(res.tp_3r)} />
            <Detail
              label="Liq. Price (est.)"
              value={fmtPrice(res.liquidation_price_est)}
              warn={liqLow}
            />
            <Detail
              label="Liq. Buffer"
              value={fmtPct(res.liquidation_buffer_pct)}
              warn={liqLow}
            />
            <Detail label="Fee (bps)" value={req.fee_bps} />
            <Detail label="Slippage (bps)" value={req.slippage_bps} />
          </div>
          {res.warnings.length > 0 && (
            <div className="mt-2 space-y-1">
              {res.warnings.map((w, i) => (
                <p key={i} className="text-xs text-warning bg-warning/10 rounded px-2 py-1">
                  {w}
                </p>
              ))}
            </div>
          )}
        </div>
      )}
    </div>
  );
}

function Detail({ label, value, warn }: { label: string; value: string; warn?: boolean }) {
  return (
    <div>
      <span className="text-xs text-text-secondary">{label}: </span>
      <span className={`text-xs font-mono ${warn ? 'text-danger' : 'text-text-primary'}`}>{value}</span>
    </div>
  );
}

export function SavedPlansList({ plans, onDeleted, onNavigateToPlanner }: SavedPlansListProps) {
  function handleDelete(id: string) {
    deletePlan(id);
    onDeleted(id);
  }

  if (plans.length === 0) {
    return (
      <div className="flex flex-col items-center justify-center py-16 space-y-4">
        <BookMarked size={40} className="text-text-secondary" />
        <p className="text-text-secondary text-sm">No saved plans yet.</p>
        <button
          type="button"
          onClick={onNavigateToPlanner}
          className="text-accent text-sm underline underline-offset-2 hover:text-amber-400 transition-colors"
        >
          Go to Planner
        </button>
      </div>
    );
  }

  return (
    <div className="space-y-3">
      <div className="flex items-center justify-between">
        <span className="text-xs text-text-secondary">{plans.length} plan{plans.length !== 1 ? 's' : ''} saved</span>
        <button
          type="button"
          onClick={() => exportCsv(plans)}
          className="flex items-center gap-1.5 text-xs text-accent hover:text-amber-400 transition-colors border border-accent/30 rounded-xl px-2.5 py-1.5"
        >
          <Download size={13} />
          Export CSV
        </button>
      </div>
      {plans.map((plan) => (
        <PlanCard key={plan.id} plan={plan} onDelete={() => handleDelete(plan.id)} />
      ))}
    </div>
  );
}
