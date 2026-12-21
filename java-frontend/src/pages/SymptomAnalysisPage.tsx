import React, { useEffect, useMemo, useState } from 'react';
import { useSearchParams } from 'react-router-dom';
import { AnimatePresence, LayoutGroup, motion } from 'motion/react';
import {
  Activity,
  AlertTriangle,
  BookmarkCheck,
  BrainCircuit,
  CheckCircle2,
  FilePlus,
  Info,
  Loader2,
  Search,
  X,
} from 'lucide-react';
import { BackendStatusNotice } from '../components/common/BackendStatusNotice';
import { useApp } from '../context/AppContext';
import { SYMPTOM_OPTIONS } from '../data/knowledgeBase';
import { ApiRequestError } from '../services/apiClient';
import { ayurvedaApi } from '../services/ayurvedaApi';
import type { SymptomAnalysisResult, SymptomCategory } from '../types/ayurveda';
import { getLocalizedStrings, localizeCategory } from '../utils/i18n';

const CATEGORIES: ('All' | SymptomCategory)[] = [
  'All',
  'Digestive',
  'Respiratory',
  'Skin',
  'General Wellness',
  'Musculoskeletal',
  'Neurological',
];

const DURATIONS = ['1–3 days', '1–2 weeks', '2–4 weeks', '1+ month (Chronic)'];
const SEVERITIES = ['Mild', 'Moderate', 'Pronounced'];

