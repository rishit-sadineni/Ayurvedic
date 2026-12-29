import React, { useState } from 'react';
import { useNavigate } from 'react-router-dom';
import { AnimatePresence, motion } from 'motion/react';
import {
  ArrowUpRight,
  BookmarkCheck,
  BookmarkPlus,
  BookOpen,
  Layers,
  Leaf,
  ShieldCheck,
} from 'lucide-react';
import { useApp } from '../../context/AppContext';
import type { AyurvedicPlant } from '../../types/ayurveda';
import { getLocalizedStrings, localizePlantTitle } from '../../utils/i18n';
import { LIQUID_SPRING } from '../../utils/motionVariants';
import { GlassButton, GlassCard } from '../glass/LiquidGlass';
import { PlantSelector } from './PlantSelector';
import { Tulsi3DViewer } from './Tulsi3DViewer';

export type DetailSectionKey = 'classification' | 'uses' | 'properties' | 'safety';

interface BotanicalVisualizationProps {
  featuredPlants: AyurvedicPlant[];
  selectedPlant: AyurvedicPlant;
  onSelectPlant: (plantId: string) => void;
  onFocusDetail?: (sectionKey: DetailSectionKey) => void;
}

interface AnnotationPoint {
  id: string;
  sectionKey: DetailSectionKey;
  icon: React.ComponentType<{ className?: string }>;
  label: string;
  value: string;
  extraTitle: string;
  extraText: string;
  hotspotPos: { top: string; left: string };
  anchor: { x: number; y: number };
  ctrl: { x: number; y: number };
  cardEdge: { x: number; y: number };
}

