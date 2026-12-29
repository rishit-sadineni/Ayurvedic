import React, { useEffect, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import {
  ArrowRight,
  Leaf,
  MessageSquareText,
  ScanFace,
  ScanSearch,
  WifiOff,
} from 'lucide-react';
import { useApp } from '../../context/AppContext';
import { getGreetingForHour } from '../../utils/i18n';
import { GlassCard } from '../glass/LiquidGlass';

export const BotanicalHero: React.FC = () => {
  const navigate = useNavigate();
  const { userProfile, backendStatus } = useApp();
  const [now, setNow] = useState(() => new Date());

  useEffect(() => {
    const id = window.setInterval(() => setNow(new Date()), 60_000);
    return () => window.clearInterval(id);
  }, []);

  const language = userProfile.preferences.language;
  const greeting = getGreetingForHour(language, now);
  const explorerName = userProfile.fullName.split(' ').slice(0, 2).join(' ');

  const dateLabel = now.toLocaleDateString(undefined, {
    weekday: 'short',
    day: 'numeric',
    month: 'short',
  });

  return (
    <GlassCard level={2} hoverLift={false} refraction={false} className="p-5 sm:p-6 space-y-5">
      {backendStatus === 'offline' && (
        <div className="flex items-center justify-between gap-2 rounded-[10px] border border-[#C98A2C]/35 bg-[#FDF7EC] dark:bg-[#2F2614] px-3.5 py-2 text-xs text-[#8A4B08] dark:text-[#E7B567]">
          <span className="inline-flex items-center gap-2">
            <WifiOff className="h-3.5 w-3.5 shrink-0" />
            Reference server is currently disconnected. Browsing local herbarium monographs.
          </span>
          <button
            type="button"
            onClick={() => navigate('/settings')}
            className="shrink-0 font-semibold underline hover:opacity-80"
          >
            System Info
          </button>
        </div>
      )}

      <div className="flex flex-col gap-4 lg:flex-row lg:items-end lg:justify-between">
        <div className="max-w-2xl space-y-1.5">
          <p className="text-xs font-medium text-[#62756B] dark:text-[#A8C2AE]">
            {dateLabel} · {greeting}, {explorerName}
          </p>

          <h1 className="font-heading text-3xl sm:text-4xl font-medium tracking-[-0.02em] text-[#0B3B2B] dark:text-[#F8F6ED]">
            Welcome to AUSHIQ
          </h1>

          <p className="max-w-xl text-sm leading-relaxed text-[#62756B] dark:text-[#A8C2AE]">
            Botanical plant lookup, skin pattern notes, and classical Ayurvedic reference backed by
            verified literature.
          </p>
        </div>

        {/* Calm Reference Archive Summary */}
        <div className="flex items-center gap-4 shrink-0 rounded-[10px] border border-[#123D2A]/14 dark:border-[#A8C2AE]/22 bg-[#F6F8F5] dark:bg-[#0D3324] px-4 py-3">
          <div className="flex items-center gap-2 text-[#123D2A] dark:text-[#F8F6ED]">
            <Leaf className="h-4 w-4 text-[#16834A] dark:text-[#8BCB55] shrink-0" />
            <div>
              <div className="text-sm font-semibold leading-tight">1,357</div>
              <div className="text-[11px] text-[#62756B] dark:text-[#A8C2AE]">Species</div>
            </div>
          </div>
          <div className="h-7 w-px bg-[#123D2A]/12 dark:bg-[#A8C2AE]/20" />
          <div>
            <div className="text-sm font-semibold leading-tight text-[#123D2A] dark:text-[#F8F6ED]">
              759
            </div>
            <div className="text-[11px] text-[#62756B] dark:text-[#A8C2AE]">Formulations</div>
          </div>
          <div className="h-7 w-px bg-[#123D2A]/12 dark:bg-[#A8C2AE]/20" />
          <div>
            <div className="text-sm font-semibold leading-tight text-[#123D2A] dark:text-[#F8F6ED]">
              18
            </div>
            <div className="text-[11px] text-[#62756B] dark:text-[#A8C2AE]">Symptom Guides</div>
          </div>
        </div>
      </div>

      {/* Primary Workspace Actions — flat herbarium cards with grounded visuals */}
      <div className="grid grid-cols-1 md:grid-cols-3 gap-3.5 pt-1">
        <button
          type="button"
          onClick={() => navigate('/identify')}
          className="group relative overflow-hidden flex flex-col justify-between rounded-[12px] border border-[#123D2A]/18 dark:border-[#A8C2AE]/24 bg-[#F6F8F5] dark:bg-[#0D3324] p-4.5 text-left transition hover:border-[#16834A]/55"
        >
          {/* Subtle grounded herbarium thumbnail accent */}
          <img
            src="/images/tulsi-leaf-macro.jpg"
            alt=""
            aria-hidden="true"
            className="pointer-events-none absolute -right-3 -bottom-3 h-24 w-24 rounded-tl-[12px] object-cover opacity-18 grayscale contrast-110 transition-opacity group-hover:opacity-28"
          />
          <div className="relative z-10 flex items-center justify-between gap-3">
            <div className="flex h-9 w-9 items-center justify-center rounded-[10px] border border-[#123D2A]/14 bg-white dark:bg-[#123D2A] text-[#123D2A] dark:text-[#8BCB55]">
              <ScanSearch className="h-4.5 w-4.5" />
            </div>
            <ArrowRight className="h-4 w-4 text-[#62756B] dark:text-[#A8C2AE] transition-transform group-hover:translate-x-0.5 group-hover:text-[#123D2A] dark:group-hover:text-white" />
          </div>
          <div className="relative z-10 mt-3.5 pr-12">
            <h2 className="font-heading text-base font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
              Plant Identification
            </h2>
            <p className="mt-1 text-xs leading-snug text-[#62756B] dark:text-[#A8C2AE]">
              Identify a leaf or flower photo with morphology notes.
            </p>
          </div>
        </button>

        <button
          type="button"
          onClick={() => navigate('/skin')}
          className="group relative overflow-hidden flex flex-col justify-between rounded-[12px] border border-[#123D2A]/18 dark:border-[#A8C2AE]/24 bg-[#F6F8F5] dark:bg-[#0D3324] p-4.5 text-left transition hover:border-[#16834A]/55"
        >
          {/* Subtle monochrome botanical line-art */}
          <svg
            aria-hidden="true"
            viewBox="0 0 120 120"
            className="pointer-events-none absolute -right-2 -bottom-2 h-24 w-24 text-[#123D2A] dark:text-[#A8C2AE] opacity-12"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.35"
          >
            <path d="M98 106C62 96 34 68 24 30c38 10 64 38 74 76Z" />
            <path d="M24 30c22 24 46 48 74 76" />
            <path d="M44 50l18-2M54 62l22-1M64 74l22-1M46 52l-1 18M58 64l-1 20" />
          </svg>
          <div className="relative z-10 flex items-center justify-between gap-3">
            <div className="flex h-9 w-9 items-center justify-center rounded-[10px] border border-[#123D2A]/14 bg-white dark:bg-[#123D2A] text-[#123D2A] dark:text-[#8BCB55]">
              <ScanFace className="h-4.5 w-4.5" />
            </div>
            <ArrowRight className="h-4 w-4 text-[#62756B] dark:text-[#A8C2AE] transition-transform group-hover:translate-x-0.5 group-hover:text-[#123D2A] dark:group-hover:text-white" />
          </div>
          <div className="relative z-10 mt-3.5 pr-12">
            <h2 className="font-heading text-base font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
              Skin Analysis
            </h2>
            <p className="mt-1 text-xs leading-snug text-[#62756B] dark:text-[#A8C2AE]">
              Review visible skin patterns with Ayurvedic precautions.
            </p>
          </div>
        </button>

        <button
          type="button"
          onClick={() => navigate('/assistant')}
          className="group relative overflow-hidden flex flex-col justify-between rounded-[12px] border border-[#123D2A]/18 dark:border-[#A8C2AE]/24 bg-[#F6F8F5] dark:bg-[#0D3324] p-4.5 text-left transition hover:border-[#16834A]/55"
        >
          {/* Subtle monochrome herbarium emblem line-art */}
          <svg
            aria-hidden="true"
            viewBox="0 0 120 120"
            className="pointer-events-none absolute -right-2 -bottom-2 h-24 w-24 text-[#123D2A] dark:text-[#A8C2AE] opacity-12"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.35"
          >
            <circle cx="72" cy="70" r="34" />
            <path d="M72 36v68M38 70h68" strokeDasharray="3 4" />
            <path d="M72 52c10 6 10 28 0 36-10-8-10-30 0-36Z" />
          </svg>
          <div className="relative z-10 flex items-center justify-between gap-3">
            <div className="flex h-9 w-9 items-center justify-center rounded-[10px] border border-[#123D2A]/14 bg-white dark:bg-[#123D2A] text-[#123D2A] dark:text-[#8BCB55]">
              <MessageSquareText className="h-4.5 w-4.5" />
            </div>
            <ArrowRight className="h-4 w-4 text-[#62756B] dark:text-[#A8C2AE] transition-transform group-hover:translate-x-0.5 group-hover:text-[#123D2A] dark:group-hover:text-white" />
          </div>
          <div className="relative z-10 mt-3.5 pr-10">
            <h2 className="font-heading text-base font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
              Ask AUSHIQ
            </h2>
            <p className="mt-1 text-xs leading-snug text-[#62756B] dark:text-[#A8C2AE]">
              Ask about plants, symptoms, or preparations with citations.
            </p>
          </div>
        </button>
      </div>
    </GlassCard>
  );
};
