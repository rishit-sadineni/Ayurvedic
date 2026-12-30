import React, { useEffect, useMemo, useRef, useState } from 'react';
import {
  AlertTriangle,
  ArrowRight,
  BookOpen,
  ExternalLink,
  Loader2,
  MessageSquareText,
  Search,
  Trash2,
  X,
} from 'lucide-react';
import { ayurvedaApi } from '../../services/ayurvedaApi';
import type { AyurvedicPlant } from '../../types/ayurveda';
import { FormattedAnswer } from './FormattedAnswer';

export type DoshaAction = 'pacifies' | 'balances' | 'increases' | 'neutral';

export interface DoshaEffectMap {
  vata: DoshaAction;
  pitta: DoshaAction;
  kapha: DoshaAction;
}

export function parsePlantDoshaEffect(doshaText: string): DoshaEffectMap {
  const lower = doshaText.toLowerCase();
  const findState = (name: 'vata' | 'pitta' | 'kapha'): DoshaAction => {
    const incIdx = lower.search(/increase|aggravate|excess may increase|may increase|slightly increases/);
    const pos = lower.indexOf(name);
    if (pos === -1) return 'neutral';
    if (incIdx !== -1 && pos > incIdx) return 'increases';
    if (/tridosh|all three|balances all/.test(lower)) return 'balances';
    if (/pacif|calm|sooth|reduc/.test(lower)) return 'pacifies';
    if (/balanc/.test(lower)) return 'balances';
    return 'balances';
  };
  return {
    vata: findState('vata'),
    pitta: findState('pitta'),
    kapha: findState('kapha'),
  };
}

const ACTION_META: Record<
  DoshaAction,
  { label: string; pct: number; color: string; bg: string }
> = {
  pacifies: { label: 'Pacifies', pct: 82, color: '#16834A', bg: '#E6F4EA' },
  balances: { label: 'Balances', pct: 68, color: '#397A5B', bg: '#EDF4EF' },
  neutral: { label: 'Neutral', pct: 35, color: '#8C9A91', bg: '#F1F3F1' },
  increases: { label: 'May Increase', pct: 62, color: '#C98A2C', bg: '#FDF5E6' },
};

export const DoshaBalanceDiagram: React.FC<{
  title?: string;
  subtitle?: string;
  effects: DoshaEffectMap;
}> = ({ title = 'Dosha Affinity Diagram', subtitle, effects }) => {
  const doshas: { key: keyof DoshaEffectMap; name: string; element: string }[] = [
    { key: 'vata', name: 'Vata', element: 'Air · Space' },
    { key: 'pitta', name: 'Pitta', element: 'Fire · Water' },
    { key: 'kapha', name: 'Kapha', element: 'Earth · Water' },
  ];

  // Triangle SVG vertex positions
  const pts = {
    vata: { x: 100, y: 24 },
    pitta: { x: 170, y: 140 },
    kapha: { x: 30, y: 140 },
  };

  return (
    <div className="rounded-[12px] border border-[#123D2A]/14 dark:border-[#A8C2AE]/22 bg-[#FFFFFF] dark:bg-[#103828] p-5 space-y-4">
      <div>
        <h3 className="font-heading text-base font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
          {title}
        </h3>
        {subtitle && (
          <p className="mt-0.5 text-xs text-[#62756B] dark:text-[#A8C2AE]">{subtitle}</p>
        )}
      </div>

      <div className="grid grid-cols-1 sm:grid-cols-[180px_1fr] gap-5 items-center">
        {/* Tridosha Triangle Schematic */}
        <svg viewBox="0 0 200 170" className="w-full max-w-[190px] mx-auto" role="img" aria-label="Tridosha balance triangle">
          <polygon
            points={`${pts.vata.x},${pts.vata.y} ${pts.pitta.x},${pts.pitta.y} ${pts.kapha.x},${pts.kapha.y}`}
            fill="rgba(22,131,74,0.06)"
            stroke="rgba(18,61,42,0.28)"
            strokeWidth="1.2"
          />
          <line x1="100" y1="24" x2="100" y2="102" stroke="rgba(18,61,42,0.14)" strokeDasharray="3 3" />
          <line x1="170" y1="140" x2="100" y2="102" stroke="rgba(18,61,42,0.14)" strokeDasharray="3 3" />
          <line x1="30" y1="140" x2="100" y2="102" stroke="rgba(18,61,42,0.14)" strokeDasharray="3 3" />

          {doshas.map((d) => {
            const meta = ACTION_META[effects[d.key]];
            const p = pts[d.key];
            const labelY = d.key === 'vata' ? p.y - 10 : p.y + 18;
            return (
              <g key={d.key}>
                <circle cx={p.x} cy={p.y} r="9" fill={meta.color} fillOpacity="0.18" stroke={meta.color} strokeWidth="2" />
                <circle cx={p.x} cy={p.y} r="3.5" fill={meta.color} />
                <text
                  x={p.x}
                  y={labelY}
                  textAnchor="middle"
                  fontSize="11"
                  fontWeight="600"
                  fill="currentColor"
                  className="text-[#123D2A] dark:text-[#F8F6ED]"
                >
                  {d.name}
                </text>
              </g>
            );
          })}

          <circle cx="100" cy="102" r="4" fill="#C9A44C" fillOpacity="0.65" />
        </svg>

        {/* Horizontal Affinity Bars */}
        <div className="space-y-3">
          {doshas.map((d) => {
            const meta = ACTION_META[effects[d.key]];
            return (
              <div key={d.key} className="space-y-1">
                <div className="flex items-center justify-between text-xs">
                  <span className="font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
                    {d.name}{' '}
                    <span className="font-normal text-[#62756B] dark:text-[#A8C2AE]">
                      ({d.element})
                    </span>
                  </span>
                  <span
                    className="rounded-[6px] px-2 py-0.5 text-[11px] font-medium"
                    style={{ backgroundColor: meta.bg, color: meta.color }}
                  >
                    {meta.label}
                  </span>
                </div>
                <div className="h-2 w-full rounded-full bg-[#EAEFEA] dark:bg-[#0D3324] overflow-hidden">
                  <div
                    className="h-full rounded-full transition-all duration-500"
                    style={{ width: `${meta.pct}%`, backgroundColor: meta.color }}
                  />
                </div>
              </div>
            );
          })}
        </div>
      </div>
    </div>
  );
};

