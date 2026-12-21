import React, { useEffect, useMemo, useRef, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import { AnimatePresence, motion } from 'motion/react';
import {
  Activity,
  BookOpen,
  BrainCircuit,
  FileChartColumn,
  History,
  Search,
  Sprout,
  X,
} from 'lucide-react';
import { useApp } from '../../context/AppContext';
import { AYURVEDIC_PLANTS, SYMPTOM_OPTIONS } from '../../data/knowledgeBase';
import {
  getLocalizedStrings,
  localizeCategory,
  localizePlantTitle,
  localizeReportType,
} from '../../utils/i18n';
import { GENTLE_EASE, LIQUID_SPRING } from '../../utils/motionVariants';

const RECENT_SEARCHES_KEY = 'ayurveda_recent_searches_v1';

export const GlassSearch: React.FC = () => {
  const navigate = useNavigate();
  const { isSearchOpen, setIsSearchOpen, reports, openChatWithPrompt, userProfile } = useApp();
  const lang = userProfile.preferences.language;
  const strings = getLocalizedStrings(lang);

  const [query, setQuery] = useState('');
  const [recentSearches, setRecentSearches] = useState<string[]>(() => {
    try {
      const raw = localStorage.getItem(RECENT_SEARCHES_KEY);
      return raw ? (JSON.parse(raw) as string[]) : ['Tulsi', 'Neem', 'Digestive Wellness'];
    } catch {
      return ['Tulsi', 'Neem', 'Digestive Wellness'];
    }
  });

  const containerRef = useRef<HTMLDivElement>(null);
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (isSearchOpen) {
      window.setTimeout(() => inputRef.current?.focus(), 30);
    } else {
      inputRef.current?.blur();
    }
  }, [isSearchOpen]);

  useEffect(() => {
    const onDocClick = (e: MouseEvent) => {
      if (containerRef.current && !containerRef.current.contains(e.target as Node)) {
        setIsSearchOpen(false);
      }
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === 'Escape' && isSearchOpen) {
        setIsSearchOpen(false);
      }
    };
    document.addEventListener('mousedown', onDocClick);
    window.addEventListener('keydown', onKeyDown);
    return () => {
      document.removeEventListener('mousedown', onDocClick);
      window.removeEventListener('keydown', onKeyDown);
    };
  }, [isSearchOpen, setIsSearchOpen]);

  const recordSearch = (term: string) => {
    const clean = term.trim();
    if (!clean) return;
    setRecentSearches((prev) => {
      const next = [clean, ...prev.filter((t) => t.toLowerCase() !== clean.toLowerCase())].slice(
        0,
        4
      );
      try {
        localStorage.setItem(RECENT_SEARCHES_KEY, JSON.stringify(next));
      } catch {
        // ignore quota error
      }
      return next;
    });
  };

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
    ).slice(0, 4);

    const matchedSymptoms = SYMPTOM_OPTIONS.filter(
      (s) =>
        !q ||
        s.label.toLowerCase().includes(q) ||
        s.category.toLowerCase().includes(q)
    ).slice(0, 4);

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

  const goTo = (path: string, saveTerm?: string) => {
    if (saveTerm) recordSearch(saveTerm);
    setIsSearchOpen(false);
    navigate(path);
  };

  return (
    <div ref={containerRef} className="relative">
      {/* Stable Header Search Pill (never distorts header alignment) */}
      <div
        onClick={() => {
          setIsSearchOpen(true);
          inputRef.current?.focus();
        }}
        className={`flex h-9 w-[155px] sm:w-[215px] lg:w-[240px] items-center gap-2 rounded-full px-3 transition-all duration-200 cursor-text ${
          isSearchOpen
            ? 'glass-level-3 ring-2 ring-[#397A5B]/30'
            : 'glass-level-1 hover:bg-white/70'
        }`}
      >
        <Search className="h-3.5 w-3.5 text-[#16834A] dark:text-[#8BCB55] shrink-0" />
        <input
          ref={inputRef}
          type="text"
          value={query}
          onFocus={() => setIsSearchOpen(true)}
          onChange={(e) => {
            setQuery(e.target.value);
            if (!isSearchOpen) setIsSearchOpen(true);
          }}
          placeholder="Search plants, symptoms..."
          aria-label="Global search"
          className="w-full min-w-0 bg-transparent text-xs text-[#123D2A] dark:text-[#F8F6ED] placeholder:text-[#62756B] dark:placeholder:text-[#A8C2AE] focus:outline-none"
        />
        {query ? (
          <button
            type="button"
            onClick={(e) => {
              e.stopPropagation();
              setQuery('');
              inputRef.current?.focus();
            }}
            aria-label="Clear search"
            className="flex h-5 w-5 items-center justify-center rounded-full bg-white/80 text-[#77877C] hover:text-[#183D32] shrink-0"
          >
            <X className="h-3 w-3" />
          </button>
        ) : isSearchOpen ? (
          <button
            type="button"
            onClick={(e) => {
              e.stopPropagation();
              setIsSearchOpen(false);
            }}
            aria-label="Close search"
            className="flex h-5 w-5 items-center justify-center rounded-full bg-white/80 text-[#183D32] hover:bg-white shrink-0"
          >
            <X className="h-3 w-3" />
          </button>
        ) : (
          <kbd className="hidden md:inline-flex items-center rounded-md bg-white/80 border border-[#183D32]/10 px-1.5 py-0.5 text-[10px] font-semibold text-[#183D32] shrink-0">
            ⌘K
          </kbd>
        )}
      </div>

      {/* Centered, Evenly Divided Liquid Glass Search Window */}
      <AnimatePresence>
        {isSearchOpen && (
          <div className="fixed inset-x-0 top-[74px] z-50 flex justify-center px-3 sm:px-6 pointer-events-none">
            <motion.div
              initial={{ opacity: 0, scale: 0.96, y: -10 }}
              animate={{ opacity: 1, scale: 1, y: 0 }}
              exit={{
                opacity: 0,
                scale: 0.96,
                y: -8,
                transition: { duration: 0.18, ease: GENTLE_EASE },
              }}
              transition={LIQUID_SPRING}
              style={{ transformOrigin: 'top center' }}
              role="dialog"
              aria-label="Global Botanical Search Results"
              className="pointer-events-auto w-full max-w-[700px] overflow-hidden rounded-[26px] glass-level-3"
            >
              {/* Balanced 2-Column Content */}
              {results.hasQuery &&
              results.matchedPlants.length === 0 &&
              results.matchedSymptoms.length === 0 &&
              results.matchedReports.length === 0 ? (
                <div className="p-8 text-center space-y-3">
                  <p className="text-sm font-medium text-[#26332D]">
                    {strings.noDirectMatches} &ldquo;{query}&rdquo;.
                  </p>
                  <button
                    type="button"
                    onClick={() => {
                      const q = query.trim();
                      recordSearch(q);
                      setIsSearchOpen(false);
                      openChatWithPrompt(q);
                    }}
                    className="inline-flex items-center gap-2 rounded-full glass-level-4 px-4 py-2 text-xs font-medium text-white"
                  >
                    <BrainCircuit className="h-3.5 w-3.5 text-[#C9A44C]" />
                    {strings.askAiAbout} &ldquo;{query}&rdquo;
                  </button>
                </div>
              ) : (
                <div className="grid grid-cols-1 md:grid-cols-2 divide-y md:divide-y-0 md:divide-x divide-[#183D32]/10 max-h-[68vh] overflow-y-auto">
                  {/* LEFT COLUMN (50%): Recent Searches & Medicinal Plants */}
                  <div className="p-4 sm:p-5 space-y-4">
                    {!results.hasQuery && recentSearches.length > 0 && (
                      <div>
                        <div className="mb-2 flex items-center gap-1.5 text-[10.5px] font-semibold uppercase tracking-wider text-[#62756B] dark:text-[#A8C2AE]">
                          <History className="h-3 w-3 text-[#16834A] dark:text-[#8BCB55]" />
                          {strings.recentSearches}
                        </div>
                        <div className="flex flex-wrap gap-1.5">
                          {recentSearches.map((term) => (
                            <button
                              key={term}
                              type="button"
                              onClick={() => setQuery(term)}
                              className="rounded-full bg-white/80 border border-[#183D32]/10 px-2.5 py-1 text-[11px] font-medium text-[#183D32] hover:bg-[#E8F5EB]"
                            >
                              {term}
                            </button>
                          ))}
                        </div>
                      </div>
                    )}

                    <div>
                      <div className="mb-2 flex items-center justify-between">
                        <span className="text-[10.5px] font-semibold uppercase tracking-wider text-[#77877C]">
                          {strings.medicinalPlants}
                        </span>
                        <button
                          type="button"
                          onClick={() => goTo('/knowledge-base')}
                          className="text-[11px] font-medium text-[#397A5B] hover:underline"
                        >
                          {strings.allPlants}
                        </button>
                      </div>

                      {results.matchedPlants.length === 0 ? (
                        <p className="rounded-2xl bg-white/55 px-3 py-4 text-center text-xs text-[#77877C]">
                          {strings.noMatchingPlants}
                        </p>
                      ) : (
                        <div className="space-y-1.5">
                          {results.matchedPlants.map((plant) => (
                            <button
                              key={plant.id}
                              type="button"
                              onClick={() =>
                                goTo(
                                  `/knowledge-base?plant=${plant.id}`,
                                  plant.commonName.split(' (')[0]
                                )
                              }
                              className="flex w-full items-center gap-3 rounded-2xl p-2 text-left transition hover:bg-white/80"
                            >
                              <img
                                src={plant.imageUrl}
                                alt={plant.commonName}
                                className="h-9 w-9 rounded-xl object-cover shrink-0 border border-white/80"
                              />
                              <div className="min-w-0">
                                <div className="truncate text-xs font-semibold text-[#183D32]">
                                  {localizePlantTitle(plant.id, plant.commonName, lang)}
                                </div>
                                <div className="truncate text-[11px] italic text-[#77877C]">
                                  {plant.scientificName} · {plant.family}
                                </div>
                              </div>
                            </button>
                          ))}
                        </div>
                      )}
                    </div>
                  </div>

                  {/* RIGHT COLUMN (50%): Symptoms, Reports & Intelligence Tools */}
                  <div className="p-4 sm:p-5 space-y-4">
                    <div>
                      <div className="mb-2 flex items-center justify-between">
                        <span className="text-[10.5px] font-semibold uppercase tracking-wider text-[#77877C]">
                          {strings.symptomsWellness}
                        </span>
                        <button
                          type="button"
                          onClick={() => goTo('/symptoms')}
                          className="text-[11px] font-medium text-[#397A5B] hover:underline"
                        >
                          {strings.analyzer}
                        </button>
                      </div>

                      {results.matchedSymptoms.length === 0 ? (
                        <p className="rounded-2xl bg-white/55 px-3 py-3 text-center text-xs text-[#77877C]">
                          {strings.noMatchingSymptoms}
                        </p>
                      ) : (
                        <div className="space-y-1.5">
                          {results.matchedSymptoms.map((s) => (
                            <button
                              key={s.id}
                              type="button"
                              onClick={() =>
                                goTo(`/symptoms?select=${encodeURIComponent(s.label)}`, s.label)
                              }
                              className="flex w-full items-center justify-between gap-2 rounded-xl px-2.5 py-2 text-left transition hover:bg-white/80"
                            >
                              <span className="flex items-center gap-2 min-w-0 text-xs font-medium text-[#26332D]">
                                <Activity className="h-3.5 w-3.5 text-[#16834A] dark:text-[#8BCB55] shrink-0" />
                                <span className="truncate">{s.label}</span>
                              </span>
                              <span className="rounded-full bg-[#E8F5EB] px-2 py-0.5 text-[10px] font-medium text-[#183D32] shrink-0">
                                {localizeCategory(s.category, lang)}
                              </span>
                            </button>
                          ))}
                        </div>
                      )}
                    </div>

                    <div>
                      <div className="mb-2 flex items-center justify-between">
                        <span className="text-[10.5px] font-semibold uppercase tracking-wider text-[#77877C]">
                          {strings.reportsTools}
                        </span>
                        <button
                          type="button"
                          onClick={() => goTo('/reports')}
                          className="text-[11px] font-medium text-[#397A5B] hover:underline"
                        >
                          {strings.allReports}
                        </button>
                      </div>

                      <div className="space-y-1.5">
                        {results.matchedReports.map((r) => (
                          <button
                            key={r.id}
                            type="button"
                            onClick={() =>
                              goTo(`/reports?id=${encodeURIComponent(r.id)}`, r.title)
                            }
                            className="flex w-full items-center gap-2.5 rounded-xl px-2.5 py-2 text-left transition hover:bg-white/80"
                          >
                            <FileChartColumn className="h-3.5 w-3.5 text-[#123D2A] dark:text-[#8BCB55] shrink-0" />
                            <div className="min-w-0 flex-1">
                              <div className="truncate text-xs font-medium text-[#26332D]">
                                {r.title}
                              </div>
                              <div className="text-[10px] text-[#77877C]">
                                {r.id} · {localizeReportType(r.type, lang)}
                              </div>
                            </div>
                          </button>
                        ))}

                        <div className="grid grid-cols-2 gap-2 pt-1">
                          <button
                            type="button"
                            onClick={() => goTo('/compare')}
                            className="flex items-center justify-center gap-1.5 rounded-xl bg-white/75 border border-[#183D32]/10 px-2.5 py-2 text-[11px] font-medium text-[#183D32] hover:bg-[#E8F5EB]"
                          >
                            <BookOpen className="h-3.5 w-3.5 text-[#16834A] dark:text-[#8BCB55]" />
                            {strings.navCompare}
                          </button>
                          <button
                            type="button"
                            onClick={() => goTo('/knowledge-graph')}
                            className="flex items-center justify-center gap-1.5 rounded-xl glass-level-4 px-2.5 py-2 text-[11px] font-medium text-white hover:brightness-110"
                          >
                            <Sprout className="h-3.5 w-3.5 text-[#C9A44C]" />
                            {strings.navKnowledgeGraph}
                          </button>
                        </div>
                      </div>
                    </div>
                  </div>
                </div>
              )}

              {/* Subtle Footer Hint */}
              <div className="flex items-center justify-between border-t border-[#183D32]/10 bg-white/35 px-4 py-2 text-[11px] text-[#77877C]">
                <span>{strings.escHint}</span>
                <button
                  type="button"
                  onClick={() => setIsSearchOpen(false)}
                  className="font-medium text-[#183D32] hover:underline"
                >
                  {strings.closeSearch}
                </button>
              </div>
            </motion.div>
          </div>
        )}
      </AnimatePresence>
    </div>
  );
};
