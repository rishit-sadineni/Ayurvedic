import React, { useState } from 'react';
import { NavLink, useLocation } from 'react-router-dom';
import { LayoutGroup, motion } from 'motion/react';
import {
  BookOpen,
  Brain,
  ChevronLeft,
  ChevronRight,
  FileBarChart2,
  GitCompareArrows,
  HeartPulse,
  Home,
  Leaf,
  LogOut,
  Network,
  SlidersHorizontal,
  Sparkles,
} from 'lucide-react';
import { useApp } from '../../context/AppContext';
import { getLocalizedStrings } from '../../utils/i18n';
import { CAPSULE_SPRING } from '../../utils/motionVariants';
import { GlassTooltip } from '../glass/LiquidGlass';

export const SIDEBAR_ROUTE_ITEMS = [
  { to: '/', key: 'navDashboard' as const, label: 'Dashboard', icon: Home },
  { to: '/identify', key: 'navIdentify' as const, label: 'Plant Identification', icon: Leaf },
  { to: '/symptoms', key: 'navSymptoms' as const, label: 'Symptom Analysis', icon: HeartPulse },
  { to: '/ai-analysis', key: 'navAiAnalysis' as const, label: 'AI Analysis', icon: Brain },
  { to: '/knowledge-base', key: 'navKnowledgeBase' as const, label: 'Knowledge Base', icon: BookOpen },
  { to: '/compare', key: 'navComparePlants' as const, label: 'Compare Plants', icon: GitCompareArrows },
  { to: '/knowledge-graph', key: 'navKnowledgeGraph' as const, label: 'Knowledge Graph', icon: Network },
  { to: '/reports', key: 'navReports' as const, label: 'Previous Reports', icon: FileBarChart2 },
] as const;

