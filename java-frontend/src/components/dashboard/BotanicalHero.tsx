import React, { useEffect, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import {
  Activity,
  ArrowRight,
  BrainCircuit,
  Calendar,
  ScanFace,
  ScanSearch,
  Server,
} from 'lucide-react';
import { useApp } from '../../context/AppContext';
import { getGreetingForHour } from '../../utils/i18n';
import { GlassCard } from '../glass/LiquidGlass';

export const BotanicalHero: React.FC = () => {
  const navigate = useNavigate();
  const { userProfile, backendStatus, healthInfo } = useApp();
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
    month: 'short',
    day: 'numeric',
  });

  const speciesCount = healthInfo?.datasets_ready?.plant_species ?? 391;
  const skinCount = healthInfo?.datasets_ready?.skin_conditions ?? 12;

  return (
    <GlassCard level={2} hoverLift={false} refraction className="p-5 sm:p-7 space-y-5">
      <div className="flex flex-col gap-5 lg:flex-row lg:items-center lg:justify-between">
        <div className="max-w-2xl space-y-2.5">
          <div className="flex flex-wrap items-center gap-2.5">
            <span className="inline-flex items-center gap-2 rounded-full bg-[#123D2A] px-3.5 py-1 text-[11px] font-semibold tracking-[0.12em] text-[#C9A44C] uppercase">
              <img src="/aushiq-symbol.png" alt="" aria-hidden="true" className="h-4 w-4 object-contain" />
              Nature Meets Intelligence
            </span>
            <span className="inline-flex items-center gap-1.5 rounded-full glass-level-1 px-3 py-1 text-[11px] font-medium text-[#123D2A] dark:text-[#F8F6ED]">
              <Calendar className="h-3 w-3 text-[#16834A] dark:text-[#8BCB55]" />
              {greeting}, {explorerName} · {dateLabel}
            </span>
          </div>

          <h1 className="font-heading text-3xl sm:text-4xl font-medium tracking-[-0.02em] text-[#0B3B2B] dark:text-[#F8F6ED]">
            Welcome to AUSHIQ
          </h1>

          <p className="max-w-xl text-sm leading-relaxed text-[#62756B] dark:text-[#A8C2AE]">
            AI-Powered Ayurvedic Intelligence combining BioCLIP plant identification, visual skin
            condition screening, and classical botanical knowledge backed by real research sources.
          </p>
        </div>

        {/* Backend Connection Status Summary */}
        <div className="w-full lg:w-[320px] shrink-0 rounded-[22px] glass-level-1 p-4 space-y-2.5">
          <div className="flex items-center justify-between gap-2">
            <span className="inline-flex items-center gap-1.5 text-xs font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
              <Server className="h-4 w-4 text-[#16834A] dark:text-[#8BCB55]" />
              Backend Connection
            </span>
            <span
              className={`inline-flex items-center gap-1.5 rounded-full px-2.5 py-0.5 text-[11px] font-semibold ${
                backendStatus === 'connected'
                  ? 'bg-[#E9F4EC] text-[#123D2A] dark:bg-[#16834A]/30 dark:text-[#8BCB55]'
                  : backendStatus === 'checking'
                    ? 'bg-[#F8F6ED] text-[#C9A44C]'
                    : 'bg-red-100 text-red-700 dark:bg-red-950/50 dark:text-red-300'
              }`}
            >
              <Activity className="h-3 w-3" />
              {backendStatus === 'connected'
                ? 'Connected'
                : backendStatus === 'checking'
                  ? 'Checking'
                  : 'Offline'}
            </span>
          </div>
          <div className="grid grid-cols-3 gap-2 text-center">
            <div className="rounded-xl bg-white/80 dark:bg-[#08291D]/70 px-2 py-1.5">
              <div className="text-xs font-bold text-[#0B3B2B] dark:text-[#F8F6ED]">{speciesCount}</div>
              <div className="text-[10px] text-[#62756B] dark:text-[#A8C2AE]">Plant Species</div>
            </div>
            <div className="rounded-xl bg-white/80 dark:bg-[#08291D]/70 px-2 py-1.5">
              <div className="text-xs font-bold text-[#0B3B2B] dark:text-[#F8F6ED]">{skinCount}</div>
              <div className="text-[10px] text-[#62756B] dark:text-[#A8C2AE]">Skin Classes</div>
            </div>
            <div className="rounded-xl bg-white/80 dark:bg-[#08291D]/70 px-2 py-1.5">
              <div className="text-xs font-bold text-[#0B3B2B] dark:text-[#C9A44C]">
                {healthInfo?.models_ready?.gemini_configured ? 'Gemini' : 'Local'}
              </div>
              <div className="text-[10px] text-[#62756B] dark:text-[#A8C2AE]">AI Mode</div>
            </div>
          </div>
        </div>
      </div>

      {/* Prominent Primary Actions: Plant Identification + Skin Analysis + AI Assistant */}
      <div className="grid grid-cols-1 md:grid-cols-3 gap-4 pt-1">
        <button
          type="button"
          onClick={() => navigate('/identify')}
          className="group relative flex flex-col justify-between rounded-[22px] bg-[#123D2A] p-5 text-left text-white shadow-sm transition hover:bg-[#0B3B2B]"
        >
          <div className="flex items-start justify-between gap-3">
            <div className="flex h-11 w-11 items-center justify-center rounded-2xl bg-[#16834A] text-white">
              <ScanSearch className="h-5 w-5" />
            </div>
            <ArrowRight className="h-4 w-4 text-[#8BCB55] transition-transform group-hover:translate-x-1" />
          </div>
          <div className="mt-4">
            <h2 className="font-heading text-lg font-semibold text-white">Plant Identification</h2>
            <p className="mt-1 text-xs leading-relaxed text-[#E9F4EC]/85">
              Scan or upload a leaf or flower photo to identify Ayurvedic species and morphology.
            </p>
          </div>
        </button>

        <button
          type="button"
          onClick={() => navigate('/skin')}
          className="group relative flex flex-col justify-between rounded-[22px] bg-gradient-to-br from-[#0B3B2B] to-[#16834A] p-5 text-left text-white shadow-sm transition hover:brightness-105"
        >
          <div className="flex items-start justify-between gap-3">
            <div className="flex h-11 w-11 items-center justify-center rounded-2xl bg-white/15 text-[#C9A44C]">
              <ScanFace className="h-5 w-5" />
            </div>
            <ArrowRight className="h-4 w-4 text-[#C9A44C] transition-transform group-hover:translate-x-1" />
          </div>
          <div className="mt-4">
            <h2 className="font-heading text-lg font-semibold text-white">Skin Analysis</h2>
            <p className="mt-1 text-xs leading-relaxed text-[#E9F4EC]/85">
              Visual dermatological pattern screening paired with non-diagnostic Ayurvedic precautions.
            </p>
          </div>
        </button>

        <button
          type="button"
          onClick={() => navigate('/assistant')}
          className="group relative flex flex-col justify-between rounded-[22px] glass-level-1 border border-[#C9A44C]/35 p-5 text-left transition hover:border-[#16834A]"
        >
          <div className="flex items-start justify-between gap-3">
            <div className="flex h-11 w-11 items-center justify-center rounded-2xl bg-[#E9F4EC] dark:bg-[#16834A]/25 text-[#123D2A] dark:text-[#8BCB55]">
              <BrainCircuit className="h-5 w-5" />
            </div>
            <ArrowRight className="h-4 w-4 text-[#16834A] dark:text-[#C9A44C] transition-transform group-hover:translate-x-1" />
          </div>
          <div className="mt-4">
            <h2 className="font-heading text-lg font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
              AI Assistant
            </h2>
            <p className="mt-1 text-xs leading-relaxed text-[#62756B] dark:text-[#A8C2AE]">
              Ask multi-agent Ayurvedic questions or attach plant and skin images directly in chat.
            </p>
          </div>
        </button>
      </div>
    </GlassCard>
  );
};
