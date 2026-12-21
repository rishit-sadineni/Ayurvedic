import React, { useEffect, useState } from 'react';
import { useSearchParams } from 'react-router-dom';
import {
  AlertTriangle,
  BookmarkCheck,
  BookOpen,
  BrainCircuit,
  CheckCircle2,
  Download,
  FileChartColumn,
  Loader2,
  MessageSquarePlus,
  ShieldAlert,
} from 'lucide-react';
import { BackendStatusNotice } from '../components/common/BackendStatusNotice';
import { useApp } from '../context/AppContext';
import { ApiRequestError } from '../services/apiClient';
import { ayurvedaApi } from '../services/ayurvedaApi';
import type { AIAnalysisResult, AnalysisReport } from '../types/ayurveda';
import {
  downloadReportAsText,
  exportReportAsPrintablePdf,
} from '../utils/exportReport';
import { getLocalizedStrings } from '../utils/i18n';

const EXAMPLE_QUESTIONS = [
  'Explain the medicinal properties of Tulsi.',
  'Compare Neem and Turmeric.',
  'Explain the traditional uses of Ashwagandha.',
  'Which medicinal plants are traditionally associated with digestive wellness?',
];

export const AiAnalysisPage: React.FC = () => {
  const [searchParams] = useSearchParams();
  const { addReport, openChatWithPrompt, userProfile } = useApp();
  const strings = getLocalizedStrings(userProfile.preferences.language);

  const [query, setQuery] = useState(EXAMPLE_QUESTIONS[0]);
  const [isLoading, setIsLoading] = useState(false);
  const [result, setResult] = useState<AIAnalysisResult | null>(null);
  const [errorState, setErrorState] = useState<{ endpoint: string; message: string } | null>(
    null
  );
  const [feedback, setFeedback] = useState<string | null>(null);

  useEffect(() => {
    const q = searchParams.get('query');
    if (q) {
      setQuery(q);
    }
  }, [searchParams]);

  const handleAnalyze = async (customQuery?: string) => {
    const activeQuery = (customQuery ?? query).trim();
    if (!activeQuery) return;
    if (customQuery) setQuery(activeQuery);

    setIsLoading(true);
    setErrorState(null);
    setResult(null);
    setFeedback(null);

    try {
      const apiLang =
        userProfile.preferences.language === 'Telugu'
          ? 'te'
          : userProfile.preferences.language === 'Hindi'
            ? 'hi'
            : 'en';
      const apiRes = await ayurvedaApi.runAiAnalysis({ query: activeQuery, language: apiLang });
      setResult(apiRes);
    } catch (err) {
      const endpoint =
        err instanceof ApiRequestError
          ? `${err.method} ${err.endpoint}`
          : 'POST /api/ai/analyze';
      setErrorState({
        endpoint,
        message:
          err instanceof Error
            ? err.message
            : 'Unable to reach AI analysis backend service.',
      });
    } finally {
      setIsLoading(false);
    }
  };

  const buildSamplePreview = (): AIAnalysisResult => ({
    query,
    plantIntelligence: `Structured Ayurvedic reference analysis for: "${query}". Classical Dravyaguna Shastra evaluates medicinal plants by their Rasa (taste), Virya (potency), Vipaka (post-digestive effect), and Prabhava (specific therapeutic action).`,
    medicinalProperties: [
      'Adaptogenic & Stress-Modulating',
      'Immunomodulatory & Antioxidant',
      'Anti-inflammatory & Antimicrobial',
      'Agni-Kindling (Digestive Support)',
    ],
    ayurvedicClassification:
      'Dravyaguna Profile: Tikta-Katu Rasa (Bitter-Pungent) · Rasayana & Shamaka Class · Harmonizes Kapha & Vata tendencies.',
    traditionalApplications: [
      'Prepared as warm Kwatha (decoction) or Phanta (herbal tea infusion)',
      'Combined synergistically with black pepper or ghee for bioavailability',
      'Integrated into seasonal Dinacharya wellness rituals',
    ],
    plantToSymptomRelationships: [
      'Respiratory comfort & seasonal balance → Tulsi, Ginger',
      'Skin clarity & Pitta cooling → Neem, Aloe Vera, Turmeric',
      'Restorative sleep & cognitive calm → Ashwagandha, Brahmi',
    ],
    knowledgeReferences: [
      'Charaka Samhita — Chikitsa & Sutra Sthana',
      'Bhavaprakasha Nighantu — Guduchyadi & Haritakyadi Varga',
      'Ayurvedic Pharmacopoeia of India',
    ],
    precautions: [
      'Always verify botanical authenticity and purity before preparation.',
      'Consult a qualified Ayurvedic practitioner or physician alongside prescription therapies.',
    ],
    isSamplePreview: true,
  });

  const buildReportObject = (): Omit<AnalysisReport, 'id' | 'createdAt'> => ({
    title: `AI Inquiry: ${query.slice(0, 42)}${query.length > 42 ? '...' : ''}`,
    type: 'AI Analysis',
    subject: query,
    status: 'Saved',
    confidenceOrScore: result?.isSamplePreview ? 'Sample Reference' : 'AI Analysis',
    summary: result?.plantIntelligence || '',
    details: {
      Query: query,
      'Ayurvedic Classification': result?.ayurvedicClassification || '',
      'Medicinal Properties': result?.medicinalProperties || [],
      'Traditional Applications': result?.traditionalApplications || [],
      'Plant-to-Symptom Map': result?.plantToSymptomRelationships || [],
      References: result?.knowledgeReferences || [],
      Precautions: result?.precautions || [],
    },
  });

  const handleSaveResults = () => {
    if (!result) return;
    const saved = addReport(buildReportObject());
    setFeedback(`Saved to Previous Reports (${saved.id}).`);
  };

  const handleExport = (format: 'text' | 'pdf') => {
    if (!result) return;
    const tempReport: AnalysisReport = {
      ...buildReportObject(),
      id: `DRAFT-${Date.now().toString().slice(-4)}`,
      createdAt: new Date().toISOString().slice(0, 16).replace('T', ' '),
    };
    if (format === 'pdf') {
      exportReportAsPrintablePdf(tempReport);
    } else {
      downloadReportAsText(tempReport);
    }
  };

  return (
    <div className="space-y-6 animate-fade-slide">
      <div>
        <span className="inline-flex items-center gap-1.5 rounded-full bg-[#E8EFE5] px-3 py-1 text-[11px] font-semibold text-[#183D32]">
          <BrainCircuit className="h-3.5 w-3.5" />
          {strings.aiEngineBadge}
        </span>
        <h1 className="mt-2 font-heading text-3xl sm:text-4xl font-light tracking-tight text-[#26332D]">
          {strings.aiAnalysisTitle}
        </h1>
        <p className="mt-1.5 text-sm text-[#77877C]">
          {strings.aiAnalysisSubtitle}
        </p>
      </div>

      {/* Query Input Workspace */}
      <section className="ayur-card bg-white p-6 space-y-4">
        <form
          onSubmit={(e) => {
            e.preventDefault();
            void handleAnalyze();
          }}
          className="flex flex-col sm:flex-row gap-3"
        >
          <input
            type="text"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder={strings.aiInputPlaceholder}
            className="flex-1 rounded-full bg-[#F7F5ED] border border-[#183D32]/12 px-5 py-3.5 text-sm text-[#26332D] placeholder:text-[#77877C] focus:outline-none focus:ring-2 focus:ring-[#397A5B]/30"
          />
          <button
            type="submit"
            disabled={!query.trim() || isLoading}
            className="inline-flex items-center justify-center gap-2 rounded-full bg-[#183D32] px-7 py-3.5 text-sm font-medium text-white transition hover:bg-[#397A5B] disabled:opacity-45 shrink-0"
          >
            {isLoading ? (
              <>
                <Loader2 className="h-4 w-4 animate-spin" />
                {strings.analyzingLabel}
              </>
            ) : (
              <>
                <BrainCircuit className="h-4 w-4 text-[#C9A44C]" />
                {strings.analyzeWithAiBtn}
              </>
            )}
          </button>
        </form>

        <div>
          <div className="mb-2 text-[11px] font-semibold uppercase tracking-wider text-[#77877C]">
            {strings.exampleQuestionsLabel}
          </div>
          <div className="flex flex-wrap gap-2">
            {EXAMPLE_QUESTIONS.map((q) => (
              <button
                key={q}
                type="button"
                onClick={() => void handleAnalyze(q)}
                className={`rounded-full px-3.5 py-2 text-xs transition ${
                  query === q
                    ? 'bg-[#E8EFE5] font-semibold text-[#183D32]'
                    : 'bg-[#F7F5ED] border border-[#183D32]/10 text-[#26332D] hover:bg-[#E8EFE5]/55'
                }`}
              >
                {q}
              </button>
            ))}
          </div>
        </div>
      </section>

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

      {result && (
        <div className="space-y-5 animate-fade-slide">
          {result.isSamplePreview && (
            <div className="flex items-center gap-2 rounded-2xl bg-[#F7F5ED] px-4 py-2.5 text-xs text-[#183D32]">
              <AlertTriangle className="h-4 w-4 shrink-0 text-amber-600" />
              <span>
                Showing <strong>Sample Reference Preview</strong> while Java backend{' '}
                <code>POST /api/ai/analyze</code> is offline.
              </span>
            </div>
          )}

          {feedback && (
            <div className="flex items-center gap-2 rounded-2xl bg-[#E8EFE5] px-4 py-2.5 text-xs font-medium text-[#183D32]">
              <CheckCircle2 className="h-4 w-4 shrink-0" />
              <span>{feedback}</span>
            </div>
          )}

          {/* Action Toolbar */}
          <div className="flex flex-wrap items-center gap-2.5">
            <button
              type="button"
              onClick={handleSaveResults}
              className="inline-flex items-center gap-1.5 rounded-full bg-[#E8EFE5] px-4 py-2 text-xs font-medium text-[#183D32] hover:bg-[#C2A36C]"
            >
              <BookmarkCheck className="h-3.5 w-3.5" />
              {strings.saveResults}
            </button>
            <button
              type="button"
              onClick={() => handleExport('text')}
              className="inline-flex items-center gap-1.5 rounded-full bg-white border border-[#183D32]/12 px-4 py-2 text-xs font-medium text-[#26332D] hover:bg-[#F7F5ED]"
            >
              <Download className="h-3.5 w-3.5 text-[#397A5B]" />
              {strings.exportAnalysis}
            </button>
            <button
              type="button"
              onClick={() => handleExport('pdf')}
              className="inline-flex items-center gap-1.5 rounded-full bg-white border border-[#183D32]/12 px-4 py-2 text-xs font-medium text-[#26332D] hover:bg-[#F7F5ED]"
            >
              <FileChartColumn className="h-3.5 w-3.5 text-[#16834A]" />
              {strings.generatePdf}
            </button>
            <button
              type="button"
              onClick={() =>
                openChatWithPrompt(`Follow-up on "${result.query}": tell me about dosage and preparation precautions.`)
              }
              className="inline-flex items-center gap-1.5 rounded-full bg-[#183D32] px-4 py-2 text-xs font-medium text-white hover:bg-[#397A5B]"
            >
              <MessageSquarePlus className="h-3.5 w-3.5 text-[#C2A36C]" />
              {strings.askFollowUp}
            </button>
          </div>

          {/* 7 Structured Analysis Result Cards */}
          <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
            <div className="md:col-span-2 ayur-card bg-white p-6">
              <h2 className="font-heading text-base font-semibold text-[#183D32]">
                {strings.plantIntelligenceTitle}
              </h2>
              <p className="mt-2.5 text-sm leading-relaxed text-[#26332D]/85">
                {result.plantIntelligence}
              </p>
            </div>

            <div className="ayur-card bg-[#E8EFE5]/75 p-6">
              <h2 className="font-heading text-base font-semibold text-[#183D32]">
                {strings.ayurvedicClassificationTitle}
              </h2>
              <p className="mt-2.5 text-xs leading-relaxed text-[#26332D]">
                {result.ayurvedicClassification}
              </p>
            </div>

            <div className="ayur-card bg-white p-6">
              <h2 className="font-heading text-base font-semibold text-[#26332D]">
                {strings.medicinalProperties}
              </h2>
              <div className="mt-3 flex flex-wrap gap-1.5">
                {result.medicinalProperties.map((prop) => (
                  <span
                    key={prop}
                    className="rounded-full bg-[#F7F5ED] border border-[#183D32]/10 px-3 py-1 text-xs font-medium text-[#183D32]"
                  >
                    {prop}
                  </span>
                ))}
              </div>
            </div>

            <div className="ayur-card bg-[#E8EFE5]/45 p-6">
              <h2 className="font-heading text-base font-semibold text-[#183D32]">
                {strings.traditionalAppsTitle}
              </h2>
              <ul className="mt-2.5 space-y-2 text-xs text-[#26332D]">
                {result.traditionalApplications.map((app) => (
                  <li key={app} className="flex items-start gap-2">
                    <span className="mt-1.5 h-1.5 w-1.5 rounded-full bg-[#183D32] shrink-0" />
                    <span>{app}</span>
                  </li>
                ))}
              </ul>
            </div>

            <div className="ayur-card bg-white p-6">
              <h2 className="font-heading text-base font-semibold text-[#26332D]">
                {strings.plantToSymptomTitle}
              </h2>
              <ul className="mt-2.5 space-y-2 text-xs text-[#26332D]/85">
                {result.plantToSymptomRelationships.map((rel) => (
                  <li key={rel} className="flex items-start gap-2">
                    <span className="mt-1.5 h-1.5 w-1.5 rounded-full bg-[#397A5B] shrink-0" />
                    <span>{rel}</span>
                  </li>
                ))}
              </ul>
            </div>

            <div className="ayur-card bg-white p-6">
              <h2 className="flex items-center gap-1.5 font-heading text-base font-semibold text-[#26332D]">
                <BookOpen className="h-4 w-4 text-[#397A5B]" />
                {strings.knowledgeReferencesTitle}
              </h2>
              <ul className="mt-2.5 space-y-1.5 text-xs text-[#77877C]">
                {result.knowledgeReferences.map((ref) => (
                  <li key={ref}>• {ref}</li>
                ))}
              </ul>
            </div>

            <div className="md:col-span-2 ayur-card bg-[#F7F5ED] p-6">
              <h2 className="flex items-center gap-1.5 font-heading text-base font-semibold text-[#183D32]">
                <ShieldAlert className="h-4 w-4 text-amber-600" />
                {strings.precautionsTitle}
              </h2>
              <ul className="mt-2.5 space-y-1.5 text-xs text-[#26332D]/85">
                {result.precautions.map((pre) => (
                  <li key={pre}>• {pre}</li>
                ))}
              </ul>
            </div>
          </div>
        </div>
      )}
    </div>
  );
};