export const DravyagunaDiagram: React.FC<{ plant: AyurvedicPlant }> = ({ plant }) => {
  const viryaLower = plant.virya.toLowerCase();
  const isHeating = /ushna|heat|warm/.test(viryaLower);
  const isCooling = /sheeta|cool|cold/.test(viryaLower);
  const thermalPct = isHeating && isCooling ? 50 : isHeating ? 82 : isCooling ? 18 : 50;

  const partsLower = plant.partsUsed.join(' ').toLowerCase();
  const partSlots = [
    { key: 'flower', label: 'Flower / Inflorescence', active: /flower|inflor|manjari/.test(partsLower), cx: 100, cy: 26 },
    { key: 'fruit', label: 'Fruit', active: /fruit|amla|berry/.test(partsLower), cx: 132, cy: 52 },
    { key: 'leaf', label: 'Leaves', active: /leaf|leaves|gel|whole/.test(partsLower), cx: 68, cy: 64 },
    { key: 'seed', label: 'Seeds / Oil', active: /seed|oil/.test(partsLower), cx: 132, cy: 84 },
    { key: 'stem', label: 'Stem / Bark', active: /stem|bark|twig/.test(partsLower), cx: 100, cy: 104 },
    { key: 'root', label: 'Root / Rhizome', active: /root|rhizome|tuber/.test(partsLower), cx: 100, cy: 140 },
  ];

  return (
    <div className="rounded-[12px] border border-[#123D2A]/14 dark:border-[#A8C2AE]/22 bg-[#FFFFFF] dark:bg-[#103828] p-5 space-y-4">
      <div>
        <h3 className="font-heading text-base font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
          Energetics &amp; Plant Anatomy Map
        </h3>
        <p className="mt-0.5 text-xs text-[#62756B] dark:text-[#A8C2AE]">
          Thermal potency (Virya) and highlighted medicinal plant parts used in classical texts.
        </p>
      </div>

      <div className="grid grid-cols-1 md:grid-cols-[1fr_210px] gap-5 items-center">
        <div className="space-y-4">
          {/* Virya Thermal Potency Scale */}
          <div className="rounded-[10px] border border-[#123D2A]/12 dark:border-[#A8C2AE]/18 bg-[#F6F8F5] dark:bg-[#0D3324] p-3.5 space-y-2">
            <div className="flex items-center justify-between text-xs">
              <span className="font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
                Virya (Thermal Potency)
              </span>
              <span className="font-medium text-[#16834A] dark:text-[#8BCB55]">{plant.virya}</span>
            </div>
            <div className="relative h-2.5 w-full rounded-full bg-gradient-to-r from-[#5B9BD5] via-[#E5E8E2] to-[#D97745]">
              <div
                className="absolute top-1/2 -translate-y-1/2 -translate-x-1/2 h-4 w-4 rounded-full bg-[#123D2A] border-2 border-white shadow-sm"
                style={{ left: `${thermalPct}%` }}
              />
            </div>
            <div className="flex justify-between text-[10.5px] text-[#62756B] dark:text-[#A8C2AE]">
              <span>Sheeta (Cooling)</span>
              <span>Balanced</span>
              <span>Ushna (Heating)</span>
            </div>
          </div>

          {/* Rasa & Vipaka */}
          <div className="grid grid-cols-1 sm:grid-cols-2 gap-2.5">
            <div className="rounded-[10px] border border-[#123D2A]/12 dark:border-[#A8C2AE]/18 bg-[#F6F8F5] dark:bg-[#0D3324] p-3">
              <div className="text-[10.5px] font-semibold uppercase tracking-wider text-[#62756B] dark:text-[#A8C2AE]">
                Rasa (Primary Taste)
              </div>
              <div className="mt-1 text-xs font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
                {plant.rasa}
              </div>
            </div>
            <div className="rounded-[10px] border border-[#123D2A]/12 dark:border-[#A8C2AE]/18 bg-[#F6F8F5] dark:bg-[#0D3324] p-3">
              <div className="text-[10.5px] font-semibold uppercase tracking-wider text-[#62756B] dark:text-[#A8C2AE]">
                Vipaka (Post-Digestive)
              </div>
              <div className="mt-1 text-xs font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
                {plant.vipaka}
              </div>
            </div>
          </div>
        </div>

        {/* Schematic Plant Parts Used Diagram */}
        <div className="rounded-[10px] border border-[#123D2A]/12 dark:border-[#A8C2AE]/18 bg-[#F6F8F5] dark:bg-[#0D3324] p-3">
          <div className="text-[10.5px] font-semibold uppercase tracking-wider text-[#62756B] dark:text-[#A8C2AE] text-center mb-1">
            Parts Used
          </div>
          <svg viewBox="0 0 200 165" className="w-full max-w-[190px] mx-auto" role="img" aria-label="Plant anatomy diagram highlighting used parts">
            {/* Stem & Root outline */}
            <line x1="100" y1="30" x2="100" y2="124" stroke="#5A7465" strokeWidth="2.5" strokeLinecap="round" />
            <path d="M100 124 C92 136 82 142 74 150 M100 124 C100 138 100 146 100 154 M100 124 C110 136 118 142 126 150" stroke="#7E6B52" strokeWidth="1.8" fill="none" strokeLinecap="round" />
            {/* Left leaf */}
            <path d="M100 76 C78 72 60 66 56 54 C74 52 90 58 100 76 Z" fill={partSlots[2].active ? '#16834A' : 'none'} fillOpacity={partSlots[2].active ? 0.25 : 0} stroke="#397A5B" strokeWidth="1.5" />
            {/* Right branch */}
            <path d="M100 66 C112 60 120 56 128 52" stroke="#5A7465" strokeWidth="1.5" fill="none" />
            <path d="M100 84 C112 84 120 84 128 84" stroke="#5A7465" strokeWidth="1.5" fill="none" />

            {partSlots.map((slot) => (
              <g key={slot.key}>
                <circle
                  cx={slot.cx}
                  cy={slot.cy}
                  r={slot.active ? 7 : 5}
                  fill={slot.active ? '#16834A' : '#FFFFFF'}
                  stroke={slot.active ? '#0B3B2B' : '#9AA9A0'}
                  strokeWidth={slot.active ? 2 : 1.2}
                />
                {slot.active && <circle cx={slot.cx} cy={slot.cy} r="2.2" fill="#FFFFFF" />}
              </g>
            ))}

            <text x="18" y="68" fontSize="9.5" fill="currentColor" className="text-[#123D2A] dark:text-[#F8F6ED]">Leaf</text>
            <text x="142" y="55" fontSize="9.5" fill="currentColor" className="text-[#123D2A] dark:text-[#F8F6ED]">Fruit</text>
            <text x="142" y="88" fontSize="9.5" fill="currentColor" className="text-[#123D2A] dark:text-[#F8F6ED]">Seed</text>
            <text x="114" y="29" fontSize="9.5" fill="currentColor" className="text-[#123D2A] dark:text-[#F8F6ED]">Flower</text>
            <text x="58" y="108" fontSize="9.5" fill="currentColor" className="text-[#123D2A] dark:text-[#F8F6ED]">Bark</text>
            <text x="114" y="144" fontSize="9.5" fill="currentColor" className="text-[#123D2A] dark:text-[#F8F6ED]">Root</text>
          </svg>
        </div>
      </div>
    </div>
  );
};

