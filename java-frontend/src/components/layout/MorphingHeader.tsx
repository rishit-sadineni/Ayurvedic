import React, { useEffect, useRef, useState } from 'react';
import { Link, useLocation, useNavigate } from 'react-router-dom';
import { useMotionValueEvent, useScroll } from 'motion/react';
import {
  Activity,
  Bookmark,
  BrainCircuit,
  ChevronDown,
  ChevronRight,
  CircleHelp,
  FileChartColumn,
  Home,
  Languages,
  LogOut,
  Moon,
  Server,
  Settings,
  Sun,
  UserRound,
} from 'lucide-react';
import { useApp } from '../../context/AppContext';
import type { UserProfile } from '../../types/ayurveda';
import { getLocalizedStrings } from '../../utils/i18n';
import { GlassDropdown } from '../glass/LiquidGlass';
import { GlassSearch } from './GlassSearch';
import { NotificationPanel } from './NotificationPanel';

const LANGUAGE_OPTIONS: {
  value: UserProfile['preferences']['language'];
  short: string;
  label: string;
}[] = [
  { value: 'English', short: 'EN', label: 'English' },
  { value: 'Hindi', short: 'HI', label: 'हिन्दी (Hindi)' },
  { value: 'Telugu', short: 'TE', label: 'తెలుగు (Telugu)' },
  { value: 'Sanskrit & English', short: 'SA', label: 'Sanskrit & English' },
];

const ROUTE_TITLES: Record<string, string> = {
  '/': 'Dashboard',
  '/identify': 'Plant Identification',
  '/skin': 'Skin Analysis',
  '/assistant': 'AI Assistant',
  '/symptoms': 'Symptom Analysis',
  '/ai-analysis': 'Deep AI Studio',
  '/knowledge-base': 'Explore Plants',
  '/saved': 'My Saved Plants',
  '/compare': 'Compare Plants',
  '/knowledge-graph': 'Knowledge Graph',
  '/reports': 'Reports',
  '/settings': 'Settings',
};

