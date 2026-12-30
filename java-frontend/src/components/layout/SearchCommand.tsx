import React, { useEffect, useMemo, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import { AnimatePresence, motion } from 'motion/react';
import {
  ArrowRight,
  BookOpen,
  FileBarChart2,
  GitCompareArrows,
  HeartPulse,
  Leaf,
  MessageSquareText,
  Network,
  Search,
  X,
} from 'lucide-react';
import { useApp } from '../../context/AppContext';
import { AYURVEDIC_PLANTS, SYMPTOM_OPTIONS } from '../../data/knowledgeBase';

export const SearchCommand: React.FC = () => {
  const navigate = useNavigate();
  const { isSearchOpen, setIsSearchOpen, reports, openChatWithPrompt } = useApp();
  const [query, setQuery] = useState('');

  useEffect(() => {
    if (!isSearchOpen) {
      setQuery('');
    }
  }, [isSearchOpen]);

  useEffect(() => {
    if (!isSearchOpen) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        setIsSearchOpen(false);
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [isSearchOpen, setIsSearchOpen]);

  const results = useMemo(() => {
    const q = query.trim().toLowerCase();
    const matchedPlants = AYURVEDIC_PLANTS.filter(
      (p) =>
        !q ||
        p.commonName.toLowerCase().includes(q) ||
        p.scientificName.toLowerCase().includes(q) ||
        p.sanskritName.toLowerCase().includes(q) ||
        p.family.toLowerCase().includes(q) ||
        p.medicinalProperties.some((m) => m.toLowerCase().includes(q)) ||
        p.traditionalUses.some((u) => u.toLowerCase().includes(q))
    ).slice(0, q ? 5 : 4);

    const matchedSymptoms = SYMPTOM_OPTIONS.filter(
      (s) =>
        !q ||
        s.label.toLowerCase().includes(q) ||
        s.category.toLowerCase().includes(q)
    ).slice(0, q ? 4 : 3);

    const matchedReports = reports
      .filter(
        (r) =>
          !q ||
          r.title.toLowerCase().includes(q) ||
          r.subject.toLowerCase().includes(q) ||
          r.id.toLowerCase().includes(q)
      )
      .slice(0, 3);

    return { matchedPlants, matchedSymptoms, matchedReports, hasQuery: Boolean(q) };
  }, [query, reports]);

  const goTo = (path: string) => {
    setIsSearchOpen(false);
    navigate(path);
  };

  return (
    <AnimatePresence>
      {isSearchOpen && (
        <motion.div
          initial={{ opacity: 0 }}
          animate={{ opacity: 1 }}
          exit={{ opacity: 0 }}
          transition={{ duration: 0.18 }}
          className="fixed inset-0 z-[70] flex items-start justify-center bg-[#183D32]/35 backdrop-blur-xs p-4 pt-16 sm:pt-24"
          onClick={() => setIsSearchOpen(false)}
        >
          <motion.div
            initial={{ opacity: 0, y: -12, scale: 0.97 }}
            animate={{ opacity: 1, y: 0, scale: 1 }}
            exit={{ opacity: 0, y: -10, scale: 0.97 }}
            transition={{ duration: 0.2 }}
            onClick={(e) => e.stopPropagation()}
            role="dialog"
            aria-modal="true"
            aria-label="Global botanical search"
            className="w-full max-w-2xl overflow-hidden rounded-[26px] bg-white border border-[#183D32]/12 shadow-[0_32px_80px_-12px_rgba(24,61,50,0.28)]"
          >
            {/* Command Input */}
            <div className="flex items-center gap-3 border-b border-[#183D32]/10 bg-[#F7F5ED]/65 px-5 py-4">
              <Search className="h-5 w-5 text-[#183D32] shrink-0" />
              <input
                type="text"
                autoFocus
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                placeholder="Search medicinal plants, botanical families, symptoms, or report IDs..."
                className="w-full bg-transparent text-sm text-[#26332D] placeholder:text-[#77877C] focus:outline-none"
              />
              {query && (
                <button
                  type="button"
                  onClick={() => setQuery('')}
                  aria-label="Clear search query"
                  className="flex h-7 w-7 items-center justify-center rounded-full bg-white text-[#77877C] hover:text-[#183D32]"
                >
                  <X className="h-3.5 w-3.5" />
                </button>
              )}
              <button
                type="button"
                onClick={() => setIsSearchOpen(false)}
                className="rounded-lg border border-[#183D32]/15 bg-white px-2 py-1 text-[11px] font-medium text-[#77877C] hover:text-[#183D32]"
              >
                ESC
              </button>
            </div>

            {/* Results Body */}
            <div className="max-h-[65vh] overflow-y-auto p-4 sm:p-5 space-y-5">
              {/* Quick Shortcuts */}
              {!results.hasQuery && (
                <div className="grid grid-cols-1 sm:grid-cols-3 gap-2.5">
                  <button
                    type="button"
                    onClick={() => goTo('/identify')}
                    className="flex items-center justify-between rounded-2xl bg-[#E8EFE5] px-3.5 py-2.5 text-left text-xs font-medium text-[#183D32] hover:bg-[#dce7d7]"
                  >
                    <span className="flex items-center gap-2">
                      <Leaf className="h-4 w-4 text-[#245640]" />
                      Identify a Plant
                    </span>
                    <ArrowRight className="h-3.5 w-3.5" />
                  </button>
                  <button
                    type="button"
                    onClick={() => goTo('/compare')}
                    className="flex items-center justify-between rounded-2xl bg-[#F7F5ED] border border-[#C2A36C]/25 px-3.5 py-2.5 text-left text-xs font-medium text-[#183D32] hover:bg-[#efeadd]"
                  >
                    <span className="flex items-center gap-2">
                      <GitCompareArrows className="h-4 w-4 text-[#C2A36C]" />
                      Compare Plants
                    </span>
                    <ArrowRight className="h-3.5 w-3.5" />
                  </button>
                  <button
                    type="button"
                    onClick={() => goTo('/knowledge-graph')}
                    className="flex items-center justify-between rounded-2xl bg-[#183D32] px-3.5 py-2.5 text-left text-xs font-medium text-white hover:bg-[#245640]"
                  >
                    <span className="flex items-center gap-2">
                      <Network className="h-4 w-4 text-[#C2A36C]" />
                      Knowledge Graph
                    </span>
                    <ArrowRight className="h-3.5 w-3.5 text-[#C2A36C]" />
                  </button>
                </div>
              )}

              {/* Empty state */}
              {results.hasQuery &&
                results.matchedPlants.length === 0 &&
                results.matchedSymptoms.length === 0 &&
                results.matchedReports.length === 0 && (
                  <div className="rounded-2xl bg-[#F7F5ED] p-6 text-center space-y-3">
                    <p className="text-sm font-medium text-[#26332D]">
                      No direct local records matched &ldquo;{query}&rdquo;.
                    </p>
                    <button
                      type="button"
                      onClick={() => {
                        const q = query.trim();
                        setIsSearchOpen(false);
                        openChatWithPrompt(q);
                      }}
                      className="inline-flex items-center gap-2 rounded-full bg-[#183D32] px-4 py-2 text-xs font-medium text-white hover:bg-[#245640]"
                    >
                      <MessageSquareText className="h-3.5 w-3.5 text-[#C2A36C]" />
                      Ask AUSHIQ about &ldquo;{query}&rdquo;
                    </button>
                  </div>
                )}

              {/* Medicinal Plants */}
              {results.matchedPlants.length > 0 && (
                <div>
                  <div className="mb-2 flex items-center justify-between px-1">
                    <span className="text-[11px] font-semibold uppercase tracking-wider text-[#77877C]">
                      Medicinal Plants
                    </span>
                    <button
                      type="button"
                      onClick={() => goTo('/knowledge-base')}
                      className="text-[11px] font-medium text-[#397A5B] hover:underline"
                    >
                      View Archive
                    </button>
                  </div>
                  <div className="space-y-1.5">
                    {results.matchedPlants.map((plant) => (
                      <button
                        key={plant.id}
                        type="button"
                        onClick={() => goTo(`/knowledge-base?plant=${plant.id}`)}
                        className="flex w-full items-center justify-between gap-3 rounded-2xl p-2.5 text-left hover:bg-[#E8EFE5]/70"
                      >
                        <div className="flex items-center gap-3 min-w-0">
                          <img
                            src={plant.imageUrl}
                            alt={plant.commonName}
                            className="h-10 w-10 rounded-xl object-cover shrink-0 border border-[#183D32]/10"
                          />
                          <div className="min-w-0">
                            <div className="truncate text-sm font-semibold text-[#26332D]">
                              {plant.commonName}
                            </div>
                            <div className="truncate text-xs text-[#77877C]">
                              <span className="italic">{plant.scientificName}</span> ·{' '}
                              {plant.family}
                            </div>
                          </div>
                        </div>
                        <span className="hidden sm:inline-flex items-center gap-1 rounded-full bg-[#F7F5ED] border border-[#183D32]/10 px-2.5 py-1 text-[11px] font-medium text-[#183D32] shrink-0">
                          <BookOpen className="h-3 w-3 text-[#397A5B]" />
                          Profile
                        </span>
                      </button>
                    ))}
                  </div>
                </div>
              )}

              {/* Symptoms */}
              {results.matchedSymptoms.length > 0 && (
                <div>
                  <div className="mb-2 px-1 text-[11px] font-semibold uppercase tracking-wider text-[#77877C]">
                    Ayurvedic Symptom Focus
                  </div>
                  <div className="grid grid-cols-1 sm:grid-cols-2 gap-1.5">
                    {results.matchedSymptoms.map((s) => (
                      <button
                        key={s.id}
                        type="button"
                        onClick={() => goTo(`/assistant?prompt=${encodeURIComponent(s.label)}`)}
                        className="flex items-center justify-between rounded-2xl border border-[#183D32]/8 px-3 py-2.5 text-left hover:bg-[#E8EFE5]/60"
                      >
                        <span className="flex items-center gap-2 text-xs font-medium text-[#26332D]">
                          <HeartPulse className="h-3.5 w-3.5 text-[#397A5B]" />
                          {s.label}
                        </span>
                        <span className="rounded-full bg-[#E8EFE5] px-2 py-0.5 text-[11px] font-medium text-[#183D32]">
                          {s.category}
                        </span>
                      </button>
                    ))}
                  </div>
                </div>
              )}

              {/* Reports */}
              {results.matchedReports.length > 0 && (
                <div>
                  <div className="mb-2 px-1 text-[11px] font-semibold uppercase tracking-wider text-[#77877C]">
                    Previous Reports
                  </div>
                  <div className="space-y-1">
                    {results.matchedReports.map((r) => (
                      <button
                        key={r.id}
                        type="button"
                        onClick={() => goTo(`/reports?id=${encodeURIComponent(r.id)}`)}
                        className="flex w-full items-center justify-between gap-3 rounded-2xl px-3 py-2 text-left hover:bg-[#F7F5ED]"
                      >
                        <div className="flex items-center gap-2.5 min-w-0">
                          <FileBarChart2 className="h-4 w-4 text-[#183D32] shrink-0" />
                          <div className="min-w-0">
                            <div className="truncate text-xs font-semibold text-[#26332D]">
                              {r.title}
                            </div>
                            <div className="text-[11px] text-[#77877C]">
                              {r.id} · {r.createdAt}
                            </div>
                          </div>
                        </div>
                        <span className="text-[11px] font-medium text-[#397A5B] shrink-0">
                          {r.type}
                        </span>
                      </button>
                    ))}
                  </div>
                </div>
              )}
            </div>
          </motion.div>
        </motion.div>
      )}
    </AnimatePresence>
  );
};
