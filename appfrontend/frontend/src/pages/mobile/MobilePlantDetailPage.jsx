import { useEffect, useState } from 'react';
import { useNavigate, useParams } from 'react-router-dom';
import { motion } from 'motion/react';
import {
  Bookmark,
  Check,
  GitCompareArrows,
  Heart,
  Share2,
  ShieldAlert,
  Sparkles,
} from 'lucide-react';
import { fetchPlantDetail } from '../../services/api';
import { useMobileApp } from '../../context/MobileAppContext';
import { GlassButton, GlassCard } from '../../components/mobile/glass';
import { APPLE_SPRING } from '../../theme/mobileMotion';

const HERO_IMAGE_MAP = {
  P001: '/images/hero/tulsi-pot.jpg',
  P031: '/images/hero/neem-pot.jpg',
  P007: '/images/hero/ashwagandha-pot.jpg',
  P002: '/images/hero/aloe-pot.jpg',
};

export default function MobilePlantDetailPage({ basePath = '/m' }) {
  const { id } = useParams();
  const navigate = useNavigate();
  const { prefs, toggleFavorite, toggleSavedPlant, showToast, recordRecentPlant } = useMobileApp();

  const [detail, setDetail] = useState(null);
  const [loading, setLoading] = useState(true);
  const [activePhotoIdx, setActivePhotoIdx] = useState(0);

  useEffect(() => {
    if (!id) return;
    recordRecentPlant(id);
    setLoading(true);
    fetchPlantDetail(id)
      .then((res) => setDetail(res))
      .catch(() => setDetail(null))
      .finally(() => setLoading(false));
  }, [id]);

  if (loading) {
    return (
      <div className="space-y-4">
        <div className="glass-level-2 h-72 animate-pulse rounded-[2rem]" />
        <div className="glass-level-2 h-40 animate-pulse rounded-[1.75rem]" />
      </div>
    );
  }

  const plant = detail?.plant;
  if (!plant) {
    return (
      <GlassCard level={2} className="p-6 text-center">
        <p className="text-sm text-botanical-ivory">Plant record "{id}" was not found.</p>
        <GlassButton variant="pill-white" className="mt-4" onClick={() => navigate(`${basePath}/explore`)}>
          Back to Explore
        </GlassButton>
      </GlassCard>
    );
  }

  const gallery = [
    ...(HERO_IMAGE_MAP[plant.plantId] ? [HERO_IMAGE_MAP[plant.plantId]] : []),
    `/images/species/${plant.plantId}.jpg`,
  ];

  const isFav = prefs.favorites.includes(plant.plantId);
  const isSaved = prefs.savedPlants.includes(plant.plantId);

  const handleShare = async () => {
    const text = `${plant.commonName} (${plant.scientificName}) — AyurVeda AI Botanical Profile`;
    if (navigator.share) {
      try {
        await navigator.share({ title: plant.commonName, text });
        return;
      } catch {
        // cancelled
      }
    }
    navigator.clipboard?.writeText(text);
    showToast('Plant reference copied');
  };

  return (
    <motion.div
      initial={{ opacity: 0, y: 12 }}
      animate={{ opacity: 1, y: 0 }}
      transition={APPLE_SPRING}
      className="space-y-5"
    >
      {/* Large Botanical Photograph inside Rounded Glass Container (Screen 3 Inspired) */}
      <GlassCard level={2} className="relative overflow-hidden p-3">
        <div className="relative overflow-hidden rounded-[1.75rem] bg-botanical-bg">
          <img
            src={gallery[activePhotoIdx] || gallery[0]}
            alt={plant.commonName}
            className="h-72 w-full object-cover"
          />

          <div className="absolute right-3 top-3 flex gap-2">
            <button
              type="button"
              onClick={() => toggleFavorite(plant.plantId)}
              aria-label="Toggle favorite"
              className="glass-level-3 inline-flex h-11 w-11 items-center justify-center rounded-full text-[#F5F2DF]"
            >
              <Heart className={`h-5 w-5 ${isFav ? 'fill-[#B5F43B] text-[#B5F43B]' : ''}`} />
            </button>
            <button
              type="button"
              onClick={handleShare}
              aria-label="Share plant"
              className="glass-level-3 inline-flex h-11 w-11 items-center justify-center rounded-full text-[#F5F2DF]"
            >
              <Share2 className="h-5 w-5" />
            </button>
          </div>

          <div className="glass-level-3 absolute inset-x-3 bottom-3 rounded-2xl p-3.5">
            <span className="text-[10px] font-bold uppercase tracking-wider text-[#B5F43B]">
              {plant.plantId} • {plant.botanicalFamily} • {plant.verificationStatus}
            </span>
            <h1 className="mt-0.5 font-editorial text-2xl font-bold text-[#F5F2DF]">
              {plant.commonName}
            </h1>
            <p className="text-xs italic text-[#DCE9C5]">{plant.scientificName}</p>
          </div>
        </div>

        {gallery.length > 1 && (
          <div className="mt-3 flex gap-2">
            {gallery.map((src, idx) => (
              <button
                key={src}
                type="button"
                onClick={() => setActivePhotoIdx(idx)}
                className={`overflow-hidden rounded-xl border-2 transition ${
                  idx === activePhotoIdx ? 'border-botanical-lime' : 'border-transparent opacity-65'
                }`}
              >
                <img src={src} alt="" className="h-14 w-14 object-cover" />
              </button>
            ))}
          </div>
        )}
      </GlassCard>

      {/* Primary Action Pills */}
      <div className="grid grid-cols-3 gap-2.5">
        <GlassButton variant="pill-white" onClick={() => toggleSavedPlant(plant.plantId)}>
          {isSaved ? <Check className="h-4 w-4" /> : <Bookmark className="h-4 w-4" />}
          {isSaved ? 'Saved' : 'Save'}
        </GlassButton>
        <GlassButton
          variant="glass"
          onClick={() => navigate(`${basePath}/explore?compare=${encodeURIComponent(plant.plantId)}`)}
        >
          <GitCompareArrows className="h-4 w-4" />
          Compare
        </GlassButton>
        <GlassButton
          variant="emerald"
          onClick={() => navigate(`${basePath}/ai?q=${encodeURIComponent(`Tell me about ${plant.commonName}`)}`)}
        >
          <Sparkles className="h-4 w-4" />
          Ask AI
        </GlassButton>
      </div>

      {/* Expandable Translucent Panels */}
      <div className="space-y-3 text-xs leading-relaxed">
        <details open className="glass-level-2 rounded-[1.5rem] p-4">
          <summary className="cursor-pointer font-editorial text-base font-bold text-[#F5F2DF]">
            Botanical Classification &amp; Names
          </summary>
          <div className="mt-3 space-y-1.5 text-[#DCE9C5]">
            <p><strong>Scientific Name:</strong> {plant.scientificName}</p>
            <p><strong>Botanical Family:</strong> {plant.botanicalFamily}</p>
            <p><strong>Parts Used:</strong> {(plant.plantPartsUsed || ['Leaf']).join(', ')}</p>
            <p><strong>Ayurvedic Name:</strong> {plant.ayurvedicName || 'Pending Phase 3 citation entry'}</p>
            <p><strong>Telugu / Sanskrit:</strong> {plant.teluguName || 'Pending'} / {plant.sanskritName || 'Pending'}</p>
            {plant.leafTraits?.shape && (
              <p>
                <strong>Leaf Morphology:</strong> {plant.leafTraits.shape} shape, {plant.leafTraits.margin} margin,{' '}
                {plant.leafTraits.color} color, {plant.leafTraits.texture} texture.
              </p>
            )}
          </div>
        </details>

        <details open className="glass-level-2 rounded-[1.5rem] p-4">
          <summary className="cursor-pointer font-editorial text-base font-bold text-[#F5F2DF]">
            Traditional Uses &amp; Preparation Methods
          </summary>
          <p className="mt-3 text-[#DCE9C5]">
            {plant.traditionalUses ||
              'Therapeutic uses, medicinal properties, and preparation methods remain unpopulated until verified Ayurvedic classical/pharmacopoeia references are reviewed in Phase 3.'}
          </p>
        </details>

        <details open className="rounded-[1.5rem] border border-[#F5C94E]/40 bg-[#F5C94E]/15 p-4 text-[#F5F2DF]">
          <summary className="flex cursor-pointer items-center gap-2 font-editorial text-base font-bold text-[#F5C94E]">
            <ShieldAlert className="h-4 w-4 text-[#F5C94E]" aria-hidden="true" />
            Precautions &amp; Contraindications
          </summary>
          <p className="mt-3">{plant.safetyWarnings}</p>
        </details>

        <details className="glass-level-2 rounded-[1.5rem] p-4">
          <summary className="cursor-pointer font-editorial text-base font-bold text-[#F5F2DF]">
            Supporting References
          </summary>
          <p className="mt-3 text-botanical-sage">{plant.sourceTitle}</p>
          {plant.sourceUrlOrDoi && (
            <p className="mt-1 font-mono text-[11px] text-botanical-muted">{plant.sourceUrlOrDoi}</p>
          )}
        </details>
      </div>
    </motion.div>
  );
}
