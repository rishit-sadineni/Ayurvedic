import React, { useEffect, useMemo, useState } from 'react';
import {
  ActivityIndicator,
  Image,
  Modal,
  Pressable,
  ScrollView,
  StyleSheet,
  Text,
  TextInput,
  View,
} from 'react-native';
import { SafeAreaView } from 'react-native-safe-area-context';
import { Ionicons } from '@expo/vector-icons';
import { COLORS } from '../theme/colors';
import { getPlantPhoto } from '../assets/plantImages';
import { useSettings, useTheme } from '../context/SettingsContext';
import { fetchPlants } from '../services/api';
import BotanicalCanvas from '../components/BotanicalCanvas';
import { GlassHeader, GlassPillButton, LiquidGlass } from '../components/LiquidGlass';
import PlantDetailModal from '../components/PlantDetailModal';

export default function ExploreScreen({ navigation, route }) {
  const {
    settings,
    t,
    compareIds,
    toggleCompare,
    toggleFavorite,
    setStagedAiPrompt,
    triggerHaptic,
  } = useSettings();
  const { theme } = useTheme();

  const [plants, setPlants] = useState([]);
  const [loading, setLoading] = useState(true);
  const [loadError, setLoadError] = useState('');
  const [query, setQuery] = useState(route?.params?.initialQuery || '');
  const [selectedFamily, setSelectedFamily] = useState('ALL');
  const [detailPlantId, setDetailPlantId] = useState(null);
  const [compareOpen, setCompareOpen] = useState(false);

  useEffect(() => {
    if (route?.params?.initialQuery !== undefined) {
      setQuery(route.params.initialQuery);
    }
  }, [route?.params?.initialQuery]);

  const loadPlants = (searchTerm = '') => {
    setLoading(true);
    setLoadError('');
    fetchPlants(settings.apiBaseUrl, searchTerm, 120)
      .then((res) => {
        if (Array.isArray(res?.plants)) {
          setPlants(res.plants);
        } else {
          setPlants([]);
        }
      })
      .catch((err) => {
        setLoadError(err?.message || 'Unable to load plants from backend.');
      })
      .finally(() => setLoading(false));
  };

  useEffect(() => {
    const timer = setTimeout(() => {
      loadPlants(query.trim());
    }, 260);
    return () => clearTimeout(timer);
  }, [settings.apiBaseUrl, query]);

  const families = useMemo(() => {
    const uniq = Array.from(new Set(plants.map((p) => p.family).filter(Boolean))).sort();
    return ['ALL', ...uniq.slice(0, 8)];
  }, [plants]);

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    return plants.filter((p) => {
      const famOk = selectedFamily === 'ALL' || p.family === selectedFamily;
      if (!famOk) return false;
      if (!q) return true;
      return (
        p.commonName?.toLowerCase().includes(q) ||
        p.scientificName?.toLowerCase().includes(q) ||
        p.family?.toLowerCase().includes(q) ||
        p.plantId?.toLowerCase().includes(q)
      );
    });
  }, [plants, selectedFamily, query]);

  const comparedPlants = useMemo(
    () => compareIds.map((id) => plants.find((p) => p.plantId === id)).filter(Boolean),
    [compareIds, plants]
  );

  const initials = (settings.userName || 'EX').slice(0, 2).toUpperCase();

  return (
    <BotanicalCanvas>
      <SafeAreaView style={{ flex: 1 }} edges={['top']}>
        <GlassHeader
          title={t.explore.title}
          subtitle={`${plants.length} ${t.explore.speciesSuffix}`}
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
          {/* Search Input */}
          <LiquidGlass level={1} borderRadius={999} contentStyle={styles.searchRow}>
            <Ionicons name="search" size={18} color={COLORS.lime} />
            <TextInput
              value={query}
              onChangeText={setQuery}
              placeholder={t.explore.searchPlaceholder}
              placeholderTextColor={theme.muted}
              style={[styles.searchInput, { color: theme.ink }]}
            />
            {query.length > 0 && (
              <Pressable onPress={() => setQuery('')} style={{ padding: 4 }}>
                <Ionicons name="close-circle" size={18} color={COLORS.sage} />
              </Pressable>
            )}
          </LiquidGlass>

          {/* Family Chips */}
          <ScrollView
            horizontal
            showsHorizontalScrollIndicator={false}
            contentContainerStyle={styles.famRow}
          >
            {families.map((fam) => {
              const active = selectedFamily === fam;
              return (
                <Pressable
                  key={fam}
                  onPress={() => {
                    triggerHaptic('selection');
                    setSelectedFamily(fam);
                  }}
                  style={[
                    styles.famChip,
                    {
                      backgroundColor: active ? theme.lime : theme.surfaceSoft,
                      borderColor: active ? theme.lime : theme.glassBorder,
                    },
                  ]}
                >
                  <Text style={[styles.famText, { color: active ? theme.accentText : theme.ink }]}>
                    {fam === 'ALL' ? t.explore.allFamilies : fam}
                  </Text>
                </Pressable>
              );
            })}
          </ScrollView>

          {compareIds.length > 0 && (
            <LiquidGlass level={2} borderRadius={20} contentStyle={styles.compareBar}>
              <Text style={styles.compareBarText}>
                Compare: {compareIds.join(' vs ')}
              </Text>
              <GlassPillButton
                variant="emerald"
                title={`${t.explore.compare} (${compareIds.length})`}
                onPress={() => setCompareOpen(true)}
                style={{ minHeight: 38, paddingHorizontal: 14, paddingVertical: 6 }}
              />
            </LiquidGlass>
          )}

          {loadError ? (
            <LiquidGlass
              level={2}
              borderRadius={18}
              style={{ borderColor: COLORS.redBorder }}
              contentStyle={{ padding: 14, gap: 8 }}
            >
              <Text style={{ color: COLORS.redText, fontSize: 12 }}>{loadError}</Text>
              <View style={{ flexDirection: 'row', gap: 8 }}>
                <GlassPillButton
                  variant="glass"
                  title="Retry"
                  onPress={() => loadPlants(query.trim())}
                  style={{ flex: 1, minHeight: 36 }}
                />
                <GlassPillButton
                  variant="glass"
                  title="Backend Settings"
                  onPress={() => navigation.navigate('Profile', { initialTab: 'settings' })}
                  style={{ flex: 1.3, minHeight: 36 }}
                />
              </View>
            </LiquidGlass>
          ) : null}

          {loading ? (
            <View style={{ paddingVertical: 48, alignItems: 'center' }}>
              <ActivityIndicator size="large" color={COLORS.forest} />
            </View>
          ) : (
            <View style={styles.grid}>
              {filtered.map((plant) => {
                const isFav = settings.favorites.includes(plant.plantId);
                const isCompared = compareIds.includes(plant.plantId);
                return (
                  <LiquidGlass
                    key={plant.plantId}
                    level={2}
                    interactive
                    borderRadius={22}
                    style={styles.cardWrap}
                    contentStyle={{ padding: 9 }}
                    onPress={() => setDetailPlantId(plant.plantId)}
                  >
                    <View style={styles.cardImgBox}>
                      <Image
                        source={getPlantPhoto(plant.plantId, false)}
                        style={styles.cardImg}
                      />
                      <Pressable
                        onPress={() => toggleFavorite(plant.plantId)}
                        style={styles.cardHeart}
                      >
                        <Ionicons
                          name={isFav ? 'heart' : 'heart-outline'}
                          size={15}
                          color={isFav ? COLORS.lime : COLORS.ivory}
                        />
                      </Pressable>
                    </View>
                    <Text numberOfLines={1} style={[styles.cardTitle, { color: theme.ink }]}>
                      {plant.commonName}
                    </Text>
                    <Text numberOfLines={1} style={[styles.cardSci, { color: theme.sage }]}>
                      {plant.scientificName}
                    </Text>
                    <View style={styles.cardFooter}>
                      <Text numberOfLines={1} style={[styles.cardFamily, { color: theme.lime }]}>
                        {plant.family}
                      </Text>
                      <Pressable
                        onPress={() => toggleCompare(plant.plantId)}
                        style={[styles.comparePill, isCompared && styles.comparePillActive]}
                      >
                        <Ionicons
                          name="git-compare-outline"
                          size={12}
                          color={isCompared ? '#0F1B0D' : COLORS.sage}
                        />
                      </Pressable>
                    </View>
                  </LiquidGlass>
                );
              })}
            </View>
          )}
        </ScrollView>

        {/* Side-by-Side Compare Modal */}
        <Modal
          visible={compareOpen}
          animationType="slide"
          transparent
          onRequestClose={() => setCompareOpen(false)}
        >
          <View style={styles.modalBackdrop}>
            <LiquidGlass level={3} borderRadius={28} style={styles.modalSheet} contentStyle={{ padding: 18 }}>
              <View style={styles.modalHead}>
                <Text style={styles.modalTitle}>{t.explore.compareTitle}</Text>
                <Pressable onPress={() => setCompareOpen(false)} style={styles.closeModalBtn}>
                  <Ionicons name="close" size={20} color={COLORS.dark} />
                </Pressable>
              </View>
              <View style={styles.compareRow}>
                {comparedPlants.map((p) => (
                  <View key={p.plantId} style={styles.compareCol}>
                    <Image
                      source={getPlantPhoto(p.plantId, false)}
                      style={styles.compareImg}
                    />
                    <Text style={styles.compareName}>{p.commonName}</Text>
                    <Text style={styles.compareSci}>{p.scientificName}</Text>
                    <Text style={styles.compareMeta}>
                      <Text style={{ fontWeight: '700', color: COLORS.ivory }}>{t.explore.family}: </Text>
                      {p.family}
                    </Text>
                    <Text style={styles.compareMeta}>
                      <Text style={{ fontWeight: '700', color: COLORS.ivory }}>{t.explore.shape}: </Text>
                      {p.morphology?.shape || '—'}
                    </Text>
                    <Text style={styles.compareMeta}>
                      <Text style={{ fontWeight: '700', color: COLORS.ivory }}>Margin: </Text>
                      {p.morphology?.margin || '—'}
                    </Text>
                    <Text style={styles.compareMeta}>
                      <Text style={{ fontWeight: '700', color: COLORS.ivory }}>Texture: </Text>
                      {p.morphology?.texture || '—'}
                    </Text>
                    <Text style={styles.compareMeta}>
                      <Text style={{ fontWeight: '700', color: COLORS.ivory }}>Status: </Text>
                      {p.verificationStatus || '—'}
                    </Text>
                  </View>
                ))}
              </View>
            </LiquidGlass>
          </View>
        </Modal>

        <PlantDetailModal
          plantId={detailPlantId}
          visible={Boolean(detailPlantId)}
          onClose={() => setDetailPlantId(null)}
          onCompare={(id) => {
            toggleCompare(id);
            setDetailPlantId(null);
            setCompareOpen(true);
          }}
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
    gap: 12,
  },
  searchRow: {
    flexDirection: 'row',
    alignItems: 'center',
    paddingHorizontal: 16,
    minHeight: 48,
    gap: 10,
  },
  searchInput: {
    flex: 1,
    color: COLORS.ivory,
    fontSize: 14,
  },
  famRow: {
    gap: 8,
    paddingVertical: 2,
  },
  famChip: {
    paddingHorizontal: 14,
    paddingVertical: 8,
    borderRadius: 999,
    backgroundColor: 'rgba(24, 61, 40, 0.65)',
    borderWidth: 1,
    borderColor: 'rgba(220, 233, 197, 0.24)',
  },
  famChipActive: {
    backgroundColor: COLORS.lime,
    borderColor: COLORS.lime,
  },
  famText: {
    fontSize: 12,
    fontWeight: '700',
  },
  compareBar: {
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
    paddingHorizontal: 14,
    paddingVertical: 10,
    gap: 8,
  },
  compareBarText: {
    color: COLORS.ivory,
    fontSize: 12,
    fontWeight: '700',
    flex: 1,
  },
  grid: {
    flexDirection: 'row',
    flexWrap: 'wrap',
    justifyContent: 'space-between',
    gap: 10,
  },
  cardWrap: {
    width: '48%',
  },
  cardImgBox: {
    height: 118,
    borderRadius: 15,
    overflow: 'hidden',
    position: 'relative',
    marginBottom: 8,
  },
  cardImg: {
    width: '100%',
    height: '100%',
  },
  cardHeart: {
    position: 'absolute',
    top: 6,
    right: 6,
    width: 30,
    height: 30,
    borderRadius: 15,
    backgroundColor: 'rgba(14, 31, 21, 0.82)',
    alignItems: 'center',
    justifyContent: 'center',
  },
  cardTitle: {
    color: COLORS.ivory,
    fontSize: 14,
    fontWeight: '700',
  },
  cardSci: {
    color: COLORS.sage,
    fontSize: 11,
    fontStyle: 'italic',
  },
  cardFooter: {
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
    marginTop: 6,
  },
  cardFamily: {
    color: COLORS.lime,
    fontSize: 10,
    fontWeight: '700',
    flex: 1,
  },
  comparePill: {
    width: 28,
    height: 24,
    borderRadius: 12,
    backgroundColor: 'rgba(255, 255, 255, 0.1)',
    alignItems: 'center',
    justifyContent: 'center',
  },
  comparePillActive: {
    backgroundColor: COLORS.lime,
  },
  modalBackdrop: {
    flex: 1,
    backgroundColor: 'rgba(4, 12, 7, 0.7)',
    justifyContent: 'flex-end',
  },
  modalSheet: {
    borderBottomLeftRadius: 0,
    borderBottomRightRadius: 0,
  },
  modalHead: {
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
    marginBottom: 14,
  },
  modalTitle: {
    color: COLORS.ivory,
    fontSize: 18,
    fontWeight: '700',
  },
  closeModalBtn: {
    width: 36,
    height: 36,
    borderRadius: 18,
    backgroundColor: 'rgba(255, 255, 255, 0.12)',
    alignItems: 'center',
    justifyContent: 'center',
  },
  compareRow: {
    flexDirection: 'row',
    gap: 10,
  },
  compareCol: {
    flex: 1,
    backgroundColor: 'rgba(14, 31, 21, 0.72)',
    borderRadius: 18,
    padding: 10,
    borderWidth: 1,
    borderColor: 'rgba(220, 233, 197, 0.22)',
    gap: 4,
  },
  compareImg: {
    width: '100%',
    height: 92,
    borderRadius: 12,
    marginBottom: 4,
  },
  compareName: {
    color: COLORS.ivory,
    fontSize: 14,
    fontWeight: '700',
  },
  compareSci: {
    color: COLORS.sage,
    fontSize: 11,
    fontStyle: 'italic',
    marginBottom: 4,
  },
  compareMeta: {
    color: COLORS.sage,
    fontSize: 11,
  },
});
