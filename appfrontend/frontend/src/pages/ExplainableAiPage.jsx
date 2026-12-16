import { Link } from 'react-router-dom';
import { BrainCircuit } from 'lucide-react';
import SafetyBanner from '../components/SafetyBanner';
import AnalysisResultPanel from '../components/AnalysisResultPanel';
import { useAnalysis } from '../context/AnalysisContext';

export default function ExplainableAiPage() {
  const { latestAnalysis } = useAnalysis();

  return (
    <div className="space-y-8">
      <header className="space-y-2">
        <h1 className="text-3xl font-bold text-forest-950 sm:text-4xl">
          Explainable AI (XAI) Results
        </h1>
        <p className="max-w-3xl text-sm text-forest-800 sm:text-base">
          Inspect why AURVEDHA generated a prediction: view Grad-CAM spatial attention overlays,
          symptom token attributions, knowledge-base verification gates, and explicit model
          limitations.
        </p>
      </header>

      <SafetyBanner />

      {latestAnalysis ? (
        <AnalysisResultPanel result={latestAnalysis} />
      ) : (
        <section className="rounded-3xl border border-forest-200 bg-white p-8 text-center shadow-botanical">
          <div className="mx-auto flex h-14 w-14 items-center justify-center rounded-2xl bg-forest-100 text-forest-800">
            <BrainCircuit className="h-7 w-7" aria-hidden="true" />
          </div>
          <h2 className="mt-4 text-xl font-semibold text-forest-950">
            No Analysis Run Yet in This Session
          </h2>
          <p className="mx-auto mt-2 max-w-lg text-sm text-forest-800">
            Run any plant leaf, symptom text, skin photo, or multimodal evaluation from the AI
            Analysis Dashboard to inspect its Explainable AI trace here.
          </p>
          <Link
            to="/dashboard"
            className="mt-6 inline-flex min-h-[48px] items-center rounded-xl bg-forest-800 px-6 py-3 text-sm font-semibold text-white hover:bg-forest-700"
          >
            Go to AI Analysis Dashboard
          </Link>
        </section>
      )}
    </div>
  );
}
