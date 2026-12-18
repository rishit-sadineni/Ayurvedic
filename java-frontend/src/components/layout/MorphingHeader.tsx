import React, { useEffect, useRef, useState } from 'react';
import { Link, useNavigate } from 'react-router-dom';
import {
  useMotionValueEvent,
  useScroll,
} from 'motion/react';
import {
  ChevronDown,
  FileBarChart2,
  Globe,
  Leaf,
  LogOut,
  Settings,
  Sparkles,
  User,
} from 'lucide-react';
import { useApp } from '../../context/AppContext';
import type { UserProfile } from '../../types/ayurveda';
import { getLocalizedStrings } from '../../utils/i18n';
import { GlassDropdown } from '../glass/LiquidGlass';
import { GlassNavigation } from './GlassNavigation';
import { GlassSearch } from './GlassSearch';
import { NotificationPanel } from './NotificationPanel';

const LANGUAGE_OPTIONS: {
  value: UserProfile['preferences']['language'];
  short: string;
  label: string;
}[] = [
  { value: 'English', short: 'EN', label: 'English' },
  { value: 'Hindi', short: 'हिन्दी', label: 'हिन्दी (Hindi)' },
  { value: 'Telugu', short: 'తెలుగు', label: 'తెలుగు (Telugu)' },
  { value: 'Sanskrit & English', short: 'SA', label: 'Sanskrit & English' },
];

