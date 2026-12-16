import { useId, useState } from 'react';
import { Layers, Loader2 } from 'lucide-react';
import SafetyBanner from '../components/SafetyBanner';
import ImageDropzone from '../components/ImageDropzone';
import AnalysisResultPanel from '../components/AnalysisResultPanel';
import { analyzeMultimodal } from '../services/api';
import { useAnalysis } from '../context/AnalysisContext';

export default function MultimodalAnalysisPage() {
  const { setLatestAnalysis } = useAnalysis();
  const [leafImage, setLeafImage] = useState(null);
  const [skinImage, setSkinImage] = useState(null);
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
    if (!leafImage && !skinImage && !symptomText.trim()) {
      setError('Please provide at least one input (leaf photo, symptom text, or skin photo).');
      return;
    }
    setLoading(true);
    try {
      const data = await analyzeMultimodal({ leafImage, skinImage, symptomText, language });
      setResult(data);
      setLatestAnalysis(data);
    } catch (err) {
      setError(err.response?.data?.error || err.message || 'Multimodal analysis failed.');
    } finally {
      setLoading(false);
    }
  };

  return (
    <div className="space-y-8">
      <header className="space-y-2">
        <h1 className="text-3xl font-bold text-forest-950 sm:text-4xl">
          Multimodal Analysis Fusion
        </h1>
        <p className="max-w-3xl text-sm text-forest-800 sm:text-base">
          Combine plant leaf imagery, English or Telugu symptoms, and skin photography in a single
          request coordinated by the central Multi-Agent Orchestrator.
        </p>
      </header>

      <SafetyBanner />

      <form
        onSubmit={handleSubmit}
        className="space-y-6 rounded-3xl border border-forest-200 bg-white p-6 shadow-botanical sm:p-8"
      >
        <div className="grid gap-6 lg:grid-cols-2">
          <ImageDropzone
            label="Plant Leaf Image (Optional if other inputs provided)"
            helperText="40 Indian medicinal leaf species"
            file={leafImage}
            onFileSelect={setLeafImage}
          />
          <ImageDropzone
            label="Skin-Condition Image (Optional if other inputs provided)"
            helperText="6 skin-condition screening classes"
            file={skinImage}
            onFileSelect={setSkinImage}
          />
        </div>

        <div className="grid gap-4 sm:grid-cols-4">
          <div className="sm:col-span-3">
            <label htmlFor={textId} className="block text-sm font-semibold text-forest-900">
              Symptom Description (English or Telugu)
            </label>
            <textarea
              id={textId}
              rows={3}
              value={symptomText}
              onChange={(e) => setSymptomText(e.target.value)}
              placeholder="Enter symptom context to combine with uploaded images..."
              className="mt-2 w-full rounded-2xl border border-forest-200 bg-cream-50 p-4 text-base text-forest-950"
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
              Orchestrating 6 Agents…
            </>
          ) : (
            <>
              <Layers className="h-4 w-4" aria-hidden="true" />
              Run Multimodal Pipeline
            </>
          )}
        </button>
      </form>

      <AnalysisResultPanel result={result} />
    </div>
  );
}
