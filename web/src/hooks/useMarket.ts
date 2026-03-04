import { useState, useEffect, useCallback, useRef } from 'react';
import { fetchMarket } from '../lib/api';
import type { BtcSnapshot } from '../types/api';

interface UseMarketReturn {
  data: BtcSnapshot | null;
  loading: boolean;
  error: string | null;
  lastUpdatedSecs: number;
  refetch: () => void;
}

const POLL_INTERVAL = 30_000;

export function useMarket(): UseMarketReturn {
  const [data, setData] = useState<BtcSnapshot | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [lastFetchedAt, setLastFetchedAt] = useState<number | null>(null);
  const [lastUpdatedSecs, setLastUpdatedSecs] = useState(0);
  const abortRef = useRef<AbortController | null>(null);

  const fetch_ = useCallback(async () => {
    if (abortRef.current) abortRef.current.abort();
    abortRef.current = new AbortController();
    setLoading(true);
    setError(null);
    try {
      const snapshot = await fetchMarket();
      setData(snapshot);
      setLastFetchedAt(Date.now());
      setLastUpdatedSecs(0);
    } catch (err) {
      if (err instanceof Error && err.name === 'AbortError') return;
      const message = err instanceof Error ? err.message : 'Failed to fetch market data';
      setError(message);
    } finally {
      setLoading(false);
    }
  }, []);

  // Fetch on mount and every 30 seconds
  useEffect(() => {
    void fetch_();
    const pollId = setInterval(() => { void fetch_(); }, POLL_INTERVAL);
    return () => {
      clearInterval(pollId);
      abortRef.current?.abort();
    };
  }, [fetch_]);

  // Increment seconds counter every second
  useEffect(() => {
    const id = setInterval(() => {
      if (lastFetchedAt !== null) {
        setLastUpdatedSecs(Math.floor((Date.now() - lastFetchedAt) / 1000));
      }
    }, 1000);
    return () => clearInterval(id);
  }, [lastFetchedAt]);

  return { data, loading, error, lastUpdatedSecs, refetch: fetch_ };
}
