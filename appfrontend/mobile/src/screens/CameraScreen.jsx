import React, { useEffect, useRef, useState } from 'react';
import {
  ActivityIndicator,
  Animated,
  Image,
  Pressable,
  ScrollView,
  StyleSheet,
  Text,
  View,
} from 'react-native';
import { SafeAreaView } from 'react-native-safe-area-context';
import { CameraView, useCameraPermissions } from 'expo-camera';
import * as ImagePicker from 'expo-image-picker';
import { Ionicons } from '@expo/vector-icons';
import { COLORS } from '../theme/colors';
import { getPlantPhoto, HERO_IMAGES } from '../assets/plantImages';
import { useSettings } from '../context/SettingsContext';
import { analyzePlantPhoto, analyzeSkinPhoto } from '../services/api';
import BotanicalCanvas from '../components/BotanicalCanvas';
import { GlassHeader, GlassPillButton, LiquidGlass } from '../components/LiquidGlass';
import SafetyNoticeCard from '../components/SafetyNoticeCard';
import PlantDetailModal from '../components/PlantDetailModal';

const FLASH_CYCLE = ['off', 'on', 'auto'];

export default function CameraScreen({ navigation, route }) {
  const {
    settings,
    t,
    addReport,
    toggleSavedPlant,
    setStagedAttachment,
    setStagedAiPrompt,
    triggerHaptic,
  } = useSettings();

  const [permission, requestPermission] = useCameraPermissions();
  const cameraRef = useRef(null);

  const initialMode =
    route?.params?.mode === 'skin' || settings.defaultScanMode === 'skin'
      ? 'skin'
      : 'plant';

  const [mode, setMode] = useState(initialMode);
  const [facing, setFacing] = useState('back');
  const [flashIdx, setFlashIdx] = useState(0);
  const [cameraOpen, setCameraOpen] = useState(false);
  const [showTips, setShowTips] = useState(false);

  const [capturedUri, setCapturedUri] = useState(null);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState('');
  const [result, setResult] = useState(null);
  const [detailPlantId, setDetailPlantId] = useState(null);

  const scanBeam = useRef(new Animated.Value(20)).current;

  useEffect(() => {
    const m = route?.params?.mode;
    if (m === 'skin' || m === 'plant') {
      setMode(m);
    }
  }, [route?.params?.mode]);

  useEffect(() => {
    const duration = loading ? 900 : 2100;
    const loop = Animated.loop(
      Animated.sequence([
        Animated.timing(scanBeam, { toValue: 225, duration, useNativeDriver: true }),
        Animated.timing(scanBeam, { toValue: 20, duration, useNativeDriver: true }),
      ])
    );
    loop.start();
    return () => loop.stop();
  }, [loading, scanBeam]);

  const flashMode = FLASH_CYCLE[flashIdx];
  const initials = (settings.userName || 'EX').slice(0, 2).toUpperCase();

  const handlePhotoAnalysis = async (uri, scanType) => {
    setLoading(true);
    setError('');
    setResult(null);
    try {
      const lang = settings.language || settings.chatLanguage || 'en';
      const data =
        scanType === 'skin'
          ? await analyzeSkinPhoto(settings.apiBaseUrl, uri, lang)
          : await analyzePlantPhoto(settings.apiBaseUrl, uri, lang);
      setResult(data);

      const top =
        scanType === 'skin'
          ? data?.symptomIdentification?.skinAnalysis?.predictions?.[0]?.condition_label ||
            data?.symptomIdentification?.skinAnalysis?.predictions?.[0]?.condition_name
          : data?.plantIdentification?.topPredictions?.[0]?.common_name;

      addReport({
        type: scanType === 'skin' ? 'Skin' : 'Plant',
        title: top || `${scanType} Scan`,
        mocked: Boolean(
          scanType === 'skin'
            ? data?.symptomIdentification?.skinAnalysis?.isMock
            : data?.plantIdentification?.isMock
        ),
        summary:
          (data?.explainableAi?.rationaleSteps || data?.explanation?.reasoningSteps || [])
            .map((s) => s.explanation)
            .join(' ') ||
          data?.disclaimer ||
          '',
      });
    } catch (err) {
      setError(`${err.message}\nAPI: ${settings.apiBaseUrl}`);
    } finally {
      setLoading(false);
    }
  };

  const handleTakePhoto = async () => {
    if (!cameraOpen) {
      if (!permission?.granted) {
        const res = await requestPermission();
        if (!res.granted) {
          setError('Camera permission denied. You can still upload from Library.');
          return;
        }
      }
      setCameraOpen(true);
      return;
    }
    if (!cameraRef.current || loading) return;
    try {
      triggerHaptic('selection');
      const photo = await cameraRef.current.takePictureAsync({ quality: 0.85 });
      if (photo?.uri) {
        setCapturedUri(photo.uri);
        setCameraOpen(false);
        await handlePhotoAnalysis(photo.uri, mode);
      }
    } catch (err) {
      setError(err.message || 'Camera capture failed.');
    }
  };

  const handlePickGallery = async () => {
    setError('');
    const perm = await ImagePicker.requestMediaLibraryPermissionsAsync();
    if (!perm.granted) {
      setError('Library permission is required to upload photos.');
      return;
    }
    const picked = await ImagePicker.launchImageLibraryAsync({
      mediaTypes: ['images'],
      quality: 0.85,
      preferredAssetRepresentationMode:
        ImagePicker.UIImagePickerPreferredAssetRepresentationMode?.Compatible ?? 'compatible',
    });
    if (!picked.canceled && picked.assets?.[0]?.uri) {
      const uri = picked.assets[0].uri;
      setCapturedUri(uri);
      setCameraOpen(false);
      await handlePhotoAnalysis(uri, mode);
    }
  };

  const plantPreds = result?.plantIdentification?.topPredictions || [];
  const skinPreds = result?.symptomIdentification?.skinAnalysis?.predictions || [];
  const topPlant = plantPreds[0];
  const isMocked = Boolean(
    mode === 'skin'
      ? result?.symptomIdentification?.skinAnalysis?.isMock
      : result?.plantIdentification?.isMock
  );
  const reasoningList =
    result?.explainableAi?.rationaleSteps || result?.explanation?.reasoningSteps || [];
  const reasoningCopy = reasoningList.map((s) => s.explanation).join('\n\n');
  const gradcamObj =
    result?.plantIdentification?.gradcam || result?.symptomIdentification?.skinAnalysis?.gradcam;
  const gradcamUrl = gradcamObj?.heatmap_preview_data_url || '';
  const isRasterGradcam =
    gradcamUrl.startsWith('data:image/png') || gradcamUrl.startsWith('data:image/jpeg');

  return (
    <BotanicalCanvas>
      <SafeAreaView style={{ flex: 1 }} edges={['top']}>
        <GlassHeader
          title={t.identify.title}
          subtitle={t.identify.subtitle}
          initials={initials}
          onBackPress={() => navigation.navigate('Home')}
          onProfilePress={() => navigation.navigate('Profile')}
        />

        <ScrollView
          contentContainerStyle={styles.scroll}
          showsVerticalScrollIndicator={false}
          keyboardShouldPersistTaps="handled"
        >
          {/* 2-Mode Visual Switcher: Leaf Scan | Skin Scan */}
          <LiquidGlass level={1} borderRadius={999} contentStyle={styles.modeRow}>
            {[
              { id: 'plant', label: t.identify.modePlant, icon: 'leaf-outline' },
              { id: 'skin', label: t.identify.modeSkin, icon: 'scan-outline' },
            ].map((item) => {
              const active = mode === item.id;
              return (
                <Pressable
                  key={item.id}
                  onPress={() => {
                    triggerHaptic('selection');
                    if (item.id !== mode) {
                      setCapturedUri(null);
                    }
                    setMode(item.id);
                    setResult(null);
                    setError('');
                    setCameraOpen(false);
                  }}
                  style={[styles.modePill, active && styles.modePillActive]}
                >
                  <Ionicons
                    name={item.icon}
                    size={15}
                    color={active ? '#0E1F15' : COLORS.sage}
                  />
                  <Text
                    numberOfLines={1}
                    style={[
                      styles.modeLabel,
                      { color: active ? '#0E1F15' : COLORS.sage },
                    ]}
                  >
                    {item.label}
                  </Text>
                </Pressable>
              );
            })}
          </LiquidGlass>

          {/* Reference Screen 3 Deep Botanical Scanner */}
          <LiquidGlass level={2} borderRadius={28} contentStyle={{ padding: 12 }}>
            <View style={styles.scanFrame}>
              {cameraOpen ? (
                <CameraView
                  ref={cameraRef}
                  style={styles.previewMedia}
                  facing={facing}
                  flash={facing === 'back' ? flashMode : 'off'}
                  enableTorch={facing === 'back' && flashMode === 'on'}
                />
              ) : capturedUri ? (
                <Image source={{ uri: capturedUri }} style={styles.previewMedia} />
              ) : mode === 'plant' ? (
                <Image
                  source={HERO_IMAGES.tulsi}
                  style={styles.previewMedia}
                />
              ) : (
                <View style={styles.skinGuideWrap}>
                  <View style={styles.skinReticleOuter}>
                    <View style={styles.skinReticleInner}>
                      <Ionicons name="scan-outline" size={32} color={COLORS.lime} />
                    </View>
                  </View>
                  <Text style={styles.skinGuideTitle}>{t.identify.skinGuideTitle}</Text>
                  <Text style={styles.skinGuideSub}>{t.identify.skinGuideSub}</Text>
                </View>
              )}

              <View pointerEvents="none" style={styles.brackets}>
                <View style={[styles.corner, styles.cornerTL]} />
                <View style={[styles.corner, styles.cornerTR]} />
                <View style={[styles.corner, styles.cornerBL]} />
                <View style={[styles.corner, styles.cornerBR]} />
              </View>

              {cameraOpen && (
                <View style={styles.camControls}>
                  {facing === 'back' && (
                    <Pressable
                      onPress={() => {
                        triggerHaptic('selection');
                        setFlashIdx((i) => (i + 1) % FLASH_CYCLE.length);
                      }}
                      hitSlop={8}
                      accessibilityLabel={`Camera flash ${flashMode}`}
                      style={[
                        styles.camCtrlPill,
                        flashMode !== 'off' && {
                          borderColor: COLORS.lime,
                          backgroundColor: 'rgba(36, 122, 66, 0.85)',
                        },
                      ]}
                    >
                      <Ionicons
                        name={flashMode === 'off' ? 'flash-off-outline' : 'flash'}
                        size={15}
                        color={flashMode !== 'off' ? COLORS.lime : COLORS.ivory}
                      />
                      <Text
                        style={[
                          styles.camCtrlText,
                          flashMode !== 'off' && { color: COLORS.lime },
                        ]}
                      >
                        {flashMode.toUpperCase()}
                      </Text>
                    </Pressable>
                  )}
                  <Pressable
                    onPress={() => {
                      triggerHaptic('selection');
                      setFacing((f) => {
                        const next = f === 'back' ? 'front' : 'back';
                        if (next === 'front') setFlashIdx(0);
                        return next;
                      });
                    }}
                    hitSlop={8}
                    accessibilityLabel="Flip camera"
                    style={styles.camCtrlPill}
                  >
                    <Ionicons name="camera-reverse-outline" size={16} color={COLORS.ivory} />
                  </Pressable>
                </View>
              )}

              {(!result || loading) && (
                <Animated.View
                  pointerEvents="none"
                  style={[styles.scanLaserWrap, { transform: [{ translateY: scanBeam }] }]}
                >
                  <View style={styles.scanLaserLine} />
                  <View style={styles.scanLaserGlow} />
                </Animated.View>
              )}

              {!loading && (topPlant || skinPreds[0]) && (
                <View style={styles.floatingResult}>
                  <Image
                    source={
                      topPlant
                        ? getPlantPhoto(topPlant.plant_id, false)
                        : capturedUri
                          ? { uri: capturedUri }
                          : HERO_IMAGES.tulsi
                    }
                    style={styles.floatingThumb}
                  />
                  <View style={{ flex: 1 }}>
                    <View style={{ flexDirection: 'row', alignItems: 'center', gap: 6 }}>
                      <Text numberOfLines={1} style={styles.floatingName}>
                        {topPlant
                          ? topPlant.common_name
                          : skinPreds[0].condition_label || skinPreds[0].condition_name}
                      </Text>
                      <View style={styles.confBadge}>
                        <Text style={styles.confBadgeText}>
                          ✓ {Math.round((topPlant?.confidence ?? skinPreds[0]?.confidence ?? 0) * 100)}%
                        </Text>
                      </View>
                    </View>
                    <Text numberOfLines={1} style={styles.floatingMeta}>
                      {topPlant ? topPlant.scientific_name : skinPreds[0].condition_id}
                    </Text>
                  </View>
                  {topPlant?.plant_id && (
                    <Pressable
                      onPress={() => setDetailPlantId(topPlant.plant_id)}
                      style={styles.floatingArrow}
                    >
                      <Ionicons name="chevron-forward" size={18} color={COLORS.lime} />
                    </Pressable>
                  )}
                </View>
              )}
            </View>

            <View style={styles.shutterBar}>
              <Pressable onPress={handlePickGallery} style={styles.sideAction}>
                <View style={styles.sideCircle}>
                  <Ionicons name="images-outline" size={20} color={COLORS.ivory} />
                </View>
                <Text style={styles.sideLabel}>{t.identify.library}</Text>
              </Pressable>

              <Pressable
                onPress={handleTakePhoto}
                disabled={loading}
                style={styles.shutterBtn}
                accessibilityLabel="Capture or open camera"
              >
                {loading ? (
                  <ActivityIndicator color="#0E1F15" />
                ) : (
                  <Ionicons
                    name={cameraOpen ? 'aperture' : 'camera'}
                    size={26}
                    color="#0E1F15"
                  />
                )}
              </Pressable>

              <Pressable
                onPress={() => {
                  if (capturedUri || result || cameraOpen) {
                    setCapturedUri(null);
                    setResult(null);
                    setCameraOpen(false);
                  } else {
                    setShowTips((v) => !v);
                  }
                }}
                style={styles.sideAction}
              >
                <View style={styles.sideCircle}>
                  <Ionicons
                    name={capturedUri || result || cameraOpen ? 'refresh' : 'bulb-outline'}
                    size={20}
                    color={capturedUri || result || cameraOpen ? COLORS.ivory : COLORS.sun}
                  />
                </View>
                <Text style={styles.sideLabel}>
                  {capturedUri || result || cameraOpen ? t.identify.retake : t.identify.tips}
                </Text>
              </Pressable>
            </View>

            {showTips && !capturedUri && !result && (
              <View style={styles.tipsBanner}>
                <Text style={styles.tipsText}>
                  {mode === 'plant' ? t.identify.leafTip : t.identify.skinTip}
                </Text>
              </View>
            )}
          </LiquidGlass>

          {/* Reference Screen 3 Color-Coded 3-Tile Strip (#70C9F5 Water / #F5C94E Sun / #DCE9C5 Temp) */}
          <View style={styles.traitGrid}>
            <LiquidGlass level={2} borderRadius={20} style={{ flex: 1 }} contentStyle={styles.traitTile}>
              <View style={[styles.traitIcon, { backgroundColor: 'rgba(112, 201, 245, 0.2)' }]}>
                <Ionicons name="water" size={16} color={COLORS.water} />
              </View>
              <Text numberOfLines={1} style={styles.traitTitle}>
                {mode === 'skin' ? t.identify.skinModelLabel : t.identify.waterLabel}
              </Text>
              <Text numberOfLines={1} style={styles.traitSub}>
                {mode === 'skin' ? t.identify.skinModelSub : t.identify.waterSub}
              </Text>
            </LiquidGlass>

            <LiquidGlass level={2} borderRadius={20} style={{ flex: 1 }} contentStyle={styles.traitTile}>
              <View style={[styles.traitIcon, { backgroundColor: 'rgba(245, 201, 78, 0.2)' }]}>
                <Ionicons name="sunny" size={16} color={COLORS.sun} />
              </View>
              <Text numberOfLines={1} style={styles.traitTitle}>{t.identify.lightLabel}</Text>
              <Text numberOfLines={1} style={styles.traitSub}>{t.identify.lightSub}</Text>
            </LiquidGlass>

            <LiquidGlass level={2} borderRadius={20} style={{ flex: 1 }} contentStyle={styles.traitTile}>
              <View style={[styles.traitIcon, { backgroundColor: 'rgba(220, 233, 197, 0.16)' }]}>
                <Ionicons name="thermometer" size={16} color={COLORS.sage} />
              </View>
              <Text numberOfLines={1} style={styles.traitTitle}>{t.identify.tempLabel}</Text>
              <Text numberOfLines={1} style={styles.traitSub}>{t.identify.tempSub}</Text>
            </LiquidGlass>
          </View>

          {error ? (
            <LiquidGlass
              level={2}
              borderRadius={18}
              style={{ borderColor: COLORS.redBorder }}
              contentStyle={{ padding: 14 }}
            >
              <Text style={{ color: COLORS.redText, fontSize: 13 }}>{error}</Text>
            </LiquidGlass>
          ) : null}

          {/* Detailed Predictions Card */}
          {result && (
            <LiquidGlass level={2} borderRadius={24} contentStyle={{ padding: 16, gap: 12 }}>
              <View style={styles.resultHead}>
                <Text style={styles.panelTitle}>{t.identify.analysisResults}</Text>
                <View style={styles.badgeTag}>
                  <Text style={styles.badgeTagText}>
                    {isMocked ? t.identify.mockModel : t.identify.trainedModel}
                  </Text>
                </View>
              </View>

              {result?.oodWarning ? (
                <View style={[styles.xaiBox, { borderColor: COLORS.redBorder || 'rgba(245,201,78,0.45)' }]}>
                  <Text style={[styles.xaiTitle, { color: COLORS.sun }]}>Domain & Confidence Notice</Text>
                  <Text style={styles.xaiCopy}>{result.oodWarning}</Text>
                </View>
              ) : null}

              {(mode === 'skin' ? skinPreds : plantPreds).map((item, idx) => (
                <View key={idx} style={styles.predCard}>
                  <View style={styles.predRow}>
                    <Text style={styles.predName}>
                      {item.common_name || item.condition_label || item.condition_name}
                    </Text>
                    <Text style={styles.predConf}>
                      {Math.round((item.confidence || 0) * 100)}%
                    </Text>
                  </View>
                  <Text style={styles.predSub}>
                    {[item.scientific_name || item.condition_id, item.plant_id].filter(Boolean).join(' · ')}
                  </Text>
                  {(item.ayurvedic_name || item.telugu_name || item.sanskrit_name) ? (
                    <Text style={[styles.predSub, { marginTop: 2 }]}>
                      {[
                        item.sanskrit_name && `Sanskrit: ${item.sanskrit_name}`,
                        item.telugu_name && `Telugu: ${item.telugu_name}`,
                      ]
                        .filter(Boolean)
                        .join(' · ')}
                    </Text>
                  ) : null}
                  {item.morphology?.shape ? (
                    <Text style={[styles.predSub, { marginTop: 2 }]}>
                      Morphology: {item.morphology.shape}{item.morphology.margin ? `, ${item.morphology.margin}` : ''}
                    </Text>
                  ) : null}
                </View>
              ))}

              {settings.showXaiDetails && reasoningCopy ? (
                <View style={styles.xaiBox}>
                  <Text style={styles.xaiTitle}>Explainable Reasoning</Text>
                  <Text style={styles.xaiCopy}>{reasoningCopy}</Text>
                </View>
              ) : null}

              {settings.showGradCam && gradcamObj?.summary ? (
                <View style={styles.xaiBox}>
                  <Text style={styles.xaiTitle}>Grad-CAM Visual Attention</Text>
                  {isRasterGradcam ? (
                    <Image
                      source={{ uri: gradcamUrl }}
                      style={{ height: 160, borderRadius: 14, marginTop: 6 }}
                      resizeMode="contain"
                    />
                  ) : (
                    <Text style={styles.xaiCopy}>{gradcamObj.summary}</Text>
                  )}
                </View>
              ) : null}

              <SafetyNoticeCard
                notice={
                  isMocked
                    ? 'Phase 2 vision weights training pending — displaying placeholder mock output. Educational reference only.'
                    : result?.disclaimer
                }
              />

              <View style={{ flexDirection: 'row', gap: 10 }}>
                {topPlant?.plant_id && (
                  <GlassPillButton
                    variant="glass"
                    title={
                      settings.savedPlants.includes(topPlant.plant_id)
                        ? t.identify.saved
                        : t.identify.savePlant
                    }
                    onPress={() => toggleSavedPlant(topPlant.plant_id)}
                    style={{ flex: 1 }}
                  />
                )}
                <GlassPillButton
                  variant="emerald"
                  title={t.identify.askAi}
                  onPress={() => {
                    if (capturedUri) {
                      setStagedAttachment({ uri: capturedUri, mode: mode === 'skin' ? 'skin' : 'plant' });
                    } else if (topPlant?.common_name) {
                      setStagedAiPrompt(`Tell me about ${topPlant.common_name}`);
                    }
                    navigation.navigate('AI');
                  }}
                  style={{ flex: 1 }}
                />
              </View>
            </LiquidGlass>
          )}
        </ScrollView>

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
  modeRow: {
    flexDirection: 'row',
    padding: 4,
    gap: 4,
  },
  modePill: {
    flex: 1,
    minHeight: 42,
    borderRadius: 999,
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'center',
    gap: 5,
    paddingHorizontal: 6,
  },
  modePillActive: {
    backgroundColor: COLORS.lime,
  },
  modeLabel: {
    fontSize: 12,
    fontWeight: '700',
  },
  scanFrame: {
    height: 325,
    borderRadius: 22,
    overflow: 'hidden',
    position: 'relative',
    backgroundColor: COLORS.bg,
  },
  previewMedia: {
    width: '100%',
    height: '100%',
  },
  skinGuideWrap: {
    flex: 1,
    alignItems: 'center',
    justifyContent: 'center',
    paddingHorizontal: 32,
    gap: 12,
    backgroundColor: 'rgba(14, 31, 21, 0.92)',
  },
  skinReticleOuter: {
    width: 92,
    height: 92,
    borderRadius: 46,
    borderWidth: 1.5,
    borderColor: 'rgba(181, 244, 59, 0.5)',
    backgroundColor: 'rgba(36, 122, 66, 0.35)',
    alignItems: 'center',
    justifyContent: 'center',
  },
  skinReticleInner: {
    width: 64,
    height: 64,
    borderRadius: 32,
    backgroundColor: 'rgba(14, 31, 21, 0.85)',
    alignItems: 'center',
    justifyContent: 'center',
  },
  skinGuideTitle: {
    color: COLORS.ivory,
    fontSize: 16,
    fontWeight: '700',
    textAlign: 'center',
  },
  skinGuideSub: {
    color: COLORS.sage,
    fontSize: 12,
    lineHeight: 18,
    textAlign: 'center',
  },
  brackets: {
    ...StyleSheet.absoluteFillObject,
    margin: 22,
  },
  corner: {
    position: 'absolute',
    width: 28,
    height: 28,
    borderColor: 'rgba(245, 242, 223, 0.92)',
  },
  cornerTL: {
    top: 0,
    left: 0,
    borderTopWidth: 3,
    borderLeftWidth: 3,
    borderTopLeftRadius: 14,
  },
  cornerTR: {
    top: 0,
    right: 0,
    borderTopWidth: 3,
    borderRightWidth: 3,
    borderTopRightRadius: 14,
  },
  cornerBL: {
    bottom: 0,
    left: 0,
    borderBottomWidth: 3,
    borderLeftWidth: 3,
    borderBottomLeftRadius: 14,
  },
  cornerBR: {
    bottom: 0,
    right: 0,
    borderBottomWidth: 3,
    borderRightWidth: 3,
    borderBottomRightRadius: 14,
  },
  camControls: {
    position: 'absolute',
    top: 12,
    right: 12,
    zIndex: 20,
    elevation: 12,
    flexDirection: 'row',
    gap: 8,
  },
  camCtrlPill: {
    minHeight: 36,
    flexDirection: 'row',
    alignItems: 'center',
    gap: 5,
    backgroundColor: 'rgba(14, 31, 21, 0.84)',
    paddingHorizontal: 12,
    paddingVertical: 7,
    borderRadius: 999,
    borderWidth: 1,
    borderColor: 'rgba(220, 233, 197, 0.34)',
  },
  camCtrlText: {
    color: COLORS.ivory,
    fontSize: 11,
    fontWeight: '700',
  },
  scanLaserWrap: {
    position: 'absolute',
    left: 22,
    right: 22,
    top: 16,
  },
  scanLaserLine: {
    height: 2.5,
    backgroundColor: COLORS.lime,
  },
  scanLaserGlow: {
    height: 44,
    backgroundColor: 'rgba(181, 244, 59, 0.25)',
  },
  floatingResult: {
    position: 'absolute',
    left: 10,
    right: 10,
    bottom: 10,
    borderRadius: 18,
    padding: 10,
    backgroundColor: 'rgba(14, 31, 21, 0.9)',
    borderWidth: 1,
    borderColor: 'rgba(220, 233, 197, 0.28)',
    flexDirection: 'row',
    alignItems: 'center',
    gap: 10,
  },
  floatingThumb: {
    width: 44,
    height: 44,
    borderRadius: 12,
  },
  floatingName: {
    color: COLORS.ivory,
    fontSize: 14,
    fontWeight: '700',
    flexShrink: 1,
  },
  confBadge: {
    backgroundColor: COLORS.lime,
    borderRadius: 999,
    paddingHorizontal: 7,
    paddingVertical: 2,
  },
  confBadgeText: {
    color: '#0E1F15',
    fontSize: 10,
    fontWeight: '800',
  },
  floatingMeta: {
    color: COLORS.sage,
    fontSize: 11,
  },
  floatingArrow: {
    width: 34,
    height: 34,
    borderRadius: 17,
    backgroundColor: 'rgba(181, 244, 59, 0.2)',
    alignItems: 'center',
    justifyContent: 'center',
  },
  shutterBar: {
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-around',
    paddingTop: 14,
    paddingBottom: 4,
  },
  sideAction: {
    alignItems: 'center',
    gap: 5,
    minWidth: 68,
  },
  sideCircle: {
    width: 46,
    height: 46,
    borderRadius: 23,
    backgroundColor: 'rgba(24, 61, 40, 0.65)',
    borderWidth: 1,
    borderColor: 'rgba(220, 233, 197, 0.26)',
    alignItems: 'center',
    justifyContent: 'center',
  },
  sideLabel: {
    color: COLORS.sage,
    fontSize: 11,
    fontWeight: '700',
  },
  shutterBtn: {
    width: 66,
    height: 66,
    borderRadius: 33,
    backgroundColor: COLORS.lime,
    borderWidth: 4,
    borderColor: 'rgba(181, 244, 59, 0.35)',
    alignItems: 'center',
    justifyContent: 'center',
    shadowColor: COLORS.lime,
    shadowOpacity: 0.45,
    shadowRadius: 16,
    elevation: 8,
  },
  tipsBanner: {
    marginTop: 10,
    borderRadius: 14,
    paddingHorizontal: 12,
    paddingVertical: 9,
    backgroundColor: 'rgba(24, 61, 40, 0.72)',
    borderWidth: 1,
    borderColor: 'rgba(220, 233, 197, 0.2)',
  },
  tipsText: {
    color: COLORS.sage,
    fontSize: 12,
    lineHeight: 17,
    textAlign: 'center',
  },
  traitGrid: {
    flexDirection: 'row',
    gap: 10,
  },
  traitTile: {
    padding: 12,
    alignItems: 'center',
    gap: 4,
  },
  traitIcon: {
    width: 32,
    height: 32,
    borderRadius: 16,
    alignItems: 'center',
    justifyContent: 'center',
    marginBottom: 2,
  },
  traitTitle: {
    color: COLORS.ivory,
    fontSize: 12,
    fontWeight: '700',
  },
  traitSub: {
    color: COLORS.sage,
    fontSize: 10,
  },
  panelTitle: {
    color: COLORS.ivory,
    fontSize: 16,
    fontWeight: '700',
  },
  docSectionHead: {
    color: COLORS.lime,
    fontSize: 12,
    fontWeight: '700',
    marginBottom: 2,
  },
  docLine: {
    color: COLORS.sage,
    fontSize: 12,
    lineHeight: 17,
  },
  resultHead: {
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
    gap: 8,
  },
  badgeTag: {
    backgroundColor: 'rgba(181, 244, 59, 0.2)',
    borderRadius: 999,
    paddingHorizontal: 10,
    paddingVertical: 4,
  },
  badgeTagText: {
    color: COLORS.lime,
    fontSize: 11,
    fontWeight: '700',
  },
  predCard: {
    backgroundColor: 'rgba(14, 31, 21, 0.65)',
    borderRadius: 16,
    padding: 12,
    borderWidth: 1,
    borderColor: 'rgba(220, 233, 197, 0.16)',
  },
  predRow: {
    flexDirection: 'row',
    justifyContent: 'space-between',
    alignItems: 'center',
  },
  predName: {
    color: COLORS.ivory,
    fontSize: 15,
    fontWeight: '700',
    flex: 1,
  },
  predConf: {
    color: COLORS.lime,
    fontSize: 14,
    fontWeight: '800',
  },
  predSub: {
    color: COLORS.sage,
    fontSize: 12,
    marginTop: 2,
  },
  xaiBox: {
    backgroundColor: 'rgba(14, 31, 21, 0.58)',
    borderRadius: 14,
    padding: 12,
    gap: 4,
  },
  xaiTitle: {
    color: COLORS.sun,
    fontSize: 11,
    fontWeight: '800',
    textTransform: 'uppercase',
    letterSpacing: 0.8,
  },
  xaiCopy: {
    color: COLORS.ivory,
    fontSize: 13,
    lineHeight: 19,
  },
});
