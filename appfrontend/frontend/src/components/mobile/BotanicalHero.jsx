import { useState } from 'react';
import { AnimatePresence, motion } from 'motion/react';
import { ArrowUpRight, ChevronDown, ChevronUp, Info, Sparkles } from 'lucide-react';
import { GlassButton, GlassCard } from './glass';
import { APPLE_SPRING, BOUNCE_SPRING } from '../../theme/mobileMotion';
import { useMobileApp } from '../../context/MobileAppContext';

const FEATURED_PLANTS = [
  {
    id: 'P001',
    name: 'Tulsi',
    scientific: 'Ocimum tenuiflorum',
    family: 'Lamiaceae',
    badge: 'Sacred Adaptogen',
    image: '/images/hero/tulsi-pot.jpg',
    thumb: '/images/species/P001.jpg',
    note: 'DIMPSAR verified species (P001) • Ovate, serrate, pubescent green leaves.',
  },
  {
    id: 'P031',
    name: 'Neem',
    scientific: 'Azadirachta indica',
    family: 'Meliaceae',
    badge: 'Botanical Classic',
    image: '/images/hero/neem-pot.jpg',
    thumb: '/images/species/P031.jpg',
    note: 'DIMPSAR verified species (P031) • Glossy compound serrated leaflets.',
  },
  {
    id: 'P007',
    name: 'Ashwagandha',
    scientific: 'Withania somnifera',
    family: 'Solanaceae',
    badge: 'Rasayana Herb',
    image: '/images/hero/ashwagandha-pot.jpg',
    thumb: '/images/species/P007.jpg',
    note: 'DIMPSAR verified species (P007) • Velvety ovate leaves with entire margin.',
  },
  {
    id: 'TURMERIC',
    name: 'Turmeric',
    scientific: 'Curcuma longa',
    family: 'Zingiberaceae',
    badge: 'Golden Rhizome',
    image: '/images/hero/turmeric-pot.jpg',
    thumb: '/images/hero/turmeric-pot.jpg',
    note: 'Classical Ayurvedic botanical reference • Broad oblong leaves & rhizome.',
  },
  {
    id: 'P002',
    name: 'Aloe Vera',
    scientific: 'Aloe barbadensis',
    family: 'Asphodelaceae',
    badge: 'Succulent Gel',
    image: '/images/hero/aloe-pot.jpg',
    thumb: '/images/species/P002.jpg',
    note: 'DIMPSAR verified species (P002) • Lanceolate succulent denticulate leaves.',
  },
];

