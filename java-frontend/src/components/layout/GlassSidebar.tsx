import React, { useState } from 'react';
import { NavLink, useLocation, useNavigate } from 'react-router-dom';
import { LayoutGroup, motion } from 'motion/react';
import {
  Activity,
  Bookmark,
  FileChartColumn,
  LayoutDashboard,
  LogOut,
  MessageSquareText,
  PanelLeftClose,
  PanelLeftOpen,
  ScanFace,
  ScanSearch,
  Settings,
  Sprout,
  UserRound,
} from 'lucide-react';
import { useApp } from '../../context/AppContext';
import { getLocalizedStrings } from '../../utils/i18n';
import { CAPSULE_SPRING } from '../../utils/motionVariants';
import { GlassTooltip } from '../glass/LiquidGlass';

export const SIDEBAR_ROUTE_ITEMS = [
  { to: '/', key: 'navDashboard' as const, label: 'Dashboard', icon: LayoutDashboard },
  { to: '/identify', key: 'navIdentify' as const, label: 'Plant Identification', icon: ScanSearch },
  { to: '/skin', key: null, label: 'Skin Analysis', icon: ScanFace },
  { to: '/assistant', key: 'navAiAssistant' as const, label: 'Ask AUSHIQ', icon: MessageSquareText },
  { to: '/knowledge-base', key: null, label: 'Explore Plants', icon: Sprout },
  { to: '/symptoms', key: 'navSymptoms' as const, label: 'Explore Symptoms', icon: Activity },
  { to: '/saved', key: null, label: 'My Saved Plants', icon: Bookmark },
  { to: '/reports', key: null, label: 'Reports', icon: FileChartColumn },
  { to: '/settings', key: 'navSettings' as const, label: 'Settings', icon: Settings },
] as const;

