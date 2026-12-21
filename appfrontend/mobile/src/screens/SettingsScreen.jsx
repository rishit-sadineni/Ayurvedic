import React, { useEffect, useState } from 'react';
import {
  ActivityIndicator,
  Alert,
  Pressable,
  ScrollView,
  StyleSheet,
  Text,
  TextInput,
  View,
} from 'react-native';
import { SafeAreaView } from 'react-native-safe-area-context';
import AsyncStorage from '@react-native-async-storage/async-storage';
import { Ionicons } from '@expo/vector-icons';
import { useSettings, useTheme } from '../context/SettingsContext';
import {
  ADB_REVERSE_API_URL,
  checkBackendHealth,
  DEFAULT_EXAMPLE_API_URL,
  resetChatSession,
  validateBackendUrl,
} from '../services/api';
import BotanicalCanvas from '../components/BotanicalCanvas';
import { GlassHeader, GlassPillButton, LiquidGlass } from '../components/LiquidGlass';
import SafetyNoticeCard from '../components/SafetyNoticeCard';

const LANGUAGES = [
  { id: 'en', label: 'English' },
  { id: 'te', label: 'తెలుగు' },
  { id: 'hi', label: 'हिन्दी' },
];

const THEME_OPTIONS = [
  { id: 'light', label: 'Light', icon: 'sunny-outline' },
  { id: 'dark', label: 'Dark', icon: 'moon-outline' },
  { id: 'auto', label: 'Auto', icon: 'phone-portrait-outline' },
];

const THEME_LABELS = {
  en: { title: 'Appearance', subtitle: 'Choose how AUSHIQ looks across the app.', light: 'Light', dark: 'Dark', auto: 'Automatic' },
  te: { title: 'రూపం (థీమ్)', subtitle: 'యాప్ మొత్తం రంగు థీమ్‌ను ఎంచుకోండి.', light: 'లైట్', dark: 'డార్క్', auto: 'ఆటోమేటిక్' },
  hi: { title: 'दिखावट (थीम)', subtitle: 'पूरे ऐप के लिए रंग थीम चुनें।', light: 'लाइट', dark: 'डार्क', auto: 'स्वचालित' },
};