export const BotanicalTaxonomyFlow: React.FC<{ plant: AyurvedicPlant }> = ({ plant }) => {
  const steps = [
    { label: 'Family', value: plant.family },
    { label: 'Scientific', value: plant.scientificName },
    { label: 'Sanskrit', value: plant.sanskritName },
    { label: 'Key Action', value: plant.medicinalProperties[0] || plant.category },
    { label: 'Classical Source', value: plant.references[0]?.split('—')[0]?.trim() || 'API' },
  ];

  return (
    <div className="rounded-[12px] border border-[#123D2A]/14 dark:border-[#A8C2AE]/22 bg-[#F6F8F5] dark:bg-[#0D3324] p-4">
      <div className="text-[11px] font-semibold uppercase tracking-wider text-[#62756B] dark:text-[#A8C2AE] mb-3">
        Classification &amp; Lineage Flow
      </div>
      <div className="flex flex-col md:flex-row md:items-center gap-2">
        {steps.map((step, idx) => (
          <React.Fragment key={step.label}>
            <div className="flex-1 rounded-[10px] border border-[#123D2A]/12 dark:border-[#A8C2AE]/20 bg-white dark:bg-[#103828] px-3 py-2.5 min-w-0">
              <div className="text-[10px] font-semibold uppercase tracking-wider text-[#62756B] dark:text-[#A8C2AE]">
                {step.label}
              </div>
              <div className="mt-0.5 truncate text-xs font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
                {step.value}
              </div>
            </div>
            {idx < steps.length - 1 && (
              <ArrowRight className="hidden md:block h-3.5 w-3.5 shrink-0 text-[#62756B] dark:text-[#A8C2AE]" />
            )}
          </React.Fragment>
        ))}
      </div>
    </div>
  );
};

export const PathwayFlowDiagram: React.FC<{
  title?: string;
  steps: { label: string; value: string }[];
}> = ({ title = 'Classical Reference Pathway', steps }) => {
  return (
    <div className="rounded-[12px] border border-[#123D2A]/14 dark:border-[#A8C2AE]/22 bg-[#F6F8F5] dark:bg-[#0D3324] p-4">
      <div className="text-[11px] font-semibold uppercase tracking-wider text-[#62756B] dark:text-[#A8C2AE] mb-3">
        {title}
      </div>
      <div className="flex flex-col md:flex-row md:items-stretch gap-2">
        {steps.map((step, idx) => (
          <React.Fragment key={step.label}>
            <div className="flex-1 rounded-[10px] border border-[#123D2A]/12 dark:border-[#A8C2AE]/20 bg-white dark:bg-[#103828] px-3 py-2.5 min-w-0">
              <div className="text-[10px] font-semibold uppercase tracking-wider text-[#16834A] dark:text-[#8BCB55]">
                {step.label}
              </div>
              <div className="mt-1 text-xs leading-snug font-medium text-[#0B3B2B] dark:text-[#F8F6ED]">
                {step.value}
              </div>
            </div>
            {idx < steps.length - 1 && (
              <ArrowRight className="hidden md:block self-center h-3.5 w-3.5 shrink-0 text-[#62756B] dark:text-[#A8C2AE]" />
            )}
          </React.Fragment>
        ))}
      </div>
    </div>
  );
};

interface PlantChatMsg {
  id: string;
  role: 'user' | 'assistant' | 'error';
  content: string;
  timestamp: string;
  model?: string;
  sessionReused?: boolean;
  durationMs?: number;
}

