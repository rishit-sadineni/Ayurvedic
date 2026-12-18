import React, { useRef } from 'react';
import { useNavigate } from 'react-router-dom';
import { ArrowRight, ChevronLeft, ChevronRight, Sparkles } from 'lucide-react';
import { useApp } from '../../context/AppContext';
import { AYURVEDIC_PLANTS } from '../../data/knowledgeBase';
import { getLocalizedStrings } from '../../utils/i18n';
import { GlassButton } from '../glass/LiquidGlass';
import { PlantCard } from './PlantCard';

export const DiscoveryCarousel: React.FC = () => {
  const navigate = useNavigate();
  const { userProfile } = useApp();
  const scrollerRef = useRef<HTMLDivElement>(null);
  const strings = getLocalizedStrings(userProfile.preferences.language);

  const scrollByAmount = (direction: 'left' | 'right') => {
    if (!scrollerRef.current) return;
    const offset = direction === 'left' ? -330 : 330;
    scrollerRef.current.scrollBy({ left: offset, behavior: 'smooth' });
  };

  return (
    <section className="space-y-4 pt-2">
      <div className="flex flex-col sm:flex-row sm:items-end justify-between gap-3">
        <div>
          <span className="inline-flex items-center gap-1.5 text-[11px] font-semibold uppercase tracking-[0.14em] text-[#397A5B]">
            <Sparkles className="h-3.5 w-3.5 text-[#C2A36C]" />
            {strings.discoveryTag} · {AYURVEDIC_PLANTS.length}
          </span>
          <h2 className="mt-1 font-heading text-2xl sm:text-[28px] font-semibold text-[#183D32]">
            {strings.discoveryTitle}
          </h2>
          <p className="text-xs sm:text-sm text-[#77877C]">{strings.discoverySubtitle}</p>
        </div>

        <div className="flex items-center gap-2">
          <button
            type="button"
            onClick={() => scrollByAmount('left')}
            aria-label="Scroll plants left"
            className="flex h-9 w-9 items-center justify-center rounded-full glass-level-1 text-[#183D32] hover:bg-white/80"
          >
            <ChevronLeft className="h-4 w-4" />
          </button>
          <button
            type="button"
            onClick={() => scrollByAmount('right')}
            aria-label="Scroll plants right"
            className="flex h-9 w-9 items-center justify-center rounded-full glass-level-1 text-[#183D32] hover:bg-white/80"
          >
            <ChevronRight className="h-4 w-4" />
          </button>
          <GlassButton
            type="button"
            variant="forest"
            onClick={() => navigate('/knowledge-base')}
            className="px-4 py-2"
          >
            <span>{strings.exploreFullArchive}</span>
            <ArrowRight className="h-3.5 w-3.5 text-[#C2A36C]" />
          </GlassButton>
        </div>
      </div>

      <div
        ref={scrollerRef}
        className="flex gap-4 overflow-x-auto pb-3 snap-x snap-mandatory scroll-smooth"
      >
        {AYURVEDIC_PLANTS.map((plant) => (
          <PlantCard key={plant.id} plant={plant} compact />
        ))}
      </div>
    </section>
  );
};
