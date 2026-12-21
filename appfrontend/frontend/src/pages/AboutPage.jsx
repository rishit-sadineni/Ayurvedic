import SafetyBanner from '../components/SafetyBanner';

const DATASETS = [
  {
    name: 'Medicinal_Plant_Leaf_Image_Dataset',
    records: '5,787 verified leaf images across 40 species (P001–P040)',
    splits: 'Train: 4,047 | Validation: 869 | Test: 871',
    source: 'DIMPSAR Indian Medicinal Leaves (CC-BY-4.0)',
  },
  {
    name: 'Symptom_Text_Dataset',
    records: '6,604 bilingual records (5,592 English + 1,012 Telugu) across 74 conditions',
    splits: 'Train: 4,634 | Validation: 995 | Test: 975',
    source: 'DDXPlus, Gretel, Symptom2Disease, ChatDoctor-5k, MedText',
  },
  {
    name: 'Skin_Condition_Image_Dataset',
    records: '5,240 curated images across 6 classes (Acne, Eczema, Psoriasis, Vitiligo, Contact Dermatitis, Normal Skin)',
    splits: 'Group-aware Train / Validation / Test splits',
    source: 'Google SCIN & supplemental verified dermatology catalogs',
  },
  {
    name: 'Ayurvedic_Knowledge_Base',
    records: 'Relational starter package for source-traceable plant records, safety reviews, and symptom–plant mappings',
    splits: 'Verification-gated: Unreviewed, Source-checked, Clinically-reviewed',
    source: 'Classical Ayurvedic texts & peer-reviewed pharmacopoeias (Phase 3)',
  },
];

const PHASES = [
  { phase: 'Phase 1 (Completed Foundation)', detail: 'MERN + FastAPI architecture, 10 React pages, 7 MongoDB schemas, Multi-Agent Orchestrator, and 6 modular AI agent placeholders.' },
  { phase: 'Phase 2', detail: 'Train & evaluate the 3 ML models (Leaf CNN, Skin CNN + Grad-CAM, EN/TE Symptom NLP) on preserved dataset splits.' },
  { phase: 'Phase 3', detail: 'Curate and import verified Ayurvedic classical texts, Telugu/Sanskrit names, contraindications, and safety-reviewed mappings.' },
  { phase: 'Phase 4', detail: 'Enable end-to-end multimodal fusion reasoning across all 6 collaborative agents.' },
  { phase: 'Phase 5', detail: 'Integration testing, performance optimization, accessibility auditing, and cloud deployment.' },
];

export default function AboutPage() {
  return (
    <div className="space-y-10">
      <header className="flex flex-col gap-6 rounded-3xl border border-[#C9A44C]/25 bg-white p-6 shadow-botanical sm:flex-row sm:items-center sm:p-8">
        <img
          src="/aushiq-logo-full.png"
          alt="AUSHIQ — Nature Meets Intelligence"
          className="h-32 w-auto shrink-0 self-center object-contain sm:h-36"
        />
        <div className="space-y-3">
          <p className="text-xs font-semibold uppercase tracking-[0.16em] text-[#16834A]">
            Nature Meets Intelligence
          </p>
          <h1 className="text-3xl font-bold text-forest-950 sm:text-4xl">About AUSHIQ</h1>
          <p className="max-w-3xl text-base text-forest-800">
            AUSHIQ is an AI-Powered Ayurvedic Intelligence platform combining ancient Ayurvedic
            knowledge, modern computer vision, bilingual natural language processing, and
            source-verified botanical curation.
          </p>
        </div>
      </header>

      <SafetyBanner />

      <section aria-labelledby="datasets-title" className="space-y-4">
        <h2 id="datasets-title" className="text-2xl font-bold text-forest-950">
          Integrated Dataset Architecture
        </h2>
        <p className="text-sm text-forest-800">
          Original datasets remain unmodified outside GitHub source commits and preserve official
          training, validation, and testing splits to prevent data leakage.
        </p>
        <div className="grid gap-5 md:grid-cols-2">
          {DATASETS.map((ds) => (
            <article key={ds.name} className="rounded-2xl border border-forest-200 bg-white p-6 shadow-botanical">
              <h3 className="font-mono text-sm font-bold text-forest-800">{ds.name}</h3>
              <p className="mt-2 text-sm font-medium text-forest-950">{ds.records}</p>
              <p className="mt-1 text-xs text-forest-700">{ds.splits}</p>
              <p className="mt-3 rounded-lg bg-cream-50 px-3 py-2 text-xs text-forest-800">
                Source: {ds.source}
              </p>
            </article>
          ))}
        </div>
      </section>

      <section aria-labelledby="roadmap-title" className="space-y-4">
        <h2 id="roadmap-title" className="text-2xl font-bold text-forest-950">
          Five-Phase Engineering Roadmap
        </h2>
        <ol className="space-y-3">
          {PHASES.map((item) => (
            <li key={item.phase} className="rounded-2xl border border-forest-200 bg-white p-5">
              <p className="font-semibold text-forest-900">{item.phase}</p>
              <p className="mt-1 text-sm text-forest-800">{item.detail}</p>
            </li>
          ))}
        </ol>
      </section>
    </div>
  );
}
