import type { CalcRequest, CalcResponse, SavedPlan } from '../types/api';

const STORAGE_KEY = 'hmb_saved_plans';

export function loadPlans(): SavedPlan[] {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return [];
    return JSON.parse(raw) as SavedPlan[];
  } catch {
    return [];
  }
}

export function savePlan(req: CalcRequest, res: CalcResponse): SavedPlan {
  const plan: SavedPlan = {
    id: `${Date.now()}-${Math.random().toString(36).slice(2, 7)}`,
    savedAt: new Date().toISOString(),
    request: req,
    response: res,
  };
  const plans = loadPlans();
  plans.unshift(plan);
  localStorage.setItem(STORAGE_KEY, JSON.stringify(plans));
  return plan;
}

export function deletePlan(id: string): void {
  const plans = loadPlans().filter((p) => p.id !== id);
  localStorage.setItem(STORAGE_KEY, JSON.stringify(plans));
}

export function exportCsv(plans: SavedPlan[]): void {
  const headers = [
    'savedAt',
    'direction',
    'entry_px',
    'stop_px',
    'equity_usdc',
    'risk_budget_usdc',
    'leverage',
    'units',
    'notional_usdc',
    'margin_required_est',
    'stop_distance',
    'tp_1r',
    'tp_2r',
    'tp_3r',
    'breakeven_price',
    'liquidation_price_est',
    'liquidation_buffer_pct',
  ];

  const rows = plans.map((p) => [
    p.savedAt,
    p.request.direction,
    p.request.entry_px,
    p.request.stop_px,
    p.request.equity_usdc,
    p.request.risk_budget_usdc,
    p.request.leverage,
    p.response.units,
    p.response.notional_usdc,
    p.response.margin_required_est,
    p.response.stop_distance,
    p.response.tp_1r,
    p.response.tp_2r,
    p.response.tp_3r,
    p.response.breakeven_price,
    p.response.liquidation_price_est,
    p.response.liquidation_buffer_pct,
  ]);

  const csv = [headers, ...rows]
    .map((row) => row.map((cell) => `"${String(cell).replace(/"/g, '""')}"`).join(','))
    .join('\n');

  const blob = new Blob([csv], { type: 'text/csv;charset=utf-8;' });
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = `hypemybags-plans-${new Date().toISOString().slice(0, 10)}.csv`;
  document.body.appendChild(a);
  a.click();
  document.body.removeChild(a);
  URL.revokeObjectURL(url);
}