export const GlassSidebar: React.FC = () => {
  const location = useLocation();
  const navigate = useNavigate();
  const { handleLogout, userProfile, savedPlants, reports, backendStatus } = useApp();
  const [expanded, setExpanded] = useState(true);
  const strings = getLocalizedStrings(userProfile.preferences.language);

  const initials = userProfile.fullName
    .split(' ')
    .map((p) => p[0])
    .join('')
    .slice(0, 2)
    .toUpperCase();

  return (
    <>
      {/* Desktop Fixed & Collapsible Glass Sidebar */}
      <aside
        aria-label="Primary Sidebar Navigation"
        className={`hidden md:flex md:sticky md:top-[84px] md:h-[calc(100vh-100px)] shrink-0 flex-col justify-between rounded-[12px] glass-level-2 py-3.5 px-2.5 transition-[width] duration-300 ease-[cubic-bezier(0.22,1,0.36,1)] z-30 ${
          expanded ? 'w-[244px]' : 'w-[72px]'
        }`}
      >
        {/* Top AUSHIQ Brand Lockup */}
        <div className="px-1.5 pb-3 border-b border-[#123D2A]/10 dark:border-[#C9A44C]/18">
          <div className={`flex items-center ${expanded ? 'justify-between gap-2' : 'justify-center'}`}>
            <button
              type="button"
              onClick={() => navigate('/')}
              className="flex items-center gap-2.5 text-left group min-w-0"
              aria-label="AUSHIQ Home"
            >
              <img
                src="/aushiq-symbol.png"
                alt="AUSHIQ official symbol"
                className="h-9 w-9 shrink-0 rounded-xl object-contain transition-transform duration-200 group-hover:scale-105"
              />
              {expanded && (
                <div className="min-w-0 leading-tight">
                  <div className="font-ui text-[15px] font-bold tracking-[0.16em] text-[#0B3B2B] dark:text-[#F8F6ED]">
                    AUSHIQ
                  </div>
                  <div className="truncate text-[10px] font-medium text-[#62756B] dark:text-[#A8C2AE]">
                    Ayurvedic Herbarium
                  </div>
                </div>
              )}
            </button>
          </div>
        </div>

        {/* Navigation Links */}
        <LayoutGroup id="glass-sidebar-morph">
          <nav className="flex flex-1 flex-col gap-1 overflow-y-auto py-3 px-0.5">
            {SIDEBAR_ROUTE_ITEMS.map((item) => {
              const Icon = item.icon;
              const isActive =
                item.to === '/'
                  ? location.pathname === '/'
                  : location.pathname.startsWith(item.to);
              const label = item.key ? strings[item.key] : item.label;
              const count =
                item.to === '/saved'
                  ? savedPlants.length
                  : item.to === '/reports'
                    ? reports.length
                    : null;

              return (
                <NavLink
                  key={item.to}
                  to={item.to}
                  aria-label={label}
                  className={`group relative flex items-center rounded-[10px] transition-colors ${
                    expanded ? 'justify-between px-3 py-2.5' : 'justify-center h-10 w-10 mx-auto'
                  } ${
                    isActive
                      ? 'text-[#0B3B2B] dark:text-[#F8F6ED] font-semibold'
                      : 'text-[#123D2A]/80 dark:text-[#F8F6ED]/78 hover:bg-white/60 dark:hover:bg-[#16834A]/20 hover:text-[#0B3B2B] dark:hover:text-white'
                  }`}
                >
                  {isActive && (
                    <motion.span
                      layoutId="glass-sidebar-active-capsule"
                      transition={CAPSULE_SPRING}
                      className="absolute inset-0 rounded-[10px] bg-[#E9F4EC] dark:bg-[#16834A]/32 border border-[#123D2A]/16 dark:border-[#8BCB55]/30"
                    />
                  )}
                  <span className="relative z-10 flex items-center gap-3 min-w-0">
                    <Icon
                      className={`h-[18px] w-[18px] shrink-0 transition-transform duration-200 group-hover:scale-105 ${
                        isActive
                          ? 'text-[#16834A] dark:text-[#8BCB55]'
                          : 'text-[#123D2A]/75 dark:text-[#A8C2AE]'
                      }`}
                      strokeWidth={isActive ? 2.15 : 1.75}
                    />
                    {expanded && <span className="truncate text-[13px]">{label}</span>}
                  </span>
                  {expanded && count !== null && (
                    <span className="relative z-10 rounded-full bg-[#123D2A]/10 dark:bg-[#08291D]/70 px-2 py-0.5 text-[10px] font-semibold text-[#123D2A] dark:text-[#C9A44C]">
                      {count}
                    </span>
                  )}
                  {!expanded && <GlassTooltip label={label} position="right" />}
                </NavLink>
              );
            })}
          </nav>
        </LayoutGroup>

        {/* Bottom User Profile, Account Info & Collapse Control */}
        <div className="pt-2.5 border-t border-[#123D2A]/10 dark:border-[#C9A44C]/18 space-y-2">
          {expanded ? (
            <div className="rounded-[10px] glass-level-1 p-2.5">
              <div className="flex items-center gap-2.5">
                <div className="flex h-8 w-8 shrink-0 items-center justify-center rounded-full bg-[#123D2A] text-[11px] font-semibold text-[#C9A44C]">
                  {initials || <UserRound className="h-4 w-4" />}
                </div>
                <div className="min-w-0 flex-1">
                  <div className="truncate text-xs font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
                    {userProfile.fullName}
                  </div>
                  <div className="truncate text-[10.5px] text-[#62756B] dark:text-[#A8C2AE]">
                    {userProfile.email}
                  </div>
                </div>
              </div>
              <div className={`mt-2 flex items-center text-[10.5px] text-[#62756B] dark:text-[#A8C2AE] ${backendStatus === 'offline' ? 'justify-between' : 'justify-end'}`}>
                {backendStatus === 'offline' && (
                  <span className="inline-flex items-center gap-1.5 text-[#8A4B08] dark:text-[#E7B567]">
                    <span className="h-1.5 w-1.5 rounded-full bg-[#C98A2C]" />
                    Offline
                  </span>
                )}
                <button
                  type="button"
                  onClick={() => void handleLogout()}
                  aria-label={strings.navSignOut}
                  className="inline-flex items-center gap-1 rounded-[8px] px-2 py-0.5 font-medium text-[#123D2A] dark:text-[#F8F6ED] hover:bg-[#E9F4EC] dark:hover:bg-[#16834A]/25"
                >
                  <LogOut className="h-3 w-3" />
                  <span>{strings.navSignOut}</span>
                </button>
              </div>
            </div>
          ) : (
            <button
              type="button"
              onClick={() => void handleLogout()}
              aria-label={strings.navSignOut}
              className="group relative mx-auto flex h-10 w-10 items-center justify-center rounded-2xl text-[#62756B] dark:text-[#A8C2AE] hover:bg-white/65 dark:hover:bg-[#16834A]/20 hover:text-[#123D2A] dark:hover:text-white"
            >
              <LogOut className="h-[18px] w-[18px]" strokeWidth={1.75} />
              <GlassTooltip label={strings.navSignOut} position="right" />
            </button>
          )}

          <button
            type="button"
            onClick={() => setExpanded((prev) => !prev)}
            aria-label={expanded ? 'Collapse sidebar' : 'Expand sidebar'}
            className={`group relative flex items-center rounded-2xl text-xs font-medium text-[#62756B] dark:text-[#A8C2AE] hover:bg-white/70 dark:hover:bg-[#16834A]/20 hover:text-[#0B3B2B] dark:hover:text-white ${
              expanded ? 'w-full justify-between px-3 py-2' : 'mx-auto h-9 w-10 justify-center'
            }`}
          >
            {expanded ? (
              <>
                <span>Collapse Sidebar</span>
                <PanelLeftClose className="h-4 w-4 text-[#16834A] dark:text-[#8BCB55]" />
              </>
            ) : (
              <>
                <PanelLeftOpen className="h-4 w-4 text-[#16834A] dark:text-[#8BCB55]" />
                <GlassTooltip label="Expand sidebar" position="right" />
              </>
            )}
          </button>
        </div>
      </aside>

      {/* Compact Responsive Bottom Navigation (< md screens) */}
      <nav
        aria-label="Compact Navigation"
        className="fixed bottom-3 left-3 right-3 z-40 flex md:hidden items-center justify-around rounded-[12px] glass-level-3 px-2 py-2 overflow-x-auto"
      >
        {[
          SIDEBAR_ROUTE_ITEMS[0],
          SIDEBAR_ROUTE_ITEMS[1],
          SIDEBAR_ROUTE_ITEMS[2],
          SIDEBAR_ROUTE_ITEMS[3],
          SIDEBAR_ROUTE_ITEMS[4],
          SIDEBAR_ROUTE_ITEMS[5],
          SIDEBAR_ROUTE_ITEMS[6],
          SIDEBAR_ROUTE_ITEMS[8],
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
                  ? 'bg-[#E9F4EC] dark:bg-[#16834A]/40 text-[#0B3B2B] dark:text-white shadow-xs'
                  : 'text-[#62756B] dark:text-[#A8C2AE]'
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
