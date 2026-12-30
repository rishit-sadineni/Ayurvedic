import React, { useEffect, useMemo, useState } from 'react';
import { useNavigate, useSearchParams } from 'react-router-dom';
import { LayoutGroup, motion } from 'motion/react';
import {
  ArrowLeft,
  Bookmark,
  BookmarkCheck,
  BookOpen,
  MessageSquareText,
  Search,
  ShieldAlert,
  Sprout,
} from 'lucide-react';
import {
  BotanicalTaxonomyFlow,
  DoshaBalanceDiagram,
  DravyagunaDiagram,
  parsePlantDoshaEffect,
  PlantExplanationDiagram,
  ResearchSearchLinks,
} from '../components/common/BotanicalDiagrams';
import { useApp } from '../context/AppContext';
import type { AyurvedicPlant } from '../types/ayurveda';
import { getLocalizedStrings, localizeKbFilter, localizePlantTitle } from '../utils/i18n';

const KB_FILTERS = [
  'Medicinal Plants',
  'Medicinal Properties',
  'Symptoms',
  'Traditional Uses',
  'Preparation Methods',
  'Precautions',
  'References',
] as const;

type KbFilter = (typeof KB_FILTERS)[number];

export const KnowledgeBasePage: React.FC = () => {
  const navigate = useNavigate();
  const [searchParams, setSearchParams] = useSearchParams();
  const { savedPlantIds, toggleSavePlant, userProfile, knowledgePlants } = useApp();
  const lang = userProfile.preferences.language;
  const strings = getLocalizedStrings(lang);

  const [searchQuery, setSearchQuery] = useState('');
  const [activeFilter, setActiveFilter] = useState<KbFilter>('Medicinal Plants');
  const [selectedPlantId, setSelectedPlantId] = useState<string | null>(
    searchParams.get('plant')
  );

  useEffect(() => {
    const paramId = searchParams.get('plant');
    if (paramId) {
      setSelectedPlantId(paramId);
    }
  }, [searchParams]);

  const selectedPlant: AyurvedicPlant | null = useMemo(
    () => knowledgePlants.find((p) => p.id === selectedPlantId || p.plantId === selectedPlantId) || null,
    [knowledgePlants, selectedPlantId]
  );

  const filteredPlants = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    if (!q) return knowledgePlants;

    return knowledgePlants.filter((plant) => {
      switch (activeFilter) {
        case 'Medicinal Properties':
          return (
            plant.medicinalProperties.some((m) => m.toLowerCase().includes(q)) ||
            plant.commonName.toLowerCase().includes(q)
          );
        case 'Symptoms':
          return (
            plant.associatedSymptoms.some((s) => s.toLowerCase().includes(q)) ||
            plant.commonName.toLowerCase().includes(q)
          );
        case 'Traditional Uses':
          return (
            plant.traditionalUses.some((u) => u.toLowerCase().includes(q)) ||
            plant.commonName.toLowerCase().includes(q)
          );
        case 'Preparation Methods':
          return (
            plant.preparationMethods.some((m) => m.toLowerCase().includes(q)) ||
            plant.commonName.toLowerCase().includes(q)
          );
        case 'Precautions':
          return (
            plant.precautions.some((p) => p.toLowerCase().includes(q)) ||
            plant.commonName.toLowerCase().includes(q)
          );
        case 'References':
          return (
            plant.references.some((r) => r.toLowerCase().includes(q)) ||
            plant.commonName.toLowerCase().includes(q)
          );
        default:
          return (
            plant.commonName.toLowerCase().includes(q) ||
            plant.scientificName.toLowerCase().includes(q) ||
            plant.sanskritName.toLowerCase().includes(q) ||
            plant.family.toLowerCase().includes(q) ||
            plant.medicinalProperties.some((m) => m.toLowerCase().includes(q)) ||
            plant.associatedSymptoms.some((s) => s.toLowerCase().includes(q))
          );
      }
    });
  }, [searchQuery, activeFilter]);

  const openPlant = (id: string) => {
    setSelectedPlantId(id);
    setSearchParams({ plant: id });
  };

  const closePlant = () => {
    setSelectedPlantId(null);
    setSearchParams({});
  };

  const isSelectedSaved = selectedPlant ? savedPlantIds.includes(selectedPlant.id) : false;

  return (
    <LayoutGroup id="kb-morph">
      {selectedPlant ? (
        <div className="space-y-6">
          <button
            type="button"
            onClick={closePlant}
            className="inline-flex items-center gap-2 rounded-full bg-white px-4 py-2 text-xs font-medium text-[#183D32] shadow-xs border border-[#183D32]/10 hover:bg-[#E8EFE5]"
          >
            <ArrowLeft className="h-3.5 w-3.5" />
            {strings.backToKb}
          </button>

          {/* Plant Detail Hero */}
          <motion.div
            initial={{ opacity: 0, y: 10, scale: 0.985 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            transition={{ type: 'spring', stiffness: 400, damping: 21 }}
            className="ayur-card bg-white p-6 sm:p-8"
          >
            <div className="flex flex-col md:flex-row gap-6 items-start">
              <motion.img
                layoutId={`kb-img-${selectedPlant.id}`}
                transition={{ type: 'spring', stiffness: 400, damping: 21 }}
                src={selectedPlant.imageUrl}
                alt={selectedPlant.commonName}
                className="h-56 w-full md:w-64 rounded-[24px] object-cover bg-[#F7F5ED] border border-[#183D32]/8 shrink-0"
              />
              <div className="flex-1 min-w-0">
                <div className="flex flex-wrap items-center gap-2">
                  <span className="rounded-full bg-[#E8EFE5] px-3 py-1 text-xs font-semibold text-[#183D32]">
                    {selectedPlant.family}
                  </span>
                  <span className="rounded-full bg-[#F7F5ED] px-3 py-1 text-xs font-medium text-[#397A5B]">
                    {selectedPlant.category}
                  </span>
                </div>

                <h1 className="mt-3 font-heading text-3xl font-semibold text-[#26332D]">
                  {localizePlantTitle(selectedPlant.id, selectedPlant.commonName, lang)}
                </h1>
                <p className="text-sm italic text-[#397A5B]">
                  {selectedPlant.scientificName} · Sanskrit: {selectedPlant.sanskritName}
                </p>

                <p className="mt-3 text-sm leading-relaxed text-[#26332D]/85">
                  {selectedPlant.summary}
                </p>

                <div className="mt-5 flex flex-wrap gap-2.5">
                  <button
                    type="button"
                    onClick={() => toggleSavePlant(selectedPlant.id)}
                    className="inline-flex items-center gap-1.5 rounded-full bg-[#E8EFE5] px-4 py-2 text-xs font-medium text-[#183D32] hover:bg-[#C2A36C]"
                  >
                    {isSelectedSaved ? (
                      <>
                        <BookmarkCheck className="h-3.5 w-3.5" />
                        {strings.savedToMyPlants}
                      </>
                    ) : (
                      <>
                        <Bookmark className="h-3.5 w-3.5" />
                        {strings.saveToMyPlants}
                      </>
                    )}
                  </button>
                  <button
                    type="button"
                    onClick={() =>
                      document
                        .getElementById('explore-plant-llm-chat')
                        ?.scrollIntoView({ behavior: 'smooth', block: 'center' })
                    }
                    className="inline-flex items-center gap-1.5 rounded-[10px] bg-[#183D32] px-4 py-2 text-xs font-medium text-white hover:bg-[#245640]"
                  >
                    <MessageSquareText className="h-3.5 w-3.5 text-[#C9A44C]" />
                    Ask Plant LLM
                  </button>
                  <button
                    type="button"
                    onClick={() => navigate(`/compare?left=${selectedPlant.id}&right=neem`)}
                    className="inline-flex items-center gap-1.5 rounded-full border border-[#183D32]/15 bg-[#F7F5ED] px-4 py-2 text-xs font-medium text-[#183D32] hover:bg-[#E8EFE5]"
                  >
                    <BookOpen className="h-3.5 w-3.5 text-[#16834A]" />
                    {strings.compareBtn}
                  </button>
                  <button
                    type="button"
                    onClick={() => navigate(`/knowledge-graph?plant=${selectedPlant.id}`)}
                    className="inline-flex items-center gap-1.5 rounded-full border border-[#183D32]/15 bg-white px-4 py-2 text-xs font-medium text-[#183D32] hover:bg-[#E8EFE5]"
                  >
                    <Sprout className="h-3.5 w-3.5 text-[#C9A44C]" />
                    {strings.navKnowledgeGraph}
                  </button>
                </div>
              </div>
            </div>

            {/* Ayurvedic Pharmacology Grid */}
            <div className="mt-6 grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-3">
              <div className="rounded-[10px] border border-[#123D2A]/12 bg-[#F6F8F5] dark:bg-[#0D3324] p-4">
                <div className="text-[11px] font-semibold text-[#62756B] dark:text-[#A8C2AE]">{strings.doshaEffectLabel}</div>
                <div className="mt-1 text-xs font-medium text-[#0B3B2B] dark:text-[#F8F6ED]">{selectedPlant.doshaEffect}</div>
              </div>
              <div className="rounded-[10px] border border-[#123D2A]/12 bg-[#F6F8F5] dark:bg-[#0D3324] p-4">
                <div className="text-[11px] font-semibold text-[#62756B] dark:text-[#A8C2AE]">{strings.rasaTaste}</div>
                <div className="mt-1 text-xs font-medium text-[#0B3B2B] dark:text-[#F8F6ED]">{selectedPlant.rasa}</div>
              </div>
              <div className="rounded-[10px] border border-[#123D2A]/12 bg-[#F6F8F5] dark:bg-[#0D3324] p-4">
                <div className="text-[11px] font-semibold text-[#62756B] dark:text-[#A8C2AE]">{strings.viryaLabel}</div>
                <div className="mt-1 text-xs font-medium text-[#0B3B2B] dark:text-[#F8F6ED]">{selectedPlant.virya}</div>
              </div>
              <div className="rounded-[10px] border border-[#123D2A]/12 bg-[#F6F8F5] dark:bg-[#0D3324] p-4">
                <div className="text-[11px] font-semibold text-[#62756B] dark:text-[#A8C2AE]">
                  {strings.vipakaRegionLabel}
                </div>
                <div className="mt-1 text-xs font-medium text-[#0B3B2B] dark:text-[#F8F6ED]">
                  {selectedPlant.vipaka} · {selectedPlant.nativeRegion}
                </div>
              </div>
            </div>

            <div className="mt-4">
              <BotanicalTaxonomyFlow plant={selectedPlant} />
            </div>
          </motion.div>

          {/* Unique Shape Explanation Diagram (different visual shape per plant) */}
          <PlantExplanationDiagram plant={selectedPlant} />

          {/* Diagrammatic Representations: Dosha Balance + Dravyaguna & Plant Anatomy */}
          <div className="grid grid-cols-1 xl:grid-cols-2 gap-4">
            <DoshaBalanceDiagram
              title="Dosha Effect Diagram"
              subtitle={selectedPlant.doshaEffect}
              effects={parsePlantDoshaEffect(selectedPlant.doshaEffect)}
            />
            <DravyagunaDiagram plant={selectedPlant} />
          </div>

          {/* Dedicated Inline Plant Research LLM Chat with History */}
          <ResearchSearchLinks
            subject={selectedPlant.commonName.split(' (')[0]}
            scientificName={selectedPlant.scientificName}
            language={lang === 'Telugu' ? 'te' : lang === 'Hindi' ? 'hi' : 'en'}
            topicChips={[
              'Phytochemistry',
              'Clinical studies',
              'Classical formulations',
              'Contraindications',
              'Morphology & habitat',
            ]}
          />

          {/* Structured Botanical Monograph */}
          <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
            <div className="ayur-card bg-white p-6">
              <h2 className="font-heading text-base font-semibold text-[#26332D]">
                {strings.medicinalPropsParts}
              </h2>
              <div className="mt-3 flex flex-wrap gap-1.5">
                {selectedPlant.medicinalProperties.map((prop) => (
                  <span
                    key={prop}
                    className="rounded-full bg-[#E8EFE5] px-3 py-1 text-xs font-medium text-[#183D32]"
                  >
                    {prop}
                  </span>
                ))}
              </div>
              <h3 className="mt-4 text-xs font-semibold uppercase tracking-wider text-[#77877C]">
                {strings.plantPartsUsed}
              </h3>
              <p className="mt-1 text-xs text-[#26332D]">
                {selectedPlant.partsUsed.join(' · ')}
              </p>
              <h3 className="mt-4 text-xs font-semibold uppercase tracking-wider text-[#77877C]">
                {strings.associatedContexts}
              </h3>
              <p className="mt-1 text-xs text-[#26332D]">
                {selectedPlant.associatedSymptoms.join(' · ')}
              </p>
            </div>

            <div className="ayur-card bg-white p-6">
              <h2 className="font-heading text-base font-semibold text-[#26332D]">
                {strings.traditionalUsesLabel}
              </h2>
              <ul className="mt-3 space-y-2 text-xs leading-relaxed text-[#26332D]/85">
                {selectedPlant.traditionalUses.map((use) => (
                  <li key={use} className="flex items-start gap-2">
                    <span className="mt-1.5 h-1.5 w-1.5 rounded-full bg-[#397A5B] shrink-0" />
                    <span>{use}</span>
                  </li>
                ))}
              </ul>
            </div>

            <div className="ayur-card bg-[#E8EFE5]/45 p-6">
              <h2 className="font-heading text-base font-semibold text-[#183D32]">
                {strings.prepMethodsTitle}
              </h2>
              <ul className="mt-3 space-y-2 text-xs leading-relaxed text-[#26332D]">
                {selectedPlant.preparationMethods.map((method) => (
                  <li key={method} className="flex items-start gap-2">
                    <span className="mt-1.5 h-1.5 w-1.5 rounded-full bg-[#183D32] shrink-0" />
                    <span>{method}</span>
                  </li>
                ))}
              </ul>
            </div>

            <div className="ayur-card bg-[#F7F5ED] p-6 space-y-4">
              <div>
                <h2 className="flex items-center gap-1.5 font-heading text-base font-semibold text-[#183D32]">
                  <ShieldAlert className="h-4 w-4 text-amber-600" />
                  {strings.precautionsTitle}
                </h2>
                <ul className="mt-2 space-y-1.5 text-xs text-[#26332D]/85">
                  {selectedPlant.precautions.map((p) => (
                    <li key={p}>• {p}</li>
                  ))}
                </ul>
              </div>
              <div>
                <h3 className="text-xs font-semibold uppercase tracking-wider text-[#77877C]">
                  {strings.classicalReferencesLabel}
                </h3>
                <ul className="mt-1.5 space-y-1 text-xs text-[#26332D]">
                  {selectedPlant.references.map((r) => (
                    <li key={r}>• {r}</li>
                  ))}
                </ul>
              </div>
            </div>
          </div>
        </div>
      ) : (
        <div className="space-y-6">
          {/* Header */}
          <div>
            <span className="inline-flex items-center gap-1.5 rounded-full bg-[#E8EFE5] px-3 py-1 text-[11px] font-semibold text-[#183D32]">
              <BookOpen className="h-3.5 w-3.5" />
              {strings.kbBadge}
            </span>
            <h1 className="mt-2 font-heading text-3xl sm:text-4xl font-light tracking-tight text-[#26332D]">
              {strings.kbTitle}
            </h1>
            <p className="mt-1.5 text-sm text-[#77877C]">
              {strings.kbSubtitle}
            </p>
          </div>

          {/* Prominent Search & Filter Bar */}
          <section className="ayur-card bg-white dark:bg-[#103828] p-4 sm:p-5 space-y-3.5">
            <div className="flex items-center rounded-[10px] border border-[#123D2A]/14 dark:border-[#A8C2AE]/22 bg-[#F6F8F5] dark:bg-[#0D3324] px-4 py-2.5">
              <Search className="h-4 w-4 text-[#16834A] dark:text-[#8BCB55] shrink-0" />
              <input
                type="text"
                value={searchQuery}
                onChange={(e) => setSearchQuery(e.target.value)}
                placeholder={strings.searchPlaceholder}
                className="ml-3 w-full bg-transparent text-sm text-[#0B3B2B] dark:text-[#F8F6ED] placeholder:text-[#62756B] dark:placeholder:text-[#A8C2AE] focus:outline-none"
              />
            </div>

            <div className="flex flex-wrap gap-1.5">
              {KB_FILTERS.map((filter) => {
                const isActive = activeFilter === filter;
                return (
                  <button
                    key={filter}
                    type="button"
                    onClick={() => setActiveFilter(filter)}
                    className={`rounded-[8px] border px-3 py-1.5 text-xs font-medium transition ${
                      isActive
                        ? 'border-[#123D2A] bg-[#123D2A] text-white'
                        : 'border-[#123D2A]/12 dark:border-[#A8C2AE]/20 bg-[#F6F8F5] dark:bg-[#0D3324] text-[#123D2A] dark:text-[#F8F6ED] hover:border-[#16834A]/50'
                    }`}
                  >
                    {localizeKbFilter(filter, lang)}
                  </button>
                );
              })}
            </div>
          </section>

          {/* Plant Cards Grid */}
          {filteredPlants.length === 0 ? (
            <div className="ayur-card bg-white p-10 text-center">
              <Sprout className="mx-auto h-8 w-8 text-[#16834A]" />
              <h3 className="mt-3 font-heading text-lg font-medium text-[#26332D]">
                {strings.kbEmptyTitle}
              </h3>
              <p className="mt-1 text-xs text-[#77877C]">
                {strings.kbEmptyDesc}
              </p>
            </div>
          ) : (
            <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-5">
              {filteredPlants.map((plant) => {
                const isSaved = savedPlantIds.includes(plant.id);
                return (
                  <article
                    key={plant.id}
                    className="ayur-card bg-white overflow-hidden flex flex-col justify-between group"
                  >
                    <div>
                      <div className="relative h-48 bg-[#F2FAF8] overflow-hidden">
                        <motion.img
                          layoutId={`kb-img-${plant.id}`}
                          transition={{ type: 'spring', stiffness: 400, damping: 21 }}
                          src={plant.imageUrl}
                          alt={plant.commonName}
                          className="h-full w-full object-cover transition-transform duration-500 group-hover:scale-105"
                        />
                        <span className="absolute left-3.5 top-3.5 rounded-full bg-white/90 px-3 py-1 text-[11px] font-medium text-[#183D32] shadow-xs">
                          {plant.family}
                        </span>
                        <button
                          type="button"
                          onClick={() => toggleSavePlant(plant.id)}
                          aria-label={`Toggle save ${plant.commonName}`}
                          className="absolute right-3.5 top-3.5 flex h-8 w-8 items-center justify-center rounded-full bg-white/90 text-[#183D32] shadow-xs transition hover:bg-[#E8EFE5]"
                        >
                          {isSaved ? (
                            <BookmarkCheck className="h-4 w-4 text-[#397A5B]" />
                          ) : (
                            <Bookmark className="h-4 w-4" />
                          )}
                        </button>
                      </div>

                      <div className="p-5">
                        <h2 className="font-heading text-lg font-semibold text-[#26332D]">
                          {localizePlantTitle(plant.id, plant.commonName, lang)}
                        </h2>
                        <p className="text-xs italic text-[#397A5B]">{plant.scientificName}</p>

                        <div className="mt-3 flex flex-wrap gap-1.5">
                          {plant.medicinalProperties.slice(0, 3).map((prop) => (
                            <span
                              key={prop}
                              className="rounded-full bg-[#E8EFE5]/80 px-2.5 py-0.5 text-[11px] font-medium text-[#183D32]"
                            >
                              {prop}
                            </span>
                          ))}
                        </div>

                        <p className="mt-3 text-xs leading-relaxed text-[#77877C] line-clamp-2">
                          {plant.traditionalUses[0]}
                        </p>
                      </div>
                    </div>

                    <div className="px-5 pb-5">
                      <button
                        type="button"
                        onClick={() => openPlant(plant.id)}
                        className="w-full rounded-full bg-[#F7F5ED] py-2.5 text-xs font-semibold text-[#183D32] transition hover:bg-[#183D32] hover:text-white"
                      >
                        {strings.viewFullProfileArrow}
                      </button>
                    </div>
                  </article>
                );
              })}
            </div>
          )}
        </div>
      )}
    </LayoutGroup>
  );
};
