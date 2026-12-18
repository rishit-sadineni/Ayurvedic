import { useEffect, useState } from 'react';
import { useNavigate, useSearchParams } from 'react-router-dom';
import { motion } from 'motion/react';
import { ArrowUpRight, GitCompareArrows, Heart } from 'lucide-react';
import { fetchPlants } from '../../services/api';
import { useMobileApp } from '../../context/MobileAppContext';
import { GlassBottomSheet, GlassButton, GlassCard, GlassSearch } from '../../components/mobile/glass';
import { BOUNCE_SPRING } from '../../theme/mobileMotion';

export default function MobileExplorePage({ basePath = '/m' }) {
  const navigate = useNavigate();
  const [searchParams] = useSearchParams();
  const { t, prefs, toggleFavorite, recordRecentPlant, triggerHaptic } = useMobileApp();

  const [plants, setPlants] = useState([]);
  const [search, setSearch] = useState(searchParams.get('q') || '');
  const [familyFilter, setFamilyFilter] = useState('ALL');
  const [compareIds, setCompareIds] = useState(() => {
    const initial = searchParams.get('compare');
    return initial ? [initial] : [];
  });
  const [compareOpen, setCompareOpen] = useState(false);

  useEffect(() => {
    fetchPlants()
      .then((res) => setPlants(res.plants || []))
      .catch(() => setPlants([]));
  }, []);

  const families = ['ALL', ...Array.from(new Set(plants.map((p) => p.botanicalFamily).filter(Boolean))).slice(0, 8)];

  const q = search.trim().toLowerCase();
  const filtered = plants.filter((p) => {
    const matchesSearch =
      !q ||
      p.commonName.toLowerCase().includes(q) ||
      p.scientificName.toLowerCase().includes(q) ||
      p.botanicalFamily.toLowerCase().includes(q) ||
      p.plantId.toLowerCase().includes(q);
    const matchesFamily = familyFilter === 'ALL' || p.botanicalFamily === familyFilter;
    return matchesSearch && matchesFamily;
  });

  const featured = plants.find((p) => p.plantId === 'P001') || plants[0];

  const openProfile = (plantId) => {
    recordRecentPlant(plantId);
    navigate(`${basePath}/plant/${encodeURIComponent(plantId)}`);
  };

  const toggleComparePick = (plantId) => {
    triggerHaptic(10);
    setCompareIds((prev) => {
      if (prev.includes(plantId)) return prev.filter((id) => id !== plantId);
      if (prev.length >= 2) return [prev[1], plantId];
      return [...prev, plantId];
    });
  };

  const comparePlants = compareIds
    .map((id) => plants.find((p) => p.plantId === id))
    .filter(Boolean);

  return (
    <div className="space-y-5">
      <div className="flex items-center justify-between gap-2">
        <h1 className="font-editorial text-2xl font-bold text-[#F5F2DF]">{t.explore.title}</h1>
        {compareIds.length === 2 && (
          <GlassButton variant="emerald" onClick={() => setCompareOpen(true)}>
            <GitCompareArrows className="h-4 w-4" aria-hidden="true" />
            {t.explore.compareBtn} (2)
          </GlassButton>
        )}
      </div>

      <GlassSearch
        value={search}
        onChange={setSearch}
        placeholder={t.explore.searchPlaceholder}
        label="Search plants"
      />

      {/* Family Category Pills */}
      <div className="no-scrollbar flex gap-2 overflow-x-auto pb-1">
        {families.map((fam) => {
          const active = familyFilter === fam;
          return (
            <button
              key={fam}
              type="button"
              onClick={() => setFamilyFilter(fam)}
              className={`min-h-[40px] shrink-0 rounded-full px-3.5 text-xs font-semibold transition ${
                active
                  ? 'bg-gradient-to-r from-[#B5F43B] to-[#56DE4B] text-[#0E1F15] shadow-[0_4px_14px_rgba(181,244,59,0.4)]'
                  : 'glass-level-1 text-[#F5F2DF] hover:bg-white/15'
              }`}
            >
              {fam === 'ALL' ? t.explore.allFamilies : fam}
            </button>
          );
        })}
      </div>

      {/* Featured Medicinal Plant Card */}
      {featured && !q && familyFilter === 'ALL' && (
        <GlassCard level={2} className="relative overflow-hidden p-4">
          <div className="flex items-center justify-between gap-4">
            <div className="min-w-0 flex-1">
              <span className="text-[10px] font-bold uppercase tracking-wider text-[#B5F43B]">
                {t.explore.featuredLabel}
              </span>
              <h2 className="mt-1 font-editorial text-2xl font-bold text-[#F5F2DF]">
                {featured.commonName}
              </h2>
              <p className="text-xs italic text-[#DCE9C5]">{featured.scientificName}</p>
              <GlassButton
                variant="pill-white"
                onClick={() => openProfile(featured.plantId)}
                className="mt-3 min-h-[40px] px-4 py-1.5 text-xs"
              >
                {t.home.viewDetails} →
              </GlassButton>
            </div>
            <img
              src="/images/hero/tulsi-pot.jpg"
              alt={featured.commonName}
              className="h-28 w-24 shrink-0 rounded-2xl border border-white/20 object-cover"
            />
          </div>
        </GlassCard>
      )}

      {/* 2-Column Photo-Backed Botanical Grid */}
      <div className="grid grid-cols-2 gap-3">
        {filtered.map((plant) => {
          const isFav = prefs.favorites.includes(plant.plantId);
          const isCompared = compareIds.includes(plant.plantId);
          return (
            <motion.article
              key={plant.plantId}
              whileTap={{ scale: 0.97 }}
              transition={BOUNCE_SPRING}
              className="glass-level-2 relative h-52 overflow-hidden rounded-[1.5rem]"
            >
              <img
                src={`/images/species/${plant.plantId}.jpg`}
                alt={plant.commonName}
                loading="lazy"
                className="h-full w-full object-cover"
              />

              <div className="absolute right-2 top-2 flex gap-1">
                <button
                  type="button"
                  onClick={() => toggleComparePick(plant.plantId)}
                  aria-label={`Compare ${plant.commonName}`}
                  className={`inline-flex h-9 w-9 items-center justify-center rounded-full ${
                    isCompared
                      ? 'bg-[#B5F43B] text-[#0E1F15] shadow-[0_4px_14px_rgba(181,244,59,0.45)]'
                      : 'glass-level-3 text-[#F5F2DF]'
                  }`}
                >
                  <GitCompareArrows className="h-3.5 w-3.5" aria-hidden="true" />
                </button>
                <button
                  type="button"
                  onClick={() => toggleFavorite(plant.plantId)}
                  aria-label={`Favorite ${plant.commonName}`}
                  className="glass-level-3 inline-flex h-9 w-9 items-center justify-center rounded-full text-[#F5F2DF]"
                >
                  <Heart
                    className={`h-3.5 w-3.5 ${isFav ? 'fill-[#B5F43B] text-[#B5F43B]' : ''}`}
                    aria-hidden="true"
                  />
                </button>
              </div>

              <div className="glass-level-3 absolute inset-x-2 bottom-2 flex items-center justify-between gap-1.5 rounded-2xl px-2.5 py-2">
                <button
                  type="button"
                  onClick={() => openProfile(plant.plantId)}
                  className="min-w-0 flex-1 text-left"
                >
                  <h3 className="truncate font-editorial text-xs font-bold text-[#F5F2DF] sm:text-sm">
                    {plant.commonName}
                  </h3>
                  <p className="truncate text-[10px] italic text-[#DCE9C5]">
                    {plant.scientificName}
                  </p>
                </button>
                <button
                  type="button"
                  onClick={() => openProfile(plant.plantId)}
                  aria-label={`Open ${plant.commonName}`}
                  className="inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-full bg-gradient-to-br from-[#B5F43B] to-[#56DE4B] text-[#0E1F15]"
                >
                  <ArrowUpRight className="h-3.5 w-3.5" aria-hidden="true" />
                </button>
              </div>
            </motion.article>
          );
        })}
      </div>

      {/* Side-by-Side Comparison Sheet */}
      <GlassBottomSheet
        open={compareOpen}
        onClose={() => setCompareOpen(false)}
        title={t.explore.compareTitle}
      >
        {comparePlants.length === 2 && (
          <div className="grid grid-cols-2 gap-3 text-xs">
            {comparePlants.map((p) => (
              <div key={p.plantId} className="glass-level-1 space-y-2 rounded-2xl p-3">
                <img
                  src={`/images/species/${p.plantId}.jpg`}
                  alt={p.commonName}
                  className="h-24 w-full rounded-xl object-cover"
                />
                <p className="font-editorial text-sm font-bold text-[#F5F2DF]">{p.commonName}</p>
                <p className="italic text-[#DCE9C5]">{p.scientificName}</p>
                <p><strong>{t.explore.family}:</strong> {p.botanicalFamily}</p>
                <p><strong>{t.explore.leafShape}:</strong> {p.leafTraits?.shape || '—'}</p>
                <p><strong>{t.explore.margin}:</strong> {p.leafTraits?.margin || '—'}</p>
                <p><strong>{t.explore.status}:</strong> {p.verificationStatus}</p>
              </div>
            ))}
          </div>
        )}
      </GlassBottomSheet>
    </div>
  );
}