export const MorphingHeader: React.FC = () => {
  const navigate = useNavigate();
  const location = useLocation();
  const {
    userProfile,
    savedPlants,
    backendStatus,
    handleLogout,
    setAppLanguage,
    colorMode,
    toggleColorMode,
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
  const currentTitle = ROUTE_TITLES[location.pathname] || 'AUSHIQ Workspace';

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
    <div className="sticky top-0 z-50 h-[76px] w-full px-3 sm:px-6 pt-2.5 pointer-events-none">
      <header
        className={`pointer-events-auto relative mx-auto flex w-full items-center justify-between gap-2.5 transition-all duration-300 ease-[cubic-bezier(0.22,1,0.36,1)] ${
          isScrolled
            ? 'h-[56px] max-w-[1640px] rounded-[24px] px-4 sm:px-5'
            : 'h-[66px] max-w-[1680px] rounded-[16px] px-2 sm:px-3'
        }`}
      >
        <div
          aria-hidden="true"
          className={`pointer-events-none absolute inset-0 rounded-[inherit] glass-level-3 transition-opacity duration-300 ease-[cubic-bezier(0.22,1,0.36,1)] ${
            isScrolled ? 'opacity-100' : 'opacity-90'
          }`}
        />

        {/* LEFT: Compact Breadcrumb & Brand Mobile Fallback */}
        <div className="relative z-10 flex items-center gap-3 min-w-0">
          <Link to="/" className="flex md:hidden items-center gap-2 shrink-0">
            <img
              src="/aushiq-symbol.png"
              alt="AUSHIQ logo"
              className="h-8 w-8 object-contain"
            />
            <span className="font-ui text-sm font-bold tracking-[0.14em] text-[#0B3B2B] dark:text-[#F8F6ED]">
              AUSHIQ
            </span>
          </Link>

          <nav aria-label="Breadcrumb" className="hidden md:flex items-center gap-2 text-xs min-w-0 shrink-0">
            <Link
              to="/"
              className="inline-flex items-center gap-1.5 rounded-full px-2.5 py-1 font-medium text-[#62756B] dark:text-[#A8C2AE] hover:text-[#0B3B2B] dark:hover:text-white shrink-0"
            >
              <Home className="h-3.5 w-3.5 text-[#16834A] dark:text-[#8BCB55]" />
              <span>AUSHIQ</span>
            </Link>
            <ChevronRight className="h-3.5 w-3.5 text-[#A8C2AE] shrink-0" />
            <span className="truncate font-heading text-sm font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
              {currentTitle}
            </span>
          </nav>
        </div>

        {/* CENTER / RIGHT: Search Bar, Status, Theme, Language, Notifications, Profile */}
        <div className="relative z-10 flex items-center gap-1.5 sm:gap-2 shrink-0">
          <GlassSearch />

          {/* Backend Status Indicator */}
          <button
            type="button"
            onClick={() => navigate('/settings')}
            title="Backend connectivity status"
            className="hidden sm:inline-flex h-9 items-center gap-1.5 rounded-full glass-level-1 px-2.5 text-xs font-medium text-[#123D2A] dark:text-[#F8F6ED]"
          >
            <Server className="h-3.5 w-3.5 text-[#16834A] dark:text-[#8BCB55]" />
            <Activity
              className={`h-3.5 w-3.5 ${
                backendStatus === 'connected'
                  ? 'text-[#16834A] dark:text-[#8BCB55]'
                  : backendStatus === 'checking'
                    ? 'text-[#C9A44C]'
                    : 'text-red-500'
              }`}
            />
            <span className="hidden xl:inline text-[11px]">
              {backendStatus === 'connected'
                ? 'Online'
                : backendStatus === 'checking'
                  ? 'Checking'
                  : 'Offline'}
            </span>
          </button>

          {/* Theme Toggle */}
          <button
            type="button"
            onClick={toggleColorMode}
            aria-label={colorMode === 'dark' ? 'Switch to light theme' : 'Switch to dark theme'}
            title={colorMode === 'dark' ? 'Light theme' : 'Dark botanical theme'}
            className="flex h-9 w-9 items-center justify-center rounded-full glass-level-1 text-[#123D2A] dark:text-[#C9A44C] hover:border-[#C9A44C]/50"
          >
            {colorMode === 'dark' ? <Sun className="h-4 w-4" /> : <Moon className="h-4 w-4" />}
          </button>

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
              className="flex h-9 items-center gap-1.5 rounded-full glass-level-1 px-2.5 text-xs font-semibold text-[#123D2A] dark:text-[#F8F6ED]"
            >
              <Languages className="h-3.5 w-3.5 text-[#16834A] dark:text-[#8BCB55]" />
              <span className="hidden sm:inline">{currentLang.short}</span>
              <ChevronDown className="h-3 w-3 text-[#62756B] dark:text-[#A8C2AE]" />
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
                        : 'text-[#123D2A] dark:text-[#F8F6ED] hover:bg-white/75 dark:hover:bg-[#16834A]/25'
                    }`}
                  >
                    <span>{opt.label}</span>
                    {active && <span className="h-1.5 w-1.5 rounded-full bg-[#C9A44C]" />}
                  </button>
                );
              })}
            </GlassDropdown>
          </div>

          {/* Notifications Panel */}
          <NotificationPanel />

          {/* User Profile Menu */}
          <div ref={profileRef} className="relative">
            <button
              type="button"
              onClick={() => {
                setProfileOpen((prev) => !prev);
                setLangOpen(false);
              }}
              aria-label="User Profile Menu"
              aria-expanded={profileOpen}
              className="flex h-9 items-center gap-2 rounded-full glass-level-1 p-1 sm:pr-2.5"
            >
              {userProfile.avatarUrl ? (
                <img
                  src={userProfile.avatarUrl}
                  alt={userProfile.fullName}
                  className="h-7 w-7 rounded-full object-cover"
                />
              ) : (
                <div className="flex h-7 w-7 items-center justify-center rounded-full bg-[#123D2A] text-[11px] font-semibold text-[#C9A44C]">
                  {initials || <UserRound className="h-3.5 w-3.5" />}
                </div>
              )}
              <ChevronDown className="hidden sm:block h-3.5 w-3.5 text-[#62756B] dark:text-[#A8C2AE]" />
            </button>

            <GlassDropdown open={profileOpen} align="right" className="w-[270px]">
              <div className="border-b border-[#123D2A]/10 dark:border-[#C9A44C]/20 p-4">
                <div className="flex items-center gap-3">
                  <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-full bg-[#123D2A] text-xs font-semibold text-[#C9A44C]">
                    {initials}
                  </div>
                  <div className="min-w-0">
                    <div className="truncate font-heading text-sm font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
                      {userProfile.fullName}
                    </div>
                    <div className="truncate text-[11px] text-[#62756B] dark:text-[#A8C2AE]">
                      {userProfile.email}
                    </div>
                  </div>
                </div>
                <div className="mt-3 inline-flex items-center gap-1.5 rounded-full bg-white/80 dark:bg-[#08291D]/80 px-2.5 py-1 text-[11px] font-medium text-[#123D2A] dark:text-[#F8F6ED]">
                  <Activity
                    className={`h-3 w-3 ${
                      backendStatus === 'connected'
                        ? 'text-[#16834A] dark:text-[#8BCB55]'
                        : backendStatus === 'checking'
                          ? 'text-[#C9A44C]'
                          : 'text-red-500'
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
                  className="flex w-full items-center gap-2.5 rounded-xl px-3 py-2 text-xs font-medium text-[#123D2A] dark:text-[#F8F6ED] hover:bg-white/75 dark:hover:bg-[#16834A]/20"
                >
                  <UserRound className="h-4 w-4 text-[#16834A] dark:text-[#8BCB55]" />
                  {strings.profilePreferences}
                </button>
                <button
                  type="button"
                  onClick={() => {
                    setProfileOpen(false);
                    navigate('/reports');
                  }}
                  className="flex w-full items-center gap-2.5 rounded-xl px-3 py-2 text-xs font-medium text-[#123D2A] dark:text-[#F8F6ED] hover:bg-white/75 dark:hover:bg-[#16834A]/20"
                >
                  <FileChartColumn className="h-4 w-4 text-[#16834A] dark:text-[#8BCB55]" />
                  {strings.myAnalysisHistory}
                </button>
                <button
                  type="button"
                  onClick={() => {
                    setProfileOpen(false);
                    navigate('/saved');
                  }}
                  className="flex w-full items-center gap-2.5 rounded-xl px-3 py-2 text-xs font-medium text-[#123D2A] dark:text-[#F8F6ED] hover:bg-white/75 dark:hover:bg-[#16834A]/20"
                >
                  <Bookmark className="h-4 w-4 text-[#16834A] dark:text-[#8BCB55]" />
                  My Saved Plants ({savedPlants.length})
                </button>
                <button
                  type="button"
                  onClick={() => {
                    setProfileOpen(false);
                    navigate('/assistant');
                  }}
                  className="flex w-full items-center gap-2.5 rounded-xl px-3 py-2 text-xs font-medium text-[#123D2A] dark:text-[#F8F6ED] hover:bg-white/75 dark:hover:bg-[#16834A]/20"
                >
                  <BrainCircuit className="h-4 w-4 text-[#C9A44C]" />
                  AI Assistant
                </button>
                <button
                  type="button"
                  onClick={() => {
                    setProfileOpen(false);
                    navigate('/settings');
                  }}
                  className="flex w-full items-center gap-2.5 rounded-xl px-3 py-2 text-xs font-medium text-[#123D2A] dark:text-[#F8F6ED] hover:bg-white/75 dark:hover:bg-[#16834A]/20"
                >
                  <Settings className="h-4 w-4 text-[#16834A] dark:text-[#8BCB55]" />
                  {strings.securityAccount}
                </button>
                <button
                  type="button"
                  onClick={() => {
                    setProfileOpen(false);
                    navigate('/settings');
                  }}
                  className="flex w-full items-center gap-2.5 rounded-xl px-3 py-2 text-xs font-medium text-[#123D2A] dark:text-[#F8F6ED] hover:bg-white/75 dark:hover:bg-[#16834A]/20"
                >
                  <CircleHelp className="h-4 w-4 text-[#62756B] dark:text-[#A8C2AE]" />
                  Help & Documentation
                </button>
                <div className="my-1 border-t border-[#123D2A]/10 dark:border-[#C9A44C]/18" />
                <button
                  type="button"
                  onClick={() => {
                    setProfileOpen(false);
                    void handleLogout();
                  }}
                  className="flex w-full items-center gap-2.5 rounded-xl px-3 py-2 text-xs font-medium text-[#123D2A] dark:text-[#F8F6ED] hover:bg-white/80 dark:hover:bg-[#16834A]/20"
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
