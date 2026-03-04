// ── Alerts library ────────────────────────────────────────────────────────────
//
// Client-side alert evaluation, state machine, JSON export, and Discord POST.
// No backend changes. Consumes existing BtcSnapshot signals + portfolio positions.
//
// State machine mirrors the server-side AlertState (Idle → Fired → Cooldown → Idle)
// with per-key phase tracking and a 60-second cooldown window.

import type { BtcSnapshot } from '../types/api';
import type { PortfolioPosition } from './portfolio';
import { liqPxForPosition } from './portfolio';

// ── Constants ────────────────────────────────────────────────────────────────

/** Cooldown duration in milliseconds (matches server DEFAULT_COOLDOWN_SECS = 60). */
const COOLDOWN_MS = 60_000;

/** Maximum alert history entries (ring buffer). */
const MAX_HISTORY = 50;

/** localStorage keys. */
const CONFIG_KEY  = 'hmb_alert_config';
const HISTORY_KEY = 'hmb_alert_history';

// ── Types ────────────────────────────────────────────────────────────────────

export interface AlertConfig {
  /** Alert when liq buffer < this % (default "5.0"). */
  liq_buffer_pct:     string;
  /** Alert when |funding| > this %/hr (default "0.05"). */
  funding_rate_pct:   string;
  /** Alert when spread/mid > this % (default "0.05"). */
  spread_pct:         string;
  /** Alert when |HL-Binance dislocation| > this % (default "0.5"). */
  dislocation_pct:    string;
  /** Discord webhook URL — stored locally only, never sent to our server. */
  discord_webhook_url?: string;
  /** Master enable/disable toggle. */
  enabled:            boolean;
}

export interface FiredAlert {
  id:               string;
  type:             string;
  severity:         'Low' | 'Elevated' | 'High' | 'Critical';
  origin:           'client' | 'server';
  title:            string;
  message:          string;
  data:             Record<string, string | null>;
  fired_at:         string;
  cooldown_until:   string;
  delivery_failed?: boolean;
}

export interface AlertJsonV1 {
  $schema:        string;
  schema_version: string;
  generated_at:   string;
  source_app:     string;
  alerts:         FiredAlert[];
  summary: {
    total:       number;
    by_severity: Record<string, number>;
  };
}

// ── Alert State Machine ──────────────────────────────────────────────────────
//
// Mirrors the server-side AlertPhase enum from state.rs:
//   Idle     + breach → Fire → Fired
//   Fired    + breach → Suppress
//   Fired    + clear  → Cooldown
//   Cooldown + expired + breach → Fire → Fired
//   Cooldown + expired + clear  → Idle
//   Cooldown + not expired      → Suppress

type AlertPhase =
  | { state: 'idle' }
  | { state: 'fired'; at: number }
  | { state: 'cooldown'; at: number };

/** In-memory per-key phase tracking (mirrors server's AlertState). */
const alertPhases = new Map<string, AlertPhase>();

/**
 * Evaluate an alert key against the state machine.
 * Returns 'fire' when the caller should emit the alert.
 */
function evaluatePhase(key: string, breached: boolean): 'fire' | 'suppress' | 'noop' {
  const now = Date.now();
  const phase = alertPhases.get(key) ?? { state: 'idle' as const };

  switch (phase.state) {
    case 'idle':
      if (breached) {
        alertPhases.set(key, { state: 'fired', at: now });
        return 'fire';
      }
      return 'noop';

    case 'fired':
      if (breached) {
        return 'suppress'; // sustained breach — no duplicate
      }
      alertPhases.set(key, { state: 'cooldown', at: now });
      return 'suppress'; // breach cleared → cooldown

    case 'cooldown':
      if (now - phase.at >= COOLDOWN_MS) {
        // Cooldown expired — re-arm.
        if (breached) {
          alertPhases.set(key, { state: 'fired', at: now });
          return 'fire';
        }
        alertPhases.set(key, { state: 'idle' });
        return 'noop';
      }
      return 'suppress'; // still cooling down
  }
}

// ── Config CRUD ─────────────────────────────────────────────────────────────

