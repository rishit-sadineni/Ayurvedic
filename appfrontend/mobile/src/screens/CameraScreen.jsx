import React, { useEffect, useRef, useState } from 'react';
import {
  ActivityIndicator,
  Animated,
  Image,
  Pressable,
  ScrollView,
  StyleSheet,
  Text,
  TextInput,
  View,
} from 'react-native';
import { SafeAreaView } from 'react-native-safe-area-context';
import { CameraView, useCameraPermissions } from 'expo-camera';
import * as ImagePicker from 'expo-image-picker';
import { Ionicons } from '@expo/vector-icons';
import { COLORS } from '../theme/colors';
import {
  getExactBundledPlantPhoto,
  getPlantPhoto,
  HERO_IMAGES,
} from '../assets/plantImages';
import { useSettings } from '../context/SettingsContext';
import {
  analyzeChatQuery,
  analyzePlantPhoto,
  analyzeSkinPhoto,
  buildSkinAyurvedicRemedyPrompt,
  buildSkinQaPrompt,
  checkBackendHealth,
  parseAnalysisResponse,
  parseSkinAyurvedicRemedy,
  parseSkinQaTurn,
  SKIN_QA_MAX_QUESTIONS,
  validateImageAsset,
} from '../services/api';
import BotanicalCanvas from '../components/BotanicalCanvas';
import { GlassHeader, GlassPillButton, LiquidGlass } from '../components/LiquidGlass';
import SafetyNoticeCard from '../components/SafetyNoticeCard';
import PlantDetailModal from '../components/PlantDetailModal';

const FLASH_CYCLE = ['off', 'on', 'auto'];

