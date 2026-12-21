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
import { useSettings } from '../context/SettingsContext';
import { analyzeChatQuery, fetchPlants } from '../services/api';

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
    addReport,
    triggerHaptic,
  } = useSettings();

  const [messages, setMessages] = useState([]);
  const [inputText, setInputText] = useState('');
  const [attached, setAttached] = useState(null);
  const [sending, setSending] = useState(false);
  const [plantCatalog, setPlantCatalog] = useState([]);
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

    fetchPlants(settings.apiBaseUrl)
      .then((res) => {
        if (Array.isArray(res?.plants)) setPlantCatalog(res.plants);
      })
      .catch(() => {});
  }, [settings.apiBaseUrl]);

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

  const handleAttachPhoto = async (mode) => {
    const perm = await ImagePicker.requestMediaLibraryPermissionsAsync();
    if (!perm.granted) return;
    const picked = await ImagePicker.launchImageLibraryAsync({
      mediaTypes: ['images'],
      quality: 0.85,
      preferredAssetRepresentationMode:
        ImagePicker.UIImagePickerPreferredAssetRepresentationMode?.Compatible ?? 'compatible',
    });
    if (!picked.canceled && picked.assets?.[0]?.uri) {
      setAttached({ uri: picked.assets[0].uri, mode });
    }
  };

  const formatAssistantMessage = (queryText, res) => {
    const lines = [];
    const matchedPlants = plantCatalog.filter((p) => {
      const q = queryText.toLowerCase();
      return (
        q.includes(p.commonName.toLowerCase()) ||
        q.includes(p.scientificName.toLowerCase()) ||
        q.includes(p.plantId.toLowerCase())
      );
    });

    if (matchedPlants.length > 0) {
      matchedPlants.slice(0, 3).forEach((p) => {
        lines.push(
          `Knowledge Base (${p.plantId}): ${p.commonName} (${p.scientificName}, Family ${p.family}). Leaf traits: ${p.morphology?.shape || 'N/A'}, ${p.morphology?.margin || 'N/A'}. Verification: ${p.verificationStatus || 'Unreviewed'}.`
        );
      });
    }

    const plantPred = res?.plantIdentification?.topPredictions?.[0];
    if (plantPred) {
      lines.push(
        `Leaf Scan Top Match: ${plantPred.common_name} (${Math.round((plantPred.confidence || 0) * 100)}%)${res?.plantIdentification?.isMock ? ' [Mock Vision]' : ''}.`
      );
    }

    const skinPred = res?.symptomIdentification?.skinAnalysis?.predictions?.[0];
    if (skinPred) {
      lines.push(
        `Skin Scan Category: ${skinPred.condition_label || skinPred.condition_name} (${Math.round((skinPred.confidence || 0) * 100)}%)${res?.symptomIdentification?.skinAnalysis?.isMock ? ' [Mock Vision]' : ''}.`
      );
    }

    const symPreds = res?.symptomIdentification?.symptomAnalysis?.predictions || [];
    if (symPreds.length > 0) {
      const summary = symPreds
        .slice(0, 3)
        .map(
          (s) =>
            `${s.condition_label || s.condition_name} (${Math.round((s.confidence || 0) * 100)}%, Urgency ${s.default_urgency_level ?? s.urgency_level ?? '-'}/5)`
        )
        .join(' • ');
      lines.push(`Symptom Classification: ${summary}.`);
    }

    const stepExplain = (res?.explainableAi?.rationaleSteps || res?.explanation?.reasoningSteps || [])
      .map((s) => s.explanation)
      .join(' ');
    if (stepExplain) {
      lines.push(stepExplain);
    }

    const sources = [];
    if (matchedPlants.length > 0) sources.push('DIMPSAR Medicinal Leaf Dataset (40 species)');
    if (symPreds.length > 0) sources.push('Symptom_Text_Dataset (6,604 EN/TE records across 74 conditions)');

    return {
      text: lines.join('\n\n') || 'Analysis complete. Ask about a plant or symptom to continue.',
      sources,
      redFlags: res?.symptomIdentification?.symptomAnalysis?.redFlagMatches || [],
    };
  };

  const sendMessage = async (overrideText) => {
    const queryText = (overrideText !== undefined ? overrideText : inputText).trim();
    if ((!queryText && !attached) || sending) return;

    triggerHaptic('selection');
    const currentAttach = attached;
    const userMsg = {
      id: `user-${Date.now()}`,
      role: 'user',
      text: queryText || `[${currentAttach.mode === 'skin' ? 'Skin' : 'Leaf'} Photo Attached]`,
      imageUri: currentAttach?.uri || null,
      imageMode: currentAttach?.mode || null,
      timestamp: new Date().toISOString(),
    };

    const nextWithUser = [...messages, userMsg];
    persistMessages(nextWithUser);
    if (overrideText === undefined) setInputText('');
    setAttached(null);
    setSending(true);

    try {
      const data = await analyzeChatQuery(settings.apiBaseUrl, {
        symptomText: queryText,
        language: settings.language || settings.chatLanguage || 'en',
        imageUri: currentAttach?.uri || null,
        imageMode: currentAttach?.mode || 'plant',
      });

      const formatted = formatAssistantMessage(queryText, data);
      const aiMsg = {
        id: `ai-${Date.now()}`,
        role: 'assistant',
        queryText,
        ...formatted,
        safetyNotice: data?.disclaimer,
        timestamp: new Date().toISOString(),
      };
      persistMessages([...nextWithUser, aiMsg]);

      const firstPred =
        data?.symptomIdentification?.symptomAnalysis?.predictions?.[0]?.condition_label ||
        data?.symptomIdentification?.symptomAnalysis?.predictions?.[0]?.condition_name;
      if (firstPred) {
        addReport({
          type: currentAttach ? 'Multimodal' : 'Symptoms',
          title: firstPred,
          mocked: Boolean(data?.symptomIdentification?.symptomAnalysis?.isMock),
          summary: formatted.text.slice(0, 140),
        });
      }
    } catch (err) {
      persistMessages([
        ...nextWithUser,
        {
          id: `err-${Date.now()}`,
          role: 'assistant',
          text: `${err.message}\nAPI: ${settings.apiBaseUrl}`,
          isError: true,
          timestamp: new Date().toISOString(),
        },
      ]);
    } finally {
      setSending(false);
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
                  <Text style={styles.welcomeTitle}>{t.ai.welcomeTitle}</Text>
                  <Text style={styles.welcomeSub}>{t.ai.welcomeSubtitle}</Text>

                  <View style={{ gap: 8, marginTop: 4 }}>
                    {(t.ai.prompts || QUICK_PROMPTS).map((q) => (
                      <Pressable
                        key={q}
                        onPress={() => sendMessage(q)}
                        style={styles.promptPill}
                      >
                        <Text style={styles.promptPillText}>{q}</Text>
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
                  <Text style={[styles.aiText, item.isError && { color: COLORS.redText }]}>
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

                  {!item.isError && (
                    <SafetyNoticeCard
                      urgent={item.redFlags?.length > 0}
                      notice={item.safetyNotice}
                    />
                  )}

                  {!item.isError && (
                    <View style={styles.msgActions}>
                      <Pressable
                        onPress={() => Share.share({ message: item.text }).catch(() => {})}
                        style={styles.msgBtn}
                      >
                        <Ionicons name="share-outline" size={14} color={COLORS.dark} />
                        <Text style={styles.msgBtnText}>{t.ai.share}</Text>
                      </Pressable>
                      {item.queryText ? (
                        <Pressable
                          onPress={() => sendMessage(item.queryText)}
                          style={styles.msgBtn}
                        >
                          <Ionicons name="refresh" size={14} color={COLORS.dark} />
                          <Text style={styles.msgBtnText}>{t.ai.regenerate}</Text>
                        </Pressable>
                      ) : null}
                    </View>
                  )}
                </LiquidGlass>
              );
            }}
          />

          {/* Composer above floating bottom nav */}
          <View style={styles.composerWrap}>
            {attached && (
              <View style={styles.attachPreview}>
                <Image source={{ uri: attached.uri }} style={styles.attachThumb} />
                <Text style={styles.attachLabel}>
                  {attached.mode === 'skin' ? 'Skin photo attached' : 'Leaf photo attached'}
                </Text>
                <Pressable onPress={() => setAttached(null)}>
                  <Ionicons name="close-circle" size={18} color={COLORS.sage} />
                </Pressable>
              </View>
            )}

            <LiquidGlass level={3} borderRadius={26} contentStyle={styles.composerRow}>
              <Pressable
                onPress={() => handleAttachPhoto('plant')}
                style={styles.attachIconBtn}
                accessibilityLabel="Attach plant leaf photo"
              >
                <Ionicons name="image-outline" size={19} color={COLORS.forest} />
              </Pressable>
              <TextInput
                value={inputText}
                onChangeText={setInputText}
                placeholder={t.ai.placeholder}
                placeholderTextColor={COLORS.muted}
                style={styles.input}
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
