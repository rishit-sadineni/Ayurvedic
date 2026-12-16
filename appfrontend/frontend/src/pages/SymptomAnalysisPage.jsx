import { useId, useState } from 'react';
import { Languages, Loader2 } from 'lucide-react';
import SafetyBanner from '../components/SafetyBanner';
import AnalysisResultPanel from '../components/AnalysisResultPanel';
import { analyzeSymptoms } from '../services/api';
import { useAnalysis } from '../context/AnalysisContext';

const SAMPLE_PROMPTS = [
  {
    label: 'English: Skin itching & rash',
    text: 'I have itchy red rash and dry patches on my arm since three days.',
    lang: 'en',
  },
  {
    label: 'English: Cough & mild fever',
    text: 'Dry cough, runny nose, and mild throat irritation since yesterday.',
    lang: 'en',
  },
  {
    label: 'Telugu: చర్మం దురద (Itching & rash)',
    text: 'నా చేతిపై మూడు రోజులుగా చర్మం పై దురద మరియు ఎరుపు దద్దుర్లు ఉన్నాయి.',
    lang: 'te',
  },
];

export default function SymptomAnalysisPage() {
  const { setLatestAnalysis } = useAnalysis();
  const [symptomText, setSymptomText] = useState('');
  const [language, setLanguage] = useState('auto');
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState('');
  const [result, setResult] = useState(null);

  const textId = useId();
  const langId = useId();

  const handleSubmit = async (e) => {
    e.preventDefault();
    setError('');
    if (!symptomText.trim()) {
      setError('Please describe symptoms in English or Telugu.');
      return;
    }
    setLoading(true);
    try {
      const data = await analyzeSymptoms({ symptomText, language });
      setResult(data);
      setLatestAnalysis(data);
    } catch (err) {
      setError(err.response?.data?.error || err.message || 'Symptom analysis failed.');
    } finally {
      setLoading(false);
    }
  };

  return (
    <div className="space-y-8">
      <header className="space-y-2">
        <h1 className="text-3xl font-bold text-forest-950 sm:text-4xl">
          Symptom Text Analysis (English &amp; Telugu)
        </h1>
        <p className="max-w-3xl text-sm text-forest-800 sm:text-base">
          Enter free-text symptom descriptions in English or Telugu (తెలుగు). The Symptom
          Identification Agent analyzes tokens against 74 dataset condition classes and screens for
          red-flag urgency terms.
        </p>
      </header>

      <SafetyBanner />

      <form
        onSubmit={handleSubmit}
        className="space-y-5 rounded-3xl border border-forest-200 bg-white p-6 shadow-botanical sm:p-8"
      >
        <div className="flex flex-wrap gap-2">
          <span className="self-center text-xs font-semibold uppercase tracking-wide text-forest-700">
            Sample Inputs:
          </span>
          {SAMPLE_PROMPTS.map((sample) => (
            <button
              key={sample.label}
              type="button"
              onClick={() => {
                setSymptomText(sample.text);
                setLanguage(sample.lang);
                setError('');
              }}
              className="min-h-[40px] rounded-full border border-forest-200 bg-cream-50 px-3.5 py-1.5 text-xs font-medium text-forest-900 hover:bg-forest-50"
            >
              {sample.label}
            </button>
          ))}
        </div>

        <div className="grid gap-4 sm:grid-cols-4">
          <div className="sm:col-span-3">
            <label htmlFor={textId} className="block text-sm font-semibold text-forest-900">
              Describe Symptoms
            </label>
            <textarea
              id={textId}
              rows={4}
              value={symptomText}
              onChange={(e) => setSymptomText(e.target.value)}
              placeholder="Type symptoms in English or తెలుగు..."
              className="mt-2 w-full rounded-2xl border border-forest-200 bg-cream-50 p-4 text-base text-forest-950"
            />
          </div>
          <div>
            <label htmlFor={langId} className="block text-sm font-semibold text-forest-900">
              Input Language
            </label>
            <select
              id={langId}
              value={language}
              onChange={(e) => setLanguage(e.target.value)}
              className="mt-2 min-h-[48px] w-full rounded-xl border border-forest-200 bg-cream-50 px-3 text-base text-forest-950"
            >
              <option value="auto">Auto-Detect</option>
              <option value="en">English (en)</option>
              <option value="te">Telugu (te)</option>
            </select>
          </div>
        </div>

        {error && (
          <p role="alert" className="rounded-xl border border-red-200 bg-red-50 px-4 py-3 text-sm text-red-800">
            {error}
          </p>
        )}

        <button
          type="submit"
          disabled={loading}
          className="inline-flex min-h-[48px] items-center gap-2 rounded-xl bg-forest-800 px-6 py-3 text-sm font-semibold text-white transition hover:bg-forest-700 disabled:opacity-60"
        >
          {loading ? (
            <>
              <Loader2 className="h-4 w-4 animate-spin" aria-hidden="true" />
              Analyzing Symptoms…
            </>
          ) : (
            <>
              <Languages className="h-4 w-4" aria-hidden="true" />
              Analyze Symptom Text
            </>
          )}
        </button>
      </form>

      <AnalysisResultPanel result={result} />
    </div>
  );
}
