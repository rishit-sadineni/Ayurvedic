import React, { useEffect, useState } from 'react';
import {
  ActivityIndicator,
  Image,
  Modal,
  Pressable,
  ScrollView,
  Share,
  StyleSheet,
  Text,
  View,
} from 'react-native';
import { SafeAreaView } from 'react-native-safe-area-context';
import { Ionicons } from '@expo/vector-icons';
import { COLORS } from '../theme/colors';
import { getPlantPhoto, HERO_BY_PLANT_ID } from '../assets/plantImages';
import { useSettings, useTheme } from '../context/SettingsContext';
import { fetchPlantDetail } from '../services/api';
import { GlassPillButton, LiquidGlass } from './LiquidGlass';
import BotanicalCanvas from './BotanicalCanvas';

function AccordionSection({ title, defaultOpen = false, children }) {
  const [open, setOpen] = useState(defaultOpen);
  return (
    <LiquidGlass level={2} borderRadius={22} contentStyle={{ padding: 14 }}>
      <Pressable onPress={() => setOpen((o) => !o)} style={styles.accordionHead}>
        <Text style={styles.accordionTitle}>{title}</Text>
        <Ionicons
          name={open ? 'chevron-up' : 'chevron-down'}
          size={18}
          color={COLORS.sage}
        />
      </Pressable>
      {open ? <View style={styles.accordionBody}>{children}</View> : null}
    </LiquidGlass>
  );
}

