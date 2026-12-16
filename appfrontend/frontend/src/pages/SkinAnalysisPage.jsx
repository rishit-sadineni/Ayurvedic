import { useState } from 'react';
import { Camera, Loader2 } from 'lucide-react';
import SafetyBanner from '../components/SafetyBanner';
import ImageDropzone from '../components/ImageDropzone';
import AnalysisResultPanel from '../components/AnalysisResultPanel';
import { analyzeSkin } from '../services/api';
import { useAnalysis } from '../context/AnalysisContext';

const SKIN_CLASSES = ['Acne (P01)', 'Eczema (P02)', 'Psoriasis (P03)', 'Vitiligo (P04)', 'Contact Dermatitis (P05)', 'Normal Skin (P06)'];

export default function SkinAnalysisPage() {
  const { setLatestAnalysis } = useAnalysis();
  const [file, setFile] = useState(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState('');
  const [result, setResult] = useState(null);

  const handleSubmit = async (e) => {
    e.preventDefault();
    setError('');
    if (!file) {
      setError('Please upload a skin-condition image first.');
      return;
    }
    setLoading(true);
    try {
      const data = await analyzeSkin(file);
      setResult(data);
      setLatestAnalysis(data);
    } catch (err) {
      setError(err.response?.data?.error || err.message || 'Skin image analysis failed.');
    } finally {
      setLoading(false);
    }
  };

  return (
    <div className="space-y-8">
      <header className="space-y-2">
        <h1 className="text-3xl font-bold text-forest-950 sm:text-4xl">
          Skin Image Analysis
        </h1>
        <p className="max-w-3xl text-sm text-forest-800 sm:text-base">
          Educational screening across the six categories in our Skin Condition Image Dataset.
          Outputs are strictly informational and must never be treated as a dermatological diagnosis.
        </p>
      </header>

      <SafetyBanner />

      <div className="flex flex-wrap gap-2">
        {SKIN_CLASSES.map((cls) => (
          <span
            key={cls}
            className="rounded-full border border-forest-200 bg-white px-3 py-1 text-xs font-medium text-forest-800"
          >
            {cls}
          </span>
        ))}
      </div>

      <form
        onSubmit={handleSubmit}
        className="space-y-5 rounded-3xl border border-forest-200 bg-white p-6 shadow-botanical sm:p-8"
      >
        <ImageDropzone
          label="Upload Skin Photograph"
          helperText="Well-lit, focused close-up photograph"
          file={file}
          onFileSelect={setFile}
        />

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
              Screening Skin Image…
            </>
          ) : (
            <>
              <Camera className="h-4 w-4" aria-hidden="true" />
              Analyze Skin Image
            </>
          )}
        </button>
      </form>

      <AnalysisResultPanel result={result} />
    </div>
  );
}
