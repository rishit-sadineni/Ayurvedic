import React, { useState } from 'react';
import { useNavigate } from 'react-router-dom';
import {
  AlertTriangle,
  BookOpen,
  BrainCircuit,
  CheckCircle2,
  FilePlus,
  HelpCircle,
  ScanFace,
  ShieldAlert,
  Sprout,
} from 'lucide-react';
import { BackendStatusNotice } from '../components/common/BackendStatusNotice';
import { CameraImageCapture } from '../components/common/CameraImageCapture';
import { FormattedAnswer } from '../components/common/FormattedAnswer';
import { useApp } from '../context/AppContext';
import { ApiRequestError } from '../services/apiClient';
import { ayurvedaApi } from '../services/ayurvedaApi';
import type { SkinAnalysisResult } from '../types/ayurveda';

const AFFECTED_AREAS = [
  'Face / Neck',
  'Arms / Hands',
  'Scalp',
  'Torso / Back',
  'Legs / Feet',
  'Other Area',
] as const;

export const SkinAnalysisPage: React.FC = () => {
  const navigate = useNavigate();
  const { addReport, addNotification, userProfile } = useApp();

  const [selectedFile, setSelectedFile] = useState<File | null>(null);
  const [previewUrl, setPreviewUrl] = useState<string | null>(null);
  const [affectedArea, setAffectedArea] = useState<string>('Arms / Hands');
  const [observations, setObservations] = useState<string>('');
  const [userApproved, setUserApproved] = useState<boolean>(false);
  const [isAnalyzing, setIsAnalyzing] = useState<boolean>(false);
  const [result, setResult] = useState<SkinAnalysisResult | null>(null);
  const [errorState, setErrorState] = useState<{ endpoint: string; message: string } | null>(null);
  const [reportFeedback, setReportFeedback] = useState<string | null>(null);

  const handleFileSelected = (file: File | undefined) => {
    if (!file) return;
    if (previewUrl) URL.revokeObjectURL(previewUrl);
    setSelectedFile(file);
    setPreviewUrl(URL.createObjectURL(file));
    setResult(null);
    setErrorState(null);
    setReportFeedback(null);
  };

  const handleRemoveImage = () => {
    if (previewUrl) URL.revokeObjectURL(previewUrl);
    setSelectedFile(null);
    setPreviewUrl(null);
    setResult(null);
    setErrorState(null);
    setReportFeedback(null);
  };

  const handleAnalyze = async () => {
    if (!selectedFile || !userApproved) return;
    setIsAnalyzing(true);
    setErrorState(null);
    setResult(null);
    setReportFeedback(null);

    try {
      const apiLang =
        userProfile.preferences.language === 'Telugu'
          ? 'te'
          : userProfile.preferences.language === 'Hindi'
            ? 'hi'
            : 'en';
      const res = await ayurvedaApi.analyzeSkin(selectedFile, {
        affectedArea,
        observations,
        language: apiLang,
      });
      setResult(res);
      const top = res.predictions[0];
      if (top) {
        addNotification({
          title: `Skin Screening: ${top.condition_name}`,
          description: `${Math.round(top.confidence * 100)}% model likelihood (${affectedArea}).`,
          route: '/skin',
        });
      }
    } catch (err) {
      const endpoint =
        err instanceof ApiRequestError
          ? `${err.method} ${err.endpoint}`
          : 'POST /api/analyze/skin';
      setErrorState({
        endpoint,
        message: err instanceof Error ? err.message : 'Unable to reach skin analysis backend.',
      });
    } finally {
      setIsAnalyzing(false);
    }
  };

  const handleGenerateReport = () => {
    if (!result) return;
    const top = result.predictions[0];
    const confPct = top ? `${Math.round(top.confidence * 100)}%` : 'Uncertain';
    const created = addReport({
      title: `Skin Visual Screening — ${affectedArea}`,
      type: 'Skin Analysis',
      subject: top ? top.condition_name : 'Uncertain Skin Screening',
      status: 'Completed',
      confidenceOrScore: confPct,
      summary: result.answer || result.disclaimer,
      details: {
        'Affected Area': affectedArea,
        'Top Model Pattern': top ? `${top.condition_name} (${confPct})` : 'Not confident',
        'Non-Diagnostic Disclaimer': result.disclaimer,
        'Mapped Plants': result.relatedPlants
          .map((p) => p.commonName || p.scientificName || p.plantId || '')
          .filter(Boolean),
        Precautions: result.precautions,
      },
    });
    setReportFeedback(`Screening report ${created.id} saved to Reports.`);
  };

  const topPred = result?.predictions[0];

  return (
    <div className="space-y-6 animate-fade-slide">
      {/* Header */}
      <div className="flex flex-col gap-2 sm:flex-row sm:items-end sm:justify-between">
        <div>
          <span className="inline-flex items-center gap-1.5 rounded-[8px] border border-[#123D2A]/14 dark:border-[#A8C2AE]/24 bg-[#F6F8F5] dark:bg-[#0D3324] px-3 py-1 text-[11px] font-medium text-[#123D2A] dark:text-[#8BCB55]">
            <ScanFace className="h-3.5 w-3.5" />
            Visual Skin Pattern Reference
          </span>
          <h1 className="mt-2 font-heading text-3xl sm:text-4xl font-light tracking-tight text-[#0B3B2B] dark:text-[#F8F6ED]">
            Skin Condition Visual Analysis
          </h1>
          <p className="mt-1.5 text-sm text-[#62756B] dark:text-[#A8C2AE]">
            Educational visual pattern screening across 12 skin categories paired with safety-first
            Ayurvedic plant context. Not a medical diagnosis.
          </p>
        </div>
      </div>

      {/* Prominent Non-Diagnostic Banner */}
      <div className="flex items-start gap-3 rounded-[20px] border border-[#C9A44C]/45 bg-[#F8F6ED] dark:bg-[#123D2A] px-4 py-3 text-xs text-[#123D2A] dark:text-[#F8F6ED]">
        <ShieldAlert className="mt-0.5 h-4 w-4 shrink-0 text-[#C9A44C]" />
        <span>
          <strong>Educational Screening Only:</strong> AI visual predictions do not constitute a
          medical diagnosis or clinical dermatology opinion. Consult a licensed dermatologist or
          physician for persistent, painful, spreading, or bleeding skin concerns.
        </span>
      </div>

      <div className="grid grid-cols-1 lg:grid-cols-12 gap-6 items-start">
        {/* LEFT: Upload / Camera + Affected Area + Consent */}
        <section className="lg:col-span-5 space-y-4">
          <CameraImageCapture
            title="Upload or Capture Skin Image"
            subtitle="Provide a clear, well-lit image of the affected skin region."
            selectedFile={selectedFile}
            previewUrl={previewUrl}
            isAnalyzing={isAnalyzing}
            analyzeLabel="Run Skin Visual Screening"
            analyzeIcon={<ScanFace className="h-4 w-4" />}
            analyzeDisabled={!userApproved}
            onFileSelected={handleFileSelected}
            onRemoveImage={handleRemoveImage}
            onAnalyze={() => void handleAnalyze()}
            extraFooter={
              <div className="space-y-4 pt-1 text-left">
                <div>
                  <label className="block text-[11px] font-semibold uppercase tracking-wider text-[#62756B] dark:text-[#A8C2AE]">
                    Affected Body Region
                  </label>
                  <div className="mt-2 flex flex-wrap gap-1.5">
                    {AFFECTED_AREAS.map((area) => {
                      const active = affectedArea === area;
                      return (
                        <button
                          key={area}
                          type="button"
                          onClick={() => setAffectedArea(area)}
                          className={`rounded-full px-3 py-1.5 text-[11px] font-medium transition ${
                            active
                              ? 'bg-[#123D2A] text-white dark:bg-[#16834A]'
                              : 'glass-level-1 text-[#123D2A] dark:text-[#F8F6ED]'
                          }`}
                        >
                          {area}
                        </button>
                      );
                    })}
                  </div>
                </div>

                <div>
                  <label
                    htmlFor="skin-observations"
                    className="block text-[11px] font-semibold uppercase tracking-wider text-[#62756B] dark:text-[#A8C2AE]"
                  >
                    Optional Observations / Symptoms
                  </label>
                  <textarea
                    id="skin-observations"
                    rows={2}
                    value={observations}
                    onChange={(e) => setObservations(e.target.value)}
                    placeholder="e.g., mild itching, dry scaling, redness for 4 days..."
                    className="mt-1.5 w-full rounded-2xl glass-level-1 px-3.5 py-2.5 text-xs text-[#123D2A] dark:text-[#F8F6ED] placeholder:text-[#62756B] dark:placeholder:text-[#A8C2AE]"
                  />
                </div>

                <label className="flex items-start gap-2.5 rounded-2xl glass-level-1 p-3 text-xs text-[#123D2A] dark:text-[#F8F6ED] cursor-pointer">
                  <input
                    type="checkbox"
                    checked={userApproved}
                    onChange={(e) => setUserApproved(e.target.checked)}
                    className="mt-0.5 h-4 w-4 accent-[#16834A] shrink-0"
                  />
                  <span>
                    I approve visual analysis and understand this AI screening is not a medical
                    diagnosis.
                  </span>
                </label>
              </div>
            }
          />
        </section>

        {/* RIGHT: Real DenseNet201 + A4/A6 Results */}
        <section className="lg:col-span-7 space-y-5">
          {errorState && (
            <BackendStatusNotice
              endpoint={errorState.endpoint}
              errorMessage={errorState.message}
              onRetry={() => void handleAnalyze()}
            />
          )}

          {reportFeedback && (
            <div className="flex items-center gap-2 rounded-2xl border border-[#16834A]/35 bg-[#E9F4EC] dark:bg-[#16834A]/25 px-4 py-3 text-xs font-medium text-[#123D2A] dark:text-[#F8F6ED]">
              <CheckCircle2 className="h-4 w-4 text-[#16834A] dark:text-[#8BCB55]" />
              <span>{reportFeedback}</span>
            </div>
          )}

          {!result && !errorState && (
            <div className="ayur-card p-8 text-center space-y-3">
              <div className="mx-auto flex h-14 w-14 items-center justify-center rounded-2xl bg-[#E9F4EC] dark:bg-[#16834A]/25 text-[#123D2A] dark:text-[#8BCB55]">
                <ScanFace className="h-7 w-7" />
              </div>
              <h2 className="font-heading text-xl font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
                Awaiting Skin Image & Confirmation
              </h2>
              <p className="mx-auto max-w-md text-xs leading-relaxed text-[#62756B] dark:text-[#A8C2AE]">
                Select or capture an image, choose the affected area, and check the non-diagnostic
                confirmation box to review visual patterns and Ayurvedic precautions.
              </p>
            </div>
          )}

          {result && (
            <div className="space-y-5">
              {/* Primary Screening Result */}
              <div className="ayur-card p-6 space-y-4">
                {(result.oodWarning || result.uncertaintyNote || result.isUncertain) && (
                  <div className="flex items-start gap-2.5 rounded-2xl border border-[#C9A44C]/45 bg-[#F8F6ED] dark:bg-[#123D2A] p-3.5 text-xs text-[#123D2A] dark:text-[#F8F6ED]">
                    <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0 text-[#C9A44C]" />
                    <span>
                      {result.oodWarning ||
                        result.uncertaintyNote ||
                        'Model confidence is limited; treat as uncertain and consult a healthcare provider.'}
                    </span>
                  </div>
                )}

                <div className="flex flex-wrap items-start justify-between gap-3">
                  <div>
                    <div className="text-[11px] font-semibold uppercase tracking-wider text-[#16834A] dark:text-[#8BCB55]">
                      Screening Category · {affectedArea}
                    </div>
                    <h2 className="mt-1 font-heading text-2xl font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
                      {topPred ? topPred.condition_name : 'No Confident Match'}
                    </h2>
                    {topPred?.clinical_group && (
                      <p className="text-xs text-[#62756B] dark:text-[#A8C2AE]">
                        Group: {topPred.clinical_group}
                      </p>
                    )}
                  </div>

                  {topPred && (
                    <span className="rounded-full bg-[#123D2A] px-3.5 py-1 text-xs font-semibold text-[#C9A44C]">
                      {Math.round(topPred.confidence * 100)}% Model Score
                    </span>
                  )}
                </div>

                {/* Top Model Candidates */}
                {result.predictions.length > 0 && (
                  <div className="grid grid-cols-1 sm:grid-cols-3 gap-2.5">
                    {result.predictions.slice(0, 3).map((pred, idx) => (
                      <div
                        key={`${pred.condition_label}-${idx}`}
                        className="rounded-2xl glass-level-1 px-3.5 py-2.5 text-xs"
                      >
                        <div className="flex items-center justify-between gap-1 font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
                          <span className="truncate">#{idx + 1} {pred.condition_name}</span>
                          <span className="text-[#16834A] dark:text-[#8BCB55]">
                            {Math.round(pred.confidence * 100)}%
                          </span>
                        </div>
                        <div className="mt-1 text-[11px] text-[#62756B] dark:text-[#A8C2AE] line-clamp-2">
                          {pred.typical_visible_features || 'No visible feature summary returned.'}
                        </div>
                      </div>
                    ))}
                  </div>
                )}

                {/* Observations / Multi-Agent Reasoning */}
                {result.answer && (
                  <div className="rounded-2xl glass-level-1 p-4 space-y-1.5 text-xs leading-relaxed text-[#1E2E26] dark:text-[#F8F6ED]/90">
                    <div className="font-semibold text-[#0B3B2B] dark:text-[#8BCB55]">
                      Visual Observations & Reasoning
                    </div>
                    <FormattedAnswer text={result.answer} />
                  </div>
                )}

                {/* Action Row */}
                <div className="flex flex-wrap gap-2.5 pt-1">
                  <button
                    type="button"
                    onClick={() =>
                      navigate(
                        `/assistant?prompt=${encodeURIComponent(
                          `Discuss safe precautions and classical Ayurvedic botanical context for skin observation (${topPred?.condition_name || affectedArea})`
                        )}`
                      )
                    }
                    className="inline-flex items-center gap-1.5 rounded-xl bg-[#123D2A] px-4 py-2 text-xs font-semibold text-white hover:bg-[#0B3B2B]"
                  >
                    <BrainCircuit className="h-3.5 w-3.5 text-[#C9A44C]" />
                    Discuss in Ask AUSHIQ
                  </button>
                  <button
                    type="button"
                    onClick={handleGenerateReport}
                    className="inline-flex items-center gap-1.5 rounded-xl glass-level-1 px-4 py-2 text-xs font-semibold text-[#123D2A] dark:text-[#F8F6ED]"
                  >
                    <FilePlus className="h-3.5 w-3.5 text-[#16834A] dark:text-[#8BCB55]" />
                    Generate Report
                  </button>
                </div>
              </div>

              {/* Follow-Up Questions */}
              {result.followUpQuestions.length > 0 && (
                <div className="ayur-card p-5 space-y-3">
                  <div className="flex items-center gap-2">
                    <HelpCircle className="h-4 w-4 text-[#C9A44C]" />
                    <h3 className="font-heading text-base font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
                      Helpful Follow-Up Context
                    </h3>
                  </div>
                  <ul className="space-y-1.5 text-xs text-[#1E2E26] dark:text-[#F8F6ED]">
                    {result.followUpQuestions.map((q) => (
                      <li key={q} className="flex items-start gap-2">
                        <span className="mt-1.5 h-1.5 w-1.5 rounded-full bg-[#C9A44C] shrink-0" />
                        <span>{q}</span>
                      </li>
                    ))}
                  </ul>
                </div>
              )}

              {/* Evidence-Supported Botanical References + Precautions */}
              <div className="grid grid-cols-1 md:grid-cols-2 gap-5">
                <div className="ayur-card p-5 space-y-3">
                  <div className="flex items-center gap-2">
                    <Sprout className="h-4 w-4 text-[#16834A] dark:text-[#8BCB55]" />
                    <h3 className="font-heading text-base font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
                      Traditional Botanical Context
                    </h3>
                  </div>
                  {result.relatedPlants.length === 0 ? (
                    <p className="text-xs text-[#62756B] dark:text-[#A8C2AE]">
                      No specific plant mapping returned. Add observations or use Ask AUSHIQ for
                      classical monograph context.
                    </p>
                  ) : (
                    <div className="space-y-2">
                      {result.relatedPlants.slice(0, 4).map((p, idx) => (
                        <div key={`${p.plantId || p.commonName}-${idx}`} className="rounded-2xl glass-level-1 p-3 text-xs">
                          <div className="flex items-center justify-between gap-2 font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
                            <span>{p.commonName || p.scientificName || 'Recorded Botanical'}</span>
                            <button
                              type="button"
                              onClick={() => navigate('/knowledge-base')}
                              className="inline-flex items-center gap-1 text-[11px] text-[#16834A] dark:text-[#8BCB55] hover:underline"
                            >
                              <BookOpen className="h-3 w-3" />
                              View
                            </button>
                          </div>
                          {p.rationale && (
                            <p className="mt-1 text-[11px] text-[#62756B] dark:text-[#A8C2AE]">
                              {p.rationale}
                            </p>
                          )}
                        </div>
                      ))}
                    </div>
                  )}
                </div>

                <div className="ayur-card p-5 space-y-3">
                  <div className="flex items-center gap-2">
                    <ShieldAlert className="h-4 w-4 text-[#C9A44C]" />
                    <h3 className="font-heading text-base font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
                      Safety Precautions
                    </h3>
                  </div>
                  <ul className="space-y-1.5 text-xs text-[#1E2E26] dark:text-[#F8F6ED]">
                    {result.precautions.map((p) => (
                      <li key={p} className="flex items-start gap-2">
                        <span className="mt-1.5 h-1.5 w-1.5 rounded-full bg-[#C9A44C] shrink-0" />
                        <span>{p}</span>
                      </li>
                    ))}
                  </ul>
                </div>
              </div>
            </div>
          )}
        </section>
      </div>
    </div>
  );
};
