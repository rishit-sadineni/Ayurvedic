import { useState } from 'react';
import { AnimatePresence, motion } from 'motion/react';
import { ChevronDown, ChevronUp, Info, Leaf } from 'lucide-react';
import { GlassCard } from './glass';
import { useMobileApp } from '../../context/MobileAppContext';

const SHOWCASE_PLANTS = [
  {
    id: 'P001',
    name: 'Tulsi',
    scientific: 'Ocimum tenuiflorum',
    family: 'Lamiaceae',
    badge: 'Sacred Adaptogen',
    leafColor: '#245640',
    accentColor: '#397A5B',
    shape: 'ovate',
    note: 'Indexed in DIMPSAR leaf catalog (P001) • Ovate, serrate, pubescent green leaves.',
  },
  {
    id: 'P031',
    name: 'Neem',
    scientific: 'Azadirachta indica',
    family: 'Meliaceae',
    badge: 'Botanical Classic',
    leafColor: '#183D32',
    accentColor: '#2D6A4F',
    shape: 'pinnate',
    note: 'Indexed in DIMPSAR leaf catalog (P031) • Compound serrated leaflets.',
  },
  {
    id: 'P007',
    name: 'Ashwagandha',
    scientific: 'Withania somnifera',
    family: 'Solanaceae',
    badge: 'Rasayana Herb',
    leafColor: '#397A5B',
    accentColor: '#52B788',
    shape: 'broad',
    note: 'Indexed in DIMPSAR leaf catalog (P007) • Ovate-elliptic leaves with entire margin.',
  },
  {
    id: 'TURMERIC',
    name: 'Turmeric',
    scientific: 'Curcuma longa',
    family: 'Zingiberaceae',
    badge: 'Golden Rhizome',
    leafColor: '#2D6A4F',
    accentColor: '#C2A36C',
    shape: 'lance',
    note: 'Classical Ayurvedic botanical reference • Broad oblong leaves & golden rhizome.',
  },
  {
    id: 'P002',
    name: 'Aloe Vera',
    scientific: 'Aloe barbadensis',
    family: 'Asphodelaceae',
    badge: 'Succulent Gel',
    leafColor: '#397A5B',
    accentColor: '#A8BBA3',
    shape: 'succulent',
    note: 'Indexed in DIMPSAR leaf catalog (P002) • Lanceolate succulent denticulate leaves.',
  },
];

function RealisticPotSvg({ plant }) {
  return (
    <svg
      viewBox="0 0 260 270"
      className="h-56 w-56 drop-shadow-[0_18px_24px_rgba(24,61,50,0.18)] sm:h-64 sm:w-64"
      aria-hidden="true"
    >
      <defs>
        <linearGradient id="ceramicPot" x1="0" y1="0" x2="1" y2="1">
          <stop offset="0%" stopColor="#FFFFFF" />
          <stop offset="65%" stopColor="#F3F1E8" />
          <stop offset="100%" stopColor="#DFDDD1" />
        </linearGradient>
        <linearGradient id="potRim" x1="0" y1="0" x2="1" y2="0">
          <stop offset="0%" stopColor="#EAE7DC" />
          <stop offset="50%" stopColor="#FFFFFF" />
          <stop offset="100%" stopColor="#DCD9CB" />
        </linearGradient>
        <radialGradient id="potHalo" cx="50%" cy="45%" r="50%">
          <stop offset="0%" stopColor="#A8BBA3" stopOpacity="0.45" />
          <stop offset="100%" stopColor="#E8F5EB" stopOpacity="0" />
        </radialGradient>
      </defs>

      {/* Soft Aura & Ground Shadow */}
      <circle cx="130" cy="110" r="95" fill="url(#potHalo)" />
      <ellipse cx="130" cy="248" rx="64" ry="11" fill="#183D32" fillOpacity="0.14" />

      {/* Botanical Foliage with Gentle Sway */}
      <g className="animate-leaf-sway">
        {plant.shape === 'succulent' ? (
          <>
            <path d="M130 165 C102 120 82 82 64 56 C86 80 112 114 130 165Z" fill={plant.leafColor} />
            <path d="M130 165 C158 120 178 82 196 56 C174 80 148 114 130 165Z" fill={plant.accentColor} />
            <path d="M130 168 C116 110 116 66 130 30 C144 66 144 110 130 168Z" fill={plant.leafColor} />
            <path d="M126 164 C96 132 70 116 48 106 C76 112 104 134 126 164Z" fill={plant.accentColor} />
            <path d="M134 164 C164 132 190 116 212 106 C184 112 156 134 134 164Z" fill={plant.leafColor} />
          </>
        ) : plant.shape === 'lance' ? (
          <>
            <path d="M130 164 C122 112 100 62 76 42 C108 66 124 112 130 164Z" fill={plant.leafColor} />
            <path d="M130 164 C138 110 164 60 188 46 C158 70 140 112 130 164Z" fill={plant.leafColor} />
            <path d="M130 166 C126 105 128 54 132 24 C142 62 140 112 130 166Z" fill="#397A5B" />
            <circle cx="132" cy="148" r="10" fill={plant.accentColor} />
            <circle cx="144" cy="154" r="7" fill={plant.accentColor} />
          </>
        ) : (
          <>
            {/* Central Stem */}
            <path d="M130 168 C130 128 130 82 130 46" stroke="#245640" strokeWidth="4.5" strokeLinecap="round" />
            {/* Lower Leaves */}
            <path d="M130 142 C96 140 66 120 66 88 C98 90 124 112 130 142Z" fill={plant.leafColor} />
            <path d="M130 142 C102 122 84 106 72 94" stroke="#E8F5EB" strokeOpacity="0.65" strokeWidth="1.6" strokeLinecap="round" />
            <path d="M130 132 C166 130 196 110 196 78 C164 80 138 102 130 132Z" fill={plant.accentColor} />
            <path d="M130 132 C158 112 178 96 190 84" stroke="#E8F5EB" strokeOpacity="0.65" strokeWidth="1.6" strokeLinecap="round" />
            {/* Mid Leaves */}
            <path d="M130 100 C98 96 78 76 80 50 C106 52 124 72 130 100Z" fill={plant.accentColor} />
            <path d="M130 90 C160 86 180 66 178 40 C152 42 136 62 130 90Z" fill={plant.leafColor} />
            {/* Crown Leaf */}
            <path d="M130 66 C114 54 114 34 130 22 C146 34 146 54 130 66Z" fill="#52B788" />
          </>
        )}
      </g>

      {/* Soil Line */}
      <ellipse cx="130" cy="166" rx="52" ry="9" fill="#3D3126" />

      {/* Luxury White Ceramic Pot */}
      <path
        d="M72 166 L188 166 L172 238 C170 245 162 249 154 249 L106 249 C98 249 90 245 88 238 Z"
        fill="url(#ceramicPot)"
        stroke="#E4E0D2"
        strokeWidth="1.5"
      />
      {/* Ceramic Rim */}
      <rect x="66" y="158" width="128" height="14" rx="7" fill="url(#potRim)" stroke="#E4E0D2" strokeWidth="1.2" />
      {/* Gold Botanical Ring Accent */}
      <path d="M80 184 Q130 190 180 184" stroke="#C2A36C" strokeWidth="1.6" strokeOpacity="0.7" fill="none" />
    </svg>
  );
}

