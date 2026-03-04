import { useState } from 'react';
import { PlusCircle } from 'lucide-react';
import type { PortfolioPosition } from '../lib/portfolio';

interface PositionFormProps {
  onAdd: (pos: Omit<PortfolioPosition, 'id' | 'addedAt'>) => void;
}

const COINS = ['BTC', 'ETH', 'SOL', 'ARB', 'AVAX', 'MATIC', 'DOGE', 'LTC', 'LINK', 'INJ', 'OTHER'];

export function PositionForm({ onAdd }: PositionFormProps) {
  const [coin, setCoin]           = useState('BTC');
  const [customCoin, setCustomCoin] = useState('');
  const [size, setSize]           = useState('');
  const [entryPx, setEntryPx]     = useState('');
  const [leverage, setLeverage]   = useState('10');
  const [direction, setDirection] = useState<'LONG' | 'SHORT'>('LONG');
  const [error, setError]         = useState<string | null>(null);

  function handleSubmit(e: React.FormEvent) {
    e.preventDefault();
    setError(null);

    const resolvedCoin = coin === 'OTHER' ? customCoin.trim().toUpperCase() : coin;
    if (!resolvedCoin) { setError('Enter a coin ticker.'); return; }

    const sizeN     = parseFloat(size);
    const entryPxN  = parseFloat(entryPx);
    const leverageN = parseInt(leverage, 10);

    if (isNaN(sizeN) || sizeN <= 0)        { setError('Size must be > 0.');          return; }
    if (isNaN(entryPxN) || entryPxN <= 0)  { setError('Entry price must be > 0.');   return; }
    if (isNaN(leverageN) || leverageN < 1 || leverageN > 50) {
      setError('Leverage must be 1–50.'); return;
    }

    onAdd({ coin: resolvedCoin, size: sizeN, entryPx: entryPxN, leverage: leverageN, direction });
    // Reset form
    setSize('');
    setEntryPx('');
    setLeverage('10');
    setDirection('LONG');
  }

  return (
    <form onSubmit={handleSubmit} className="bg-bg-card rounded-xl p-3 border border-border-default space-y-3">
      <h3 className="text-xs font-semibold text-text-secondary uppercase tracking-wider">Add Position</h3>

      {/* Row 1: Coin + Direction */}
      <div className="flex gap-2">
        <div className="flex-1">
          <label className="text-xs text-text-secondary block mb-1">Coin</label>
          <select
            value={coin}
            onChange={e => setCoin(e.target.value)}
            className="w-full bg-bg-surface border border-border-default rounded px-2 py-1.5 text-sm text-text-primary focus:outline-none focus:ring-1 focus:ring-accent"
          >
            {COINS.map(c => <option key={c} value={c}>{c === 'OTHER' ? 'Other…' : c}</option>)}
          </select>
        </div>
        {coin === 'OTHER' && (
          <div className="flex-1">
            <label className="text-xs text-text-secondary block mb-1">Ticker</label>
            <input
              type="text"
              value={customCoin}
              onChange={e => setCustomCoin(e.target.value)}
              placeholder="e.g. WIF"
              className="w-full bg-bg-surface border border-border-default rounded px-2 py-1.5 text-sm text-text-primary focus:outline-none focus:ring-1 focus:ring-accent"
            />
          </div>
        )}
        <div>
          <label className="text-xs text-text-secondary block mb-1">Direction</label>
          <div className="flex rounded border border-border-default overflow-hidden">
            {(['LONG', 'SHORT'] as const).map(d => (
              <button
                key={d}
                type="button"
                onClick={() => setDirection(d)}
                className={`text-xs font-medium px-3 py-1.5 transition-colors ${
                  direction === d
                    ? d === 'LONG'
                      ? 'bg-success/20 text-success'
                      : 'bg-danger/20 text-danger'
                    : 'text-text-secondary hover:text-text-primary bg-bg-surface'
                }`}
              >
                {d}
              </button>
            ))}
          </div>
        </div>
      </div>

      {/* Row 2: Size + Entry + Leverage */}
      <div className="flex gap-2">
        <div className="flex-1">
          <label className="text-xs text-text-secondary block mb-1">Size (units)</label>
          <input
            type="number"
            value={size}
            onChange={e => setSize(e.target.value)}
            placeholder="0.1"
            min="0"
            step="any"
            className="w-full bg-bg-surface border border-border-default rounded px-2 py-1.5 text-sm text-text-primary focus:outline-none focus:ring-1 focus:ring-accent"
          />
        </div>
        <div className="flex-1">
          <label className="text-xs text-text-secondary block mb-1">Entry ($)</label>
          <input
            type="number"
            value={entryPx}
            onChange={e => setEntryPx(e.target.value)}
            placeholder="110000"
            min="0"
            step="any"
            className="w-full bg-bg-surface border border-border-default rounded px-2 py-1.5 text-sm text-text-primary focus:outline-none focus:ring-1 focus:ring-accent"
          />
        </div>
        <div className="w-24">
          <label className="text-xs text-text-secondary block mb-1">Leverage</label>
          <input
            type="number"
            value={leverage}
            onChange={e => setLeverage(e.target.value)}
            placeholder="10"
            min="1"
            max="50"
            step="1"
            className="w-full bg-bg-surface border border-border-default rounded px-2 py-1.5 text-sm text-text-primary focus:outline-none focus:ring-1 focus:ring-accent"
          />
        </div>
      </div>

      {error && (
        <p className="text-xs text-danger">{error}</p>
      )}

      <button
        type="submit"
        className="flex items-center gap-1.5 text-xs font-medium text-accent hover:text-accent/80 shadow-glow-sm hover:shadow-glow-md transition-all"
      >
        <PlusCircle size={14} />
        Add Position
      </button>
    </form>
  );
}
