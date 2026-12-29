import React, { useEffect, useRef, useState } from 'react';
import { NavLink, useLocation, useNavigate } from 'react-router-dom';
import { LayoutGroup, motion } from 'motion/react';
import { BookOpen, MessageSquareText, ScanFace, ScanSearch, Sprout, X } from 'lucide-react';
import { useApp } from '../../context/AppContext';
import { getLocalizedStrings, localizePlantTitle } from '../../utils/i18n';
import { CAPSULE_SPRING } from '../../utils/motionVariants';
import { GlassDropdown } from '../glass/LiquidGlass';

export const GlassNavigation: React.FC = () => {
  const location = useLocation();
  const navigate = useNavigate();
  const { savedPlants, userProfile } = useApp();
  const lang = userProfile.preferences.language;
  const strings = getLocalizedStrings(lang);

  const [hoveredKey, setHoveredKey] = useState<string | null>(null);
  const [myPlantsOpen, setMyPlantsOpen] = useState(false);
  const myPlantsRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const onDocClick = (e: MouseEvent) => {
      if (myPlantsRef.current && !myPlantsRef.current.contains(e.target as Node)) {
        setMyPlantsOpen(false);
      }
    };
    document.addEventListener('mousedown', onDocClick);
    return () => document.removeEventListener('mousedown', onDocClick);
  }, []);

  const navItems = [
    { key: 'identify', to: '/identify', label: 'Identify Plant', icon: ScanSearch },
    { key: 'skin', to: '/skin', label: 'Skin Analysis', icon: ScanFace },
    { key: 'assistant', to: '/assistant', label: 'Ask AUSHIQ', icon: MessageSquareText },
    { key: 'compare', to: '/compare', label: strings.navCompare, icon: BookOpen },
    { key: 'graph', to: '/knowledge-graph', label: strings.navGraph, icon: Sprout },
  ];

  return (
    <LayoutGroup id="top-glass-navigation">
      <nav
        aria-label="Header Navigation"
        onMouseLeave={() => setHoveredKey(null)}
        className="hidden xl:flex items-center gap-1 rounded-full glass-level-1 p-1"
      >
        {navItems.map((item) => {
          const Icon = item.icon;
          const isActive =
            item.to === '/'
              ? location.pathname === '/'
              : location.pathname.startsWith(item.to);
          const showCapsule = hoveredKey ? hoveredKey === item.key : isActive;

          return (
            <NavLink
              key={item.key}
              to={item.to}
              onMouseEnter={() => setHoveredKey(item.key)}
              className={`relative flex items-center gap-1.5 rounded-full px-3.5 py-1.5 text-xs font-medium transition-colors ${
                isActive || hoveredKey === item.key
                  ? 'text-[#183D32]'
                  : 'text-[#26332D]/75 hover:text-[#183D32]'
              }`}
            >
              {showCapsule && (
                <motion.span
                  layoutId="top-glass-nav-pill"
                  transition={CAPSULE_SPRING}
                  className={`absolute inset-0 rounded-full ${
                    isActive && !hoveredKey
                      ? 'bg-white/88 shadow-[0_4px_14px_-4px_rgba(24,61,50,0.16)] border border-white'
                      : 'bg-white/65 border border-white/80'
                  }`}
                />
              )}
              {Icon && (
                <Icon
                  className={`relative z-10 h-3.5 w-3.5 transition-transform duration-200 ${
                    hoveredKey === item.key ? 'scale-110 text-[#C2A36C]' : 'text-[#397A5B]'
                  }`}
                />
              )}
              <span className="relative z-10 whitespace-nowrap">{item.label}</span>
            </NavLink>
          );
        })}

        {/* Connected My Plants Liquid Glass Trigger */}
        <div ref={myPlantsRef} className="relative">
          <button
            type="button"
            onMouseEnter={() => setHoveredKey('my-plants')}
            onClick={() => setMyPlantsOpen((prev) => !prev)}
            aria-expanded={myPlantsOpen}
            className="relative flex items-center gap-1.5 rounded-full px-3.5 py-1.5 text-xs font-medium text-[#183D32]"
          >
            {(hoveredKey === 'my-plants' || myPlantsOpen) && (
              <motion.span
                layoutId="top-glass-nav-pill"
                transition={CAPSULE_SPRING}
                className="absolute inset-0 rounded-full bg-white/88 border border-white shadow-[0_4px_14px_-4px_rgba(24,61,50,0.16)]"
              />
            )}
            <span className="relative z-10 h-2 w-2 rounded-full bg-[#397A5B]" />
            <span className="relative z-10 whitespace-nowrap">{strings.navMyPlants}</span>
            <span className="relative z-10 rounded-full bg-[#183D32] px-1.5 py-0.5 text-[10px] font-semibold text-[#C2A36C]">
              {savedPlants.length}
            </span>
          </button>

          <GlassDropdown open={myPlantsOpen} align="left" className="w-[300px]">
            <div className="flex items-center justify-between border-b border-[#183D32]/10 px-4 py-3">
              <span className="font-heading text-sm font-semibold text-[#183D32]">
                {strings.savedHerbarium} ({savedPlants.length})
              </span>
              <div className="flex items-center gap-2">
                <button
                  type="button"
                  onClick={() => {
                    setMyPlantsOpen(false);
                    navigate('/knowledge-base');
                  }}
                  className="text-[11px] font-medium text-[#397A5B] hover:underline"
                >
                  {strings.browseAll}
                </button>
                <button
                  type="button"
                  onClick={() => setMyPlantsOpen(false)}
                  aria-label="Close My Plants"
                  className="flex h-6 w-6 items-center justify-center rounded-full bg-white/75 text-[#183D32]"
                >
                  <X className="h-3 w-3" />
                </button>
              </div>
            </div>

            <div className="max-h-64 overflow-y-auto p-2.5 space-y-1.5">
              {savedPlants.length === 0 ? (
                <p className="px-2 py-4 text-center text-xs text-[#77877C]">
                  {strings.noSavedPlants}
                </p>
              ) : (
                savedPlants.map((plant) => (
                  <button
                    key={plant.id}
                    type="button"
                    onClick={() => {
                      setMyPlantsOpen(false);
                      navigate(`/knowledge-base?plant=${plant.id}`);
                    }}
                    className="flex w-full items-center gap-3 rounded-2xl p-2 text-left hover:bg-white/75"
                  >
                    <img
                      src={plant.imageUrl}
                      alt={plant.commonName}
                      className="h-9 w-9 rounded-xl object-cover bg-[#E8F5EB]"
                    />
                    <div className="min-w-0">
                      <div className="truncate text-xs font-semibold text-[#183D32]">
                        {localizePlantTitle(plant.id, plant.commonName, lang)}
                      </div>
                      <div className="truncate text-[11px] italic text-[#77877C]">
                        {plant.scientificName}
                      </div>
                    </div>
                  </button>
                ))
              )}
            </div>
          </GlassDropdown>
        </div>
      </nav>
    </LayoutGroup>
  );
};
