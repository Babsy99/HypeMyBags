import { useState } from 'react';
import { Bell, Copy, Download, Check, AlertTriangle } from 'lucide-react';
import {
  loadAlertConfig,
  saveAlertConfig,
  loadAlertHistory,
  copyAlertJson,
  downloadAlertJson,
} from '../lib/alerts';
import type { AlertConfig, FiredAlert } from '../lib/alerts';

export function AlertsConfigPanel() {
  const [config, setConfig] = useState<AlertConfig>(loadAlertConfig);
  const [copied, setCopied] = useState(false);
  const [showHistory, setShowHistory] = useState(false);
  const history = loadAlertHistory();

  function update(patch: Partial<AlertConfig>) {
    const updated = { ...config, ...patch };
    setConfig(updated);
    saveAlertConfig(updated);
  }

  async function handleCopy() {
    await copyAlertJson();
    setCopied(true);
    setTimeout(() => setCopied(false), 2000);
  }

  return (
    <div className="bg-bg-card rounded-xl p-3 border border-border-default space-y-3">
      {/* Header + enable toggle */}
      <div className="flex items-center justify-between">
        <h3 className="text-xs font-semibold text-text-secondary uppercase tracking-wider flex items-center gap-1.5">
          <Bell size={12} />
          Alert Configuration
        </h3>
        <label className="flex items-center gap-1.5 cursor-pointer">
          <span className="text-[10px] text-text-secondary">
            {config.enabled ? 'Active' : 'Paused'}
          </span>
          <input
            type="checkbox"
            checked={config.enabled}
            onChange={e => update({ enabled: e.target.checked })}
            className="w-3.5 h-3.5 accent-accent cursor-pointer"
          />
        </label>
      </div>

      {/* Threshold inputs — 2×2 grid */}
      <div className="grid grid-cols-2 gap-2">
        <ThresholdInput
          label="Liq Buffer <"
          suffix="%"
          value={config.liq_buffer_pct}
          onChange={v => update({ liq_buffer_pct: v })}
          placeholder="5.0"
        />
        <ThresholdInput
          label="Funding >"
          suffix="%/hr"
          value={config.funding_rate_pct}
          onChange={v => update({ funding_rate_pct: v })}
          placeholder="0.05"
        />
        <ThresholdInput
          label="Spread >"
          suffix="%"
          value={config.spread_pct}
          onChange={v => update({ spread_pct: v })}
          placeholder="0.05"
        />
        <ThresholdInput
          label="Dislocation >"
          suffix="%"
          value={config.dislocation_pct}
          onChange={v => update({ dislocation_pct: v })}
          placeholder="0.5"
        />
      </div>

      {/* Discord webhook URL */}
      <div className="space-y-1 pt-1 border-t border-border-default">
        <label className="text-[10px] text-text-secondary">Discord Webhook URL</label>
        <input
          type="url"
          value={config.discord_webhook_url ?? ''}
          onChange={e => update({ discord_webhook_url: e.target.value })}
          placeholder="https://discord.com/api/webhooks/..."
          className="w-full bg-bg-surface border border-border-default rounded px-2 py-1 text-xs text-text-primary font-mono focus:outline-none focus:ring-1 focus:ring-accent"
        />
        <p className="text-[10px] text-text-secondary/50 italic">
          Stored locally only. Anyone with this URL can post to your channel.
        </p>
      </div>

      {/* Export buttons */}
      <div className="flex items-center gap-2 pt-1 border-t border-border-default">
        <button
          type="button"
          onClick={() => void handleCopy()}
          className="flex items-center gap-1 text-xs text-accent hover:text-accent/80 transition-colors"
        >
          {copied ? <Check size={11} /> : <Copy size={11} />}
          {copied ? 'Copied' : 'Copy JSON'}
        </button>
        <button
          type="button"
          onClick={downloadAlertJson}
          className="flex items-center gap-1 text-xs text-accent hover:text-accent/80 transition-colors"
        >
          <Download size={11} />
          Export
        </button>
        <div className="flex-1" />
        <button
          type="button"
          onClick={() => setShowHistory(!showHistory)}
          className="text-[10px] text-text-secondary hover:text-text-primary transition-colors"
        >
          History ({history.length})
        </button>
      </div>

      {/* Alert history (collapsible) */}
      {showHistory && history.length > 0 && (
        <div className="space-y-1 max-h-40 overflow-y-auto">
          {history.slice(0, 10).map(alert => (
            <AlertHistoryRow key={alert.id} alert={alert} />
          ))}
          {history.length > 10 && (
            <p className="text-[10px] text-text-secondary/50 italic">
              + {history.length - 10} more (export JSON to see all)
            </p>
          )}
        </div>
      )}
      {showHistory && history.length === 0 && (
        <p className="text-[10px] text-text-secondary italic">No alerts fired yet.</p>
      )}

      <p className="text-[10px] text-text-secondary/50 italic leading-relaxed">
        Client-side evaluation — tab must be open. Checks run on each market poll (~30s).
      </p>
    </div>
  );
}

// ── Sub-components ──────────────────────────────────────────────────────────

function ThresholdInput({
  label,
  suffix,
  value,
  onChange,
  placeholder,
}: {
  label: string;
  suffix: string;
  value: string;
  onChange: (v: string) => void;
  placeholder: string;
}) {
  return (
    <div className="flex items-center gap-1">
      <span className="text-[10px] text-text-secondary whitespace-nowrap w-20">{label}</span>
      <input
        type="text"
        value={value}
        onChange={e => onChange(e.target.value)}
        placeholder={placeholder}
        className="flex-1 min-w-0 bg-bg-surface border border-border-default rounded px-1.5 py-0.5 text-xs text-text-primary font-mono focus:outline-none focus:ring-1 focus:ring-accent"
      />
      <span className="text-[10px] text-text-secondary/60 whitespace-nowrap">{suffix}</span>
    </div>
  );
}

function AlertHistoryRow({ alert }: { alert: FiredAlert }) {
  const severityCls: Record<string, string> = {
    Critical: 'text-danger',
    High:     'text-danger/80',
    Elevated: 'text-warning',
    Low:      'text-success',
  };

  const time = new Date(alert.fired_at).toLocaleTimeString();

  return (
    <div className="flex items-start gap-2 text-[10px] py-0.5">
      <span className={`font-medium whitespace-nowrap ${severityCls[alert.severity] ?? 'text-text-secondary'}`}>
        {alert.severity}
      </span>
      <span className="text-text-primary truncate flex-1">{alert.title}</span>
      <span className="text-text-secondary/50 whitespace-nowrap">{time}</span>
      {alert.delivery_failed && (
        <span className="text-danger/60" title="Discord delivery failed">
          <AlertTriangle size={9} />
        </span>
      )}
    </div>
  );
}
