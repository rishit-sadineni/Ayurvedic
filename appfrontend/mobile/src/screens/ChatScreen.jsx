import React, { useEffect, useRef, useState } from 'react';
import {
  ActivityIndicator,
  FlatList,
  Image,
  KeyboardAvoidingView,
  Platform,
  Pressable,
  Share,
  StyleSheet,
  Text,
  TextInput,
  View,
} from 'react-native';
import { SafeAreaView } from 'react-native-safe-area-context';
import AsyncStorage from '@react-native-async-storage/async-storage';
import * as ImagePicker from 'expo-image-picker';
import { Ionicons } from '@expo/vector-icons';
import { COLORS } from '../theme/colors';
import { useSettings, useTheme } from '../context/SettingsContext';
import {
  analyzeChatQuery,
  fetchPlants,
  parseAnalysisResponse,
  resetChatSession,
  validateImageAsset,
} from '../services/api';

const AI_SYMBOL_ICON = require('../../assets/ai-symbol.png');
import BotanicalCanvas from '../components/BotanicalCanvas';
import { GlassHeader, LiquidGlass } from '../components/LiquidGlass';
import SafetyNoticeCard from '../components/SafetyNoticeCard';

const CHAT_STORAGE_KEY = 'aurvedha_mobile_chat_v2';

const QUICK_PROMPTS = [
  'Explore the traditional uses of Tulsi',
  'Itchy red rash and dry skin patches',
  'Dry cough, runny nose and throat pain',
  'Compare Neem and Ashwagandha',
  'నా చేతిపై చర్మం దురద మరియు దద్దుర్లు ఉన్నాయి',
];

