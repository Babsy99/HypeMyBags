export interface CalcRequest {
  equity_usdc: string;
  risk_budget_usdc: string;
  entry_px: string;
  stop_px: string;
  direction: 'LONG' | 'SHORT';
  fee_bps: string;
  slippage_bps: string;
  leverage: number;
  sz_decimals: number;
}

export interface CalcResponse {
  units: string;
  notional_usdc: string;
  margin_required_est: string;
  stop_distance: string;
  tp_1r: string;
  tp_2r: string;
  tp_3r: string;
  breakeven_price: string;
  liquidation_price_est: string;
  liquidation_buffer_pct: string;
  warnings: string[];
  assumptions: string[];
}

export interface BtcSnapshot {
  mark_px: string;
  oracle_px: string;
  funding_rate: string;
  best_bid: string;
  best_ask: string;
  spread: string;
  binance_spot_px: string;
  hl_binance_dislocation_pct: string;
  fetched_at: string;
}

export interface SavedPlan {
  id: string;
  savedAt: string;
  request: CalcRequest;
  response: CalcResponse;
}

// ── /api/position/evaluate ────────────────────────────────────────────────────

export interface EvaluateRequest {
  entry_price: string;
  size: string;
  leverage: number;
  stop_price?: string;
  mark_price?: string;
}

export interface EvaluateResponse {
  position: {
    unrealized_pnl: string;
    pnl_percent: string;
    liquidation_price: string;
    liquidation_distance_abs: string;
    liquidation_distance_pct: string;
    risk_to_capital: string | null;
  };
  risk: {
    liquidation_risk: string;
    volatility_risk: string;
    spread_risk: string;
    overall_risk: string;
  };
  narrative_summary: string;
  narrative_action: string | null;
}

// ── /api/position/scenarios ───────────────────────────────────────────────────

export interface ScenarioRow {
  shock_bps: number;
  mark_px: string;
  risk_level: string;
  flags: {
    liquidation_risk: string;
    volatility_risk: string;
    spread_risk: string;
  };
  narrative_summary: string;
  narrative_action: string | null;
  /** Total PnL from entry at this shocked mark (signed USDC string). Null in degenerate cases. */
  shock_pnl: string | null;
  /** Estimated margin remaining after shock, clamped [0, margin_initial] (USDC string). Null in degenerate cases. */
  margin_remaining_est: string | null;
}

export interface ScenariosRequest {
  position: {
    entry_price: string;
    size: string;
    leverage: number;
    stop_price?: string;
    direction: 'LONG' | 'SHORT';
  };
  base_mark_px: string;
  shock_steps_bps: number[];
  regime?: {
    volatility_regime?: string;
    spread_regime?: string;
  };
}

export interface ScenariosResponse {
  base_mark_px: string;
  rows: ScenarioRow[];
}

// ── /api/market/all-mids ─────────────────────────────────────────────────────

export interface AllMidsResponse {
  /** Coin → mid-price string, e.g. { "BTC": "110000.0", "ETH": "3400.5" } */
  mids: Record<string, string>;
  /** Age of the data in milliseconds (from server's last WS update). */
  age_ms: number;
}

// ── /api/market/derived ───────────────────────────────────────────────────────

export interface DerivedMetrics {
  mid_price: string;
  spread_bps: string;
  spread_regime: 'Tight' | 'Normal' | 'Wide';
  short_term_volatility_bps: string;
  volatility_regime: 'Low' | 'Normal' | 'High';
  micro_trend: 'Up' | 'Down' | 'Flat';
  age_ms: number;
}

// ── /api/account/positions ──────────────────────────────────────────────────

export interface PositionDto {
  coin: string;
  size: string;
  entry_px: string;
  leverage: number;
  direction: 'LONG' | 'SHORT';
  margin_type: 'isolated' | 'cross';
  liquidation_px: string | null;
  margin_used: string;
  unrealized_pnl: string;
  position_value: string;
}

export interface AccountPositionsResponse {
  account_value: string;
  positions: PositionDto[];
}
