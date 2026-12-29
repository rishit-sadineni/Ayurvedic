import React, { useEffect, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import { AnimatePresence, motion } from 'motion/react';
import {
  ArrowUpRight,
  BookOpen,
  ChevronDown,
  FlaskConical,
  GitCompareArrows,
  Layers,
  Leaf,
  ShieldAlert,
} from 'lucide-react';
import { useApp } from '../../context/AppContext';
import { AYURVEDIC_PLANTS } from '../../data/knowledgeBase';
import type { AyurvedicPlant } from '../../types/ayurveda';
import { getLocalizedStrings, localizePlantTitle } from '../../utils/i18n';
import { GlassButton, GlassCard } from '../glass/LiquidGlass';
import type { DetailSectionKey } from './BotanicalVisualization';

interface PlantDetailsPanelProps {
  plant?: AyurvedicPlant;
  focusedSection?: DetailSectionKey | null;
}

export const PlantDetailsPanel: React.FC<PlantDetailsPanelProps> = ({
  plant = AYURVEDIC_PLANTS[0],
  focusedSection,
}) => {
  const navigate = useNavigate();
  const { userProfile } = useApp();
  const lang = userProfile.preferences.language;
  const strings = getLocalizedStrings(lang);
  const [openSection, setOpenSection] = useState<DetailSectionKey>('classification');

  useEffect(() => {
    if (focusedSection) {
      setOpenSection(focusedSection);
    }
  }, [focusedSection]);

  const sections: {
    key: DetailSectionKey;
    title: string;
    icon: React.ComponentType<{ className?: string }>;
    content: React.ReactNode;
  }[] = [
    {
      key: 'classification',
      title: strings.sectionClassification,
      icon: Layers,
      content: (
        <div className="space-y-2 text-xs text-[#26332D]">
          <div className="grid grid-cols-2 gap-2">
            <div className="rounded-xl glass-level-1 p-2.5">
              <div className="text-[10px] uppercase tracking-wider text-[#77877C]">{strings.familyLabel}</div>
              <div className="mt-0.5 font-semibold text-[#183D32]">{plant.family}</div>
            </div>
            <div className="rounded-xl glass-level-1 p-2.5">
              <div className="text-[10px] uppercase tracking-wider text-[#77877C]">{strings.viryaLabel}</div>
              <div className="mt-0.5 font-semibold text-[#183D32]">{plant.virya}</div>
            </div>
          </div>
          <p className="leading-relaxed">
            <strong className="text-[#183D32]">{strings.rasaLabel}:</strong> {plant.rasa} ·{' '}
            <strong className="text-[#183D32]">{strings.vipakaLabel}:</strong> {plant.vipaka}
          </p>
          <p className="leading-relaxed text-[#77877C]">{plant.doshaEffect}</p>
        </div>
      ),
    },
    {
      key: 'uses',
      title: strings.sectionUsesParts,
      icon: Leaf,
      content: (
        <div className="space-y-2.5 text-xs text-[#26332D]">
          <div className="flex flex-wrap gap-1.5">
            {plant.partsUsed.map((part) => (
              <span
                key={part}
                className="rounded-full bg-[#E8F5EB] px-2.5 py-0.5 text-[11px] font-medium text-[#183D32]"
              >
                {part}
              </span>
            ))}
          </div>
          <ul className="space-y-1.5">
            {plant.traditionalUses.map((use) => (
              <li key={use} className="flex items-start gap-2 leading-relaxed">
                <span className="mt-1.5 h-1.5 w-1.5 rounded-full bg-[#397A5B] shrink-0" />
                <span>{use}</span>
              </li>
            ))}
          </ul>
        </div>
      ),
    },
    {
      key: 'properties',
      title: strings.sectionPropertiesPreps,
      icon: FlaskConical,
      content: (
        <div className="space-y-2.5 text-xs text-[#26332D]">
          <div className="flex flex-wrap gap-1.5">
            {plant.medicinalProperties.map((prop) => (
              <span
                key={prop}
                className="rounded-full glass-level-1 px-2.5 py-0.5 text-[11px] font-medium text-[#183D32]"
              >
                {prop}
              </span>
            ))}
          </div>
          <div className="space-y-1">
            {plant.preparationMethods.map((method) => (
              <div
                key={method}
                className="rounded-xl bg-white/70 px-3 py-2 text-xs text-[#26332D]"
              >
                {method}
              </div>
            ))}
          </div>
        </div>
      ),
    },
    {
      key: 'safety',
      title: strings.sectionSafetyRefs,
      icon: ShieldAlert,
      content: (
        <div className="space-y-2.5 text-xs">
          <div className="space-y-1.5 rounded-xl bg-[#F7F5ED]/80 border border-[#C2A36C]/35 p-3 text-[#26332D]">
            {plant.precautions.map((precaution) => (
              <p key={precaution} className="leading-relaxed">
                • {precaution}
              </p>
            ))}
          </div>
          <div className="space-y-1">
            <div className="flex items-center gap-1.5 text-[11px] font-semibold uppercase tracking-wider text-[#77877C]">
              <BookOpen className="h-3 w-3 text-[#397A5B]" />
              {strings.sourcesTitle}
            </div>
            {plant.references.map((ref) => (
              <p key={ref} className="text-[11px] text-[#77877C]">
                — {ref}
              </p>
            ))}
          </div>
        </div>
      ),
    },
  ];

  return (
    <GlassCard level={2} refraction className="overflow-hidden">
      {/* Level 4 Deep Tinted Liquid Glass Header */}
      <div className="glass-level-4 p-5 text-white rounded-t-[26px]">
        <div className="flex items-start justify-between gap-3">
          <div className="min-w-0">
            <span className="inline-flex items-center gap-1.5 text-[11px] font-semibold uppercase tracking-[0.14em] text-[#C2A36C]">
              {strings.plantIntelligenceTag}
            </span>
            <h2 className="mt-1 font-heading text-xl font-semibold text-white">
              {localizePlantTitle(plant.id, plant.commonName, lang)}
            </h2>
            <p className="text-xs italic text-[#E8F5EB]">
              {plant.scientificName} · {plant.sanskritName}
            </p>
          </div>
          <span className="rounded-full border border-[#C2A36C]/45 bg-white/10 px-2.5 py-1 text-[11px] font-medium text-[#F7F5ED] shrink-0">
            {plant.family}
          </span>
        </div>
        <p className="mt-2.5 text-xs leading-relaxed text-[#E8F5EB]/92">{plant.summary}</p>
      </div>

      {/* Expandable Glass Sections */}
      <div className="divide-y divide-[#183D32]/8 px-5">
        {sections.map((section) => {
          const Icon = section.icon;
          const isOpen = openSection === section.key;
          return (
            <div key={section.key} className="py-3">
              <button
                type="button"
                onClick={() => setOpenSection(section.key)}
                aria-expanded={isOpen}
                className="flex w-full items-center justify-between gap-2 text-left"
              >
                <span className="flex items-center gap-2 text-xs font-semibold text-[#183D32]">
                  <Icon className="h-3.5 w-3.5 text-[#397A5B] shrink-0" />
                  {section.title}
                </span>
                <ChevronDown
                  className={`h-4 w-4 shrink-0 text-[#77877C] transition-transform duration-200 ${
                    isOpen ? 'rotate-180 text-[#183D32]' : ''
                  }`}
                />
              </button>

              <AnimatePresence initial={false}>
                {isOpen && (
                  <motion.div
                    initial={{ height: 0, opacity: 0 }}
                    animate={{ height: 'auto', opacity: 1 }}
                    exit={{ height: 0, opacity: 0 }}
                    transition={{ duration: 0.22 }}
                    className="overflow-hidden"
                  >
                    <div className="pt-2.5 pb-1">{section.content}</div>
                  </motion.div>
                )}
              </AnimatePresence>
            </div>
          );
        })}
      </div>

      <div className="flex items-center gap-2 border-t border-[#183D32]/8 bg-white/35 px-5 py-3.5">
        <GlassButton
          type="button"
          variant="forest"
          onClick={() => navigate(`/knowledge-base?plant=${plant.id}`)}
          className="flex-1 py-2"
        >
          <span>{strings.viewFullProfile}</span>
          <ArrowUpRight className="h-3.5 w-3.5 text-[#C2A36C]" />
        </GlassButton>
        <GlassButton
          type="button"
          variant="glass"
          onClick={() => navigate(`/compare?left=${plant.id}`)}
          className="px-3.5 py-2"
        >
          <GitCompareArrows className="h-3.5 w-3.5 text-[#397A5B]" />
          {strings.compareBtn}
        </GlassButton>
      </div>
    </GlassCard>
  );
};
