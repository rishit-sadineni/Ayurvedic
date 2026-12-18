import React from 'react';
import { LayoutGroup, motion } from 'motion/react';
import { Box } from 'lucide-react';
import { useApp } from '../../context/AppContext';
import type { AyurvedicPlant } from '../../types/ayurveda';
import { localizePlantTitle } from '../../utils/i18n';
import { CAPSULE_SPRING } from '../../utils/motionVariants';

interface PlantSelectorProps {
  plants: AyurvedicPlant[];
  selectedPlantId: string;
  onSelect: (plantId: string) => void;
}

export const PlantSelector: React.FC<PlantSelectorProps> = ({
  plants,
  selectedPlantId,
  onSelect,
}) => {
  const { userProfile } = useApp();
  const lang = userProfile.preferences.language;

  return (
    <LayoutGroup id="centerpiece-plant-selector">
      <div
        role="tablist"
        aria-label="Featured Medicinal Plants"
        className="flex flex-wrap items-center justify-center gap-1.5 sm:gap-2"
      >
        {plants.map((plant) => {
          const isActive = plant.id === selectedPlantId;
          const shortName = localizePlantTitle(plant.id, plant.commonName, lang).split(' (')[0];
          const is3D = plant.id === 'tulsi';

          return (
            <button
              key={plant.id}
              type="button"
              role="tab"
              aria-selected={isActive}
              onClick={() => onSelect(plant.id)}
              className={`relative flex items-center gap-2 rounded-full px-3.5 py-1.5 text-xs font-medium transition-colors ${
                isActive
                  ? 'text-white'
                  : 'glass-level-1 text-[#26332D] hover:bg-white/75'
              }`}
            >
              {isActive && (
                <motion.span
                  layoutId="plant-selector-active-pill"
                  transition={CAPSULE_SPRING}
                  className="absolute inset-0 rounded-full glass-level-4"
                />
              )}
              <img
                src={plant.imageUrl}
                alt=""
                className="relative z-10 h-5 w-5 rounded-full object-cover border border-white/70 shrink-0"
              />
              <span className="relative z-10">{shortName}</span>
              {is3D && (
                <span
                  className={`relative z-10 inline-flex items-center gap-0.5 rounded-full px-1.5 py-0.5 text-[10px] font-semibold ${
                    isActive
                      ? 'bg-[#C2A36C] text-[#183D32]'
                      : 'bg-white/80 text-[#183D32]'
                  }`}
                >
                  <Box className="h-2.5 w-2.5" />
                  3D
                </span>
              )}
            </button>
          );
        })}
      </div>
    </LayoutGroup>
  );
};