export const SymptomAnalysisPage: React.FC = () => {
  const [searchParams] = useSearchParams();
  const { addReport, userProfile } = useApp();
  const lang = userProfile.preferences.language;
  const strings = getLocalizedStrings(lang);

  const [query, setQuery] = useState('');
  const [activeCategory, setActiveCategory] = useState<'All' | SymptomCategory>('All');
  const [selectedSymptoms, setSelectedSymptoms] = useState<string[]>([
    'Bloating & Gas',
    'Mental Stress & Tension',
  ]);
  const [duration, setDuration] = useState(DURATIONS[1]);
  const [severity, setSeverity] = useState(SEVERITIES[0]);
  const [observations, setObservations] = useState('');

  const [isAnalyzing, setIsAnalyzing] = useState(false);
  const [result, setResult] = useState<SymptomAnalysisResult | null>(null);
  const [errorState, setErrorState] = useState<{ endpoint: string; message: string } | null>(
    null
  );
  const [feedback, setFeedback] = useState<string | null>(null);

  useEffect(() => {
    const preselect = searchParams.get('select');
    if (preselect) {
      setSelectedSymptoms((prev) => (prev.includes(preselect) ? prev : [...prev, preselect]));
    }
  }, [searchParams]);

  const filteredSymptoms = useMemo(() => {
    const q = query.trim().toLowerCase();
    return SYMPTOM_OPTIONS.filter((opt) => {
      const catOk = activeCategory === 'All' || opt.category === activeCategory;
      const textOk = !q || opt.label.toLowerCase().includes(q);
      return catOk && textOk;
    });
  }, [query, activeCategory]);

  const toggleSymptom = (label: string) => {
    setSelectedSymptoms((prev) =>
      prev.includes(label) ? prev.filter((item) => item !== label) : [...prev, label]
    );
    setFeedback(null);
  };

  const handleAnalyze = async () => {
    if (selectedSymptoms.length === 0) return;
    setIsAnalyzing(true);
    setErrorState(null);
    setResult(null);
    setFeedback(null);

    try {
      const apiLang = lang === 'Telugu' ? 'te' : lang === 'Hindi' ? 'hi' : 'en';
      const apiRes = await ayurvedaApi.analyzeSymptoms({
        symptoms: selectedSymptoms,
        duration,
        severity,
        observations,
        language: apiLang,
      });
      setResult(apiRes);
    } catch (err) {
      const endpoint =
        err instanceof ApiRequestError
          ? `${err.method} ${err.endpoint}`
          : 'POST /api/symptoms/analyze';
      setErrorState({
        endpoint,
        message:
          err instanceof Error
            ? err.message
            : 'Symptom analysis service is currently unreachable.',
      });
    } finally {
      setIsAnalyzing(false);
    }
  };

  const buildSamplePreview = (): SymptomAnalysisResult => ({
    summary: `Educational overview for ${selectedSymptoms.join(', ')} (${severity.toLowerCase()} intensity over ${duration}). Classical Ayurvedic frameworks examine digestive Agni balance, lifestyle rhythm, and doshic tendencies.`,
    ayurvedicConcepts: [
      'Agni (Digestive & Metabolic Fire) modulation',
      'Vata-Pitta equilibrium in nervous & digestive pathways',
      'Dinacharya (consistent daily nourishment & rest cycle)',
    ],
    doshaInformation:
      'Selected patterns are traditionally associated with Vata irregularity (stress, bloating, restlessness) sometimes accompanied by mild Pitta or Kapha stagnation depending on dietary timing.',
    relatedPlants: [
      {
        name: 'Ginger (Shunthi / Ardraka)',
        scientificName: 'Zingiber officinale',
        rationale: 'Traditionally used in Ayurveda to kindle Agni and ease occasional bloating.',
      },
      {
        name: 'Ashwagandha',
        scientificName: 'Withania somnifera',
        rationale: 'Revered Balya Rasayana supporting stress resilience and restful sleep.',
      },
      {
        name: 'Brahmi',
        scientificName: 'Bacopa monnieri',
        rationale: 'Classical Medhya herb associated with calm cognitive focus.',
      },
    ],
    traditionalApplications: [
      'Warm herbal infusions (Phanta) sipped between meals rather than cold beverages',
      'Mindful evening routine with warm spiced milk or calming herbal teas',
      'Light, freshly cooked seasonal meals tailored to digestive comfort',
    ],
    supportingReferences: [
      'Charaka Samhita — Sutra Sthana (Agni & Dosha Principles)',
      'Ashtanga Hridaya — Dinacharya Adhyaya',
    ],
    precautions: [
      'Educational insights only — not a medical diagnosis or treatment plan.',
      'Seek qualified healthcare evaluation for persistent, severe, or worsening symptoms.',
    ],
    isSamplePreview: true,
  });

  const handleSaveOrReport = (kind: 'save' | 'report') => {
    if (!result) return;
    const created = addReport({
      title: `Symptom Wellness Brief (${selectedSymptoms[0]})`,
      type: 'Symptom Analysis',
      subject: selectedSymptoms.join(', '),
      status: kind === 'save' ? 'Saved' : 'Completed',
      confidenceOrScore: `${severity} · ${duration}`,
      summary: result.summary,
      details: {
        Symptoms: selectedSymptoms,
        Duration: duration,
        Severity: severity,
        'Dosha Context': result.doshaInformation,
        'Related Plants': result.relatedPlants.map((p) => p.name),
        Precautions: result.precautions,
      },
    });
    setFeedback(
      kind === 'save'
        ? `Analysis saved (${created.id}).`
        : `Generated report ${created.id} in Previous Reports.`
    );
  };

  return (
    <div className="space-y-6 animate-fade-slide">
      {/* Header */}
      <div className="flex flex-col gap-3 lg:flex-row lg:items-end lg:justify-between">
        <div>
          <span className="inline-flex items-center gap-1.5 rounded-full bg-[#E8EFE5] px-3 py-1 text-[11px] font-semibold text-[#183D32]">
            <Activity className="h-3.5 w-3.5" />
            {strings.symptomBadge}
          </span>
          <h1 className="mt-2 font-heading text-3xl sm:text-4xl font-light tracking-tight text-[#26332D]">
            {strings.symptomTitle}
          </h1>
          <p className="mt-1.5 text-sm text-[#77877C]">
            {strings.symptomSubtitle}
          </p>
        </div>

        <div className="inline-flex items-center gap-2 rounded-2xl bg-[#F7F5ED] px-4 py-2.5 text-xs text-[#183D32] border border-[#183D32]/8">
          <Info className="h-4 w-4 shrink-0 text-[#397A5B]" />
          <span>{strings.educationalDisclaimer}</span>
        </div>
      </div>

      <div className="grid grid-cols-1 lg:grid-cols-12 gap-6 items-start">
        {/* Left: Symptom Selector */}
        <section className="lg:col-span-5 ayur-card bg-white p-6 space-y-5">
          {/* Search */}
          <div className="flex items-center rounded-full bg-[#F7F5ED] border border-[#183D32]/10 px-4 py-2.5">
            <Search className="h-4 w-4 text-[#77877C] shrink-0" />
            <input
              type="text"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder={strings.symptomSearchPlaceholder}
              className="ml-2.5 w-full bg-transparent text-xs text-[#26332D] placeholder:text-[#77877C] focus:outline-none"
            />
          </div>

          {/* Category Filters */}
          <LayoutGroup id="sym-cat-morph">
            <div className="flex flex-wrap gap-1.5">
              {CATEGORIES.map((cat) => {
                const isActive = activeCategory === cat;
                return (
                  <button
                    key={cat}
                    type="button"
                    onClick={() => setActiveCategory(cat)}
                    className={`relative rounded-full px-3 py-1.5 text-[11px] font-medium transition-colors ${
                      isActive ? 'text-white' : 'bg-[#F7F5ED] text-[#26332D] hover:bg-[#E8EFE5]'
                    }`}
                  >
                    {isActive && (
                      <motion.span
                        layoutId="sym-cat-pill"
                        transition={{ type: 'spring', stiffness: 460, damping: 20 }}
                        className="absolute inset-0 rounded-full bg-[#183D32]"
                      />
                    )}
                    <span className="relative z-10">{localizeCategory(cat, lang)}</span>
                  </button>
                );
              })}
            </div>
          </LayoutGroup>

          {/* Symptom Selection List */}
          <div>
            <div className="mb-2 text-xs font-semibold text-[#26332D]">
              {strings.selectSymptomsLabel}
            </div>
            <div className="flex flex-wrap gap-2 max-h-48 overflow-y-auto pr-1">
              {filteredSymptoms.map((sym) => {
                const selected = selectedSymptoms.includes(sym.label);
                return (
                  <button
                    key={sym.id}
                    type="button"
                    onClick={() => toggleSymptom(sym.label)}
                    className={`rounded-full px-3 py-1.5 text-xs transition ${
                      selected
                        ? 'bg-[#C2A36C] font-semibold text-[#183D32]'
                        : 'bg-[#F7F5ED] border border-[#183D32]/10 text-[#26332D] hover:bg-[#E8EFE5]/60'
                    }`}
                  >
                    {sym.label}
                  </button>
                );
              })}
            </div>
          </div>

          {/* Selected Symptoms Chips */}
          <div>
            <div className="mb-2 flex items-center justify-between text-xs">
              <span className="font-semibold text-[#26332D]">
                {strings.selectedCount} ({selectedSymptoms.length})
              </span>
              {selectedSymptoms.length > 0 && (
                <button
                  type="button"
                  onClick={() => setSelectedSymptoms([])}
                  className="text-[11px] text-[#77877C] hover:text-[#183D32]"
                >
                  {strings.clearAll}
                </button>
              )}
            </div>
            {selectedSymptoms.length === 0 ? (
              <p className="rounded-2xl bg-[#F7F5ED] px-3.5 py-2.5 text-xs text-[#77877C]">
                {strings.selectPromptEmpty}
              </p>
            ) : (
              <motion.div layout className="flex flex-wrap gap-1.5">
                <AnimatePresence mode="popLayout">
                  {selectedSymptoms.map((label) => (
                    <motion.span
                      key={label}
                      layout
                      initial={{ opacity: 0, scale: 0.75 }}
                      animate={{ opacity: 1, scale: 1 }}
                      exit={{ opacity: 0, scale: 0.75 }}
                      transition={{ type: 'spring', stiffness: 440, damping: 19 }}
                      className="inline-flex items-center gap-1.5 rounded-full bg-[#183D32] px-3 py-1 text-xs font-medium text-white"
                    >
                      {label}
                      <button
                        type="button"
                        onClick={() => toggleSymptom(label)}
                        aria-label={`Remove ${label}`}
                        className="hover:text-[#C2A36C]"
                      >
                        <X className="h-3 w-3" />
                      </button>
                    </motion.span>
                  ))}
                </AnimatePresence>
              </motion.div>
            )}
          </div>

          {/* Duration & Severity */}
          <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
            <div>
              <label className="mb-1.5 block text-xs font-semibold text-[#26332D]">
                {strings.durationLabel}
              </label>
              <select
                value={duration}
                onChange={(e) => setDuration(e.target.value)}
                className="w-full rounded-2xl border border-[#183D32]/12 bg-[#F7F5ED] px-3.5 py-2.5 text-xs text-[#26332D] focus:outline-none focus:ring-2 focus:ring-[#397A5B]/25"
              >
                {DURATIONS.map((d) => (
                  <option key={d} value={d}>
                    {d}
                  </option>
                ))}
              </select>
            </div>
            <div>
              <label className="mb-1.5 block text-xs font-semibold text-[#26332D]">
                {strings.severityLabel}
              </label>
              <LayoutGroup id="sym-sev-morph">
                <div className="flex gap-1.5">
                  {SEVERITIES.map((sev) => {
                    const isActive = severity === sev;
                    return (
                      <button
                        key={sev}
                        type="button"
                        onClick={() => setSeverity(sev)}
                        className={`relative flex-1 rounded-2xl py-2.5 text-xs font-medium transition-colors ${
                          isActive
                            ? 'text-[#183D32]'
                            : 'bg-[#F7F5ED] text-[#77877C] hover:text-[#26332D]'
                        }`}
                      >
                        {isActive && (
                          <motion.span
                            layoutId="sym-sev-pill"
                            transition={{ type: 'spring', stiffness: 460, damping: 20 }}
                            className="absolute inset-0 rounded-2xl bg-[#E8EFE5] ring-1 ring-[#397A5B]/30"
                          />
                        )}
                        <span className="relative z-10">{sev}</span>
                      </button>
                    );
                  })}
                </div>
              </LayoutGroup>
            </div>
          </div>

          {/* Additional Observations */}
          <div>
            <label className="mb-1.5 block text-xs font-semibold text-[#26332D]">
              {strings.observationsLabel}
            </label>
            <textarea
              rows={3}
              value={observations}
              onChange={(e) => setObservations(e.target.value)}
              placeholder={strings.observationsPlaceholder}
              className="w-full rounded-2xl border border-[#183D32]/12 bg-[#F7F5ED] p-3.5 text-xs text-[#26332D] placeholder:text-[#77877C] focus:outline-none focus:ring-2 focus:ring-[#397A5B]/25"
            />
          </div>

          <button
            type="button"
            disabled={selectedSymptoms.length === 0 || isAnalyzing}
            onClick={() => void handleAnalyze()}
            className="inline-flex w-full items-center justify-center gap-2 rounded-full bg-[#183D32] px-6 py-3.5 text-sm font-medium text-white transition hover:bg-[#397A5B] disabled:opacity-45"
          >
            {isAnalyzing ? (
              <>
                <Loader2 className="h-4 w-4 animate-spin" />
                {strings.evaluatingContext}
              </>
            ) : (
              <>
                <BrainCircuit className="h-4 w-4 text-[#C9A44C]" />
                {strings.analyzeSymptomsBtn}
              </>
            )}
          </button>
        </section>

        {/* Right: Results */}
        <section className="lg:col-span-7 space-y-4">
          {errorState && (
            <BackendStatusNotice
              endpoint={errorState.endpoint}
              errorMessage={errorState.message}
              onRetry={() => void handleAnalyze()}
              onLoadSample={() => {
                setErrorState(null);
                setResult(buildSamplePreview());
              }}
            />
          )}

          {!result && !errorState && !isAnalyzing && (
            <div className="ayur-card bg-white/85 p-8 text-center flex flex-col items-center justify-center min-h-[420px]">
              <div className="flex h-16 w-16 items-center justify-center rounded-3xl bg-[#E8EFE5] text-[#183D32]">
                <Activity className="h-7 w-7" />
              </div>
              <h3 className="mt-4 font-heading text-xl font-medium text-[#26332D]">
                {strings.symptomEmptyTitle}
              </h3>
              <p className="mt-2 max-w-md text-sm text-[#77877C]">
                {strings.symptomEmptyDesc}
              </p>
            </div>
          )}

          {result && (
            <div className="space-y-4 animate-fade-slide">
              {result.isSamplePreview && (
                <div className="flex items-center gap-2 rounded-2xl bg-[#F7F5ED] px-4 py-2.5 text-xs text-[#183D32]">
                  <AlertTriangle className="h-4 w-4 shrink-0 text-amber-600" />
                  <span>
                    Showing <strong>Sample Reference Preview</strong> while Java backend{' '}
                    <code>POST /api/symptoms/analyze</code> is offline.
                  </span>
                </div>
              )}

              {feedback && (
                <div className="flex items-center gap-2 rounded-2xl bg-[#E8EFE5] px-4 py-2.5 text-xs font-medium text-[#183D32]">
                  <CheckCircle2 className="h-4 w-4 shrink-0" />
                  <span>{feedback}</span>
                </div>
              )}

              <div className="ayur-card bg-white p-6">
                <div className="flex flex-wrap items-center justify-between gap-3">
                  <h2 className="font-heading text-xl font-semibold text-[#26332D]">
                    {strings.symptomSummary}
                  </h2>
                  <div className="flex flex-wrap gap-2">
                    <button
                      type="button"
                      onClick={() => handleSaveOrReport('save')}
                      className="inline-flex items-center gap-1.5 rounded-full bg-[#E8EFE5] px-3.5 py-1.5 text-xs font-medium text-[#183D32] hover:bg-[#C2A36C]"
                    >
                      <BookmarkCheck className="h-3.5 w-3.5" />
                      {strings.saveBtn}
                    </button>
                    <button
                      type="button"
                      onClick={() => handleSaveOrReport('report')}
                      className="inline-flex items-center gap-1.5 rounded-full bg-[#183D32] px-3.5 py-1.5 text-xs font-medium text-white hover:bg-[#397A5B]"
                    >
                      <FilePlus className="h-3.5 w-3.5" />
                      {strings.generateReport}
                    </button>
                  </div>
                </div>
                <p className="mt-3 text-sm leading-relaxed text-[#26332D]/85">
                  {result.summary}
                </p>

                <div className="mt-4 rounded-2xl bg-[#F7F5ED] p-4">
                  <div className="text-xs font-semibold text-[#183D32]">
                    {strings.doshaInfoTitle}
                  </div>
                  <p className="mt-1 text-xs leading-relaxed text-[#26332D]/85">
                    {result.doshaInformation}
                  </p>
                </div>
              </div>

              <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
                <div className="ayur-card bg-white p-5">
                  <h3 className="font-heading text-sm font-semibold text-[#26332D]">
                    {strings.relevantConcepts}
                  </h3>
                  <ul className="mt-2.5 space-y-2 text-xs text-[#26332D]/85">
                    {result.ayurvedicConcepts.map((c) => (
                      <li key={c} className="flex items-start gap-2">
                        <span className="mt-1.5 h-1.5 w-1.5 rounded-full bg-[#397A5B] shrink-0" />
                        <span>{c}</span>
                      </li>
                    ))}
                  </ul>
                </div>

                <div className="ayur-card bg-[#E8EFE5]/45 p-5">
                  <h3 className="font-heading text-sm font-semibold text-[#183D32]">
                    {strings.traditionalAppsTitle}
                  </h3>
                  <ul className="mt-2.5 space-y-2 text-xs text-[#26332D]">
                    {result.traditionalApplications.map((app) => (
                      <li key={app} className="flex items-start gap-2">
                        <span className="mt-1.5 h-1.5 w-1.5 rounded-full bg-[#183D32] shrink-0" />
                        <span>{app}</span>
                      </li>
                    ))}
                  </ul>
                </div>
              </div>

              <div className="ayur-card bg-white p-6">
                <h3 className="font-heading text-base font-semibold text-[#26332D]">
                  {strings.relatedMedicinalPlants}
                </h3>
                <div className="mt-3 grid grid-cols-1 sm:grid-cols-3 gap-3">
                  {result.relatedPlants.map((p) => (
                    <div
                      key={p.name}
                      className="rounded-2xl bg-[#F7F5ED] border border-[#183D32]/8 p-3.5"
                    >
                      <div className="text-xs font-semibold text-[#183D32]">{p.name}</div>
                      <div className="text-[11px] italic text-[#77877C]">
                        {p.scientificName}
                      </div>
                      <p className="mt-1.5 text-[11px] leading-relaxed text-[#26332D]/80">
                        {p.rationale}
                      </p>
                    </div>
                  ))}
                </div>
              </div>

              <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
                <div className="ayur-card bg-white p-5">
                  <h3 className="font-heading text-sm font-semibold text-[#26332D]">
                    {strings.supportingReferences}
                  </h3>
                  <ul className="mt-2 space-y-1 text-xs text-[#77877C]">
                    {result.supportingReferences.map((ref) => (
                      <li key={ref}>• {ref}</li>
                    ))}
                  </ul>
                </div>
                <div className="ayur-card bg-[#F7F5ED] p-5">
                  <h3 className="font-heading text-sm font-semibold text-[#183D32]">
                    {strings.educationalPrecautions}
                  </h3>
                  <ul className="mt-2 space-y-1 text-xs text-[#26332D]/85">
                    {result.precautions.map((pre) => (
                      <li key={pre}>• {pre}</li>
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
