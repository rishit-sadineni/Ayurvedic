import React, { useMemo } from 'react';
import { useNavigate } from 'react-router-dom';
import {
  ArrowLeftRight,
  ArrowUpRight,
  BookOpen,
  FlaskConical,
  Leaf,
  ShieldAlert,
  Sparkles,
} from 'lucide-react';
import { useApp } from '../../context/AppContext';
import { AYURVEDIC_PLANTS } from '../../data/knowledgeBase';
import { getLocalizedStrings, localizePlantTitle } from '../../utils/i18n';

interface PlantComparisonProps {
  leftId: string;
  rightId: string;
  onChangeLeft: (id: string) => void;
  onChangeRight: (id: string) => void;
  onSwap: () => void;
}

export const PlantComparison: React.FC<PlantComparisonProps> = ({
  leftId,
  rightId,
  onChangeLeft,
  onChangeRight,
  onSwap,
}) => {
  const navigate = useNavigate();
  const { openChatWithPrompt, userProfile } = useApp();
  const lang = userProfile.preferences.language;
  const strings = getLocalizedStrings(lang);

  const leftPlant = useMemo(
    () => AYURVEDIC_PLANTS.find((p) => p.id === leftId) || AYURVEDIC_PLANTS[0],
    [leftId]
  );
  const rightPlant = useMemo(
    () => AYURVEDIC_PLANTS.find((p) => p.id === rightId) || AYURVEDIC_PLANTS[1],
    [rightId]
  );

  const sharedProperties = useMemo(
    () =>
      leftPlant.medicinalProperties.filter((prop) =>
        rightPlant.medicinalProperties.some(
          (rp) => rp.toLowerCase() === prop.toLowerCase()
        )
      ),
    [leftPlant, rightPlant]
  );

  const comparisonRows: {
    label: string;
    icon: React.ComponentType<{ className?: string }>;
    leftContent: React.ReactNode;
    rightContent: React.ReactNode;
  }[] = [
    {
      label: strings.rowScientificFamily,
      icon: Leaf,
      leftContent: (
        <div>
          <p className="font-semibold italic text-[#183D32]">{leftPlant.scientificName}</p>
          <p className="mt-1 text-xs text-[#77877C]">
            {strings.familyLabel}: {leftPlant.family} · {leftPlant.sanskritName}
          </p>
        </div>
      ),
      rightContent: (
        <div>
          <p className="font-semibold italic text-[#183D32]">{rightPlant.scientificName}</p>
          <p className="mt-1 text-xs text-[#77877C]">
            {strings.familyLabel}: {rightPlant.family} · {rightPlant.sanskritName}
          </p>
        </div>
      ),
    },
    {
      label: strings.rowDravyaguna,
      icon: Sparkles,
      leftContent: (
        <div className="space-y-1 text-xs text-[#26332D]">
          <p>
            <strong>{strings.rasaLabel}:</strong> {leftPlant.rasa}
          </p>
          <p>
            <strong>{strings.viryaLabel}:</strong> {leftPlant.virya} ·{' '}
            <strong>{strings.vipakaLabel}:</strong> {leftPlant.vipaka}
          </p>
          <p className="text-[#397A5B] font-medium">{leftPlant.doshaEffect}</p>
        </div>
      ),
      rightContent: (
        <div className="space-y-1 text-xs text-[#26332D]">
          <p>
            <strong>{strings.rasaLabel}:</strong> {rightPlant.rasa}
          </p>
          <p>
            <strong>{strings.viryaLabel}:</strong> {rightPlant.virya} ·{' '}
            <strong>{strings.vipakaLabel}:</strong> {rightPlant.vipaka}
          </p>
          <p className="text-[#397A5B] font-medium">{rightPlant.doshaEffect}</p>
        </div>
      ),
    },
    {
      label: strings.rowPartsUsed,
      icon: Leaf,
      leftContent: (
        <div className="flex flex-wrap gap-1.5">
          {leftPlant.partsUsed.map((part) => (
            <span
              key={part}
              className="rounded-full bg-[#E8EFE5] px-2.5 py-1 text-xs font-medium text-[#183D32]"
            >
              {part}
            </span>
          ))}
        </div>
      ),
      rightContent: (
        <div className="flex flex-wrap gap-1.5">
          {rightPlant.partsUsed.map((part) => (
            <span
              key={part}
              className="rounded-full bg-[#E8EFE5] px-2.5 py-1 text-xs font-medium text-[#183D32]"
            >
              {part}
            </span>
          ))}
        </div>
      ),
    },
    {
      label: strings.rowTraditionalUses,
      icon: BookOpen,
      leftContent: (
        <ul className="space-y-1.5 text-xs text-[#26332D]">
          {leftPlant.traditionalUses.map((u) => (
            <li key={u} className="flex items-start gap-2">
              <span className="mt-1.5 h-1.5 w-1.5 rounded-full bg-[#397A5B] shrink-0" />
              <span>{u}</span>
            </li>
          ))}
        </ul>
      ),
      rightContent: (
        <ul className="space-y-1.5 text-xs text-[#26332D]">
          {rightPlant.traditionalUses.map((u) => (
            <li key={u} className="flex items-start gap-2">
              <span className="mt-1.5 h-1.5 w-1.5 rounded-full bg-[#C2A36C] shrink-0" />
              <span>{u}</span>
            </li>
          ))}
        </ul>
      ),
    },
    {
      label: strings.rowPrepMethods,
      icon: FlaskConical,
      leftContent: (
        <ul className="space-y-1.5 text-xs text-[#26332D]">
          {leftPlant.preparationMethods.map((m) => (
            <li key={m} className="rounded-xl bg-[#F7F5ED] px-3 py-2">
              {m}
            </li>
          ))}
        </ul>
      ),
      rightContent: (
        <ul className="space-y-1.5 text-xs text-[#26332D]">
          {rightPlant.preparationMethods.map((m) => (
            <li key={m} className="rounded-xl bg-[#F7F5ED] px-3 py-2">
              {m}
            </li>
          ))}
        </ul>
      ),
    },
    {
      label: strings.rowSafetyPrecautions,
      icon: ShieldAlert,
      leftContent: (
        <ul className="space-y-1.5 text-xs text-[#26332D]">
          {leftPlant.precautions.map((p) => (
            <li key={p} className="rounded-xl border border-[#C2A36C]/35 bg-[#F7F5ED]/75 p-2.5">
              {p}
            </li>
          ))}
        </ul>
      ),
      rightContent: (
        <ul className="space-y-1.5 text-xs text-[#26332D]">
          {rightPlant.precautions.map((p) => (
            <li key={p} className="rounded-xl border border-[#C2A36C]/35 bg-[#F7F5ED]/75 p-2.5">
              {p}
            </li>
          ))}
        </ul>
      ),
    },
    {
      label: strings.rowReferences,
      icon: BookOpen,
      leftContent: (
        <ul className="space-y-1 text-xs text-[#77877C]">
          {leftPlant.references.map((ref) => (
            <li key={ref}>— {ref}</li>
          ))}
        </ul>
      ),
      rightContent: (
        <ul className="space-y-1 text-xs text-[#77877C]">
          {rightPlant.references.map((ref) => (
            <li key={ref}>— {ref}</li>
          ))}
        </ul>
      ),
    },
  ];

  return (
    <div className="space-y-6">
      {/* Selector Bar */}
      <section className="ayur-card bg-white p-5 sm:p-6">
        <div className="grid grid-cols-1 md:grid-cols-[1fr_auto_1fr] items-center gap-4">
          {/* Left Plant Selector */}
          <div className="flex items-center gap-3 rounded-2xl bg-[#F7F5ED] p-3 border border-[#183D32]/10">
            <img
              src={leftPlant.imageUrl}
              alt={leftPlant.commonName}
              className="h-14 w-14 rounded-xl object-cover shrink-0 border border-[#183D32]/10"
            />
            <div className="flex-1 min-w-0">
              <label
                htmlFor="compare-left"
                className="block text-[11px] font-semibold uppercase tracking-wider text-[#77877C]"
              >
                {strings.firstBotanical}
              </label>
              <select
                id="compare-left"
                value={leftPlant.id}
                onChange={(e) => onChangeLeft(e.target.value)}
                className="mt-1 w-full bg-transparent font-heading text-base font-semibold text-[#183D32] focus:outline-none"
              >
                {AYURVEDIC_PLANTS.map((p) => (
                  <option key={p.id} value={p.id}>
                    {localizePlantTitle(p.id, p.commonName, lang)} ({p.scientificName})
                  </option>
                ))}
              </select>
            </div>
          </div>

          {/* Swap Button */}
          <div className="flex justify-center">
            <button
              type="button"
              onClick={onSwap}
              aria-label="Swap compared plants"
              className="flex h-11 w-11 items-center justify-center rounded-full bg-[#183D32] text-[#C2A36C] shadow-md hover:bg-[#245640] hover:rotate-180 transition-transform duration-300"
            >
              <ArrowLeftRight className="h-4 w-4" />
            </button>
          </div>

          {/* Right Plant Selector */}
          <div className="flex items-center gap-3 rounded-2xl bg-[#E8EFE5]/70 p-3 border border-[#183D32]/10">
            <img
              src={rightPlant.imageUrl}
              alt={rightPlant.commonName}
              className="h-14 w-14 rounded-xl object-cover shrink-0 border border-[#183D32]/10"
            />
            <div className="flex-1 min-w-0">
              <label
                htmlFor="compare-right"
                className="block text-[11px] font-semibold uppercase tracking-wider text-[#77877C]"
              >
                {strings.secondBotanical}
              </label>
              <select
                id="compare-right"
                value={rightPlant.id}
                onChange={(e) => onChangeRight(e.target.value)}
                className="mt-1 w-full bg-transparent font-heading text-base font-semibold text-[#183D32] focus:outline-none"
              >
                {AYURVEDIC_PLANTS.map((p) => (
                  <option key={p.id} value={p.id}>
                    {localizePlantTitle(p.id, p.commonName, lang)} ({p.scientificName})
                  </option>
                ))}
              </select>
            </div>
          </div>
        </div>

        {/* Shared Highlight Banner + AI Compare Button */}
        <div className="mt-4 flex flex-wrap items-center justify-between gap-3 border-t border-[#183D32]/8 pt-4">
          <div className="flex flex-wrap items-center gap-2 text-xs text-[#26332D]">
            <span className="font-semibold text-[#183D32]">{strings.documentedOverlap}</span>
            {sharedProperties.length > 0 ? (
              sharedProperties.map((prop) => (
                <span
                  key={prop}
                  className="rounded-full bg-[#E8EFE5] px-2.5 py-0.5 text-[11px] font-medium text-[#183D32]"
                >
                  {prop}
                </span>
              ))
            ) : (
              <span className="text-[#77877C]">
                {strings.complementaryProfiles} ({leftPlant.virya} vs. {rightPlant.virya})
              </span>
            )}
          </div>

          <button
            type="button"
            onClick={() =>
              openChatWithPrompt(
                `Compare ${leftPlant.commonName} (${leftPlant.scientificName}) and ${rightPlant.commonName} (${rightPlant.scientificName}) using their Ayurvedic Rasa, Virya, and traditional uses.`
              )
            }
            className="inline-flex items-center gap-1.5 rounded-full bg-[#183D32] px-4 py-2 text-xs font-medium text-white hover:bg-[#245640]"
          >
            <Sparkles className="h-3.5 w-3.5 text-[#C2A36C]" />
            {strings.askAiCompareBoth}
          </button>
        </div>
      </section>

      {/* Side-by-Side Comparison Matrix */}
      <section className="ayur-card overflow-hidden">
        <div className="grid grid-cols-1 md:grid-cols-2 border-b border-[#C2A36C]/25 glass-level-4 text-white">
          <div className="flex items-center justify-between gap-3 p-5 border-b md:border-b-0 md:border-r border-white/10">
            <div>
              <span className="text-[11px] uppercase tracking-wider text-[#C2A36C]">
                {strings.specimenA}
              </span>
              <h3 className="font-heading text-xl font-semibold">
                {localizePlantTitle(leftPlant.id, leftPlant.commonName, lang)}
              </h3>
            </div>
            <button
              type="button"
              onClick={() => navigate(`/knowledge-base?plant=${leftPlant.id}`)}
              className="inline-flex items-center gap-1 rounded-full bg-white/10 px-3 py-1.5 text-xs text-white hover:bg-white/20"
            >
              {strings.profileBtn} <ArrowUpRight className="h-3.5 w-3.5 text-[#C2A36C]" />
            </button>
          </div>
          <div className="flex items-center justify-between gap-3 p-5">
            <div>
              <span className="text-[11px] uppercase tracking-wider text-[#C2A36C]">
                {strings.specimenB}
              </span>
              <h3 className="font-heading text-xl font-semibold">
                {localizePlantTitle(rightPlant.id, rightPlant.commonName, lang)}
              </h3>
            </div>
            <button
              type="button"
              onClick={() => navigate(`/knowledge-base?plant=${rightPlant.id}`)}
              className="inline-flex items-center gap-1 rounded-full bg-white/10 px-3 py-1.5 text-xs text-white hover:bg-white/20"
            >
              {strings.profileBtn} <ArrowUpRight className="h-3.5 w-3.5 text-[#C2A36C]" />
            </button>
          </div>
        </div>

        <div className="divide-y divide-[#183D32]/8">
          {comparisonRows.map((row) => {
            const Icon = row.icon;
            return (
              <div key={row.label} className="p-5">
                <div className="mb-3 flex items-center gap-2 text-xs font-semibold uppercase tracking-wider text-[#397A5B]">
                  <Icon className="h-3.5 w-3.5 text-[#C2A36C]" />
                  {row.label}
                </div>
                <div className="grid grid-cols-1 md:grid-cols-2 gap-4">
                  <div className="rounded-2xl border border-[#183D32]/8 bg-white p-3.5">
                    {row.leftContent}
                  </div>
                  <div className="rounded-2xl border border-[#183D32]/8 bg-[#F7F5ED]/45 p-3.5">
                    {row.rightContent}
                  </div>
                </div>
              </div>
            );
          })}
        </div>
      </section>
    </div>
  );
};