export const MorphingHeader: React.FC = () => {
  const navigate = useNavigate();
  const {
    userProfile,
    savedPlants,
    backendStatus,
    handleLogout,
    setAppLanguage,
  } = useApp();

  const [langOpen, setLangOpen] = useState(false);
  const [profileOpen, setProfileOpen] = useState(false);
  const [isScrolled, setIsScrolled] = useState(false);

  const langRef = useRef<HTMLDivElement>(null);
  const profileRef = useRef<HTMLDivElement>(null);

  const currentLang =
    LANGUAGE_OPTIONS.find((l) => l.value === userProfile.preferences.language) ||
    LANGUAGE_OPTIONS[0];
  const strings = getLocalizedStrings(userProfile.preferences.language);

  // Lightweight threshold scroll listener driving pure GPU-composited morph transitions
  const { scrollY } = useScroll();
  useMotionValueEvent(scrollY, 'change', (latest) => {
    const next = latest > 20;
    setIsScrolled((prev) => (prev === next ? prev : next));
  });

  useEffect(() => {
    const onDocClick = (e: MouseEvent) => {
      const target = e.target as Node;
      if (langRef.current && !langRef.current.contains(target)) setLangOpen(false);
      if (profileRef.current && !profileRef.current.contains(target)) setProfileOpen(false);
    };
    document.addEventListener('mousedown', onDocClick);
    return () => document.removeEventListener('mousedown', onDocClick);
  }, []);

  const initials = userProfile.fullName
    .split(' ')
    .map((part) => part[0])
    .join('')
    .slice(0, 2)
    .toUpperCase();

  return (
    /* Fixed 76px sticky slot prevents any page shift while inner header capsule morphs smoothly on GPU */
    <div className="sticky top-0 z-50 h-[76px] w-full px-3 sm:px-6 pt-2.5 pointer-events-none">
      <header
        className={`pointer-events-auto relative mx-auto flex w-full items-center justify-between gap-2.5 transition-all duration-300 ease-[cubic-bezier(0.22,1,0.36,1)] ${
          isScrolled
            ? 'h-[54px] max-w-[1180px] rounded-[28px] px-4 sm:px-5'
            : 'h-[66px] max-w-[1520px] rounded-[12px] px-2'
        }`}
      >
        {/* GPU-composited Liquid Glass capsule backdrop (opacity transitions without per-frame blur recompiles) */}
        <div
          aria-hidden="true"
          className={`pointer-events-none absolute inset-0 rounded-[inherit] glass-level-3 transition-opacity duration-300 ease-[cubic-bezier(0.22,1,0.36,1)] ${
            isScrolled ? 'opacity-100' : 'opacity-0'
          }`}
        />

        {/* LEFT: Integrated Editorial Logo */}
        <div
          className={`relative z-10 shrink-0 origin-left transition-transform duration-300 ease-[cubic-bezier(0.22,1,0.36,1)] ${
            isScrolled ? 'scale-[0.92]' : 'scale-100'
          }`}
        >
          <Link to="/" className="flex items-center gap-2.5 group">
            <div className="flex h-9 w-9 items-center justify-center rounded-2xl glass-level-4 text-[#C2A36C] shadow-xs transition-transform duration-200 group-hover:scale-105">
              <svg
                viewBox="0 0 24 24"
                fill="none"
                className="h-4.5 w-4.5"
                stroke="currentColor"
                strokeWidth="1.9"
                strokeLinecap="round"
                strokeLinejoin="round"
              >
                <path d="M12 21c-4.5 0-8-3.5-8-8V5c3 0 6 2 8 5 2-3 5-5 8-5v8c0 4.5-3.5 8-8 8Z" />
                <path d="M12 10v11" />
              </svg>
            </div>
            <div className="leading-none">
              <span className="font-heading text-base sm:text-lg font-semibold tracking-tight text-[#183D32]">
                AyurVeda <span className="italic font-normal text-[#397A5B]">AI</span>
              </span>
              <span className="hidden sm:block mt-0.5 text-[9.5px] font-medium uppercase tracking-[0.16em] text-[#77877C]">
                {strings.brandSubtitle}
              </span>
            </div>
          </Link>
        </div>

        {/* CENTER: Floating Liquid Glass Navigation */}
        <div className="relative z-10">
          <GlassNavigation />
        </div>

        {/* RIGHT: Inline Expanding Search, Language, Notifications, Profile */}
        <div className="relative z-10 flex items-center gap-1.5 sm:gap-2 shrink-0">
          <GlassSearch />

          {/* Language Selector */}
          <div ref={langRef} className="relative">
            <button
              type="button"
              onClick={() => {
                setLangOpen((prev) => !prev);
                setProfileOpen(false);
              }}
              aria-label="Select Language"
              aria-expanded={langOpen}
              className="flex h-9 items-center gap-1 rounded-full glass-level-1 px-2.5 text-xs font-semibold text-[#183D32] hover:bg-white/75"
            >
              <Globe className="h-3.5 w-3.5 text-[#397A5B]" />
              <span className="hidden sm:inline">{currentLang.short}</span>
              <ChevronDown className="h-3 w-3 text-[#77877C]" />
            </button>

            <GlassDropdown open={langOpen} align="right" className="w-48 p-1.5">
              {LANGUAGE_OPTIONS.map((opt) => {
                const active = opt.value === userProfile.preferences.language;
                return (
                  <button
                    key={opt.value}
                    type="button"
                    onClick={() => {
                      setAppLanguage(opt.value);
                      setLangOpen(false);
                    }}
                    className={`flex w-full items-center justify-between rounded-xl px-3 py-2 text-xs font-medium ${
                      active
                        ? 'glass-level-4 text-white'
                        : 'text-[#26332D] hover:bg-white/75'
                    }`}
                  >
                    <span>{opt.label}</span>
                    {active && <span className="h-1.5 w-1.5 rounded-full bg-[#C2A36C]" />}
                  </button>
                );
              })}
            </GlassDropdown>
          </div>

          {/* Notifications Panel */}
          <NotificationPanel />

          {/* Profile Menu */}
          <div ref={profileRef} className="relative">
            <button
              type="button"
              onClick={() => {
                setProfileOpen((prev) => !prev);
                setLangOpen(false);
              }}
              aria-label="User Profile Menu"
              aria-expanded={profileOpen}
              className="flex h-9 items-center gap-2 rounded-full glass-level-1 p-1 sm:pr-2.5 hover:bg-white/75"
            >
              {userProfile.avatarUrl ? (
                <img
                  src={userProfile.avatarUrl}
                  alt={userProfile.fullName}
                  className="h-7 w-7 rounded-full object-cover"
                />
              ) : (
                <div className="flex h-7 w-7 items-center justify-center rounded-full bg-gradient-to-br from-[#183D32] to-[#397A5B] text-[11px] font-semibold text-[#F7F5ED]">
                  {initials}
                </div>
              )}
              <ChevronDown className="hidden sm:block h-3.5 w-3.5 text-[#77877C]" />
            </button>

            <GlassDropdown open={profileOpen} align="right" className="w-[270px]">
              <div className="border-b border-[#183D32]/10 p-4">
                <div className="flex items-center gap-3">
                  <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-full bg-[#183D32] text-xs font-semibold text-[#C2A36C]">
                    {initials}
                  </div>
                  <div className="min-w-0">
                    <div className="truncate font-heading text-sm font-semibold text-[#183D32]">
                      {userProfile.fullName}
                    </div>
                    <div className="truncate text-[11px] text-[#77877C]">
                      {userProfile.email}
                    </div>
                  </div>
                </div>
                <div className="mt-3 inline-flex items-center gap-1.5 rounded-full bg-white/80 px-2.5 py-1 text-[11px] font-medium text-[#183D32]">
                  <span
                    className={`h-1.5 w-1.5 rounded-full ${
                      backendStatus === 'connected'
                        ? 'bg-[#397A5B]'
                        : backendStatus === 'checking'
                          ? 'bg-[#C2A36C]'
                          : 'bg-[#77877C]'
                    }`}
                  />
                  {backendStatus === 'connected'
                    ? strings.apiConnected
                    : backendStatus === 'checking'
                      ? strings.apiChecking
                      : strings.apiOffline}
                </div>
              </div>

              <div className="p-2.5 space-y-1">
                <button
                  type="button"
                  onClick={() => {
                    setProfileOpen(false);
                    navigate('/settings');
                  }}
                  className="flex w-full items-center gap-2.5 rounded-xl px-3 py-2 text-xs font-medium text-[#26332D] hover:bg-white/75"
                >
                  <User className="h-4 w-4 text-[#397A5B]" />
                  {strings.profilePreferences}
                </button>
                <button
                  type="button"
                  onClick={() => {
                    setProfileOpen(false);
                    navigate('/reports');
                  }}
                  className="flex w-full items-center gap-2.5 rounded-xl px-3 py-2 text-xs font-medium text-[#26332D] hover:bg-white/75"
                >
                  <FileBarChart2 className="h-4 w-4 text-[#397A5B]" />
                  {strings.myAnalysisHistory}
                </button>
                <button
                  type="button"
                  onClick={() => {
                    setProfileOpen(false);
                    navigate('/knowledge-base');
                  }}
                  className="flex w-full items-center gap-2.5 rounded-xl px-3 py-2 text-xs font-medium text-[#26332D] hover:bg-white/75"
                >
                  <Leaf className="h-4 w-4 text-[#397A5B]" />
                  {strings.savedHerbarium} ({savedPlants.length})
                </button>
                <button
                  type="button"
                  onClick={() => {
                    setProfileOpen(false);
                    navigate('/ai-analysis');
                  }}
                  className="flex w-full items-center gap-2.5 rounded-xl px-3 py-2 text-xs font-medium text-[#26332D] hover:bg-white/75"
                >
                  <Sparkles className="h-4 w-4 text-[#C2A36C]" />
                  {strings.aiResearchStudio}
                </button>
                <button
                  type="button"
                  onClick={() => {
                    setProfileOpen(false);
                    navigate('/settings#security');
                  }}
                  className="flex w-full items-center gap-2.5 rounded-xl px-3 py-2 text-xs font-medium text-[#26332D] hover:bg-white/75"
                >
                  <Settings className="h-4 w-4 text-[#397A5B]" />
                  {strings.securityAccount}
                </button>
                <div className="my-1 border-t border-[#183D32]/8" />
                <button
                  type="button"
                  onClick={() => {
                    setProfileOpen(false);
                    void handleLogout();
                  }}
                  className="flex w-full items-center gap-2.5 rounded-xl px-3 py-2 text-xs font-medium text-[#183D32] hover:bg-white/80"
                >
                  <LogOut className="h-4 w-4" />
                  {strings.navSignOut}
                </button>
              </div>
            </GlassDropdown>
          </div>
        </div>
      </header>
    </div>
  );
};
