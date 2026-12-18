import { useEffect, useId, useRef, useState } from 'react';
import { useSearchParams } from 'react-router-dom';
import { motion } from 'motion/react';
import {
  Check,
  Copy,
  ImagePlus,
  Mic,
  MicOff,
  RotateCcw,
  Send,
  X,
} from 'lucide-react';
import { analyzeMultimodal, analyzeSymptoms, fetchPlants } from '../../services/api';
import { useMobileApp } from '../../context/MobileAppContext';
import { APPLE_SPRING, BOUNCE_SPRING } from '../../theme/mobileMotion';
import AiSymbol from '../../components/mobile/AiSymbol';

const SUGGESTED_PROMPTS = [
  'Identify a medicinal plant',
  'Explore the traditional uses of Tulsi',
  'Compare Neem and Ashwagandha',
  'Explore botanical classification',
  'Itchy red rash and dry skin patches',
];

export default function MobileAiPage() {
  const [searchParams] = useSearchParams();
  const { t, prefs, addReport, showToast, triggerHaptic } = useMobileApp();

  const [messages, setMessages] = useState([]);
  const [inputText, setInputText] = useState('');
  const [attachedFile, setAttachedFile] = useState(null);
  const [attachedPreview, setAttachedPreview] = useState('');
  const [loading, setLoading] = useState(false);
  const [listening, setListening] = useState(false);
  const [copiedId, setCopiedId] = useState('');

  const fileInputRef = useRef(null);
  const bottomRef = useRef(null);
  const inputId = useId();
  const lastQueryRef = useRef(null);
  const autoRanRef = useRef(false);

  const speechSupported =
    typeof window !== 'undefined' &&
    Boolean(window.SpeechRecognition || window.webkitSpeechRecognition);

  useEffect(() => {
    bottomRef.current?.scrollIntoView({ behavior: 'smooth' });
  }, [messages, loading]);

  useEffect(() => {
    const q = searchParams.get('q');
    if (q && !autoRanRef.current) {
      autoRanRef.current = true;
      sendQuery(q, null);
    }
  }, [searchParams]);

  const handleAttach = (file) => {
    if (!file) return;
    if (attachedPreview) URL.revokeObjectURL(attachedPreview);
    setAttachedFile(file);
    setAttachedPreview(URL.createObjectURL(file));
  };

  const clearAttachment = () => {
    if (attachedPreview) URL.revokeObjectURL(attachedPreview);
    setAttachedFile(null);
    setAttachedPreview('');
  };

  const toggleVoice = () => {
    if (!speechSupported) return;
    const SpeechRec = window.SpeechRecognition || window.webkitSpeechRecognition;
    const rec = new SpeechRec();
    rec.lang = prefs.language === 'te' ? 'te-IN' : prefs.language === 'hi' ? 'hi-IN' : 'en-US';
    rec.interimResults = false;
    setListening(true);
    rec.onresult = (evt) => {
      const spoken = evt.results?.[0]?.[0]?.transcript || '';
      setInputText((prev) => (prev ? `${prev} ${spoken}` : spoken));
    };
    rec.onerror = () => setListening(false);
    rec.onend = () => setListening(false);
    rec.start();
  };

  const sendQuery = async (overrideText = null, overrideFile = null) => {
    const queryText = (overrideText !== null ? overrideText : inputText).trim();
    const fileToSend = overrideFile !== null ? overrideFile : attachedFile;
    if ((!queryText && !fileToSend) || loading) return;

    triggerHaptic(10);
    lastQueryRef.current = { text: queryText, file: fileToSend };

    const userMsg = {
      id: `u-${Date.now()}`,
      role: 'user',
      text: queryText || 'Uploaded medicinal leaf photo for AI analysis.',
      imageUrl: overrideFile ? '' : attachedPreview,
    };

    if (overrideText === null) setInputText('');
    if (!overrideFile) clearAttachment();

    setMessages((prev) => [...prev, userMsg]);
    setLoading(true);

    try {
      let apiRes = null;
      let kbPlants = [];

      if (fileToSend) {
        apiRes = await analyzeMultimodal({
          leafImage: fileToSend,
          symptomText: queryText,
          language: prefs.language === 'te' ? 'te' : 'auto',
        });
      } else {
        const lower = queryText.toLowerCase();
        const words = lower.split(/\s+/).filter((w) => w.length >= 4);
        const [symRes, plantsRes] = await Promise.all([
          analyzeSymptoms({
            symptomText: queryText,
            language: prefs.language === 'te' ? 'te' : 'auto',
          }),
          fetchPlants().catch(() => ({ plants: [] })),
        ]);
        apiRes = symRes;
        kbPlants = (plantsRes.plants || []).filter(
          (p) =>
            lower.includes(p.commonName.toLowerCase().split(' ')[0]) ||
            words.some((w) => p.scientificName.toLowerCase().includes(w))
        );
      }

      addReport(apiRes);

      const symPreds = apiRes?.symptomIdentification?.symptomAnalysis?.predictions || [];
      const plantPreds = apiRes?.plantIdentification?.topPredictions || [];
      const sources = apiRes?.explainableAi?.evidenceSources || [];

      const lines = [];
      if (plantPreds.length > 0) {
        lines.push(
          `Top Plant Match: ${plantPreds[0].common_name} (${plantPreds[0].scientific_name}) — ${Math.round(
            (plantPreds[0].confidence || 0) * 100
          )}% confidence (${plantPreds[0].is_mock ? 'mock model output' : 'trained model'}).`
        );
      }
      if (kbPlants.length > 0) {
        kbPlants.slice(0, 3).forEach((p) => {
          lines.push(
            `Knowledge Base (${p.plantId}): ${p.commonName} (${p.scientificName}, Family ${p.botanicalFamily}). Leaf traits: ${p.leafTraits?.shape || 'N/A'}, ${p.leafTraits?.margin || 'N/A'}. Verification: ${p.verificationStatus}.`
          );
        });
      }
      if (symPreds.length > 0) {
        lines.push(
          `Symptom Classification: ${symPreds
            .map(
              (s) =>
                `${s.condition_label} (${Math.round((s.confidence || 0) * 100)}%, Urgency ${s.default_urgency_level}/5)`
            )
            .join(' • ')}.`
        );
      }
      if (apiRes?.symptomPlantMapping?.notice) {
        lines.push(apiRes.symptomPlantMapping.notice);
      }

      setMessages((prev) => [
        ...prev,
        {
          id: `b-${Date.now()}`,
          role: 'assistant',
          summary: lines.join('\n\n'),
          sources,
        },
      ]);
    } catch (err) {
      setMessages((prev) => [
        ...prev,
        {
          id: `e-${Date.now()}`,
          role: 'assistant',
          isError: true,
          summary:
            err.response?.data?.error ||
            err.message ||
            'Unable to reach the AyurVeda AI backend right now.',
        },
      ]);
    } finally {
      setLoading(false);
    }
  };

  const handleCopy = async (msg) => {
    try {
      await navigator.clipboard.writeText(msg.summary || '');
      setCopiedId(msg.id);
      showToast(t.ai.copied);
      setTimeout(() => setCopiedId(''), 1800);
    } catch {
      // ignore
    }
  };

  return (
    <div className="flex min-h-[calc(100dvh-11.5rem)] flex-col justify-between gap-4">
      {/* Chat Thread */}
      <div className="space-y-4">
        {messages.length === 0 ? (
          <motion.section
            initial={{ opacity: 0, y: 12 }}
            animate={{ opacity: 1, y: 0 }}
            transition={APPLE_SPRING}
            className="glass-level-4 rounded-[2rem] p-6"
          >
            <div className="glass-level-1 inline-flex items-center gap-2 rounded-full px-3 py-1 text-xs font-bold text-[#B5F43B]">
              <AiSymbol className="h-4 w-4 animate-pulse" />
              AyurVeda AI Assistant
            </div>
            <h1 className="mt-4 font-editorial text-3xl font-bold text-[#F5F2DF]">
              {t.ai.welcomeTitle}
            </h1>
            <p className="mt-1.5 text-sm text-[#DCE9C5]">
              How can I help you discover the world of medicinal plants?
            </p>

            <div className="mt-5 flex flex-wrap gap-2">
              {SUGGESTED_PROMPTS.map((prompt) => (
                <motion.button
                  key={prompt}
                  type="button"
                  whileTap={{ scale: 0.95 }}
                  transition={BOUNCE_SPRING}
                  onClick={() => sendQuery(prompt, null)}
                  className="glass-level-1 min-h-[42px] rounded-full px-3.5 py-1.5 text-left text-xs font-semibold text-[#F5F2DF] hover:bg-white/15"
                >
                  {prompt}
                </motion.button>
              ))}
            </div>
          </motion.section>
        ) : (
          <div className="space-y-3">
            {messages.map((msg) =>
              msg.role === 'user' ? (
                <motion.div
                  key={msg.id}
                  initial={{ opacity: 0, y: 8 }}
                  animate={{ opacity: 1, y: 0 }}
                  transition={APPLE_SPRING}
                  className="ml-auto max-w-[84%] rounded-[1.5rem] rounded-br-sm bg-gradient-to-br from-[#B5F43B] to-[#56DE4B] px-4 py-3 text-sm font-semibold text-[#0E1F15] shadow-[0_6px_18px_rgba(181,244,59,0.35)]"
                >
                  {msg.imageUrl && (
                    <img
                      src={msg.imageUrl}
                      alt="Attached query"
                      className="mb-2 h-36 w-full rounded-2xl object-cover"
                    />
                  )}
                  <p className="whitespace-pre-wrap">{msg.text}</p>
                </motion.div>
              ) : (
                <motion.article
                  key={msg.id}
                  initial={{ opacity: 0, y: 8 }}
                  animate={{ opacity: 1, y: 0 }}
                  transition={APPLE_SPRING}
                  className={`mr-auto max-w-[92%] space-y-2.5 rounded-[1.5rem] rounded-bl-sm p-4 text-sm ${
                    msg.isError
                      ? 'border border-red-400/40 bg-red-950/75 text-red-100'
                      : 'glass-level-4 text-botanical-ivory'
                  }`}
                >
                  <p className="whitespace-pre-wrap leading-relaxed">{msg.summary}</p>

                  {msg.sources?.length > 0 && (
                    <div className="rounded-2xl bg-black/25 p-3 text-xs text-[#DCE9C5]">
                      <p className="font-bold text-[#F5C94E]">{t.ai.sources}</p>
                      <ul className="mt-1 space-y-1">
                        {msg.sources.map((src, idx) => (
                          <li key={idx}>• {src.title} ({src.status})</li>
                        ))}
                      </ul>
                    </div>
                  )}

                  {!msg.isError && (
                    <div className="flex flex-wrap gap-2 pt-1">
                      <button
                        type="button"
                        onClick={() => handleCopy(msg)}
                        className="glass-level-1 inline-flex min-h-[38px] items-center gap-1.5 rounded-full px-3.5 text-xs font-semibold text-[#F5F2DF] hover:bg-white/15"
                      >
                        {copiedId === msg.id ? <Check className="h-3.5 w-3.5 text-[#B5F43B]" /> : <Copy className="h-3.5 w-3.5" />}
                        {copiedId === msg.id ? t.ai.copied : t.ai.copy}
                      </button>
                      {lastQueryRef.current && (
                        <button
                          type="button"
                          onClick={() =>
                            sendQuery(lastQueryRef.current.text, lastQueryRef.current.file)
                          }
                          className="glass-level-1 inline-flex min-h-[38px] items-center gap-1.5 rounded-full px-3.5 text-xs font-semibold text-[#F5F2DF] hover:bg-white/15"
                        >
                          <RotateCcw className="h-3.5 w-3.5" aria-hidden="true" />
                          {t.ai.regenerate}
                        </button>
                      )}
                    </div>
                  )}
                </motion.article>
              )
            )}

            {loading && (
              <div className="glass-level-4 mr-auto inline-flex items-center gap-2 rounded-full px-4 py-2.5 text-xs font-semibold text-[#B5F43B]">
                <Sparkles className="h-4 w-4 animate-spin" aria-hidden="true" />
                Coordinating 6 AyurVeda AI agents...
              </div>
            )}
            <div ref={bottomRef} />
          </div>
        )}
      </div>

      {/* IME-Safe Dark Glass Chat Composer */}
      <div className="sticky bottom-[5.5rem] z-20 space-y-2">
        {attachedPreview && (
          <div className="glass-level-3 flex items-center justify-between gap-2 rounded-2xl px-3 py-2">
            <div className="flex items-center gap-2.5">
              <img src={attachedPreview} alt="Attached leaf" className="h-10 w-10 rounded-xl object-cover" />
              <span className="text-xs font-medium text-botanical-ivory">Photo attached</span>
            </div>
              <button
                type="button"
                onClick={clearAttachment}
                aria-label="Remove attachment"
                className="inline-flex h-8 w-8 items-center justify-center rounded-full bg-white/15 text-[#F5F2DF]"
              >
              <X className="h-4 w-4" />
            </button>
          </div>
        )}

        <form
          onSubmit={(e) => {
            e.preventDefault();
            sendQuery();
          }}
          className="glass-level-3 flex items-end gap-2 rounded-full p-2"
        >
          <button
            type="button"
            onClick={() => fileInputRef.current?.click()}
            aria-label="Attach plant image"
            className="glass-level-1 inline-flex h-11 w-11 shrink-0 items-center justify-center rounded-full text-[#B5F43B] hover:bg-white/15"
          >
            <ImagePlus className="h-5 w-5" aria-hidden="true" />
          </button>
          <input
            ref={fileInputRef}
            type="file"
            accept="image/*"
            className="visually-hidden"
            onChange={(e) => {
              const f = e.target.files?.[0];
              e.target.value = '';
              if (f) handleAttach(f);
            }}
          />

          {speechSupported && (
            <button
              type="button"
              onClick={toggleVoice}
              aria-label="Voice input"
              className={`inline-flex h-11 w-11 shrink-0 items-center justify-center rounded-full ${
                listening
                  ? 'bg-botanical-lime text-botanical-bg shadow-emerald-glow'
                  : 'glass-level-1 text-botanical-sage'
              }`}
            >
              {listening ? <MicOff className="h-5 w-5" /> : <Mic className="h-5 w-5" />}
            </button>
          )}

          <label htmlFor={inputId} className="visually-hidden">
            {t.ai.placeholder}
          </label>
          <textarea
            id={inputId}
            rows={1}
            value={inputText}
            onChange={(e) => setInputText(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === 'Enter' && !e.shiftKey) {
                if (e.isComposing || e.keyCode === 229) return;
                e.preventDefault();
                sendQuery();
              }
            }}
            placeholder={listening ? t.ai.voiceListening : 'Ask about plants or symptoms...'}
            className="min-h-[44px] max-h-24 flex-1 resize-none overflow-hidden bg-transparent px-2 py-2.5 text-sm leading-tight text-[#F5F2DF] placeholder:text-[#B6C9AC] focus:outline-none"
          />

          <motion.button
            type="submit"
            whileTap={{ scale: 0.9 }}
            transition={BOUNCE_SPRING}
            disabled={loading || (!inputText.trim() && !attachedFile)}
            aria-label={t.ai.send}
            className="inline-flex h-11 w-11 shrink-0 items-center justify-center rounded-full bg-gradient-to-br from-[#B5F43B] to-[#56DE4B] text-[#0E1F15] shadow-[0_4px_14px_rgba(181,244,59,0.45)] disabled:opacity-45"
          >
            <Send className="h-4 w-4" aria-hidden="true" />
          </motion.button>
        </form>
      </div>
    </div>
  );
}
