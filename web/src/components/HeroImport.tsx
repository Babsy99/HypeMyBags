import { useState, useEffect } from 'react';
import { Download, ArrowRight, X } from 'lucide-react';
import { Logo } from './Logo';
import { fetchAccountPositions } from '../lib/api';
import { savePositions, saveEquity, saveAddress, loadAddress } from '../lib/portfolio';

interface HeroImportProps {
  onImportSuccess: () => void;
}

const ADDRESS_RE = /^0x[0-9a-fA-F]{40}$/;
const COOLDOWN_MS = 5000;

export function HeroImport({ onImportSuccess }: HeroImportProps) {
  const [address, setAddress]   = useState('');
  const [loading, setLoading]   = useState(false);
  const [error, setError]       = useState<string | null>(null);
  const [cooldown, setCooldown] = useState(0);
  const [savedAddr, setSavedAddr] = useState<string | null>(loadAddress());

  // Read address from URL query string on mount
  useEffect(() => {
    const params = new URLSearchParams(window.location.search);
    const urlAddr = params.get('addr');
    if (urlAddr && ADDRESS_RE.test(urlAddr) && !savedAddr) {
      setAddress(urlAddr);
      // Auto-import from URL
      void handleImport(urlAddr);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // Cooldown timer
  useEffect(() => {
    if (cooldown <= 0) return;
    const timer = setInterval(() => setCooldown(c => Math.max(0, c - 1000)), 1000);
    return () => clearInterval(timer);
  }, [cooldown]);

  async function handleImport(addr?: string) {
    const importAddr = addr ?? address.trim();
    if (!ADDRESS_RE.test(importAddr)) {
      setError('Invalid address — must be 0x followed by 40 hex characters');
      return;
    }

    setLoading(true);
    setError(null);

    try {
      const result = await fetchAccountPositions(importAddr);

      // Map DTO to positions
      const positions = result.positions.map((p: any, i: number) => ({
        id: `hl-${Date.now()}-${i}`,
        coin: p.coin,
        size: Math.abs(parseFloat(p.size)),
        entryPx: parseFloat(p.entry_px),
        leverage: parseFloat(p.leverage),
        direction: parseFloat(p.size) >= 0 ? 'LONG' as const : 'SHORT' as const,
        addedAt: new Date().toISOString(),
        marginType: p.margin_type,
        hlLiquidationPx: p.liquidation_px ? parseFloat(p.liquidation_px) : null,
        hlMarginUsed: p.margin_used ? parseFloat(p.margin_used) : undefined,
        hlUnrealizedPnl: p.unrealized_pnl ? parseFloat(p.unrealized_pnl) : undefined,
        imported: true,
      }));

      savePositions(positions);
      if (result.account_value) {
        saveEquity(parseFloat(result.account_value));
      }
      saveAddress(importAddr);
      setSavedAddr(importAddr);

      // Update URL query string
      const url = new URL(window.location.href);
      url.searchParams.set('addr', importAddr);
      window.history.replaceState({}, '', url.toString());

      setCooldown(COOLDOWN_MS);
      onImportSuccess();
    } catch (err) {
      setError(err instanceof Error ? err.message : 'Import failed');
    } finally {
      setLoading(false);
    }
  }

  function handleDisconnect() {
    saveAddress(null);
    setSavedAddr(null);
    setAddress('');
    // Clear URL param
    const url = new URL(window.location.href);
    url.searchParams.delete('addr');
    window.history.replaceState({}, '', url.toString());
  }

  // Collapsed state: address already saved
  if (savedAddr) {
    return (
      <div className="bg-bg-card rounded-xl border border-border-default p-3 mb-4 flex items-center justify-between">
        <div className="flex items-center gap-2 min-w-0">
          <div className="w-2 h-2 rounded-full bg-success shrink-0" />
          <span className="text-xs text-text-secondary truncate">
            <span className="text-text-primary font-mono">{savedAddr.slice(0, 6)}...{savedAddr.slice(-4)}</span>
          </span>
        </div>
        <div className="flex items-center gap-2 shrink-0">
          <button
            type="button"
            onClick={() => void handleImport(savedAddr)}
            disabled={loading || cooldown > 0}
            className="text-[10px] text-accent hover:text-accent/80 transition-colors disabled:opacity-40"
          >
            {loading ? 'Syncing...' : cooldown > 0 ? `${Math.ceil(cooldown / 1000)}s` : 'Refresh'}
          </button>
          <button
            type="button"
            onClick={handleDisconnect}
            className="text-text-secondary/40 hover:text-text-secondary transition-colors"
          >
            <X size={14} />
          </button>
        </div>
      </div>
    );
  }

  // Expanded hero state: no address saved
  return (
    <div className="relative rounded-xl p-px mb-4 bg-gradient-to-r from-accent/30 via-accent/10 to-accent/30">
      <div className="bg-bg-card rounded-xl p-4 space-y-3">
        {/* Header */}
        <div className="flex items-center gap-2">
          <Logo size={20} />
          <span className="text-sm font-bold">
            <span className="text-accent">Read-only risk console</span>
            <span className="text-text-secondary font-normal"> for any HL account</span>
          </span>
        </div>

        <p className="text-xs text-text-secondary">
          No wallet connect. Just analytics. Paste any Hyperliquid address to instantly see positions, risk, and liquidation clusters.
        </p>

        {/* Address input */}
        <div className="flex gap-2">
          <input
            type="text"
            value={address}
            onChange={(e) => { setAddress(e.target.value); setError(null); }}
            placeholder="0x..."
            className="flex-1 bg-bg-surface border border-border-default rounded-lg px-3 py-2 text-sm text-text-primary font-mono placeholder-text-secondary/40 focus:outline-none focus:border-accent focus:ring-1 focus:ring-accent/20"
          />
          <button
            type="button"
            onClick={() => void handleImport()}
            disabled={loading || !address.trim() || cooldown > 0}
            className="flex items-center gap-1.5 bg-accent text-bg-base font-semibold px-4 py-2 rounded-lg text-sm shadow-glow-sm hover:shadow-glow-md disabled:opacity-50 transition-all"
          >
            {loading ? (
              <Download size={14} className="animate-pulse" />
            ) : (
              <ArrowRight size={14} />
            )}
            {loading ? 'Importing...' : cooldown > 0 ? `${Math.ceil(cooldown / 1000)}s` : 'Go'}
          </button>
        </div>

        {error && (
          <p className="text-xs text-danger">{error}</p>
        )}
      </div>
    </div>
  );
}
