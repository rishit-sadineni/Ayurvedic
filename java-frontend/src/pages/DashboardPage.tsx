import React, { useMemo, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import {
  ArrowRight,
  BookOpen,
  Brain,
  FlaskConical,
  GitCompareArrows,
  Globe,
  HeartPulse,
  Leaf,
  Network,
  ShieldAlert,
  Sparkles,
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
  const { userProfile } = useApp();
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
      {/* Main Hero Welcome & Quick Actions */}
      <BotanicalHero />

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

          {/* Compact Selected Botanical Profile Strip (eliminates empty vertical gap & aligns columns) */}
          <GlassCard level={2} refraction className="p-5 sm:p-6 space-y-4">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div>
                <span className="inline-flex items-center gap-1.5 text-[11px] font-semibold uppercase tracking-[0.12em] text-[#397A5B]">
                  <Sparkles className="h-3.5 w-3.5 text-[#C2A36C]" />
                  {strings.dossierSubtitle} ·{' '}
                  {localizePlantTitle(selectedPlant.id, selectedPlant.commonName, lang).split(' (')[0]}
                </span>
                <h2 className="mt-0.5 font-heading text-xl font-semibold text-[#183D32]">
                  {strings.dossierHeading}
                </h2>
              </div>

              <div className="flex flex-wrap items-center gap-2">
                <button
                  type="button"
                  onClick={() =>
                    navigate(
                      `/ai-analysis?query=${encodeURIComponent(
                        `Explain the medicinal properties and preparations of ${selectedPlant.commonName}`
                      )}`
                    )
                  }
                  className="inline-flex items-center gap-1.5 rounded-full glass-level-4 px-3.5 py-1.5 text-xs font-medium text-white hover:brightness-110"
                >
                  <Brain className="h-3.5 w-3.5 text-[#C2A36C]" />
                  {strings.askAiAboutHerb}
                </button>
                <button
                  type="button"
                  onClick={() => navigate('/symptoms')}
                  className="inline-flex items-center gap-1.5 rounded-full glass-level-1 px-3.5 py-1.5 text-xs font-medium text-[#183D32] hover:bg-white/80"
                >
                  <HeartPulse className="h-3.5 w-3.5 text-[#397A5B]" />
                  {strings.symptomMatch}
                </button>
              </div>
            </div>

            <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-4 gap-3">
              <div className="rounded-2xl glass-level-1 p-3.5">
                <div className="text-[10px] font-semibold uppercase tracking-wider text-[#77877C]">
                  {strings.rasaTaste}
                </div>
                <div className="mt-1 text-xs font-semibold text-[#183D32]">
                  {selectedPlant.rasa}
                </div>
              </div>
              <div className="rounded-2xl glass-level-1 p-3.5">
                <div className="text-[10px] font-semibold uppercase tracking-wider text-[#77877C]">
                  {strings.viryaVipaka}
                </div>
                <div className="mt-1 text-xs font-semibold text-[#183D32]">
                  {selectedPlant.virya} · {selectedPlant.vipaka}
                </div>
              </div>
              <div className="rounded-2xl glass-level-1 p-3.5">
                <div className="text-[10px] font-semibold uppercase tracking-wider text-[#77877C]">
                  {strings.doshaAffinity}
                </div>
                <div className="mt-1 text-xs font-medium text-[#26332D] leading-snug">
                  {selectedPlant.doshaEffect}
                </div>
              </div>
              <div className="rounded-2xl glass-level-1 p-3.5">
                <div className="flex items-center gap-1 text-[10px] font-semibold uppercase tracking-wider text-[#77877C]">
                  <Globe className="h-3 w-3 text-[#397A5B]" />
                  {strings.nativeRegion}
                </div>
                <div className="mt-1 text-xs font-medium text-[#26332D] leading-snug">
                  {selectedPlant.nativeRegion}
                </div>
              </div>
            </div>

            <div className="grid grid-cols-1 md:grid-cols-2 gap-3 pt-1">
              <div className="rounded-2xl bg-white/55 border border-white/80 p-3.5">
                <div className="flex items-center gap-1.5 text-[11px] font-semibold uppercase tracking-wider text-[#397A5B]">
                  <FlaskConical className="h-3.5 w-3.5 text-[#C2A36C]" />
                  {strings.traditionalPreps}
                </div>
                <ul className="mt-2 space-y-1.5 text-xs text-[#26332D]">
                  {selectedPlant.preparationMethods.slice(0, 2).map((method) => (
                    <li key={method} className="flex items-start gap-2 leading-relaxed">
                      <span className="mt-1.5 h-1.5 w-1.5 rounded-full bg-[#397A5B] shrink-0" />
                      <span>{method}</span>
                    </li>
                  ))}
                </ul>
              </div>

              <div className="rounded-2xl bg-white/55 border border-white/80 p-3.5">
                <div className="flex items-center gap-1.5 text-[11px] font-semibold uppercase tracking-wider text-[#397A5B]">
                  <HeartPulse className="h-3.5 w-3.5 text-[#397A5B]" />
                  {strings.associatedWellnessFocus}
                </div>
                <div className="mt-2 flex flex-wrap gap-1.5">
                  {selectedPlant.associatedSymptoms.map((symptom) => (
                    <button
                      key={symptom}
                      type="button"
                      onClick={() => navigate(`/symptoms?select=${encodeURIComponent(symptom)}`)}
                      className="rounded-full bg-[#E8F5EB] border border-[#183D32]/10 px-2.5 py-1 text-[11px] font-medium text-[#183D32] hover:bg-[#183D32] hover:text-white"
                    >
                      {symptom}
                    </button>
                  ))}
                </div>
              </div>
            </div>
          </GlassCard>

          {/* Traditional Applications, Bioactives & Classical References Card */}
          <GlassCard level={2} refraction className="flex-1 flex flex-col justify-start p-5 sm:p-6 space-y-4">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div>
                <span className="inline-flex items-center gap-1.5 text-[11px] font-semibold uppercase tracking-[0.12em] text-[#397A5B]">
                  <BookOpen className="h-3.5 w-3.5 text-[#C2A36C]" />
                  {strings.verifiedKnowledgeArchive}
                </span>
                <h2 className="mt-0.5 font-heading text-xl font-semibold text-[#183D32]">
                  {strings.traditionalAppsHeading}
                </h2>
              </div>

              <button
                type="button"
                onClick={() => navigate('/identify')}
                className="inline-flex items-center gap-1.5 rounded-full glass-level-1 px-3.5 py-1.5 text-xs font-medium text-[#183D32] hover:bg-white/80"
              >
                <Leaf className="h-3.5 w-3.5 text-[#397A5B]" />
                {strings.identifyLiveSpecimen}
              </button>
            </div>

            {/* Editorial Botanical Overview & Anatomical Parts Used */}
            <div className="rounded-2xl bg-[#F7F5ED]/75 border border-[#C2A36C]/28 p-4 space-y-2.5">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <span className="text-[11px] font-semibold uppercase tracking-wider text-[#183D32]">
                  {strings.botanicalMonograph} · {selectedPlant.sanskritName}
                </span>
                <span className="text-[11px] font-medium text-[#397A5B]">
                  {selectedPlant.category}
                </span>
              </div>
              <p className="text-xs leading-relaxed text-[#26332D]">
                {selectedPlant.summary}
              </p>
              <div className="flex flex-wrap items-center gap-1.5 pt-0.5">
                <span className="text-[11px] font-semibold text-[#77877C] mr-1">
                  {strings.partsUsedLabel}
                </span>
                {selectedPlant.partsUsed.map((part) => (
                  <span
                    key={part}
                    className="rounded-full bg-white/85 border border-[#183D32]/10 px-2.5 py-0.5 text-[11px] font-medium text-[#183D32]"
                  >
                    {part}
                  </span>
                ))}
              </div>
            </div>

            <div className="grid grid-cols-1 md:grid-cols-2 gap-4 flex-1">
              <div className="rounded-2xl glass-level-1 p-4 flex flex-col justify-between space-y-3">
                <div className="space-y-2.5">
                  <div className="text-[11px] font-semibold uppercase tracking-wider text-[#397A5B]">
                    {strings.documentedTraditionalUses}
                  </div>
                  <ul className="space-y-2 text-xs text-[#26332D]">
                    {selectedPlant.traditionalUses.map((use) => (
                      <li key={use} className="flex items-start gap-2 leading-relaxed">
                        <span className="mt-1.5 h-1.5 w-1.5 rounded-full bg-[#397A5B] shrink-0" />
                        <span>{use}</span>
                      </li>
                    ))}
                  </ul>
                </div>

                <div className="pt-2 border-t border-[#183D32]/8 flex items-center justify-between text-[11px]">
                  <span className="text-[#77877C]">{strings.fullMonographDosages}</span>
                  <button
                    type="button"
                    onClick={() => navigate(`/knowledge-base?plant=${selectedPlant.id}`)}
                    className="inline-flex items-center gap-1 font-semibold text-[#183D32] hover:text-[#397A5B]"
                  >
                    {strings.openProfile}
                    <ArrowRight className="h-3 w-3" />
                  </button>
                </div>
              </div>

              <div className="flex flex-col justify-between gap-3">
                <div className="rounded-2xl glass-level-1 p-4">
                  <div className="text-[11px] font-semibold uppercase tracking-wider text-[#397A5B]">
                    {strings.activeProperties}
                  </div>
                  <div className="mt-2 flex flex-wrap gap-1.5">
                    {selectedPlant.medicinalProperties.map((prop) => (
                      <span
                        key={prop}
                        className="rounded-full bg-white/80 border border-[#183D32]/10 px-2.5 py-1 text-[11px] font-medium text-[#183D32]"
                      >
                        {prop}
                      </span>
                    ))}
                  </div>
                </div>

                <div className="flex-1 rounded-2xl bg-[#F7F5ED]/80 border border-[#C2A36C]/35 p-4 flex flex-col justify-between">
                  <div>
                    <div className="flex items-center gap-1.5 text-[11px] font-semibold uppercase tracking-wider text-[#183D32]">
                      <ShieldAlert className="h-3.5 w-3.5 text-[#C2A36C]" />
                      {strings.safetyClassicalAuthorities}
                    </div>
                    <p className="mt-1.5 text-xs leading-relaxed text-[#26332D]">
                      {selectedPlant.precautions[0]}
                    </p>
                  </div>
                  <div className="mt-2.5 pt-2 border-t border-[#183D32]/8 text-[11px] text-[#77877C]">
                    {selectedPlant.references.join(' · ')}
                  </div>
                </div>
              </div>
            </div>
          </GlassCard>
        </div>

        {/* RIGHT COLUMN: Analytics, Plant Intelligence & Recent Activity */}
        <div className="flex flex-col gap-5 h-full">
          <AnalyticsPanel />
          <PlantDetailsPanel plant={selectedPlant} focusedSection={focusedDetail} />
          <ActivityTimeline />
        </div>
      </div>

      {/* NEW FEATURE: Horizontal Medicinal Plant Discovery Carousel */}
      <DiscoveryCarousel />

      {/* Dark & Ivory Botanical Luxury Feature Launchers: Comparison & Knowledge Graph */}
      <section className="grid grid-cols-1 lg:grid-cols-2 gap-5 pt-2">
        <div className="ayur-card-dark p-6 sm:p-7 flex flex-col justify-between gap-5">
          <div>
            <span className="inline-flex items-center gap-1.5 rounded-full border border-[#C2A36C]/45 bg-white/10 px-3 py-1 text-[11px] font-semibold uppercase tracking-[0.12em] text-[#C2A36C]">
              <GitCompareArrows className="h-3.5 w-3.5" />
              {strings.sideBySideTag}
            </span>
            <h3 className="mt-3 font-heading text-2xl font-medium text-white">
              {strings.compareBotanicalsTitle}
            </h3>
            <p className="mt-2 text-sm leading-relaxed text-[#E8EFE5]/85">
              {strings.compareBotanicalsDesc}
            </p>
          </div>
          <div className="flex flex-wrap items-center gap-3">
            <button
              type="button"
              onClick={() => navigate(`/compare?left=${selectedPlant.id}&right=neem`)}
              className="inline-flex items-center gap-2 rounded-full bg-[#C2A36C] px-5 py-2.5 text-xs font-semibold text-[#183D32] hover:bg-[#d1b684]"
            >
              <span>{strings.compareNow}</span>
              <ArrowRight className="h-3.5 w-3.5" />
            </button>
          </div>
        </div>

        <div className="ayur-card-ivory p-6 sm:p-7 flex flex-col justify-between gap-5">
          <div>
            <span className="inline-flex items-center gap-1.5 rounded-full bg-[#E8EFE5] px-3 py-1 text-[11px] font-semibold uppercase tracking-[0.12em] text-[#183D32]">
              <Network className="h-3.5 w-3.5 text-[#397A5B]" />
              {strings.interactiveExplorerTag}
            </span>
            <h3 className="mt-3 font-heading text-2xl font-medium text-[#183D32]">
              {strings.knowledgeGraphTitle}
            </h3>
            <p className="mt-2 text-sm leading-relaxed text-[#77877C]">
              {strings.knowledgeGraphDesc}
            </p>
          </div>
          <div className="flex flex-wrap items-center gap-3">
            <button
              type="button"
              onClick={() => navigate(`/knowledge-graph?plant=${selectedPlant.id}`)}
              className="inline-flex items-center gap-2 rounded-full bg-[#183D32] px-5 py-2.5 text-xs font-semibold text-white hover:bg-[#245640]"
            >
              <span>{strings.launchKnowledgeGraph}</span>
              <ArrowRight className="h-3.5 w-3.5 text-[#C2A36C]" />
            </button>
          </div>
        </div>
      </section>
    </div>
  );
};