export default function BotanicalPotShowcase({ onExplorePlant }) {
  const { t, triggerHaptic } = useMobileApp();
  const [selectedIdx, setSelectedIdx] = useState(0);
  const [expanded, setExpanded] = useState(false);

  const active = SHOWCASE_PLANTS[selectedIdx];

  return (
    <GlassCard className="relative overflow-hidden p-4 sm:p-5">
      <div className="flex items-center justify-between gap-2">
        <span className="inline-flex items-center gap-1.5 rounded-full bg-mint-soft px-3 py-1 text-[11px] font-semibold text-forest-900">
          <Leaf className="h-3.5 w-3.5 text-forest-600" aria-hidden="true" />
          {active.badge}
        </span>
        <span className="text-[11px] font-medium italic text-muted">{active.family}</span>
      </div>

      {/* Central Floating Pot */}
      <div className="flex flex-col items-center py-2">
        <AnimatePresence mode="wait">
          <motion.div
            key={active.id}
            initial={{ opacity: 0, scale: 0.92, y: 8 }}
            animate={{ opacity: 1, scale: 1, y: 0 }}
            exit={{ opacity: 0, scale: 0.92, y: -8 }}
            transition={{ type: 'spring', stiffness: 280, damping: 24 }}
            className="animate-botanical-float flex flex-col items-center"
          >
            <RealisticPotSvg plant={active} />
          </motion.div>
        </AnimatePresence>

        <h2 className="font-editorial text-2xl font-bold text-forest-900">{active.name}</h2>
        <p className="text-xs italic text-forest-600">{active.scientific}</p>
      </div>

      {/* Interactive Plant Selector Pills */}
      <div
        role="tablist"
        aria-label="Select featured medicinal plant"
        className="no-scrollbar mt-2 flex gap-2 overflow-x-auto pb-1"
      >
        {SHOWCASE_PLANTS.map((p, idx) => {
          const isSelected = idx === selectedIdx;
          return (
            <button
              key={p.id}
              type="button"
              role="tab"
              aria-selected={isSelected}
              onClick={() => {
                triggerHaptic(8);
                setSelectedIdx(idx);
              }}
              className={`min-h-[40px] shrink-0 rounded-full px-3.5 py-1.5 text-xs font-semibold transition ${
                isSelected
                  ? 'bg-forest-900 text-white shadow-sm'
                  : 'bg-white/80 text-forest-900 hover:bg-white'
              }`}
            >
              {p.name}
            </button>
          );
        })}
      </div>

      {/* Expandable Botanical Summary */}
      <div className="mt-3 border-t border-forest-100/80 pt-3">
        <button
          type="button"
          aria-expanded={expanded}
          onClick={() => setExpanded((prev) => !prev)}
          className="flex min-h-[40px] w-full items-center justify-between text-xs font-semibold text-forest-800"
        >
          <span className="inline-flex items-center gap-1.5">
            <Info className="h-3.5 w-3.5 text-forest-600" aria-hidden="true" />
            {t.home.expandDetails}
          </span>
          {expanded ? <ChevronUp className="h-4 w-4" /> : <ChevronDown className="h-4 w-4" />}
        </button>

        <AnimatePresence>
          {expanded && (
            <motion.div
              initial={{ height: 0, opacity: 0 }}
              animate={{ height: 'auto', opacity: 1 }}
              exit={{ height: 0, opacity: 0 }}
              className="overflow-hidden"
            >
              <p className="pt-2 text-xs leading-relaxed text-charcoal">{active.note}</p>
              {onExplorePlant && active.id.startsWith('P') && (
                <button
                  type="button"
                  onClick={() => onExplorePlant(active.id)}
                  className="mt-2 inline-flex min-h-[36px] items-center rounded-xl bg-forest-100 px-3 py-1.5 text-xs font-semibold text-forest-900"
                >
                  {t.home.viewDetails} →
                </button>
              )}
            </motion.div>
          )}
        </AnimatePresence>
      </div>
    </GlassCard>
  );
}
