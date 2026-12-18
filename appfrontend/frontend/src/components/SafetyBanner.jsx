import { AlertTriangle, CheckCircle2, ShieldCheck } from 'lucide-react';
import { useAnalysis } from '../context/AnalysisContext';

export default function SafetyBanner({ compact = false, isMock }) {
  const { systemHealth } = useAnalysis();
  const models = systemHealth?.mlService?.models;
  const allTrained =
    models &&
    models.plant_classification?.is_mock === false &&
    models.skin_condition_classification?.is_mock === false &&
    models.symptom_text_classification?.is_mock === false;

  const effectiveMock = typeof isMock === 'boolean' ? isMock : !allTrained;

  return (
    <aside
      aria-label="Medical safety and prototype status notice"
      className={`rounded-2xl border border-forest-200 bg-forest-50/90 text-forest-950 ${
        compact ? 'px-4 py-3 text-xs' : 'px-5 py-4 text-sm'
      }`}
    >
      <div className="flex flex-col gap-2 sm:flex-row sm:items-start sm:justify-between">
        <div className="flex items-start gap-3">
          <AlertTriangle className="mt-0.5 h-5 w-5 shrink-0 text-amber-700" aria-hidden="true" />
          <div>
            <p className="font-semibold text-forest-900">
              Educational &amp; Research Decision-Support Only — Not a Medical Diagnosis or Cure
            </p>
            <p className="mt-0.5 text-forest-800/90">
              AURVEDHA displays confidence scores, prediction limitations, and source-checked Ayurvedic
              references only. It never prescribes personalized dosages or replaces licensed clinical care.
            </p>
          </div>
        </div>
        {effectiveMock ? (
          <span className="inline-flex shrink-0 items-center gap-1.5 self-start rounded-full border border-amber-300 bg-amber-50 px-3 py-1 text-xs font-semibold text-amber-900">
            <ShieldCheck className="h-3.5 w-3.5" aria-hidden="true" />
            Mock / Partial ML Mode
          </span>
        ) : (
          <span className="inline-flex shrink-0 items-center gap-1.5 self-start rounded-full border border-emerald-300 bg-emerald-50 px-3 py-1 text-xs font-semibold text-emerald-900">
            <CheckCircle2 className="h-3.5 w-3.5" aria-hidden="true" />
            Phase 2: 3 Trained ML Models Active
          </span>
        )}
      </div>
    </aside>
  );
}