export default function ChatScreen({ navigation }) {
  const {
    settings,
    t,
    stagedAttachment,
    setStagedAttachment,
    stagedAiPrompt,
    setStagedAiPrompt,
    rotateConversationId,
    addReport,
    triggerHaptic,
  } = useSettings();
  const { theme } = useTheme();

  const [messages, setMessages] = useState([]);
  const [inputText, setInputText] = useState('');
  const [attached, setAttached] = useState(null);
  const [sending, setSending] = useState(false);
  const [uploadStatus, setUploadStatus] = useState('');
  const listRef = useRef(null);

  useEffect(() => {
    AsyncStorage.getItem(CHAT_STORAGE_KEY)
      .then((raw) => {
        if (raw) {
          const parsed = JSON.parse(raw);
          if (Array.isArray(parsed)) setMessages(parsed);
        }
      })
      .catch(() => {});
  }, []);

  useEffect(() => {
    if (stagedAttachment?.uri) {
      setAttached(stagedAttachment);
      setStagedAttachment(null);
    }
  }, [stagedAttachment, setStagedAttachment]);

  useEffect(() => {
    if (stagedAiPrompt) {
      const prompt = stagedAiPrompt;
      setStagedAiPrompt('');
      sendMessage(prompt);
    }
  }, [stagedAiPrompt]);

  const persistMessages = (nextMsgs) => {
    setMessages(nextMsgs);
    AsyncStorage.setItem(CHAT_STORAGE_KEY, JSON.stringify(nextMsgs.slice(-30))).catch(() => {});
  };

  const handleAttachPhoto = async (mode = 'auto') => {
    const perm = await ImagePicker.requestMediaLibraryPermissionsAsync();
    if (!perm.granted) return;
    const picked = await ImagePicker.launchImageLibraryAsync({
      mediaTypes: ['images'],
      quality: 0.9,
      preferredAssetRepresentationMode:
        ImagePicker.UIImagePickerPreferredAssetRepresentationMode?.Compatible ?? 'compatible',
    });
    if (!picked.canceled && picked.assets?.[0]?.uri) {
      const asset = picked.assets[0];
      const check = validateImageAsset(asset, 'photo_chat.jpg');
      if (!check.ok) {
        persistMessages([
          ...messages,
          {
            id: `err-${Date.now()}`,
            role: 'assistant',
            text: check.error,
            isError: true,
            timestamp: new Date().toISOString(),
          },
        ]);
        return;
      }
      setAttached({
        uri: asset.uri,
        mode,
        fileMeta: { fileName: asset.fileName, mimeType: asset.mimeType, fileSize: asset.fileSize },
      });
    }
  };

  const formatAssistantMessage = (res) => {
    const parsed = parseAnalysisResponse(res);
    const lines = [];

    if (parsed.isUnsupportedImage) {
      lines.push(
        `Domain Notice: ${parsed.oodWarning || 'This image appears outside the supported botanical and skin screening domains.'}`
      );
    } else if (parsed.isUncertain && parsed.oodWarning) {
      lines.push(`Confidence Notice: ${parsed.oodWarning}`);
    }

    parsed.plantPredictions.slice(0, 2).forEach((p) => {
      lines.push(
        `Plant Match: ${p.common_name || p.scientific_name}${p.scientific_name ? ` (${p.scientific_name})` : ''} — ${Math.round((p.confidence || 0) * 100)}%`
      );
    });

    parsed.skinPredictions.slice(0, 2).forEach((s) => {
      lines.push(
        `Skin Screening: ${s.condition_label || s.condition_name} — ${Math.round((s.confidence || 0) * 100)}%`
      );
    });

    if (parsed.answer) {
      lines.push(parsed.answer);
    } else {
      const symPreds = parsed.symptomAnalysis?.predictions || [];
      if (symPreds.length > 0) {
        const summary = symPreds
          .slice(0, 3)
          .map(
            (s) =>
              `${s.condition_label || s.condition_name} (${Math.round((s.confidence || 0) * 100)}%)`
          )
          .join(' • ');
        lines.push(`Symptom Classification: ${summary}.`);
      }
    }

    const sources = parsed.sources
      .map((src) => {
        if (typeof src === 'string') return src;
        if (!src || typeof src !== 'object') return '';
        const label = src.title || src.source || '';
        return src.url ? `${label} (${src.url})` : label;
      })
      .filter(Boolean);

    const redFlags = parsed.symptomAnalysis?.redFlagMatches || [];

    return {
      text: lines.join('\n\n'),
      sources,
      agentTrace: parsed.agentTrace,
      redFlags,
      isUnsupported: parsed.isUnsupportedImage,
      isUncertain: parsed.isUncertain,
      safetyNotice: parsed.disclaimer,
      hasResult: parsed.hasResult,
      isMock: parsed.isMock,
    };
  };

  const handleResetChat = () => {
    const oldCid = settings.conversationId;
    persistMessages([]);
    setAttached(null);
    if (oldCid) {
      resetChatSession(settings.apiBaseUrl, oldCid).catch(() => {});
    }
    rotateConversationId().catch(() => {});
  };

  const sendMessage = async (overrideText) => {
    const queryText = (overrideText !== undefined ? overrideText : inputText).trim();
    if ((!queryText && !attached) || sending) return;

    triggerHaptic('selection');
    const currentAttach = attached;
    const attachTag =
      currentAttach?.mode === 'skin'
        ? 'Skin'
        : currentAttach?.mode === 'plant'
          ? 'Leaf'
          : 'Auto';
    const userMsg = {
      id: `user-${Date.now()}`,
      role: 'user',
      text: queryText || `[${attachTag} Photo Attached]`,
      imageUri: currentAttach?.uri || null,
      imageMode: currentAttach?.mode || null,
      timestamp: new Date().toISOString(),
    };

    const nextWithUser = [...messages, userMsg];
    persistMessages(nextWithUser);
    if (overrideText === undefined) setInputText('');
    setAttached(null);
    setSending(true);
    setUploadStatus(currentAttach ? 'Uploading image...' : 'Analyzing with Rust A1–A6...');

    try {
      const data = await analyzeChatQuery(settings.apiBaseUrl, {
        symptomText: queryText,
        language: settings.language || settings.chatLanguage || 'auto',
        imageUri: currentAttach?.uri || null,
        imageMode: currentAttach?.mode || 'auto',
        fileMeta: currentAttach?.fileMeta || null,
        conversationId: settings.conversationId,
        onProgress: ({ percent }) => {
          if (percent >= 100) {
            setUploadStatus('Running A1–A6 pipeline...');
          } else {
            setUploadStatus(`Uploading image... ${percent}%`);
          }
        },
      });

      const formatted = formatAssistantMessage(data);
      if (!formatted.hasResult || !formatted.text) {
        throw new Error('Backend returned an empty response.');
      }

      const aiMsg = {
        id: `ai-${Date.now()}`,
        role: 'assistant',
        queryText,
        text: formatted.text,
        sources: formatted.sources,
        agentTrace: formatted.agentTrace,
        redFlags: formatted.redFlags,
        isUnsupported: formatted.isUnsupported,
        isUncertain: formatted.isUncertain,
        safetyNotice: formatted.safetyNotice,
        timestamp: new Date().toISOString(),
      };
      persistMessages([...nextWithUser, aiMsg]);

      const firstTitle =
        data?.plantIdentification?.topPredictions?.[0]?.common_name ||
        data?.symptomIdentification?.skinAnalysis?.predictions?.[0]?.condition_label ||
        data?.symptomIdentification?.symptomAnalysis?.predictions?.[0]?.condition_label ||
        (queryText ? queryText.slice(0, 42) : 'Multimodal Analysis');
      if (!formatted.isUnsupported) {
        addReport({
          type: currentAttach ? 'Multimodal' : 'Symptoms',
          title: formatted.isUncertain ? `${firstTitle} (Uncertain)` : firstTitle,
          mocked: formatted.isMock,
          summary: formatted.text.slice(0, 140),
        });
      }
    } catch (err) {
      const msg = String(err?.message || '');
      const isGeminiMissing =
        err?.status === 503 ||
        /GEMINI_API_KEY/i.test(msg) ||
        /Google Gemini API key/i.test(msg);

      if (isGeminiMissing && !currentAttach && queryText) {
        // Real local Knowledge Base fallback (no Gemini key required), skipping correction/negation messages
        const isNegation = /\b(not|isn'?t|wrong|incorrect|different)\b/i.test(queryText);
        const stopWords = new Set([
          'tell', 'me', 'about', 'what', 'is', 'are', 'the', 'uses', 'and',
          'precautions', 'for', 'of', 'with', 'can', 'i', 'use', 'this', 'its',
          'not', 'how', 'to', 'please', 'explain', 'compare', 'plant', 'leaf',
        ]);
        const tokens = isNegation
          ? []
          : queryText
              .toLowerCase()
              .replace(/[^a-z0-9\s]/g, ' ')
              .split(/\s+/)
              .filter((w) => w.length >= 3 && !stopWords.has(w));

        let matchedPlant = null;
        for (const tok of tokens.slice(0, 4)) {
          try {
            const kbRes = await fetchPlants(settings.apiBaseUrl, tok, 3);
            if (Array.isArray(kbRes?.plants) && kbRes.plants.length > 0) {
              matchedPlant = kbRes.plants[0];
              break;
            }
          } catch {
            // continue to friendly local fallback notice below
          }
        }

        if (matchedPlant) {
          const lines = [
            `**${matchedPlant.commonName}** (${matchedPlant.scientificName}, Family: ${matchedPlant.family})`,
          ];
          if (matchedPlant.ayurvedicName || matchedPlant.sanskritName || matchedPlant.teluguName) {
            lines.push(
              [
                matchedPlant.sanskritName && `Sanskrit: ${matchedPlant.sanskritName}`,
                matchedPlant.teluguName && `Telugu: ${matchedPlant.teluguName}`,
              ]
                .filter(Boolean)
                .join(' · ')
            );
          }
          if (matchedPlant.traditionalUses) {
            lines.push(`Traditional Uses: ${matchedPlant.traditionalUses}`);
          }
          if (matchedPlant.preparationMethods) {
            lines.push(`Preparation: ${matchedPlant.preparationMethods}`);
          }
          if (matchedPlant.contraindications || matchedPlant.safetyWarnings) {
            lines.push(
              `Precautions: ${[matchedPlant.contraindications, matchedPlant.safetyWarnings]
                .filter(Boolean)
                .join(' ')}`
            );
          }
          lines.push(
            'Note: Returned directly from the local Rust Knowledge Base (Gemini LLM key is not configured for open-ended conversation).'
          );
          persistMessages([
            ...nextWithUser,
            {
              id: `ai-kb-${Date.now()}`,
              role: 'assistant',
              queryText,
              text: lines.join('\n\n'),
              sources: matchedPlant.sources ? [matchedPlant.sources] : [],
              agentTrace: ['LocalKB'],
              safetyNotice: matchedPlant.safetyWarnings || undefined,
              timestamp: new Date().toISOString(),
            },
          ]);
        } else {
          persistMessages([
            ...nextWithUser,
            {
              id: `ai-local-${Date.now()}`,
              role: 'assistant',
              text: [
                'Open-ended AI chat needs a Google Gemini API key (`GEMINI_API_KEY` in `.env` on the backend PC).',
                'Without an API key, you can still use all local Rust ML features right now:',
                '• Attach a leaf or skin photo here (or use the Identify tab) for PlantDomainNet, BioCLIP 2.5 & DenseNet201.',
                '• Ask about any plant by name (e.g., "Neem", "Tulsi", "Ashwagandha", "Lemongrass").',
                '• Describe symptoms (e.g., "Itchy red rash and dry skin patches for 5 days").',
              ].join('\n\n'),
              isError: false,
              safetyNotice: 'Local Rust ML mode active (external Gemini LLM not configured).',
              timestamp: new Date().toISOString(),
            },
          ]);
        }
      } else {
        persistMessages([
          ...nextWithUser,
          {
            id: `err-${Date.now()}`,
            role: 'assistant',
            text: `${err.message}\nAPI: ${settings.apiBaseUrl}`,
            isError: true,
            isNetworkError: Boolean(err?.isNetworkError || err?.isTimeout),
            timestamp: new Date().toISOString(),
          },
        ]);
      }
    } finally {
      setSending(false);
      setUploadStatus('');
    }
  };

  const initials = (settings.userName || 'EX').slice(0, 2).toUpperCase();

  return (
    <BotanicalCanvas>
      <SafeAreaView style={{ flex: 1 }} edges={['top']}>
        <GlassHeader
          title={t.brand}
          subtitle={t.ai.badge}
          initials={initials}
          avatarUri={settings.userAvatarUri}
          onBackPress={() => navigation.navigate('Home')}
          onProfilePress={() => navigation.navigate('Profile')}
        />

        <KeyboardAvoidingView
          style={{ flex: 1 }}
          behavior={Platform.OS === 'ios' ? 'padding' : undefined}
          keyboardVerticalOffset={10}
        >
          <FlatList
            ref={listRef}
            data={messages}
            keyExtractor={(item) => item.id}
            contentContainerStyle={styles.list}
            onContentSizeChange={() => listRef.current?.scrollToEnd({ animated: true })}
            ListHeaderComponent={
              messages.length === 0 ? (
                <LiquidGlass level={4} borderRadius={26} contentStyle={{ padding: 18, gap: 12 }}>
                  <View style={styles.badgePill}>
                    <Image source={AI_SYMBOL_ICON} style={{ width: 16, height: 16 }} />
                    <Text style={styles.badgePillText}>{t.ai.badge}</Text>
                  </View>
                  <Text style={[styles.welcomeTitle, { color: theme.ink }]}>{t.ai.welcomeTitle}</Text>
                  <Text style={[styles.welcomeSub, { color: theme.sage }]}>{t.ai.welcomeSubtitle}</Text>

                  <View style={{ gap: 8, marginTop: 4 }}>
                    {(t.ai.prompts || QUICK_PROMPTS).map((q) => (
                      <Pressable
                        key={q}
                        onPress={() => sendMessage(q)}
                        style={[
                          styles.promptPill,
                          { backgroundColor: theme.surfaceSoft, borderColor: theme.glassBorder },
                        ]}
                      >
                        <Text style={[styles.promptPillText, { color: theme.ink }]}>{q}</Text>
                      </Pressable>
                    ))}
                  </View>
                </LiquidGlass>
              ) : null
            }
            renderItem={({ item }) => {
              const isUser = item.role === 'user';
              if (isUser) {
                return (
                  <View style={styles.userBubble}>
                    {item.imageUri ? (
                      <Image source={{ uri: item.imageUri }} style={styles.userImg} />
                    ) : null}
                    <Text style={styles.userText}>{item.text}</Text>
                  </View>
                );
              }
              return (
                <LiquidGlass
                  level={4}
                  borderRadius={22}
                  style={item.isError ? { borderColor: COLORS.redBorder } : undefined}
                  contentStyle={{ padding: 14, gap: 10 }}
                >
                  <Text style={[styles.aiText, { color: theme.ink }, item.isError && { color: theme.redText }]}>
                    {item.text}
                  </Text>

                  {item.sources?.length > 0 && (
                    <View style={styles.sourceBox}>
                      <Text style={styles.sourceTitle}>{t.ai.sources}</Text>
                      {item.sources.map((src, idx) => (
                        <Text key={idx} style={styles.sourceItem}>
                          • {src}
                        </Text>
                      ))}
                    </View>
                  )}

                  {item.agentTrace?.length > 0 && !item.isError && (
                    <Text style={styles.sourceItem}>
                      Pipeline: {item.agentTrace.join(' → ')}
                    </Text>
                  )}

                  {item.isError && item.isNetworkError && (
                    <Pressable
                      onPress={() => navigation.navigate('Profile', { initialTab: 'settings' })}
                      style={styles.msgBtn}
                    >
                      <Ionicons name="settings-outline" size={14} color={COLORS.lime} />
                      <Text style={[styles.msgBtnText, { color: COLORS.lime }]}>Backend Settings</Text>
                    </Pressable>
                  )}

                  {!item.isError && (
                    <SafetyNoticeCard
                      urgent={item.redFlags?.length > 0 || item.isUnsupported}
                      notice={item.safetyNotice}
                    />
                  )}

                  {!item.isError && (
                    <View style={styles.msgActions}>
                      <Pressable
                        onPress={() => Share.share({ message: item.text }).catch(() => {})}
                        style={styles.msgBtn}
                      >
                        <Ionicons name="share-outline" size={14} color={COLORS.ivory} />
                        <Text style={styles.msgBtnText}>{t.ai.share}</Text>
                      </Pressable>
                      {item.queryText ? (
                        <Pressable
                          onPress={() => sendMessage(item.queryText)}
                          style={styles.msgBtn}
                        >
                          <Ionicons name="refresh" size={14} color={COLORS.ivory} />
                          <Text style={styles.msgBtnText}>{t.ai.regenerate}</Text>
                        </Pressable>
                      ) : null}
                      <Pressable onPress={handleResetChat} style={styles.msgBtn}>
                        <Ionicons name="add-circle-outline" size={14} color={COLORS.ivory} />
                        <Text style={styles.msgBtnText}>New Chat</Text>
                      </Pressable>
                    </View>
                  )}
                </LiquidGlass>
              );
            }}
          />

          {/* Composer above floating bottom nav */}
          <View style={styles.composerWrap}>
            {sending && uploadStatus ? (
              <View style={styles.attachPreview}>
                <ActivityIndicator size="small" color={COLORS.lime} />
                <Text style={styles.attachLabel}>{uploadStatus}</Text>
              </View>
            ) : null}

            {attached && (
              <View style={styles.attachPreview}>
                <Image source={{ uri: attached.uri }} style={styles.attachThumb} />
                <View style={{ flex: 1, flexDirection: 'row', gap: 6, flexWrap: 'wrap' }}>
                  {['auto', 'plant', 'skin'].map((m) => {
                    const active = attached.mode === m;
                    return (
                      <Pressable
                        key={m}
                        onPress={() => setAttached((prev) => (prev ? { ...prev, mode: m } : prev))}
                        style={[
                          styles.msgBtn,
                          active && { backgroundColor: COLORS.lime },
                        ]}
                      >
                        <Text
                          style={[
                            styles.msgBtnText,
                            active && { color: '#0E1F15', fontWeight: '700' },
                          ]}
                        >
                          {m === 'auto' ? 'Auto' : m === 'plant' ? 'Leaf' : 'Skin'}
                        </Text>
                      </Pressable>
                    );
                  })}
                </View>
                <Pressable onPress={() => setAttached(null)}>
                  <Ionicons name="close-circle" size={18} color={COLORS.sage} />
                </Pressable>
              </View>
            )}

            <LiquidGlass level={3} borderRadius={26} contentStyle={styles.composerRow}>
              <Pressable
                onPress={() => handleAttachPhoto('auto')}
                style={styles.attachIconBtn}
                accessibilityLabel="Attach plant or skin photo"
              >
                <Ionicons name="image-outline" size={19} color={COLORS.forest} />
              </Pressable>
              <TextInput
                value={inputText}
                onChangeText={setInputText}
                placeholder={t.ai.placeholder}
                placeholderTextColor={theme.muted}
                style={[styles.input, { color: theme.ink }]}
                multiline
                maxLength={500}
              />
              <Pressable
                onPress={() => sendMessage()}
                disabled={sending}
                style={styles.sendBtn}
                accessibilityLabel="Send message"
              >
                {sending ? (
                  <ActivityIndicator size="small" color="#0F1B0D" />
                ) : (
                  <Ionicons name="send" size={17} color="#0F1B0D" />
                )}
              </Pressable>
            </LiquidGlass>
          </View>
        </KeyboardAvoidingView>
      </SafeAreaView>
    </BotanicalCanvas>
  );
}

const styles = StyleSheet.create({
  list: {
    paddingHorizontal: 16,
    paddingBottom: 20,
    gap: 12,
  },
  badgePill: {
    alignSelf: 'flex-start',
    flexDirection: 'row',
    alignItems: 'center',
    gap: 6,
    backgroundColor: 'rgba(181, 244, 59, 0.16)',
    borderRadius: 999,
    paddingHorizontal: 12,
    paddingVertical: 5,
  },
  badgePillText: {
    color: COLORS.lime,
    fontSize: 11,
    fontWeight: '700',
  },
  welcomeTitle: {
    color: COLORS.ivory,
    fontSize: 28,
    fontWeight: '700',
  },
  welcomeSub: {
    color: COLORS.sage,
    fontSize: 14,
    lineHeight: 20,
  },
  promptPill: {
    backgroundColor: 'rgba(24, 61, 40, 0.65)',
    borderWidth: 1,
    borderColor: 'rgba(220, 233, 197, 0.24)',
    borderRadius: 999,
    paddingHorizontal: 14,
    paddingVertical: 10,
  },
  promptPillText: {
    color: COLORS.ivory,
    fontSize: 13,
    fontWeight: '600',
  },
  userBubble: {
    alignSelf: 'flex-end',
    maxWidth: '84%',
    backgroundColor: COLORS.lime,
    borderRadius: 20,
    borderBottomRightRadius: 4,
    paddingHorizontal: 14,
    paddingVertical: 10,
    gap: 8,
  },
  userImg: {
    width: 150,
    height: 110,
    borderRadius: 12,
  },
  userText: {
    color: '#0E1F15',
    fontSize: 14,
    fontWeight: '700',
  },
  aiText: {
    color: COLORS.ivory,
    fontSize: 14,
    lineHeight: 20,
  },
  sourceBox: {
    backgroundColor: 'rgba(14, 31, 21, 0.65)',
    borderRadius: 14,
    padding: 10,
    gap: 4,
  },
  sourceTitle: {
    color: COLORS.sun,
    fontSize: 11,
    fontWeight: '800',
  },
  sourceItem: {
    color: COLORS.sage,
    fontSize: 12,
  },
  msgActions: {
    flexDirection: 'row',
    gap: 8,
  },
  msgBtn: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 5,
    backgroundColor: 'rgba(255, 255, 255, 0.1)',
    borderRadius: 999,
    paddingHorizontal: 12,
    paddingVertical: 7,
  },
  msgBtnText: {
    color: COLORS.ivory,
    fontSize: 12,
    fontWeight: '600',
  },
  composerWrap: {
    paddingHorizontal: 14,
    paddingBottom: 92,
    gap: 8,
  },
  attachPreview: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 8,
    backgroundColor: 'rgba(24, 61, 40, 0.9)',
    borderRadius: 16,
    padding: 8,
    borderWidth: 1,
    borderColor: 'rgba(220, 233, 197, 0.28)',
  },
  attachThumb: {
    width: 34,
    height: 34,
    borderRadius: 8,
  },
  attachLabel: {
    flex: 1,
    color: COLORS.ivory,
    fontSize: 12,
    fontWeight: '600',
  },
  composerRow: {
    flexDirection: 'row',
    alignItems: 'center',
    paddingHorizontal: 8,
    paddingVertical: 6,
    gap: 8,
  },
  attachIconBtn: {
    width: 40,
    height: 40,
    borderRadius: 20,
    backgroundColor: 'rgba(181, 244, 59, 0.16)',
    alignItems: 'center',
    justifyContent: 'center',
  },
  input: {
    flex: 1,
    color: COLORS.ivory,
    fontSize: 14,
    maxHeight: 84,
    paddingVertical: 6,
  },
  sendBtn: {
    width: 42,
    height: 42,
    borderRadius: 21,
    backgroundColor: COLORS.lime,
    alignItems: 'center',
    justifyContent: 'center',
  },
});
