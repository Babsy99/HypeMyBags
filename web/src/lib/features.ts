// ── Feature flags ─────────────────────────────────────────────────────────────
//
// Simple localStorage-based flag for Pro-tier feature gating.
// UI-only gating layer — no backend verification required.

const PRO_KEY = 'pro_mode';

/** Returns true when Pro mode is active. Defaults to true (auto-enabled). */
export function isPro(): boolean {
  try {
    const val = localStorage.getItem(PRO_KEY);
    // Default to Pro when no explicit preference is stored
    return val !== 'false';
  } catch {
    return true;
  }
}

/** Enable Pro mode. */
export function enablePro(): void {
  try { localStorage.setItem(PRO_KEY, 'true'); } catch { /* noop */ }
}

/** Disable Pro mode. */
export function disablePro(): void {
  try { localStorage.removeItem(PRO_KEY); } catch { /* noop */ }
}

/** Toggle Pro mode; returns the new state. */
export function togglePro(): boolean {
  const next = !isPro();
  if (next) enablePro(); else disablePro();
  return next;
}

// ── Shock-step helper ────────────────────────────────────────────────────────

/** Default Free-tier shock steps (bps). */
const FREE_SHOCKS: number[] = [-500, -200, -100];

/**
 * Generate shock steps (in bps) based on tier and max shock percentage.
 *
 * Free  → fixed [-500, -200, -100]
 * Pro   → 4-step grid scaled to `maxPct` (1–20 %)
 */
export function getShockSteps(pro: boolean, maxPct: number = 5): number[] {
  if (!pro) return FREE_SHOCKS;
  const max = maxPct * 100;
  return [-max, -Math.round(max * 0.6), -Math.round(max * 0.3), -100]
    .filter((v, i, a) => v < 0 && a.indexOf(v) === i)
    .sort((a, b) => a - b);
}
