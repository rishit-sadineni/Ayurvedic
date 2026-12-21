import React, { useEffect, useState } from 'react';
import {
  Image,
  Modal,
  Pressable,
  ScrollView,
  Share,
  StyleSheet,
  Text,
  TextInput,
  View,
} from 'react-native';
import { SafeAreaView } from 'react-native-safe-area-context';
import * as ImagePicker from 'expo-image-picker';
import { Ionicons } from '@expo/vector-icons';
import { getPlantPhoto } from '../assets/plantImages';
import { useSettings, useTheme } from '../context/SettingsContext';
import { fetchPlants } from '../services/api';
import BotanicalCanvas from '../components/BotanicalCanvas';
import { GlassHeader, GlassPillButton, LiquidGlass } from '../components/LiquidGlass';
import PlantDetailModal from '../components/PlantDetailModal';

export default function ProfileScreen({ navigation, route }) {
  const {
    settings,
    t,
    reports,
    updateSettings,
    setStagedAiPrompt,
    triggerHaptic,
  } = useSettings();
  const { theme } = useTheme();

  const [subTab, setSubTab] = useState(
    route?.params?.initialTab === 'reports' ? 'reports' : 'plants'
  );
  const [plants, setPlants] = useState([]);
  const [detailPlantId, setDetailPlantId] = useState(null);

  const [editOpen, setEditOpen] = useState(false);
  const [nameDraft, setNameDraft] = useState(settings.userName);
  const [emailDraft, setEmailDraft] = useState(settings.userEmail);
  const [avatarDraft, setAvatarDraft] = useState(settings.userAvatarUri || null);

  useEffect(() => {
    if (route?.params?.initialTab === 'reports' || route?.params?.initialTab === 'plants') {
      setSubTab(route.params.initialTab);
    } else if (route?.params?.initialTab === 'settings') {
      navigation.navigate('Settings');
    }
  }, [route?.params?.initialTab, navigation]);

  useEffect(() => {
    setNameDraft(settings.userName);
    setEmailDraft(settings.userEmail);
    setAvatarDraft(settings.userAvatarUri || null);
  }, [settings.userName, settings.userEmail, settings.userAvatarUri]);

  useEffect(() => {
    fetchPlants(settings.apiBaseUrl, '', 120)
      .then((res) => {
        if (Array.isArray(res?.plants)) setPlants(res.plants);
      })
      .catch(() => {});
  }, [settings.apiBaseUrl]);

  const myPlantIds = Array.from(new Set([...settings.savedPlants, ...settings.favorites]));
  const myPlants = myPlantIds.map(
    (id) =>
      plants.find((p) => p.plantId === id) || {
        plantId: id,
        commonName: id,
        scientificName: 'Botanical record',
      }
  );

  const pickAvatar = async () => {
    const perm = await ImagePicker.requestMediaLibraryPermissionsAsync();
    if (!perm.granted) return;
    const picked = await ImagePicker.launchImageLibraryAsync({
      mediaTypes: ['images'],
      quality: 0.7,
      allowsEditing: true,
      aspect: [1, 1],
    });
    if (!picked.canceled && picked.assets?.[0]?.uri) {
      setAvatarDraft(picked.assets[0].uri);
    }
  };

  const initials = (settings.userName || 'EX').slice(0, 2).toUpperCase();

  return (
    <BotanicalCanvas>
      <SafeAreaView style={{ flex: 1 }} edges={['top']}>
        <GlassHeader
          title={t.profile.title}
          subtitle={t.brand}
          initials={initials}
          avatarUri={settings.userAvatarUri}
          onBackPress={() => navigation.goBack?.() || navigation.navigate('Home')}
        />

        <ScrollView
          contentContainerStyle={styles.scroll}
          showsVerticalScrollIndicator={false}
          keyboardShouldPersistTaps="handled"
        >
          {/* Profile Information Card */}
          <LiquidGlass level={2} borderRadius={26} contentStyle={{ padding: 18, gap: 14 }}>
            <View style={styles.profileTop}>
              <View
                style={[
                  styles.bigAvatar,
                  { backgroundColor: theme.dark, borderColor: theme.lime },
                ]}
              >
                {settings.userAvatarUri ? (
                  <Image source={{ uri: settings.userAvatarUri }} style={styles.bigAvatarImg} />
                ) : (
                  <Text style={[styles.bigAvatarText, { color: theme.lime }]}>{initials}</Text>
                )}
              </View>
              <View style={{ flex: 1, gap: 2 }}>
                <Text style={[styles.userName, { color: theme.ink }]}>{settings.userName}</Text>
                {settings.userEmail ? (
                  <Text style={[styles.userEmail, { color: theme.sage }]}>
                    {settings.userEmail}
                  </Text>
                ) : null}
                <View
                  style={[
                    styles.typeBadge,
                    { backgroundColor: theme.surfaceSoft, borderColor: theme.glassBorder },
                  ]}
                >
                  <Ionicons name="shield-outline" size={11} color={theme.lime} />
                  <Text style={[styles.typeBadgeText, { color: theme.lime }]}>
                    Local Profile (On-Device)
                  </Text>
                </View>
              </View>
            </View>

            <View style={{ flexDirection: 'row', gap: 10 }}>
              <GlassPillButton
                variant="emerald"
                title={t.profile.editProfile}
                onPress={() => setEditOpen(true)}
                icon={<Ionicons name="create-outline" size={16} color={theme.accentText} />}
                style={{ flex: 1 }}
              />
              <GlassPillButton
                variant="glass"
                title={t.profile.tabSettings}
                onPress={() => navigation.navigate('Settings')}
                icon={<Ionicons name="settings-outline" size={16} color={theme.ink} />}
                style={{ flex: 1 }}
              />
            </View>

            <Text style={[styles.localNote, { color: theme.muted }]}>{t.profile.localNote}</Text>
          </LiquidGlass>

          {/* Subtabs: My Plants | Reports */}
          <LiquidGlass level={1} borderRadius={999} contentStyle={styles.subtabRow}>
            {[
              { id: 'plants', label: `${t.profile.tabPlants} (${myPlants.length})` },
              { id: 'reports', label: `${t.profile.tabReports} (${reports.length})` },
            ].map((item) => {
              const active = subTab === item.id;
              return (
                <Pressable
                  key={item.id}
                  onPress={() => {
                    triggerHaptic('selection');
                    setSubTab(item.id);
                  }}
                  style={[
                    styles.subtabBtn,
                    active && { backgroundColor: theme.lime },
                  ]}
                >
                  <Text
                    numberOfLines={1}
                    style={[
                      styles.subtabLabel,
                      { color: active ? theme.accentText : theme.sage },
                    ]}
                  >
                    {item.label}
                  </Text>
                </Pressable>
              );
            })}
          </LiquidGlass>

          {/* MY PLANTS */}
          {subTab === 'plants' && (
            <View style={{ gap: 10 }}>
              <Text style={[styles.secHeading, { color: theme.ink }]}>{t.profile.savedTitle}</Text>
              {myPlants.length === 0 ? (
                <LiquidGlass level={1} borderRadius={22} contentStyle={{ padding: 16 }}>
                  <Text style={{ color: theme.muted, fontSize: 13 }}>
                    No saved plants yet. Save any plant from Identify or Explore.
                  </Text>
                </LiquidGlass>
              ) : (
                myPlants.map((p) => (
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
                      <Text style={[styles.plantName, { color: theme.ink }]}>{p.commonName}</Text>
                      <Text style={[styles.plantSci, { color: theme.sage }]}>
                        {p.scientificName}
                      </Text>
                    </View>
                    <Ionicons name="chevron-forward" size={18} color={theme.lime} />
                  </LiquidGlass>
                ))
              )}
            </View>
          )}

          {/* REPORTS */}
          {subTab === 'reports' && (
            <View style={{ gap: 10 }}>
              <Text style={[styles.secHeading, { color: theme.ink }]}>
                {t.profile.reportsTitle}
              </Text>
              {reports.length === 0 ? (
                <LiquidGlass level={1} borderRadius={22} contentStyle={{ padding: 16 }}>
                  <Text style={{ color: theme.muted, fontSize: 13 }}>{t.profile.noReports}</Text>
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
                      <Text style={[styles.repMeta, { color: theme.lime }]}>
                        {rep.type?.toUpperCase()} • {new Date(rep.createdAt).toLocaleString()}
                      </Text>
                      <View
                        style={[
                          styles.repBadge,
                          { backgroundColor: theme.surfaceSoft },
                        ]}
                      >
                        <Text style={[styles.repBadgeText, { color: theme.lime }]}>
                          {rep.mocked ? 'Mock Model' : 'Real AI'}
                        </Text>
                      </View>
                    </View>
                    <Text style={[styles.repTitle, { color: theme.ink }]}>{rep.title}</Text>
                    {rep.summary ? (
                      <Text numberOfLines={2} style={[styles.repSummary, { color: theme.sage }]}>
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
                        icon={<Ionicons name="share-outline" size={15} color={theme.ink} />}
                        style={{ minHeight: 38, paddingHorizontal: 14, paddingVertical: 6 }}
                      />
                    </View>
                  </LiquidGlass>
                ))
              )}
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
            <LiquidGlass
              level={3}
              borderRadius={26}
              style={{ width: '90%' }}
              contentStyle={{ padding: 18, gap: 12 }}
            >
              <Text style={[styles.secHeading, { color: theme.ink }]}>
                {t.profile.editProfile}
              </Text>

              <View style={{ flexDirection: 'row', alignItems: 'center', gap: 12 }}>
                <Pressable
                  onPress={pickAvatar}
                  style={[
                    styles.editAvatar,
                    { backgroundColor: theme.dark, borderColor: theme.lime },
                  ]}
                >
                  {avatarDraft ? (
                    <Image source={{ uri: avatarDraft }} style={styles.bigAvatarImg} />
                  ) : (
                    <Ionicons name="camera-outline" size={22} color={theme.lime} />
                  )}
                </Pressable>
                <View style={{ flex: 1, gap: 6 }}>
                  <GlassPillButton
                    variant="glass"
                    title={avatarDraft ? 'Change Photo' : 'Choose Avatar'}
                    onPress={pickAvatar}
                    style={{ minHeight: 38 }}
                  />
                  {avatarDraft ? (
                    <Pressable onPress={() => setAvatarDraft(null)}>
                      <Text style={{ color: theme.muted, fontSize: 12, textAlign: 'center' }}>
                        Remove Photo
                      </Text>
                    </Pressable>
                  ) : null}
                </View>
              </View>

              <TextInput
                value={nameDraft}
                onChangeText={setNameDraft}
                placeholder="Display Name"
                placeholderTextColor={theme.muted}
                style={[
                  styles.input,
                  {
                    color: theme.ink,
                    backgroundColor: theme.inputBg,
                    borderColor: theme.glassBorder,
                  },
                ]}
              />
              <TextInput
                value={emailDraft}
                onChangeText={setEmailDraft}
                placeholder="Email"
                autoCapitalize="none"
                keyboardType="email-address"
                placeholderTextColor={theme.muted}
                style={[
                  styles.input,
                  {
                    color: theme.ink,
                    backgroundColor: theme.inputBg,
                    borderColor: theme.glassBorder,
                  },
                ]}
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
                  onPress={async () => {
                    await updateSettings({
                      userName: nameDraft.trim() || 'Explorer',
                      userEmail: emailDraft.trim(),
                      userAvatarUri: avatarDraft || null,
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
    gap: 14,
  },
  bigAvatar: {
    width: 68,
    height: 68,
    borderRadius: 34,
    borderWidth: 2,
    overflow: 'hidden',
    alignItems: 'center',
    justifyContent: 'center',
  },
  bigAvatarImg: {
    width: '100%',
    height: '100%',
  },
  bigAvatarText: {
    fontSize: 22,
    fontWeight: '800',
  },
  editAvatar: {
    width: 64,
    height: 64,
    borderRadius: 32,
    borderWidth: 1.5,
    overflow: 'hidden',
    alignItems: 'center',
    justifyContent: 'center',
  },
  userName: {
    fontSize: 20,
    fontWeight: '700',
  },
  userEmail: {
    fontSize: 13,
  },
  typeBadge: {
    alignSelf: 'flex-start',
    flexDirection: 'row',
    alignItems: 'center',
    gap: 5,
    borderWidth: 1,
    borderRadius: 999,
    paddingHorizontal: 9,
    paddingVertical: 3,
    marginTop: 4,
  },
  typeBadgeText: {
    fontSize: 10,
    fontWeight: '700',
  },
  localNote: {
    fontSize: 12,
    lineHeight: 17,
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
  subtabLabel: {
    fontSize: 12,
    fontWeight: '700',
  },
  secHeading: {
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
    fontSize: 15,
    fontWeight: '700',
  },
  plantSci: {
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
    fontSize: 10,
    fontWeight: '800',
    flex: 1,
  },
  repBadge: {
    borderRadius: 999,
    paddingHorizontal: 10,
    paddingVertical: 3,
  },
  repBadgeText: {
    fontSize: 10,
    fontWeight: '700',
  },
  repTitle: {
    fontSize: 16,
    fontWeight: '700',
  },
  repSummary: {
    fontSize: 12,
    lineHeight: 17,
  },
  input: {
    borderWidth: 1,
    borderRadius: 14,
    paddingHorizontal: 12,
    paddingVertical: 10,
    fontSize: 13,
  },
  modalOverlay: {
    flex: 1,
    backgroundColor: 'rgba(4, 12, 7, 0.72)',
    alignItems: 'center',
    justifyContent: 'center',
  },
});