export default function CameraScreen({ navigation, route }) {
  const {
    settings,
    t,
    backendHealth,
    setBackendHealth,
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
  const [uploadProgress, setUploadProgress] = useState(0);
  const [statusLabel, setStatusLabel] = useState('');
  const [error, setError] = useState('');
  const [errorIsNetwork, setErrorIsNetwork] = useState(false);
  const [result, setResult] = useState(null);
  const [detailPlantId, setDetailPlantId] = useState(null);
  const [skinRemedy, setSkinRemedy] = useState(null);

  // Akinator-style guided Skin Q&A state (used when DenseNet201 is uncertain or user clicks Start)
  const [skinQaActive, setSkinQaActive] = useState(false);
  const [skinQaLoading, setSkinQaLoading] = useState(false);
  const [skinQaHistory, setSkinQaHistory] = useState([]);
  const [skinQaQuestion, setSkinQaQuestion] = useState('');
  const [skinQaOptions, setSkinQaOptions] = useState(['Yes', 'No', 'Not sure']);
  const [skinQaInput, setSkinQaInput] = useState('');
  const [skinQaFinal, setSkinQaFinal] = useState(null);
  const [skinQaError, setSkinQaError] = useState('');
  const [skinQaSessionId, setSkinQaSessionId] = useState('');
  const [skinQaHint, setSkinQaHint] = useState('');
  const [skinFileMeta, setSkinFileMeta] = useState(null);

  const resetSkinQa = () => {
    setSkinQaActive(false);
    setSkinQaLoading(false);
    setSkinQaHistory([]);
    setSkinQaQuestion('');
    setSkinQaOptions(['Yes', 'No', 'Not sure']);
    setSkinQaInput('');
    setSkinQaFinal(null);
    setSkinQaError('');
    setSkinQaSessionId('');
    setSkinQaHint('');
  };

  const runSkinQaTurn = async ({
    history,
    attachUri = null,
    fileMeta = null,
    hint = '',
    sessionId = '',
  }) => {
    setSkinQaActive(true);
    setSkinQaLoading(true);
    setSkinQaError('');
    const isFinal = history.length >= SKIN_QA_MAX_QUESTIONS;
    const lang = settings.language || 'en';
    const prompt = buildSkinQaPrompt({
      history,
      initialHint: hint,
      language: lang,
      isFinal,
    });
    const cid = sessionId || `skinqa_${Date.now()}`;
    if (!sessionId) setSkinQaSessionId(cid);

    try {
      const resp = await analyzeChatQuery(settings.apiBaseUrl, {
        symptomText: prompt,
        language: lang,
        imageUri: attachUri,
        imageMode: 'skin',
        fileMeta,
        conversationId: cid,
      });
      const parsedTurn = parseSkinQaTurn(resp?.answer, history.length);
      if (parsedTurn.status === 'ask' && !isFinal) {
        setSkinQaQuestion(parsedTurn.question);
        setSkinQaOptions(parsedTurn.options || ['Yes', 'No', 'Not sure']);
        setSkinQaFinal(null);
      } else if (parsedTurn.status === 'done') {
        setSkinQaFinal(parsedTurn);
        setSkinQaQuestion('');
        addReport({
          type: 'Skin Q&A',
          title: parsedTurn.likelyCondition || 'Guided Skin Screening',
          mocked: false,
          summary: (parsedTurn.summary || '').slice(0, 140),
        });
      } else {
        setSkinQaError(parsedTurn.error || 'Could not parse guided question.');
      }
    } catch (err) {
      setSkinQaError(err?.message || 'Unable to contact Gemini Vision for guided check.');
    } finally {
      setSkinQaLoading(false);
    }
  };

  const startSkinQa = (uri, meta, parsed) => {
    const topName =
      parsed?.skinPredictions?.[0]?.condition_label ||
      parsed?.skinPredictions?.[0]?.condition_name ||
      '';
    const topConf =
      parsed?.skinRaw?.top_confidence ?? parsed?.skinPredictions?.[0]?.confidence ?? 0;
    const hintParts = [];
    if (topName) hintParts.push(`DenseNet201 top guess: ${topName} (${Math.round(topConf * 100)}%)`);
    if (parsed?.skinRaw?.uncertainty_note) hintParts.push(parsed.skinRaw.uncertainty_note);
    if (parsed?.answer) hintParts.push(`Visual observation: ${parsed.answer.slice(0, 450)}`);
    const hint = hintParts.join('. ');
    const cid = `skinqa_${Date.now()}`;
    setSkinQaHistory([]);
    setSkinQaFinal(null);
    setSkinQaInput('');
    setSkinQaHint(hint);
    setSkinQaSessionId(cid);
    runSkinQaTurn({
      history: [],
      attachUri: uri || null,
      fileMeta: meta || null,
      hint,
      sessionId: cid,
    });
  };

  const answerSkinQa = (answerText) => {
    const cleaned = (answerText || '').trim();
    if (!cleaned || !skinQaQuestion || skinQaLoading) return;
    triggerHaptic('selection');
    const nextHistory = [...skinQaHistory, { question: skinQaQuestion, answer: cleaned }];
    setSkinQaHistory(nextHistory);
    setSkinQaInput('');
    runSkinQaTurn({
      history: nextHistory,
      attachUri: null,
      hint: skinQaHint,
      sessionId: skinQaSessionId,
    });
  };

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

  const handlePhotoAnalysis = async (asset, scanType) => {
    const validated = validateImageAsset(
      asset,
      scanType === 'skin' ? 'skin_capture.jpg' : 'leaf_capture.jpg'
    );
    if (!validated.ok) {
      setError(validated.error);
      setErrorIsNetwork(false);
      return;
    }

    const uri = validated.filePart.uri;
    setLoading(true);
    setUploadProgress(0);
    setStatusLabel('Checking backend connection...');
    setError('');
    setErrorIsNetwork(false);
    setResult(null);
    setSkinRemedy(null);
    resetSkinQa();
    setSkinFileMeta(
      scanType === 'skin'
        ? {
            fileName: asset?.fileName || validated.filePart.name,
            mimeType: asset?.mimeType || validated.filePart.type,
          }
        : null
    );

    try {
      // Verify backend connectivity before uploading if not verified in this session
      if (!backendHealth) {
        const health = await checkBackendHealth(settings.apiBaseUrl);
        setBackendHealth(health);
      }

      setStatusLabel('Uploading image...');
      const lang = settings.language || settings.chatLanguage || 'en';
      const opts = {
        language: lang,
        conversationId: settings.conversationId,
        fileMeta: {
          fileName: asset?.fileName || validated.filePart.name,
          mimeType: asset?.mimeType || validated.filePart.type,
        },
        onProgress: ({ percent }) => {
          setUploadProgress(percent);
          if (percent >= 100) {
            setStatusLabel(
              scanType === 'skin'
                ? 'Running Skin DenseNet201 screening...'
                : 'Running PlantDomainNet + BioCLIP 2.5...'
            );
          } else {
            setStatusLabel(`Uploading image... ${percent}%`);
          }
        },
      };

      const data =
        scanType === 'skin'
          ? await analyzeSkinPhoto(settings.apiBaseUrl, uri, opts)
          : await analyzePlantPhoto(settings.apiBaseUrl, uri, opts);

      let finalData = data;
      let parsed = parseAnalysisResponse(finalData);
      if (!parsed.hasResult) {
        throw new Error('Backend returned an empty or unrecognized analysis result.');
      }

      // Skin visual identification + Ayurvedic medicinal plant leaf remedies (via Gemini Vision).
      // Works both when DenseNet201 is <70% AND to attach real plant-leaf remedies (paste/juice/wash)
      // to high-confidence skin matches.
      if (scanType === 'skin' && Boolean(backendHealth?.models_ready?.gemini_configured)) {
        const topName =
          parsed.skinPredictions[0]?.condition_label ||
          parsed.skinPredictions[0]?.condition_name ||
          '';
        const topConf =
          parsed.skinRaw?.top_confidence ?? parsed.skinPredictions[0]?.confidence ?? 0;
        const hintParts = [];
        if (topName) {
          hintParts.push(`DenseNet201 top match: ${topName} (${Math.round(topConf * 100)}%)`);
        }
        if (parsed.skinRaw?.uncertainty_note) {
          hintParts.push(parsed.skinRaw.uncertainty_note);
        }
        setStatusLabel('Analyzing skin & matching Ayurvedic plant leaves...');
        try {
          const remedyResp = await analyzeChatQuery(settings.apiBaseUrl, {
            symptomText: buildSkinAyurvedicRemedyPrompt({
              initialHint: hintParts.join('. '),
              language: lang,
            }),
            language: lang,
            imageUri: uri,
            imageMode: 'skin',
            fileMeta: opts.fileMeta,
            conversationId: `skinrem_${Date.now()}`,
          });
          const parsedRemedy = parseSkinAyurvedicRemedy(remedyResp?.answer);
          if (parsedRemedy?.ok) {
            setSkinRemedy(parsedRemedy);
          }
        } catch {
          // Keep DenseNet201 result if Gemini remedy call fails
        }
      }

      // 70% confidence threshold: only escalate to a second Gemini call if the first response
      // did not already include Gemini Vision.
      const shouldEscalateGemini =
        scanType === 'plant' &&
        !parsed.isUnsupportedImage &&
        !parsed.isOpenWorldGemini &&
        !parsed.llmProvider.toLowerCase().includes('gemini') &&
        (parsed.isUncertain || parsed.isLowConfidencePlant) &&
        Boolean(backendHealth?.models_ready?.gemini_configured);

      if (shouldEscalateGemini) {
        setStatusLabel('Confidence < 70% — verifying with Gemini Vision...');
        try {
          const geminiData = await analyzeChatQuery(settings.apiBaseUrl, {
            symptomText:
              'Identify the exact plant species in this photo carefully. If it is outside the 391-species catalog (such as Heliconia, Strelitzia, ornamental plants, etc.), state the true common name, scientific name, family, and visual traits accurately.',
            language: lang,
            imageUri: uri,
            imageMode: 'plant',
            fileMeta: opts.fileMeta,
            conversationId: settings.conversationId,
          });
          const geminiParsed = parseAnalysisResponse(geminiData);
          if (geminiParsed.hasResult) {
            finalData = geminiData;
            parsed = geminiParsed;
          }
        } catch {
          // Keep local uncertain result if Gemini escalation fails
        }
      }

      setResult(finalData);

      // Show the direct scan + Gemini Vision analysis immediately rather than forcing
      // every skin scan into an Akinator quiz. Users can tap "Start Guided Skin Q&A"
      // below the scan result whenever they want step-by-step narrowing.

      const topPlantName = parsed.plantPredictions[0]?.common_name;
      const topSkinName =
        parsed.skinPredictions[0]?.condition_label ||
        parsed.skinPredictions[0]?.condition_name;
      const topName = scanType === 'skin' ? topSkinName : topPlantName;

      if (!parsed.isUnsupportedImage) {
        addReport({
          type: scanType === 'skin' ? 'Skin' : 'Plant',
          title: parsed.isUncertain
            ? `${topName || `${scanType} Scan`} (Uncertain)`
            : topName || `${scanType} Scan`,
          mocked: parsed.isMock,
          summary:
            parsed.oodWarning ||
            parsed.answer ||
            parsed.disclaimer ||
            '',
        });
      }
    } catch (err) {
      if (err?.isNetworkError || err?.isTimeout) {
        setBackendHealth(null);
        setErrorIsNetwork(true);
      }
      setError(`${err.message}\nAPI: ${settings.apiBaseUrl}`);
    } finally {
      setLoading(false);
      setStatusLabel('');
      setUploadProgress(0);
    }
  };

  const handleTakePhoto = async () => {
    if (!cameraOpen) {
      if (!permission?.granted) {
        const res = await requestPermission();
        if (!res.granted) {
          setError('Camera permission denied. You can still upload from Library.');
          setErrorIsNetwork(false);
          return;
        }
      }
      setCameraOpen(true);
      return;
    }
    if (!cameraRef.current || loading) return;
    try {
      triggerHaptic('selection');
      const photo = await cameraRef.current.takePictureAsync({ quality: 0.9 });
      if (photo?.uri) {
        setCapturedUri(photo.uri);
        setCameraOpen(false);
        await handlePhotoAnalysis(photo, mode);
      }
    } catch (err) {
      setError(err.message || 'Camera capture failed.');
      setErrorIsNetwork(false);
    }
  };

  const handlePickGallery = async () => {
    setError('');
    setErrorIsNetwork(false);
    const perm = await ImagePicker.requestMediaLibraryPermissionsAsync();
    if (!perm.granted) {
      setError('Library permission is required to upload photos.');
      return;
    }
    const picked = await ImagePicker.launchImageLibraryAsync({
      mediaTypes: ['images'],
      quality: 0.9,
      preferredAssetRepresentationMode:
        ImagePicker.UIImagePickerPreferredAssetRepresentationMode?.Compatible ?? 'compatible',
    });
    if (!picked.canceled && picked.assets?.[0]?.uri) {
      const asset = picked.assets[0];
      setCapturedUri(asset.uri);
      setCameraOpen(false);
      await handlePhotoAnalysis(asset, mode);
    }
  };

  const parsedResult = parseAnalysisResponse(result);
  const plantPreds = parsedResult.plantPredictions;
  const skinPreds = parsedResult.skinPredictions;
  const topPlant = plantPreds[0];
  const topSkin = skinPreds[0];
  const firstImageMeta = parsedResult.imageAnalyses[0] || null;
  const isMocked = parsedResult.isMock;
  const isUnsupported = parsedResult.isUnsupportedImage;
  const isUncertain = parsedResult.isUncertain;
  const reasoningCopy =
    parsedResult.answer ||
    (result?.explainableAi?.rationaleSteps || result?.explanation?.reasoningSteps || [])
      .map((s) => s.explanation)
      .join('\n\n');
  const gradcamObj =
    result?.plantIdentification?.gradcam || result?.symptomIdentification?.skinAnalysis?.gradcam;
  const gradcamUrl = gradcamObj?.heatmap_preview_data_url || '';
  const isRasterGradcam =
    gradcamUrl.startsWith('data:image/png') || gradcamUrl.startsWith('data:image/jpeg');
  const qualityWarnings = Array.isArray(firstImageMeta?.quality_warnings)
    ? firstImageMeta.quality_warnings
    : [];
  const clarifyingQuestions = Array.isArray(parsedResult.skinRaw?.clarifying_symptom_questions)
    ? parsedResult.skinRaw.clarifying_symptom_questions
    : [];
  const inferenceMs =
    parsedResult.plantRaw?.inference_ms ?? parsedResult.skinRaw?.inference_ms ?? null;
  const resolvePlantLookupKey = (plant) => {
    if (!plant) return null;
    if (plant.plant_id && !String(plant.plant_id).startsWith('SP_')) {
      return plant.plant_id;
    }
    return plant.scientific_name || plant.common_name || plant.plant_id || null;
  };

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
                    setSkinRemedy(null);
                    setError('');
                    setCameraOpen(false);
                    resetSkinQa();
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

              {loading && statusLabel ? (
                <View style={styles.progressOverlay}>
                  <Text style={styles.progressText}>{statusLabel}</Text>
                  {uploadProgress > 0 && uploadProgress < 100 ? (
                    <View style={styles.progressTrack}>
                      <View style={[styles.progressFill, { width: `${uploadProgress}%` }]} />
                    </View>
                  ) : null}
                </View>
              ) : null}

              {!loading && result && (isUnsupported || isUncertain || topPlant || topSkin || skinRemedy?.conditionName) && (
                <View style={styles.floatingResult}>
                  <Image
                    source={
                      topPlant && !isUnsupported && !isUncertain && topPlant.plant_id && !topPlant.is_open_world
                        ? getPlantPhoto(topPlant.plant_id, false)
                        : capturedUri
                          ? { uri: capturedUri }
                          : HERO_IMAGES.tulsi
                    }
                    style={styles.floatingThumb}
                  />
                  <View style={{ flex: 1 }}>
                    <View style={{ flexDirection: 'row', alignItems: 'center', gap: 6 }}>
                      <Text numberOfLines={2} style={styles.floatingName}>
                        {isUnsupported
                          ? 'Unsupported Image'
                          : mode === 'skin' && skinRemedy?.conditionName
                            ? skinRemedy.conditionName
                            : isUncertain
                              ? (parsedResult.plantRaw?.predicted_common_name ||
                                  parsedResult.skinRaw?.clinical_group ||
                                  'Uncertain Match')
                              : topPlant
                                ? topPlant.common_name
                                : topSkin.condition_label || topSkin.condition_name}
                      </Text>
                      <View
                        style={[
                          styles.confBadge,
                          (isUnsupported || (isUncertain && !(mode === 'skin' && skinRemedy?.conditionName))) && {
                            backgroundColor: COLORS.sun,
                          },
                        ]}
                      >
                        <Text style={styles.confBadgeText}>
                          {isUnsupported
                            ? '!'
                            : mode === 'skin' && skinRemedy?.conditionName
                              ? skinRemedy.confidencePct != null
                                ? `${skinRemedy.confidencePct}%`
                                : 'Gemini'
                              : isUncertain
                                ? 'Unconfirmed'
                                : typeof (topPlant?.confidence ?? topSkin?.confidence) === 'number'
                                  ? `✓ ${Math.round(
                                      (topPlant?.confidence ?? topSkin?.confidence) * 100
                                    )}%`
                                  : 'Gemini'}
                        </Text>
                      </View>
                    </View>
                    <Text numberOfLines={1} style={styles.floatingMeta}>
                      {isUnsupported
                        ? firstImageMeta?.detected_domain || 'Outside supported domain'
                        : mode === 'skin' && skinRemedy?.conditionName
                          ? `${skinRemedy.recommendedPlants.length} Ayurvedic leaf remed${skinRemedy.recommendedPlants.length === 1 ? 'y' : 'ies'} matched`
                          : isUncertain
                            ? `Best catalog guess: ${
                                topPlant?.common_name || topSkin?.condition_name || 'None'
                              } (${Math.round(
                                (topPlant?.confidence ??
                                  parsedResult.plantRaw?.confidence_score ??
                                  topSkin?.confidence ??
                                  parsedResult.skinRaw?.top_confidence ??
                                  0) * 100
                              )}%)`
                            : topPlant
                              ? topPlant.scientific_name
                              : topSkin?.condition_id || firstImageMeta?.model_used || ''}
                    </Text>
                  </View>
                  {!isUnsupported && !isUncertain && topPlant && resolvePlantLookupKey(topPlant) && (
                    <Pressable
                      onPress={() => setDetailPlantId(resolvePlantLookupKey(topPlant))}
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
                    setSkinRemedy(null);
                    setCameraOpen(false);
                    resetSkinQa();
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
              contentStyle={{ padding: 14, gap: 10 }}
            >
              <Text style={{ color: COLORS.redText, fontSize: 13 }}>{error}</Text>
              {errorIsNetwork ? (
                <GlassPillButton
                  variant="glass"
                  title="Open Backend Settings"
                  onPress={() => navigation.navigate('Profile', { initialTab: 'settings' })}
                  style={{ minHeight: 38 }}
                />
              ) : null}
            </LiquidGlass>
          ) : null}

          {/* Detailed Predictions Card */}
          {result && (
            <LiquidGlass level={2} borderRadius={24} contentStyle={{ padding: 16, gap: 12 }}>
              <View style={styles.resultHead}>
                <Text style={styles.panelTitle}>{t.identify.analysisResults}</Text>
                <View
                  style={[
                    styles.badgeTag,
                    (isUnsupported || isUncertain) && { backgroundColor: 'rgba(245, 201, 78, 0.22)' },
                  ]}
                >
                  <Text
                    style={[
                      styles.badgeTagText,
                      (isUnsupported || isUncertain) && { color: COLORS.sun },
                    ]}
                  >
                    {isUnsupported
                      ? 'Unsupported'
                      : isUncertain
                        ? 'Uncertain (<70%)'
                        : parsedResult.isOpenWorldGemini
                          ? 'Gemini Vision'
                          : isMocked
                            ? t.identify.mockModel
                            : t.identify.trainedModel}
                  </Text>
                </View>
              </View>

              {(firstImageMeta?.model_used || inferenceMs != null || parsedResult.isOpenWorldGemini) ? (
                <Text style={styles.predSub}>
                  {[
                    parsedResult.isOpenWorldGemini ? 'BioCLIP 2.5 + Gemini Vision' : firstImageMeta?.model_used,
                    firstImageMeta?.detected_domain && `Domain: ${firstImageMeta.detected_domain}`,
                    inferenceMs != null && `${Math.round(inferenceMs)} ms`,
                  ]
                    .filter(Boolean)
                    .join(' · ')}
                </Text>
              ) : null}

              {parsedResult.oodWarning ? (
                <View style={[styles.xaiBox, { borderColor: COLORS.redBorder || 'rgba(245,201,78,0.45)', borderWidth: 1 }]}>
                  <Text style={[styles.xaiTitle, { color: COLORS.sun }]}>Domain & Confidence Notice</Text>
                  <Text style={styles.xaiCopy}>{parsedResult.oodWarning}</Text>
                </View>
              ) : null}

              {qualityWarnings.length > 0 ? (
                <View style={styles.xaiBox}>
                  <Text style={styles.xaiTitle}>Image Quality Warnings</Text>
                  {qualityWarnings.map((w, idx) => (
                    <Text key={idx} style={styles.xaiCopy}>• {w}</Text>
                  ))}
                </View>
              ) : null}

              {!isUnsupported && (mode === 'skin' ? skinPreds : plantPreds).length === 0 ? (
                <View style={styles.predCard}>
                  <Text style={styles.predSub}>
                    No confident predictions returned by the backend for this image.
                  </Text>
                </View>
              ) : isUncertain ? (
                <Text style={[styles.xaiTitle, { color: COLORS.sun, marginTop: 2 }]}>
                  Closest Catalog Candidates (Unconfirmed — Not a Match)
                </Text>
              ) : null}

              {(mode === 'skin' ? skinPreds : plantPreds).map((item, idx) => (
                <Pressable
                  key={idx}
                  disabled={mode === 'skin' || item.is_open_world || !resolvePlantLookupKey(item)}
                  onPress={() => {
                    const key = resolvePlantLookupKey(item);
                    if (key) setDetailPlantId(key);
                  }}
                  style={styles.predCard}
                >
                  <View style={styles.predRow}>
                    <Text style={styles.predName}>
                      {item.common_name || item.condition_label || item.condition_name}
                    </Text>
                    <Text
                      style={[
                        styles.predConf,
                        item.is_uncertain && { color: COLORS.sun },
                      ]}
                    >
                      {typeof item.confidence === 'number'
                        ? `${Math.round(item.confidence * 100)}%`
                        : 'Gemini'}
                    </Text>
                  </View>
                  <Text style={styles.predSub}>
                    {[
                      item.scientific_name || item.condition_id,
                      item.family,
                      item.region_label,
                      item.plant_id,
                      item.clinical_group,
                    ]
                      .filter(Boolean)
                      .join(' · ')}
                  </Text>
                  {item.is_open_world && item.uncertainty_note ? (
                    <Text style={[styles.predSub, { marginTop: 2 }]}>
                      {item.uncertainty_note}
                    </Text>
                  ) : null}
                  {item.typical_visible_features ? (
                    <Text style={[styles.predSub, { marginTop: 2 }]}>
                      Features: {item.typical_visible_features}
                    </Text>
                  ) : null}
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
                      Morphology: {item.morphology.shape}{item.morphology.margin ? `, ${item.morphology.margin}` : ''}{item.morphology.texture ? `, ${item.morphology.texture}` : ''}
                    </Text>
                  ) : null}
                </Pressable>
              ))}

              {parsedResult.isOpenWorldGemini && parsedResult.catalogFallbackCandidates.length > 0 ? (
                <View style={styles.xaiBox}>
                  <Text style={styles.xaiTitle}>391-Species Local Catalog Note</Text>
                  <Text style={styles.predSub}>
                    Outside the Ayurvedic catalog. Nearest local catalog scores (not a match):{' '}
                    {parsedResult.catalogFallbackCandidates
                      .slice(0, 3)
                      .map((c) => `${c.common_name} ${Math.round((c.confidence || 0) * 100)}%`)
                      .join(' · ')}
                  </Text>
                </View>
              ) : null}

              {mode === 'skin' && skinRemedy?.ok && (
                <View style={styles.remedySection}>
                  <View style={styles.qaHead}>
                    <View style={{ flexDirection: 'row', alignItems: 'center', gap: 6, flex: 1 }}>
                      <Ionicons name="leaf" size={16} color={COLORS.lime} />
                      <Text style={styles.qaTitle}>Ayurvedic Visual Match & Leaf Remedies</Text>
                    </View>
                    {skinRemedy.confidencePct != null && (
                      <View style={styles.badgeTag}>
                        <Text style={styles.badgeTagText}>{skinRemedy.confidencePct}%</Text>
                      </View>
                    )}
                  </View>

                  <View style={styles.predCard}>
                    <Text style={styles.predName}>{skinRemedy.conditionName}</Text>
                    {skinRemedy.visualSummary ? (
                      <Text style={[styles.xaiCopy, { marginTop: 4 }]}>{skinRemedy.visualSummary}</Text>
                    ) : null}
                  </View>

                  {skinRemedy.isOpenWound && (
                    <SafetyNoticeCard
                      urgent
                      notice="Broken skin / wound detected: do NOT apply raw herbal pastes or juices directly inside an open wound. Wash gently with clean water & mild soap, cover cleanly, watch for infection, and check tetanus vaccination if scratched by metal."
                    />
                  )}

                  {skinRemedy.recommendedPlants.length > 0 && (
                    <View style={{ gap: 10 }}>
                      <Text style={styles.xaiTitle}>Medicinal Plants & Leaves to Use</Text>
                      {skinRemedy.recommendedPlants.map((plant, idx) => {
                        const matchedImg = getExactBundledPlantPhoto(
                          plant.commonName,
                          plant.scientificName,
                          false
                        );
                        const lookupId =
                          matchedImg?.id && matchedImg.id !== 'TURMERIC'
                            ? matchedImg.id
                            : plant.scientificName || plant.commonName;
                        return (
                          <Pressable
                            key={idx}
                            onPress={() => {
                              if (lookupId) setDetailPlantId(lookupId);
                            }}
                            style={styles.leafCard}
                          >
                            <View style={styles.leafTopRow}>
                              {matchedImg?.source ? (
                                <Image source={matchedImg.source} style={styles.leafThumb} />
                              ) : (
                                <View style={styles.leafThumbFallback}>
                                  <Ionicons name="leaf" size={24} color={COLORS.lime} />
                                </View>
                              )}
                              <View style={{ flex: 1, gap: 2 }}>
                                <Text style={styles.predName}>{plant.commonName}</Text>
                                {plant.scientificName ? (
                                  <Text style={styles.leafSci}>{plant.scientificName}</Text>
                                ) : null}
                                <View style={styles.leafMetaRow}>
                                  <View style={styles.methodPill}>
                                    <Text style={styles.methodPillText}>{plant.method}</Text>
                                  </View>
                                  <Text style={styles.leafPart}>{plant.partUsed}</Text>
                                </View>
                              </View>
                              <Ionicons name="chevron-forward" size={16} color={COLORS.lime} />
                            </View>
                            {plant.howToUse ? (
                              <Text style={styles.leafHow}>
                                <Text style={{ fontWeight: '700', color: COLORS.ivory }}>How to use: </Text>
                                {plant.howToUse}
                              </Text>
                            ) : null}
                            {plant.safetyNote ? (
                              <Text style={styles.leafSafety}>Note: {plant.safetyNote}</Text>
                            ) : null}
                          </Pressable>
                        );
                      })}
                    </View>
                  )}

                  {skinRemedy.generalCare.length > 0 && (
                    <View style={styles.xaiBox}>
                      <Text style={styles.xaiTitle}>General Skin Care</Text>
                      {skinRemedy.generalCare.map((c, idx) => (
                        <Text key={idx} style={styles.xaiCopy}>• {c}</Text>
                      ))}
                    </View>
                  )}

                  {skinRemedy.whenToSeeDoctor.length > 0 && (
                    <View style={styles.xaiBox}>
                      <Text style={[styles.xaiTitle, { color: COLORS.redText }]}>
                        When to See a Doctor
                      </Text>
                      {skinRemedy.whenToSeeDoctor.map((c, idx) => (
                        <Text key={idx} style={styles.xaiCopy}>• {c}</Text>
                      ))}
                    </View>
                  )}
                </View>
              )}

              {mode === 'skin' && !skinQaActive && !skinQaFinal && (
                <GlassPillButton
                  variant="glass"
                  title="Narrow Down with Guided Q&A (Optional)"
                  onPress={() => startSkinQa(capturedUri, skinFileMeta, parsedResult)}
                  icon={<Ionicons name="help-circle-outline" size={16} color={COLORS.lime} />}
                />
              )}

              {mode === 'skin' && (skinQaActive || skinQaFinal) && (
                <View style={styles.qaCard}>
                  <View style={styles.qaHead}>
                    <View style={{ flexDirection: 'row', alignItems: 'center', gap: 6, flex: 1 }}>
                      <Ionicons name="sparkles" size={15} color={COLORS.lime} />
                      <Text style={styles.qaTitle}>
                        {skinQaFinal
                          ? 'Guided Skin Assessment'
                          : `Guided Skin Check (${Math.min(skinQaHistory.length + 1, SKIN_QA_MAX_QUESTIONS)}/${SKIN_QA_MAX_QUESTIONS})`}
                      </Text>
                    </View>
                    <Pressable onPress={() => startSkinQa(capturedUri, skinFileMeta, parsedResult)}>
                      <Text style={styles.qaRestart}>Restart</Text>
                    </Pressable>
                  </View>

                  {skinQaHistory.length > 0 && (
                    <View style={{ gap: 4 }}>
                      {skinQaHistory.map((h, i) => (
                        <Text key={i} style={styles.qaHistoryItem}>
                          Q{i + 1}: {h.question} → <Text style={{ color: COLORS.lime }}>{h.answer}</Text>
                        </Text>
                      ))}
                    </View>
                  )}

                  {skinQaLoading ? (
                    <View style={{ flexDirection: 'row', alignItems: 'center', gap: 8, paddingVertical: 8 }}>
                      <ActivityIndicator size="small" color={COLORS.lime} />
                      <Text style={styles.predSub}>
                        {skinQaHistory.length === 0
                          ? 'Inspecting photo with Gemini Vision...'
                          : 'Analyzing your answer...'}
                      </Text>
                    </View>
                  ) : skinQaError ? (
                    <View style={{ gap: 8 }}>
                      <Text style={{ color: COLORS.redText, fontSize: 12 }}>{skinQaError}</Text>
                      <GlassPillButton
                        variant="glass"
                        title="Retry Question"
                        onPress={() =>
                          runSkinQaTurn({
                            history: skinQaHistory,
                            attachUri: skinQaHistory.length === 0 ? capturedUri : null,
                            fileMeta: skinFileMeta,
                            hint: skinQaHint,
                            sessionId: skinQaSessionId,
                          })
                        }
                        style={{ minHeight: 38 }}
                      />
                    </View>
                  ) : skinQaFinal ? (
                    <View style={{ gap: 10 }}>
                      <View style={styles.predCard}>
                        <Text style={styles.predName}>{skinQaFinal.likelyCondition}</Text>
                        {skinQaFinal.confidenceNote ? (
                          <Text style={[styles.predSub, { color: COLORS.sun, marginTop: 2 }]}>
                            {skinQaFinal.confidenceNote}
                          </Text>
                        ) : null}
                        {skinQaFinal.summary ? (
                          <Text style={[styles.xaiCopy, { marginTop: 6 }]}>{skinQaFinal.summary}</Text>
                        ) : null}
                      </View>

                      {skinQaFinal.ayurvedicRemedies?.length > 0 && (
                        <View style={styles.xaiBox}>
                          <Text style={styles.xaiTitle}>Ayurvedic & Supportive Remedies</Text>
                          {skinQaFinal.ayurvedicRemedies.map((item, idx) => (
                            <Text key={idx} style={styles.xaiCopy}>• {item}</Text>
                          ))}
                        </View>
                      )}

                      {skinQaFinal.selfCare?.length > 0 && (
                        <View style={styles.xaiBox}>
                          <Text style={styles.xaiTitle}>Gentle Self-Care</Text>
                          {skinQaFinal.selfCare.map((item, idx) => (
                            <Text key={idx} style={styles.xaiCopy}>• {item}</Text>
                          ))}
                        </View>
                      )}

                      {skinQaFinal.whenToSeeDoctor?.length > 0 && (
                        <View style={styles.xaiBox}>
                          <Text style={[styles.xaiTitle, { color: COLORS.redText }]}>
                            When to See a Doctor
                          </Text>
                          {skinQaFinal.whenToSeeDoctor.map((item, idx) => (
                            <Text key={idx} style={styles.xaiCopy}>• {item}</Text>
                          ))}
                        </View>
                      )}
                    </View>
                  ) : skinQaQuestion ? (
                    <View style={{ gap: 10 }}>
                      <Text style={styles.qaQuestionText}>{skinQaQuestion}</Text>
                      <View style={styles.qaOptionsRow}>
                        {skinQaOptions.map((opt) => (
                          <Pressable
                            key={opt}
                            onPress={() => answerSkinQa(opt)}
                            style={styles.qaOptionChip}
                          >
                            <Text style={styles.qaOptionText}>{opt}</Text>
                          </Pressable>
                        ))}
                      </View>
                      <View style={{ flexDirection: 'row', gap: 8, alignItems: 'center' }}>
                        <TextInput
                          value={skinQaInput}
                          onChangeText={setSkinQaInput}
                          placeholder="Or type your answer (e.g., 3 days, mild itching)..."
                          placeholderTextColor={COLORS.muted}
                          style={styles.qaInput}
                          onSubmitEditing={() => answerSkinQa(skinQaInput)}
                          returnKeyType="send"
                        />
                        <Pressable
                          onPress={() => answerSkinQa(skinQaInput)}
                          style={styles.qaSendBtn}
                        >
                          <Ionicons name="send" size={16} color="#0E1F15" />
                        </Pressable>
                      </View>
                    </View>
                  ) : null}
                </View>
              )}

              {clarifyingQuestions.length > 0 && !skinQaActive && !skinQaFinal ? (
                <View style={styles.xaiBox}>
                  <Text style={styles.xaiTitle}>Clarifying Questions</Text>
                  {clarifyingQuestions.map((q, idx) => (
                    <Text key={idx} style={styles.xaiCopy}>• {q}</Text>
                  ))}
                </View>
              ) : null}

              {settings.showXaiDetails && reasoningCopy ? (
                <View style={styles.xaiBox}>
                  <Text style={styles.xaiTitle}>Explainable Reasoning</Text>
                  <Text style={styles.xaiCopy}>{reasoningCopy}</Text>
                </View>
              ) : null}

              {parsedResult.agentTrace.length > 0 ? (
                <Text style={styles.predSub}>
                  Pipeline: {parsedResult.agentTrace.join(' → ')}
                </Text>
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
                urgent={isUnsupported}
                notice={
                  isMocked
                    ? 'Backend returned mock output. Educational reference only.'
                    : parsedResult.disclaimer
                }
              />

              <View style={{ flexDirection: 'row', gap: 10 }}>
                {!isUnsupported && !isUncertain && topPlant?.plant_id && !String(topPlant.plant_id).startsWith('SP_') && (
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
                    } else if (!isUncertain && !isUnsupported && topPlant?.common_name) {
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
  progressOverlay: {
    position: 'absolute',
    left: 14,
    right: 14,
    bottom: 14,
    borderRadius: 14,
    paddingHorizontal: 12,
    paddingVertical: 10,
    backgroundColor: 'rgba(14, 31, 21, 0.92)',
    borderWidth: 1,
    borderColor: 'rgba(181, 244, 59, 0.45)',
    gap: 6,
  },
  progressText: {
    color: COLORS.lime,
    fontSize: 12,
    fontWeight: '700',
    textAlign: 'center',
  },
  progressTrack: {
    height: 5,
    borderRadius: 999,
    backgroundColor: 'rgba(220, 233, 197, 0.2)',
    overflow: 'hidden',
  },
  progressFill: {
    height: '100%',
    backgroundColor: COLORS.lime,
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
  qaCard: {
    backgroundColor: 'rgba(24, 61, 40, 0.55)',
    borderRadius: 18,
    padding: 14,
    borderWidth: 1,
    borderColor: 'rgba(181, 244, 59, 0.35)',
    gap: 10,
  },
  qaHead: {
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
    gap: 8,
  },
  qaTitle: {
    color: COLORS.lime,
    fontSize: 12,
    fontWeight: '800',
    textTransform: 'uppercase',
    letterSpacing: 0.7,
    flexShrink: 1,
  },
  qaRestart: {
    color: COLORS.sage,
    fontSize: 12,
    fontWeight: '700',
  },
  qaHistoryItem: {
    color: COLORS.sage,
    fontSize: 11,
    lineHeight: 16,
  },
  qaQuestionText: {
    color: COLORS.ivory,
    fontSize: 15,
    fontWeight: '700',
    lineHeight: 21,
  },
  qaOptionsRow: {
    flexDirection: 'row',
    flexWrap: 'wrap',
    gap: 8,
  },
  qaOptionChip: {
    backgroundColor: 'rgba(181, 244, 59, 0.16)',
    borderWidth: 1,
    borderColor: 'rgba(181, 244, 59, 0.45)',
    borderRadius: 999,
    paddingHorizontal: 14,
    paddingVertical: 8,
  },
  qaOptionText: {
    color: COLORS.ivory,
    fontSize: 13,
    fontWeight: '700',
  },
  qaInput: {
    flex: 1,
    backgroundColor: 'rgba(14, 31, 21, 0.78)',
    borderWidth: 1,
    borderColor: 'rgba(220, 233, 197, 0.24)',
    borderRadius: 14,
    paddingHorizontal: 12,
    paddingVertical: 8,
    color: COLORS.ivory,
    fontSize: 13,
  },
  qaSendBtn: {
    width: 38,
    height: 38,
    borderRadius: 19,
    backgroundColor: COLORS.lime,
    alignItems: 'center',
    justifyContent: 'center',
  },
  remedySection: {
    backgroundColor: 'rgba(24, 61, 40, 0.42)',
    borderRadius: 18,
    padding: 14,
    borderWidth: 1,
    borderColor: 'rgba(181, 244, 59, 0.3)',
    gap: 10,
  },
  leafCard: {
    backgroundColor: 'rgba(14, 31, 21, 0.78)',
    borderRadius: 16,
    padding: 12,
    borderWidth: 1,
    borderColor: 'rgba(220, 233, 197, 0.2)',
    gap: 8,
  },
  leafTopRow: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 12,
  },
  leafThumb: {
    width: 64,
    height: 64,
    borderRadius: 14,
    borderWidth: 1,
    borderColor: 'rgba(181, 244, 59, 0.35)',
  },
  leafThumbFallback: {
    width: 64,
    height: 64,
    borderRadius: 14,
    backgroundColor: 'rgba(36, 122, 66, 0.4)',
    borderWidth: 1,
    borderColor: 'rgba(181, 244, 59, 0.3)',
    alignItems: 'center',
    justifyContent: 'center',
  },
  leafSci: {
    color: COLORS.sage,
    fontSize: 12,
    fontStyle: 'italic',
  },
  leafMetaRow: {
    flexDirection: 'row',
    alignItems: 'center',
    flexWrap: 'wrap',
    gap: 6,
    marginTop: 2,
  },
  methodPill: {
    backgroundColor: 'rgba(181, 244, 59, 0.18)',
    borderRadius: 999,
    paddingHorizontal: 8,
    paddingVertical: 2,
  },
  methodPillText: {
    color: COLORS.lime,
    fontSize: 10,
    fontWeight: '700',
  },
  leafPart: {
    color: COLORS.sage,
    fontSize: 11,
  },
  leafHow: {
    color: COLORS.sage,
    fontSize: 12,
    lineHeight: 18,
  },
  leafSafety: {
    color: COLORS.sun,
    fontSize: 11,
    lineHeight: 16,
  },
});
