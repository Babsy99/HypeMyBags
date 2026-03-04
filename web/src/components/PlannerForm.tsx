import { useState, useEffect, FormEvent } from 'react';
import { Loader2 } from 'lucide-react';
import { calcTrade } from '../lib/api';
import { track } from '../lib/telemetry';
import type { CalcRequest, CalcResponse } from '../types/api';
import type { PlannerPrefill } from '../App';

interface PlannerFormProps {
  prefill?: PlannerPrefill;
  onResult: (req: CalcRequest, res: CalcResponse) => void;
}

const DEFAULT_FORM = {
  equity_usdc: '',
  risk_budget_usdc: '',
  entry_px: '',
  stop_px: '',
  fee_bps: '35',
  slippage_bps: '10',
  leverage: '10',
  sz_decimals: '5',
};

export function PlannerForm({ prefill, onResult }: PlannerFormProps) {
  const [direction, setDirection] = useState<'LONG' | 'SHORT'>('LONG');
  const [form, setForm] = useState(DEFAULT_FORM);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (prefill) {
      setForm(prev => ({
        ...prev,
        entry_px: prefill.entry_px,
        ...(prefill.leverage ? { leverage: prefill.leverage } : {}),
      }));
      if (prefill.direction) setDirection(prefill.direction);
    }
  }, [prefill]);

  function set(field: keyof typeof DEFAULT_FORM, value: string) {
    setForm((prev) => ({ ...prev, [field]: value }));
  }

  async function handleSubmit(e: FormEvent) {
    e.preventDefault();
    track('calculate_clicked');
    setLoading(true);
    setError(null);
    const req: CalcRequest = {
      equity_usdc: form.equity_usdc,
      risk_budget_usdc: form.risk_budget_usdc,
      entry_px: form.entry_px,
      stop_px: form.stop_px,
      direction,
      fee_bps: form.fee_bps,
      slippage_bps: form.slippage_bps,
      leverage: parseInt(form.leverage, 10),
      sz_decimals: parseInt(form.sz_decimals, 10),
    };
    try {
      const res = await calcTrade(req);
      onResult(req, res);
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Calculation failed');
    } finally {
      setLoading(false);
    }
  }

  const inputClass =
    'w-full bg-bg-card border border-border-default rounded-xl px-3 py-2 text-sm text-text-primary font-mono placeholder-text-secondary focus:outline-none focus:border-accent focus:ring-1 focus:ring-accent/20';

  return (
    <form onSubmit={(e) => { void handleSubmit(e); }} className="space-y-4">
      {/* Direction toggle */}
      <div className="flex gap-2">
        <button
          type="button"
          onClick={() => setDirection('LONG')}
          className={`flex-1 py-2 rounded-xl text-sm font-semibold border transition-colors ${
            direction === 'LONG'
              ? 'bg-success border-success text-white'
              : 'bg-bg-card border-border-default text-text-secondary hover:border-success hover:text-success'
          }`}
        >
          LONG
        </button>
        <button
          type="button"
          onClick={() => setDirection('SHORT')}
          className={`flex-1 py-2 rounded-xl text-sm font-semibold border transition-colors ${
            direction === 'SHORT'
              ? 'bg-danger border-danger text-white'
              : 'bg-bg-card border-border-default text-text-secondary hover:border-danger hover:text-danger'
          }`}
        >
          SHORT
        </button>
      </div>

      {/* Main inputs */}
      <div className="grid grid-cols-2 gap-3">
        <div>
          <label className="block text-xs text-text-secondary mb-1">Equity (USDC)</label>
          <input
            type="text"
            inputMode="decimal"
            value={form.equity_usdc}
            onChange={(e) => set('equity_usdc', e.target.value)}
            placeholder="10000"
            required
            className={inputClass}
          />
        </div>
        <div>
          <label className="block text-xs text-text-secondary mb-1">Risk Budget (USDC)</label>
          <input
            type="text"
            inputMode="decimal"
            value={form.risk_budget_usdc}
            onChange={(e) => set('risk_budget_usdc', e.target.value)}
            placeholder="500"
            required
            className={inputClass}
          />
        </div>
        <div>
          <label className="block text-xs text-text-secondary mb-1">Entry Price</label>
          <input
            type="text"
            inputMode="decimal"
            value={form.entry_px}
            onChange={(e) => set('entry_px', e.target.value)}
            placeholder="110000"
            required
            className={inputClass}
          />
        </div>
        <div>
          <label className="block text-xs text-text-secondary mb-1">Stop Price</label>
          <input
            type="text"
            inputMode="decimal"
            value={form.stop_px}
            onChange={(e) => set('stop_px', e.target.value)}
            placeholder="109000"
            required
            className={inputClass}
          />
        </div>
      </div>

      {/* Advanced inputs */}
      <details className="group">
        <summary className="cursor-pointer text-xs text-text-secondary select-none mb-2 flex items-center gap-1">
          <span className="group-open:rotate-90 inline-block transition-transform">&#9658;</span>
          Advanced Settings
        </summary>
        <div className="grid grid-cols-2 gap-3 mt-2">
          <div>
            <label className="block text-xs text-text-secondary mb-1">Fee (× 0.1 bps)</label>
            <input
              type="text"
              inputMode="decimal"
              value={form.fee_bps}
              onChange={(e) => set('fee_bps', e.target.value)}
              placeholder="35 = 3.5 bps"
              className={inputClass}
            />
          </div>
          <div>
            <label className="block text-xs text-text-secondary mb-1">Slippage (× 0.1 bps)</label>
            <input
              type="text"
              inputMode="decimal"
              value={form.slippage_bps}
              onChange={(e) => set('slippage_bps', e.target.value)}
              placeholder="10 = 1.0 bps"
              className={inputClass}
            />
          </div>
          <div>
            <label className="block text-xs text-text-secondary mb-1">Leverage</label>
            <input
              type="text"
              inputMode="numeric"
              value={form.leverage}
              onChange={(e) => set('leverage', e.target.value)}
              className={inputClass}
            />
          </div>
          <div>
            <label className="block text-xs text-text-secondary mb-1">Size Decimals</label>
            <input
              type="text"
              inputMode="numeric"
              value={form.sz_decimals}
              onChange={(e) => set('sz_decimals', e.target.value)}
              className={inputClass}
            />
          </div>
        </div>
      </details>

      {error && (
        <div className="rounded-xl bg-danger/10 border border-danger/30 px-3 py-2 text-sm text-danger">
          {error}
        </div>
      )}

      <button
        type="submit"
        disabled={loading}
        className="w-full bg-accent text-bg-base font-bold py-3 rounded-xl flex items-center justify-center gap-2 disabled:opacity-60 hover:bg-amber-400 shadow-glow-sm hover:shadow-glow-md transition-all"
      >
        {loading ? (
          <>
            <Loader2 size={18} className="animate-spin" />
            Calculating...
          </>
        ) : (
          'Calculate'
        )}
      </button>
    </form>
  );
}
