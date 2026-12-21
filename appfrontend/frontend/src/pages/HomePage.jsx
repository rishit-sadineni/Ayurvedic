import { Link } from 'react-router-dom';
import {
  ArrowRight,
  BookOpen,
  BrainCircuit,
  Camera,
  Cpu,
  Languages,
  Leaf,
  Sparkles,
} from 'lucide-react';
import SafetyBanner from '../components/SafetyBanner';
import { useAnalysis } from '../context/AnalysisContext';

const CAPABILITIES = [
  {
    title: 'Medicinal Plant Leaf ID',
    desc: 'Upload leaf photos for Top-3 species predictions across 40 verified Indian medicinal plant classes with Grad-CAM attention.',
    to: '/plant-identification',
    icon: Leaf,
  },
  {
    title: 'Bilingual Symptom NLP',
    desc: 'Analyze English or Telugu (తెలుగు) symptom descriptions across 74 clinical condition categories with urgency triage checks.',
    to: '/symptom-analysis',
    icon: Languages,
  },
  {
    title: 'Skin Condition Screening',
    desc: 'Screen visible skin photos across 6 dermatology dataset categories with surface attention maps and strict safety notices.',
    to: '/skin-analysis',
    icon: Camera,
  },
];

export default function HomePage() {
  const { systemHealth } = useAnalysis();

  return (
    <div className="space-y-12">
      <SafetyBanner />

      {/* Hero Section */}
      <section className="relative overflow-hidden rounded-3xl border border-forest-200 bg-gradient-to-br from-white via-cream-50 to-forest-50 p-8 shadow-botanical sm:p-12">
        <div className="grid items-center gap-10 lg:grid-cols-12">
          <div className="space-y-6 lg:col-span-7">
            <span className="inline-flex items-center gap-2 rounded-full border border-[#C9A44C]/35 bg-forest-100 px-3.5 py-1.5 text-xs font-semibold uppercase tracking-wider text-forest-900">
              <Sparkles className="h-3.5 w-3.5 text-[#C9A44C]" aria-hidden="true" />
              AUSHIQ · AI-Powered Ayurvedic Intelligence
            </span>

            <h1 className="text-3xl font-bold leading-tight text-forest-950 sm:text-5xl">
              Source-Backed Botanical Recognition &amp; Explainable Symptom Mapping
            </h1>

            <p className="max-w-2xl text-base text-forest-800 sm:text-lg">
              AUSHIQ unites three machine learning pipelines and six collaborative AI agents to
              identify medicinal leaves, interpret English and Telugu symptoms, screen skin
              photographs, and map only verified Ayurvedic knowledge—with full transparency.
            </p>

            <div className="flex flex-wrap gap-3 pt-2">
              <Link
                to="/dashboard"
                className="inline-flex min-h-[48px] items-center gap-2 rounded-xl bg-forest-800 px-6 py-3 text-sm font-semibold text-white shadow-sm transition hover:bg-forest-700"
              >
                Launch AI Analysis Dashboard
                <ArrowRight className="h-4 w-4" aria-hidden="true" />
              </Link>
              <Link
                to="/knowledge-base"
                className="inline-flex min-h-[48px] items-center gap-2 rounded-xl border border-forest-300 bg-white px-6 py-3 text-sm font-semibold text-forest-900 transition hover:bg-forest-50"
              >
                <BookOpen className="h-4 w-4 text-forest-700" aria-hidden="true" />
                Explore Knowledge Base
              </Link>
            </div>

            <dl className="grid grid-cols-2 gap-4 pt-4 sm:grid-cols-4">
              <div className="rounded-2xl border border-forest-100 bg-white/90 p-3.5">
                <dt className="text-xs font-medium text-forest-700">AI Agents</dt>
                <dd className="mt-1 font-display text-2xl font-bold text-forest-950">6</dd>
              </div>
              <div className="rounded-2xl border border-forest-100 bg-white/90 p-3.5">
                <dt className="text-xs font-medium text-forest-700">Plant Species</dt>
                <dd className="mt-1 font-display text-2xl font-bold text-forest-950">40</dd>
              </div>
              <div className="rounded-2xl border border-forest-100 bg-white/90 p-3.5">
                <dt className="text-xs font-medium text-forest-700">Conditions</dt>
                <dd className="mt-1 font-display text-2xl font-bold text-forest-950">74 + 6</dd>
              </div>
              <div className="rounded-2xl border border-forest-100 bg-white/90 p-3.5">
                <dt className="text-xs font-medium text-forest-700">MongoDB</dt>
                <dd className="mt-1 text-sm font-bold text-forest-900">
                  {systemHealth?.database?.connected ? 'Connected' : 'Fallback Mode'}
                </dd>
              </div>
            </dl>
          </div>

          <div className="flex justify-center lg:col-span-5">
            <img
              src="/aushiq-logo-full.png"
              alt="AUSHIQ — Nature Meets Intelligence"
              className="animate-botanical-float w-full max-w-[320px] object-contain drop-shadow-sm"
            />
          </div>
        </div>
      </section>

      {/* Three Input Modalities */}
      <section aria-labelledby="modalities-heading" className="space-y-6">
        <div className="flex flex-col justify-between gap-2 sm:flex-row sm:items-end">
          <div>
            <h2 id="modalities-heading" className="text-2xl font-bold text-forest-950 sm:text-3xl">
              Three Multimodal Input Channels
            </h2>
            <p className="mt-1 text-sm text-forest-800">
              Use any analytical channel independently or fuse all three together in Multimodal Analysis.
            </p>
          </div>
          <Link to="/multimodal" className="text-sm font-semibold text-forest-800 hover:underline">
            Try Combined Multimodal Fusion →
          </Link>
        </div>

        <div className="grid gap-6 md:grid-cols-3">
          {CAPABILITIES.map((cap) => {
            const Icon = cap.icon;
            return (
              <article
                key={cap.title}
                className="flex flex-col justify-between rounded-3xl border border-forest-200 bg-white p-6 shadow-botanical transition hover:-translate-y-0.5"
              >
                <div>
                  <div className="flex h-12 w-12 items-center justify-center rounded-2xl bg-forest-100 text-forest-800">
                    <Icon className="h-6 w-6" aria-hidden="true" />
                  </div>
                  <h3 className="mt-4 text-xl font-semibold text-forest-950">{cap.title}</h3>
                  <p className="mt-2 text-sm text-forest-800">{cap.desc}</p>
                </div>
                <Link
                  to={cap.to}
                  className="mt-6 inline-flex min-h-[44px] items-center gap-1.5 text-sm font-semibold text-forest-800 hover:text-forest-600"
                >
                  Open workspace <ArrowRight className="h-4 w-4" aria-hidden="true" />
                </Link>
              </article>
            );
          })}
        </div>
      </section>

      {/* Architecture Highlight */}
      <section className="grid gap-6 rounded-3xl border border-forest-200 bg-forest-900 p-8 text-white sm:grid-cols-2 sm:p-10">
        <div className="space-y-3">
          <div className="inline-flex items-center gap-2 rounded-full bg-forest-800 px-3 py-1 text-xs font-semibold text-forest-100">
            <Cpu className="h-3.5 w-3.5" aria-hidden="true" />
            Explainable &amp; Evidence-Gated
          </div>
          <h2 className="text-2xl font-bold sm:text-3xl">Six Collaborative AI Agents</h2>
          <p className="text-sm text-forest-100/90">
            Every request flows through Input Processing, Plant Identification, Symptom
            Identification, Knowledge-Base Gated Mapping, Detail Analysis, and Explainable AI
            Reasoning—preserving source citations and explicit limitations.
          </p>
        </div>
        <div className="flex flex-col justify-center gap-3 sm:items-end">
          <Link
            to="/agents"
            className="inline-flex min-h-[48px] items-center gap-2 rounded-xl bg-forest-500 px-5 py-3 text-sm font-semibold text-forest-950 transition hover:bg-forest-200"
          >
            <BrainCircuit className="h-4 w-4" aria-hidden="true" />
            Inspect Agent Pipeline
          </Link>
          <Link
            to="/explainable-ai"
            className="inline-flex min-h-[48px] items-center gap-2 rounded-xl border border-forest-600 px-5 py-3 text-sm font-semibold text-white transition hover:bg-forest-800"
          >
            View Explainable AI Results
          </Link>
        </div>
      </section>
    </div>
  );
}
