// ── Behavioral telemetry ──────────────────────────────────────────────────────
//
// Lightweight localStorage counter for pre-monetisation signal collection.
// Zero dependencies. No network calls. No console output.

const STORE_KEY = 'hmb_metrics';

type EventName =
  | 'session_start'
  | 'calculate_clicked'
  | 'shock_changed'
  | 'upgrade_clicked';

interface MetricsStore {
  [key: string]: number;
}

function getStore(): MetricsStore {
  try {
    const raw = localStorage.getItem(STORE_KEY);
    return raw ? (JSON.parse(raw) as MetricsStore) : {};
  } catch {
    return {};
  }
}

function saveStore(store: MetricsStore): void {
  try {
    localStorage.setItem(STORE_KEY, JSON.stringify(store));
  } catch {
    // Storage full or unavailable — silently drop.
  }
}

/** Increment a named event counter. */
export function track(event: EventName): void {
  const store = getStore();
  store[event] = (store[event] ?? 0) + 1;
  saveStore(store);
}

/** Return all accumulated metrics (for dev inspection). */
export function getMetrics(): MetricsStore {
  return getStore();
}
