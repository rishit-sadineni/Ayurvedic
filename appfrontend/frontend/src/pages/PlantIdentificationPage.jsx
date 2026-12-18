import { useState } from 'react';
import { Leaf, Loader2 } from 'lucide-react';
import SafetyBanner from '../components/SafetyBanner';
import ImageDropzone from '../components/ImageDropzone';
import AnalysisResultPanel from '../components/AnalysisResultPanel';
import { analyzePlant } from '../services/api';
import { useAnalysis } from '../context/AnalysisContext';

export default function PlantIdentificationPage() {
  const { setLatestAnalysis } = useAnalysis();
  const [file, setFile] = useState(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState('');
  const [result, setResult] = useState(null);

  const handleSubmit = async (e) => {
    e.preventDefault();
    setError('');
    if (!file) {
      setError('Please select a medicinal plant leaf image first.');
      return;
    }
    setLoading(true);
    try {
      const data = await analyzePlant(file);
      setResult(data);
      setLatestAnalysis(data);
    } catch (err) {
      setError(err.response?.data?.error || err.message || 'Plant analysis failed.');
    } finally {
      setLoading(false);
    }
  };

  return (
    <div className="space-y-8">
      <header className="space-y-2">
        <h1 className="text-3xl font-bold text-forest-950 sm:text-4xl">
          Medicinal Plant Identification
        </h1>
        <p className="max-w-3xl text-sm text-forest-800 sm:text-base">
          Upload a clear leaf photograph to receive the Top-3 candidate species from our 40-class
          DIMPSAR medicinal plant catalog along with Grad-CAM visual region metadata.
        </p>
      </header>

      <SafetyBanner />

      <form
        onSubmit={handleSubmit}
        className="space-y-5 rounded-3xl border border-forest-200 bg-white p-6 shadow-botanical sm:p-8"
      >
        <ImageDropzone
          label="Upload Medicinal Plant Leaf Photograph"
          helperText="Clear single leaf on neutral or natural background works best"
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
              Identifying Leaf…
            </>
          ) : (
            <>
              <Leaf className="h-4 w-4" aria-hidden="true" />
              Identify Plant (Top-3)
            </>
          )}
        </button>
      </form>

      <AnalysisResultPanel result={result} />
    </div>
  );
}
