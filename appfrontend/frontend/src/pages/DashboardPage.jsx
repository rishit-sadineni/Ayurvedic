import { useId, useState } from 'react';
import { Loader2, Sparkles } from 'lucide-react';
import SafetyBanner from '../components/SafetyBanner';
import ImageDropzone from '../components/ImageDropzone';
import AnalysisResultPanel from '../components/AnalysisResultPanel';
import {
  analyzeMultimodal,
  analyzePlant,
  analyzeSkin,
  analyzeSymptoms,
} from '../services/api';
import { useAnalysis } from '../context/AnalysisContext';

const MODES = [
  { id: 'multimodal', label: 'All Three Together (Multimodal)' },
  { id: 'plant', label: 'Plant Leaf Only' },
  { id: 'symptoms', label: 'Symptom Text Only' },
  { id: 'skin', label: 'Skin Image Only' },
];

export default function DashboardPage() {
  const { latestAnalysis, setLatestAnalysis } = useAnalysis();
  const [mode, setMode] = useState('multimodal');
  const [leafImage, setLeafImage] = useState(null);
  const [skinImage, setSkinImage] = useState(null);
  const [symptomText, setSymptomText] = useState('');
  const [language, setLanguage] = useState('auto');
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState('');
  const [result, setResult] = useState(latestAnalysis);

  const symptomId = useId();
  const langId = useId();

  const handleSubmit = async (e) => {
    e.preventDefault();
    setError('');
    setLoading(true);
    try {
      let data;
      if (mode === 'plant') {
        if (!leafImage) throw new Error('Please upload a medicinal plant leaf image.');
        data = await analyzePlant(leafImage);
      } else if (mode === 'symptoms') {
        if (!symptomText.trim()) throw new Error('Please enter symptoms in English or Telugu.');
        data = await analyzeSymptoms({ symptomText, language });
      } else if (mode === 'skin') {
        if (!skinImage) throw new Error('Please upload a skin-condition image.');
        data = await analyzeSkin(skinImage);
      } else {
        if (!leafImage && !skinImage && !symptomText.trim()) {
          throw new Error('Provide at least one input (or all three) for Multimodal Analysis.');
        }
        data = await analyzeMultimodal({ leafImage, skinImage, symptomText, language });
      }
      setResult(data);
      setLatestAnalysis(data);
    } catch (err) {
      setError(err.response?.data?.error || err.message || 'Analysis failed.');
    } finally {
      setLoading(false);
    }
  };

  return (
    <div className="space-y-8">
      <header className="space-y-2">
        <h1 className="text-3xl font-bold text-forest-950 sm:text-4xl">
          AI Analysis Dashboard
        </h1>
        <p className="max-w-3xl text-sm text-forest-800 sm:text-base">
          Submit medicinal leaf images, English or Telugu symptoms, and skin-condition photos
          together in one orchestrated pass, or switch modes to run each pipeline independently.
        </p>
      </header>

      <SafetyBanner />

      <section className="rounded-3xl border border-forest-200 bg-white p-6 shadow-botanical sm:p-8">
        <fieldset className="mb-6">
          <legend className="text-sm font-semibold text-forest-900">Select Analysis Mode</legend>
          <div className="mt-2 flex flex-wrap gap-2">
            {MODES.map((m) => (
              <button
                key={m.id}
                type="button"
                aria-pressed={mode === m.id}
                onClick={() => {
                  setMode(m.id);
                  setError('');
                }}
                className={`min-h-[48px] rounded-xl px-4 py-2 text-sm font-semibold transition ${
                  mode === m.id
                    ? 'bg-forest-800 text-white shadow-sm'
                    : 'border border-forest-200 bg-cream-50 text-forest-900 hover:bg-forest-50'
                }`}
              >
                {m.label}
              </button>
            ))}
          </div>
        </fieldset>

        <form onSubmit={handleSubmit} className="space-y-6" noValidate>
          <div className="grid gap-6 lg:grid-cols-2">
            {(mode === 'multimodal' || mode === 'plant') && (
              <ImageDropzone
                label="1. Medicinal Plant Leaf Image"
                helperText="Supports 40 DIMPSAR medicinal plant leaf species"
                file={leafImage}
                onFileSelect={setLeafImage}
              />
            )}

            {(mode === 'multimodal' || mode === 'skin') && (
              <ImageDropzone
                label="2. Skin-Condition Image"
                helperText="Screening across 6 dataset categories (educational only)"
                file={skinImage}
                onFileSelect={setSkinImage}
              />
            )}
          </div>

          {(mode === 'multimodal' || mode === 'symptoms') && (
            <div className="grid gap-4 sm:grid-cols-4">
              <div className="sm:col-span-3">
                <label htmlFor={symptomId} className="block text-sm font-semibold text-forest-900">
                  3. Symptom Description (English or Telugu / తెలుగు)
                </label>
                <textarea
                  id={symptomId}
                  rows={4}
                  value={symptomText}
                  onChange={(e) => setSymptomText(e.target.value)}
                  placeholder="Example: Mild itching and dry rash on forearm for 3 days — or చర్మం పై దురద మరియు ఎరుపు దద్దుర్లు"
                  className="mt-2 w-full rounded-2xl border border-forest-200 bg-cream-50 p-4 text-base text-forest-950 focus:border-forest-600 focus:bg-white"
                />
              </div>
              <div>
                <label htmlFor={langId} className="block text-sm font-semibold text-forest-900">
                  Language
                </label>
                <select
                  id={langId}
                  value={language}
                  onChange={(e) => setLanguage(e.target.value)}
                  className="mt-2 min-h-[48px] w-full rounded-xl border border-forest-200 bg-cream-50 px-3 text-base text-forest-950"
                >
                  <option value="auto">Auto-Detect (EN / TE)</option>
                  <option value="en">English (en)</option>
                  <option value="te">Telugu / తెలుగు (te)</option>
                </select>
              </div>
            </div>
          )}

          {error && (
            <p role="alert" className="rounded-xl border border-red-200 bg-red-50 px-4 py-3 text-sm font-medium text-red-800">
              {error}
            </p>
          )}

          <div className="flex flex-wrap items-center gap-4">
            <button
              type="submit"
              disabled={loading}
              className="inline-flex min-h-[48px] items-center gap-2 rounded-xl bg-forest-800 px-6 py-3 text-sm font-semibold text-white shadow-sm transition hover:bg-forest-700 disabled:opacity-60"
            >
              {loading ? (
                <>
                  <Loader2 className="h-4 w-4 animate-spin" aria-hidden="true" />
                  Running Multi-Agent Orchestrator…
                </>
              ) : (
                <>
                  <Sparkles className="h-4 w-4" aria-hidden="true" />
                  Run AI Analysis
                </>
              )}
            </button>
          </div>
        </form>
      </section>

      <AnalysisResultPanel result={result} />
    </div>
  );
}
