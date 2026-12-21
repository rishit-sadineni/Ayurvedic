import React, { useMemo, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import {
  Area,
  AreaChart,
  Bar,
  BarChart,
  CartesianGrid,
  ResponsiveContainer,
  Tooltip,
  XAxis,
  YAxis,
} from 'recharts';
import { Activity, ArrowUpRight, FileChartColumn, TrendingUp } from 'lucide-react';
import { useApp } from '../../context/AppContext';
import { getLocalizedStrings } from '../../utils/i18n';
import { GlassCard } from '../glass/LiquidGlass';

type ViewMode = 'trend' | 'breakdown';

const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];

export const AnalyticsPanel: React.FC = () => {
  const navigate = useNavigate();
  const { reports, savedPlants, knowledgePlants, healthInfo, userProfile } = useApp();
  const [viewMode, setViewMode] = useState<ViewMode>('trend');
  const strings = getLocalizedStrings(userProfile.preferences.language);
  const catalogTotal = healthInfo?.datasets_ready?.plant_species ?? knowledgePlants.length;

  const analytics = useMemo(() => {
    const monthlyCounts = MONTHS.map((label, idx) => {
      const monthCode = String(idx + 1).padStart(2, '0');
      const monthReports = reports.filter((r) => r.createdAt.slice(5, 7) === monthCode);
      return {
        month: label,
        total: monthReports.length,
        identifications: monthReports.filter((r) => r.type === 'Plant Identification').length,
        symptoms: monthReports.filter((r) => r.type === 'Symptom Analysis').length,
        ai: monthReports.filter((r) => r.type === 'AI Analysis').length,
      };
    });

    const h2Count = monthlyCounts.slice(6).reduce((s, d) => s + d.total, 0);
    const h1Count = monthlyCounts.slice(0, 6).reduce((s, d) => s + d.total, 0);
    const windowData = h2Count >= h1Count ? monthlyCounts.slice(6) : monthlyCounts.slice(0, 6);

    const idCount = reports.filter((r) => r.type === 'Plant Identification').length;
    const symptomCount = reports.filter((r) => r.type === 'Symptom Analysis').length;
    const aiCount = reports.filter((r) => r.type === 'AI Analysis').length;

    const breakdownData = [
      { name: 'Identify', count: idCount },
      { name: 'Symptom', count: symptomCount },
      { name: 'AI Query', count: aiCount },
      { name: 'Saved', count: savedPlants.length },
    ];

    return {
      windowData,
      breakdownData,
      idCount,
      symptomCount,
      aiCount,
      coveragePct: catalogTotal > 0 ? Math.round((savedPlants.length / catalogTotal) * 100) : 0,
    };
  }, [reports, savedPlants.length, catalogTotal]);

  return (
    <GlassCard level={2} refraction className="p-5 space-y-4">
      <div className="flex items-start justify-between gap-3">
        <div>
          <span className="inline-flex items-center gap-1.5 text-[11px] font-semibold uppercase tracking-[0.12em] text-[#397A5B]">
            <TrendingUp className="h-3.5 w-3.5 text-[#C2A36C]" />
            {strings.aiAnalyticsTag}
          </span>
          <h2 className="mt-1 font-heading text-lg font-semibold text-[#183D32]">
            {strings.intelligenceActivity}
          </h2>
        </div>

        <div className="flex items-center gap-1 rounded-full glass-level-1 p-1">
          <button
            type="button"
            onClick={() => setViewMode('trend')}
            className={`inline-flex items-center gap-1 rounded-full px-2.5 py-1 text-[11px] font-medium transition ${
              viewMode === 'trend'
                ? 'glass-level-4 text-white'
                : 'text-[#77877C] hover:text-[#183D32]'
            }`}
          >
            <Activity className="h-3 w-3" />
            {strings.trend}
          </button>
          <button
            type="button"
            onClick={() => setViewMode('breakdown')}
            className={`inline-flex items-center gap-1 rounded-full px-2.5 py-1 text-[11px] font-medium transition ${
              viewMode === 'breakdown'
                ? 'glass-level-4 text-white'
                : 'text-[#77877C] hover:text-[#183D32]'
            }`}
          >
            <FileChartColumn className="h-3 w-3" />
            {strings.modules}
          </button>
        </div>
      </div>

      {/* Real Activity Counters */}
      <div className="grid grid-cols-3 gap-2">
        <div className="rounded-2xl glass-level-1 px-3 py-2">
          <div className="text-[10px] font-medium uppercase tracking-wider text-[#77877C]">
            {strings.reportsLabel}
          </div>
          <div className="mt-0.5 font-heading text-lg font-semibold text-[#183D32]">
            {reports.length}
          </div>
        </div>
        <div className="rounded-2xl glass-level-1 px-3 py-2">
          <div className="text-[10px] font-medium uppercase tracking-wider text-[#77877C]">
            {strings.savedPlantsLabel}
          </div>
          <div className="mt-0.5 font-heading text-lg font-semibold text-[#183D32]">
            {savedPlants.length}
          </div>
        </div>
        <div className="rounded-2xl glass-level-4 px-3 py-2">
          <div className="text-[10px] font-medium uppercase tracking-wider text-[#A8BBA3]">
            {strings.archiveLabel}
          </div>
          <div className="mt-0.5 font-heading text-lg font-semibold text-[#C9A44C]">
            {catalogTotal}
          </div>
        </div>
      </div>

      {/* Animated Recharts Graph */}
      <div className="h-[145px] w-full">
        <ResponsiveContainer width="100%" height="100%">
          {viewMode === 'trend' ? (
            <AreaChart
              data={analytics.windowData}
              margin={{ top: 8, right: 8, left: -26, bottom: 0 }}
            >
              <defs>
                <linearGradient id="ayurLiquidArea" x1="0" y1="0" x2="0" y2="1">
                  <stop offset="5%" stopColor="#397A5B" stopOpacity={0.42} />
                  <stop offset="95%" stopColor="#E8F5EB" stopOpacity={0.04} />
                </linearGradient>
              </defs>
              <CartesianGrid strokeDasharray="3 3" stroke="rgba(24,61,50,0.08)" vertical={false} />
              <XAxis
                dataKey="month"
                tick={{ fontSize: 11, fill: '#77877C' }}
                axisLine={false}
                tickLine={false}
              />
              <YAxis
                allowDecimals={false}
                tick={{ fontSize: 11, fill: '#77877C' }}
                axisLine={false}
                tickLine={false}
              />
              <Tooltip
                contentStyle={{
                  backgroundColor: 'rgba(24, 61, 50, 0.92)',
                  backdropFilter: 'blur(12px)',
                  border: '1px solid rgba(194,163,108,0.45)',
                  borderRadius: '14px',
                  fontSize: '12px',
                  color: '#FFFFFF',
                }}
              />
              <Area
                type="monotone"
                dataKey="total"
                name="Total Analyses"
                stroke="#183D32"
                strokeWidth={2.2}
                fill="url(#ayurLiquidArea)"
                activeDot={{ r: 5, fill: '#C2A36C', stroke: '#183D32', strokeWidth: 2 }}
              />
            </AreaChart>
          ) : (
            <BarChart
              data={analytics.breakdownData}
              margin={{ top: 8, right: 8, left: -26, bottom: 0 }}
            >
              <CartesianGrid strokeDasharray="3 3" stroke="rgba(24,61,50,0.08)" vertical={false} />
              <XAxis
                dataKey="name"
                tick={{ fontSize: 11, fill: '#77877C' }}
                axisLine={false}
                tickLine={false}
              />
              <YAxis
                allowDecimals={false}
                tick={{ fontSize: 11, fill: '#77877C' }}
                axisLine={false}
                tickLine={false}
              />
              <Tooltip
                contentStyle={{
                  backgroundColor: 'rgba(24, 61, 50, 0.92)',
                  backdropFilter: 'blur(12px)',
                  border: '1px solid rgba(194,163,108,0.45)',
                  borderRadius: '14px',
                  fontSize: '12px',
                  color: '#FFFFFF',
                }}
              />
              <Bar dataKey="count" name="Records" fill="#245640" radius={[8, 8, 2, 2]} />
            </BarChart>
          )}
        </ResponsiveContainer>
      </div>

      <div className="flex items-center justify-between border-t border-[#183D32]/8 pt-3 text-xs">
        <span className="text-[#77877C]">
          ID: <strong className="text-[#26332D]">{analytics.idCount}</strong> · {strings.filterSymptoms}:{' '}
          <strong className="text-[#26332D]">{analytics.symptomCount}</strong> · AI:{' '}
          <strong className="text-[#26332D]">{analytics.aiCount}</strong> · {analytics.coveragePct}%
        </span>
        <button
          type="button"
          onClick={() => navigate('/reports')}
          className="inline-flex items-center gap-1 font-semibold text-[#183D32] hover:text-[#397A5B]"
        >
          {strings.detailsLink}
          <ArrowUpRight className="h-3.5 w-3.5" />
        </button>
      </div>
    </GlassCard>
  );
};