export const ResearchSearchLinks: React.FC<{
  subject: string;
  scientificName?: string;
  topicChips?: string[];
  language?: string;
}> = ({ subject, scientificName, topicChips, language = 'en' }) => {
  const baseTerm = scientificName ? `${subject} ${scientificName}` : subject;
  const slug = (scientificName || subject).toLowerCase().replace(/[^a-z0-9]+/g, '_');
  const historyKey = `aushiq_plant_chat_v1::${slug}`;
  const sessionKey = `aushiq_plant_session_v1::${slug}`;

  const [activeTab, setActiveTab] = useState<'plant' | 'aushiq'>('plant');
  const [aushiqHistory, setAushiqHistory] = useState<
    { id: string; role: string; content: string; timestamp: string }[]
  >(() => {
    try {
      const raw = localStorage.getItem('aushiq_desktop_assistant_v1');
      return raw ? JSON.parse(raw) : [];
    } catch {
      return [];
    }
  });
  const [subQuery, setSubQuery] = useState('');
  const [isSending, setIsSending] = useState(false);
  const [sessionId, setSessionId] = useState<string>(() => {
    try {
      const saved = localStorage.getItem(sessionKey);
      if (saved) return saved;
      const fresh = `plant_${Date.now()}_${Math.random().toString(36).slice(2, 8)}`;
      localStorage.setItem(sessionKey, fresh);
      return fresh;
    } catch {
      return `plant_${Date.now()}`;
    }
  });
  const [messages, setMessages] = useState<PlantChatMsg[]>(() => {
    try {
      const raw = localStorage.getItem(historyKey);
      return raw ? (JSON.parse(raw) as PlantChatMsg[]) : [];
    } catch {
      return [];
    }
  });

  const endRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    try {
      const saved = localStorage.getItem(sessionKey);
      if (saved) {
        setSessionId(saved);
      } else {
        const fresh = `plant_${Date.now()}_${Math.random().toString(36).slice(2, 8)}`;
        localStorage.setItem(sessionKey, fresh);
        setSessionId(fresh);
      }
      const raw = localStorage.getItem(historyKey);
      setMessages(raw ? (JSON.parse(raw) as PlantChatMsg[]) : []);
      const aushiqRaw = localStorage.getItem('aushiq_desktop_assistant_v1');
      setAushiqHistory(aushiqRaw ? JSON.parse(aushiqRaw) : []);
    } catch {
      setMessages([]);
    }
    setSubQuery('');
  }, [historyKey, sessionKey]);

  useEffect(() => {
    try {
      localStorage.setItem(historyKey, JSON.stringify(messages.slice(-40)));
    } catch {
      // ignore storage quota errors
    }
    if (messages.length > 0) {
      endRef.current?.scrollIntoView({ behavior: 'smooth', block: 'nearest' });
    }
  }, [messages, historyKey]);

  const defaultTopics = topicChips || [
    'Phytochemistry',
    'Clinical studies',
    'Classical formulations',
    'Contraindications',
    'Morphology & habitat',
  ];

  const fullQuery = useMemo(
    () => (subQuery.trim() ? `${baseTerm} ${subQuery.trim()}` : `${baseTerm} Ayurveda`),
    [baseTerm, subQuery]
  );

  const enc = encodeURIComponent(fullQuery);

  const externalSources = [
    { label: 'PubMed', url: `https://pubmed.ncbi.nlm.nih.gov/?term=${enc}` },
    { label: 'Europe PMC', url: `https://europepmc.org/search?query=${enc}` },
    { label: 'Google Scholar', url: `https://scholar.google.com/scholar?q=${enc}` },
    {
      label: 'Wikipedia',
      url: `https://en.wikipedia.org/wiki/Special:Search?search=${encodeURIComponent(scientificName || subject)}`,
    },
  ];

  const sendPlantQuestion = async (rawQuestion?: string) => {
    const q = (rawQuestion ?? subQuery).trim();
    if (!q || isSending) return;

    const userMsg: PlantChatMsg = {
      id: `pu-${Date.now()}`,
      role: 'user',
      content: q,
      timestamp: new Date().toLocaleTimeString(undefined, { hour: '2-digit', minute: '2-digit' }),
    };
    setMessages((prev) => [...prev, userMsg]);
    if (!rawQuestion) setSubQuery('');
    setIsSending(true);

    try {
      const res = await ayurvedaApi.askPlantChat({
        plant_name: subject,
        scientific_name: scientificName,
        question: q,
        conversation_id: sessionId,
        language,
      });
      setMessages((prev) => [
        ...prev,
        {
          id: `pa-${Date.now()}`,
          role: 'assistant',
          content: res.reply,
          timestamp: new Date().toLocaleTimeString(undefined, { hour: '2-digit', minute: '2-digit' }),
          model: res.model,
          sessionReused: res.session_reused,
          durationMs: res.duration_ms,
        },
      ]);
    } catch (err) {
      setMessages((prev) => [
        ...prev,
        {
          id: `pe-${Date.now()}`,
          role: 'error',
          content: err instanceof Error ? err.message : 'Unable to reach Plant Research LLM.',
          timestamp: new Date().toLocaleTimeString(undefined, { hour: '2-digit', minute: '2-digit' }),
        },
      ]);
    } finally {
      setIsSending(false);
    }
  };

  const clearPlantChat = () => {
    const oldSession = sessionId;
    const fresh = `plant_${Date.now()}_${Math.random().toString(36).slice(2, 8)}`;
    setSessionId(fresh);
    setMessages([]);
    try {
      localStorage.setItem(sessionKey, fresh);
      localStorage.removeItem(historyKey);
    } catch {
      // ignore storage errors
    }
    void ayurvedaApi.resetPlantChatSession(scientificName || subject, oldSession).catch(() => {});
  };

  return (
    <div
      id="explore-plant-llm-chat"
      className="rounded-[12px] border border-[#123D2A]/14 dark:border-[#A8C2AE]/22 bg-[#FFFFFF] dark:bg-[#103828] p-5 space-y-4"
    >
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h3 className="flex flex-wrap items-center gap-2 font-heading text-base font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
            <BookOpen className="h-4 w-4 text-[#16834A] dark:text-[#8BCB55]" />
            <span>Ask Plant Research LLM — {subject}</span>
            <span className="rounded-full border border-[#16834A]/30 bg-[#E9F4EC] dark:bg-[#16834A]/25 px-2 py-0.5 text-[10px] font-medium text-[#123D2A] dark:text-[#8BCB55]">
              Dedicated LLM · gemini-helium-low
            </span>
          </h3>
          <p className="mt-0.5 text-xs text-[#62756B] dark:text-[#A8C2AE]">
            Separate persistent LLM session and saved chat history dedicated to {subject}.
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <div className="inline-flex rounded-[8px] border border-[#123D2A]/14 dark:border-[#A8C2AE]/22 bg-[#F6F8F5] dark:bg-[#0D3324] p-0.5">
            <button
              type="button"
              onClick={() => setActiveTab('plant')}
              className={`rounded-[6px] px-2.5 py-1 text-[11px] font-semibold transition ${
                activeTab === 'plant'
                  ? 'bg-[#123D2A] text-white'
                  : 'text-[#62756B] dark:text-[#A8C2AE]'
              }`}
            >
              Plant Chat ({messages.length})
            </button>
            <button
              type="button"
              onClick={() => {
                try {
                  const raw = localStorage.getItem('aushiq_desktop_assistant_v1');
                  setAushiqHistory(raw ? JSON.parse(raw) : []);
                } catch {
                  setAushiqHistory([]);
                }
                setActiveTab('aushiq');
              }}
              className={`rounded-[6px] px-2.5 py-1 text-[11px] font-semibold transition ${
                activeTab === 'aushiq'
                  ? 'bg-[#123D2A] text-white'
                  : 'text-[#62756B] dark:text-[#A8C2AE]'
              }`}
            >
              Ask AUSHIQ History ({aushiqHistory.length})
            </button>
          </div>

          {activeTab === 'plant' && messages.length > 0 && (
            <button
              type="button"
              onClick={clearPlantChat}
              className="inline-flex items-center gap-1 rounded-[8px] border border-[#123D2A]/14 dark:border-[#A8C2AE]/22 bg-[#F6F8F5] dark:bg-[#0D3324] px-2.5 py-1.5 text-[11px] font-medium text-[#123D2A] dark:text-[#F8F6ED] hover:border-[#16834A]/50"
            >
              <Trash2 className="h-3 w-3" />
              Clear
            </button>
          )}
        </div>
      </div>

      {/* Inline Ask AUSHIQ Chat History View */}
      {activeTab === 'aushiq' && (
        <div className="max-h-96 overflow-y-auto space-y-2.5 rounded-[10px] border border-[#123D2A]/10 dark:border-[#A8C2AE]/18 bg-[#F6F8F5] dark:bg-[#0D3324] p-3.5">
          {aushiqHistory.length === 0 ? (
            <p className="py-6 text-center text-xs text-[#62756B] dark:text-[#A8C2AE]">
              No Ask AUSHIQ conversation history saved yet.
            </p>
          ) : (
            aushiqHistory.map((msg) => (
              <div
                key={msg.id}
                className={`flex ${msg.role === 'user' ? 'justify-end' : 'justify-start'}`}
              >
                <div
                  className={`max-w-[90%] rounded-[14px] px-3.5 py-2.5 text-xs leading-relaxed space-y-1.5 ${
                    msg.role === 'user'
                      ? 'bg-[#123D2A] text-white'
                      : 'border border-[#123D2A]/12 dark:border-[#A8C2AE]/20 bg-white dark:bg-[#103828] text-[#1E2E26] dark:text-[#F8F6ED]'
                  }`}
                >
                  <p className="whitespace-pre-line">{msg.content}</p>
                  <div className="flex flex-wrap items-center justify-end gap-2 text-[10px] opacity-75">
                    {msg.role === 'user' && (
                      <button
                        type="button"
                        onClick={() => {
                          setActiveTab('plant');
                          void sendPlantQuestion(
                            `Relate ${baseTerm} to this Ask AUSHIQ query: ${msg.content}`
                          );
                        }}
                        className="underline hover:opacity-100"
                      >
                        Ask Plant LLM about this
                      </button>
                    )}
                    <span>{msg.timestamp}</span>
                  </div>
                </div>
              </div>
            ))
          )}
        </div>
      )}

      {/* Inline Chat History Thread */}
      {activeTab === 'plant' && messages.length > 0 && (
        <div className="max-h-96 overflow-y-auto space-y-2.5 rounded-[10px] border border-[#123D2A]/10 dark:border-[#A8C2AE]/18 bg-[#F6F8F5] dark:bg-[#0D3324] p-3.5">
          {messages.map((msg) => (
            <div
              key={msg.id}
              className={`flex ${msg.role === 'user' ? 'justify-end' : 'justify-start'}`}
            >
              <div
                className={`max-w-[90%] rounded-[14px] px-3.5 py-2.5 text-xs leading-relaxed space-y-1.5 ${
                  msg.role === 'user'
                    ? 'bg-[#123D2A] text-white'
                    : msg.role === 'error'
                      ? 'border border-red-300 bg-red-50 text-red-900 dark:border-red-800 dark:bg-red-950/40 dark:text-red-200'
                      : 'border border-[#123D2A]/12 dark:border-[#A8C2AE]/20 bg-white dark:bg-[#103828] text-[#1E2E26] dark:text-[#F8F6ED]'
                }`}
              >
                {msg.role === 'error' && (
                  <div className="flex items-center gap-1 font-semibold">
                    <AlertTriangle className="h-3.5 w-3.5 shrink-0" />
                    <span>Plant LLM Error</span>
                  </div>
                )}

                {msg.role === 'assistant' ? (
                  <FormattedAnswer text={msg.content} />
                ) : (
                  <p className="whitespace-pre-line">{msg.content}</p>
                )}

                <div className="flex flex-wrap items-center justify-end gap-2 text-[10px] opacity-70">
                  {msg.model && (
                    <span>
                      {msg.model} · {msg.sessionReused ? 'Reused session' : 'New session'}
                      {msg.durationMs ? ` · ${(msg.durationMs / 1000).toFixed(1)}s` : ''}
                    </span>
                  )}
                  <span>{msg.timestamp}</span>
                </div>
              </div>
            </div>
          ))}

          {isSending && (
            <div className="flex justify-start">
              <div className="inline-flex items-center gap-2 rounded-[12px] border border-[#123D2A]/12 bg-white dark:bg-[#103828] px-3 py-2 text-xs text-[#123D2A] dark:text-[#F8F6ED]">
                <Loader2 className="h-3.5 w-3.5 animate-spin text-[#16834A]" />
                <span>Consulting Plant Research LLM...</span>
              </div>
            </div>
          )}
          <div ref={endRef} />
        </div>
      )}

      {/* Custom Topic Search / Chat Input */}
      <form
        onSubmit={(e) => {
          e.preventDefault();
          void sendPlantQuestion();
        }}
        className="flex flex-col sm:flex-row gap-2"
      >
        <div className="flex flex-1 items-center gap-2 rounded-[10px] border border-[#123D2A]/16 dark:border-[#A8C2AE]/24 bg-[#F6F8F5] dark:bg-[#0D3324] px-3.5 py-2">
          <Search className="h-3.5 w-3.5 text-[#62756B] dark:text-[#A8C2AE] shrink-0" />
          <input
            type="text"
            value={subQuery}
            onChange={(e) => setSubQuery(e.target.value)}
            placeholder={`Ask anything about ${subject} (e.g., dosage, safety, phytochemistry)...`}
            className="w-full bg-transparent text-xs text-[#0B3B2B] dark:text-[#F8F6ED] placeholder:text-[#62756B] dark:placeholder:text-[#A8C2AE] focus:outline-none"
          />
          {subQuery && (
            <button
              type="button"
              onClick={() => setSubQuery('')}
              aria-label="Clear prompt"
              className="text-[#62756B] hover:text-[#123D2A] dark:text-[#A8C2AE] dark:hover:text-[#F8F6ED]"
            >
              <X className="h-3.5 w-3.5" />
            </button>
          )}
        </div>
        <button
          type="submit"
          disabled={isSending || !subQuery.trim()}
          className="inline-flex items-center justify-center gap-1.5 rounded-[10px] bg-[#123D2A] dark:bg-[#16834A] px-4 py-2 text-xs font-semibold text-white hover:bg-[#0B3B2B] shrink-0 transition disabled:opacity-50"
        >
          {isSending ? <Loader2 className="h-3.5 w-3.5 animate-spin" /> : <MessageSquareText className="h-3.5 w-3.5" />}
          Ask Plant LLM
        </button>
      </form>

      {/* Topic Quick Chips — immediately ask the dedicated Plant LLM */}
      <div className="flex flex-wrap gap-1.5">
        {defaultTopics.map((topic) => (
          <button
            key={topic}
            type="button"
            disabled={isSending}
            onClick={() => void sendPlantQuestion(`Tell me about ${topic} for ${baseTerm}`)}
            className="rounded-[8px] border border-[#123D2A]/14 dark:border-[#A8C2AE]/22 bg-[#F6F8F5] dark:bg-[#0D3324] px-2.5 py-1 text-[11.5px] font-medium text-[#123D2A] dark:text-[#F8F6ED] hover:border-[#16834A]/50 disabled:opacity-50 transition"
          >
            {topic}
          </button>
        ))}
      </div>

      {/* External Research Sources */}
      <div className="pt-2 border-t border-[#123D2A]/10 dark:border-[#A8C2AE]/18 flex flex-wrap items-center gap-2">
        <span className="text-[11px] font-medium text-[#62756B] dark:text-[#A8C2AE] mr-1">
          Open literature search:
        </span>
        {externalSources.map((src) => (
          <a
            key={src.label}
            href={src.url}
            target="_blank"
            rel="noopener noreferrer"
            className="inline-flex items-center gap-1 rounded-[8px] border border-[#123D2A]/14 dark:border-[#A8C2AE]/22 bg-[#F6F8F5] dark:bg-[#0D3324] px-2.5 py-1 text-[11.5px] font-medium text-[#123D2A] dark:text-[#F8F6ED] hover:border-[#16834A]/55"
          >
            <span>{src.label}</span>
            <ExternalLink className="h-3 w-3 text-[#62756B] dark:text-[#A8C2AE]" />
          </a>
        ))}
      </div>
    </div>
  );
};

