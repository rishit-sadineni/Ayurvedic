import { Link } from 'react-router-dom';
import {
  Bar,
  BarChart,
  CartesianGrid,
  Cell,
  ResponsiveContainer,
  Tooltip,
  XAxis,
  YAxis,
} from 'recharts';
import { AlertCircle, BookOpenCheck, BrainCircuit, CheckCircle2, Eye, Leaf, ShieldAlert } from 'lucide-react';

const CHART_COLORS = ['#1B4332', '#2D6A4F', '#52B788'];

export default function AnalysisResultPanel({ result }) {
  if (!result) return null;

  const plantPreds = result.plantIdentification?.topPredictions || [];
  const symptomPreds = result.symptomIdentification?.symptomAnalysis?.predictions || [];
  const skinPreds = result.symptomIdentification?.skinAnalysis?.predictions || [];
  const mapping = result.symptomPlantMapping;
  const xai = result.explainableAi;
  const gradcam =
    result.plantIdentification?.gradcam || result.symptomIdentification?.skinAnalysis?.gradcam;

  const plantChartData = plantPreds.map((p) => ({
    name: p.common_name,
    confidence: Math.round((p.confidence || 0) * 100),
  }));

  const skinChartData = skinPreds.map((s) => ({
    name: s.condition_name,
    confidence: Math.round((s.confidence || 0) * 100),
  }));

  const symptomChartData = symptomPreds.map((s) => ({
    name: s.condition_label,
    confidence: Math.round((s.confidence || 0) * 100),
  }));

  return (
    <section
      aria-label="Analysis results"
      aria-live="polite"
      className="mt-8 space-y-6 rounded-3xl border border-forest-200 bg-white p-6 shadow-botanical sm:p-8"
    >
      <div className="flex flex-col gap-3 border-b border-forest-100 pb-5 sm:flex-row sm:items-center sm:justify-between">
        <div>
          <div className="flex flex-wrap items-center gap-2">
            <span className="rounded-full bg-forest-100 px-3 py-1 text-xs font-semibold uppercase tracking-wide text-forest-800">
              {result.analysisType} analysis
            </span>
            {result.isMock ? (
              <span className="rounded-full border border-amber-300 bg-amber-50 px-3 py-1 text-xs font-semibold text-amber-900">
                Mock / Fallback ML Output
              </span>
            ) : (
              <span className="rounded-full border border-emerald-300 bg-emerald-50 px-3 py-1 text-xs font-semibold text-emerald-900">
                Trained Phase 2 ML Inference
              </span>
            )}
          </div>
          <h2 className="mt-2 text-2xl font-semibold text-forest-950">
            Multi-Agent Analysis &amp; Explainable Summary
          </h2>
        </div>

        <Link
          to="/explainable-ai"
          className="inline-flex min-h-[48px] items-center justify-center gap-2 rounded-xl border border-forest-300 bg-cream-50 px-4 py-2.5 text-sm font-semibold text-forest-900 transition hover:bg-forest-50"
        >
          <BrainCircuit className="h-4 w-4 text-forest-700" aria-hidden="true" />
          Open Full XAI Inspector
        </Link>
      </div>

      {/* Urgent Warning if red flag triggered */}
      {result.detailAnalysis?.redFlagTriggered && (
        <div
          role="alert"
          className="flex items-start gap-3 rounded-2xl border border-red-300 bg-red-50 p-4 text-red-900"
        >
          <ShieldAlert className="mt-0.5 h-5 w-5 shrink-0 text-red-700" aria-hidden="true" />
          <p className="text-sm font-medium">{result.detailAnalysis.urgentCareNotice}</p>
        </div>
      )}

      {/* Predictions Grid */}
      <div className="grid gap-6 lg:grid-cols-2">
        {plantPreds.length > 0 && (
          <article className="rounded-2xl border border-forest-100 bg-cream-50 p-5">
            <div className="flex items-center justify-between gap-2">
              <h3 className="flex items-center gap-2 text-lg font-semibold text-forest-900">
                <Leaf className="h-5 w-5 text-forest-700" aria-hidden="true" />
                Top-3 Plant Leaf Predictions
              </h3>
              <span className="text-xs font-medium text-forest-700">
                {result.plantIdentification?.mlServiceReachable ? 'FastAPI ML' : 'Node Fallback'}
              </span>
            </div>
            <ul className="mt-4 space-y-3">
              {plantPreds.map((pred) => (
                <li
                  key={pred.plant_id}
                  className="flex items-center justify-between rounded-xl border border-forest-100 bg-white px-4 py-3"
                >
                  <div>
                    <p className="font-semibold text-forest-950">
                      #{pred.rank} {pred.common_name}
                    </p>
                    <p className="text-xs italic text-forest-700">
                      {pred.scientific_name} ({pred.plant_id})
                    </p>
                  </div>
                  <div className="text-right">
                    <span className="text-sm font-bold text-forest-800">
                      {Math.round((pred.confidence || 0) * 100)}%
                    </span>
                    <p className={`text-[11px] ${pred.is_mock ? 'text-amber-800' : 'text-forest-700'}`}>
                      {pred.is_mock ? 'mock score' : 'model score'}
                    </p>
                  </div>
                </li>
              ))}
            </ul>
            <div className="mt-4 h-44 w-full">
              <ResponsiveContainer width="100%" height="100%">
                <BarChart data={plantChartData} layout="vertical" margin={{ left: 10, right: 20 }}>
                  <CartesianGrid strokeDasharray="3 3" stroke="#E7DEC9" />
                  <XAxis type="number" domain={[0, 100]} unit="%" tick={{ fontSize: 12 }} />
                  <YAxis dataKey="name" type="category" width={110} tick={{ fontSize: 11 }} />
                  <Tooltip formatter={(val) => `${val}%`} />
                  <Bar dataKey="confidence" radius={[0, 6, 6, 0]}>
                    {plantChartData.map((_, i) => (
                      <Cell key={i} fill={CHART_COLORS[i % CHART_COLORS.length]} />
                    ))}
                  </Bar>
                </BarChart>
              </ResponsiveContainer>
            </div>
          </article>
        )}

        {symptomPreds.length > 0 && (
          <article className="rounded-2xl border border-forest-100 bg-cream-50 p-5">
            <div className="flex items-center justify-between gap-2">
              <h3 className="text-lg font-semibold text-forest-900">
                Symptom Text Categories
              </h3>
              <span className="rounded-full bg-white px-2.5 py-0.5 text-xs font-semibold text-forest-800">
                Lang: {result.symptomIdentification?.symptomAnalysis?.detectedLanguage?.toUpperCase()}
              </span>
            </div>
            <ul className="mt-4 space-y-3">
              {symptomPreds.map((c) => (
                <li
                  key={c.condition_id}
                  className="flex items-center justify-between rounded-xl border border-forest-100 bg-white px-4 py-3"
                >
                  <div>
                    <p className="font-semibold text-forest-950">{c.condition_label}</p>
                    <p className="text-xs text-forest-700">
                      {c.condition_id} • Urgency Level {c.default_urgency_level}/5
                    </p>
                  </div>
                  <span className="text-sm font-bold text-forest-800">
                    {Math.round((c.confidence || 0) * 100)}%
                  </span>
                </li>
              ))}
            </ul>
            <div className="mt-4 h-44 w-full">
              <ResponsiveContainer width="100%" height="100%">
                <BarChart data={symptomChartData} layout="vertical" margin={{ left: 10, right: 20 }}>
                  <CartesianGrid strokeDasharray="3 3" stroke="#E7DEC9" />
                  <XAxis type="number" domain={[0, 100]} unit="%" tick={{ fontSize: 12 }} />
                  <YAxis dataKey="name" type="category" width={110} tick={{ fontSize: 11 }} />
                  <Tooltip formatter={(val) => `${val}%`} />
                  <Bar dataKey="confidence" fill="#2D6A4F" radius={[0, 6, 6, 0]} />
                </BarChart>
              </ResponsiveContainer>
            </div>
          </article>
        )}

        {skinPreds.length > 0 && (
          <article className="rounded-2xl border border-forest-100 bg-cream-50 p-5">
            <h3 className="text-lg font-semibold text-forest-900">
              Skin-Condition Screening Categories
            </h3>
            <ul className="mt-4 space-y-3">
              {skinPreds.map((s) => (
                <li
                  key={s.condition_id}
                  className="flex items-center justify-between rounded-xl border border-forest-100 bg-white px-4 py-3"
                >
                  <div>
                    <p className="font-semibold text-forest-950">{s.condition_name}</p>
                    <p className="text-xs text-forest-700">{s.condition_id}</p>
                  </div>
                  <span className="text-sm font-bold text-forest-800">
                    {Math.round((s.confidence || 0) * 100)}%
                  </span>
                </li>
              ))}
            </ul>
            <div className="mt-4 h-44 w-full">
              <ResponsiveContainer width="100%" height="100%">
                <BarChart data={skinChartData} layout="vertical" margin={{ left: 10, right: 20 }}>
                  <CartesianGrid strokeDasharray="3 3" stroke="#E7DEC9" />
                  <XAxis type="number" domain={[0, 100]} unit="%" tick={{ fontSize: 12 }} />
                  <YAxis dataKey="name" type="category" width={115} tick={{ fontSize: 11 }} />
                  <Tooltip formatter={(val) => `${val}%`} />
                  <Bar dataKey="confidence" fill="#40916C" radius={[0, 6, 6, 0]} />
                </BarChart>
              </ResponsiveContainer>
            </div>
          </article>
        )}

        {/* Grad-CAM Visual Explanation Preview */}
        {gradcam && (
          <article className="rounded-2xl border border-forest-100 bg-cream-50 p-5">
            <h3 className="flex items-center gap-2 text-lg font-semibold text-forest-900">
              <Eye className="h-5 w-5 text-forest-700" aria-hidden="true" />
              Visual Explanation (Grad-CAM Interface)
            </h3>
            <p className="mt-1 text-xs text-forest-700">{gradcam.summary}</p>
            {gradcam.heatmap_preview_data_url ? (
              <img
                src={gradcam.heatmap_preview_data_url}
                alt="Phase 1 mock Grad-CAM spatial attention heatmap preview"
                width={320}
                height={220}
                className="mt-4 w-full max-w-sm rounded-xl border border-forest-200"
              />
            ) : (
              <p className="mt-4 rounded-xl border border-dashed border-forest-200 bg-white p-4 text-xs text-forest-700">
                Start the FastAPI ML service on port 8000 to render the Grad-CAM overlay preview.
              </p>
            )}
          </article>
        )}
      </div>

      {/* Verified Ayurvedic Mapping & Safety */}
      {mapping && (
        <div className="rounded-2xl border border-forest-200 bg-forest-50/70 p-5">
          <h3 className="flex items-center gap-2 text-lg font-semibold text-forest-900">
            <BookOpenCheck className="h-5 w-5 text-forest-700" aria-hidden="true" />
            Verified Symptom–Plant Associations
          </h3>
          <p className="mt-1 text-sm text-forest-800">{mapping.notice}</p>
          {mapping.supportedMappings?.length > 0 ? (
            <ul className="mt-3 grid gap-3 sm:grid-cols-2">
              {mapping.supportedMappings.map((m) => (
                <li key={m.mappingId} className="rounded-xl border border-forest-200 bg-white p-4 text-sm">
                  <p className="font-semibold text-forest-950">{m.plantId} — {m.symptomTerm}</p>
                  <p className="text-xs text-forest-700">{m.relationshipType} • {m.sourceReferenceDetails}</p>
                </li>
              ))}
            </ul>
          ) : (
            <p className="mt-2 text-xs text-forest-700">
              {mapping.safetyDisclaimer}
            </p>
          )}
        </div>
      )}

      {/* Explainable AI & Limitations */}
      {xai && (
        <div className="grid gap-4 lg:grid-cols-2">
          <div className="rounded-2xl border border-forest-100 bg-cream-50 p-5">
            <h3 className="text-base font-semibold text-forest-900">Explainable AI Rationale</h3>
            <ul className="mt-3 space-y-2.5 text-sm text-forest-800">
              {xai.rationaleSteps?.map((step, i) => (
                <li key={i} className="flex items-start gap-2">
                  <CheckCircle2 className="mt-0.5 h-4 w-4 shrink-0 text-forest-700" aria-hidden="true" />
                  <div>
                    <span className="font-semibold text-forest-950">{step.modality}: </span>
                    {step.explanation}
                  </div>
                </li>
              ))}
            </ul>
          </div>

          <div className="rounded-2xl border border-amber-200 bg-amber-50/60 p-5">
            <h3 className="flex items-center gap-2 text-base font-semibold text-amber-950">
              <AlertCircle className="h-4 w-4 text-amber-800" aria-hidden="true" />
              Prediction Limitations &amp; Precautions
            </h3>
            <ul className="mt-3 list-disc space-y-1.5 pl-5 text-xs text-amber-950">
              {xai.limitations?.map((lim, i) => (
                <li key={i}>{lim}</li>
              ))}
              {xai.precautions?.map((prec, i) => (
                <li key={`p-${i}`} className="font-medium">
                  {prec}
                </li>
              ))}
            </ul>
          </div>
        </div>
      )}

      {/* Orchestrator Execution Trace */}
      {result.agentTrace?.length > 0 && (
        <div>
          <h3 className="text-sm font-semibold uppercase tracking-wide text-forest-700">
            Multi-Agent Orchestrator Trace
          </h3>
          <div className="mt-2 flex flex-wrap gap-2">
            {result.agentTrace.map((t) => (
              <span
                key={t.agent}
                className="inline-flex items-center gap-1.5 rounded-lg border border-forest-200 bg-cream-50 px-3 py-1.5 text-xs text-forest-900"
              >
                <span className="font-semibold">{t.order}. {t.agent}</span>
                <span className="text-forest-600">({t.status}, {t.durationMs}ms)</span>
              </span>
            ))}
          </div>
        </div>
      )}
    </section>
  );
}
