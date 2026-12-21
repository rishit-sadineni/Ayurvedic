import React, { useEffect, useRef, useState } from 'react';
import {
  Animated,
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
import { FEATURED_HERO_PLANTS, getPlantPhoto, HERO_IMAGES } from '../assets/plantImages';
import { useSettings, useTheme } from '../context/SettingsContext';
import { fetchPlants } from '../services/api';
import BotanicalCanvas from '../components/BotanicalCanvas';
import { GlassHeader, GlassPillButton, LiquidGlass } from '../components/LiquidGlass';
import PlantDetailModal from '../components/PlantDetailModal';

const ONBOARDING_IMAGES = [HERO_IMAGES.tulsi, HERO_IMAGES.neem, HERO_IMAGES.ashwagandha];

export default function HomeScreen({ navigation }) {
  const {
    settings,
    backendHealth,
    updateSettings,
    t,
    reports,
    toggleFavorite,
    toggleCareDone,
    triggerHaptic,
    setStagedAiPrompt,
  } = useSettings();
  const { theme } = useTheme();

  const [heroIdx, setHeroIdx] = useState(0);
  const [heroExpanded, setHeroExpanded] = useState(false);
  const [searchText, setSearchText] = useState('');
  const [discoverPlants, setDiscoverPlants] = useState([]);
  const [detailPlantId, setDetailPlantId] = useState(null);
  const [onboardStep, setOnboardStep] = useState(0);

  const floatAnim = useRef(new Animated.Value(0)).current;

  useEffect(() => {
    const loop = Animated.loop(
      Animated.sequence([
        Animated.timing(floatAnim, { toValue: -6, duration: 2400, useNativeDriver: true }),
        Animated.timing(floatAnim, { toValue: 0, duration: 2400, useNativeDriver: true }),
      ])
    );
    loop.start();
    return () => loop.stop();
  }, [floatAnim]);

  useEffect(() => {
    fetchPlants(settings.apiBaseUrl)
      .then((res) => {
        if (Array.isArray(res?.plants)) {
          setDiscoverPlants(res.plants.slice(0, 8));
        }
      })
      .catch(() => {
        setDiscoverPlants(
          FEATURED_HERO_PLANTS.filter((p) => p.id !== 'TURMERIC').map((p) => ({
            plantId: p.id,
            commonName: p.name,
            scientificName: p.scientific,
            family: p.family,
          }))
        );
      });
  }, [settings.apiBaseUrl]);

  const activeHero = FEATURED_HERO_PLANTS[heroIdx];
  const initials = (settings.userName || 'EX').slice(0, 2).toUpperCase();
  const carePending = (settings.careSchedule || []).filter((c) => !c.doneToday).length;
  const slide = {
    ...(t.onboarding?.slides?.[onboardStep] || {}),
    image: ONBOARDING_IMAGES[onboardStep],
  };

  const submitSearch = () => {
    navigation.navigate('Explore', { initialQuery: searchText.trim() });
  };

  return (
    <BotanicalCanvas>
      <SafeAreaView style={{ flex: 1 }} edges={['top']}>
        <GlassHeader
          isHome
          title={t.brand}
          subtitle={t.subtitle}
          initials={initials}
          avatarUri={settings.userAvatarUri}
          onSearchPress={() => navigation.navigate('Explore')}
          onProfilePress={() => navigation.navigate('Profile')}
        />

        <ScrollView
          contentContainerStyle={styles.scroll}
          showsVerticalScrollIndicator={false}
          keyboardShouldPersistTaps="handled"
        >
          {/* Welcome Headline + Screen 2 Multi-Color Metric Pills */}
          <View style={styles.heroCopy}>
            <Text style={[styles.kicker, { color: theme.lime }]}>
              {t.home.goodDay}, {(settings.userName || 'EXPLORER').toUpperCase()}
            </Text>
            <Text style={[styles.headline, { color: theme.ink }]}>{t.home.heroTitle}</Text>
            <Text style={[styles.subheadline, { color: theme.sage }]}>{t.home.heroSubtitle}</Text>

            <View style={styles.statsRow}>
              <LiquidGlass level={2} borderRadius={18} style={styles.statCard} contentStyle={styles.statInner}>
                <View style={[styles.statIconWrap, { backgroundColor: 'rgba(181, 244, 59, 0.2)' }]}>
                  <Ionicons name="leaf" size={16} color={COLORS.lime} />
                </View>
                <View>
                  <Text style={[styles.statValue, { color: theme.ink }]}>
                    {backendHealth?.datasets_ready?.plant_species ?? 40}
                  </Text>
                  <Text style={[styles.statLabel, { color: theme.sage }]}>{t.home.plantsLabel}</Text>
                </View>
              </LiquidGlass>

              <LiquidGlass level={2} borderRadius={18} style={styles.statCard} contentStyle={styles.statInner}>
                <View style={[styles.statIconWrap, { backgroundColor: 'rgba(112, 201, 245, 0.2)' }]}>
                  <Ionicons name="water" size={16} color={theme.water} />
                </View>
                <View>
                  <Text style={[styles.statValue, { color: theme.ink }]}>
                    {backendHealth?.datasets_ready?.symptom_classes ?? 74}
                  </Text>
                  <Text style={[styles.statLabel, { color: theme.sage }]}>{t.home.classesLabel}</Text>
                </View>
              </LiquidGlass>

              <LiquidGlass level={2} borderRadius={18} style={styles.statCard} contentStyle={styles.statInner}>
                <View style={[styles.statIconWrap, { backgroundColor: 'rgba(245, 201, 78, 0.2)' }]}>
                  <Ionicons name="calendar" size={16} color={theme.sun} />
                </View>
                <View>
                  <Text style={[styles.statValue, { color: theme.ink }]}>{carePending}</Text>
                  <Text style={[styles.statLabel, { color: theme.sage }]}>{t.home.remindersLabel}</Text>
                </View>
              </LiquidGlass>
            </View>
          </View>

          {/* Search Pill */}
          <LiquidGlass level={1} borderRadius={999} contentStyle={styles.searchRow}>
            <Ionicons name="search" size={18} color={COLORS.lime} />
            <TextInput
              value={searchText}
              onChangeText={setSearchText}
              onSubmitEditing={submitSearch}
              returnKeyType="search"
              placeholder={t.home.searchPlaceholder}
              placeholderTextColor={theme.muted}
              style={[styles.searchInput, { color: theme.ink }]}
            />
            {searchText.length > 0 && (
              <Pressable onPress={() => setSearchText('')} style={styles.clearBtn}>
                <Ionicons name="close-circle" size={18} color={COLORS.sage} />
              </Pressable>
            )}
          </LiquidGlass>

          {/* Hero Plant Switcher with Luminous Emerald Aura */}
          <LiquidGlass level={2} borderRadius={32} contentStyle={{ padding: 14 }}>
            <View style={styles.heroCardTop}>
              <View style={styles.heroBadge}>
                <Ionicons name="sparkles" size={12} color={COLORS.lime} />
                <Text style={styles.heroBadgeText}>
                  {t.home.heroBadges?.[activeHero.id] || activeHero.badge}
                </Text>
              </View>
              <Text style={[styles.heroFamily, { color: theme.sage }]}>{activeHero.family}</Text>
            </View>

            <View style={styles.heroStage}>
              <View pointerEvents="none" style={styles.heroHaloGlow} />
              <Animated.View style={[styles.heroPhotoWrap, { transform: [{ translateY: floatAnim }] }]}>
                <Image source={activeHero.image} style={styles.heroPhoto} />
                <View style={styles.heroOverlayPill}>
                  <View style={{ flex: 1 }}>
                    <Text style={styles.heroPlantName}>{activeHero.name}</Text>
                    <Text style={styles.heroPlantSci}>{activeHero.scientific}</Text>
                  </View>
                  <Pressable
                    onPress={() => {
                      if (activeHero.id !== 'TURMERIC') setDetailPlantId(activeHero.id);
                      else navigation.navigate('Explore');
                    }}
                    style={styles.heroArrowBtn}
                    accessibilityLabel={`Inspect ${activeHero.name}`}
                  >
                    <Ionicons
                      name="arrow-up"
                      size={18}
                      color="#0E1F15"
                      style={{ transform: [{ rotate: '45deg' }] }}
                    />
                  </Pressable>
                </View>
              </Animated.View>
            </View>

            <ScrollView
              horizontal
              showsHorizontalScrollIndicator={false}
              contentContainerStyle={styles.selectorRow}
            >
              {FEATURED_HERO_PLANTS.map((p, idx) => {
                const selected = idx === heroIdx;
                return (
                  <Pressable
                    key={p.id}
                    onPress={() => {
                      triggerHaptic('selection');
                      setHeroIdx(idx);
                    }}
                    style={[
                      styles.selectorPill,
                      {
                        backgroundColor: selected ? theme.ivory : theme.surfaceSoft,
                        borderColor: selected ? theme.lime : theme.glassBorder,
                      },
                    ]}
                  >
                    <Image source={p.thumb} style={styles.selectorThumb} />
                    <Text
                      style={[
                        styles.selectorLabel,
                        { color: selected ? theme.bg : theme.ink },
                      ]}
                    >
                      {p.name}
                    </Text>
                  </Pressable>
                );
              })}
            </ScrollView>

            {heroExpanded && (
              <View style={styles.heroExpandedBox}>
                <Text style={styles.heroNote}>{activeHero.note}</Text>
              </View>
            )}

            <View style={styles.heroFooterRow}>
              <Pressable onPress={() => setHeroExpanded((v) => !v)} style={styles.expandLink}>
                <Ionicons name="information-circle-outline" size={16} color={theme.lime} />
                <Text style={[styles.expandText, { color: theme.sage }]}>{t.home.botanicalInfo}</Text>
                <Ionicons
                  name={heroExpanded ? 'chevron-up' : 'chevron-down'}
                  size={14}
                  color={theme.sage}
                />
              </Pressable>

              <GlassPillButton
                variant="emerald"
                title={t.home.scanLeafBtn}
                onPress={() => navigation.navigate('Identify', { mode: 'plant' })}
              />
            </View>
          </LiquidGlass>

          {/* Discover Medicinal Plants Carousel */}
          <View>
            <View style={styles.sectionHeader}>
              <Text style={[styles.sectionTitle, { color: theme.ink }]}>{t.home.discoverTitle}</Text>
              <Pressable onPress={() => navigation.navigate('Explore')}>
                <Text style={[styles.seeAll, { color: theme.lime }]}>{t.home.seeAll} →</Text>
              </Pressable>
            </View>

            <ScrollView
              horizontal
              showsHorizontalScrollIndicator={false}
              contentContainerStyle={{ gap: 12, paddingRight: 8 }}
            >
              {discoverPlants.map((plant) => {
                const isFav = settings.favorites.includes(plant.plantId);
                return (
                  <LiquidGlass
                    key={plant.plantId}
                    level={2}
                    interactive
                    borderRadius={24}
                    style={{ width: 176 }}
                    contentStyle={{ padding: 10 }}
                    onPress={() => setDetailPlantId(plant.plantId)}
                  >
                    <View style={styles.carouselImgWrap}>
                      <Image
                        source={getPlantPhoto(plant.plantId, false)}
                        style={styles.carouselImg}
                      />
                      <Pressable
                        onPress={() => toggleFavorite(plant.plantId)}
                        style={styles.carouselHeart}
                      >
                        <Ionicons
                          name={isFav ? 'heart' : 'heart-outline'}
                          size={16}
                          color={isFav ? COLORS.lime : COLORS.ivory}
                        />
                      </Pressable>
                    </View>
                    <Text numberOfLines={1} style={[styles.carouselTitle, { color: theme.ink }]}>
                      {plant.commonName}
                    </Text>
                    <Text numberOfLines={1} style={[styles.carouselSci, { color: theme.sage }]}>
                      {plant.scientificName}
                    </Text>
                  </LiquidGlass>
                );
              })}
            </ScrollView>
          </View>

          {/* Smart Care Reminders Strip */}
          <View>
            <View style={styles.sectionHeader}>
              <Text style={styles.sectionTitle}>{t.home.careScheduleTitle}</Text>
              <Text style={{ color: COLORS.sun, fontSize: 12, fontWeight: '700' }}>
                {settings.careStreak || 1}-{t.home.dayStreak}
              </Text>
            </View>
            <View style={{ gap: 8 }}>
              {(settings.careSchedule || []).map((item) => {
                const isWater = item.task.includes('Water');
                const careCopy = t.home.careTasks?.[item.id];
                return (
                  <LiquidGlass
                    key={item.id}
                    level={2}
                    interactive
                    borderRadius={20}
                    contentStyle={styles.activityRow}
                    onPress={() => toggleCareDone(item.id)}
                  >
                    <View
                      style={[
                        styles.activityIcon,
                        {
                          backgroundColor: isWater
                            ? 'rgba(112, 201, 245, 0.2)'
                            : 'rgba(245, 201, 78, 0.2)',
                        },
                      ]}
                    >
                      <Ionicons
                        name={isWater ? 'water' : 'sunny'}
                        size={18}
                        color={isWater ? COLORS.water : COLORS.sun}
                      />
                    </View>
                    <View style={{ flex: 1 }}>
                      <Text numberOfLines={1} style={styles.activityTitle}>
                        {careCopy ? `${careCopy.plant} — ${careCopy.task}` : `${item.plantName} — ${item.task}`}
                      </Text>
                      <Text style={styles.activitySub}>{careCopy?.due || item.due}</Text>
                    </View>
                    <View
                      style={[
                        styles.checkCircle,
                        item.doneToday && { backgroundColor: COLORS.lime, borderColor: COLORS.lime },
                      ]}
                    >
                      <Ionicons
                        name="checkmark"
                        size={15}
                        color={item.doneToday ? '#0E1F15' : COLORS.sage}
                      />
                    </View>
                  </LiquidGlass>
                );
              })}
            </View>
          </View>

          {/* AI Botanical Insights */}
          <LiquidGlass level={4} borderRadius={24} contentStyle={{ padding: 16, gap: 6 }}>
            <View style={{ flexDirection: 'row', alignItems: 'center', gap: 6 }}>
              <Ionicons name="sparkles" size={14} color={COLORS.sun} />
              <Text style={styles.insightKicker}>{t.home.aiInsightsTitle}</Text>
            </View>
            <Text style={[styles.insightBody, { color: theme.ink }]}>{t.home.insightBody}</Text>
          </LiquidGlass>

          {/* Recent Activity */}
          <View>
            <Text style={[styles.sectionTitle, { color: theme.ink }]}>{t.home.recentActivityTitle}</Text>
            {reports.length === 0 ? (
              <LiquidGlass level={1} borderRadius={22} contentStyle={{ padding: 16 }}>
                <Text style={{ color: COLORS.muted, fontSize: 13 }}>{t.home.noActivity}</Text>
              </LiquidGlass>
            ) : (
              <View style={{ gap: 8 }}>
                {reports.slice(0, 3).map((rep) => (
                  <LiquidGlass
                    key={rep.id}
                    level={2}
                    interactive
                    borderRadius={20}
                    contentStyle={styles.activityRow}
                    onPress={() => navigation.navigate('Profile', { initialTab: 'reports' })}
                  >
                    <View style={styles.activityIcon}>
                      <Ionicons name="pulse" size={18} color={COLORS.lime} />
                    </View>
                    <View style={{ flex: 1 }}>
                      <Text numberOfLines={1} style={styles.activityTitle}>
                        {rep.title}
                      </Text>
                      <Text style={styles.activitySub}>{rep.type} Analysis</Text>
                    </View>
                    <Text style={styles.activityTime}>
                      {new Date(rep.createdAt).toLocaleTimeString([], {
                        hour: '2-digit',
                        minute: '2-digit',
                      })}
                    </Text>
                  </LiquidGlass>
                ))}
              </View>
            )}
          </View>
        </ScrollView>

        {/* Screen 1 Welcome Onboarding Modal */}
        <Modal
          visible={!settings.hasSeenWelcome}
          animationType="fade"
          onRequestClose={() => updateSettings({ hasSeenWelcome: true })}
        >
          <BotanicalCanvas>
            <SafeAreaView style={styles.onboardSafe} edges={['top', 'bottom']}>
              <View style={styles.onboardTop}>
                <View style={styles.onboardBadge}>
                  <Image
                    source={require('../../assets/ai-symbol-badge.png')}
                    style={{ width: 20, height: 20, borderRadius: 10 }}
                  />
                  <Text style={styles.onboardBadgeText}>AUSHIQ · {slide.badge}</Text>
                </View>
                <Pressable onPress={() => updateSettings({ hasSeenWelcome: true })}>
                  <Text style={styles.skipText}>{t.onboarding.skip}</Text>
                </Pressable>
              </View>

              <View style={styles.onboardCenter}>
                <View style={styles.onboardImgFrame}>
                  <Image source={slide.image} style={styles.onboardImg} />
                </View>
                <Text style={styles.onboardHeading}>
                  {slide.titlePrefix}
                  <Text style={{ color: COLORS.lime }}>{slide.accent}</Text>
                </Text>
                <Text style={styles.onboardSub}>{slide.sub}</Text>

                <View style={styles.dotRow}>
                  {ONBOARDING_IMAGES.map((_img, idx) => (
                    <Pressable
                      key={idx}
                      onPress={() => setOnboardStep(idx)}
                      style={[styles.dot, idx === onboardStep && styles.dotActive]}
                    />
                  ))}
                </View>
              </View>

              <Pressable
                onPress={() => {
                  triggerHaptic('selection');
                  if (onboardStep < ONBOARDING_IMAGES.length - 1) setOnboardStep((i) => i + 1);
                  else updateSettings({ hasSeenWelcome: true });
                }}
                style={styles.getStartedCapsule}
              >
                <View style={styles.getStartedArrow}>
                  <Ionicons name="arrow-forward" size={20} color="#0E1F15" />
                </View>
                <Text style={styles.getStartedText}>
                  {onboardStep < ONBOARDING_IMAGES.length - 1
                    ? t.onboarding.next
                    : t.onboarding.getStarted}
                </Text>
                <Text style={styles.getStartedChev}>›››</Text>
              </Pressable>
            </SafeAreaView>
          </BotanicalCanvas>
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
    gap: 16,
  },
  heroCopy: {
    gap: 6,
  },
  kicker: {
    color: COLORS.lime,
    fontSize: 11,
    fontWeight: '800',
    letterSpacing: 1.1,
  },
  headline: {
    color: COLORS.ivory,
    fontSize: 29,
    fontWeight: '700',
    lineHeight: 34,
    letterSpacing: -0.5,
  },
  subheadline: {
    color: COLORS.sage,
    fontSize: 13,
    lineHeight: 19,
  },
  statsRow: {
    flexDirection: 'row',
    gap: 8,
    marginTop: 6,
  },
  statCard: {
    flex: 1,
  },
  statInner: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 8,
    paddingHorizontal: 10,
    paddingVertical: 10,
  },
  statIconWrap: {
    width: 30,
    height: 30,
    borderRadius: 10,
    alignItems: 'center',
    justifyContent: 'center',
  },
  statValue: {
    color: COLORS.ivory,
    fontSize: 14,
    fontWeight: '800',
  },
  statLabel: {
    color: COLORS.sage,
    fontSize: 10,
    fontWeight: '600',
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
  clearBtn: {
    padding: 4,
  },
  heroCardTop: {
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
    marginBottom: 10,
  },
  heroBadge: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 6,
    backgroundColor: 'rgba(181, 244, 59, 0.14)',
    borderWidth: 1,
    borderColor: 'rgba(181, 244, 59, 0.35)',
    paddingHorizontal: 10,
    paddingVertical: 5,
    borderRadius: 999,
  },
  heroBadgeText: {
    color: COLORS.lime,
    fontSize: 11,
    fontWeight: '700',
  },
  heroFamily: {
    color: COLORS.sage,
    fontSize: 12,
    fontStyle: 'italic',
  },
  heroStage: {
    alignItems: 'center',
    justifyContent: 'center',
    position: 'relative',
  },
  heroHaloGlow: {
    position: 'absolute',
    width: 224,
    height: 224,
    borderRadius: 112,
    backgroundColor: 'rgba(181, 244, 59, 0.18)',
  },
  heroPhotoWrap: {
    width: '100%',
    height: 246,
    borderRadius: 24,
    overflow: 'hidden',
    position: 'relative',
    backgroundColor: COLORS.bg,
    borderWidth: 1,
    borderColor: 'rgba(220, 233, 197, 0.28)',
  },
  heroPhoto: {
    width: '100%',
    height: '100%',
    resizeMode: 'cover',
  },
  heroOverlayPill: {
    position: 'absolute',
    left: 10,
    right: 10,
    bottom: 10,
    borderRadius: 18,
    backgroundColor: 'rgba(14, 31, 21, 0.86)',
    borderWidth: 1,
    borderColor: 'rgba(220, 233, 197, 0.28)',
    paddingHorizontal: 14,
    paddingVertical: 10,
    flexDirection: 'row',
    alignItems: 'center',
    gap: 10,
  },
  heroPlantName: {
    color: COLORS.ivory,
    fontSize: 18,
    fontWeight: '700',
  },
  heroPlantSci: {
    color: COLORS.sage,
    fontSize: 12,
    fontStyle: 'italic',
  },
  heroArrowBtn: {
    width: 40,
    height: 40,
    borderRadius: 20,
    backgroundColor: COLORS.lime,
    alignItems: 'center',
    justifyContent: 'center',
  },
  selectorRow: {
    gap: 8,
    paddingTop: 12,
    paddingBottom: 4,
  },
  selectorPill: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 8,
    paddingHorizontal: 10,
    paddingVertical: 6,
    borderRadius: 999,
    backgroundColor: 'rgba(255, 255, 255, 0.08)',
    borderWidth: 1,
    borderColor: 'rgba(220, 233, 197, 0.2)',
  },
  selectorPillActive: {
    backgroundColor: COLORS.ivory,
    borderColor: COLORS.lime,
  },
  selectorThumb: {
    width: 24,
    height: 24,
    borderRadius: 12,
  },
  selectorLabel: {
    fontSize: 12,
    fontWeight: '700',
  },
  heroExpandedBox: {
    marginTop: 10,
    padding: 12,
    borderRadius: 16,
    backgroundColor: 'rgba(14, 31, 21, 0.6)',
    borderWidth: 1,
    borderColor: 'rgba(220, 233, 197, 0.16)',
  },
  heroNote: {
    color: COLORS.sage,
    fontSize: 12,
    lineHeight: 18,
  },
  heroFooterRow: {
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
    marginTop: 12,
  },
  expandLink: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 5,
    minHeight: 40,
  },
  expandText: {
    color: COLORS.sage,
    fontSize: 12,
    fontWeight: '700',
  },
  sectionHeader: {
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
    marginBottom: 10,
  },
  sectionTitle: {
    color: COLORS.ivory,
    fontSize: 17,
    fontWeight: '700',
    marginBottom: 10,
  },
  seeAll: {
    color: COLORS.lime,
    fontSize: 12,
    fontWeight: '700',
  },
  carouselImgWrap: {
    height: 124,
    borderRadius: 16,
    overflow: 'hidden',
    position: 'relative',
    marginBottom: 8,
  },
  carouselImg: {
    width: '100%',
    height: '100%',
  },
  carouselHeart: {
    position: 'absolute',
    top: 8,
    right: 8,
    width: 32,
    height: 32,
    borderRadius: 16,
    backgroundColor: 'rgba(14, 31, 21, 0.78)',
    alignItems: 'center',
    justifyContent: 'center',
  },
  carouselTitle: {
    color: COLORS.ivory,
    fontSize: 14,
    fontWeight: '700',
  },
  carouselSci: {
    color: COLORS.sage,
    fontSize: 11,
    fontStyle: 'italic',
  },
  insightKicker: {
    color: COLORS.sun,
    fontSize: 11,
    fontWeight: '800',
    letterSpacing: 1,
  },
  insightBody: {
    color: COLORS.ivory,
    fontSize: 13,
    lineHeight: 19,
  },
  activityRow: {
    flexDirection: 'row',
    alignItems: 'center',
    padding: 12,
    gap: 12,
  },
  activityIcon: {
    width: 38,
    height: 38,
    borderRadius: 19,
    backgroundColor: 'rgba(181, 244, 59, 0.16)',
    alignItems: 'center',
    justifyContent: 'center',
  },
  activityTitle: {
    color: COLORS.ivory,
    fontSize: 14,
    fontWeight: '700',
  },
  activitySub: {
    color: COLORS.sage,
    fontSize: 11,
  },
  activityTime: {
    color: COLORS.sage,
    fontSize: 11,
    fontWeight: '600',
  },
  checkCircle: {
    width: 30,
    height: 30,
    borderRadius: 15,
    borderWidth: 1.5,
    borderColor: 'rgba(220, 233, 197, 0.35)',
    alignItems: 'center',
    justifyContent: 'center',
  },
  onboardSafe: {
    flex: 1,
    paddingHorizontal: 22,
    paddingVertical: 16,
    justifyContent: 'space-between',
  },
  onboardTop: {
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
  },
  onboardBadge: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 6,
    backgroundColor: 'rgba(24, 61, 40, 0.72)',
    borderWidth: 1,
    borderColor: 'rgba(181, 244, 59, 0.35)',
    borderRadius: 999,
    paddingHorizontal: 12,
    paddingVertical: 6,
  },
  onboardBadgeText: {
    color: COLORS.sage,
    fontSize: 12,
    fontWeight: '700',
  },
  skipText: {
    color: COLORS.sage,
    fontSize: 13,
    fontWeight: '600',
  },
  onboardCenter: {
    alignItems: 'center',
  },
  onboardImgFrame: {
    width: 260,
    height: 290,
    borderRadius: 34,
    overflow: 'hidden',
    borderWidth: 1.5,
    borderColor: 'rgba(181, 244, 59, 0.4)',
    backgroundColor: '#122C1D',
    marginBottom: 24,
  },
  onboardImg: {
    width: '100%',
    height: '100%',
  },
  onboardHeading: {
    color: COLORS.ivory,
    fontSize: 28,
    fontWeight: '700',
    textAlign: 'center',
    lineHeight: 34,
  },
  onboardSub: {
    color: COLORS.sage,
    fontSize: 14,
    textAlign: 'center',
    lineHeight: 20,
    marginTop: 10,
    paddingHorizontal: 12,
  },
  dotRow: {
    flexDirection: 'row',
    gap: 8,
    marginTop: 18,
  },
  dot: {
    width: 8,
    height: 8,
    borderRadius: 4,
    backgroundColor: 'rgba(255, 255, 255, 0.3)',
  },
  dotActive: {
    width: 24,
    backgroundColor: COLORS.lime,
  },
  getStartedCapsule: {
    minHeight: 58,
    borderRadius: 999,
    backgroundColor: 'rgba(24, 61, 40, 0.85)',
    borderWidth: 1,
    borderColor: 'rgba(181, 244, 59, 0.4)',
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
    padding: 7,
    paddingRight: 20,
  },
  getStartedArrow: {
    width: 44,
    height: 44,
    borderRadius: 22,
    backgroundColor: COLORS.lime,
    alignItems: 'center',
    justifyContent: 'center',
  },
  getStartedText: {
    color: COLORS.ivory,
    fontSize: 15,
    fontWeight: '700',
  },
  getStartedChev: {
    color: COLORS.sage,
    fontSize: 18,
    fontWeight: '600',
  },
});
