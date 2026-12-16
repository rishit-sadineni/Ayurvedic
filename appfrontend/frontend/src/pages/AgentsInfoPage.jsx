import { useEffect, useState } from 'react';
import { Cpu, GitBranch, Users } from 'lucide-react';
import SafetyBanner from '../components/SafetyBanner';
import { fetchAgents } from '../services/api';

const TEAM_AREAS = [
  'Member 1: Medicinal Plant Leaf CNN & Grad-CAM (PyTorch / DIMPSAR 40 classes)',
  'Member 2: Skin Condition CNN & Grad-CAM (PyTorch / 6 dermatology classes)',
  'Member 3: Bilingual EN/TE Symptom NLP Classifier (Scikit-learn / Transformers)',
  'Member 4: Ayurvedic Knowledge Base Curation, Classical Text Verification & Safety Reviews',
  'Member 5: Node.js Multi-Agent Orchestrator, MongoDB Schemas & FastAPI Bridge',
  'Member 6: React + Tailwind UI, Recharts Visualizations & End-to-End Integration Testing',
];

export default function AgentsInfoPage() {
  const [agents, setAgents] = useState([]);

  useEffect(() => {
    fetchAgents()
      .then((res) => setAgents(res.agents || []))
      .catch(() => setAgents([]));
  }, []);

  return (
    <div className="space-y-10">
      <header className="space-y-2">
        <h1 className="text-3xl font-bold text-forest-950 sm:text-4xl">
          Project &amp; Multi-Agent AI Architecture
        </h1>
        <p className="max-w-3xl text-sm text-forest-800 sm:text-base">
          AURVEDHA coordinates six modular AI agents through a central backend orchestrator,
          backed by three specialized Python ML model interfaces and MongoDB knowledge collections.
        </p>
      </header>

      <SafetyBanner />

      <section aria-labelledby="agents-grid-heading" className="space-y-4">
        <h2 id="agents-grid-heading" className="flex items-center gap-2 text-2xl font-bold text-forest-950">
          <Cpu className="h-6 w-6 text-forest-700" aria-hidden="true" />
          Six Collaborative AI Agents
        </h2>

        <div className="grid gap-5 md:grid-cols-2 lg:grid-cols-3">
          {agents.map((ag) => (
            <article key={ag.id} className="rounded-2xl border border-forest-200 bg-white p-6 shadow-botanical">
              <div className="flex items-center justify-between gap-2">
                <span className="rounded-lg bg-forest-800 px-2.5 py-1 text-xs font-bold text-white">
                  Agent 0{ag.id}
                </span>
                <span className="rounded-full bg-cream-200 px-2.5 py-0.5 text-[11px] font-semibold text-forest-900">
                  {ag.status}
                </span>
              </div>
              <h3 className="mt-4 text-lg font-bold text-forest-950">{ag.name}</h3>
              <p className="mt-2 text-sm text-forest-800">{ag.role}</p>
              <div className="mt-4 space-y-1 border-t border-forest-100 pt-3 text-xs text-forest-700">
                <p><strong>Inputs:</strong> {ag.inputs?.join(', ')}</p>
                <p><strong>Outputs:</strong> {ag.outputs?.join(', ')}</p>
              </div>
            </article>
          ))}
        </div>
      </section>

      <section aria-labelledby="team-heading" className="grid gap-6 lg:grid-cols-2">
        <div className="rounded-3xl border border-forest-200 bg-white p-6 shadow-botanical">
          <h2 id="team-heading" className="flex items-center gap-2 text-xl font-bold text-forest-950">
            <Users className="h-5 w-5 text-forest-700" aria-hidden="true" />
            Six-Member Team Division (Next Phases)
          </h2>
          <ul className="mt-4 space-y-2.5 text-sm text-forest-800">
            {TEAM_AREAS.map((item) => (
              <li key={item} className="rounded-xl bg-cream-50 px-4 py-2.5">
                {item}
              </li>
            ))}
          </ul>
        </div>

        <div className="rounded-3xl border border-forest-200 bg-white p-6 shadow-botanical">
          <h2 className="flex items-center gap-2 text-xl font-bold text-forest-950">
            <GitBranch className="h-5 w-5 text-forest-700" aria-hidden="true" />
            Orchestrator Execution Flow
          </h2>
          <ol className="mt-4 list-decimal space-y-2 pl-5 text-sm text-forest-800">
            <li>Input Processing Agent validates text (EN/TE) &amp; image payloads.</li>
            <li>Plant Identification &amp; Symptom Identification run in parallel via FastAPI.</li>
            <li>Symptom–Plant Mapping Agent checks MongoDB for safety-passed verified links.</li>
            <li>Detail Analysis Agent fuses botanical, skin, and symptom features + red-flag checks.</li>
            <li>Explainable AI Reasoning Agent synthesizes rationale, limitations, and precautions.</li>
          </ol>
        </div>
      </section>
    </div>
  );
}