export default function BotanicalHero({ onOpenPlant, onStartScan }) {
  const { t } = useMobileApp();
  const [selectedIdx, setSelectedIdx] = useState(0);
  const [expanded, setExpanded] = useState(false);
  const [tilt, setTilt] = useState({ rx: 0, ry: 0 });

  const active = FEATURED_PLANTS[selectedIdx];

  const handlePointerMove = (e) => {
    const rect = e.currentTarget.getBoundingClientRect();
    const x = (e.clientX - rect.left) / rect.width - 0.5;
    const y = (e.clientY - rect.top) / rect.height - 0.5;
    setTilt({ rx: Math.round(-y * 10), ry: Math.round(x * 12) });
  };

  return (
    <GlassCard level={2} className="relative overflow-hidden p-4">
      {/* Top Pill Tags */}
      <div className="flex items-center justify-between gap-2">
        <span className="glass-level-1 inline-flex items-center gap-1.5 rounded-full px-3 py-1 text-[11px] font-bold text-[#B5F43B]">
          <Sparkles className="h-3.5 w-3.5" aria-hidden="true" />
          {t.home.heroBadges?.[active.id] || active.badge}
        </span>
        <span className="text-[11px] font-medium italic text-[#DCE9C5]">{active.family}</span>
      </div>

      {/* Interactive 3D Tilt Potted Plant inside Luminous Deep Botanical Frame */}
      <div className="relative mt-3 flex flex-col items-center">
        <div
          aria-hidden="true"
          className="pointer-events-none absolute top-3 h-56 w-56 rounded-full border border-[#B5F43B]/45 bg-[#B5F43B]/15 blur-xl"
        />

        <div
          onPointerMove={handlePointerMove}
          onPointerLeave={() => setTilt({ rx: 0, ry: 0 })}
          style={{
            transform: `perspective(800px) rotateX(${tilt.rx}deg) rotateY(${tilt.ry}deg)`,
            transition: 'transform 180ms ease-out',
          }}
          className="relative overflow-hidden rounded-[2rem] border border-[#DCE9C5]/30 bg-[#122C1D]/70 p-2 shadow-[0_18px_42px_-12px_rgba(2,10,5,0.75)]"
        >
          <AnimatePresence mode="wait">
            <motion.div
              key={active.id}
              initial={{ opacity: 0, scale: 0.94, y: 10 }}
              animate={{ opacity: 1, scale: 1, y: 0 }}
              exit={{ opacity: 0, scale: 0.94, y: -10 }}
              transition={APPLE_SPRING}
              className="animate-botanical-float relative"
            >
              <img
                src={active.image}
                alt={`${active.name} (${active.scientific}) in ceramic pot`}
                width={260}
                height={320}
                className="h-64 w-56 rounded-[1.5rem] object-cover sm:h-72 sm:w-64"
              />
              {/* Frosted Dark Botanical Caption Strip */}
              <div className="glass-level-3 absolute inset-x-2.5 bottom-2.5 flex items-center justify-between gap-2 rounded-2xl px-3.5 py-2">
                <div className="min-w-0">
                  <h2 className="truncate font-editorial text-lg font-bold text-[#F5F2DF]">
                    {active.name}
                  </h2>
                  <p className="truncate text-[11px] italic text-[#DCE9C5]">
                    {active.scientific}
                  </p>
                </div>
                {active.id.startsWith('P') && onOpenPlant && (
                  <motion.button
                    type="button"
                    whileTap={{ scale: 0.9 }}
                    transition={BOUNCE_SPRING}
                    onClick={() => onOpenPlant(active.id)}
                    aria-label={`Open ${active.name} details`}
                    className="inline-flex h-10 w-10 shrink-0 items-center justify-center rounded-full bg-gradient-to-br from-[#B5F43B] to-[#56DE4B] text-[#0E1F15] shadow-[0_0_16px_rgba(181,244,59,0.5)]"
                  >
                    <ArrowUpRight className="h-4 w-4" aria-hidden="true" />
                  </motion.button>
                )}
              </div>
            </motion.div>
          </AnimatePresence>
        </div>
      </div>

      {/* Circular Thumbnail Plant Selector Pills */}
      <div
        role="tablist"
        aria-label="Featured medicinal plants"
        className="no-scrollbar mt-4 flex gap-2 overflow-x-auto pb-1"
      >
        {FEATURED_PLANTS.map((p, idx) => {
          const selected = idx === selectedIdx;
          return (
            <motion.button
              key={p.id}
              type="button"
              role="tab"
              aria-selected={selected}
              whileTap={{ scale: 0.95 }}
              transition={BOUNCE_SPRING}
              onClick={() => setSelectedIdx(idx)}
              className={`inline-flex min-h-[44px] shrink-0 items-center gap-2 rounded-full border py-1 pl-1.5 pr-3.5 text-xs font-semibold transition ${
                selected
                  ? 'border-[#B5F43B]/75 bg-[#F5F2DF] text-[#183D28] shadow-sm'
                  : 'border-[#DCE9C5]/25 bg-white/10 text-[#F5F2DF] hover:bg-white/15'
              }`}
            >
              <img
                src={p.thumb}
                alt=""
                width={30}
                height={30}
                className="h-7 w-7 rounded-full object-cover"
              />
              <span>{p.name}</span>
            </motion.button>
          );
        })}
      </div>

      {/* Expandable Botanical Details + Lime Scan Pill */}
      <div className="mt-3 flex items-center justify-between gap-2 border-t border-white/15 pt-3">
        <button
          type="button"
          aria-expanded={expanded}
          onClick={() => setExpanded((v) => !v)}
          className="inline-flex min-h-[42px] items-center gap-1.5 text-xs font-semibold text-[#DCE9C5] hover:text-white"
        >
          <Info className="h-3.5 w-3.5 text-[#B5F43B]" aria-hidden="true" />
          <span>{t.home.botanicalInfo}</span>
          {expanded ? <ChevronUp className="h-4 w-4" /> : <ChevronDown className="h-4 w-4" />}
        </button>

        {onStartScan && (
          <GlassButton variant="emerald" onClick={onStartScan} className="min-h-[42px] px-4 py-2 text-xs">
            {t.home.scanLeafBtn}
          </GlassButton>
        )}
      </div>

      <AnimatePresence>
        {expanded && (
          <motion.div
            initial={{ height: 0, opacity: 0 }}
            animate={{ height: 'auto', opacity: 1 }}
            exit={{ height: 0, opacity: 0 }}
            className="overflow-hidden"
          >
            <p className="pt-2 text-xs leading-relaxed text-[#DCE9C5]">{active.note}</p>
          </motion.div>
        )}
      </AnimatePresence>
    </GlassCard>
  );
}