export default function PlantDetailModal({ plantId, visible, onClose, onAskAi, onCompare }) {
  const {
    settings,
    t,
    toggleFavorite,
    toggleSavedPlant,
    recordRecentPlant,
  } = useSettings();
  const { theme } = useTheme();

  const [detail, setDetail] = useState(null);
  const [loading, setLoading] = useState(false);
  const [loadError, setLoadError] = useState('');
  const [photoIdx, setPhotoIdx] = useState(0);

  const loadDetail = () => {
    if (!plantId) return;
    setLoading(true);
    setLoadError('');
    fetchPlantDetail(settings.apiBaseUrl, plantId)
      .then((res) => setDetail(res))
      .catch((err) => {
        setDetail(null);
        setLoadError(err?.message || 'Unable to load plant record from backend.');
      })
      .finally(() => setLoading(false));
  };

  useEffect(() => {
    if (!visible || !plantId) return;
    setPhotoIdx(0);
    recordRecentPlant(plantId);
    loadDetail();
  }, [visible, plantId, settings.apiBaseUrl]);

  const plant = detail?.plant;
  const gallery = [];
  if (HERO_BY_PLANT_ID[plantId]) gallery.push(HERO_BY_PLANT_ID[plantId]);
  if (plantId && plantId !== 'TURMERIC') gallery.push(getPlantPhoto(plantId, false));
  if (gallery.length === 0) gallery.push(getPlantPhoto('P001', true));

  const isFav = settings.favorites.includes(plantId);
  const isSaved = settings.savedPlants.includes(plantId);

  const handleShare = async () => {
    if (!plant) return;
    try {
      await Share.share({
        message: `${plant.commonName} (${plant.scientificName}) — Family: ${plant.family}\nAUSHIQ Botanical Reference (${plant.plantId})`,
      });
    } catch {
      // cancelled
    }
  };

  return (
    <Modal visible={visible} animationType="slide" onRequestClose={onClose}>
      <BotanicalCanvas>
        <SafeAreaView style={{ flex: 1 }} edges={['top', 'bottom']}>
          <View style={styles.topBar}>
            <Pressable
              onPress={onClose}
              style={[styles.topCircle, { backgroundColor: theme.surfaceSoft, borderColor: theme.glassBorder }]}
            >
              <Ionicons name="chevron-back" size={20} color={theme.ink} />
            </Pressable>
            <Text numberOfLines={1} style={[styles.topTitle, { color: theme.ink }]}>
              {plant?.commonName || 'Plant Profile'}
            </Text>
            <Pressable
              onPress={handleShare}
              style={[styles.topCircle, { backgroundColor: theme.surfaceSoft, borderColor: theme.glassBorder }]}
            >
              <Ionicons name="share-outline" size={18} color={theme.ink} />
            </Pressable>
          </View>

          {loading ? (
            <View style={styles.center}>
              <ActivityIndicator size="large" color={COLORS.lime} />
              <Text style={{ color: COLORS.sage, marginTop: 10 }}>{t.detail.loading}</Text>
            </View>
          ) : (
            <ScrollView contentContainerStyle={styles.scroll} showsVerticalScrollIndicator={false}>
              <LiquidGlass level={2} borderRadius={28} contentStyle={{ padding: 12 }}>
                <View style={styles.heroFrame}>
                  <Image source={gallery[photoIdx] || gallery[0]} style={styles.heroImg} />
                  <Pressable
                    onPress={() => toggleFavorite(plantId)}
                    style={styles.heartBtn}
                    accessibilityLabel="Favorite plant"
                  >
                    <Ionicons
                      name={isFav ? 'heart' : 'heart-outline'}
                      size={20}
                      color={isFav ? COLORS.lime : COLORS.ivory}
                    />
                  </Pressable>
                  <View style={styles.heroGlassOverlay}>
                    <Text style={styles.badgeText}>
                      {(plant?.plantId || plantId)} • {(plant?.family || 'Botanical').toUpperCase()} •{' '}
                      {(plant?.verificationStatus || 'unreviewed').toUpperCase()}
                    </Text>
                    <Text style={styles.plantTitle}>
                      {plant?.commonName || 'Medicinal Specimen'}
                    </Text>
                    <Text style={styles.plantSci}>
                      {plant?.scientificName || 'Verified Ayurvedic Botanical'}
                    </Text>
                  </View>
                </View>

                {gallery.length > 1 && (
                  <View style={styles.thumbRow}>
                    {gallery.map((src, i) => (
                      <Pressable
                        key={i}
                        onPress={() => setPhotoIdx(i)}
                        style={[
                          styles.thumbWrap,
                          photoIdx === i && { borderColor: COLORS.lime, borderWidth: 2 },
                        ]}
                      >
                        <Image source={src} style={styles.thumbImg} />
                      </Pressable>
                    ))}
                  </View>
                )}
              </LiquidGlass>

              {/* Multi-color Care Strip inside Plant Profile */}
              <View style={styles.careStrip}>
                <LiquidGlass level={2} borderRadius={18} style={{ flex: 1 }} contentStyle={styles.careMini}>
                  <Ionicons name="water" size={16} color={COLORS.water} />
                  <Text style={styles.careMiniTitle}>{t.detail.water}</Text>
                  <Text style={styles.careMiniSub}>{t.detail.waterSub}</Text>
                </LiquidGlass>
                <LiquidGlass level={2} borderRadius={18} style={{ flex: 1 }} contentStyle={styles.careMini}>
                  <Ionicons name="sunny" size={16} color={COLORS.sun} />
                  <Text style={styles.careMiniTitle}>{t.detail.light}</Text>
                  <Text style={styles.careMiniSub}>{t.detail.lightSub}</Text>
                </LiquidGlass>
                <LiquidGlass level={2} borderRadius={18} style={{ flex: 1 }} contentStyle={styles.careMini}>
                  <Ionicons name="thermometer" size={16} color={COLORS.sage} />
                  <Text style={styles.careMiniTitle}>{t.detail.temp}</Text>
                  <Text style={styles.careMiniSub}>{t.detail.tempSub}</Text>
                </LiquidGlass>
              </View>

              <View style={styles.actionRow}>
                <GlassPillButton
                  variant={isSaved ? 'pill-white' : 'glass'}
                  title={isSaved ? t.detail.saved : t.detail.save}
                  onPress={() => toggleSavedPlant(plantId)}
                  icon={
                    <Ionicons
                      name={isSaved ? 'checkmark' : 'bookmark-outline'}
                      size={16}
                      color={isSaved ? '#0E1F15' : COLORS.ivory}
                    />
                  }
                  style={{ flex: 1 }}
                />
                {onCompare && (
                  <GlassPillButton
                    variant="glass"
                    title={t.detail.compare}
                    onPress={() => onCompare(plantId)}
                    icon={<Ionicons name="git-compare-outline" size={16} color={COLORS.ivory} />}
                    style={{ flex: 1 }}
                  />
                )}
                {onAskAi && (
                  <GlassPillButton
                    variant="emerald"
                    title={t.detail.askAi}
                    onPress={() => onAskAi(plant?.commonName || plantId)}
                    icon={<Ionicons name="sparkles" size={16} color="#0E1F15" />}
                    style={{ flex: 1 }}
                  />
                )}
              </View>

              {loadError ? (
                <LiquidGlass level={2} borderRadius={18} style={{ borderColor: COLORS.redBorder }} contentStyle={{ padding: 14, gap: 8 }}>
                  <Text style={{ color: COLORS.redText, fontSize: 12 }}>{loadError}</Text>
                  <GlassPillButton variant="glass" title="Retry" onPress={loadDetail} style={{ minHeight: 36 }} />
                </LiquidGlass>
              ) : null}

              <View style={styles.sections}>
                <AccordionSection title={t.detail.classificationTitle} defaultOpen>
                  <Text style={styles.rowText}>
                    <Text style={styles.rowLabel}>{t.detail.scientificName}: </Text>
                    {plant?.scientificName || '—'}
                  </Text>
                  <Text style={styles.rowText}>
                    <Text style={styles.rowLabel}>{t.detail.botanicalFamily}: </Text>
                    {plant?.family || '—'}
                  </Text>
                  <Text style={styles.rowText}>
                    <Text style={styles.rowLabel}>{t.detail.partsUsed}: </Text>
                    {Array.isArray(plant?.partsUsed) && plant.partsUsed.length > 0
                      ? plant.partsUsed.join(', ')
                      : plant?.partUsed || '—'}
                  </Text>
                  <Text style={styles.rowText}>
                    <Text style={styles.rowLabel}>{t.detail.ayurvedicName}: </Text>
                    {plant?.ayurvedicName || '—'}
                  </Text>
                  <Text style={styles.rowText}>
                    <Text style={styles.rowLabel}>{t.detail.teluguSanskrit}: </Text>
                    {plant?.teluguName || '—'} / {plant?.sanskritName || '—'}
                  </Text>
                  {plant?.morphology && (
                    <Text style={styles.rowText}>
                      <Text style={styles.rowLabel}>{t.detail.leafMorphology}: </Text>
                      {[plant.morphology.shape, plant.morphology.margin, plant.morphology.texture || plant.morphology.color]
                        .filter(Boolean)
                        .join(', ') || '—'}
                    </Text>
                  )}
                </AccordionSection>

                <AccordionSection title={t.detail.traditionalTitle}>
                  {plant?.traditionalUses || plant?.medicinalUses ? (
                    <View style={{ gap: 6 }}>
                      {plant.traditionalUses ? (
                        <Text style={styles.bodyCopy}>{plant.traditionalUses}</Text>
                      ) : null}
                      {plant.medicinalUses && plant.medicinalUses !== plant.traditionalUses ? (
                        <Text style={styles.rowText}>
                          <Text style={styles.rowLabel}>Medicinal Uses: </Text>
                          {plant.medicinalUses}
                        </Text>
                      ) : null}
                      {plant.healthConditions ? (
                        <Text style={styles.rowText}>
                          <Text style={styles.rowLabel}>Associated Conditions: </Text>
                          {plant.healthConditions}
                        </Text>
                      ) : null}
                      {plant.preparationMethods ? (
                        <Text style={styles.rowText}>
                          <Text style={styles.rowLabel}>Preparation: </Text>
                          {plant.preparationMethods}
                        </Text>
                      ) : null}
                    </View>
                  ) : (
                    <Text style={styles.bodyCopy}>
                      No verified traditional usage text returned by the backend for this record.
                    </Text>
                  )}
                </AccordionSection>

                <AccordionSection title={t.detail.precautionsTitle}>
                  <View style={{ gap: 6 }}>
                    {plant?.contraindications ? (
                      <Text style={styles.rowText}>
                        <Text style={styles.rowLabel}>Contraindications: </Text>
                        {plant.contraindications}
                      </Text>
                    ) : null}
                    {plant?.sideEffects ? (
                      <Text style={styles.rowText}>
                        <Text style={styles.rowLabel}>Side Effects: </Text>
                        {plant.sideEffects}
                      </Text>
                    ) : null}
                    {plant?.drugInteractions ? (
                      <Text style={styles.rowText}>
                        <Text style={styles.rowLabel}>Interactions: </Text>
                        {plant.drugInteractions}
                      </Text>
                    ) : null}
                    {plant?.safetyWarnings ? (
                      <Text style={styles.bodyCopy}>{plant.safetyWarnings}</Text>
                    ) : (
                      <Text style={styles.bodyCopy}>
                        Botanical identity alone is not a medical prescription. Always consult a qualified practitioner before consuming herbal preparations.
                      </Text>
                    )}
                  </View>
                </AccordionSection>

                <AccordionSection title={t.detail.referencesTitle}>
                  <Text style={styles.bodyCopy}>
                    {plant?.sources
                      ? `Sources: ${plant.sources}\n`
                      : 'Sources: Returned from Rust Knowledge Base.\n'}
                    Record ID: {plant?.plantId || plantId}
                    {plant?.verificationStatus ? `\nStatus: ${plant.verificationStatus}` : ''}
                  </Text>
                </AccordionSection>
              </View>
            </ScrollView>
          )}
        </SafeAreaView>
      </BotanicalCanvas>
    </Modal>
  );
}

