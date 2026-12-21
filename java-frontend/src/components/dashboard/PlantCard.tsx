import React, { useCallback } from 'react';
import { useNavigate } from 'react-router-dom';
import { motion } from 'motion/react';
import { Bookmark, BookOpen } from 'lucide-react';
import { useApp } from '../../context/AppContext';
import type { AyurvedicPlant } from '../../types/ayurveda';
import { getLocalizedStrings, localizePlantTitle } from '../../utils/i18n';

interface PlantCardProps {
  plant: AyurvedicPlant;
  compact?: boolean;
}

export const PlantCard: React.FC<PlantCardProps> = ({ plant, compact = false }) => {
  const navigate = useNavigate();
  const { savedPlantIds, toggleSavePlant, userProfile } = useApp();
  const isSaved = savedPlantIds.includes(plant.id);
  const lang = userProfile.preferences.language;
  const strings = getLocalizedStrings(lang);

  const handlePointerMove = useCallback((e: React.MouseEvent<HTMLElement>) => {
    const rect = e.currentTarget.getBoundingClientRect();
    const x = ((e.clientX - rect.left) / Math.max(rect.width, 1)) * 100;
    const y = ((e.clientY - rect.top) / Math.max(rect.height, 1)) * 100;
    e.currentTarget.style.setProperty('--mx', `${x.toFixed(1)}%`);
    e.currentTarget.style.setProperty('--my', `${y.toFixed(1)}%`);
  }, []);

  return (
    <motion.article
      onMouseMove={handlePointerMove}
      whileHover={{ y: -4 }}
      transition={{ duration: 0.28 }}
      className={`group liquid-refraction ayur-card flex flex-col justify-between overflow-hidden ${
        compact ? 'w-[280px] sm:w-[300px] shrink-0 snap-start' : 'w-full'
      }`}
    >
      <div>
        <div className="relative h-44 w-full overflow-hidden bg-[#E8F5EB]">
          <img
            src={plant.imageUrl}
            alt={plant.commonName}
            loading="lazy"
            className="h-full w-full object-cover transition-transform duration-700 group-hover:scale-105"
          />
          <div className="absolute inset-0 bg-gradient-to-t from-[#183D32]/58 via-transparent to-transparent" />

          <span className="absolute left-3 top-3 rounded-full glass-level-3 px-2.5 py-1 text-[11px] font-semibold text-[#183D32]">
            {plant.family}
          </span>

          <button
            type="button"
            onClick={(e) => {
              e.stopPropagation();
              toggleSavePlant(plant.id);
            }}
            aria-label={isSaved ? `Remove ${plant.commonName} from saved plants` : `Save ${plant.commonName}`}
            className={`absolute right-3 top-3 flex h-8 w-8 items-center justify-center rounded-full transition active:scale-90 ${
              isSaved
                ? 'glass-level-4 text-[#C9A44C]'
                : 'glass-level-3 text-[#123D2A] dark:text-[#F8F6ED] hover:bg-white'
            }`}
          >
            <Bookmark className={`h-4 w-4 ${isSaved ? 'fill-[#C9A44C]' : ''}`} />
          </button>

          <div className="absolute bottom-3 left-3 right-3 text-white">
            <div className="text-[11px] font-medium text-[#E8F5EB]">{plant.sanskritName}</div>
          </div>
        </div>

        <div className="p-4">
          <div className="text-[10.5px] font-medium text-[#397A5B] truncate">
            {plant.category}
          </div>
          <h3 className="mt-0.5 font-heading text-lg font-semibold text-[#183D32] leading-snug">
            {localizePlantTitle(plant.id, plant.commonName, lang)}
          </h3>
          <p className="text-xs italic text-[#77877C]">{plant.scientificName}</p>
          <p className="mt-2 line-clamp-2 text-xs leading-relaxed text-[#26332D]/85">
            {plant.summary}
          </p>
        </div>
      </div>

      <div className="flex items-center justify-between border-t border-[#183D32]/8 bg-white/35 px-4 py-3">
        <span className="truncate text-[11px] font-medium text-[#397A5B]">
          {plant.medicinalProperties[0]}
        </span>
        <button
          type="button"
          onClick={() => navigate(`/knowledge-base?plant=${plant.id}`)}
          className="inline-flex items-center gap-1 rounded-full glass-level-4 px-3 py-1.5 text-[11px] font-medium text-white hover:brightness-110 shrink-0"
        >
          <span>{strings.viewDetails}</span>
          <BookOpen className="h-3.5 w-3.5 text-[#C9A44C]" />
        </button>
      </div>
    </motion.article>
  );
};
