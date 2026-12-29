import React, { useEffect, useMemo, useState } from 'react';
import { useNavigate, useSearchParams } from 'react-router-dom';
import { AnimatePresence, motion } from 'motion/react';
import {
  Activity,
  AlertTriangle,
  ArrowLeft,
  ArrowRight,
  BookmarkCheck,
  BookOpen,
  CheckCircle2,
  ClipboardList,
  FilePlus,
  Info,
  Loader2,
  MessageSquareText,
  Search,
  ShieldAlert,
  Sprout,
  X,
} from 'lucide-react';
import { BackendStatusNotice } from '../components/common/BackendStatusNotice';
import {
  DoshaBalanceDiagram,
  PathwayFlowDiagram,
  ResearchSearchLinks,
} from '../components/common/BotanicalDiagrams';
import { useApp } from '../context/AppContext';
import { SYMPTOM_PROFILES, type SymptomProfile } from '../data/symptomsCatalog';
import { ApiRequestError } from '../services/apiClient';
import { ayurvedaApi } from '../services/ayurvedaApi';
import type { SymptomAnalysisResult, SymptomCategory } from '../types/ayurveda';
import { localizeCategory } from '../utils/i18n';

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

export const ExploreSymptomsPage: React.FC = () => {
  const navigate = useNavigate();
  const [searchParams, setSearchParams] = useSearchParams();
  const { addReport, knowledgePlants, userProfile } = useApp();
  const lang = userProfile.preferences.language;

  const [mode, setMode] = useState<'browse' | 'check'>('browse');
  const [query, setQuery] = useState('');
  const [activeCategory, setActiveCategory] = useState<'All' | SymptomCategory>('All');
  const [selectedSymptomId, setSelectedSymptomId] = useState<string | null>(null);

  // Multi-symptom lookup state (preserves every detail from previous Symptom Analysis)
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
    const symptomParam = searchParams.get('symptom');
    const selectParam = searchParams.get('select');
    if (symptomParam) {
      setSelectedSymptomId(symptomParam);
      setMode('browse');
      return;
    }
    if (selectParam) {
      const match = SYMPTOM_PROFILES.find(
        (s) =>
          s.id === selectParam.toLowerCase() ||
          s.label.toLowerCase() === selectParam.toLowerCase() ||
          s.label.toLowerCase().includes(selectParam.toLowerCase())
      );
      if (match) {
        setSelectedSymptomId(match.id);
        setMode('browse');
      } else {
        setSelectedSymptoms((prev) => (prev.includes(selectParam) ? prev : [...prev, selectParam]));
        setMode('check');
      }
    }
  }, [searchParams]);

  const selectedSymptom: SymptomProfile | null = useMemo(
    () => SYMPTOM_PROFILES.find((s) => s.id === selectedSymptomId) || null,
    [selectedSymptomId]
  );

  const filteredProfiles = useMemo(() => {
    const q = query.trim().toLowerCase();
    return SYMPTOM_PROFILES.filter((item) => {
      const catOk = activeCategory === 'All' || item.category === activeCategory;
      const textOk =
        !q ||
        item.label.toLowerCase().includes(q) ||
        item.sanskritTerm.toLowerCase().includes(q) ||
        item.category.toLowerCase().includes(q) ||
        item.summary.toLowerCase().includes(q) ||
        item.doshaTendency.toLowerCase().includes(q) ||
        item.ayurvedicConcepts.some((c) => c.toLowerCase().includes(q));
      return catOk && textOk;
    });
  }, [query, activeCategory]);

  const openSymptom = (id: string) => {
    setSelectedSymptomId(id);
    setSearchParams({ symptom: id });
  };

  const closeSymptom = () => {
    setSelectedSymptomId(null);
    setSearchParams({});
  };

  const toggleMultiSymptom = (label: string) => {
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
            : 'Symptom reference service is currently unreachable.',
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

  const handleSaveProfileReport = (profile: SymptomProfile) => {
    const relatedNames = profile.relatedPlantIds
      .map((id) => knowledgePlants.find((p) => p.id === id)?.commonName || id)
      .filter(Boolean);
    const created = addReport({
      title: `Symptom Guide: ${profile.label}`,
      type: 'Symptom Analysis',
      subject: profile.label,
      status: 'Saved',
      confidenceOrScore: profile.category,
      summary: profile.summary,
      details: {
        'Sanskrit Term': profile.sanskritTerm,
        Category: profile.category,
        'Dosha Tendency': profile.doshaTendency,
        'Agni Context': profile.agniContext,
        'Related Plants': relatedNames,
        Precautions: profile.precautions,
      },
    });
    setFeedback(`Saved reference note ${created.id} to Reports.`);
    window.setTimeout(() => setFeedback(null), 3500);
  };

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
        ? `Summary saved (${created.id}).`
        : `Generated report ${created.id} in Reports.`
    );
  };

  // Detail View for a single Symptom Profile
  if (mode === 'browse' && selectedSymptom) {
    const relatedPlants = selectedSymptom.relatedPlantIds
      .map((id) => knowledgePlants.find((p) => p.id === id))
      .filter((p): p is NonNullable<typeof p> => Boolean(p));

    return (
      <div className="space-y-5 animate-fade-slide">
        <button
          type="button"
          onClick={closeSymptom}
          className="inline-flex items-center gap-2 rounded-[10px] border border-[#123D2A]/16 dark:border-[#A8C2AE]/24 bg-white dark:bg-[#103828] px-3.5 py-2 text-xs font-medium text-[#123D2A] dark:text-[#F8F6ED] hover:border-[#16834A]/50"
        >
          <ArrowLeft className="h-3.5 w-3.5" />
          Back to Explore Symptoms
        </button>

        {feedback && (
          <div className="flex items-center gap-2 rounded-[10px] border border-[#16834A]/35 bg-[#E9F4EC] dark:bg-[#16834A]/25 px-4 py-2.5 text-xs font-medium text-[#123D2A] dark:text-[#F8F6ED]">
            <CheckCircle2 className="h-4 w-4 text-[#16834A] dark:text-[#8BCB55]" />
            <span>{feedback}</span>
          </div>
        )}

        {/* Symptom Hero Card */}
        <section className="ayur-card p-6 sm:p-7 space-y-5">
          <div className="flex flex-col md:flex-row gap-6 items-start">
            <img
              src={selectedSymptom.imageUrl}
              alt={selectedSymptom.label}
              className="h-44 w-full md:w-56 rounded-[12px] object-cover border border-[#123D2A]/14 shrink-0 bg-[#F6F8F5]"
            />
            <div className="flex-1 min-w-0 space-y-3">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="flex flex-wrap items-center gap-2">
                  <span className="rounded-[8px] border border-[#123D2A]/14 dark:border-[#A8C2AE]/24 bg-[#F6F8F5] dark:bg-[#0D3324] px-2.5 py-1 text-xs font-semibold text-[#123D2A] dark:text-[#8BCB55]">
                    {selectedSymptom.category}
                  </span>
                  <span className="rounded-[8px] border border-[#C9A44C]/35 bg-[#FDF7EC] dark:bg-[#2F2614] px-2.5 py-1 text-xs font-medium text-[#7C5A1E] dark:text-[#E7B567]">
                    {selectedSymptom.sanskritTerm}
                  </span>
                </div>

                <div className="flex flex-wrap gap-2">
                  <button
                    type="button"
                    onClick={() => handleSaveProfileReport(selectedSymptom)}
                    className="inline-flex items-center gap-1.5 rounded-[10px] border border-[#123D2A]/16 dark:border-[#A8C2AE]/24 bg-[#F6F8F5] dark:bg-[#0D3324] px-3 py-1.5 text-xs font-medium text-[#123D2A] dark:text-[#F8F6ED] hover:border-[#16834A]/50"
                  >
                    <FilePlus className="h-3.5 w-3.5 text-[#16834A] dark:text-[#8BCB55]" />
                    Save to Reports
                  </button>
                  <button
                    type="button"
                    onClick={() => {
                      setSelectedSymptoms((prev) =>
                        prev.includes(selectedSymptom.label) ? prev : [...prev, selectedSymptom.label]
                      );
                      setMode('check');
                    }}
                    className="inline-flex items-center gap-1.5 rounded-[10px] bg-[#123D2A] dark:bg-[#16834A] px-3 py-1.5 text-xs font-medium text-white hover:bg-[#0B3B2B]"
                  >
                    <ClipboardList className="h-3.5 w-3.5" />
                    Multi-Symptom Check
                  </button>
                </div>
              </div>

              <div>
                <h1 className="font-heading text-3xl font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
                  {selectedSymptom.label}
                </h1>
                <p className="mt-2 max-w-3xl text-sm leading-relaxed text-[#26332D] dark:text-[#D7E5DA]">
                  {selectedSymptom.summary}
                </p>
              </div>
            </div>
          </div>

          <PathwayFlowDiagram
            title="Ayurvedic Concept Pathway"
            steps={[
              { label: 'Dosha Context', value: selectedSymptom.doshaTendency },
              { label: 'Agni / Tissue', value: selectedSymptom.agniContext },
              {
                label: 'Key Herbs',
                value: relatedPlants.map((p) => p.commonName.split(' (')[0]).join(', ') || 'See below',
              },
              {
                label: 'Primary Source',
                value: selectedSymptom.references[0]?.split('—')[0]?.trim() || 'Classical Text',
              },
            ]}
          />
        </section>

        {/* Dosha Diagram */}
        <DoshaBalanceDiagram
          title="Associated Dosha Pattern"
          subtitle={selectedSymptom.doshaTendency}
          effects={selectedSymptom.doshaEffects}
        />

        {/* Classical Concepts & Traditional Applications */}
        <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
          <div className="ayur-card p-5 space-y-3">
            <h2 className="font-heading text-base font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
              Classical Ayurvedic Concepts
            </h2>
            <ul className="space-y-2 text-xs leading-relaxed text-[#26332D] dark:text-[#D7E5DA]">
              {selectedSymptom.ayurvedicConcepts.map((c) => (
                <li key={c} className="flex items-start gap-2">
                  <span className="mt-1.5 h-1.5 w-1.5 rounded-full bg-[#16834A] dark:bg-[#8BCB55] shrink-0" />
                  <span>{c}</span>
                </li>
              ))}
            </ul>
          </div>

          <div className="ayur-card p-5 space-y-3">
            <h2 className="font-heading text-base font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
              Traditional Applications &amp; Daily Routine
            </h2>
            <ul className="space-y-2 text-xs leading-relaxed text-[#26332D] dark:text-[#D7E5DA]">
              {[...selectedSymptom.traditionalApplications, ...selectedSymptom.lifestyleGuidance].map(
                (app) => (
                  <li key={app} className="flex items-start gap-2">
                    <span className="mt-1.5 h-1.5 w-1.5 rounded-full bg-[#123D2A] dark:bg-[#C9A44C] shrink-0" />
                    <span>{app}</span>
                  </li>
                )
              )}
            </ul>
          </div>
        </div>

        {/* Linked Medicinal Plants (mirrors Explore Plants navigation) */}
        <section className="ayur-card p-5 space-y-4">
          <div className="flex items-center justify-between">
            <h2 className="flex items-center gap-2 font-heading text-base font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
              <Sprout className="h-4 w-4 text-[#16834A] dark:text-[#8BCB55]" />
              Related Medicinal Plants
            </h2>
            <button
              type="button"
              onClick={() => navigate('/knowledge-base')}
              className="text-xs font-semibold text-[#16834A] dark:text-[#8BCB55] hover:underline"
            >
              Browse All Plants
            </button>
          </div>
          <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-3.5">
            {relatedPlants.map((plant) => (
              <button
                key={plant.id}
                type="button"
                onClick={() => navigate(`/knowledge-base?plant=${plant.id}`)}
                className="group flex items-start gap-3 rounded-[10px] border border-[#123D2A]/14 dark:border-[#A8C2AE]/20 bg-[#F6F8F5] dark:bg-[#0D3324] p-3 text-left transition hover:border-[#16834A]/55"
              >
                <img
                  src={plant.imageUrl}
                  alt={plant.commonName}
                  className="h-14 w-14 rounded-[8px] object-cover shrink-0 border border-[#123D2A]/10"
                />
                <div className="min-w-0 flex-1">
                  <div className="truncate text-xs font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
                    {plant.commonName}
                  </div>
                  <div className="truncate text-[11px] italic text-[#397A5B] dark:text-[#8BCB55]">
                    {plant.scientificName}
                  </div>
                  <div className="mt-1 line-clamp-2 text-[11px] text-[#62756B] dark:text-[#A8C2AE]">
                    {plant.traditionalUses[0]}
                  </div>
                </div>
                <ArrowRight className="h-3.5 w-3.5 shrink-0 self-center text-[#62756B] group-hover:translate-x-0.5 group-hover:text-[#123D2A]" />
              </button>
            ))}
          </div>
        </section>

        {/* Precautions & Classical References */}
        <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
          <div className="rounded-[12px] border border-[#C9A44C]/38 bg-[#FDF8EE] dark:bg-[#2F2614]/70 p-5 space-y-2">
            <h3 className="flex items-center gap-1.5 font-heading text-sm font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
              <ShieldAlert className="h-4 w-4 text-[#C98A2C]" />
              Precautions &amp; When to See a Clinician
            </h3>
            <ul className="space-y-1.5 text-xs text-[#26332D] dark:text-[#F8F6ED]/90">
              {selectedSymptom.precautions.map((p) => (
                <li key={p}>• {p}</li>
              ))}
            </ul>
          </div>
          <div className="ayur-card p-5 space-y-2">
            <h3 className="flex items-center gap-1.5 font-heading text-sm font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
              <BookOpen className="h-4 w-4 text-[#16834A] dark:text-[#8BCB55]" />
              Classical References
            </h3>
            <ul className="space-y-1.5 text-xs text-[#62756B] dark:text-[#A8C2AE]">
              {selectedSymptom.references.map((r) => (
                <li key={r}>• {r}</li>
              ))}
            </ul>
          </div>
        </div>

        {/* Search More About This Symptom */}
        <ResearchSearchLinks
          subject={selectedSymptom.label}
          topicChips={[
            'Ayurvedic herbs',
            'Diet & lifestyle',
            'Clinical evidence',
            'Red flag symptoms',
            'Classical formulations',
          ]}
        />
      </div>
    );
  }

  return (
    <div className="space-y-6 animate-fade-slide">
      {/* Header */}
      <div className="flex flex-col gap-3 lg:flex-row lg:items-end lg:justify-between">
        <div>
          <span className="inline-flex items-center gap-1.5 rounded-[8px] border border-[#123D2A]/14 dark:border-[#A8C2AE]/24 bg-[#F6F8F5] dark:bg-[#0D3324] px-3 py-1 text-[11px] font-medium text-[#123D2A] dark:text-[#8BCB55]">
            <Activity className="h-3.5 w-3.5" />
            Ayurvedic Symptom Reference
          </span>
          <h1 className="mt-2 font-heading text-3xl sm:text-4xl font-light tracking-tight text-[#0B3B2B] dark:text-[#F8F6ED]">
            Explore Symptoms
          </h1>
          <p className="mt-1.5 text-sm text-[#62756B] dark:text-[#A8C2AE]">
            Browse classical symptom monographs, dosha patterns, linked medicinal plants, and
            safety notes.
          </p>
        </div>

        {/* Mode Switcher: Browse Catalog vs Multi-Symptom Check */}
        <div className="inline-flex rounded-[10px] border border-[#123D2A]/14 dark:border-[#A8C2AE]/22 bg-[#F6F8F5] dark:bg-[#0D3324] p-1 self-start lg:self-auto">
          <button
            type="button"
            onClick={() => setMode('browse')}
            className={`inline-flex items-center gap-1.5 rounded-[8px] px-3.5 py-2 text-xs font-semibold transition ${
              mode === 'browse'
                ? 'bg-[#123D2A] text-white'
                : 'text-[#62756B] dark:text-[#A8C2AE] hover:text-[#123D2A]'
            }`}
          >
            <BookOpen className="h-3.5 w-3.5" />
            Browse Catalog ({SYMPTOM_PROFILES.length})
          </button>
          <button
            type="button"
            onClick={() => setMode('check')}
            className={`inline-flex items-center gap-1.5 rounded-[8px] px-3.5 py-2 text-xs font-semibold transition ${
              mode === 'check'
                ? 'bg-[#123D2A] text-white'
                : 'text-[#62756B] dark:text-[#A8C2AE] hover:text-[#123D2A]'
            }`}
          >
            <ClipboardList className="h-3.5 w-3.5" />
            Multi-Symptom Check
          </button>
        </div>
      </div>

      {/* Educational disclaimer bar */}
      <div className="flex items-center gap-2 rounded-[10px] border border-[#123D2A]/14 dark:border-[#A8C2AE]/20 bg-[#F6F8F5] dark:bg-[#0D3324] px-4 py-2.5 text-xs text-[#123D2A] dark:text-[#F8F6ED]">
        <Info className="h-4 w-4 shrink-0 text-[#16834A] dark:text-[#8BCB55]" />
        <span>
          Educational Ayurvedic reference only — not a medical diagnosis or treatment plan. Consult
          a qualified clinician for persistent or severe symptoms.
        </span>
      </div>

      {mode === 'browse' ? (
        <>
          {/* Search & Category Filter Bar (same structure as Explore Plants) */}
          <section className="ayur-card p-4 sm:p-5 space-y-3.5">
            <div className="flex items-center rounded-[10px] border border-[#123D2A]/14 dark:border-[#A8C2AE]/22 bg-[#F6F8F5] dark:bg-[#0D3324] px-4 py-2.5">
              <Search className="h-4 w-4 text-[#16834A] dark:text-[#8BCB55] shrink-0" />
              <input
                type="text"
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                placeholder="Search symptoms, Sanskrit terms, dosha patterns, or concepts..."
                className="ml-3 w-full bg-transparent text-sm text-[#0B3B2B] dark:text-[#F8F6ED] placeholder:text-[#62756B] dark:placeholder:text-[#A8C2AE] focus:outline-none"
              />
            </div>

            <div className="flex flex-wrap gap-1.5">
              {CATEGORIES.map((cat) => {
                const isActive = activeCategory === cat;
                return (
                  <button
                    key={cat}
                    type="button"
                    onClick={() => setActiveCategory(cat)}
                    className={`rounded-[8px] border px-3 py-1.5 text-xs font-medium transition ${
                      isActive
                        ? 'border-[#123D2A] bg-[#123D2A] text-white'
                        : 'border-[#123D2A]/12 dark:border-[#A8C2AE]/20 bg-[#F6F8F5] dark:bg-[#0D3324] text-[#123D2A] dark:text-[#F8F6ED] hover:border-[#16834A]/50'
                    }`}
                  >
                    {localizeCategory(cat, lang)}
                  </button>
                );
              })}
            </div>
          </section>

          {/* Symptom Cards Grid */}
          {filteredProfiles.length === 0 ? (
            <div className="ayur-card p-10 text-center">
              <Activity className="mx-auto h-7 w-7 text-[#16834A]" />
              <h3 className="mt-3 font-heading text-lg font-medium text-[#0B3B2B] dark:text-[#F8F6ED]">
                No matching symptoms found
              </h3>
              <p className="mt-1 text-xs text-[#62756B] dark:text-[#A8C2AE]">
                Try a broader keyword or switch to the All category filter.
              </p>
            </div>
          ) : (
            <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-4">
              {filteredProfiles.map((sym) => (
                <article
                  key={sym.id}
                  className="ayur-card overflow-hidden flex flex-col justify-between group"
                >
                  <div>
                    <div className="relative h-40 w-full overflow-hidden bg-[#F2F5F1] dark:bg-[#0D3324]">
                      <img
                        src={sym.imageUrl}
                        alt={sym.label}
                        loading="lazy"
                        className="h-full w-full object-cover transition-transform duration-500 group-hover:scale-105"
                      />
                      <span className="absolute left-3 top-3 rounded-[6px] border border-[#123D2A]/12 bg-white/95 dark:bg-[#103828]/95 px-2.5 py-0.5 text-[11px] font-medium text-[#123D2A] dark:text-[#8BCB55]">
                        {sym.category}
                      </span>
                      <span className="absolute right-3 top-3 rounded-[6px] border border-[#123D2A]/12 bg-white/95 dark:bg-[#103828]/95 px-2 py-0.5 text-[10.5px] font-medium text-[#62756B] dark:text-[#A8C2AE]">
                        {sym.relatedPlantIds.length} herbs
                      </span>
                    </div>

                    <div className="p-4 space-y-2">
                      <div>
                        <h2 className="font-heading text-lg font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
                          {sym.label}
                        </h2>
                        <p className="text-xs italic text-[#397A5B] dark:text-[#8BCB55]">
                          {sym.sanskritTerm}
                        </p>
                      </div>

                      <p className="text-xs leading-relaxed text-[#62756B] dark:text-[#A8C2AE] line-clamp-2">
                        {sym.summary}
                      </p>

                      <div className="flex flex-wrap gap-1 pt-0.5">
                        {(['vata', 'pitta', 'kapha'] as const).map((d) => {
                          const state = sym.doshaEffects[d];
                          if (state === 'neutral') return null;
                          return (
                            <span
                              key={d}
                              className={`rounded-[6px] px-2 py-0.5 text-[10.5px] font-medium capitalize ${
                                state === 'increases'
                                  ? 'bg-[#FDF5E6] text-[#946218]'
                                  : 'bg-[#E6F4EA] text-[#166534]'
                              }`}
                            >
                              {d}: {state === 'increases' ? 'elevated' : state}
                            </span>
                          );
                        })}
                      </div>
                    </div>
                  </div>

                  <div className="px-4 pb-4">
                    <button
                      type="button"
                      onClick={() => openSymptom(sym.id)}
                      className="w-full inline-flex items-center justify-center gap-1.5 rounded-[10px] border border-[#123D2A]/14 dark:border-[#A8C2AE]/22 bg-[#F6F8F5] dark:bg-[#0D3324] py-2 text-xs font-semibold text-[#123D2A] dark:text-[#F8F6ED] transition hover:bg-[#123D2A] hover:text-white"
                    >
                      <span>Explore Details</span>
                      <ArrowRight className="h-3.5 w-3.5" />
                    </button>
                  </div>
                </article>
              ))}
            </div>
          )}
        </>
      ) : (
        /* Multi-Symptom Check Tool — retains ALL previous Symptom Analysis functionality & details */
        <div className="grid grid-cols-1 lg:grid-cols-12 gap-6 items-start">
          <section className="lg:col-span-5 ayur-card p-5 space-y-4">
            <h2 className="font-heading text-lg font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
              Combine Symptoms &amp; Notes
            </h2>

            <div className="flex items-center rounded-[10px] border border-[#123D2A]/12 dark:border-[#A8C2AE]/22 bg-[#F6F8F5] dark:bg-[#0D3324] px-3.5 py-2">
              <Search className="h-4 w-4 text-[#62756B] shrink-0" />
              <input
                type="text"
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                placeholder="Filter symptoms..."
                className="ml-2.5 w-full bg-transparent text-xs text-[#0B3B2B] dark:text-[#F8F6ED] focus:outline-none"
              />
            </div>

            <div className="flex flex-wrap gap-1.5 max-h-48 overflow-y-auto pr-1">
              {filteredProfiles.map((sym) => {
                const selected = selectedSymptoms.includes(sym.label);
                return (
                  <button
                    key={sym.id}
                    type="button"
                    onClick={() => toggleMultiSymptom(sym.label)}
                    className={`rounded-[8px] border px-2.5 py-1 text-xs transition ${
                      selected
                        ? 'border-[#123D2A] bg-[#123D2A] font-medium text-white'
                        : 'border-[#123D2A]/12 dark:border-[#A8C2AE]/22 bg-[#F6F8F5] dark:bg-[#0D3324] text-[#123D2A] dark:text-[#F8F6ED]'
                    }`}
                  >
                    {sym.label}
                  </button>
                );
              })}
            </div>

            <div>
              <div className="mb-1.5 flex items-center justify-between text-xs">
                <span className="font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
                  Selected ({selectedSymptoms.length})
                </span>
                {selectedSymptoms.length > 0 && (
                  <button
                    type="button"
                    onClick={() => setSelectedSymptoms([])}
                    className="text-[11px] text-[#62756B] hover:text-[#123D2A]"
                  >
                    Clear all
                  </button>
                )}
              </div>
              <motion.div layout className="flex flex-wrap gap-1.5">
                <AnimatePresence mode="popLayout">
                  {selectedSymptoms.map((label) => (
                    <motion.span
                      key={label}
                      layout
                      initial={{ opacity: 0, scale: 0.9 }}
                      animate={{ opacity: 1, scale: 1 }}
                      exit={{ opacity: 0, scale: 0.9 }}
                      className="inline-flex items-center gap-1 rounded-[8px] bg-[#E9F4EC] dark:bg-[#16834A]/30 px-2.5 py-1 text-xs font-medium text-[#123D2A] dark:text-[#F8F6ED]"
                    >
                      {label}
                      <button
                        type="button"
                        onClick={() => toggleMultiSymptom(label)}
                        aria-label={`Remove ${label}`}
                      >
                        <X className="h-3 w-3" />
                      </button>
                    </motion.span>
                  ))}
                </AnimatePresence>
              </motion.div>
            </div>

            <div className="grid grid-cols-1 sm:grid-cols-2 gap-3">
              <div>
                <label className="mb-1 block text-xs font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
                  Duration
                </label>
                <select
                  value={duration}
                  onChange={(e) => setDuration(e.target.value)}
                  className="w-full rounded-[10px] border border-[#123D2A]/14 bg-[#F6F8F5] dark:bg-[#0D3324] px-3 py-2 text-xs text-[#0B3B2B] dark:text-[#F8F6ED]"
                >
                  {DURATIONS.map((d) => (
                    <option key={d} value={d}>
                      {d}
                    </option>
                  ))}
                </select>
              </div>
              <div>
                <label className="mb-1 block text-xs font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
                  Intensity
                </label>
                <div className="flex gap-1">
                  {SEVERITIES.map((sev) => (
                    <button
                      key={sev}
                      type="button"
                      onClick={() => setSeverity(sev)}
                      className={`flex-1 rounded-[8px] border py-2 text-xs font-medium transition ${
                        severity === sev
                          ? 'border-[#123D2A] bg-[#E9F4EC] text-[#123D2A] dark:bg-[#16834A]/35 dark:text-white'
                          : 'border-[#123D2A]/12 bg-[#F6F8F5] dark:bg-[#0D3324] text-[#62756B]'
                      }`}
                    >
                      {sev}
                    </button>
                  ))}
                </div>
              </div>
            </div>

            <div>
              <label className="mb-1 block text-xs font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
                Additional Observations
              </label>
              <textarea
                rows={3}
                value={observations}
                onChange={(e) => setObservations(e.target.value)}
                placeholder="Note timing, meals, triggers, or related context..."
                className="w-full rounded-[10px] border border-[#123D2A]/14 bg-[#F6F8F5] dark:bg-[#0D3324] p-3 text-xs text-[#0B3B2B] dark:text-[#F8F6ED]"
              />
            </div>

            <button
              type="button"
              disabled={selectedSymptoms.length === 0 || isAnalyzing}
              onClick={() => void handleAnalyze()}
              className="inline-flex w-full items-center justify-center gap-2 rounded-[10px] bg-[#123D2A] dark:bg-[#16834A] px-5 py-3 text-xs font-semibold text-white hover:bg-[#0B3B2B] disabled:opacity-45"
            >
              {isAnalyzing ? (
                <>
                  <Loader2 className="h-4 w-4 animate-spin" />
                  Reviewing symptom context...
                </>
              ) : (
                <>
                  <MessageSquareText className="h-4 w-4" />
                  Review Combined Symptoms
                </>
              )}
            </button>
          </section>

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
              <div className="ayur-card p-8 text-center flex flex-col items-center justify-center min-h-[360px]">
                <div className="flex h-12 w-12 items-center justify-center rounded-[12px] border border-[#123D2A]/14 bg-[#F6F8F5] dark:bg-[#0D3324] text-[#123D2A] dark:text-[#8BCB55]">
                  <ClipboardList className="h-6 w-6" />
                </div>
                <h3 className="mt-3 font-heading text-xl font-medium text-[#0B3B2B] dark:text-[#F8F6ED]">
                  Select symptoms to review together
                </h3>
                <p className="mt-1.5 max-w-md text-xs text-[#62756B] dark:text-[#A8C2AE]">
                  Combine one or more symptoms with duration, intensity, and notes to view dosha
                  context, related herbs, classical references, and safety precautions.
                </p>
              </div>
            )}

            {result && (
              <div className="space-y-4">
                {result.isSamplePreview && (
                  <div className="flex items-center gap-2 rounded-[10px] border border-[#C9A44C]/35 bg-[#FDF7EC] px-4 py-2.5 text-xs text-[#7C5A1E]">
                    <AlertTriangle className="h-4 w-4 shrink-0" />
                    <span>
                      Showing <strong>Offline Reference Preview</strong> while the backend service
                      is disconnected.
                    </span>
                  </div>
                )}

                {feedback && (
                  <div className="flex items-center gap-2 rounded-[10px] bg-[#E9F4EC] px-4 py-2.5 text-xs font-medium text-[#123D2A]">
                    <CheckCircle2 className="h-4 w-4 shrink-0" />
                    <span>{feedback}</span>
                  </div>
                )}

                <div className="ayur-card p-5 space-y-3">
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <h2 className="font-heading text-xl font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
                      Combined Symptom Summary
                    </h2>
                    <div className="flex gap-2">
                      <button
                        type="button"
                        onClick={() => handleSaveOrReport('save')}
                        className="inline-flex items-center gap-1 rounded-[8px] border border-[#123D2A]/14 bg-[#F6F8F5] px-3 py-1.5 text-xs font-medium text-[#123D2A]"
                      >
                        <BookmarkCheck className="h-3.5 w-3.5" />
                        Save
                      </button>
                      <button
                        type="button"
                        onClick={() => handleSaveOrReport('report')}
                        className="inline-flex items-center gap-1 rounded-[8px] bg-[#123D2A] px-3 py-1.5 text-xs font-medium text-white"
                      >
                        <FilePlus className="h-3.5 w-3.5" />
                        Generate Report
                      </button>
                    </div>
                  </div>
                  <p className="text-xs leading-relaxed text-[#26332D] dark:text-[#D7E5DA]">
                    {result.summary}
                  </p>
                  <div className="rounded-[10px] bg-[#F6F8F5] dark:bg-[#0D3324] p-3.5 text-xs text-[#26332D] dark:text-[#D7E5DA]">
                    <div className="font-semibold text-[#0B3B2B] dark:text-[#F8F6ED] mb-1">
                      Dosha Context
                    </div>
                    {result.doshaInformation}
                  </div>
                </div>

                <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
                  <div className="ayur-card p-4">
                    <h3 className="font-heading text-sm font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
                      Ayurvedic Concepts
                    </h3>
                    <ul className="mt-2 space-y-1.5 text-xs text-[#26332D] dark:text-[#D7E5DA]">
                      {result.ayurvedicConcepts.map((c) => (
                        <li key={c}>• {c}</li>
                      ))}
                    </ul>
                  </div>
                  <div className="ayur-card p-4">
                    <h3 className="font-heading text-sm font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
                      Traditional Applications
                    </h3>
                    <ul className="mt-2 space-y-1.5 text-xs text-[#26332D] dark:text-[#D7E5DA]">
                      {result.traditionalApplications.map((a) => (
                        <li key={a}>• {a}</li>
                      ))}
                    </ul>
                  </div>
                </div>

                <div className="ayur-card p-5">
                  <h3 className="font-heading text-base font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
                    Related Medicinal Plants
                  </h3>
                  <div className="mt-3 grid grid-cols-1 sm:grid-cols-3 gap-3">
                    {result.relatedPlants.map((p) => (
                      <div
                        key={p.name}
                        className="rounded-[10px] border border-[#123D2A]/12 bg-[#F6F8F5] dark:bg-[#0D3324] p-3"
                      >
                        <div className="text-xs font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
                          {p.name}
                        </div>
                        <div className="text-[11px] italic text-[#397A5B] dark:text-[#8BCB55]">
                          {p.scientificName}
                        </div>
                        <p className="mt-1 text-[11px] text-[#62756B] dark:text-[#A8C2AE]">
                          {p.rationale}
                        </p>
                      </div>
                    ))}
                  </div>
                </div>

                <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
                  <div className="ayur-card p-4">
                    <h3 className="font-heading text-sm font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
                      Supporting References
                    </h3>
                    <ul className="mt-2 space-y-1 text-xs text-[#62756B] dark:text-[#A8C2AE]">
                      {result.supportingReferences.map((r) => (
                        <li key={r}>• {r}</li>
                      ))}
                    </ul>
                  </div>
                  <div className="rounded-[12px] border border-[#C9A44C]/35 bg-[#FDF8EE] dark:bg-[#2F2614]/70 p-4">
                    <h3 className="font-heading text-sm font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
                      Educational Precautions
                    </h3>
                    <ul className="mt-2 space-y-1 text-xs text-[#26332D] dark:text-[#F8F6ED]/90">
                      {result.precautions.map((p) => (
                        <li key={p}>• {p}</li>
                      ))}
                    </ul>
                  </div>
                </div>
              </div>
            )}
          </section>
        </div>
      )}
    </div>
  );
};
