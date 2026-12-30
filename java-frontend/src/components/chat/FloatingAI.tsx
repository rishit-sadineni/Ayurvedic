import React, { useEffect, useRef, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import { AnimatePresence, motion } from 'motion/react';
import {
  AlertTriangle,
  ArrowUpRight,
  BookOpen,
  BrainCircuit,
  Maximize2,
  Minimize2,
  Send,
  X,
} from 'lucide-react';
import { useApp } from '../../context/AppContext';
import type { LiveDiseaseFlowResponse } from '../../data/diseaseRemedyFlow';
import { AYURVEDIC_PLANTS } from '../../data/knowledgeBase';
import { ApiRequestError } from '../../services/apiClient';
import { ayurvedaApi } from '../../services/ayurvedaApi';
import type { ChatMessage } from '../../types/ayurveda';
import { getLocalizedStrings } from '../../utils/i18n';
import {
  getLocationConsent,
  getLocationCookie,
  setLocationCookie,
} from '../../utils/locationCookie';
import { DiseaseFlowCard } from './DiseaseFlowCard';

interface FloatingChatMessage extends ChatMessage {
  diseaseFlow?: LiveDiseaseFlowResponse;
}

const CHAT_SESSION_KEY = 'aushiq_chat_session_id_v1';

const SUGGESTED_QUESTIONS = [
  'Identify a medicinal plant.',
  'Explain the traditional uses of Tulsi.',
  'Compare Neem and Tulsi.',
  'Explore plants associated with a symptom.',
  'Find relevant botanical references.',
];

const AI_MORPH_SPRING = {
  type: 'spring' as const,
  stiffness: 360,
  damping: 26,
  mass: 0.85,
};

function findMatchedReferences(text: string) {
  const lower = text.toLowerCase();
  return AYURVEDIC_PLANTS.filter((p) => {
    const first = p.commonName.split(' (')[0].toLowerCase();
    return lower.includes(first) || lower.includes(p.scientificName.toLowerCase());
  }).slice(0, 3);
}

const AyurAiEmblem: React.FC<{ className?: string }> = ({ className = 'h-7 w-7' }) => (
  <img
    src="/aushiq-symbol-badge.png"
    alt=""
    aria-hidden="true"
    className={`rounded-full object-cover ${className}`}
  />
);

export const FloatingAI: React.FC = () => {
  const navigate = useNavigate();
  const {
    isChatOpen,
    setIsChatOpen,
    backendStatus,
    chatDraftPrompt,
    clearChatDraftPrompt,
    userProfile,
  } = useApp();
  const strings = getLocalizedStrings(userProfile.preferences.language);

  const [isMinimized, setIsMinimized] = useState(false);
  const [input, setInput] = useState('');
  const [isLoading, setIsLoading] = useState(false);
  const [userLocation, setUserLocation] = useState<string>(() => getLocationCookie());
  const [messages, setMessages] = useState<FloatingChatMessage[]>([
    {
      id: 'welcome-1',
      role: 'assistant',
      content:
        'Namaste! I am AUSHIQ. Tell me a disease (e.g., Eczema in Hyderabad) for a 2-line overview, plant photos, preparations, medicine availability, and nearby nurseries.',
      timestamp: formatTime(),
    },
  ]);

  const updateUserLocation = (next: string) => {
    setUserLocation(next);
    if (getLocationConsent() === 'granted') {
      setLocationCookie(next);
    }
  };

  const scrollRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (scrollRef.current) {
      scrollRef.current.scrollTop = scrollRef.current.scrollHeight;
    }
  }, [messages, isLoading, isChatOpen, isMinimized]);

  const sendMessage = async (text: string) => {
    const trimmed = text.trim();
    if (!trimmed || isLoading) return;

    const userMsg: ChatMessage = {
      id: `u-${Date.now()}`,
      role: 'user',
      content: trimmed,
      timestamp: formatTime(),
    };

    const nextHistory = [...messages, userMsg];
    setMessages(nextHistory);
    setInput('');
    setIsLoading(true);

    const effectiveLocation = userLocation.trim() || undefined;

    try {
      const apiLang =
        userProfile.preferences.language === 'Telugu'
          ? 'te'
          : userProfile.preferences.language === 'Hindi'
            ? 'hi'
            : 'en';
      let sessionId = 'floating-default';
      try {
        const saved = localStorage.getItem(CHAT_SESSION_KEY);
        if (saved) {
          sessionId = saved;
        } else {
          sessionId = `aushiq_${Date.now()}_${Math.random().toString(36).slice(2, 8)}`;
          localStorage.setItem(CHAT_SESSION_KEY, sessionId);
        }
      } catch {
        // ignore storage error
      }
      const flow = await ayurvedaApi.askDiseaseFlow({
        query: trimmed,
        location: effectiveLocation,
        language: apiLang,
        conversation_id: sessionId,
      });

      setMessages((prev) => [
        ...prev,
        {
          id: `a-${Date.now()}`,
          role: 'assistant',
          content: flow.twoLineSummary,
          timestamp: formatTime(),
          diseaseFlow: flow,
        },
      ]);
    } catch (err) {
      const endpoint =
        err instanceof ApiRequestError
          ? `${err.method} ${err.endpoint}`
          : 'POST /api/assistant/disease-flow';
      const detail =
        err instanceof Error
          ? err.message
          : 'Unable to reach live LLM backend.';

      setMessages((prev) => [
        ...prev,
        {
          id: `e-${Date.now()}`,
          role: 'error',
          content: detail,
          endpointHint: endpoint,
          timestamp: formatTime(),
        },
      ]);
    } finally {
      setIsLoading(false);
    }
  };

  useEffect(() => {
    if (isChatOpen && chatDraftPrompt) {
      const prompt = chatDraftPrompt;
      clearChatDraftPrompt();
      setIsMinimized(false);
      void sendMessage(prompt);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [isChatOpen, chatDraftPrompt]);

  const latestUserQuery =
    [...messages].reverse().find((m) => m.role === 'user')?.content ||
    input.trim() ||
    'Explain the medicinal properties of Tulsi.';

  const targetWidth = !isChatOpen ? 58 : isMinimized ? 320 : 410;
  const targetHeight = !isChatOpen ? 58 : isMinimized ? 66 : 550;
  const targetRadius = !isChatOpen ? 29 : isMinimized ? 33 : 28;

  return (
    <div className="fixed bottom-20 right-4 md:bottom-6 md:right-6 z-50 flex flex-col items-end">
      <motion.div
        initial={false}
        animate={{
          width: targetWidth,
          height: targetHeight,
          borderRadius: targetRadius,
        }}
        transition={AI_MORPH_SPRING}
        style={{
          maxWidth: 'calc(100vw - 2rem)',
          maxHeight: '80vh',
          transformOrigin: 'bottom right',
        }}
        className={`relative overflow-hidden flex flex-col ${!isChatOpen
          ? 'glass-level-4 cursor-pointer hover:brightness-110'
          : 'glass-level-3'
          }`}
        onClick={() => {
          if (!isChatOpen) {
            setIsChatOpen(true);
            setIsMinimized(false);
          }
        }}
        role={!isChatOpen ? 'button' : undefined}
        tabIndex={!isChatOpen ? 0 : undefined}
        aria-label={!isChatOpen ? 'Open AUSHIQ Assistant' : undefined}
        onKeyDown={(e) => {
          if (!isChatOpen && (e.key === 'Enter' || e.key === ' ')) {
            e.preventDefault();
            setIsChatOpen(true);
            setIsMinimized(false);
          }
        }}
      >
        {!isChatOpen ? (
          <div className="flex h-full w-full items-center justify-center relative group">
            <span className="absolute inset-0 rounded-full bg-[#C2A36C]/30 animate-pulse-ring pointer-events-none" />
            <span
              aria-hidden="true"
              className="pointer-events-none absolute inset-[2px] rounded-full bg-gradient-to-b from-white/22 via-transparent to-transparent"
            />
            <AyurAiEmblem className="relative z-10 h-11 w-11 transition-transform duration-300 group-hover:scale-105" />
          </div>
        ) : (
          <>
            {/* Level 4 Translucent Deep Forest Header */}
            <div className="flex h-[66px] w-full items-center justify-between glass-level-4 px-4 text-white shrink-0">
              <div className="flex items-center gap-3 min-w-0">
                <div className="relative flex h-9 w-9 shrink-0 items-center justify-center rounded-full">
                  <AyurAiEmblem className="h-9 w-9 ring-1 ring-[#C9A44C]/45" />
                  <span
                    className={`absolute -bottom-0.5 -right-0.5 h-2.5 w-2.5 rounded-full border-2 border-[#183D32] ${backendStatus === 'connected' ? 'bg-[#B8F36B]' : 'bg-[#C2A36C]'
                      }`}
                  />
                </div>
                <div className="min-w-0">
                  <h3 className="font-heading text-sm font-semibold truncate">
                    {strings.askAyurvedaAi}
                  </h3>
                  {!isMinimized && (
                    <p className="text-[11px] text-[#E8F5EB]/85 truncate">
                      {strings.aiAssistantSubtitle}
                    </p>
                  )}
                </div>
              </div>

              <div className="flex items-center gap-1 shrink-0">
                <button
                  type="button"
                  onClick={(e) => {
                    e.stopPropagation();
                    setIsChatOpen(false);
                    navigate(`/ai-analysis?query=${encodeURIComponent(latestUserQuery)}`);
                  }}
                  title={strings.fullStudio}
                  className="hidden sm:inline-flex items-center gap-1 rounded-full bg-white/12 px-2.5 py-1 text-[11px] font-medium text-[#C2A36C] hover:bg-white/22"
                >
                  <span>{strings.fullStudio}</span>
                  <ArrowUpRight className="h-3 w-3" />
                </button>
                <button
                  type="button"
                  onClick={(e) => {
                    e.stopPropagation();
                    setIsMinimized((prev) => !prev);
                  }}
                  aria-label={isMinimized ? 'Expand chat' : 'Minimize chat'}
                  className="flex h-8 w-8 items-center justify-center rounded-full text-white/80 transition hover:bg-white/12 hover:text-white"
                >
                  {isMinimized ? (
                    <Maximize2 className="h-4 w-4" />
                  ) : (
                    <Minimize2 className="h-4 w-4" />
                  )}
                </button>
                <button
                  type="button"
                  onClick={(e) => {
                    e.stopPropagation();
                    setIsChatOpen(false);
                    setIsMinimized(false);
                  }}
                  aria-label="Close chat"
                  className="flex h-8 w-8 items-center justify-center rounded-full text-white/80 transition hover:bg-white/12 hover:text-white"
                >
                  <X className="h-4 w-4" />
                </button>
              </div>
            </div>

            <AnimatePresence>
              {!isMinimized && (
                <motion.div
                  initial={{ opacity: 0 }}
                  animate={{ opacity: 1 }}
                  exit={{ opacity: 0 }}
                  transition={{ duration: 0.16, delay: 0.05 }}
                  className="flex flex-1 min-h-0 flex-col w-full"
                >
                  {/* Translucent Message Canvas */}
                  <div
                    ref={scrollRef}
                    className="flex-1 overflow-y-auto bg-[#EAF8F2]/40 p-4 space-y-3"
                  >
                    {messages.map((msg) => {
                      if (msg.role === 'user') {
                        return (
                          <motion.div
                            key={msg.id}
                            initial={{ opacity: 0, y: 8 }}
                            animate={{ opacity: 1, y: 0 }}
                            className="flex flex-col items-end"
                          >
                            <div className="max-w-[84%] rounded-[18px] rounded-br-sm glass-level-4 px-3.5 py-2.5 text-xs leading-relaxed text-white">
                              {msg.content}
                            </div>
                            <span className="mt-1 text-[10px] text-[#77877C]">
                              {msg.timestamp}
                            </span>
                          </motion.div>
                        );
                      }

                      if (msg.role === 'error') {
                        return (
                          <motion.div
                            key={msg.id}
                            initial={{ opacity: 0, y: 8 }}
                            animate={{ opacity: 1, y: 0 }}
                            className="flex flex-col items-start"
                          >
                            <div className="max-w-[94%] rounded-[18px] rounded-bl-sm glass-level-2 border-[#C2A36C]/45 p-3.5 text-xs text-[#26332D]">
                              <div className="flex items-center gap-1.5 font-semibold text-[#183D32]">
                                <AlertTriangle className="h-3.5 w-3.5 text-[#C2A36C] shrink-0" />
                                <span>{strings.aiDisconnectedTitle}</span>
                              </div>
                              <p className="mt-1 leading-relaxed text-[#77877C]">
                                {msg.content}
                              </p>
                              {msg.endpointHint && (
                                <code className="mt-1.5 inline-block rounded-md bg-white/75 px-2 py-0.5 text-[10px] text-[#183D32]">
                                  Expected: {msg.endpointHint}
                                </code>
                              )}
                              <div className="mt-2.5 flex flex-wrap gap-1.5">
                                <button
                                  type="button"
                                  onClick={() => navigate('/knowledge-base')}
                                  className="rounded-full glass-level-4 px-3 py-1 text-[10px] font-medium text-white"
                                >
                                  {strings.exploreKnowledgeBase}
                                </button>
                                <button
                                  type="button"
                                  onClick={() => navigate('/ai-analysis')}
                                  className="rounded-full glass-level-1 px-3 py-1 text-[10px] font-medium text-[#183D32]"
                                >
                                  {strings.fullAiAnalysis}
                                </button>
                              </div>
                            </div>
                            <span className="mt-1 text-[10px] text-[#77877C]">
                              {msg.timestamp}
                            </span>
                          </motion.div>
                        );
                      }

                      const refs = findMatchedReferences(msg.content);

                      return (
                        <motion.div
                          key={msg.id}
                          initial={{ opacity: 0, y: 8 }}
                          animate={{ opacity: 1, y: 0 }}
                          className="flex flex-col items-start"
                        >
                          <div className={`${msg.diseaseFlow ? 'max-w-[98%] w-full' : 'max-w-[88%]'} rounded-[18px] rounded-bl-sm glass-level-2 px-3.5 py-2.5 text-xs leading-relaxed text-[#26332D]`}>
                            {msg.diseaseFlow ? (
                              <DiseaseFlowCard
                                flow={msg.diseaseFlow}
                                userLocation={userLocation}
                                onLocationChange={updateUserLocation}
                                onSearchWithLocation={(loc) =>
                                  void sendMessage(`${msg.diseaseFlow?.diseaseName} in ${loc}`)
                                }
                              />
                            ) : (
                              <>
                                <p>{msg.id === 'welcome-1' ? strings.aiWelcomeMessage : msg.content}</p>
                                {refs.length > 0 && (
                                  <div className="mt-2 border-t border-[#183D32]/10 pt-2 flex flex-wrap items-center gap-1.5">
                                    <span className="inline-flex items-center gap-1 text-[10px] font-semibold text-[#77877C]">
                                      <BookOpen className="h-3 w-3 text-[#397A5B]" />
                                      Sources:
                                    </span>
                                    {refs.map((plant) => (
                                      <button
                                        key={plant.id}
                                        type="button"
                                        onClick={() => navigate(`/knowledge-base?plant=${plant.id}`)}
                                        className="rounded-full bg-white/80 px-2 py-0.5 text-[10px] font-medium text-[#183D32] hover:bg-[#183D32] hover:text-white"
                                      >
                                        {plant.commonName.split(' (')[0]}
                                      </button>
                                    ))}
                                  </div>
                                )}
                              </>
                            )}
                          </div>
                          <span className="mt-1 text-[10px] text-[#77877C]">
                            {msg.timestamp}
                          </span>
                        </motion.div>
                      );
                    })}

                    {isLoading && (
                      <div className="flex items-center gap-2 rounded-2xl glass-level-2 px-3.5 py-2.5 w-fit">
                        <span className="h-1.5 w-1.5 rounded-full bg-[#397A5B] animate-bounce" />
                        <span className="h-1.5 w-1.5 rounded-full bg-[#397A5B] animate-bounce [animation-delay:0.15s]" />
                        <span className="h-1.5 w-1.5 rounded-full bg-[#397A5B] animate-bounce [animation-delay:0.3s]" />
                        <span className="text-[11px] text-[#77877C]">
                          {strings.consultingAi}
                        </span>
                      </div>
                    )}

                    {/* Suggested Prompts */}
                    <div className="pt-2">
                      <div className="mb-1.5 flex items-center gap-1 text-[10px] font-semibold uppercase tracking-wider text-[#77877C]">
                        <BrainCircuit className="h-3 w-3 text-[#C9A44C]" />
                        {strings.suggestedPrompts}
                      </div>
                      <div className="flex flex-wrap gap-1.5">
                        {SUGGESTED_QUESTIONS.map((q) => (
                          <button
                            key={q}
                            type="button"
                            onClick={() => void sendMessage(q)}
                            className="rounded-full glass-level-1 px-2.5 py-1.5 text-left text-[11px] font-medium text-[#183D32] hover:bg-white/80"
                          >
                            {q}
                          </button>
                        ))}
                      </div>
                    </div>
                  </div>

                  {/* Glass Input Footer */}
                  <form
                    onSubmit={(e) => {
                      e.preventDefault();
                      void sendMessage(input);
                    }}
                    className="flex items-center gap-2 border-t border-white/60 bg-white/55 backdrop-blur-md p-3 shrink-0"
                  >
                    <input
                      type="text"
                      value={input}
                      onChange={(e) => setInput(e.target.value)}
                      placeholder={strings.chatPlaceholder}
                      className="flex-1 rounded-full bg-white/80 px-4 py-2.5 text-xs text-[#26332D] placeholder:text-[#77877C] focus:outline-none focus:ring-2 focus:ring-[#397A5B]/35"
                    />
                    <button
                      type="submit"
                      disabled={!input.trim() || isLoading}
                      aria-label="Send message"
                      className="flex h-9 w-9 shrink-0 items-center justify-center rounded-full glass-level-4 text-[#C2A36C] transition hover:brightness-110 disabled:opacity-45"
                    >
                      <Send className="h-4 w-4" />
                    </button>
                  </form>
                </motion.div>
              )}
            </AnimatePresence>
          </>
        )}
      </motion.div>
    </div>
  );
};

function formatTime() {
  const now = new Date();
  return now.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
}
