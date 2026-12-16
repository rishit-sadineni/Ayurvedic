import { useEffect, useId, useRef, useState } from 'react';
import { BookOpen, Search, ShieldAlert, X } from 'lucide-react';
import SafetyBanner from '../components/SafetyBanner';
import { fetchConditions, fetchPlantDetail, fetchPlants, fetchSources } from '../services/api';

export default function KnowledgeBasePage() {
  const [tab, setTab] = useState('plants');
  const [search, setSearch] = useState('');
  const [plants, setPlants] = useState([]);
  const [conditions, setConditions] = useState([]);
  const [sources, setSources] = useState([]);
  const [loading, setLoading] = useState(true);
  const [selectedDetail, setSelectedDetail] = useState(null);

  const searchId = useId();
  const dialogRef = useRef(null);

  useEffect(() => {
    let active = true;
    setLoading(true);
    Promise.all([fetchPlants(), fetchConditions(), fetchSources()])
      .then(([pRes, cRes, sRes]) => {
        if (!active) return;
        setPlants(pRes.plants || []);
        setConditions(cRes.conditions || []);
        setSources(sRes.sources || []);
      })
      .finally(() => {
        if (active) setLoading(false);
      });
    return () => {
      active = false;
    };
  }, []);

  const openPlantDetail = async (plantId) => {
    try {
      const detail = await fetchPlantDetail(plantId);
      setSelectedDetail(detail);
      dialogRef.current?.showModal();
    } catch {
      // ignore
    }
  };

  const closeDialog = () => {
    dialogRef.current?.close();
    setSelectedDetail(null);
  };

  const q = search.trim().toLowerCase();
  const filteredPlants = plants.filter(
    (p) =>
      !q ||
      p.commonName.toLowerCase().includes(q) ||
      p.scientificName.toLowerCase().includes(q) ||
      p.botanicalFamily.toLowerCase().includes(q) ||
      p.plantId.toLowerCase().includes(q)
  );
  const filteredConditions = conditions.filter(
    (c) =>
      !q ||
      c.conditionLabel.toLowerCase().includes(q) ||
      c.conditionId.toLowerCase().includes(q)
  );

  return (
    <div className="space-y-8">
      <header className="space-y-2">
        <h1 className="text-3xl font-bold text-forest-950 sm:text-4xl">
          Ayurvedic Knowledge Base &amp; Reference Catalog
        </h1>
        <p className="max-w-3xl text-sm text-forest-800 sm:text-base">
          Browse verified botanical species from the Medicinal Plant Leaf Dataset, indexed
          symptom/skin condition categories, and bibliographic source registries. Therapeutic claims
          remain gated until Phase 3 clinical/classical text verification.
        </p>
      </header>

      <SafetyBanner />

      <div className="flex flex-col gap-4 rounded-3xl border border-forest-200 bg-white p-6 shadow-botanical sm:flex-row sm:items-center sm:justify-between">
        <div className="flex flex-wrap gap-2" role="tablist" aria-label="Knowledge Base Sections">
          <button
            type="button"
            role="tab"
            aria-selected={tab === 'plants'}
            onClick={() => setTab('plants')}
            className={`min-h-[44px] rounded-xl px-4 text-sm font-semibold ${
              tab === 'plants' ? 'bg-forest-800 text-white' : 'bg-cream-50 text-forest-900'
            }`}
          >
            Plants ({plants.length})
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={tab === 'conditions'}
            onClick={() => setTab('conditions')}
            className={`min-h-[44px] rounded-xl px-4 text-sm font-semibold ${
              tab === 'conditions' ? 'bg-forest-800 text-white' : 'bg-cream-50 text-forest-900'
            }`}
          >
            Conditions ({conditions.length})
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={tab === 'sources'}
            onClick={() => setTab('sources')}
            className={`min-h-[44px] rounded-xl px-4 text-sm font-semibold ${
              tab === 'sources' ? 'bg-forest-800 text-white' : 'bg-cream-50 text-forest-900'
            }`}
          >
            Sources ({sources.length})
          </button>
        </div>

        <search className="w-full sm:max-w-xs">
          <label htmlFor={searchId} className="visually-hidden">
            Filter knowledge base
          </label>
          <div className="relative">
            <Search className="pointer-events-none absolute left-3 top-3.5 h-4 w-4 text-forest-600" aria-hidden="true" />
            <input
              id={searchId}
              type="search"
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder="Search species, family, condition..."
              className="min-h-[44px] w-full rounded-xl border border-forest-200 bg-cream-50 pl-9 pr-3 text-sm text-forest-950"
            />
          </div>
        </search>
      </div>

      {loading ? (
        <p className="text-sm text-forest-800">Loading knowledge base records…</p>
      ) : tab === 'plants' ? (
        <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
          {filteredPlants.map((plant) => (
            <article
              key={plant.plantId}
              className="flex flex-col justify-between rounded-2xl border border-forest-200 bg-white p-5 shadow-botanical"
            >
              <div>
                <div className="flex items-center justify-between gap-2">
                  <span className="rounded-md bg-forest-100 px-2 py-0.5 font-mono text-xs font-semibold text-forest-900">
                    {plant.plantId}
                  </span>
                  <span className="rounded-full border border-amber-300 bg-amber-50 px-2.5 py-0.5 text-[11px] font-semibold text-amber-900">
                    {plant.verificationStatus}
                  </span>
                </div>
                <h2 className="mt-3 text-lg font-bold text-forest-950">{plant.commonName}</h2>
                <p className="text-xs italic text-forest-700">{plant.scientificName}</p>
                <p className="mt-2 text-xs text-forest-800">
                  Family: <span className="font-semibold">{plant.botanicalFamily}</span>
                </p>
                {plant.leafTraits?.shape && (
                  <p className="mt-1 text-xs text-forest-700">
                    Leaf: {plant.leafTraits.shape}, {plant.leafTraits.margin} margin
                  </p>
                )}
              </div>

              <button
                type="button"
                onClick={() => openPlantDetail(plant.plantId)}
                className="mt-4 inline-flex min-h-[44px] items-center justify-center gap-1.5 rounded-xl border border-forest-200 bg-cream-50 px-4 text-xs font-semibold text-forest-900 hover:bg-forest-50"
              >
                <BookOpen className="h-3.5 w-3.5" aria-hidden="true" />
                Inspect Botanical &amp; Safety Record
              </button>
            </article>
          ))}
        </div>
      ) : tab === 'conditions' ? (
        <div className="overflow-x-auto rounded-2xl border border-forest-200 bg-white shadow-botanical">
          <table className="w-full text-left text-sm">
            <caption className="visually-hidden">Dataset condition classes</caption>
            <thead className="border-b border-forest-100 bg-cream-50 text-xs uppercase text-forest-800">
              <tr>
                <th scope="col" className="px-4 py-3">ID</th>
                <th scope="col" className="px-4 py-3">Condition Label</th>
                <th scope="col" className="px-4 py-3">Modality</th>
                <th scope="col" className="px-4 py-3">Category / Code</th>
                <th scope="col" className="px-4 py-3">Urgency</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-forest-100">
              {filteredConditions.map((c) => (
                <tr key={c.conditionId} className="hover:bg-cream-50/70">
                  <td className="px-4 py-3 font-mono text-xs font-semibold">{c.conditionId}</td>
                  <td className="px-4 py-3 font-medium text-forest-950">{c.conditionLabel}</td>
                  <td className="px-4 py-3 text-xs text-forest-700">{c.modality}</td>
                  <td className="px-4 py-3 text-xs text-forest-700">{c.clinicalCodeOrCategory}</td>
                  <td className="px-4 py-3 text-xs font-semibold">{c.defaultUrgencyLevel}/5</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      ) : (
        <div className="space-y-4">
          {sources.map((src) => (
            <article key={src.sourceId} className="rounded-2xl border border-forest-200 bg-white p-5">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <h2 className="text-lg font-semibold text-forest-950">
                  {src.sourceId} — {src.sourceTitle}
                </h2>
                <span className="rounded-full bg-forest-100 px-3 py-1 text-xs font-semibold text-forest-900">
                  {src.licenseNotes || 'Verified Reference'}
                </span>
              </div>
              <p className="mt-1 text-xs font-medium text-forest-700">{src.sourceType}</p>
              <p className="mt-2 text-sm text-forest-800">{src.authenticationOrQualityNotes}</p>
              {src.urlOrDoi && (
                <a
                  href={src.urlOrDoi}
                  target="_blank"
                  rel="noreferrer"
                  className="mt-2 inline-block text-xs font-semibold text-forest-700 underline"
                >
                  {src.urlOrDoi}
                </a>
              )}
            </article>
          ))}
        </div>
      )}

      {/* Native <dialog> for accessible modal inspection */}
      <dialog
        ref={dialogRef}
        closedby="any"
        aria-labelledby="plant-modal-title"
        className="w-full max-w-xl rounded-3xl border border-forest-200 bg-white p-6 shadow-2xl backdrop:bg-forest-950/50"
      >
        {selectedDetail?.plant && (
          <div className="space-y-4">
            <div className="flex items-start justify-between gap-4">
              <div>
                <span className="font-mono text-xs font-semibold text-forest-700">
                  {selectedDetail.plant.plantId} • {selectedDetail.plant.verificationStatus}
                </span>
                <h2 id="plant-modal-title" className="text-2xl font-bold text-forest-950">
                  {selectedDetail.plant.commonName}
                </h2>
                <p className="text-sm italic text-forest-700">
                  {selectedDetail.plant.scientificName} ({selectedDetail.plant.botanicalFamily})
                </p>
              </div>
              <button
                type="button"
                onClick={closeDialog}
                aria-label="Close plant detail dialog"
                className="inline-flex min-h-[44px] min-w-[44px] items-center justify-center rounded-xl border border-forest-200 text-forest-900"
              >
                <X className="h-5 w-5" />
              </button>
            </div>

            <div className="rounded-2xl bg-cream-50 p-4 text-sm text-forest-900">
              <p>
                <strong>Leaf Morphology:</strong> {selectedDetail.plant.leafTraits?.shape || '—'} shape,{' '}
                {selectedDetail.plant.leafTraits?.margin || '—'} margin,{' '}
                {selectedDetail.plant.leafTraits?.color || '—'} color,{' '}
                {selectedDetail.plant.leafTraits?.texture || '—'} texture.
              </p>
              <p className="mt-2">
                <strong>Source:</strong> {selectedDetail.plant.sourceTitle}
              </p>
            </div>

            <div className="flex items-start gap-2 rounded-2xl border border-amber-200 bg-amber-50 p-4 text-xs text-amber-950">
              <ShieldAlert className="mt-0.5 h-4 w-4 shrink-0" aria-hidden="true" />
              <p>{selectedDetail.plant.safetyWarnings}</p>
            </div>
          </div>
        )}
      </dialog>
    </div>
  );
}
