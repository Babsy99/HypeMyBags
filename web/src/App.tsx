import { useState, useEffect } from 'react';
import { Calculator, TrendingUp, BookMarked, BarChart2, AlertTriangle, X } from 'lucide-react';
import { PlannerScreen }    from './screens/PlannerScreen';
import { MarketScreen }     from './screens/MarketScreen';
import { SavedPlansScreen } from './screens/SavedPlansScreen';
import { PortfolioScreen }  from './screens/PortfolioScreen';
import { UpgradeModal }     from './components/UpgradeModal';
import { Header }           from './components/Header';
import { track, getMetrics } from './lib/telemetry';
import { isPro } from './lib/features';
import { useMarket } from './hooks/useMarket';
import { evaluateAlerts } from './lib/alerts';
import type { FiredAlert } from './lib/alerts';
import { loadPositions } from './lib/portfolio';
import { fetchAllMids } from './lib/api';

type Tab = 'planner' | 'market' | 'portfolio' | 'saved';

export interface PlannerPrefill {
  entry_px:   string;
  leverage?:  string;
  direction?: 'LONG' | 'SHORT';
  size?:      string;
}

export function App() {
  const [activeTab, setActiveTab]               = useState<Tab>('planner');
  const [plannerPrefill, setPlannerPrefill]     = useState<PlannerPrefill | null>(null);
  const [savedRefreshKey, setSavedRefreshKey] = useState(0);
  const [pro, setPro]                       = useState(isPro());
  const [showUpgrade, setShowUpgrade]       = useState(false);
  const [bannerAlert, setBannerAlert]      = useState<FiredAlert | null>(null);

  // Alert evaluation: poll BTC market data for alert checks.
  const { data: alertBtcData } = useMarket();

  // Run alert evaluation whenever market data refreshes (every ~30s).
  useEffect(() => {
    if (!alertBtcData || !pro) return;

    async function runAlerts() {
      const positions = loadPositions();
      let allMids: Record<string, string> | null = null;

      // Fetch allMids only if there are non-BTC positions (for liq_buffer checks).
      if (positions.some(p => p.coin !== 'BTC')) {
        try {
          const res = await fetchAllMids();
          allMids = res.mids;
        } catch { /* allMids unavailable — skip non-BTC liq buffer checks */ }
      }

      const fired = evaluateAlerts({
        btcSnapshot: alertBtcData,
        positions,
        allMids,
      });

      if (fired.length > 0) {
        setBannerAlert(fired[0]); // max 1 visible at a time
      }
    }

    void runAlerts();
  }, [alertBtcData, pro]);

  // Auto-dismiss alert banner after 10 seconds.
  useEffect(() => {
    if (!bannerAlert) return;
    const timer = setTimeout(() => setBannerAlert(null), 10_000);
    return () => clearTimeout(timer);
  }, [bannerAlert]);

  // Sync pro state when PlannerScreen toggles it via its own handler.
  // We poll localStorage on tab focus for simplicity — avoids threading context.
  useEffect(() => {
    function syncPro() { setPro(isPro()); }
    window.addEventListener('focus', syncPro);
    return () => window.removeEventListener('focus', syncPro);
  }, []);

  // ── Session tracking + dev shortcut ──────────────────────────────────────
  useEffect(() => {
    track('session_start');

    function handleKeyDown(e: KeyboardEvent) {
      if (e.ctrlKey && e.shiftKey && e.key === 'M') {
        // eslint-disable-next-line no-console
        console.log('[HMB Metrics]', getMetrics());
      }
    }
    window.addEventListener('keydown', handleKeyDown);
    return () => window.removeEventListener('keydown', handleKeyDown);
  }, []);

  function handleUseAsEntry(price: string) {
    setPlannerPrefill({ entry_px: price });
    setActiveTab('planner');
  }

  function handleOpenInPlanner(prefill: PlannerPrefill) {
    setPlannerPrefill(prefill);
    setActiveTab('planner');
  }

  function handlePlanSaved() {
    setSavedRefreshKey((k) => k + 1);
  }

  const tabs: { id: Tab; label: string; Icon: typeof Calculator; proGated?: boolean }[] = [
    { id: 'planner',   label: 'Planner',   Icon: Calculator  },
    { id: 'market',    label: 'Market',    Icon: TrendingUp  },
    { id: 'portfolio', label: 'Portfolio', Icon: BarChart2, proGated: true },
    { id: 'saved',     label: 'Saved',     Icon: BookMarked  },
  ];

  return (
    <div className="min-h-screen bg-bg-base text-text-primary flex flex-col">
      {/* Persistent header */}
      <Header />

      {/* Main content area — scrollable, with padding for header + bottom bar */}
      <main className="flex-1 overflow-y-auto pt-16 pb-20">
        <div className="max-w-5xl mx-auto px-4 pt-4">

          {activeTab === 'planner' && (
            <PlannerScreen
              plannerPrefill={plannerPrefill}
              onPrefillUsed={() => setPlannerPrefill(null)}
              onPlanSaved={handlePlanSaved}
            />
          )}
          {activeTab === 'market' && (
            <MarketScreen onUseAsEntry={handleUseAsEntry} />
          )}
          {activeTab === 'portfolio' && (
            <PortfolioScreen
              pro={pro}
              onUpgrade={() => setShowUpgrade(true)}
              onOpenInPlanner={handleOpenInPlanner}
            />
          )}
          {activeTab === 'saved' && (
            <SavedPlansScreen
              refreshKey={savedRefreshKey}
              onNavigateToPlanner={() => setActiveTab('planner')}
            />
          )}
        </div>
      </main>

      {/* Bottom tab bar */}
      <nav className="fixed bottom-0 left-0 right-0 z-50 bg-bg-surface/95 backdrop-blur-md border-t border-border-default">
        <div className="max-w-5xl mx-auto flex">
          {tabs.map(({ id, label, Icon, proGated }) => {
            const isActive = activeTab === id;
            return (
              <button
                key={id}
                type="button"
                onClick={() => setActiveTab(id)}
                className={`flex-1 flex flex-col items-center justify-center gap-1 py-3 transition-all relative ${
                  isActive ? 'text-accent' : 'text-text-secondary hover:text-text-primary'
                }`}
              >
                {isActive && (
                  <span className="absolute top-0 left-1/4 right-1/4 h-0.5 bg-accent rounded-full" />
                )}
                <div className="relative">
                  <Icon size={20} strokeWidth={isActive ? 2.5 : 1.5} />
                  {/* Pro star indicator on Portfolio tab for non-pro users */}
                  {proGated && !pro && (
                    <span className="absolute -top-1 -right-1.5 text-[8px] text-accent/70">★</span>
                  )}
                </div>
                <span className="text-xs font-medium">{label}</span>
              </button>
            );
          })}
        </div>
      </nav>

      {/* Alert banner — non-blocking, dismissible, above bottom nav, max 1 visible */}
      {bannerAlert && (
        <div className="fixed bottom-16 left-0 right-0 z-50 px-4 pb-1">
          <div className="max-w-5xl mx-auto">
            <div className={`rounded-xl px-3 py-2 flex items-center gap-2 text-xs border shadow-lg ${
              bannerAlert.severity === 'Critical' || bannerAlert.severity === 'High'
                ? 'bg-danger/10 border-danger/30 text-danger'
                : 'bg-warning/10 border-warning/30 text-warning'
            }`}>
              <AlertTriangle size={14} className="shrink-0" />
              <span className="flex-1 font-medium truncate">
                {bannerAlert.title}
              </span>
              <button
                type="button"
                onClick={() => setBannerAlert(null)}
                className="text-current opacity-60 hover:opacity-100 transition-opacity shrink-0"
              >
                <X size={14} />
              </button>
            </div>
          </div>
        </div>
      )}

      {showUpgrade && <UpgradeModal onClose={() => setShowUpgrade(false)} />}
    </div>
  );
}
