import React, { useEffect, useRef, useState } from 'react';
import { useSearchParams } from 'react-router-dom';
import {
  AlertTriangle,
  BookOpen,
  ImagePlus,
  Loader2,
  MessageSquareText,
  Send,
  Trash2,
  X,
} from 'lucide-react';
import { FormattedAnswer } from '../components/common/FormattedAnswer';
import { useApp } from '../context/AppContext';
import { ApiRequestError } from '../services/apiClient';
import { ayurvedaApi } from '../services/ayurvedaApi';

interface AssistantMsg {
  id: string;
  role: 'user' | 'assistant' | 'error';
  content: string;
  timestamp: string;
  imagePreviewUrl?: string;
  sources?: { title: string; url?: string | null; source?: string | null }[];
  agentTrace?: string[];
}

const STARTER_PROMPTS = [
  'What are the traditional Ayurvedic properties and precautions of Tulsi?',
  'Compare Neem and Turmeric for skin wellness support in Ayurveda.',
  'Which classical plants are referenced for seasonal cough and throat comfort?',
  'How are Kwatha (decoction), Phanta (infusion), and Lepa (paste) prepared?',
];

const CHAT_HISTORY_KEY = 'aushiq_desktop_assistant_v1';

export const AiAssistantPage: React.FC = () => {
  const [searchParams, setSearchParams] = useSearchParams();
  const { userProfile } = useApp();

  const [messages, setMessages] = useState<AssistantMsg[]>(() => {
    try {
      const raw = localStorage.getItem(CHAT_HISTORY_KEY);
      return raw ? (JSON.parse(raw) as AssistantMsg[]) : [];
    } catch {
      return [];
    }
  });
  const [input, setInput] = useState('');
  const [attachedFile, setAttachedFile] = useState<File | null>(null);
  const [attachedPreview, setAttachedPreview] = useState<string | null>(null);
  const [imageMode, setImageMode] = useState<'plant' | 'skin'>('plant');
  const [isSending, setIsSending] = useState(false);

  const fileInputRef = useRef<HTMLInputElement>(null);
  const scrollEndRef = useRef<HTMLDivElement>(null);

  useEffect(() => {
    try {
      // Omit ephemeral blob URLs when storing history
      const persistable = messages.slice(-24).map(({ imagePreviewUrl: _omit, ...rest }) => rest);
      localStorage.setItem(CHAT_HISTORY_KEY, JSON.stringify(persistable));
    } catch {
      // ignore quota error
    }
    scrollEndRef.current?.scrollIntoView({ behavior: 'smooth' });
  }, [messages, isSending]);

  useEffect(() => {
    const promptParam = searchParams.get('prompt');
    if (promptParam) {
      setInput(promptParam);
      setSearchParams({}, { replace: true });
    }
  }, [searchParams, setSearchParams]);

  const handleAttach = (file: File | undefined) => {
    if (!file || !file.type.startsWith('image/')) return;
    if (attachedPreview) URL.revokeObjectURL(attachedPreview);
    setAttachedFile(file);
    setAttachedPreview(URL.createObjectURL(file));
  };

  const clearAttachment = () => {
    if (attachedPreview) URL.revokeObjectURL(attachedPreview);
    setAttachedFile(null);
    setAttachedPreview(null);
    if (fileInputRef.current) fileInputRef.current.value = '';
  };

  const handleSend = async (customText?: string) => {
    const text = (customText ?? input).trim();
    if ((!text && !attachedFile) || isSending) return;

    const currentFile = attachedFile;
    const previewSnapshot = attachedPreview;
    const userMsg: AssistantMsg = {
      id: `u-${Date.now()}`,
      role: 'user',
      content: text || (currentFile ? `Analyze attached ${imageMode} image.` : ''),
      timestamp: new Date().toLocaleTimeString(undefined, { hour: '2-digit', minute: '2-digit' }),
      imagePreviewUrl: previewSnapshot || undefined,
    };

    const nextHistory = [...messages, userMsg];
    setMessages(nextHistory);
    if (!customText) setInput('');
    setAttachedFile(null);
    setAttachedPreview(null);
    if (fileInputRef.current) fileInputRef.current.value = '';
    setIsSending(true);

    try {
      const apiLang =
        userProfile.preferences.language === 'Telugu'
          ? 'te'
          : userProfile.preferences.language === 'Hindi'
            ? 'hi'
            : 'en';

      const res = await ayurvedaApi.sendAssistantMessage({
        message: text,
        imageFile: currentFile,
        imageMode,
        language: apiLang,
        history: nextHistory
          .filter((m) => m.role === 'user' || m.role === 'assistant')
          .slice(-8)
          .map((m) => ({
            role: m.role as 'user' | 'assistant',
            content: m.content,
          })),
      });

      setMessages((prev) => [
        ...prev,
        {
          id: `a-${Date.now()}`,
          role: 'assistant',
          content: res.reply,
          timestamp: new Date().toLocaleTimeString(undefined, { hour: '2-digit', minute: '2-digit' }),
          sources: res.sources,
          agentTrace: res.agentTrace,
        },
      ]);
    } catch (err) {
      const msg =
        err instanceof ApiRequestError
          ? `${err.method} ${err.endpoint}: ${err.message}`
          : err instanceof Error
            ? err.message
            : 'Could not reach the reference service.';
      setMessages((prev) => [
        ...prev,
        {
          id: `err-${Date.now()}`,
          role: 'error',
          content: msg,
          timestamp: new Date().toLocaleTimeString(undefined, { hour: '2-digit', minute: '2-digit' }),
        },
      ]);
    } finally {
      setIsSending(false);
    }
  };

  return (
    <div className="space-y-5 animate-fade-slide">
      <div className="flex flex-wrap items-end justify-between gap-3">
        <div>
          <span className="inline-flex items-center gap-1.5 rounded-[8px] border border-[#123D2A]/14 dark:border-[#A8C2AE]/24 bg-[#F6F8F5] dark:bg-[#0D3324] px-3 py-1 text-[11px] font-medium text-[#123D2A] dark:text-[#8BCB55]">
            <BookOpen className="h-3.5 w-3.5" />
            Classical Ayurvedic Reference Desk
          </span>
          <h1 className="mt-2 font-heading text-3xl sm:text-4xl font-light tracking-tight text-[#0B3B2B] dark:text-[#F8F6ED]">
            Ask AUSHIQ
          </h1>
          <p className="mt-1 text-sm text-[#62756B] dark:text-[#A8C2AE]">
            Ask about medicinal plants, symptoms, skin observations, or classical preparations.
          </p>
        </div>

        {messages.length > 0 && (
          <button
            type="button"
            onClick={() => {
              setMessages([]);
              localStorage.removeItem(CHAT_HISTORY_KEY);
            }}
            className="inline-flex items-center gap-1.5 rounded-full glass-level-1 px-3.5 py-2 text-xs font-medium text-[#123D2A] dark:text-[#F8F6ED]"
          >
            <Trash2 className="h-3.5 w-3.5" />
            Clear Conversation
          </button>
        )}
      </div>

      <div className="ayur-card flex flex-col h-[calc(100vh-250px)] min-h-[480px] overflow-hidden">
        {/* Conversation Area */}
        <div className="flex-1 overflow-y-auto p-5 sm:p-6 space-y-4">
          {messages.length === 0 ? (
            <div className="h-full flex flex-col items-center justify-center text-center space-y-5 py-6">
              <div className="flex h-12 w-12 items-center justify-center rounded-[12px] border border-[#123D2A]/15 bg-[#F6F8F5] dark:bg-[#0D3324] text-[#123D2A] dark:text-[#8BCB55]">
                <MessageSquareText className="h-6 w-6" />
              </div>
              <div className="max-w-lg space-y-1.5">
                <h2 className="font-heading text-xl font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
                  Start a Conversation
                </h2>
                <p className="text-xs text-[#62756B] dark:text-[#A8C2AE]">
                  Search botanical monographs, compare herbs, or attach a plant or skin photo for
                  structured reference notes.
                </p>
              </div>
              <div className="grid grid-cols-1 sm:grid-cols-2 gap-2.5 max-w-2xl w-full">
                {STARTER_PROMPTS.map((q) => (
                  <button
                    key={q}
                    type="button"
                    onClick={() => void handleSend(q)}
                    className="rounded-2xl glass-level-1 p-3.5 text-left text-xs font-medium text-[#123D2A] dark:text-[#F8F6ED] hover:border-[#16834A]/45"
                  >
                    {q}
                  </button>
                ))}
              </div>
            </div>
          ) : (
            messages.map((msg) => (
              <div
                key={msg.id}
                className={`flex ${msg.role === 'user' ? 'justify-end' : 'justify-start'}`}
              >
                <div
                  className={`max-w-[82%] rounded-[22px] px-4 py-3 text-xs leading-relaxed space-y-2 ${
                    msg.role === 'user'
                      ? 'bg-[#123D2A] text-white'
                      : msg.role === 'error'
                        ? 'border border-red-300 bg-red-50 text-red-900 dark:border-red-800 dark:bg-red-950/50 dark:text-red-200'
                        : 'glass-level-1 text-[#1E2E26] dark:text-[#F8F6ED]'
                  }`}
                >
                  {msg.imagePreviewUrl && (
                    <img
                      src={msg.imagePreviewUrl}
                      alt="Attached preview"
                      className="max-h-40 rounded-xl object-cover"
                    />
                  )}

                  {msg.role === 'error' && (
                    <div className="flex items-center gap-1.5 font-semibold">
                      <AlertTriangle className="h-3.5 w-3.5 shrink-0" />
                      <span>Backend Request Error</span>
                    </div>
                  )}

                  {msg.role === 'assistant' ? (
                    <FormattedAnswer text={msg.content} />
                  ) : (
                    <p className="whitespace-pre-line">{msg.content}</p>
                  )}

                  {msg.agentTrace && msg.agentTrace.length > 0 && (
                    <div className="text-[10.5px] text-[#16834A] dark:text-[#8BCB55]">
                      Pipeline: {msg.agentTrace.join(' → ')}
                    </div>
                  )}

                  {msg.sources && msg.sources.length > 0 && (
                    <div className="pt-1.5 border-t border-[#123D2A]/10 dark:border-[#C9A44C]/20 flex flex-wrap gap-1.5">
                      {msg.sources.slice(0, 4).map((s, idx) => (
                        <span
                          key={`${s.title}-${idx}`}
                          className="rounded-full bg-[#E9F4EC] dark:bg-[#08291D]/80 px-2.5 py-0.5 text-[10.5px] text-[#123D2A] dark:text-[#A8C2AE]"
                        >
                          {s.title}
                        </span>
                      ))}
                    </div>
                  )}

                  <div className="text-[10px] opacity-65 text-right">{msg.timestamp}</div>
                </div>
              </div>
            ))
          )}

          {isSending && (
            <div className="flex justify-start">
              <div className="inline-flex items-center gap-2 rounded-2xl glass-level-1 px-4 py-2.5 text-xs text-[#123D2A] dark:text-[#F8F6ED]">
                <Loader2 className="h-4 w-4 animate-spin text-[#16834A]" />
                <span>Looking up reference notes...</span>
              </div>
            </div>
          )}

          <div ref={scrollEndRef} />
        </div>

        {/* Attachment Preview + Composer */}
        <div className="border-t border-[#123D2A]/10 dark:border-[#C9A44C]/20 p-4 space-y-2.5">
          {attachedPreview && (
            <div className="flex items-center justify-between gap-3 rounded-2xl glass-level-1 px-3 py-2">
              <div className="flex items-center gap-3">
                <img
                  src={attachedPreview}
                  alt="Attachment"
                  className="h-11 w-11 rounded-xl object-cover"
                />
                <div className="space-y-1">
                  <div className="text-xs font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
                    {attachedFile?.name}
                  </div>
                  <div className="flex items-center gap-1.5 text-[11px]">
                    <span className="text-[#62756B] dark:text-[#A8C2AE]">Route as:</span>
                    {(['plant', 'skin'] as const).map((m) => (
                      <button
                        key={m}
                        type="button"
                        onClick={() => setImageMode(m)}
                        className={`rounded-full px-2.5 py-0.5 font-medium ${
                          imageMode === m
                            ? 'bg-[#16834A] text-white'
                            : 'bg-white/70 dark:bg-[#08291D]/70 text-[#123D2A] dark:text-[#F8F6ED]'
                        }`}
                      >
                        {m === 'plant' ? 'Plant Leaf/Flower' : 'Skin Image'}
                      </button>
                    ))}
                  </div>
                </div>
              </div>
              <button
                type="button"
                onClick={clearAttachment}
                aria-label="Remove attachment"
                className="flex h-7 w-7 items-center justify-center rounded-full glass-level-1 text-[#123D2A] dark:text-[#F8F6ED]"
              >
                <X className="h-3.5 w-3.5" />
              </button>
            </div>
          )}

          <input
            ref={fileInputRef}
            type="file"
            accept="image/*"
            onChange={(e) => handleAttach(e.target.files?.[0])}
            className="hidden"
          />

          <form
            onSubmit={(e) => {
              e.preventDefault();
              void handleSend();
            }}
            className="flex items-center gap-2"
          >
            <button
              type="button"
              onClick={() => fileInputRef.current?.click()}
              aria-label="Attach plant or skin image"
              title="Attach image for multimodal AI analysis"
              className="flex h-11 w-11 shrink-0 items-center justify-center rounded-2xl glass-level-1 text-[#16834A] dark:text-[#8BCB55] hover:border-[#16834A]/50"
            >
              <ImagePlus className="h-4 w-4" />
            </button>

            <input
              type="text"
              value={input}
              onChange={(e) => setInput(e.target.value)}
              placeholder="Ask about herbs, symptoms, skin observations, or preparations..."
              className="flex-1 rounded-[10px] glass-level-1 px-4 py-3 text-xs text-[#123D2A] dark:text-[#F8F6ED] placeholder:text-[#62756B] dark:placeholder:text-[#A8C2AE]"
            />

            <button
              type="submit"
              disabled={isSending || (!input.trim() && !attachedFile)}
              className="inline-flex h-11 items-center gap-2 rounded-[10px] bg-[#16834A] px-5 text-xs font-semibold text-white hover:bg-[#123D2A] disabled:opacity-50"
            >
              <Send className="h-4 w-4" />
              <span className="hidden sm:inline">Send</span>
            </button>
          </form>

          <p className="text-center text-[11px] text-[#62756B] dark:text-[#A8C2AE]">
            Ayurvedic reference database · Educational use only, not a medical diagnosis
          </p>
        </div>
      </div>
    </div>
  );
};