const DEFAULT_CONFIG: AlertConfig = {
  liq_buffer_pct:   '5.0',
  funding_rate_pct: '0.05',
  spread_pct:       '0.05',
  dislocation_pct:  '0.5',
  enabled:          true,
};

export function loadAlertConfig(): AlertConfig {
  try {
    const raw = localStorage.getItem(CONFIG_KEY);
    if (!raw) return { ...DEFAULT_CONFIG };
    const parsed = JSON.parse(raw) as Partial<AlertConfig>;
    return { ...DEFAULT_CONFIG, ...parsed };
  } catch {
    return { ...DEFAULT_CONFIG };
  }
}

export function saveAlertConfig(config: AlertConfig): void {
  try {
    localStorage.setItem(CONFIG_KEY, JSON.stringify(config));
  } catch { /* noop */ }
}

// ── History CRUD ────────────────────────────────────────────────────────────

export function loadAlertHistory(): FiredAlert[] {
  try {
    const raw = localStorage.getItem(HISTORY_KEY);
    if (!raw) return [];
    return JSON.parse(raw) as FiredAlert[];
  } catch {
    return [];
  }
}

function saveAlertHistory(history: FiredAlert[]): void {
  try {
    localStorage.setItem(HISTORY_KEY, JSON.stringify(history));
  } catch { /* noop */ }
}

function appendAlertHistory(alerts: FiredAlert[]): void {
  const history = loadAlertHistory();
  history.unshift(...alerts);
  // Ring buffer: keep only the most recent MAX_HISTORY entries.
  saveAlertHistory(history.slice(0, MAX_HISTORY));
}

// ── Evaluate Alerts ─────────────────────────────────────────────────────────

export interface AlertEvalInput {
  btcSnapshot:  BtcSnapshot | null;
  positions?:   PortfolioPosition[];
  allMids?:     Record<string, string> | null;
}

/**
 * Run all alert checks against the current market data and positions.
 * Returns newly fired alerts (empty array if nothing fired or alerts disabled).
 *
 * Side effects:
 * - Updates in-memory alert phase state machine.
 * - Appends fired alerts to localStorage history.
 * - POSTs to Discord webhook if configured (async, non-blocking).
 */
