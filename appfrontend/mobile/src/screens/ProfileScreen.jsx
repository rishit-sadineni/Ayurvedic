import React, { useEffect, useState } from 'react';
import {
  ActivityIndicator,
  Alert,
  Image,
  Modal,
  Pressable,
  ScrollView,
  Share,
  StyleSheet,
  Switch,
  Text,
  TextInput,
  View,
} from 'react-native';
import { SafeAreaView } from 'react-native-safe-area-context';
import AsyncStorage from '@react-native-async-storage/async-storage';
import { Ionicons } from '@expo/vector-icons';
import { COLORS } from '../theme/colors';
import { getPlantPhoto } from '../assets/plantImages';
import { useSettings } from '../context/SettingsContext';
import {
  ADB_REVERSE_API_URL,
  checkBackendHealth,
  DEFAULT_EXAMPLE_API_URL,
  fetchPlants,
  normalizeBaseUrl,
  resetChatSession,
  validateBackendUrl,
} from '../services/api';
import BotanicalCanvas from '../components/BotanicalCanvas';
import { GlassHeader, GlassPillButton, LiquidGlass } from '../components/LiquidGlass';
import PlantDetailModal from '../components/PlantDetailModal';
import SafetyNoticeCard from '../components/SafetyNoticeCard';

const LANGUAGES = [
  { id: 'en', label: 'English' },
  { id: 'te', label: 'తెలుగు' },
  { id: 'hi', label: 'हिन्दी' },
];