export const GlassSidebar: React.FC = () => {
  const location = useLocation();
  const { handleLogout, isChatOpen, setIsChatOpen, userProfile } = useApp();
  const [expanded, setExpanded] = useState(false);
  const strings = getLocalizedStrings(userProfile.preferences.language);

  const activeIndex = SIDEBAR_ROUTE_ITEMS.findIndex((item) =>
    item.to === '/' ? location.pathname === '/' : location.pathname.startsWith(item.to)
  );
  const isSettingsActive = location.pathname.startsWith('/settings');

  return (
    <>
      {/* Desktop & Tablet Floating Translucent Glass Rail */}
      <aside
        aria-label="Primary Navigation"
        className={`hidden md:flex md:sticky md:top-[84px] md:h-[calc(100vh-104px)] shrink-0 flex-col justify-between rounded-[28px] glass-level-1 py-3 px-2 transition-[width] duration-300 ease-[cubic-bezier(0.22,1,0.36,1)] z-30 ${
          expanded ? 'w-[220px]' : 'w-[66px]'
        }`}
      >
        {/* Top Expand / Collapse Control */}
        <div className="flex items-center justify-between px-1">
          {expanded ? (
            <>
              <span className="pl-2 text-[10px] font-semibold uppercase tracking-[0.16em] text-[#77877C]">
                {strings.navSectionLabel}
              </span>
              <button
                type="button"
                onClick={() => setExpanded(false)}
                aria-label="Collapse sidebar"
                className="flex h-7 w-7 items-center justify-center rounded-full bg-white/75 text-[#183D32] hover:bg-white"
              >
                <ChevronLeft className="h-4 w-4" />
              </button>
            </>
          ) : (
            <button
              type="button"
              onClick={() => setExpanded(true)}
              aria-label="Expand sidebar"
              title="Expand sidebar labels"
              className="mx-auto flex h-7 w-10 items-center justify-center rounded-full bg-white/55 text-[#77877C] hover:bg-white hover:text-[#183D32]"
            >
              <ChevronRight className="h-3.5 w-3.5" />
            </button>
          )}
        </div>

        {/* Navigation Links + AI Assistant + Settings */}
        <LayoutGroup id="glass-sidebar-morph">
          <nav className="flex flex-1 flex-col justify-center gap-1.5 overflow-y-auto py-2 px-0.5">
            {SIDEBAR_ROUTE_ITEMS.map((item, idx) => {
              const Icon = item.icon;
              const isActive = idx === activeIndex;

              return (
                <NavLink
                  key={item.to}
                  to={item.to}
                  aria-label={item.label}
                  className={`group relative flex items-center rounded-2xl transition-colors ${
                    expanded ? 'gap-3 px-3 py-2.5' : 'justify-center h-10 w-10 mx-auto'
                  } ${
                    isActive
                      ? 'text-[#183D32] font-semibold'
                      : 'text-[#26332D]/78 hover:bg-white/55 hover:text-[#183D32]'
                  }`}
                >
                  {isActive && (
                    <motion.span
                      layoutId="glass-sidebar-sage-capsule"
                      transition={CAPSULE_SPRING}
                      className="absolute inset-0 rounded-2xl bg-gradient-to-br from-[#DDF0E2]/95 via-[#CBE5D3]/88 to-[#A8BBA3]/55 border border-white/85 shadow-[0_8px_18px_-6px_rgba(24,61,50,0.22),inset_0_1px_0_rgba(255,255,255,0.9)]"
                    />
                  )}
                  <Icon
                    className={`relative z-10 h-[18px] w-[18px] shrink-0 transition-transform duration-200 group-hover:scale-110 ${
                      isActive ? 'text-[#183D32]' : ''
                    }`}
                    strokeWidth={isActive ? 2.15 : 1.75}
                  />
                  {expanded && (
                    <span className="relative z-10 truncate text-[13px]">
                      {strings[item.key]}
                    </span>
                  )}
                  {!expanded && <GlassTooltip label={strings[item.key]} position="right" />}
                </NavLink>
              );
            })}

            {/* AI Assistant Quick Launcher */}
            <button
              type="button"
              onClick={() => setIsChatOpen(!isChatOpen)}
              aria-label="AI Assistant"
              className={`group relative flex items-center rounded-2xl transition-colors ${
                expanded ? 'gap-3 px-3 py-2.5 text-left' : 'justify-center h-10 w-10 mx-auto'
              } ${
                isChatOpen
                  ? 'bg-white/80 text-[#183D32] font-semibold shadow-xs'
                  : 'text-[#26332D]/78 hover:bg-white/55 hover:text-[#183D32]'
              }`}
            >
              <Sparkles
                className={`h-[18px] w-[18px] shrink-0 transition-transform duration-200 group-hover:scale-110 ${
                  isChatOpen ? 'text-[#C2A36C]' : 'text-[#397A5B]'
                }`}
                strokeWidth={1.85}
              />
              {expanded && <span className="truncate text-[13px] font-medium">{strings.navAiAssistant}</span>}
              {!expanded && <GlassTooltip label={strings.navAiAssistant} position="right" />}
            </button>

            {/* Settings */}
            <NavLink
              to="/settings"
              aria-label="Settings"
              className={`group relative flex items-center rounded-2xl transition-colors ${
                expanded ? 'gap-3 px-3 py-2.5' : 'justify-center h-10 w-10 mx-auto'
              } ${
                isSettingsActive
                  ? 'text-[#183D32] font-semibold'
                  : 'text-[#26332D]/78 hover:bg-white/55 hover:text-[#183D32]'
              }`}
            >
              {isSettingsActive && (
                <motion.span
                  layoutId="glass-sidebar-sage-capsule"
                  transition={CAPSULE_SPRING}
                  className="absolute inset-0 rounded-2xl bg-gradient-to-br from-[#DDF0E2]/95 via-[#CBE5D3]/88 to-[#A8BBA3]/55 border border-white/85 shadow-[0_8px_18px_-6px_rgba(24,61,50,0.22),inset_0_1px_0_rgba(255,255,255,0.9)]"
                />
              )}
              <SlidersHorizontal
                className="relative z-10 h-[18px] w-[18px] shrink-0 transition-transform duration-200 group-hover:scale-110"
                strokeWidth={isSettingsActive ? 2.15 : 1.75}
              />
              {expanded && <span className="relative z-10 truncate text-[13px]">{strings.navSettings}</span>}
              {!expanded && <GlassTooltip label={strings.navSettings} position="right" />}
            </NavLink>
          </nav>
        </LayoutGroup>

        {/* Bottom Logout */}
        <div className="pt-2 border-t border-[#183D32]/8">
          <button
            type="button"
            onClick={() => void handleLogout()}
            aria-label={strings.navSignOut}
            className={`group relative flex items-center rounded-2xl text-[#77877C] transition hover:bg-white/65 hover:text-[#183D32] ${
              expanded ? 'w-full gap-3 px-3 py-2.5 text-left' : 'mx-auto h-10 w-10 justify-center'
            }`}
          >
            <LogOut className="h-[18px] w-[18px] shrink-0" strokeWidth={1.75} />
            {expanded && <span className="text-[13px] font-medium">{strings.navSignOut}</span>}
            {!expanded && <GlassTooltip label={strings.navSignOut} position="right" />}
          </button>
        </div>
      </aside>

      {/* Mobile Compact Floating Liquid Glass Bottom Navigation */}
      <nav
        aria-label="Mobile Navigation"
        className="fixed bottom-3 left-3 right-3 z-40 flex md:hidden items-center justify-around rounded-[26px] glass-level-3 px-2 py-2 overflow-x-auto"
      >
        {[
          SIDEBAR_ROUTE_ITEMS[0],
          SIDEBAR_ROUTE_ITEMS[1],
          SIDEBAR_ROUTE_ITEMS[2],
          SIDEBAR_ROUTE_ITEMS[4],
          SIDEBAR_ROUTE_ITEMS[5],
          SIDEBAR_ROUTE_ITEMS[6],
          { to: '/settings', label: 'Settings', icon: SlidersHorizontal },
        ].map((item) => {
          const Icon = item.icon;
          const active =
            item.to === '/'
              ? location.pathname === '/'
              : location.pathname.startsWith(item.to);
          return (
            <NavLink
              key={item.to}
              to={item.to}
              aria-label={item.label}
              className={`flex h-10 w-10 shrink-0 items-center justify-center rounded-2xl transition ${
                active
                  ? 'bg-gradient-to-br from-[#DDF0E2] to-[#A8BBA3]/70 text-[#183D32] shadow-xs'
                  : 'text-[#77877C] hover:text-[#183D32]'
              }`}
            >
              <Icon className="h-[18px] w-[18px]" strokeWidth={active ? 2.15 : 1.75} />
            </NavLink>
          );
        })}
      </nav>
    </>
  );
};