export type ExplanationShape =
  | 'radial'
  | 'hex'
  | 'diamond'
  | 'rings'
  | 'arch'
  | 'petals'
  | 'vein'
  | 'chain'
  | 'wave'
  | 'drop';

const PLANT_SHAPE_MAP: Record<string, ExplanationShape> = {
  tulsi: 'radial',
  neem: 'hex',
  ashwagandha: 'diamond',
  turmeric: 'rings',
  'aloe-vera': 'arch',
  amla: 'petals',
  brahmi: 'vein',
  giloy: 'chain',
  ginger: 'wave',
  shatavari: 'drop',
};

const ALL_SHAPES: ExplanationShape[] = [
  'radial',
  'hex',
  'diamond',
  'rings',
  'arch',
  'petals',
  'vein',
  'chain',
  'wave',
  'drop',
];

function getShapeForPlant(plantId: string): ExplanationShape {
  if (PLANT_SHAPE_MAP[plantId]) return PLANT_SHAPE_MAP[plantId];
  let hash = 0;
  for (let i = 0; i < plantId.length; i += 1) {
    hash = (hash * 31 + plantId.charCodeAt(i)) >>> 0;
  }
  return ALL_SHAPES[hash % ALL_SHAPES.length];
}

const SHAPE_META: Record<ExplanationShape, { title: string; subtitle: string }> = {
  radial: { title: 'Radial Herb Wheel', subtitle: 'Central specimen radiating to key medicinal actions' },
  hex: { title: 'Hexagonal Botanical Matrix', subtitle: 'Cellular map of pharmacology and bitter qualities' },
  diamond: { title: 'Compass Diamond Quadrant', subtitle: 'Four-point Rasa, Virya, Vipaka, and Dosha orientation' },
  rings: { title: 'Concentric Ring Profile', subtitle: 'From active core outward to classical source citation' },
  arch: { title: 'Layered Botanical Arch', subtitle: 'Nested cooling and soothing arcs across plant attributes' },
  petals: { title: 'Five-Petal Action Diagram', subtitle: 'Five classical facets arranged around the core herb' },
  vein: { title: 'Leaf-Vein Branching Map', subtitle: 'Central midrib connecting properties and traditional uses' },
  chain: { title: 'Linked Pill Pathway', subtitle: 'Connected capsules tracing herb identity to classical use' },
  wave: { title: 'Stepped Energy Wave', subtitle: 'Progressive digestive and warming stages across the plant' },
  drop: { title: 'Nested Drop Profile', subtitle: 'Layered nourishment contours reflecting tissue support' },
};

