import React, { useMemo, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import {
  Activity,
  ArrowRight,
  Bookmark,
  BookOpen,
  BrainCircuit,
  FileChartColumn,
  FlaskConical,
  History,
  Leaf,
  ScanSearch,
  ShieldAlert,
  Sprout,
} from 'lucide-react';
import { GlassCard } from '../components/glass/LiquidGlass';
import { ActivityTimeline } from '../components/dashboard/ActivityTimeline';
import { AnalyticsPanel } from '../components/dashboard/AnalyticsPanel';
import { BotanicalHero } from '../components/dashboard/BotanicalHero';
import { DiscoveryCarousel } from '../components/dashboard/DiscoveryCarousel';
import { PlantDetailsPanel } from '../components/dashboard/PlantDetailsPanel';
import {
  PlantVisualization,
  type DetailSectionKey,
} from '../components/dashboard/PlantVisualization';
import { useApp } from '../context/AppContext';
import { AYURVEDIC_PLANTS } from '../data/knowledgeBase';
import { getLocalizedStrings, localizePlantTitle } from '../utils/i18n';

const FEATURED_PLANT_IDS = ['tulsi', 'neem', 'ashwagandha', 'turmeric', 'aloe-vera'] as const;

export const DashboardPage: React.FC = () => {
  const navigate = useNavigate();
  const { userProfile, identificationHistory, reports, savedPlants } = useApp();
  const [selectedPlantId, setSelectedPlantId] = useState<string>('tulsi');
  const [focusedDetail, setFocusedDetail] = useState<DetailSectionKey | null>(null);
  const lang = userProfile.preferences.language;
  const strings = getLocalizedStrings(lang);

  const featuredPlants = useMemo(
    () =>
      FEATURED_PLANT_IDS.map(
        (id) => AYURVEDIC_PLANTS.find((p) => p.id === id) || AYURVEDIC_PLANTS[0]
      ),
    []
  );

  const selectedPlant = useMemo(
    () => AYURVEDIC_PLANTS.find((p) => p.id === selectedPlantId) || AYURVEDIC_PLANTS[0],
    [selectedPlantId]
  );

  return (
    <div className="space-y-6 pb-4 animate-fade-slide">
      {/* Main Hero Welcome & Prominent Quick Access */}
      <BotanicalHero />

      {/* Live Workspace Summaries (Real Data + Honest Empty States) */}
      <section className="grid grid-cols-1 lg:grid-cols-3 gap-5">
        {/* Recently Identified Plants */}
        <GlassCard level={2} className="p-5 flex flex-col justify-between space-y-4">
          <div className="flex items-center justify-between gap-2">
            <div className="flex items-center gap-2">
              <History className="h-4 w-4 text-[#16834A] dark:text-[#8BCB55]" />
              <h2 className="font-heading text-base font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
                Recently Identified Plants
              </h2>
            </div>
            <button
              type="button"
              onClick={() => navigate('/identify')}
              className="text-xs font-semibold text-[#16834A] dark:text-[#8BCB55] hover:underline"
            >
              Scan
            </button>
          </div>

          {identificationHistory.length === 0 ? (
            <div className="rounded-2xl glass-level-1 p-4 text-center space-y-2.5">
              <p className="text-xs text-[#62756B] dark:text-[#A8C2AE]">
                No plant identifications recorded yet in this workspace.
              </p>
              <button
                type="button"
                onClick={() => navigate('/identify')}
                className="inline-flex items-center gap-1.5 rounded-full bg-[#16834A] px-3.5 py-1.5 text-xs font-semibold text-white hover:bg-[#123D2A]"
              >
                <ScanSearch className="h-3.5 w-3.5" />
                Identify First Plant
              </button>
            </div>
          ) : (
            <div className="space-y-2">
              {identificationHistory.slice(0, 3).map((item) => (
                <button
                  key={item.id}
                  type="button"
                  onClick={() => navigate('/identify')}
                  className="flex w-full items-center justify-between gap-3 rounded-2xl glass-level-1 px-3.5 py-2.5 text-left hover:border-[#16834A]/40"
                >
                  <div className="min-w-0">
                    <div className="truncate text-xs font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
                      {item.commonName}
                    </div>
                    <div className="truncate text-[11px] italic text-[#62756B] dark:text-[#A8C2AE]">
                      {item.scientificName} · {item.timestamp}
                    </div>
                  </div>
                  <span className="shrink-0 rounded-full bg-[#E9F4EC] dark:bg-[#16834A]/30 px-2.5 py-0.5 text-[11px] font-semibold text-[#123D2A] dark:text-[#8BCB55]">
                    {item.confidence}%
                  </span>
                </button>
              ))}
            </div>
          )}
        </GlassCard>

        {/* Recently Generated Reports */}
        <GlassCard level={2} className="p-5 flex flex-col justify-between space-y-4">
          <div className="flex items-center justify-between gap-2">
            <div className="flex items-center gap-2">
              <FileChartColumn className="h-4 w-4 text-[#16834A] dark:text-[#8BCB55]" />
              <h2 className="font-heading text-base font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
                Recent Reports
              </h2>
            </div>
            <button
              type="button"
              onClick={() => navigate('/reports')}
              className="text-xs font-semibold text-[#16834A] dark:text-[#8BCB55] hover:underline"
            >
              View All ({reports.length})
            </button>
          </div>

          {reports.length === 0 ? (
            <div className="rounded-2xl glass-level-1 p-4 text-center space-y-2">
              <p className="text-xs text-[#62756B] dark:text-[#A8C2AE]">
                No reports saved yet. Generate a report after identifying a plant, screening skin, or
                analyzing symptoms.
              </p>
            </div>
          ) : (
            <div className="space-y-2">
              {reports.slice(0, 3).map((rep) => (
                <button
                  key={rep.id}
                  type="button"
                  onClick={() => navigate('/reports')}
                  className="flex w-full items-center justify-between gap-3 rounded-2xl glass-level-1 px-3.5 py-2.5 text-left hover:border-[#16834A]/40"
                >
                  <div className="min-w-0">
                    <div className="truncate text-xs font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
                      {rep.title}
                    </div>
                    <div className="truncate text-[11px] text-[#62756B] dark:text-[#A8C2AE]">
                      {rep.type} · {rep.createdAt}
                    </div>
                  </div>
                  <ArrowRight className="h-3.5 w-3.5 shrink-0 text-[#62756B] dark:text-[#A8C2AE]" />
                </button>
              ))}
            </div>
          )}
        </GlassCard>

        {/* Saved Plants Summary */}
        <GlassCard level={2} className="p-5 flex flex-col justify-between space-y-4">
          <div className="flex items-center justify-between gap-2">
            <div className="flex items-center gap-2">
              <Bookmark className="h-4 w-4 text-[#C9A44C]" />
              <h2 className="font-heading text-base font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
                My Saved Plants ({savedPlants.length})
              </h2>
            </div>
            <button
              type="button"
              onClick={() => navigate('/saved')}
              className="text-xs font-semibold text-[#16834A] dark:text-[#8BCB55] hover:underline"
            >
              Manage
            </button>
          </div>

          {savedPlants.length === 0 ? (
            <div className="rounded-2xl glass-level-1 p-4 text-center space-y-2.5">
              <p className="text-xs text-[#62756B] dark:text-[#A8C2AE]">
                Your saved herbarium is empty. Bookmark medicinal species during exploration or plant
                scans.
              </p>
              <button
                type="button"
                onClick={() => navigate('/knowledge-base')}
                className="inline-flex items-center gap-1.5 rounded-full glass-level-1 px-3.5 py-1.5 text-xs font-semibold text-[#123D2A] dark:text-[#F8F6ED]"
              >
                <Sprout className="h-3.5 w-3.5 text-[#16834A] dark:text-[#8BCB55]" />
                Explore Plants
              </button>
            </div>
          ) : (
            <div className="space-y-2">
              {savedPlants.slice(0, 3).map((plant) => (
                <button
                  key={plant.id}
                  type="button"
                  onClick={() => navigate(`/knowledge-base?plant=${plant.id}`)}
                  className="flex w-full items-center gap-3 rounded-2xl glass-level-1 px-3 py-2 text-left hover:border-[#16834A]/40"
                >
                  <img
                    src={plant.imageUrl}
                    alt={plant.commonName}
                    className="h-9 w-9 rounded-xl object-cover shrink-0"
                  />
                  <div className="min-w-0 flex-1">
                    <div className="truncate text-xs font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
                      {plant.commonName}
                    </div>
                    <div className="truncate text-[11px] italic text-[#62756B] dark:text-[#A8C2AE]">
                      {plant.scientificName}
                    </div>
                  </div>
                </button>
              ))}
            </div>
          )}
        </GlassCard>
      </section>

      {/* Primary Multi-Column Intelligence Workspace */}
      <div className="grid grid-cols-1 xl:grid-cols-[1fr_410px] gap-6 items-stretch">
        {/* LEFT + CENTER COLUMN: Botanical Stage + Live Dravyaguna Dossier */}
        <div className="flex flex-col gap-5 h-full min-w-0">
          <PlantVisualization
            featuredPlants={featuredPlants}
            selectedPlant={selectedPlant}
            onSelectPlant={(id) => {
              setSelectedPlantId(id);
              setFocusedDetail('classification');
            }}
            onFocusDetail={(section) => {
              setFocusedDetail(section);
            }}
          />

          <GlassCard level={2} refraction className="p-5 sm:p-6 space-y-4">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div>
                <span className="inline-flex items-center gap-1.5 text-[11px] font-semibold uppercase tracking-[0.12em] text-[#16834A] dark:text-[#8BCB55]">
                  <Leaf className="h-3.5 w-3.5 text-[#C9A44C]" />
                  {strings.dossierSubtitle} ·{' '}
                  {localizePlantTitle(selectedPlant.id, selectedPlant.commonName, lang).split(' (')[0]}
                </span>
                <h2 className="mt-0.5 font-heading text-xl font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
                  {strings.dossierHeading}
                </h2>
              </div>

              <div className="flex flex-wrap items-center gap-2">
                <button
                  type="button"
                  onClick={() =>
                    navigate(
                      `/assistant?prompt=${encodeURIComponent(
                        `Explain the medicinal properties and preparations of ${selectedPlant.commonName}`
                      )}`
                    )
                  }
                  className="inline-flex items-center gap-1.5 rounded-full glass-level-4 px-3.5 py-1.5 text-xs font-medium text-white hover:brightness-110"
                >
                  <BrainCircuit className="h-3.5 w-3.5 text-[#C9A44C]" />
                  {strings.askAiAboutHerb}
                </button>
                <button
                  type="button"
                  onClick={() => navigate('/symptoms')}
                  className="inline-flex items-center gap-1.5 rounded-full glass-level-1 px-3.5 py-1.5 text-xs font-medium text-[#123D2A] dark:text-[#F8F6ED]"
                >
                  <Activity className="h-3.5 w-3.5 text-[#16834A] dark:text-[#8BCB55]" />
                  {strings.symptomMatch}
                </button>
              </div>
            </div>

            <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-3">
              <div className="rounded-2xl glass-level-1 p-3.5">
                <div className="text-[10px] font-semibold uppercase tracking-wider text-[#62756B] dark:text-[#A8C2AE]">
                  {strings.rasaTaste}
                </div>
                <div className="mt-1 text-xs font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
                  {selectedPlant.rasa}
                </div>
              </div>
              <div className="rounded-2xl glass-level-1 p-3.5">
                <div className="text-[10px] font-semibold uppercase tracking-wider text-[#62756B] dark:text-[#A8C2AE]">
                  {strings.viryaVipaka}
                </div>
                <div className="mt-1 text-xs font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
                  {selectedPlant.virya} · {selectedPlant.vipaka}
                </div>
              </div>
              <div className="rounded-2xl glass-level-1 p-3.5">
                <div className="text-[10px] font-semibold uppercase tracking-wider text-[#62756B] dark:text-[#A8C2AE]">
                  {strings.doshaAffinity}
                </div>
                <div className="mt-1 text-xs font-medium text-[#1E2E26] dark:text-[#F8F6ED] leading-snug">
                  {selectedPlant.doshaEffect}
                </div>
              </div>
              <div className="rounded-2xl glass-level-1 p-3.5">
                <div className="text-[10px] font-semibold uppercase tracking-wider text-[#62756B] dark:text-[#A8C2AE]">
                  {strings.nativeRegion}
                </div>
                <div className="mt-1 text-xs font-medium text-[#1E2E26] dark:text-[#F8F6ED] leading-snug">
                  {selectedPlant.nativeRegion}
                </div>
              </div>
            </div>

            <div className="grid grid-cols-1 md:grid-cols-2 gap-3 pt-1">
              <div className="rounded-2xl glass-level-1 p-3.5">
                <div className="flex items-center gap-1.5 text-[11px] font-semibold uppercase tracking-wider text-[#16834A] dark:text-[#8BCB55]">
                  <FlaskConical className="h-3.5 w-3.5 text-[#C9A44C]" />
                  {strings.traditionalPreps}
                </div>
                <ul className="mt-2 space-y-1.5 text-xs text-[#1E2E26] dark:text-[#F8F6ED]">
                  {selectedPlant.preparationMethods.slice(0, 2).map((method) => (
                    <li key={method} className="flex items-start gap-2 leading-relaxed">
                      <span className="mt-1.5 h-1.5 w-1.5 rounded-full bg-[#16834A] dark:bg-[#8BCB55] shrink-0" />
                      <span>{method}</span>
                    </li>
                  ))}
                </ul>
              </div>

              <div className="rounded-2xl glass-level-1 p-3.5">
                <div className="flex items-center gap-1.5 text-[11px] font-semibold uppercase tracking-wider text-[#16834A] dark:text-[#8BCB55]">
                  <Activity className="h-3.5 w-3.5" />
                  {strings.associatedWellnessFocus}
                </div>
                <div className="mt-2 flex flex-wrap gap-1.5">
                  {selectedPlant.associatedSymptoms.map((symptom) => (
                    <button
                      key={symptom}
                      type="button"
                      onClick={() => navigate(`/symptoms?select=${encodeURIComponent(symptom)}`)}
                      className="rounded-full bg-[#E9F4EC] dark:bg-[#16834A]/25 border border-[#123D2A]/10 dark:border-[#C9A44C]/25 px-2.5 py-1 text-[11px] font-medium text-[#123D2A] dark:text-[#F8F6ED] hover:bg-[#123D2A] hover:text-white"
                    >
                      {symptom}
                    </button>
                  ))}
                </div>
              </div>
            </div>
          </GlassCard>

          <GlassCard level={2} refraction className="flex-1 flex flex-col justify-start p-5 sm:p-6 space-y-4">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div>
                <span className="inline-flex items-center gap-1.5 text-[11px] font-semibold uppercase tracking-[0.12em] text-[#16834A] dark:text-[#8BCB55]">
                  <BookOpen className="h-3.5 w-3.5 text-[#C9A44C]" />
                  {strings.verifiedKnowledgeArchive}
                </span>
                <h2 className="mt-0.5 font-heading text-xl font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
                  {strings.traditionalAppsHeading}
                </h2>
              </div>

              <button
                type="button"
                onClick={() => navigate('/identify')}
                className="inline-flex items-center gap-1.5 rounded-full glass-level-1 px-3.5 py-1.5 text-xs font-medium text-[#123D2A] dark:text-[#F8F6ED]"
              >
                <ScanSearch className="h-3.5 w-3.5 text-[#16834A] dark:text-[#8BCB55]" />
                {strings.identifyLiveSpecimen}
              </button>
            </div>

            <div className="rounded-2xl glass-level-1 border border-[#C9A44C]/28 p-4 space-y-2.5">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <span className="text-[11px] font-semibold uppercase tracking-wider text-[#0B3B2B] dark:text-[#F8F6ED]">
                  {strings.botanicalMonograph} · {selectedPlant.sanskritName}
                </span>
                <span className="text-[11px] font-medium text-[#16834A] dark:text-[#8BCB55]">
                  {selectedPlant.category}
                </span>
              </div>
              <p className="text-xs leading-relaxed text-[#1E2E26] dark:text-[#F8F6ED]/90">
                {selectedPlant.summary}
              </p>
              <div className="flex flex-wrap items-center gap-1.5 pt-0.5">
                <span className="text-[11px] font-semibold text-[#62756B] dark:text-[#A8C2AE] mr-1">
                  {strings.partsUsedLabel}
                </span>
                {selectedPlant.partsUsed.map((part) => (
                  <span
                    key={part}
                    className="rounded-full bg-white/85 dark:bg-[#08291D]/80 border border-[#123D2A]/10 dark:border-[#C9A44C]/25 px-2.5 py-0.5 text-[11px] font-medium text-[#123D2A] dark:text-[#F8F6ED]"
                  >
                    {part}
                  </span>
                ))}
              </div>
            </div>

            <div className="grid grid-cols-1 md:grid-cols-2 gap-4 flex-1">
              <div className="rounded-2xl glass-level-1 p-4 flex flex-col justify-between space-y-3">
                <div className="space-y-2.5">
                  <div className="text-[11px] font-semibold uppercase tracking-wider text-[#16834A] dark:text-[#8BCB55]">
                    {strings.documentedTraditionalUses}
                  </div>
                  <ul className="space-y-2 text-xs text-[#1E2E26] dark:text-[#F8F6ED]">
                    {selectedPlant.traditionalUses.map((use) => (
                      <li key={use} className="flex items-start gap-2 leading-relaxed">
                        <span className="mt-1.5 h-1.5 w-1.5 rounded-full bg-[#16834A] dark:bg-[#8BCB55] shrink-0" />
                        <span>{use}</span>
                      </li>
                    ))}
                  </ul>
                </div>

                <div className="pt-2 border-t border-[#123D2A]/10 dark:border-[#C9A44C]/18 flex items-center justify-between text-[11px]">
                  <span className="text-[#62756B] dark:text-[#A8C2AE]">{strings.fullMonographDosages}</span>
                  <button
                    type="button"
                    onClick={() => navigate(`/knowledge-base?plant=${selectedPlant.id}`)}
                    className="inline-flex items-center gap-1 font-semibold text-[#123D2A] dark:text-[#8BCB55] hover:underline"
                  >
                    {strings.openProfile}
                    <ArrowRight className="h-3 w-3" />
                  </button>
                </div>
              </div>

              <div className="flex flex-col justify-between gap-3">
                <div className="rounded-2xl glass-level-1 p-4">
                  <div className="text-[11px] font-semibold uppercase tracking-wider text-[#16834A] dark:text-[#8BCB55]">
                    {strings.activeProperties}
                  </div>
                  <div className="mt-2 flex flex-wrap gap-1.5">
                    {selectedPlant.medicinalProperties.map((prop) => (
                      <span
                        key={prop}
                        className="rounded-full bg-white/80 dark:bg-[#08291D]/70 border border-[#123D2A]/10 dark:border-[#C9A44C]/25 px-2.5 py-1 text-[11px] font-medium text-[#123D2A] dark:text-[#F8F6ED]"
                      >
                        {prop}
                      </span>
                    ))}
                  </div>
                </div>

                <div className="flex-1 rounded-2xl glass-level-1 border border-[#C9A44C]/35 p-4 flex flex-col justify-between">
                  <div>
                    <div className="flex items-center gap-1.5 text-[11px] font-semibold uppercase tracking-wider text-[#0B3B2B] dark:text-[#F8F6ED]">
                      <ShieldAlert className="h-3.5 w-3.5 text-[#C9A44C]" />
                      {strings.safetyClassicalAuthorities}
                    </div>
                    <p className="mt-1.5 text-xs leading-relaxed text-[#1E2E26] dark:text-[#F8F6ED]/90">
                      {selectedPlant.precautions[0]}
                    </p>
                  </div>
                  <div className="mt-2.5 pt-2 border-t border-[#123D2A]/10 dark:border-[#C9A44C]/18 text-[11px] text-[#62756B] dark:text-[#A8C2AE]">
                    {selectedPlant.references.join(' · ')}
                  </div>
                </div>
              </div>
            </div>
          </GlassCard>
        </div>

        {/* RIGHT COLUMN */}
        <div className="flex flex-col gap-5 h-full">
          <AnalyticsPanel />
          <PlantDetailsPanel plant={selectedPlant} focusedSection={focusedDetail} />
          <ActivityTimeline />
        </div>
      </div>

      {/* Discovery Carousel */}
      <DiscoveryCarousel />

      {/* Botanical Comparison & Knowledge Graph */}
      <section className="grid grid-cols-1 lg:grid-cols-2 gap-5 pt-2">
        <div className="ayur-card-dark p-6 sm:p-7 flex flex-col justify-between gap-5">
          <div>
            <span className="inline-flex items-center gap-1.5 rounded-full border border-[#C9A44C]/45 bg-white/10 px-3 py-1 text-[11px] font-semibold uppercase tracking-[0.12em] text-[#C9A44C]">
              <BookOpen className="h-3.5 w-3.5" />
              {strings.sideBySideTag}
            </span>
            <h3 className="mt-3 font-heading text-2xl font-medium text-white">
              {strings.compareBotanicalsTitle}
            </h3>
            <p className="mt-2 text-sm leading-relaxed text-[#E9F4EC]/85">
              {strings.compareBotanicalsDesc}
            </p>
          </div>
          <div className="flex flex-wrap items-center gap-3">
            <button
              type="button"
              onClick={() => navigate(`/compare?left=${selectedPlant.id}&right=neem`)}
              className="inline-flex items-center gap-2 rounded-full bg-[#C9A44C] px-5 py-2.5 text-xs font-semibold text-[#0B3B2B] hover:brightness-105"
            >
              <span>{strings.compareNow}</span>
              <ArrowRight className="h-3.5 w-3.5" />
            </button>
          </div>
        </div>

        <div className="ayur-card-ivory p-6 sm:p-7 flex flex-col justify-between gap-5">
          <div>
            <span className="inline-flex items-center gap-1.5 rounded-full bg-[#E9F4EC] dark:bg-[#16834A]/30 px-3 py-1 text-[11px] font-semibold uppercase tracking-[0.12em] text-[#123D2A] dark:text-[#8BCB55]">
              <Sprout className="h-3.5 w-3.5" />
              {strings.interactiveExplorerTag}
            </span>
            <h3 className="mt-3 font-heading text-2xl font-medium text-[#0B3B2B] dark:text-[#F8F6ED]">
              {strings.knowledgeGraphTitle}
            </h3>
            <p className="mt-2 text-sm leading-relaxed text-[#62756B] dark:text-[#A8C2AE]">
              {strings.knowledgeGraphDesc}
            </p>
          </div>
          <div className="flex flex-wrap items-center gap-3">
            <button
              type="button"
              onClick={() => navigate(`/knowledge-graph?plant=${selectedPlant.id}`)}
              className="inline-flex items-center gap-2 rounded-full bg-[#123D2A] dark:bg-[#16834A] px-5 py-2.5 text-xs font-semibold text-white hover:bg-[#0B3B2B]"
            >
              <span>{strings.launchKnowledgeGraph}</span>
              <ArrowRight className="h-3.5 w-3.5 text-[#C9A44C]" />
            </button>
          </div>
        </div>
      </section>
    </div>
  );
};
