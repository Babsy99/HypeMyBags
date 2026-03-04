import { useState, useEffect } from 'react';
import { SavedPlansList } from '../components/SavedPlansList';
import { loadPlans } from '../lib/storage';
import type { SavedPlan } from '../types/api';

interface SavedPlansScreenProps {
  refreshKey: number;
  onNavigateToPlanner: () => void;
}

export function SavedPlansScreen({ refreshKey, onNavigateToPlanner }: SavedPlansScreenProps) {
  const [plans, setPlans] = useState<SavedPlan[]>([]);

  useEffect(() => {
    setPlans(loadPlans());
  }, [refreshKey]);

  function handleDeleted(id: string) {
    setPlans((prev) => prev.filter((p) => p.id !== id));
  }

  return (
    <div className="space-y-4">
      <h1 className="text-lg font-bold text-text-primary">Saved Plans</h1>
      <SavedPlansList
        plans={plans}
        onDeleted={handleDeleted}
        onNavigateToPlanner={onNavigateToPlanner}
      />
    </div>
  );
}
