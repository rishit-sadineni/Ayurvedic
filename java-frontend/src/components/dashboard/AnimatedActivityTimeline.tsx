import React, { useMemo, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import { motion } from 'motion/react';
import { ArrowUpRight, Clock, Eye, Leaf } from 'lucide-react';
import { useApp } from '../../context/AppContext';
import { AYURVEDIC_PLANTS } from '../../data/knowledgeBase';
import type { ReportType } from '../../types/ayurveda';
import { getLocalizedStrings, localizeReportType, localizeStatus } from '../../utils/i18n';
import { staggerContainer, staggerItem } from '../../utils/motionVariants';
import { GlassCard } from '../glass/LiquidGlass';

type ActivityFilter = 'All' | ReportType;

const FILTERS: { value: ActivityFilter; key: 'filterAll' | 'filterIds' | 'filterSymptoms' | 'filterAi' }[] = [
  { value: 'All', key: 'filterAll' },
  { value: 'Plant Identification', key: 'filterIds' },
  { value: 'Symptom Analysis', key: 'filterSymptoms' },
  { value: 'AI Analysis', key: 'filterAi' },
];

export const AnimatedActivityTimeline: React.FC = () => {
  const navigate = useNavigate();
  const { reports, userProfile } = useApp();
  const [filter, setFilter] = useState<ActivityFilter>('All');
  const lang = userProfile.preferences.language;
  const strings = getLocalizedStrings(lang);

  const items = useMemo(() => {
    const filtered =
      filter === 'All' ? reports : reports.filter((r) => r.type === filter);
    return filtered.slice(0, 4).map((report) => {
      const text = `${report.title} ${report.subject}`.toLowerCase();
      const matchedPlant = AYURVEDIC_PLANTS.find((p) => {
        const firstWord = p.commonName.split(' ')[0].toLowerCase();
        return text.includes(firstWord) || text.includes(p.id);
      });
      return { report, thumbnail: matchedPlant?.imageUrl };
    });
  }, [reports, filter]);

  return (
    <GlassCard level={2} refraction className="p-5 space-y-4">
      <div className="flex items-start justify-between gap-3">
        <div>
          <span className="inline-flex items-center gap-1.5 text-[11px] font-semibold uppercase tracking-[0.12em] text-[#397A5B]">
            {strings.recentActivityTag}
          </span>
          <h2 className="mt-1 font-heading text-lg font-semibold text-[#183D32]">
            {strings.analysisTimeline}
          </h2>
        </div>

        <button
          type="button"
          onClick={() => navigate('/reports')}
          className="inline-flex items-center gap-1 rounded-full glass-level-1 px-3 py-1.5 text-xs font-medium text-[#183D32] hover:bg-white/80"
        >
          <span>{strings.viewAll}</span>
          <ArrowUpRight className="h-3.5 w-3.5" />
        </button>
      </div>

      <div className="flex flex-wrap gap-1.5">
        {FILTERS.map((f) => {
          const active = filter === f.value;
          return (
            <button
              key={f.value}
              type="button"
              onClick={() => setFilter(f.value)}
              className={`rounded-full px-3 py-1 text-[11px] font-medium transition ${
                active
                  ? 'glass-level-4 text-white'
                  : 'glass-level-1 text-[#77877C] hover:text-[#183D32]'
              }`}
            >
              {strings[f.key]}
            </button>
          );
        })}
      </div>

      <motion.div
        variants={staggerContainer}
        initial="hidden"
        animate="visible"
        key={filter}
        className="space-y-2.5"
      >
        {items.length === 0 ? (
          <div className="rounded-2xl glass-level-1 p-4 text-center text-xs text-[#77877C]">
            {strings.noFilteredActivity}
          </div>
        ) : (
          items.map(({ report, thumbnail }) => (
            <motion.div
              key={report.id}
              variants={staggerItem}
              whileHover={{ y: -2 }}
              className="group flex items-center justify-between gap-3 rounded-2xl glass-level-1 p-3 transition hover:bg-white/75 hover:border-[#397A5B]/25"
            >
              <div className="flex items-center gap-3 min-w-0">
                {thumbnail ? (
                  <img
                    src={thumbnail}
                    alt={report.subject}
                    className="h-10 w-10 rounded-xl object-cover border border-white/80 shrink-0"
                  />
                ) : (
                  <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl bg-[#E8F5EB] text-[#183D32]">
                    <Leaf className="h-4 w-4 text-[#397A5B]" />
                  </div>
                )}

                <div className="min-w-0">
                  <div className="truncate text-xs font-semibold text-[#183D32]">
                    {report.title}
                  </div>
                  <div className="mt-1 flex flex-wrap items-center gap-2 text-[11px] text-[#77877C]">
                    <span className="rounded-full bg-white/80 px-2 py-0.5 font-medium text-[#183D32]">
                      {localizeReportType(report.type, lang)}
                    </span>
                    <span className="inline-flex items-center gap-1">
                      <Clock className="h-3 w-3" />
                      {report.createdAt}
                    </span>
                    <span className="font-medium text-[#397A5B]">
                      {localizeStatus(report.status, lang)}
                    </span>
                  </div>
                </div>
              </div>

              <button
                type="button"
                onClick={() => navigate(`/reports?id=${encodeURIComponent(report.id)}`)}
                aria-label={`View ${report.title}`}
                className="flex h-8 w-8 shrink-0 items-center justify-center rounded-full glass-level-1 text-[#183D32] group-hover:bg-[#183D32] group-hover:text-white"
              >
                <Eye className="h-3.5 w-3.5" />
              </button>
            </motion.div>
          ))
        )}
      </motion.div>
    </GlassCard>
  );
};