const styles = StyleSheet.create({
  topBar: {
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
    paddingHorizontal: 16,
    paddingVertical: 10,
  },
  topCircle: {
    width: 40,
    height: 40,
    borderRadius: 20,
    backgroundColor: 'rgba(24, 61, 40, 0.7)',
    borderWidth: 1,
    borderColor: 'rgba(220, 233, 197, 0.28)',
    alignItems: 'center',
    justifyContent: 'center',
  },
  topTitle: {
    flex: 1,
    textAlign: 'center',
    color: COLORS.ivory,
    fontSize: 17,
    fontWeight: '700',
    marginHorizontal: 10,
  },
  center: {
    flex: 1,
    alignItems: 'center',
    justifyContent: 'center',
  },
  scroll: {
    paddingHorizontal: 16,
    paddingBottom: 36,
    gap: 12,
  },
  heroFrame: {
    height: 290,
    borderRadius: 22,
    overflow: 'hidden',
    position: 'relative',
    backgroundColor: COLORS.bg,
  },
  heroImg: {
    width: '100%',
    height: '100%',
    resizeMode: 'cover',
  },
  heartBtn: {
    position: 'absolute',
    top: 12,
    right: 12,
    width: 42,
    height: 42,
    borderRadius: 21,
    backgroundColor: 'rgba(14, 31, 21, 0.78)',
    borderWidth: 1,
    borderColor: 'rgba(220, 233, 197, 0.28)',
    alignItems: 'center',
    justifyContent: 'center',
  },
  heroGlassOverlay: {
    position: 'absolute',
    left: 12,
    right: 12,
    bottom: 12,
    borderRadius: 18,
    padding: 14,
    backgroundColor: 'rgba(14, 31, 21, 0.86)',
    borderWidth: 1,
    borderColor: 'rgba(220, 233, 197, 0.28)',
  },
  badgeText: {
    color: COLORS.lime,
    fontSize: 10,
    fontWeight: '800',
    letterSpacing: 1,
  },
  plantTitle: {
    color: COLORS.ivory,
    fontSize: 22,
    fontWeight: '700',
    marginTop: 2,
  },
  plantSci: {
    color: COLORS.sage,
    fontSize: 13,
    fontStyle: 'italic',
  },
  thumbRow: {
    flexDirection: 'row',
    gap: 8,
    marginTop: 10,
  },
  thumbWrap: {
    width: 54,
    height: 54,
    borderRadius: 14,
    overflow: 'hidden',
    borderWidth: 1,
    borderColor: 'rgba(220, 233, 197, 0.28)',
  },
  thumbImg: {
    width: '100%',
    height: '100%',
  },
  careStrip: {
    flexDirection: 'row',
    gap: 8,
  },
  careMini: {
    padding: 10,
    alignItems: 'center',
    gap: 2,
  },
  careMiniTitle: {
    color: COLORS.ivory,
    fontSize: 11,
    fontWeight: '700',
    marginTop: 2,
  },
  careMiniSub: {
    color: COLORS.sage,
    fontSize: 10,
  },
  actionRow: {
    flexDirection: 'row',
    gap: 8,
  },
  sections: {
    gap: 10,
  },
  accordionHead: {
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
  },
  accordionTitle: {
    color: COLORS.ivory,
    fontSize: 15,
    fontWeight: '700',
  },
  accordionBody: {
    marginTop: 10,
    paddingTop: 10,
    borderTopWidth: 1,
    borderTopColor: 'rgba(220, 233, 197, 0.14)',
    gap: 6,
  },
  rowLabel: {
    color: COLORS.ivory,
    fontWeight: '700',
  },
  rowText: {
    color: COLORS.sage,
    fontSize: 13,
    lineHeight: 19,
  },
  bodyCopy: {
    color: COLORS.sage,
    fontSize: 13,
    lineHeight: 19,
  },
});
