import React, { useEffect, useMemo, useState } from 'react';
import { useSearchParams } from 'react-router-dom';
import { AnimatePresence, LayoutGroup, motion } from 'motion/react';
import {
  ArrowUpDown,
  Check,
  Download,
  Eye,
  FileChartColumn,
  Search,
  Share2,
  Trash2,
  X,
} from 'lucide-react';
import { useApp } from '../context/AppContext';
import type { AnalysisReport, ReportType } from '../types/ayurveda';
import { exportReportAsPrintablePdf } from '../utils/exportReport';
import {
  getLocalizedStrings,
  localizeReportType,
  localizeStatus,
} from '../utils/i18n';

const TYPE_FILTERS: ('All' | ReportType)[] = [
  'All',
  'Plant Identification',
  'Skin Analysis',
  'Symptom Analysis',
  'AI Analysis',
];

const DATE_FILTERS = ['All Dates', 'Today', 'Last 7 Days', 'Last 30 Days'] as const;

export const ReportsPage: React.FC = () => {
  const [searchParams] = useSearchParams();
  const { reports, deleteReport, userProfile } = useApp();
  const lang = userProfile.preferences.language;
  const strings = getLocalizedStrings(lang);

  const [searchQuery, setSearchQuery] = useState('');
  const [typeFilter, setTypeFilter] = useState<'All' | ReportType>('All');
  const [dateFilter, setDateFilter] = useState<(typeof DATE_FILTERS)[number]>('All Dates');
  const [sortOrder, setSortOrder] = useState<'newest' | 'oldest' | 'title'>('newest');
  const [selectedReport, setSelectedReport] = useState<AnalysisReport | null>(null);
  const [copiedId, setCopiedId] = useState<string | null>(null);

  useEffect(() => {
    const idParam = searchParams.get('id');
    if (idParam) {
      const match = reports.find((r) => r.id === idParam);
      if (match) setSelectedReport(match);
    }
  }, [searchParams, reports]);

  const filteredReports = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    const now = new Date('2026-12-14T23:59:59');

    return [...reports]
      .filter((r) => {
        const typeOk = typeFilter === 'All' || r.type === typeFilter;
        const textOk =
          !q ||
          r.id.toLowerCase().includes(q) ||
          r.title.toLowerCase().includes(q) ||
          r.subject.toLowerCase().includes(q);

        let dateOk = true;
        if (dateFilter !== 'All Dates') {
          const created = new Date(r.createdAt.replace(' ', 'T'));
          const diffDays = (now.getTime() - created.getTime()) / (1000 * 60 * 60 * 24);
          if (dateFilter === 'Today') dateOk = diffDays <= 1;
          else if (dateFilter === 'Last 7 Days') dateOk = diffDays <= 7;
          else if (dateFilter === 'Last 30 Days') dateOk = diffDays <= 30;
        }

        return typeOk && textOk && dateOk;
      })
      .sort((a, b) => {
        if (sortOrder === 'title') return a.title.localeCompare(b.title);
        if (sortOrder === 'oldest') return a.createdAt.localeCompare(b.createdAt);
        return b.createdAt.localeCompare(a.createdAt);
      });
  }, [reports, searchQuery, typeFilter, dateFilter, sortOrder]);

  const handleShare = async (report: AnalysisReport) => {
    const summaryText = `AUSHIQ Report (${report.id}): ${report.title} — ${report.subject}\n${report.summary}`;
    try {
      if (navigator.share) {
        await navigator.share({ title: report.title, text: summaryText });
      } else if (navigator.clipboard) {
        await navigator.clipboard.writeText(summaryText);
      }
      setCopiedId(report.id);
      window.setTimeout(() => setCopiedId(null), 2200);
    } catch {
      // User dismissed share dialog
    }
  };

  return (
    <div className="space-y-6 animate-fade-slide">
      {/* Header */}
      <div>
        <span className="inline-flex items-center gap-1.5 rounded-full bg-[#E9F4EC] dark:bg-[#16834A]/25 px-3 py-1 text-[11px] font-semibold text-[#123D2A] dark:text-[#8BCB55]">
          <FileChartColumn className="h-3.5 w-3.5" />
          {strings.reportsBadge}
        </span>
        <h1 className="mt-2 font-heading text-3xl sm:text-4xl font-light tracking-tight text-[#26332D]">
          {strings.reportsTitle}
        </h1>
        <p className="mt-1.5 text-sm text-[#77877C]">
          {strings.reportsSubtitle}
        </p>
      </div>

      {/* Filters & Controls */}
      <section className="ayur-card bg-white p-5 space-y-4">
        <div className="flex flex-col md:flex-row gap-3">
          <div className="flex flex-1 items-center rounded-full bg-[#F7F5ED] border border-[#183D32]/12 px-4 py-2.5">
            <Search className="h-4 w-4 text-[#77877C] shrink-0" />
            <input
              type="text"
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              placeholder={strings.reportsSearchPlaceholder}
              className="ml-2.5 w-full bg-transparent text-xs text-[#26332D] placeholder:text-[#77877C] focus:outline-none"
            />
          </div>

          <div className="flex flex-wrap gap-2">
            <select
              value={dateFilter}
              onChange={(e) =>
                setDateFilter(e.target.value as (typeof DATE_FILTERS)[number])
              }
              aria-label="Filter by date"
              className="rounded-full border border-[#183D32]/12 bg-[#F7F5ED] px-4 py-2.5 text-xs font-medium text-[#26332D] focus:outline-none"
            >
              {DATE_FILTERS.map((df) => (
                <option key={df} value={df}>
                  {df}
                </option>
              ))}
            </select>

            <button
              type="button"
              onClick={() =>
                setSortOrder((prev) =>
                  prev === 'newest' ? 'oldest' : prev === 'oldest' ? 'title' : 'newest'
                )
              }
              className="inline-flex items-center gap-1.5 rounded-full border border-[#183D32]/12 bg-[#F7F5ED] px-4 py-2.5 text-xs font-medium text-[#26332D] hover:bg-[#E8EFE5]"
            >
              <ArrowUpDown className="h-3.5 w-3.5 text-[#397A5B]" />
              {strings.sortLabel}{' '}
              {sortOrder === 'newest'
                ? strings.sortNewest
                : sortOrder === 'oldest'
                  ? strings.sortOldest
                  : strings.sortTitle}
            </button>
          </div>
        </div>

        <LayoutGroup id="reports-type-morph">
          <div className="flex flex-wrap gap-2">
            {TYPE_FILTERS.map((tf) => {
              const isActive = typeFilter === tf;
              return (
                <button
                  key={tf}
                  type="button"
                  onClick={() => setTypeFilter(tf)}
                  className={`relative rounded-full px-3.5 py-1.5 text-xs font-medium transition-colors ${
                    isActive ? 'text-white' : 'bg-[#F7F5ED] text-[#26332D] hover:bg-[#E8EFE5]'
                  }`}
                >
                  {isActive && (
                    <motion.span
                      layoutId="reports-type-pill"
                      transition={{ type: 'spring', stiffness: 460, damping: 20 }}
                      className="absolute inset-0 rounded-full bg-[#183D32]"
                    />
                  )}
                  <span className="relative z-10">{localizeReportType(tf, lang)}</span>
                </button>
              );
            })}
          </div>
        </LayoutGroup>
      </section>

      {/* Reports List + Preview Split */}
      <div className="grid grid-cols-1 xl:grid-cols-12 gap-6 items-start">
        <motion.section
          layout
          transition={{ type: 'spring', stiffness: 340, damping: 30 }}
          className={`${
            selectedReport ? 'xl:col-span-7' : 'xl:col-span-12'
          } ayur-card bg-white overflow-hidden`}
        >
          {filteredReports.length === 0 ? (
            <div className="p-10 text-center">
              <FileChartColumn className="mx-auto h-9 w-9 text-[#62756B] dark:text-[#A8C2AE]" />
              <h3 className="mt-3 font-heading text-base font-medium text-[#26332D]">
                {strings.noReportsTitle}
              </h3>
              <p className="mt-1 text-xs text-[#77877C]">
                {strings.noReportsDesc}
              </p>
            </div>
          ) : (
            <div className="overflow-x-auto">
              <table className="w-full text-left border-collapse">
                <thead>
                  <tr className="border-b border-[#183D32]/8 bg-[#F7F5ED] text-[11px] font-semibold uppercase tracking-wider text-[#77877C]">
                    <th className="py-3.5 px-5">{strings.colReportId}</th>
                    <th className="py-3.5 px-4">{strings.colReportTitle}</th>
                    <th className="py-3.5 px-4">{strings.colAnalysisType}</th>
                    <th className="py-3.5 px-4">{strings.colPlantOrSymptom}</th>
                    <th className="py-3.5 px-4">{strings.colDateCreated}</th>
                    <th className="py-3.5 px-4">{strings.colStatus}</th>
                    <th className="py-3.5 px-5 text-right">{strings.colActions}</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-[#183D32]/6 text-xs">
                  {filteredReports.map((report) => (
                    <tr
                      key={report.id}
                      className={`transition hover:bg-[#F7F5ED]/70 ${
                        selectedReport?.id === report.id ? 'bg-[#E8EFE5]/35' : ''
                      }`}
                    >
                      <td className="py-3.5 px-5 font-mono text-[11px] text-[#397A5B] whitespace-nowrap">
                        {report.id}
                      </td>
                      <td className="py-3.5 px-4 font-semibold text-[#26332D]">
                        {report.title}
                      </td>
                      <td className="py-3.5 px-4 whitespace-nowrap">
                        <span className="rounded-full bg-[#F7F5ED] px-2.5 py-1 text-[11px] font-medium text-[#183D32]">
                          {localizeReportType(report.type, lang)}
                        </span>
                      </td>
                      <td className="py-3.5 px-4 text-[#26332D]/80">{report.subject}</td>
                      <td className="py-3.5 px-4 text-[#77877C] whitespace-nowrap">
                        {report.createdAt}
                      </td>
                      <td className="py-3.5 px-4 whitespace-nowrap">
                        <span
                          className={`rounded-full px-2.5 py-0.5 text-[11px] font-medium ${
                            report.status === 'Completed'
                              ? 'bg-[#E8EFE5] text-[#183D32]'
                              : report.status === 'Saved'
                                ? 'bg-[#E8EFE5] text-[#183D32]'
                                : 'bg-[#F3F3F1] text-[#77877C]'
                          }`}
                        >
                          {localizeStatus(report.status, lang)}
                        </span>
                      </td>
                      <td className="py-3.5 px-5 text-right whitespace-nowrap">
                        <div className="inline-flex items-center gap-1">
                          <button
                            type="button"
                            onClick={() => setSelectedReport(report)}
                            title="View Report"
                            className="flex h-8 w-8 items-center justify-center rounded-full text-[#183D32] hover:bg-[#E8EFE5]"
                          >
                            <Eye className="h-3.5 w-3.5" />
                          </button>
                          <button
                            type="button"
                            onClick={() => exportReportAsPrintablePdf(report)}
                            title="Download PDF"
                            className="flex h-8 w-8 items-center justify-center rounded-full text-[#183D32] hover:bg-[#E8EFE5]"
                          >
                            <Download className="h-3.5 w-3.5" />
                          </button>
                          <button
                            type="button"
                            onClick={() => void handleShare(report)}
                            title="Share Report"
                            className="flex h-8 w-8 items-center justify-center rounded-full text-[#183D32] hover:bg-[#E8EFE5]"
                          >
                            {copiedId === report.id ? (
                              <Check className="h-3.5 w-3.5 text-[#397A5B]" />
                            ) : (
                              <Share2 className="h-3.5 w-3.5" />
                            )}
                          </button>
                          <button
                            type="button"
                            onClick={() => {
                              if (selectedReport?.id === report.id) {
                                setSelectedReport(null);
                              }
                              void deleteReport(report.id);
                            }}
                            title="Delete Report"
                            className="flex h-8 w-8 items-center justify-center rounded-full text-[#77877C] hover:bg-[#F7F5ED] hover:text-[#183D32]"
                          >
                            <Trash2 className="h-3.5 w-3.5" />
                          </button>
                        </div>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </motion.section>

        {/* Report Preview Panel */}
        <AnimatePresence>
          {selectedReport && (
            <motion.aside
              key={selectedReport.id}
              layout
              initial={{ opacity: 0, scale: 0.94, x: 18 }}
              animate={{ opacity: 1, scale: 1, x: 0 }}
              exit={{ opacity: 0, scale: 0.94, x: 18 }}
              transition={{ type: 'spring', stiffness: 400, damping: 21 }}
              className="xl:col-span-5 ayur-card bg-white p-6 space-y-4"
            >
            <div className="flex items-start justify-between gap-3">
              <div>
                <div className="flex items-center gap-2">
                  <span className="rounded-full bg-[#E8EFE5] px-2.5 py-0.5 text-[11px] font-semibold text-[#183D32]">
                    {selectedReport.type}
                  </span>
                  <span className="font-mono text-[11px] text-[#77877C]">
                    {selectedReport.id}
                  </span>
                </div>
                <h2 className="mt-2 font-heading text-xl font-semibold text-[#26332D]">
                  {selectedReport.title}
                </h2>
                <p className="text-xs text-[#77877C]">
                  {selectedReport.subject} · {selectedReport.createdAt}
                </p>
              </div>
              <button
                type="button"
                onClick={() => setSelectedReport(null)}
                aria-label="Close report preview"
                className="flex h-8 w-8 items-center justify-center rounded-full bg-[#F7F5ED] text-[#26332D] hover:bg-[#E8EFE5]"
              >
                <X className="h-4 w-4" />
              </button>
            </div>

            <div className="rounded-2xl bg-[#F7F5ED] p-4 text-xs leading-relaxed text-[#26332D]">
              {selectedReport.summary}
            </div>

            <div className="space-y-3">
              {Object.entries(selectedReport.details).map(([key, value]) => (
                <div
                  key={key}
                  className="rounded-2xl border border-[#183D32]/8 bg-[#F7F5ED] p-3.5"
                >
                  <div className="text-[11px] font-semibold uppercase tracking-wider text-[#77877C]">
                    {key}
                  </div>
                  <div className="mt-1 text-xs leading-relaxed text-[#26332D]">
                    {Array.isArray(value) ? value.join(' · ') : value}
                  </div>
                </div>
              ))}
            </div>

            <div className="flex flex-wrap gap-2 pt-2">
              <button
                type="button"
                onClick={() => exportReportAsPrintablePdf(selectedReport)}
                className="inline-flex items-center gap-1.5 rounded-full bg-[#183D32] px-4 py-2 text-xs font-medium text-white hover:bg-[#397A5B]"
              >
                <Download className="h-3.5 w-3.5" />
                Download PDF
              </button>
              <button
                type="button"
                onClick={() => void handleShare(selectedReport)}
                className="inline-flex items-center gap-1.5 rounded-full bg-[#E8EFE5] px-4 py-2 text-xs font-medium text-[#183D32] hover:bg-[#C2A36C]"
              >
                <Share2 className="h-3.5 w-3.5" />
                {copiedId === selectedReport.id ? 'Copied Summary' : 'Share Report'}
              </button>
            </div>
          </motion.aside>
          )}
        </AnimatePresence>
      </div>
    </div>
  );
};
