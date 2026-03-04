import { useState } from 'react';
import { PlannerForm } from '../components/PlannerForm';
import {
  computeResultsDerived,
  WarningsSection,
  PositionSection,
  RiskSection,
  GapRiskSection,
  StressTestSection,
  ExitLevelsSection,
  AssumptionsSection,
  ActionsSection,
  LockedCards,
} from '../components/ResultsPanel';
import { UpgradeModal } from '../components/UpgradeModal';
import type { CalcRequest, CalcResponse, DerivedMetrics, EvaluateResponse, ScenariosResponse } from '../types/api';
import { savePlan } from '../lib/storage';
import { evaluatePosition, fetchDerived, getScenarios } from '../lib/api';
import { isPro, togglePro, getShockSteps } from '../lib/features';
import { track } from '../lib/telemetry';
import type { PlannerPrefill } from '../App';

interface PlannerScreenProps {
  plannerPrefill: PlannerPrefill | null;
  onPrefillUsed: () => void;
  onPlanSaved: () => void;
}

export function PlannerScreen({ plannerPrefill, onPrefillUsed, onPlanSaved }: PlannerScreenProps) {
  const [pro, setPro] = useState(isPro());
  const [shockMaxPct, setShockMaxPct] = useState(5);

  const [lastReq, setLastReq] = useState<CalcRequest | null>(null);
  const [lastRes, setLastRes] = useState<CalcResponse | null>(null);
  const [evalRes, setEvalRes] = useState<EvaluateResponse | null>(null);
  const [scenariosRes, setScenariosRes] = useState<ScenariosResponse | null>(null);
  const [derivedRes, setDerivedRes] = useState<DerivedMetrics | null>(null);
  const [saveMsg, setSaveMsg] = useState<string | null>(null);
  const [showUpgrade, setShowUpgrade] = useState(false);

  function handleUpgrade() {
    track('upgrade_clicked');
    setShowUpgrade(true);
  }

  // ── Scenario refetch helper ──────────────────────────────────────────────

  async function refetchScenarios(
    req: CalcRequest,
    res: CalcResponse,
    steps: number[],
  ) {
    try {
      const directedSteps = req.direction === 'SHORT' ? steps.map(v => -v) : steps;
      const scenRes = await getScenarios({
        position: {
          entry_price: req.entry_px,
          size:        res.units,
          leverage:    req.leverage,
          stop_price:  req.stop_px,
          direction:   req.direction,
        },
        base_mark_px:    req.entry_px,
        shock_steps_bps: directedSteps,
      });
      setScenariosRes(scenRes);
    } catch {
      // 503 or network — silently ignored
    }
  }

  // ── Handlers ─────────────────────────────────────────────────────────────

  async function handleResult(req: CalcRequest, res: CalcResponse) {
    setLastReq(req);
    setLastRes(res);
    setEvalRes(null);
    setScenariosRes(null);
    if (plannerPrefill) onPrefillUsed();

    const baseSteps     = getShockSteps(pro, shockMaxPct);
    const directedSteps = req.direction === 'SHORT' ? baseSteps.map(v => -v) : baseSteps;

    const [evalSettled, scenariosSettled, derivedSettled] = await Promise.allSettled([
      evaluatePosition({
        entry_price: req.entry_px,
        size:        res.units,
        leverage:    req.leverage,
        stop_price:  req.stop_px,
      }),
      getScenarios({
        position: {
          entry_price: req.entry_px,
          size:        res.units,
          leverage:    req.leverage,
          stop_price:  req.stop_px,
          direction:   req.direction,
        },
        base_mark_px:    req.entry_px,
        shock_steps_bps: directedSteps,
      }),
      fetchDerived(),
    ]);

    if (evalSettled.status      === 'fulfilled') setEvalRes(evalSettled.value);
    if (scenariosSettled.status === 'fulfilled') setScenariosRes(scenariosSettled.value);
    if (derivedSettled.status   === 'fulfilled') setDerivedRes(derivedSettled.value);
  }

  function handleSave(req: CalcRequest, res: CalcResponse) {
    savePlan(req, res);
    setSaveMsg('Plan saved!');
    setTimeout(() => setSaveMsg(null), 2500);
    onPlanSaved();
  }

  function handleProToggle() {
    const next = togglePro();
    setPro(next);
    if (lastReq && lastRes) {
      void refetchScenarios(lastReq, lastRes, getShockSteps(next, shockMaxPct));
    }
  }

  function handleShockChange(pct: number) {
    setShockMaxPct(pct);
    if (lastReq && lastRes) {
      void refetchScenarios(lastReq, lastRes, getShockSteps(true, pct));
    }
  }

  // ── Derived values ───────────────────────────────────────────────────────

  const hasResults = !!(lastReq && lastRes);
  const derived = hasResults
    ? computeResultsDerived(lastReq, lastRes, evalRes, derivedRes)
    : null;

  // ── Render ───────────────────────────────────────────────────────────────

  return (
    <div className="space-y-2">
      {/* Title bar */}
      <div className="flex items-center justify-between">
        <h1 className="text-lg font-bold text-text-primary">Trade Planner</h1>

        <div className="flex items-center gap-2">
          {saveMsg && (
            <span className="text-xs text-success bg-success/10 border border-success/30 rounded px-2 py-1">
              {saveMsg}
            </span>
          )}

          {/* Tier toggle */}
          <div className="flex items-center bg-bg-surface rounded-md border border-border-default overflow-hidden">
            <button
              type="button"
              onClick={() => { if (pro) handleProToggle(); }}
              className={`text-xs font-medium px-2.5 py-1 transition-colors ${
                !pro ? 'bg-accent/15 text-accent' : 'text-text-secondary hover:text-text-primary'
              }`}
            >
              Free
            </button>
            <button
              type="button"
              onClick={() => { if (!pro) handleProToggle(); }}
              className={`text-xs font-medium px-2.5 py-1 transition-colors ${
                pro ? 'bg-accent/15 text-accent' : 'text-text-secondary hover:text-text-primary'
              }`}
            >
              Pro
            </button>
          </div>
        </div>
      </div>

      {/* ── Risk Console Grid ──────────────────────────────────────────────── */}
      <div className={hasResults ? 'grid grid-cols-1 xl:grid-cols-[1.2fr_1fr] gap-2 items-start' : ''}>

        {/* LEFT COLUMN: Form (sticky) + Position + Assumptions */}
        <div className="space-y-2">
          <div className={hasResults ? 'xl:sticky xl:top-16 z-10 bg-bg-base pb-2' : ''}>
            <PlannerForm prefill={plannerPrefill ?? undefined} onResult={handleResult} />
          </div>

          {hasResults && derived && (
            <>
              <PositionSection response={lastRes} />
              <AssumptionsSection
                assumptions={lastRes.assumptions}
                feeBps={lastReq.fee_bps}
                slippageBps={lastReq.slippage_bps}
              />
            </>
          )}
        </div>

        {/* RIGHT COLUMN: Warnings + Risk + Gap Risk + Stress Test */}
        {hasResults && derived && (
          <div className="space-y-2">
            <WarningsSection warnings={lastRes.warnings} />
            <RiskSection
              request={lastReq}
              response={lastRes}
              evaluate={evalRes}
              derived={derived}
            />
            <GapRiskSection derived={derived} />
            <StressTestSection
              scenarios={scenariosRes}
              derived={derived}
              pro={pro}
              shockMaxPct={shockMaxPct}
              onShockChange={handleShockChange}
            />
          </div>
        )}
      </div>

      {/* ── Full-width sections below grid ──────────────────────────────────── */}
      {hasResults && derived && (
        <div className="space-y-2">
          <ExitLevelsSection response={lastRes} />
          <ActionsSection
            request={lastReq}
            response={lastRes}
            pro={pro}
            onSave={handleSave}
            onUpgrade={handleUpgrade}
          />
          <LockedCards pro={pro} onUpgrade={handleUpgrade} />
        </div>
      )}

      {showUpgrade && <UpgradeModal onClose={() => setShowUpgrade(false)} />}
    </div>
  );
}
