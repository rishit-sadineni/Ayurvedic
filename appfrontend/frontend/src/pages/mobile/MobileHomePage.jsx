import { useEffect, useState } from 'react';
import { Link, useNavigate } from 'react-router-dom';
import { motion } from 'motion/react';
import { Activity, ArrowUpRight, CalendarCheck, Check, Droplets, Heart, Leaf, Sparkles, Sun } from 'lucide-react';
import { fetchHistory, fetchPlants } from '../../services/api';
import { useAnalysis } from '../../context/AnalysisContext';
import { useMobileApp } from '../../context/MobileAppContext';
import { GlassCard, GlassSearch } from '../../components/mobile/glass';
import BotanicalHero from '../../components/mobile/BotanicalHero';
import WelcomeOnboarding from '../../components/mobile/WelcomeOnboarding';
import { BOUNCE_SPRING, STAGGER_CONTAINER, STAGGER_ITEM } from '../../theme/mobileMotion';

export default function MobileHomePage({ basePath = '/m' }) {
  const navigate = useNavigate();
  const { systemHealth } = useAnalysis();
  const { t, prefs, updatePrefs, toggleFavorite, toggleCareDone, reports, recordRecentPlant } = useMobileApp();

  const [query, setQuery] = useState('');
  const [plants, setPlants] = useState([]);
  const [serverHistory, setServerHistory] = useState([]);

  useEffect(() => {
    fetchPlants()
      .then((res) => setPlants((res.plants || []).slice(0, 12)))
      .catch(() => setPlants([]));
    fetchHistory()
      .then((res) => setServerHistory(res.records || []))
      .catch(() => setServerHistory([]));
  }, []);

  const openPlantDetails = (plantId) => {
    recordRecentPlant(plantId);
    navigate(`${basePath}/plant/${encodeURIComponent(plantId)}`);
  };

  const recentItems = [
    ...reports.slice(0, 3).map((r) => ({
      id: r.id,
      title: r.summary,
      kind: r.analysisType,
      time: new Date(r.timestamp).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' }),
    })),
    ...serverHistory.slice(0, 2).map((h, idx) => ({
      id: h._id || `srv-${idx}`,
      title: h.inputSummary?.symptomTextPreview || h.analysisType,
      kind: h.analysisType,
      time: h.createdAt ? new Date(h.createdAt).toLocaleDateString() : 'DB',
    })),
  ].slice(0, 4);

  const carePending = (prefs.careSchedule || []).filter((c) => !c.doneToday).length;

  return (
    <>
      <WelcomeOnboarding
        open={!prefs.hasSeenWelcome}
        onDismiss={() => updatePrefs({ hasSeenWelcome: true })}
      />

      <motion.div
        variants={STAGGER_CONTAINER}
        initial="hidden"
        animate="visible"
        className="space-y-6"
      >
        {/* Welcome Section + Screen 2 Deep Botanical Multi-Color Metric Pills */}
        <motion.section variants={STAGGER_ITEM} className="space-y-3 pt-1">
          <p className="text-xs font-bold uppercase tracking-wider text-[#B5F43B]">
            {t.home.goodDay}, {prefs.userName || 'Explorer'}
          </p>
          <h1 className="font-editorial text-3xl font-bold leading-tight text-[#F5F2DF]">
            {t.home.heroTitle}
          </h1>
          <p className="text-sm text-[#DCE9C5]">{t.tagline}</p>

          {/* Reference Screen 2 3-Pill Multi-Color Metrics (#B5F43B Lime / #70C9F5 Water Blue / #F5C94E Sun Yellow) */}
          <div className="grid grid-cols-3 gap-2 pt-1">
            <div className="glass-level-2 flex items-center gap-1.5 rounded-2xl px-2 py-2.5">
              <span className="flex h-7 w-7 shrink-0 items-center justify-center rounded-xl bg-[#247A42]/60 text-[#B5F43B]">
                <Leaf className="h-3.5 w-3.5" aria-hidden="true" />
              </span>
              <div className="min-w-0">
                <p className="text-sm font-bold leading-none text-[#F5F2DF]">40</p>
                <p className="whitespace-nowrap text-[10px] font-medium text-[#DCE9C5]">{t.home.plantsLabel}</p>
              </div>
            </div>

            <div className="glass-level-2 flex items-center gap-1.5 rounded-2xl px-2 py-2.5">
              <span className="flex h-7 w-7 shrink-0 items-center justify-center rounded-xl bg-[#70C9F5]/20 text-[#70C9F5]">
                <Droplets className="h-3.5 w-3.5" aria-hidden="true" />
              </span>
              <div className="min-w-0">
                <p className="text-sm font-bold leading-none text-[#F5F2DF]">74</p>
                <p className="whitespace-nowrap text-[10px] font-medium text-[#DCE9C5]">{t.home.classesLabel}</p>
              </div>
            </div>

            <div className="glass-level-2 flex items-center gap-1.5 rounded-2xl px-2 py-2.5">
              <span className="flex h-7 w-7 shrink-0 items-center justify-center rounded-xl bg-[#F5C94E]/20 text-[#F5C94E]">
                <CalendarCheck className="h-3.5 w-3.5" aria-hidden="true" />
              </span>
              <div className="min-w-0">
                <p className="text-sm font-bold leading-none text-[#F5F2DF]">{carePending}</p>
                <p className="whitespace-nowrap text-[10px] font-medium text-[#DCE9C5]">{t.home.remindersLabel}</p>
              </div>
            </div>
          </div>

          <GlassSearch
            value={query}
            onChange={setQuery}
            placeholder={t.home.searchPlaceholder}
            onSubmit={() => navigate(`${basePath}/explore?q=${encodeURIComponent(query)}`)}
          />
        </motion.section>

        {/* Central Interactive 3D Potted Botanical Visualization */}
        <motion.div variants={STAGGER_ITEM}>
          <BotanicalHero
            onOpenPlant={openPlantDetails}
            onStartScan={() => navigate(`${basePath}/identify`)}
          />
        </motion.div>

        {/* Discover Medicinal Plants (Screen 2 Frosted Cards + Lime Arrow Circle) */}
        <motion.section variants={STAGGER_ITEM} aria-labelledby="discover-heading" className="space-y-3">
          <div className="flex items-center justify-between">
            <h2 id="discover-heading" className="font-editorial text-xl font-bold text-[#F5F2DF]">
              {t.home.discoverTitle}
            </h2>
            <Link
              to={`${basePath}/explore`}
              className="text-xs font-bold text-[#B5F43B] hover:underline"
            >
              {t.home.seeAll} →
            </Link>
          </div>

          <div className="no-scrollbar flex snap-x snap-mandatory gap-3.5 overflow-x-auto pb-2">
            {plants.map((plant) => {
              const isFav = prefs.favorites.includes(plant.plantId);
              return (
                <motion.article
                  key={plant.plantId}
                  whileTap={{ scale: 0.98 }}
                  transition={BOUNCE_SPRING}
                  className="glass-level-2 relative h-60 w-[220px] shrink-0 snap-start overflow-hidden rounded-[1.75rem]"
                >
                  <img
                    src={`/images/species/${plant.plantId}.jpg`}
                    alt={`${plant.commonName} leaf`}
                    loading="lazy"
                    className="h-full w-full object-cover"
                  />

                  <button
                    type="button"
                    onClick={() => toggleFavorite(plant.plantId)}
                    aria-label={isFav ? `Unfavorite ${plant.commonName}` : `Favorite ${plant.commonName}`}
                    className="glass-level-3 absolute right-2.5 top-2.5 inline-flex h-10 w-10 items-center justify-center rounded-full text-[#F5F2DF]"
                  >
                    <Heart
                      className={`h-4 w-4 ${isFav ? 'fill-[#B5F43B] text-[#B5F43B]' : ''}`}
                      aria-hidden="true"
                    />
                  </button>

                  <div className="glass-level-3 absolute inset-x-2.5 bottom-2.5 flex items-center justify-between gap-2 rounded-2xl px-3 py-2.5">
                    <div className="min-w-0">
                      <h3 className="truncate font-editorial text-sm font-bold text-[#F5F2DF]">
                        {plant.commonName}
                      </h3>
                      <p className="truncate text-[11px] italic text-[#DCE9C5]">
                        {plant.scientificName}
                      </p>
                    </div>
                    <button
                      type="button"
                      onClick={() => openPlantDetails(plant.plantId)}
                      aria-label={`View ${plant.commonName} details`}
                      className="inline-flex h-9 w-9 shrink-0 items-center justify-center rounded-full bg-gradient-to-br from-[#B5F43B] to-[#56DE4B] text-[#0E1F15] shadow-[0_0_14px_rgba(181,244,59,0.5)]"
                    >
                      <ArrowUpRight className="h-4 w-4" aria-hidden="true" />
                    </button>
                  </div>
                </motion.article>
              );
            })}
          </div>
        </motion.section>

        {/* Smart Watering & Care Reminders Strip (#70C9F5 Water Blue + #F5C94E Sun Yellow) */}
        <motion.section variants={STAGGER_ITEM} aria-labelledby="care-heading" className="space-y-2.5">
          <div className="flex items-center justify-between">
            <h2 id="care-heading" className="font-editorial text-lg font-bold text-[#F5F2DF]">
              {t.home.careScheduleTitle}
            </h2>
            <span className="text-[11px] font-semibold text-[#F5C94E]">
              {prefs.careStreak || 1}-{t.home.dayStreak}
            </span>
          </div>
          <div className="space-y-2">
            {(prefs.careSchedule || []).map((item) => {
              const careCopy = t.home.careTasks?.[item.id];
              return (
                <GlassCard
                  key={item.id}
                  level={2}
                  interactive
                  onClick={() => toggleCareDone(item.id)}
                  className="flex cursor-pointer items-center justify-between gap-3 p-3.5"
                >
                  <div className="flex min-w-0 items-center gap-3">
                    <span
                      className={`flex h-10 w-10 shrink-0 items-center justify-center rounded-full ${
                        item.task.includes('Water')
                          ? 'bg-[#70C9F5]/20 text-[#70C9F5]'
                          : 'bg-[#F5C94E]/20 text-[#F5C94E]'
                      }`}
                    >
                      {item.task.includes('Water') ? (
                        <Droplets className="h-4 w-4" aria-hidden="true" />
                      ) : (
                        <Sun className="h-4 w-4" aria-hidden="true" />
                      )}
                    </span>
                    <div className="min-w-0">
                      <p className="truncate text-sm font-semibold text-[#F5F2DF]">
                        {careCopy ? `${careCopy.plant} — ${careCopy.task}` : `${item.plantName} — ${item.task}`}
                      </p>
                      <p className="text-[11px] text-[#DCE9C5]">{careCopy?.due || item.due}</p>
                    </div>
                  </div>
                  <span
                    className={`inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-full border ${
                      item.doneToday
                        ? 'border-[#B5F43B] bg-[#B5F43B] text-[#0E1F15]'
                        : 'border-white/25 text-[#DCE9C5]'
                    }`}
                  >
                    <Check className="h-4 w-4" aria-hidden="true" />
                  </span>
                </GlassCard>
              );
            })}
          </div>
        </motion.section>

        {/* AI Insights */}
        <motion.div variants={STAGGER_ITEM}>
          <GlassCard level={4} className="p-5">
            <div className="flex items-center gap-2 text-xs font-bold uppercase tracking-wider text-[#F5C94E]">
              <Sparkles className="h-4 w-4" aria-hidden="true" />
              {t.home.aiInsightsTitle}
            </div>
            <p className="mt-2 text-sm leading-relaxed text-[#F5F2DF]">
              {systemHealth?.mlService?.models?.symptom_text_classification?.is_mock === false
                ? t.home.insightActive
                : t.home.insightDefault}
            </p>
          </GlassCard>
        </motion.div>

        {/* Recent Activity */}
        <motion.section variants={STAGGER_ITEM} aria-labelledby="recent-heading" className="space-y-3">
          <h2 id="recent-heading" className="font-editorial text-xl font-bold text-[#F5F2DF]">
            {t.home.recentActivityTitle}
          </h2>
          {recentItems.length === 0 ? (
            <GlassCard level={2} className="p-4 text-xs text-[#DCE9C5]">
              {t.home.noActivity}
            </GlassCard>
          ) : (
            <div className="space-y-2.5">
              {recentItems.map((item) => (
                <GlassCard
                  key={item.id}
                  level={2}
                  interactive
                  onClick={() => navigate(`${basePath}/profile?tab=reports`)}
                  className="flex cursor-pointer items-center justify-between gap-3 p-3.5"
                >
                  <div className="flex min-w-0 items-center gap-3">
                    <span className="glass-level-1 flex h-10 w-10 shrink-0 items-center justify-center rounded-full text-[#B5F43B]">
                      <Activity className="h-4 w-4" aria-hidden="true" />
                    </span>
                    <div className="min-w-0">
                      <p className="truncate text-sm font-semibold text-[#F5F2DF]">{item.title}</p>
                      <p className="text-[11px] capitalize text-[#DCE9C5]">
                        {item.kind} analysis
                      </p>
                    </div>
                  </div>
                  <span className="shrink-0 text-[11px] font-medium text-[#DCE9C5]">
                    {item.time}
                  </span>
                </GlassCard>
              ))}
            </div>
          )}
        </motion.section>
      </motion.div>
    </>
  );
}
