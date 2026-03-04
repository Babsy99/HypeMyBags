import type {
  CalcRequest,
  CalcResponse,
  BtcSnapshot,
  DerivedMetrics,
  AllMidsResponse,
  EvaluateRequest,
  EvaluateResponse,
  ScenariosRequest,
  ScenariosResponse,
  AccountPositionsResponse,
} from '../types/api';

const BASE_URL = (import.meta.env.VITE_API_BASE_URL as string | undefined) ?? '';

export class ApiError extends Error {
  public readonly status: number;
  constructor(message: string, status: number) {
    super(message);
    this.name = 'ApiError';
    this.status = status;
  }
}

async function handleResponse<T>(res: Response): Promise<T> {
  if (!res.ok) {
    let message = `HTTP ${res.status}`;
    try {
      const body = (await res.json()) as { error?: string };
      if (body.error) message = body.error;
    } catch {
      // ignore parse errors
    }
    throw new ApiError(message, res.status);
  }
  return res.json() as Promise<T>;
}

export async function calcTrade(req: CalcRequest): Promise<CalcResponse> {
  const res = await fetch(`${BASE_URL}/api/calc`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(req),
  });
  return handleResponse<CalcResponse>(res);
}

export async function fetchMarket(): Promise<BtcSnapshot> {
  const res = await fetch(`${BASE_URL}/api/market/btc`);
  return handleResponse<BtcSnapshot>(res);
}

export async function checkHealth(): Promise<boolean> {
  try {
    const res = await fetch(`${BASE_URL}/api/health`);
    return res.ok;
  } catch {
    return false;
  }
}

export async function evaluatePosition(req: EvaluateRequest): Promise<EvaluateResponse> {
  const res = await fetch(`${BASE_URL}/api/position/evaluate`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(req),
  });
  return handleResponse<EvaluateResponse>(res);
}

export async function getScenarios(req: ScenariosRequest): Promise<ScenariosResponse> {
  const res = await fetch(`${BASE_URL}/api/position/scenarios`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify(req),
  });
  return handleResponse<ScenariosResponse>(res);
}

export async function fetchDerived(): Promise<DerivedMetrics> {
  const res = await fetch(`${BASE_URL}/api/market/derived`);
  return handleResponse<DerivedMetrics>(res);
}

export async function fetchAllMids(): Promise<AllMidsResponse> {
  const res = await fetch(`${BASE_URL}/api/market/all-mids`);
  return handleResponse<AllMidsResponse>(res);
}

export async function fetchAccountPositions(address: string): Promise<AccountPositionsResponse> {
  const res = await fetch(`${BASE_URL}/api/account/positions`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ address }),
  });
  return handleResponse<AccountPositionsResponse>(res);
}