export const BotanicalVisualization: React.FC<BotanicalVisualizationProps> = ({
  featuredPlants,
  selectedPlant,
  onSelectPlant,
  onFocusDetail,
}) => {
  const navigate = useNavigate();
  const { latestIdentification, savedPlantIds, toggleSavePlant, userProfile } = useApp();
  const [activeMarkerId, setActiveMarkerId] = useState<string | null>(null);
  const lang = userProfile.preferences.language;
  const strings = getLocalizedStrings(lang);

  const isSaved = savedPlantIds.includes(selectedPlant.id);

  const hasLivePrediction =
    latestIdentification !== null &&
    !latestIdentification.isSamplePreview &&
    (latestIdentification.scientificName.toLowerCase() ===
      selectedPlant.scientificName.toLowerCase() ||
      latestIdentification.commonName
        .toLowerCase()
        .includes(selectedPlant.commonName.split(' ')[0].toLowerCase()));

  const annotations: AnnotationPoint[] = [
    {
      id: 'name',
      sectionKey: 'classification',
      icon: Leaf,
      label: localizePlantTitle(selectedPlant.id, selectedPlant.commonName, lang).split(' (')[0],
      value: selectedPlant.scientificName,
      extraTitle: strings.botanicalIdentity,
      extraText: `${selectedPlant.sanskritName} · ${selectedPlant.nativeRegion}`,
      hotspotPos: { top: `${(122 / 440) * 100}%`, left: `${(248 / 760) * 100}%` },
      anchor: { x: 248, y: 122 },
      ctrl: { x: 372, y: 108 },
      cardEdge: { x: 492, y: 118 },
    },
    {
      id: 'confidence',
      sectionKey: 'properties',
      icon: ShieldCheck,
      label: hasLivePrediction ? strings.aiMatchConfidence : strings.keyBioactives,
      value: hasLivePrediction
        ? `${latestIdentification.confidence}% ${strings.confidenceMatch}`
        : selectedPlant.medicinalProperties.slice(0, 2).join(' · '),
      extraTitle: strings.pharmacologicalAction,
      extraText: selectedPlant.medicinalProperties.join(', '),
      hotspotPos: { top: `${(188 / 440) * 100}%`, left: `${(274 / 760) * 100}%` },
      anchor: { x: 274, y: 188 },
      ctrl: { x: 386, y: 182 },
      cardEdge: { x: 492, y: 186 },
    },
    {
      id: 'classification',
      sectionKey: 'classification',
      icon: Layers,
      label: `${strings.familyLabel}: ${selectedPlant.family}`,
      value: `${strings.viryaLabel}: ${selectedPlant.virya}`,
      extraTitle: strings.dravyagunaEnergetics,
      extraText: `${strings.rasaLabel}: ${selectedPlant.rasa} · ${selectedPlant.doshaEffect}`,
      hotspotPos: { top: `${(256 / 440) * 100}%`, left: `${(264 / 760) * 100}%` },
      anchor: { x: 264, y: 256 },
      ctrl: { x: 380, y: 252 },
      cardEdge: { x: 492, y: 254 },
    },
    {
      id: 'uses',
      sectionKey: 'uses',
      icon: BookOpen,
      label: strings.partsCitations,
      value: selectedPlant.partsUsed.slice(0, 2).join(' · '),
      extraTitle: strings.classicalReference,
      extraText: selectedPlant.references[0] || 'Ayurvedic Pharmacopoeia of India',
      hotspotPos: { top: `${(324 / 440) * 100}%`, left: `${(278 / 760) * 100}%` },
      anchor: { x: 278, y: 324 },
      ctrl: { x: 388, y: 322 },
      cardEdge: { x: 492, y: 322 },
    },
  ];

  const isTulsi3D = selectedPlant.id === 'tulsi';

  return (
    <GlassCard level={2} hoverLift={false} refraction={false} className="flex flex-col justify-between p-4 sm:p-6">
      {/* Top Specimen Bar */}
      <div className="flex flex-wrap items-center justify-between gap-2 z-20">
        <span className="inline-flex items-center gap-1.5 rounded-[8px] glass-level-1 px-3 py-1 text-[11px] font-semibold text-[#183D32] dark:text-[#F8F6ED]">
          <Leaf className="h-3 w-3 text-[#16834A] dark:text-[#8BCB55]" />
          {isTulsi3D ? strings.stage3dBadge : strings.stagePhotoBadge}
        </span>

        <div className="flex items-center gap-2">
          <GlassButton
            type="button"
            variant={isSaved ? 'forest' : 'glass'}
            onClick={() => toggleSavePlant(selectedPlant.id)}
            className="px-3 py-1.5"
          >
            {isSaved ? (
              <BookmarkCheck className="h-3.5 w-3.5 text-[#C2A36C]" />
            ) : (
              <BookmarkPlus className="h-3.5 w-3.5 text-[#397A5B]" />
            )}
            <span>{isSaved ? strings.savedBadge : strings.savePlant}</span>
          </GlassButton>

          <GlassButton
            type="button"
            variant="ivory"
            onClick={() => navigate(`/knowledge-base?plant=${selectedPlant.id}`)}
            className="px-3 py-1.5"
          >
            <span>{strings.fullProfile}</span>
            <ArrowUpRight className="h-3.5 w-3.5" />
          </GlassButton>
        </div>
      </div>

      {/* Central Specimen + Curved Connectors + Expanding Liquid Glass Annotations */}
      <div className="relative my-3 flex min-h-[390px] sm:min-h-[440px] w-full flex-col sm:flex-row items-center justify-center">
        {/* Curved Botanical Connector SVG */}
        <svg
          viewBox="0 0 760 440"
          preserveAspectRatio="none"
          aria-hidden="true"
          className="hidden sm:block pointer-events-none absolute inset-0 h-full w-full z-10"
        >
          {annotations.map((pt) => {
            const highlighted = activeMarkerId === pt.id;
            return (
              <g key={pt.id}>
                <path
                  d={`M ${pt.anchor.x} ${pt.anchor.y} Q ${pt.ctrl.x} ${pt.ctrl.y} ${pt.cardEdge.x} ${pt.cardEdge.y}`}
                  fill="none"
                  stroke={highlighted ? '#C2A36C' : '#183D32'}
                  strokeOpacity={highlighted ? 0.92 : 0.24}
                  strokeWidth={highlighted ? 2.2 : 1.35}
                  vectorEffect="non-scaling-stroke"
                  style={{ transition: 'stroke 0.25s ease, stroke-opacity 0.25s ease' }}
                />
                <circle
                  cx={pt.anchor.x}
                  cy={pt.anchor.y}
                  r={highlighted ? 7 : 4.8}
                  fill="#FFFFFF"
                  stroke={highlighted ? '#C2A36C' : '#183D32'}
                  strokeWidth="1.6"
                />
                <circle
                  cx={pt.anchor.x}
                  cy={pt.anchor.y}
                  r="2.4"
                  fill={highlighted ? '#C2A36C' : '#397A5B'}
                />
              </g>
            );
          })}
        </svg>

        {/* Interactive Hotspot Dots on Desktop */}
        <div className="hidden sm:block pointer-events-none absolute inset-0 z-20">
          {annotations.map((pt) => {
            const highlighted = activeMarkerId === pt.id;
            return (
              <button
                key={`hotspot-${pt.id}`}
                type="button"
                aria-label={`Inspect ${pt.label}`}
                onMouseEnter={() => setActiveMarkerId(pt.id)}
                onMouseLeave={() => setActiveMarkerId(null)}
                onClick={() => onFocusDetail?.(pt.sectionKey)}
                style={{ top: pt.hotspotPos.top, left: pt.hotspotPos.left }}
                className="pointer-events-auto absolute -translate-x-1/2 -translate-y-1/2 h-6 w-6 rounded-full flex items-center justify-center"
              >
                <span
                  className={`absolute inset-0 rounded-full transition-transform duration-300 ${
                    highlighted
                      ? 'scale-125 bg-[#C2A36C]/40'
                      : 'scale-90 bg-[#397A5B]/20'
                  }`}
                />
                <span
                  className={`relative h-2.5 w-2.5 rounded-full border border-white transition-transform duration-200 ${
                    highlighted ? 'scale-125 bg-[#C2A36C]' : 'bg-[#183D32]'
                  }`}
                />
              </button>
            );
          })}
        </div>

        {/* Center Specimen Canvas / Photography */}
        <div className="relative flex h-[340px] sm:h-[430px] flex-1 w-full items-center justify-center">
          {/* Atmospheric Radial Halo */}
          <div
            aria-hidden="true"
            className="pointer-events-none absolute h-[290px] w-[290px] sm:h-[340px] sm:w-[340px] rounded-full bg-radial from-white/90 via-[#E8F5EB]/55 to-transparent border border-white/75 shadow-[inset_0_0_50px_rgba(194,163,108,0.12)]"
          />

          <AnimatePresence mode="wait">
            {isTulsi3D ? (
              <motion.div
                key="tulsi-3d"
                initial={{ opacity: 0, scale: 0.96 }}
                animate={{ opacity: 1, scale: 1 }}
                exit={{ opacity: 0, scale: 0.96 }}
                transition={{ duration: 0.34 }}
                className="relative z-10 h-full w-full max-w-[440px]"
              >
                <Tulsi3DViewer defaultMagnification={3} />
              </motion.div>
            ) : (
              <motion.div
                key={selectedPlant.id}
                initial={{ opacity: 0, y: 12, scale: 0.95 }}
                animate={{ opacity: 1, y: 0, scale: 1 }}
                exit={{ opacity: 0, y: -10, scale: 0.96 }}
                transition={LIQUID_SPRING}
                className="relative z-10 flex flex-col items-center justify-center px-4"
              >
                <div className="group relative h-[260px] w-[260px] sm:h-[320px] sm:w-[320px] rounded-full p-2.5 glass-level-3 animate-float-slow overflow-hidden">
                  <img
                    src={selectedPlant.imageUrl}
                    alt={selectedPlant.commonName}
                    className="h-full w-full rounded-full object-cover transition-transform duration-700 group-hover:scale-105"
                  />
                  <div className="pointer-events-none absolute inset-x-0 bottom-3.5 flex justify-center">
                    <span className="rounded-full glass-level-4 px-3.5 py-1 text-[11px] font-medium text-[#F7F5ED]">
                      {selectedPlant.sanskritName}
                    </span>
                  </div>
                </div>
                <div
                  aria-hidden="true"
                  className="mt-3 h-4 w-44 rounded-full bg-[#183D32]/14 blur-md"
                />
              </motion.div>
            )}
          </AnimatePresence>
        </div>

        {/* Right Floating Liquid Glass Annotations */}
        <div className="hidden sm:flex flex-col justify-center gap-2.5 w-[252px] lg:w-[270px] shrink-0 z-20">
          {annotations.map((pt) => {
            const Icon = pt.icon;
            const expanded = activeMarkerId === pt.id;

            return (
              <motion.div
                key={pt.id}
                layout
                transition={LIQUID_SPRING}
                onMouseEnter={() => setActiveMarkerId(pt.id)}
                onMouseLeave={() => setActiveMarkerId(null)}
              >
                <button
                  type="button"
                  onClick={() => onFocusDetail?.(pt.sectionKey)}
                  className={`w-full rounded-[20px] px-3.5 py-2.5 text-left transition-all ${
                    expanded
                      ? 'glass-level-4 -translate-x-1'
                      : 'glass-level-3 hover:bg-white/90'
                  }`}
                >
                  <div className="flex items-center gap-2">
                    <Icon
                      className={`h-3.5 w-3.5 shrink-0 transition-transform ${
                        expanded ? 'text-[#C2A36C] scale-110' : 'text-[#397A5B]'
                      }`}
                    />
                    <span
                      className={`truncate text-xs font-semibold ${
                        expanded ? 'text-white' : 'text-[#183D32]'
                      }`}
                    >
                      {pt.label}
                    </span>
                  </div>
                  <div
                    className={`mt-0.5 truncate text-[11px] ${
                      expanded ? 'text-[#E8F5EB]' : 'text-[#77877C]'
                    }`}
                  >
                    {pt.value}
                  </div>

                  <AnimatePresence>
                    {expanded && (
                      <motion.div
                        initial={{ opacity: 0, height: 0 }}
                        animate={{ opacity: 1, height: 'auto' }}
                        exit={{ opacity: 0, height: 0 }}
                        transition={{ duration: 0.2 }}
                        className="overflow-hidden"
                      >
                        <div className="mt-2 border-t border-white/15 pt-1.5">
                          <div className="text-[10px] font-semibold uppercase tracking-wider text-[#C2A36C]">
                            {pt.extraTitle}
                          </div>
                          <p className="mt-0.5 text-[11px] leading-snug text-[#F7F5ED]">
                            {pt.extraText}
                          </p>
                        </div>
                      </motion.div>
                    )}
                  </AnimatePresence>
                </button>
              </motion.div>
            );
          })}
        </div>
      </div>

      {/* Mobile Compact Annotations */}
      <div className="mb-3 grid grid-cols-2 gap-2 sm:hidden z-20">
        {annotations.map((pt) => {
          const Icon = pt.icon;
          return (
            <button
              key={pt.id}
              type="button"
              onClick={() => onFocusDetail?.(pt.sectionKey)}
              className="rounded-2xl glass-level-3 p-2.5 text-left"
            >
              <div className="flex items-center gap-1.5 text-xs font-semibold text-[#183D32]">
                <Icon className="h-3.5 w-3.5 shrink-0 text-[#397A5B]" />
                <span className="truncate">{pt.label}</span>
              </div>
              <div className="mt-0.5 truncate text-[11px] text-[#77877C]">{pt.value}</div>
            </button>
          );
        })}
      </div>

      {/* Interactive Botanical Selector */}
      <div className="pt-2.5 border-t border-[#183D32]/8 z-20">
        <PlantSelector
          plants={featuredPlants}
          selectedPlantId={selectedPlant.id}
          onSelect={onSelectPlant}
        />
      </div>
    </GlassCard>
  );
};