export default function ProfileScreen({ navigation, route }) {
  const {
    settings,
    t,
    reports,
    backendHealth,
    setBackendHealth,
    updateSettings,
    rotateConversationId,
    resetSettings,
    clearReports,
    setStagedAiPrompt,
    triggerHaptic,
  } = useSettings();

  const [subTab, setSubTab] = useState(route?.params?.initialTab || 'plants');
  const [plants, setPlants] = useState([]);
  const [detailPlantId, setDetailPlantId] = useState(null);

  const [editOpen, setEditOpen] = useState(false);
  const [nameDraft, setNameDraft] = useState(settings.userName);
  const [emailDraft, setEmailDraft] = useState(settings.userEmail);

  const [urlDraft, setUrlDraft] = useState(settings.apiBaseUrl);
  const [urlError, setUrlError] = useState('');
  const [urlSavedMsg, setUrlSavedMsg] = useState('');
  const [testing, setTesting] = useState(false);
  const [healthResult, setHealthResult] = useState(
    backendHealth ? { ok: true, data: backendHealth } : null
  );

  useEffect(() => {
    if (route?.params?.initialTab) setSubTab(route.params.initialTab);
  }, [route?.params?.initialTab]);

  useEffect(() => {
    setUrlDraft(settings.apiBaseUrl);
    setNameDraft(settings.userName);
    setEmailDraft(settings.userEmail);
  }, [settings.apiBaseUrl, settings.userName, settings.userEmail]);

  useEffect(() => {
    fetchPlants(settings.apiBaseUrl)
      .then((res) => {
        if (Array.isArray(res?.plants)) setPlants(res.plants);
      })
      .catch(() => {});
  }, [settings.apiBaseUrl]);

  const myPlantIds = Array.from(new Set([...settings.savedPlants, ...settings.favorites]));
  const myPlants = myPlantIds
    .map((id) => plants.find((p) => p.plantId === id) || { plantId: id, commonName: id, scientificName: 'DIMPSAR record' });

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

  return (
    <BotanicalCanvas>
      <SafeAreaView style={{ flex: 1 }} edges={['top']}>
        <GlassHeader
          title={t.profile.title}
          subtitle={t.brand}
          initials={initials}
          onBackPress={() => navigation.navigate('Home')}
        />

        <ScrollView
          contentContainerStyle={styles.scroll}
          showsVerticalScrollIndicator={false}
          keyboardShouldPersistTaps="handled"
        >
          {/* Explorer Profile Header Card */}
          <LiquidGlass level={2} borderRadius={26} contentStyle={{ padding: 16, gap: 12 }}>
            <View style={styles.profileTop}>
              <View style={styles.bigAvatar}>
                <Text style={styles.bigAvatarText}>{initials}</Text>
              </View>
              <View style={{ flex: 1 }}>
                <Text style={styles.userName}>{settings.userName}</Text>
                <Text style={styles.userEmail}>{settings.userEmail}</Text>
              </View>
              <GlassPillButton
                variant="emerald"
                title={t.profile.editBtn}
                onPress={() => setEditOpen(true)}
                style={{ minHeight: 38, paddingHorizontal: 14, paddingVertical: 6 }}
              />
            </View>
            <Text style={styles.localNote}>{t.profile.localNote}</Text>
          </LiquidGlass>

          {/* Subtabs: My Plants | Reports | Settings */}
          <LiquidGlass level={1} borderRadius={999} contentStyle={styles.subtabRow}>
            {[
              { id: 'plants', label: `${t.profile.tabPlants} (${myPlants.length})` },
              { id: 'reports', label: `${t.profile.tabReports} (${reports.length})` },
              { id: 'settings', label: t.profile.tabSettings },
            ].map((item) => {
              const active = subTab === item.id;
              return (
                <Pressable
                  key={item.id}
                  onPress={() => {
                    triggerHaptic('selection');
                    setSubTab(item.id);
                  }}
                  style={[styles.subtabBtn, active && styles.subtabBtnActive]}
                >
                  <Text
                    numberOfLines={1}
                    style={[styles.subtabLabel, { color: active ? '#0F1B0D' : COLORS.sage }]}
                  >
                    {item.label}
                  </Text>
                </Pressable>
              );
            })}
          </LiquidGlass>

          {/* MY PLANTS TAB */}
          {subTab === 'plants' && (
            <View style={{ gap: 10 }}>
              <Text style={styles.secHeading}>{t.profile.savedTitle}</Text>
              {myPlants.map((p) => (
                <LiquidGlass
                  key={p.plantId}
                  level={2}
                  interactive
                  borderRadius={20}
                  contentStyle={styles.plantRow}
                  onPress={() => setDetailPlantId(p.plantId)}
                >
                  <Image source={getPlantPhoto(p.plantId, false)} style={styles.plantThumb} />
                  <View style={{ flex: 1 }}>
                    <Text style={styles.plantName}>{p.commonName}</Text>
                    <Text style={styles.plantSci}>{p.scientificName}</Text>
                  </View>
                  <Ionicons name="chevron-forward" size={18} color={COLORS.lime} />
                </LiquidGlass>
              ))}
            </View>
          )}

          {/* REPORTS TAB */}
          {subTab === 'reports' && (
            <View style={{ gap: 10 }}>
              <Text style={styles.secHeading}>{t.profile.reportsTitle}</Text>
              {reports.length === 0 ? (
                <LiquidGlass level={1} borderRadius={22} contentStyle={{ padding: 16 }}>
                  <Text style={{ color: COLORS.sage, fontSize: 13 }}>{t.profile.noReports}</Text>
                </LiquidGlass>
              ) : (
                reports.map((rep) => (
                  <LiquidGlass
                    key={rep.id}
                    level={2}
                    borderRadius={22}
                    contentStyle={{ padding: 14, gap: 8 }}
                  >
                    <View style={styles.repTop}>
                      <Text style={styles.repMeta}>
                        {rep.type?.toUpperCase()} • {new Date(rep.createdAt).toLocaleString()}
                      </Text>
                      <View style={styles.repBadge}>
                        <Text style={styles.repBadgeText}>
                          {rep.mocked ? 'Mock Model' : 'Trained ML'}
                        </Text>
                      </View>
                    </View>
                    <Text style={styles.repTitle}>{rep.title}</Text>
                    {rep.summary ? (
                      <Text numberOfLines={2} style={styles.repSummary}>
                        {rep.summary}
                      </Text>
                    ) : null}
                    <View style={{ flexDirection: 'row', gap: 8, marginTop: 4 }}>
                      <GlassPillButton
                        variant="glass"
                        title={t.profile.share}
                        onPress={() =>
                          Share.share({
                            message: `AUSHIQ Report — ${rep.title} (${rep.type})\n${rep.summary || ''}`,
                          }).catch(() => {})
                        }
                        icon={<Ionicons name="share-outline" size={15} color={COLORS.ivory} />}
                        style={{ minHeight: 38, paddingHorizontal: 14, paddingVertical: 6 }}
                      />
                    </View>
                  </LiquidGlass>
                ))
              )}
            </View>
          )}

          {/* SETTINGS TAB */}
          {subTab === 'settings' && (
            <View style={{ gap: 12 }}>
              <LiquidGlass level={2} borderRadius={22} contentStyle={{ padding: 16, gap: 12 }}>
                <Text style={styles.secHeading}>{t.profile.languageTitle}</Text>
                <View style={{ flexDirection: 'row', gap: 8 }}>
                  {LANGUAGES.map((lang) => {
                    const active = settings.language === lang.id;
                    return (
                      <Pressable
                        key={lang.id}
                        onPress={() => {
                          triggerHaptic('selection');
                          updateSettings({ language: lang.id });
                        }}
                        style={[styles.langChip, active && styles.langChipActive]}
                      >
                        <Text
                          style={[
                            styles.langLabel,
                            { color: active ? '#0F1B0D' : COLORS.ivory },
                          ]}
                        >
                          {lang.label}
                        </Text>
                      </Pressable>
                    );
                  })}
                </View>
              </LiquidGlass>

              <LiquidGlass level={2} borderRadius={22} contentStyle={{ padding: 16, gap: 10 }}>
                <Text style={styles.secHeading}>{t.profile.backendTitle}</Text>
                <Text style={styles.backendMeta}>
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
                  placeholder="https://your-tunnel.trycloudflare.com/api"
                  placeholderTextColor={COLORS.muted}
                  style={[styles.urlInput, urlError && { borderColor: COLORS.redBorder }]}
                />
                {urlError ? (
                  <Text style={{ color: COLORS.redText, fontSize: 12 }}>{urlError}</Text>
                ) : null}
                {urlSavedMsg ? (
                  <Text style={{ color: COLORS.lime, fontSize: 12 }}>{urlSavedMsg}</Text>
                ) : null}

                <View style={{ flexDirection: 'row', flexWrap: 'wrap', gap: 6 }}>
                  <Pressable
                    onPress={() => {
                      setUrlDraft(ADB_REVERSE_API_URL);
                      setUrlError('');
                      setUrlSavedMsg('');
                    }}
                    style={styles.presetChip}
                  >
                    <Text style={styles.presetChipText}>USB (adb reverse)</Text>
                  </Pressable>
                  <Pressable
                    onPress={() => {
                      setUrlDraft(DEFAULT_EXAMPLE_API_URL);
                      setUrlError('');
                      setUrlSavedMsg('');
                    }}
                    style={styles.presetChip}
                  >
                    <Text style={styles.presetChipText}>Wi-Fi Example</Text>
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
                        <ActivityIndicator size="small" color="#0F1B0D" />
                      ) : (
                        <Ionicons name="pulse" size={16} color="#0F1B0D" />
                      )
                    }
                  />
                </View>

                <Text style={styles.backendHint}>
                  USB debugging: run `adb reverse tcp:8000 tcp:8000` and use http://127.0.0.1:8000/api. For Wi-Fi, replace with your PC LAN IPv4 address.
                </Text>

                {healthResult && (
                  <View
                    style={[
                      styles.healthBox,
                      {
                        borderColor: healthResult.ok ? COLORS.glassBorderStrong : COLORS.redBorder,
                      },
                    ]}
                  >
                    {healthResult.ok ? (
                      <View style={{ gap: 4 }}>
                        <Text style={{ color: COLORS.lime, fontSize: 12, fontWeight: '700' }}>
                          Connected • {healthResult.data?.backend || 'rust-axum'} v{healthResult.data?.version || '?'} ({healthResult.data?.database || 'sqlite'})
                        </Text>
                        <Text style={styles.backendDetail}>
                          Models: DomainNet {healthResult.data?.models_ready?.plant_domain_net ? 'Ready' : 'Off'} • BioCLIP {healthResult.data?.models_ready?.plant_bioclip_2_5 ? 'Ready' : 'Off'} • Skin {healthResult.data?.models_ready?.skin_densenet201_onnx ? 'Ready' : 'Off'}
                        </Text>
                        <Text style={styles.backendDetail}>
                          Datasets: {healthResult.data?.datasets_ready?.plant_species ?? 0} species • {healthResult.data?.datasets_ready?.monographs ?? 0} monographs • {healthResult.data?.datasets_ready?.skin_conditions ?? 0} skin • {healthResult.data?.datasets_ready?.symptom_records ?? 0} symptoms
                        </Text>
                        <Text style={styles.backendDetail}>
                          RAG: {healthResult.data?.models_ready?.hybrid_rag ? 'On' : 'Off'} • Gemini: {healthResult.data?.models_ready?.gemini_configured ? 'Configured' : 'Local fallback'}
                        </Text>
                        {Array.isArray(healthResult.data?.lan_urls) && healthResult.data.lan_urls.length > 0 ? (
                          <Text style={styles.backendDetail}>
                            Server LAN: {healthResult.data.lan_urls.join(', ')}
                          </Text>
                        ) : null}
                      </View>
                    ) : (
                      <Text style={{ color: COLORS.redText, fontSize: 12, fontWeight: '700' }}>
                        Connection failed: {healthResult.error}
                      </Text>
                    )}
                  </View>
                )}
              </LiquidGlass>

              <LiquidGlass level={2} borderRadius={22} contentStyle={{ padding: 16, gap: 12 }}>
                <Text style={styles.secHeading}>{t.profile.preferencesTitle}</Text>
                <View style={styles.switchRow}>
                  <Text style={styles.switchLabel}>{t.profile.showGradCam}</Text>
                  <Switch
                    value={settings.showGradCam}
                    onValueChange={(v) => updateSettings({ showGradCam: v })}
                    trackColor={{ false: '#CBD8C2', true: COLORS.emerald }}
                    thumbColor={COLORS.white}
                  />
                </View>
                <View style={styles.switchRow}>
                  <Text style={styles.switchLabel}>{t.profile.showXai}</Text>
                  <Switch
                    value={settings.showXaiDetails}
                    onValueChange={(v) => updateSettings({ showXaiDetails: v })}
                    trackColor={{ false: '#CBD8C2', true: COLORS.emerald }}
                    thumbColor={COLORS.white}
                  />
                </View>
                <View style={styles.switchRow}>
                  <Text style={styles.switchLabel}>{t.profile.haptics}</Text>
                  <Switch
                    value={settings.hapticsEnabled}
                    onValueChange={(v) => updateSettings({ hapticsEnabled: v })}
                    trackColor={{ false: '#CBD8C2', true: COLORS.emerald }}
                    thumbColor={COLORS.white}
                  />
                </View>

                <View style={{ flexDirection: 'row', gap: 10, marginTop: 4 }}>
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
              </LiquidGlass>

              <GlassPillButton
                variant="glass"
                title={t.profile.replayOnboarding}
                onPress={() => {
                  updateSettings({ hasSeenWelcome: false });
                  navigation.navigate('Home');
                }}
              />

              <SafetyNoticeCard notice="AUSHIQ (Nature Meets Intelligence) is an AI-Powered Ayurvedic Intelligence research decision-support tool. It provides traditional botanical references only, never clinical diagnoses or prescriptions." />
            </View>
          )}
        </ScrollView>

        {/* Edit Profile Modal */}
        <Modal
          visible={editOpen}
          transparent
          animationType="fade"
          onRequestClose={() => setEditOpen(false)}
        >
          <View style={styles.modalOverlay}>
            <LiquidGlass level={3} borderRadius={26} style={{ width: '90%' }} contentStyle={{ padding: 18, gap: 12 }}>
              <Text style={styles.secHeading}>{t.profile.editProfile}</Text>
              <TextInput
                value={nameDraft}
                onChangeText={setNameDraft}
                placeholder="Explorer Name"
                placeholderTextColor={COLORS.muted}
                style={styles.urlInput}
              />
              <TextInput
                value={emailDraft}
                onChangeText={setEmailDraft}
                placeholder="Email"
                placeholderTextColor={COLORS.muted}
                style={styles.urlInput}
              />
              <View style={{ flexDirection: 'row', gap: 10 }}>
                <GlassPillButton
                  variant="glass"
                  title={t.profile.cancel}
                  onPress={() => setEditOpen(false)}
                  style={{ flex: 1 }}
                />
                <GlassPillButton
                  variant="emerald"
                  title={t.profile.save}
                  onPress={() => {
                    updateSettings({
                      userName: nameDraft.trim() || 'Explorer',
                      userEmail: emailDraft.trim() || 'research@aushiq.ai',
                    });
                    setEditOpen(false);
                  }}
                  style={{ flex: 1 }}
                />
              </View>
            </LiquidGlass>
          </View>
        </Modal>

        <PlantDetailModal
          plantId={detailPlantId}
          visible={Boolean(detailPlantId)}
          onClose={() => setDetailPlantId(null)}
          onAskAi={(name) => {
            setDetailPlantId(null);
            setStagedAiPrompt(`Tell me about ${name} uses and precautions`);
            navigation.navigate('AI');
          }}
        />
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
  profileTop: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 12,
  },
  bigAvatar: {
    width: 54,
    height: 54,
    borderRadius: 27,
    backgroundColor: '#183D28',
    borderWidth: 1.5,
    borderColor: COLORS.lime,
    alignItems: 'center',
    justifyContent: 'center',
  },
  bigAvatarText: {
    color: COLORS.lime,
    fontSize: 18,
    fontWeight: '800',
  },
  userName: {
    color: COLORS.ivory,
    fontSize: 18,
    fontWeight: '700',
  },
  userEmail: {
    color: COLORS.sage,
    fontSize: 12,
  },
  localNote: {
    color: COLORS.sage,
    fontSize: 12,
    lineHeight: 18,
  },
  subtabRow: {
    flexDirection: 'row',
    padding: 4,
    gap: 4,
  },
  subtabBtn: {
    flex: 1,
    minHeight: 40,
    borderRadius: 999,
    alignItems: 'center',
    justifyContent: 'center',
    paddingHorizontal: 6,
  },
  subtabBtnActive: {
    backgroundColor: COLORS.lime,
  },
  subtabLabel: {
    fontSize: 12,
    fontWeight: '700',
  },
  secHeading: {
    color: COLORS.ivory,
    fontSize: 16,
    fontWeight: '700',
  },
  plantRow: {
    flexDirection: 'row',
    alignItems: 'center',
    padding: 10,
    gap: 12,
  },
  plantThumb: {
    width: 52,
    height: 52,
    borderRadius: 14,
  },
  plantName: {
    color: COLORS.ivory,
    fontSize: 15,
    fontWeight: '700',
  },
  plantSci: {
    color: COLORS.sage,
    fontSize: 12,
    fontStyle: 'italic',
  },
  repTop: {
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
    gap: 8,
  },
  repMeta: {
    color: COLORS.lime,
    fontSize: 10,
    fontWeight: '800',
    flex: 1,
  },
  repBadge: {
    backgroundColor: 'rgba(181, 244, 59, 0.2)',
    borderRadius: 999,
    paddingHorizontal: 10,
    paddingVertical: 3,
  },
  repBadgeText: {
    color: COLORS.lime,
    fontSize: 10,
    fontWeight: '700',
  },
  repTitle: {
    color: COLORS.ivory,
    fontSize: 16,
    fontWeight: '700',
  },
  repSummary: {
    color: COLORS.sage,
    fontSize: 12,
    lineHeight: 17,
  },
  langChip: {
    flex: 1,
    minHeight: 42,
    borderRadius: 999,
    backgroundColor: 'rgba(24, 61, 40, 0.65)',
    borderWidth: 1,
    borderColor: 'rgba(220, 233, 197, 0.24)',
    alignItems: 'center',
    justifyContent: 'center',
  },
  langChipActive: {
    backgroundColor: COLORS.lime,
    borderColor: COLORS.lime,
  },
  langLabel: {
    fontSize: 13,
    fontWeight: '700',
  },
  urlInput: {
    backgroundColor: 'rgba(14, 31, 21, 0.72)',
    borderWidth: 1,
    borderColor: 'rgba(220, 233, 197, 0.24)',
    borderRadius: 14,
    paddingHorizontal: 12,
    paddingVertical: 10,
    color: COLORS.ivory,
    fontSize: 13,
  },
  healthBox: {
    borderWidth: 1,
    borderRadius: 12,
    padding: 10,
    backgroundColor: 'rgba(14, 31, 21, 0.65)',
  },
  backendMeta: {
    color: COLORS.sage,
    fontSize: 11,
  },
  backendHint: {
    color: COLORS.muted,
    fontSize: 11,
    lineHeight: 16,
  },
  backendDetail: {
    color: COLORS.sage,
    fontSize: 11,
    lineHeight: 16,
  },
  presetChip: {
    backgroundColor: 'rgba(24, 61, 40, 0.65)',
    borderWidth: 1,
    borderColor: 'rgba(220, 233, 197, 0.24)',
    borderRadius: 999,
    paddingHorizontal: 10,
    paddingVertical: 5,
  },
  presetChipText: {
    color: COLORS.ivory,
    fontSize: 11,
    fontWeight: '600',
  },
  switchRow: {
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
  },
  switchLabel: {
    color: COLORS.ivory,
    fontSize: 13,
    fontWeight: '600',
  },
  modalOverlay: {
    flex: 1,
    backgroundColor: 'rgba(4, 12, 7, 0.72)',
    alignItems: 'center',
    justifyContent: 'center',
  },
});