export default function SettingsScreen({ navigation }) {
  const {
    settings,
    t,
    backendHealth,
    setBackendHealth,
    updateSettings,
    rotateConversationId,
    resetSettings,
    clearReports,
    triggerHaptic,
  } = useSettings();
  const { theme } = useTheme();

  const [urlDraft, setUrlDraft] = useState(settings.apiBaseUrl);
  const [urlError, setUrlError] = useState('');
  const [urlSavedMsg, setUrlSavedMsg] = useState('');
  const [testing, setTesting] = useState(false);
  const [healthResult, setHealthResult] = useState(
    backendHealth ? { ok: true, data: backendHealth } : null
  );

  useEffect(() => {
    setUrlDraft(settings.apiBaseUrl);
  }, [settings.apiBaseUrl]);

  const handleSaveUrl = async () => {
    setUrlSavedMsg('');
    const checked = validateBackendUrl(urlDraft);
    if (!checked.ok) {
      setUrlError(checked.error);
      return;
    }
    setUrlError('');
    setUrlDraft(checked.normalized);
    await updateSettings({ apiBaseUrl: checked.normalized });
    setBackendHealth(null);
    setHealthResult(null);
    setUrlSavedMsg(`Saved: ${checked.normalized}`);
  };

  const handleTestConnection = async () => {
    setUrlSavedMsg('');
    const checked = validateBackendUrl(urlDraft);
    if (!checked.ok) {
      setUrlError(checked.error);
      setHealthResult({ ok: false, error: checked.error });
      return;
    }
    setUrlError('');
    setUrlDraft(checked.normalized);
    setTesting(true);
    setHealthResult(null);
    try {
      const data = await checkBackendHealth(checked.normalized);
      await updateSettings({ apiBaseUrl: checked.normalized });
      setBackendHealth(data);
      setHealthResult({ ok: true, data });
    } catch (err) {
      setBackendHealth(null);
      setHealthResult({ ok: false, error: err.message });
    } finally {
      setTesting(false);
    }
  };

  const handleClearData = () => {
    Alert.alert('Clear Local Data', 'Reset cached AI chat and report history?', [
      { text: 'Cancel', style: 'cancel' },
      {
        text: 'Clear',
        style: 'destructive',
        onPress: async () => {
          await AsyncStorage.removeItem('aurvedha_mobile_chat_v2');
          await clearReports();
          if (settings.conversationId) {
            resetChatSession(settings.apiBaseUrl, settings.conversationId).catch(() => {});
          }
          await rotateConversationId();
        },
      },
    ]);
  };

  const initials = (settings.userName || 'EX').slice(0, 2).toUpperCase();
  const tl = THEME_LABELS[settings.language] || THEME_LABELS.en;

  return (
    <BotanicalCanvas>
      <SafeAreaView style={{ flex: 1 }} edges={['top']}>
        <GlassHeader
          title={t.profile.tabSettings}
          subtitle={t.brand}
          initials={initials}
          avatarUri={settings.userAvatarUri}
          onBackPress={() => navigation.navigate('Home')}
          onProfilePress={() => navigation.navigate('Profile')}
        />

        <ScrollView
          contentContainerStyle={styles.scroll}
          showsVerticalScrollIndicator={false}
          keyboardShouldPersistTaps="handled"
        >
          {/* App Language */}
          <LiquidGlass level={2} borderRadius={22} contentStyle={{ padding: 16, gap: 12 }}>
            <View style={styles.sectionTitleRow}>
              <Ionicons name="language-outline" size={18} color={theme.lime} />
              <Text style={[styles.secHeading, { color: theme.ink }]}>{t.profile.languageTitle}</Text>
            </View>
            <View style={styles.rowGap}>
              {LANGUAGES.map((lang) => {
                const active = settings.language === lang.id;
                return (
                  <Pressable
                    key={lang.id}
                    onPress={() => {
                      triggerHaptic('selection');
                      updateSettings({ language: lang.id });
                    }}
                    style={[
                      styles.chip,
                      {
                        backgroundColor: active ? theme.lime : theme.surfaceSoft,
                        borderColor: active ? theme.lime : theme.glassBorder,
                      },
                    ]}
                  >
                    <Text
                      style={[
                        styles.chipLabel,
                        { color: active ? theme.accentText : theme.ink },
                      ]}
                    >
                      {lang.label}
                    </Text>
                  </Pressable>
                );
              })}
            </View>
          </LiquidGlass>

          {/* Appearance / Theme */}
          <LiquidGlass level={2} borderRadius={22} contentStyle={{ padding: 16, gap: 12 }}>
            <View style={styles.sectionTitleRow}>
              <Ionicons name="color-palette-outline" size={18} color={theme.lime} />
              <View style={{ flex: 1 }}>
                <Text style={[styles.secHeading, { color: theme.ink }]}>{tl.title}</Text>
                <Text style={[styles.subHint, { color: theme.muted }]}>{tl.subtitle}</Text>
              </View>
            </View>
            <View style={styles.rowGap}>
              {THEME_OPTIONS.map((opt) => {
                const active = (settings.themeMode || 'dark') === opt.id;
                return (
                  <Pressable
                    key={opt.id}
                    onPress={() => {
                      triggerHaptic('selection');
                      updateSettings({ themeMode: opt.id });
                    }}
                    style={[
                      styles.themeCard,
                      {
                        backgroundColor: active ? theme.lime : theme.surfaceSoft,
                        borderColor: active ? theme.lime : theme.glassBorder,
                      },
                    ]}
                  >
                    <Ionicons
                      name={opt.icon}
                      size={18}
                      color={active ? theme.accentText : theme.ink}
                    />
                    <Text
                      style={[
                        styles.chipLabel,
                        { color: active ? theme.accentText : theme.ink, fontSize: 12 },
                      ]}
                    >
                      {tl[opt.id]}
                    </Text>
                  </Pressable>
                );
              })}
            </View>
          </LiquidGlass>

          {/* Backend & ML Connection */}
          <LiquidGlass level={2} borderRadius={22} contentStyle={{ padding: 16, gap: 10 }}>
            <View style={styles.sectionTitleRow}>
              <Ionicons name="server-outline" size={18} color={theme.lime} />
              <Text style={[styles.secHeading, { color: theme.ink }]}>{t.profile.backendTitle}</Text>
            </View>
            <Text style={[styles.backendMeta, { color: theme.sage }]}>
              Current saved URL: {settings.apiBaseUrl}
            </Text>
            <TextInput
              value={urlDraft}
              onChangeText={(txt) => {
                setUrlDraft(txt);
                if (urlError) setUrlError('');
                if (urlSavedMsg) setUrlSavedMsg('');
              }}
              autoCapitalize="none"
              autoCorrect={false}
              keyboardType="url"
              placeholder={DEFAULT_EXAMPLE_API_URL}
              placeholderTextColor={theme.muted}
              style={[
                styles.urlInput,
                {
                  color: theme.ink,
                  backgroundColor: theme.inputBg,
                  borderColor: urlError ? theme.redBorder : theme.glassBorder,
                },
              ]}
            />
            {urlError ? (
              <Text style={{ color: theme.redText, fontSize: 12 }}>{urlError}</Text>
            ) : null}
            {urlSavedMsg ? (
              <Text style={{ color: theme.lime, fontSize: 12, fontWeight: '600' }}>{urlSavedMsg}</Text>
            ) : null}

            <View style={{ flexDirection: 'row', flexWrap: 'wrap', gap: 6 }}>
              <Pressable
                onPress={() => {
                  setUrlDraft(ADB_REVERSE_API_URL);
                  setUrlError('');
                  setUrlSavedMsg('');
                }}
                style={[
                  styles.presetChip,
                  { backgroundColor: theme.surfaceSoft, borderColor: theme.glassBorder },
                ]}
              >
                <Text style={[styles.presetChipText, { color: theme.ink }]}>
                  USB (adb reverse)
                </Text>
              </Pressable>
              <Pressable
                onPress={() => {
                  setUrlDraft(DEFAULT_EXAMPLE_API_URL);
                  setUrlError('');
                  setUrlSavedMsg('');
                }}
                style={[
                  styles.presetChip,
                  { backgroundColor: theme.surfaceSoft, borderColor: theme.glassBorder },
                ]}
              >
                <Text style={[styles.presetChipText, { color: theme.ink }]}>
                  Wi-Fi Example
                </Text>
              </Pressable>
            </View>

            <View style={{ flexDirection: 'row', gap: 8 }}>
              <GlassPillButton
                variant="glass"
                title={t.profile.save}
                onPress={handleSaveUrl}
                disabled={testing}
                style={{ flex: 1 }}
              />
              <GlassPillButton
                variant="emerald"
                title={testing ? 'Testing...' : t.profile.testConnection}
                onPress={handleTestConnection}
                disabled={testing}
                style={{ flex: 1.4 }}
                icon={
                  testing ? (
                    <ActivityIndicator size="small" color={theme.accentText} />
                  ) : (
                    <Ionicons name="pulse" size={16} color={theme.accentText} />
                  )
                }
              />
            </View>

            <Text style={[styles.backendHint, { color: theme.muted }]}>
              USB debugging: run `adb reverse tcp:8000 tcp:8000` and use http://127.0.0.1:8000/api. For Wi-Fi, enter your PC LAN IPv4 address.
            </Text>

            {healthResult && (
              <View
                style={[
                  styles.healthBox,
                  {
                    backgroundColor: theme.inputBg,
                    borderColor: healthResult.ok ? theme.glassBorderStrong : theme.redBorder,
                  },
                ]}
              >
                {healthResult.ok ? (
                  <View style={{ gap: 4 }}>
                    <Text style={{ color: theme.lime, fontSize: 12, fontWeight: '700' }}>
                      Connected • {healthResult.data?.backend || 'rust-axum'} v{healthResult.data?.version || '?'} ({healthResult.data?.database || 'sqlite'})
                    </Text>
                    <Text style={[styles.backendDetail, { color: theme.sage }]}>
                      Models: DomainNet {healthResult.data?.models_ready?.plant_domain_net ? 'Ready' : 'Off'} • BioCLIP {healthResult.data?.models_ready?.plant_bioclip_2_5 ? 'Ready' : 'Off'} • Skin {healthResult.data?.models_ready?.skin_densenet201_onnx ? 'Ready' : 'Off'}
                    </Text>
                    <Text style={[styles.backendDetail, { color: theme.sage }]}>
                      Datasets: {healthResult.data?.datasets_ready?.plant_species ?? 0} species • {healthResult.data?.datasets_ready?.monographs ?? 0} monographs • {healthResult.data?.datasets_ready?.skin_conditions ?? 0} skin • {healthResult.data?.datasets_ready?.symptom_records ?? 0} symptoms
                    </Text>
                    <Text style={[styles.backendDetail, { color: theme.sage }]}>
                      RAG: {healthResult.data?.models_ready?.hybrid_rag ? 'On' : 'Off'} • Gemini: {healthResult.data?.models_ready?.gemini_configured ? 'Configured' : 'Local fallback'}
                    </Text>
                    {Array.isArray(healthResult.data?.lan_urls) && healthResult.data.lan_urls.length > 0 ? (
                      <Text style={[styles.backendDetail, { color: theme.sage }]}>
                        Server LAN: {healthResult.data.lan_urls.join(', ')}
                      </Text>
                    ) : null}
                  </View>
                ) : (
                  <Text style={{ color: theme.redText, fontSize: 12, fontWeight: '700' }}>
                    Connection failed: {healthResult.error}
                  </Text>
                )}
              </View>
            )}
          </LiquidGlass>

          {/* Data & Reset */}
          <LiquidGlass level={2} borderRadius={22} contentStyle={{ padding: 16, gap: 10 }}>
            <View style={{ flexDirection: 'row', gap: 10 }}>
              <GlassPillButton
                variant="glass"
                title={t.profile.resetDefaults}
                onPress={resetSettings}
                style={{ flex: 1 }}
              />
              <GlassPillButton
                variant="glass"
                title={t.profile.clearHistory}
                onPress={handleClearData}
                style={{ flex: 1 }}
              />
            </View>
            <GlassPillButton
              variant="glass"
              title={t.profile.replayOnboarding}
              onPress={() => {
                updateSettings({ hasSeenWelcome: false });
                navigation.navigate('Home');
              }}
            />
          </LiquidGlass>

          <SafetyNoticeCard notice="AUSHIQ is an educational AI research decision-support tool. It provides traditional botanical references only, never clinical diagnoses or prescriptions." />
        </ScrollView>
      </SafeAreaView>
    </BotanicalCanvas>
  );
}