function shortText(text: string, max = 18): string {
  return text.length > max ? `${text.slice(0, max - 1)}…` : text;
}

export const PlantExplanationDiagram: React.FC<{ plant: AyurvedicPlant }> = ({ plant }) => {
  const shape = getShapeForPlant(plant.id);
  const meta = SHAPE_META[shape];
  const props = plant.medicinalProperties.slice(0, 5);
  const shortName = plant.commonName.split(' (')[0];
  const primaryRef = plant.references[0]?.split('—')[0]?.trim() || 'Classical Text';
  const rasaShort = shortText(plant.rasa.split(',')[0], 18);
  const viryaShort = shortText(plant.virya, 18);
  const vipakaShort = shortText(plant.vipaka, 18);

  return (
    <div className="rounded-[12px] border border-[#123D2A]/14 dark:border-[#A8C2AE]/22 bg-[#FFFFFF] dark:bg-[#103828] p-5 space-y-4 overflow-hidden">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h3 className="font-heading text-base font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
            {meta.title}
          </h3>
          <p className="mt-0.5 text-xs text-[#62756B] dark:text-[#A8C2AE]">{meta.subtitle}</p>
        </div>
        <span className="rounded-[6px] border border-[#123D2A]/12 dark:border-[#A8C2AE]/22 bg-[#F6F8F5] dark:bg-[#0D3324] px-2.5 py-0.5 text-[10.5px] font-medium uppercase tracking-wider text-[#16834A] dark:text-[#8BCB55]">
          {shortName}
        </span>
      </div>

      {/* Distinct SVG / geometric layout per plant */}
      {shape === 'radial' && (
        <div className="flex justify-center">
          <svg viewBox="0 0 420 220" className="w-full max-w-[460px]" role="img" aria-label={`${shortName} radial diagram`}>
            <circle cx="210" cy="110" r="88" fill="none" stroke="rgba(18,61,42,0.14)" strokeDasharray="4 4" />
            <circle cx="210" cy="110" r="56" fill="rgba(22,131,74,0.06)" stroke="rgba(18,61,42,0.2)" />
            {(props.length ? props : ['Adaptogenic', 'Calming', 'Balancing', 'Protective', 'Traditional']).map((item, idx, arr) => {
              const angle = (idx / arr.length) * Math.PI * 2 - Math.PI / 2;
              const rx = 210 + Math.cos(angle) * 124;
              const ry = 110 + Math.sin(angle) * 82;
              return (
                <g key={item}>
                  <line x1="210" y1="110" x2={rx} y2={ry} stroke="#397A5B" strokeOpacity="0.4" strokeWidth="1.4" />
                  <rect x={rx - 52} y={ry - 14} width="104" height="28" rx="14" fill="#F6F8F5" stroke="#16834A" strokeWidth="1.2" />
                  <text x={rx} y={ry + 4} textAnchor="middle" fontSize="10" fontWeight="600" fill="#123D2A">
                    {shortText(item, 15)}
                  </text>
                </g>
              );
            })}
            <circle cx="210" cy="110" r="38" fill="#123D2A" />
            <text x="210" y="106" textAnchor="middle" fontSize="12" fontWeight="700" fill="#FFFFFF">
              {shortText(shortName, 12)}
            </text>
            <text x="210" y="122" textAnchor="middle" fontSize="9" fill="#C9A44C">
              {shortText(plant.family, 14)}
            </text>
          </svg>
        </div>
      )}

      {shape === 'hex' && (
        <div className="grid grid-cols-2 sm:grid-cols-3 gap-3">
          {[
            { label: 'Core Herb', value: shortName, tone: 'bg-[#123D2A] text-white' },
            { label: 'Rasa', value: rasaShort, tone: 'bg-[#F0F6F1] text-[#123D2A] dark:bg-[#0D3324] dark:text-[#F8F6ED]' },
            { label: 'Virya', value: viryaShort, tone: 'bg-[#E6F4EA] text-[#123D2A] dark:bg-[#144732] dark:text-[#F8F6ED]' },
            { label: 'Action 1', value: props[0] || plant.category, tone: 'bg-[#F6F8F5] text-[#123D2A] dark:bg-[#0D3324] dark:text-[#F8F6ED]' },
            { label: 'Action 2', value: props[1] || plant.family, tone: 'bg-[#F6F8F5] text-[#123D2A] dark:bg-[#0D3324] dark:text-[#F8F6ED]' },
            { label: 'Source', value: primaryRef, tone: 'bg-[#FDF7EC] text-[#7C5A1E] dark:bg-[#2F2614] dark:text-[#E7B567]' },
          ].map((cell) => (
            <div
              key={cell.label}
              className={`flex flex-col items-center justify-center text-center px-4 py-6 ${cell.tone}`}
              style={{ clipPath: 'polygon(14% 0%, 86% 0%, 100% 50%, 86% 100%, 14% 100%, 0% 50%)' }}
            >
              <span className="text-[9.5px] font-semibold uppercase tracking-wider opacity-75">
                {cell.label}
              </span>
              <span className="mt-1 text-xs font-semibold leading-tight">
                {shortText(cell.value, 22)}
              </span>
            </div>
          ))}
        </div>
      )}

      {shape === 'diamond' && (
        <div className="flex flex-col items-center py-2">
          <div className="grid grid-cols-2 gap-3 max-w-md w-full">
            {[
              { corner: 'Rasa (Taste)', val: rasaShort, cls: 'rounded-tl-[28px] rounded-br-[6px] rounded-tr-[6px] rounded-bl-[6px]' },
              { corner: 'Virya (Potency)', val: viryaShort, cls: 'rounded-tr-[28px] rounded-bl-[6px] rounded-tl-[6px] rounded-br-[6px]' },
              { corner: 'Vipaka (Effect)', val: vipakaShort, cls: 'rounded-bl-[28px] rounded-tr-[6px] rounded-tl-[6px] rounded-br-[6px]' },
              { corner: 'Key Action', val: props[0] || plant.category, cls: 'rounded-br-[28px] rounded-tl-[6px] rounded-tr-[6px] rounded-bl-[6px]' },
            ].map((q) => (
              <div
                key={q.corner}
                className={`${q.cls} border border-[#123D2A]/18 dark:border-[#A8C2AE]/25 bg-[#F6F8F5] dark:bg-[#0D3324] p-4 text-center`}
              >
                <div className="text-[10px] font-semibold uppercase tracking-wider text-[#16834A] dark:text-[#8BCB55]">
                  {q.corner}
                </div>
                <div className="mt-1 text-xs font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
                  {q.val}
                </div>
              </div>
            ))}
          </div>
          <div className="-mt-3 px-4 py-1.5 rounded-[4px] rotate-0 bg-[#123D2A] text-white text-xs font-semibold border border-[#C9A44C]/50">
            {shortName} · {plant.family}
          </div>
        </div>
      )}

      {shape === 'rings' && (
        <div className="grid grid-cols-1 md:grid-cols-[220px_1fr] gap-5 items-center">
          <svg viewBox="0 0 220 200" className="w-full max-w-[220px] mx-auto" role="img" aria-label={`${shortName} concentric rings`}>
            <circle cx="110" cy="100" r="88" fill="#F6F8F5" stroke="#123D2A" strokeOpacity="0.2" strokeWidth="1.5" />
            <circle cx="110" cy="100" r="66" fill="#E9F4EC" stroke="#16834A" strokeOpacity="0.35" strokeWidth="1.5" />
            <circle cx="110" cy="100" r="44" fill="#CBE7D3" stroke="#16834A" strokeOpacity="0.55" strokeWidth="1.5" />
            <circle cx="110" cy="100" r="24" fill="#123D2A" />
            <text x="110" y="103" textAnchor="middle" fontSize="8.5" fontWeight="700" fill="#FFFFFF">
              {shortText(shortName, 9)}
            </text>
          </svg>
          <div className="space-y-2">
            {[
              { ring: 'Inner Core', val: `${shortName} (${plant.sanskritName})` },
              { ring: 'Ring 2 · Primary Action', val: props.slice(0, 2).join(', ') },
              { ring: 'Ring 3 · Traditional Use', val: plant.traditionalUses[0] },
              { ring: 'Outer Ring · Source', val: primaryRef },
            ].map((r, i) => (
              <div
                key={r.ring}
                className="flex items-start gap-3 rounded-[10px] border border-[#123D2A]/12 dark:border-[#A8C2AE]/20 bg-[#F6F8F5] dark:bg-[#0D3324] px-3.5 py-2.5"
              >
                <span className="mt-0.5 flex h-5 w-5 shrink-0 items-center justify-center rounded-full bg-[#123D2A] text-[10px] font-bold text-white">
                  {i + 1}
                </span>
                <div className="min-w-0">
                  <div className="text-[10px] font-semibold uppercase tracking-wider text-[#16834A] dark:text-[#8BCB55]">
                    {r.ring}
                  </div>
                  <div className="text-xs text-[#0B3B2B] dark:text-[#F8F6ED] leading-snug">{r.val}</div>
                </div>
              </div>
            ))}
          </div>
        </div>
      )}

      {shape === 'arch' && (
        <div className="flex flex-col items-center space-y-3">
          <svg viewBox="0 0 360 165" className="w-full max-w-[380px]" role="img" aria-label={`${shortName} layered arch`}>
            <path d="M25,148 A155,135 0 0,1 335,148" fill="none" stroke="#123D2A" strokeOpacity="0.18" strokeWidth="18" />
            <path d="M62,148 A118,100 0 0,1 298,148" fill="none" stroke="#397A5B" strokeOpacity="0.32" strokeWidth="18" />
            <path d="M98,148 A82,66 0 0,1 262,148" fill="none" stroke="#16834A" strokeOpacity="0.58" strokeWidth="18" />
            <text x="180" y="138" textAnchor="middle" fontSize="13" fontWeight="700" fill="#123D2A">
              {shortName}
            </text>
            <text x="180" y="154" textAnchor="middle" fontSize="9.5" fill="#62756B">
              {plant.virya}
            </text>
          </svg>
          <div className="grid grid-cols-1 sm:grid-cols-3 gap-2.5 w-full">
            <div className="rounded-t-[18px] rounded-b-[6px] border border-[#123D2A]/12 bg-[#F6F8F5] dark:bg-[#0D3324] p-3 text-center">
              <div className="text-[10px] font-semibold uppercase text-[#62756B] dark:text-[#A8C2AE]">Outer · Source</div>
              <div className="mt-0.5 text-xs font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">{shortText(primaryRef, 22)}</div>
            </div>
            <div className="rounded-t-[18px] rounded-b-[6px] border border-[#123D2A]/12 bg-[#E9F4EC] dark:bg-[#144732] p-3 text-center">
              <div className="text-[10px] font-semibold uppercase text-[#16834A] dark:text-[#8BCB55]">Middle · Parts</div>
              <div className="mt-0.5 text-xs font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">{plant.partsUsed.slice(0, 2).join(', ')}</div>
            </div>
            <div className="rounded-t-[18px] rounded-b-[6px] border border-[#123D2A]/12 bg-[#123D2A] p-3 text-center text-white">
              <div className="text-[10px] font-semibold uppercase text-[#C9A44C]">Inner · Action</div>
              <div className="mt-0.5 text-xs font-semibold">{props[0] || plant.category}</div>
            </div>
          </div>
        </div>
      )}

      {shape === 'petals' && (
        <div className="flex justify-center">
          <svg viewBox="0 0 360 220" className="w-full max-w-[380px]" role="img" aria-label={`${shortName} five petal diagram`}>
            {[
              { x: 180, y: 42, label: props[0] || rasaShort },
              { x: 274, y: 92, label: props[1] || viryaShort },
              { x: 242, y: 180, label: props[2] || vipakaShort },
              { x: 118, y: 180, label: plant.partsUsed[0] || 'Fruit' },
              { x: 86, y: 92, label: shortText(primaryRef, 14) },
            ].map((petal) => (
              <g key={`${petal.x}-${petal.y}`}>
                <ellipse
                  cx={(petal.x + 180) / 2}
                  cy={(petal.y + 114) / 2}
                  rx="42"
                  ry="24"
                  fill="#E9F4EC"
                  stroke="#397A5B"
                  strokeWidth="1.2"
                  transform={`rotate(${(Math.atan2(petal.y - 114, petal.x - 180) * 180) / Math.PI} ${(petal.x + 180) / 2} ${(petal.y + 114) / 2})`}
                />
                <text x={petal.x} y={petal.y + 4} textAnchor="middle" fontSize="9.5" fontWeight="600" fill="#123D2A">
                  {shortText(petal.label, 14)}
                </text>
              </g>
            ))}
            <circle cx="180" cy="114" r="30" fill="#123D2A" />
            <text x="180" y="118" textAnchor="middle" fontSize="11" fontWeight="700" fill="#FFFFFF">
              {shortText(shortName, 10)}
            </text>
          </svg>
        </div>
      )}

      {shape === 'vein' && (
        <div className="relative py-2">
          <div className="mx-auto max-w-lg grid grid-cols-[1fr_24px_1fr] gap-y-2.5 items-center">
            {props.slice(0, 4).map((prop, idx) => (
              <React.Fragment key={prop}>
                <div className={`rounded-[10px] border border-[#123D2A]/14 dark:border-[#A8C2AE]/22 bg-[#F6F8F5] dark:bg-[#0D3324] px-3 py-2 text-xs font-medium text-[#0B3B2B] dark:text-[#F8F6ED] ${idx % 2 === 0 ? 'text-right' : 'opacity-40'}`}>
                  {idx % 2 === 0 ? prop : plant.partsUsed[idx % plant.partsUsed.length] || 'Leaf'}
                </div>
                <div className="flex flex-col items-center">
                  <div className="h-3 w-3 rounded-full bg-[#16834A] border-2 border-white" />
                </div>
                <div className={`rounded-[10px] border border-[#123D2A]/14 dark:border-[#A8C2AE]/22 bg-[#E9F4EC] dark:bg-[#144732] px-3 py-2 text-xs font-medium text-[#123D2A] dark:text-[#F8F6ED] ${idx % 2 === 1 ? 'text-left' : ''}`}>
                  {plant.traditionalUses[idx] ? shortText(plant.traditionalUses[idx], 34) : prop}
                </div>
              </React.Fragment>
            ))}
          </div>
        </div>
      )}

      {shape === 'chain' && (
        <div className="flex flex-wrap items-center justify-center gap-2 py-2">
          {[
            { top: 'Herb', main: shortName },
            { top: 'Rasa', main: rasaShort },
            { top: 'Virya', main: viryaShort },
            { top: 'Primary Use', main: shortText(plant.associatedSymptoms[0] || plant.category, 20) },
            { top: 'Reference', main: shortText(primaryRef, 20) },
          ].map((node, idx, arr) => (
            <React.Fragment key={node.top}>
              <div className="rounded-full border border-[#16834A]/40 bg-[#F6F8F5] dark:bg-[#0D3324] px-4 py-2.5 text-center">
                <div className="text-[9.5px] font-semibold uppercase tracking-wider text-[#16834A] dark:text-[#8BCB55]">
                  {node.top}
                </div>
                <div className="text-xs font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
                  {node.main}
                </div>
              </div>
              {idx < arr.length - 1 && (
                <span className="h-0.5 w-4 bg-[#16834A]/45" aria-hidden="true" />
              )}
            </React.Fragment>
          ))}
        </div>
      )}

      {shape === 'wave' && (
        <div className="grid grid-cols-1 sm:grid-cols-4 gap-2 items-end pt-2">
          {[
            { step: 'Stage 1', title: 'Rasa Entry', detail: rasaShort, h: 'sm:pt-3' },
            { step: 'Stage 2', title: 'Thermal Action', detail: viryaShort, h: 'sm:pt-6' },
            { step: 'Stage 3', title: 'Post-Digestive', detail: vipakaShort, h: 'sm:pt-9' },
            { step: 'Stage 4', title: 'Outcome', detail: props[0] || 'Balance', h: 'sm:pt-12' },
          ].map((w, i) => (
            <div
              key={w.step}
              className={`rounded-t-[14px] rounded-b-[4px] border border-[#123D2A]/16 dark:border-[#A8C2AE]/22 p-3.5 ${w.h} ${
                i === 3
                  ? 'bg-[#123D2A] text-white'
                  : 'bg-[#F6F8F5] dark:bg-[#0D3324] text-[#0B3B2B] dark:text-[#F8F6ED]'
              }`}
            >
              <div className={`text-[10px] font-semibold uppercase tracking-wider ${i === 3 ? 'text-[#C9A44C]' : 'text-[#16834A] dark:text-[#8BCB55]'}`}>
                {w.step}
              </div>
              <div className="mt-0.5 text-xs font-semibold">{w.title}</div>
              <div className={`mt-1 text-[11px] ${i === 3 ? 'text-[#E9F4EC]' : 'text-[#62756B] dark:text-[#A8C2AE]'}`}>
                {w.detail}
              </div>
            </div>
          ))}
        </div>
      )}

      {shape === 'drop' && (
        <div className="flex flex-col items-center gap-2 py-2">
          <div className="w-full max-w-xs rounded-[50%_50%_50%_50%/70%_70%_30%_30%] border border-[#123D2A]/15 bg-[#123D2A] px-5 py-3 text-center text-white">
            <div className="text-[10px] uppercase tracking-wider text-[#C9A44C]">Nourishing Core</div>
            <div className="text-sm font-semibold">{shortName}</div>
          </div>
          <div className="w-full max-w-sm rounded-[28px] border border-[#16834A]/30 bg-[#E9F4EC] dark:bg-[#144732] px-5 py-2.5 text-center">
            <div className="text-[10px] font-semibold uppercase tracking-wider text-[#16834A] dark:text-[#8BCB55]">
              Potency &amp; Taste
            </div>
            <div className="text-xs font-medium text-[#0B3B2B] dark:text-[#F8F6ED]">
              {plant.virya} · {rasaShort}
            </div>
          </div>
          <div className="w-full max-w-md rounded-[20px] border border-[#123D2A]/14 bg-[#F6F8F5] dark:bg-[#0D3324] px-5 py-2.5 text-center">
            <div className="text-[10px] font-semibold uppercase tracking-wider text-[#62756B] dark:text-[#A8C2AE]">
              Key Traditional Benefit
            </div>
            <div className="text-xs font-medium text-[#0B3B2B] dark:text-[#F8F6ED]">
              {plant.traditionalUses[0]}
            </div>
          </div>
        </div>
      )}
    </div>
  );
};
