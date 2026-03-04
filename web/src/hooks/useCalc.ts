import { useState, useCallback } from 'react';
import { calcTrade } from '../lib/api';
import type { CalcRequest, CalcResponse } from '../types/api';

type CalcState = 'idle' | 'loading' | 'success' | 'error';

interface UseCalcReturn {
  state: CalcState;
  result: CalcResponse | null;
  error: string | null;
  calculate: (req: CalcRequest) => Promise<void>;
  reset: () => void;
}

export function useCalc(): UseCalcReturn {
  const [state, setState] = useState<CalcState>('idle');
  const [result, setResult] = useState<CalcResponse | null>(null);
  const [error, setError] = useState<string | null>(null);

  const calculate = useCallback(async (req: CalcRequest): Promise<void> => {
    setState('loading');
    setError(null);
    try {
      const res = await calcTrade(req);
      setResult(res);
      setState('success');
    } catch (err) {
      const message = err instanceof Error ? err.message : 'Unknown error occurred';
      setError(message);
      setState('error');
    }
  }, []);

  const reset = useCallback(() => {
    setState('idle');
    setResult(null);
    setError(null);
  }, []);

  return { state, result, error, calculate, reset };
}