const styles = StyleSheet.create({
  scroll: {
    paddingHorizontal: 16,
    paddingBottom: 145,
    gap: 14,
  },
  sectionTitleRow: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 8,
  },
  secHeading: {
    fontSize: 16,
    fontWeight: '700',
  },
  subHint: {
    fontSize: 12,
    marginTop: 1,
  },
  rowGap: {
    flexDirection: 'row',
    gap: 8,
  },
  chip: {
    flex: 1,
    minHeight: 42,
    borderRadius: 999,
    borderWidth: 1,
    alignItems: 'center',
    justifyContent: 'center',
  },
  chipLabel: {
    fontSize: 13,
    fontWeight: '700',
  },
  themeCard: {
    flex: 1,
    minHeight: 62,
    borderRadius: 16,
    borderWidth: 1,
    alignItems: 'center',
    justifyContent: 'center',
    gap: 5,
    paddingHorizontal: 6,
  },
  backendMeta: {
    fontSize: 11,
    fontWeight: '600',
  },
  backendHint: {
    fontSize: 11,
    lineHeight: 16,
  },
  backendDetail: {
    fontSize: 11,
    lineHeight: 16,
  },
  urlInput: {
    borderWidth: 1,
    borderRadius: 14,
    paddingHorizontal: 12,
    paddingVertical: 10,
    fontSize: 13,
  },
  presetChip: {
    borderWidth: 1,
    borderRadius: 999,
    paddingHorizontal: 10,
    paddingVertical: 5,
  },
  presetChipText: {
    fontSize: 11,
    fontWeight: '600',
  },
  healthBox: {
    borderWidth: 1,
    borderRadius: 12,
    padding: 10,
  },
});