export function evaluateAlerts(input: AlertEvalInput): FiredAlert[] {
  const config = loadAlertConfig();
  if (!config.enabled) return [];
  if (!input.btcSnapshot) return [];

  const snap = input.btcSnapshot;
  const fired: FiredAlert[] = [];
  const now = new Date().toISOString();
  const cooldownUntil = new Date(Date.now() + COOLDOWN_MS).toISOString();

  // ── 1. Funding rate ────────────────────────────────────────────────────
  // BtcSnapshot.funding_rate is a fraction (e.g. 0.0000125 = 0.00125%/hr).
  // Config.funding_rate_pct is a percentage string (e.g. "0.05" = 0.05%/hr).
  // Breach when: |fraction| > threshold_pct / 100.
  {
    const fundingFrac = Math.abs(parseFloat(snap.funding_rate));
    const thresholdFrac = parseFloat(config.funding_rate_pct) / 100;
    const breached = !isNaN(fundingFrac) && !isNaN(thresholdFrac) && fundingFrac > thresholdFrac;

    if (evaluatePhase('funding_rate', breached) === 'fire') {
      const fundingPctHr = fundingFrac * 100;
      const severity: FiredAlert['severity'] =
        fundingPctHr > parseFloat(config.funding_rate_pct) * 2 ? 'High' : 'Elevated';
      fired.push({
        id:             `alert_${Date.now()}_funding`,
        type:           'funding_rate',
        severity,
        origin:         'client',
        title:          'High Funding Rate',
        message:        `BTC funding ${fundingPctHr.toFixed(4)}%/hr exceeds threshold ${config.funding_rate_pct}%/hr`,
        data: {
          metric_name:  'funding_rate_hourly_pct',
          metric_value: fundingPctHr.toFixed(6),
          threshold:    config.funding_rate_pct,
          coin:         'BTC',
          position_id:  null,
        },
        fired_at:       now,
        cooldown_until: cooldownUntil,
      });
    }
  }

  // ── 2. Spread ──────────────────────────────────────────────────────────
  // BtcSnapshot.spread is USDC (bid-ask spread).
  // Spread % = (spread / mid) × 100.
  // Breach when: spreadPct > threshold_pct.
  {
    const mid = parseFloat(snap.mark_px);
    const spreadUsd = parseFloat(snap.spread);
    const spreadPct = mid > 0 ? (spreadUsd / mid) * 100 : 0;
    const thresholdPct = parseFloat(config.spread_pct);
    const breached = !isNaN(spreadPct) && !isNaN(thresholdPct) && spreadPct > thresholdPct;

    if (evaluatePhase('spread', breached) === 'fire') {
      const severity: FiredAlert['severity'] =
        spreadPct > thresholdPct * 2 ? 'High' : 'Elevated';
      fired.push({
        id:             `alert_${Date.now()}_spread`,
        type:           'spread',
        severity,
        origin:         'client',
        title:          'Wide Spread',
        message:        `BTC spread ${spreadPct.toFixed(4)}% exceeds threshold ${config.spread_pct}%`,
        data: {
          metric_name:  'spread_pct',
          metric_value: spreadPct.toFixed(6),
          threshold:    config.spread_pct,
          coin:         'BTC',
          position_id:  null,
        },
        fired_at:       now,
        cooldown_until: cooldownUntil,
      });
    }
  }

  // ── 3. Dislocation ─────────────────────────────────────────────────────
  // BtcSnapshot.hl_binance_dislocation_pct is already a percentage string.
  // Breach when: |dislocationPct| > threshold_pct.
  {
    const dislocationPct = Math.abs(parseFloat(snap.hl_binance_dislocation_pct));
    const thresholdPct = parseFloat(config.dislocation_pct);
    const breached = !isNaN(dislocationPct) && !isNaN(thresholdPct) && dislocationPct > thresholdPct;

    if (evaluatePhase('dislocation', breached) === 'fire') {
      const severity: FiredAlert['severity'] =
        dislocationPct > thresholdPct * 2 ? 'High' : 'Elevated';
      fired.push({
        id:             `alert_${Date.now()}_dislocation`,
        type:           'dislocation',
        severity,
        origin:         'client',
        title:          'Market Dislocation',
        message:        `HL-Binance dislocation ${dislocationPct.toFixed(3)}% exceeds threshold ${config.dislocation_pct}%`,
        data: {
          metric_name:  'hl_binance_dislocation_pct',
          metric_value: dislocationPct.toFixed(6),
          threshold:    config.dislocation_pct,
          coin:         'BTC',
          position_id:  null,
        },
        fired_at:       now,
        cooldown_until: cooldownUntil,
      });
    }
  }

  // ── 4. Liq buffer (per-position) ───────────────────────────────────────
  // For each portfolio position, check if the liquidation buffer is dangerously low.
  // BTC positions use btcSnapshot mark; non-BTC use allMids.
  // Skip positions where no mark is available (don't stale-price).
  if (input.positions && input.positions.length > 0) {
    const liqBufferThreshold = parseFloat(config.liq_buffer_pct);

    for (const pos of input.positions) {
      let markPx: number | null = null;

      if (pos.coin === 'BTC') {
        markPx = parseFloat(snap.mark_px);
      } else if (input.allMids?.[pos.coin]) {
        markPx = parseFloat(input.allMids[pos.coin]);
      }

      // Skip if no mark available — don't evaluate with stale data.
      if (markPx === null || isNaN(markPx) || markPx <= 0) continue;

      const liqPx = liqPxForPosition(pos);
      const bufferPct = pos.direction === 'LONG'
        ? ((markPx - liqPx) / markPx) * 100
        : ((liqPx - markPx) / markPx) * 100;

      const breached = !isNaN(bufferPct) && bufferPct < liqBufferThreshold;
      const key = `liq_buffer_${pos.id}`;

      if (evaluatePhase(key, breached) === 'fire') {
        const severity: FiredAlert['severity'] =
          bufferPct < 3 ? 'Critical' : bufferPct < 5 ? 'High' : 'Elevated';
        fired.push({
          id:             `alert_${Date.now()}_liqbuf_${pos.id}`,
          type:           'liq_buffer',
          severity,
          origin:         'client',
          title:          `Liq Buffer Low \u2014 ${pos.coin}`,
          message:        `${pos.coin} ${pos.direction} liq buffer ${bufferPct.toFixed(1)}% below threshold ${config.liq_buffer_pct}%`,
          data: {
            metric_name:  'liquidation_buffer_pct',
            metric_value: bufferPct.toFixed(4),
            threshold:    config.liq_buffer_pct,
            coin:         pos.coin,
            position_id:  pos.id,
          },
          fired_at:       now,
          cooldown_until: cooldownUntil,
        });
      }
    }
  }

  // ── Persist + deliver ──────────────────────────────────────────────────
  if (fired.length > 0) {
    appendAlertHistory(fired);

    // Discord POST — browser-side only, URL never sent to our server.
    if (config.discord_webhook_url && config.discord_webhook_url.startsWith('https://')) {
      for (const alert of fired) {
        void sendDiscordAlert(config.discord_webhook_url, alert);
      }
    }
  }

  return fired;
}

