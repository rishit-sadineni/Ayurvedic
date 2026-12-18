import React, { useEffect, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import {
  Brain,
  Calendar,
  GitCompareArrows,
  HeartPulse,
  Leaf,
  Network,
  Search,
} from 'lucide-react';
import { useApp } from '../../context/AppContext';
import { getGreetingForHour, getLocalizedStrings } from '../../utils/i18n';
import { GlassButton, GlassCard } from '../glass/LiquidGlass';

const QUICK_SHORTCUTS = [
  { key: 'quickIdentify' as const, to: '/identify', icon: Leaf },
  { key: 'quickSymptoms' as const, to: '/symptoms', icon: HeartPulse },
  { key: 'quickAiAnalysis' as const, to: '/ai-analysis', icon: Brain },
  { key: 'quickCompare' as const, to: '/compare', icon: GitCompareArrows },
  { key: 'quickGraph' as const, to: '/knowledge-graph', icon: Network },
];

export const BotanicalHero: React.FC = () => {
  const navigate = useNavigate();
  const { userProfile, setIsSearchOpen } = useApp();
  const [now, setNow] = useState(() => new Date());

  useEffect(() => {
    const id = window.setInterval(() => setNow(new Date()), 60_000);
    return () => window.clearInterval(id);
  }, []);

  const language = userProfile.preferences.language;
  const strings = getLocalizedStrings(language);
  const greeting = getGreetingForHour(language, now);

  const explorerName = userProfile.fullName
    .split(' ')
    .slice(0, 2)
    .join(' ');

  const dateLabel = now.toLocaleDateString(undefined, {
    weekday: 'short',
    month: 'short',
    day: 'numeric',
  });
  const timeLabel = now.toLocaleTimeString(undefined, {
    hour: 'numeric',
    minute: '2-digit',
  });

  return (
    <GlassCard level={2} hoverLift={false} refraction className="p-5 sm:p-6">
      <div className="flex flex-col gap-4 lg:flex-row lg:items-end lg:justify-between">
        <div className="max-w-2xl">
          <div className="flex flex-wrap items-center gap-2.5">
            <span className="inline-flex items-center gap-1.5 rounded-full glass-level-4 px-3 py-1 text-[11px] font-medium text-[#F7F5ED]">
              <span className="h-1.5 w-1.5 rounded-full bg-[#C2A36C]" />
              {greeting}, {explorerName}
            </span>
            <span className="inline-flex items-center gap-1.5 rounded-full glass-level-1 px-3 py-1 text-[11px] font-medium text-[#26332D]">
              <Calendar className="h-3 w-3 text-[#397A5B]" />
              {dateLabel} · {timeLabel}
            </span>
          </div>

          <h1 className="mt-3 font-heading text-2xl sm:text-3xl xl:text-[36px] font-medium leading-[1.15] tracking-[-0.02em] text-[#183D32]">
            {strings.heroTitle}
          </h1>

          <p className="mt-2 max-w-xl text-sm leading-relaxed text-[#77877C]">
            {strings.heroSubtitle}
          </p>
        </div>

        <div className="w-full lg:w-[340px] shrink-0 space-y-2.5">
          <button
            type="button"
            onClick={() => setIsSearchOpen(true)}
            className="flex w-full items-center justify-between gap-2 rounded-2xl glass-level-1 px-4 py-3 text-left text-xs text-[#77877C] hover:bg-white/75"
          >
            <span className="flex items-center gap-2.5 truncate">
              <Search className="h-4 w-4 text-[#183D32] shrink-0" />
              <span className="truncate">{strings.searchPlaceholder}</span>
            </span>
            <kbd className="rounded-md bg-white/80 border border-[#183D32]/10 px-1.5 py-0.5 text-[10px] font-semibold text-[#183D32] shrink-0">
              ⌘K
            </kbd>
          </button>

          <p className="text-[11px] italic text-[#77877C] text-right hidden sm:block">
            &ldquo;{strings.brandPhilosophy}&rdquo;
          </p>
        </div>
      </div>

      <div className="mt-4 pt-3.5 border-t border-[#183D32]/8 flex flex-wrap items-center gap-2">
        {QUICK_SHORTCUTS.map((action) => {
          const Icon = action.icon;
          return (
            <GlassButton
              key={action.to}
              type="button"
              variant="glass"
              onClick={() => navigate(action.to)}
              className="px-3.5 py-1.5"
            >
              <Icon className="h-3.5 w-3.5 text-[#397A5B] transition-transform duration-200 group-hover:scale-110" />
              <span>{strings[action.key]}</span>
            </GlassButton>
          );
        })}
      </div>
    </GlassCard>
  );
};