// ── Discord POST ────────────────────────────────────────────────────────────

/**
 * POST alert to Discord webhook. Maximum 1 retry on failure (2 attempts total).
 * URL is never sent to our server — directly from browser.
 *
 * Retry policy: POST attempt + 1 re-attempt only.
 * On failure: marks delivery_failed = true in alert history.
 */
async function sendDiscordAlert(webhookUrl: string, alert: FiredAlert): Promise<void> {
  const content = `**[${alert.severity}] ${alert.title}**\n${alert.message}`;
  const body = JSON.stringify({ content });

  for (let attempt = 0; attempt < 2; attempt++) {
    try {
      const res = await fetch(webhookUrl, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body,
      });
      if (res.ok) return; // success
    } catch {
      // Network error — retry once
    }
  }

  // Both attempts failed — mark delivery_failed in history.
  markDeliveryFailed(alert.id);
}

function markDeliveryFailed(alertId: string): void {
  const history = loadAlertHistory();
  const entry = history.find(a => a.id === alertId);
  if (entry) {
    entry.delivery_failed = true;
    saveAlertHistory(history);
  }
}

// ── JSON Export ──────────────────────────────────────────────────────────────

/**
 * Build the Alert JSON v1 schema from alert history.
 */
export function buildAlertJson(alerts?: FiredAlert[]): AlertJsonV1 {
  const entries = alerts ?? loadAlertHistory();
  const bySeverity: Record<string, number> = { Critical: 0, High: 0, Elevated: 0, Low: 0 };
  for (const a of entries) {
    bySeverity[a.severity] = (bySeverity[a.severity] ?? 0) + 1;
  }

  return {
    $schema:        'https://hypemybags.app/schemas/alert/v1.json',
    schema_version: '1',
    generated_at:   new Date().toISOString(),
    source_app:     'HypeMyBags',
    alerts:         entries,
    summary: {
      total: entries.length,
      by_severity: bySeverity,
    },
  };
}

/**
 * Copy alert JSON to clipboard (Option A — zero server involvement).
 */
export async function copyAlertJson(): Promise<void> {
  const json = JSON.stringify(buildAlertJson(), null, 2);
  await navigator.clipboard.writeText(json);
}

/**
 * Download alert JSON as a .json file (Option B — browser download).
 */
export function downloadAlertJson(): void {
  const json = JSON.stringify(buildAlertJson(), null, 2);
  const blob = new Blob([json], { type: 'application/json' });
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = `hypemybags-alerts-${new Date().toISOString().slice(0, 10)}.json`;
  document.body.appendChild(a);
  a.click();
  document.body.removeChild(a);
  URL.revokeObjectURL(url);
}

/**
 * Clear all in-memory alert phases (reset state machine).
 */
export function resetAlertPhases(): void {
  alertPhases.clear();
}
