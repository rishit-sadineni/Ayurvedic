import React, { useEffect, useMemo, useRef, useState } from 'react';
import {
  ActivityIndicator,
  Animated,
  Image,
  PanResponder,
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
import { HERO_IMAGES } from '../assets/plantImages';
import { useSettings, useTheme } from '../context/SettingsContext';
import {
  analyzeChatQuery,
  analyzePlantPhoto,
  analyzeSkinPhoto,
  buildSkinAyurvedicRemedyPrompt,
  buildSkinQaPrompt,
  checkBackendHealth,
  fetchPlantDetail,
  parseAnalysisResponse,
  parseSkinAyurvedicRemedy,
  parseSkinQaTurn,
  SKIN_QA_MAX_QUESTIONS,
  validateImageAsset,
} from '../services/api';
import BotanicalCanvas from '../components/BotanicalCanvas';
import { GlassHeader, GlassPillButton, LiquidGlass } from '../components/LiquidGlass';
import PlantDetailModal from '../components/PlantDetailModal';
import LeafResultView from '../components/LeafResultView';
import SkinRegionSelector from '../components/SkinRegionSelector';
import SkinResultView from '../components/SkinResultView';

const FLASH_CYCLE = ['off', 'on', 'auto'];
const ZOOM_STEP = 0.2;

function formatZoomLabel(zoom01) {
  return `${(1 + Math.max(0, Math.min(1, zoom01)) * 3).toFixed(1)}×`;
}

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
  const { theme } = useTheme();

  const [permission, requestPermission] = useCameraPermissions();
  const cameraRef = useRef(null);

  const initialMode =
    route?.params?.mode === 'skin' || settings.defaultScanMode === 'skin'
      ? 'skin'
      : 'plant';

  const [mode, setMode] = useState(initialMode);
  const [facing, setFacing] = useState('back');
  const [flashIdx, setFlashIdx] = useState(0);
  const [zoom, setZoom] = useState(0);
  const zoomRef = useRef(0);
  const pinchStartDist = useRef(null);
  const pinchStartZoom = useRef(0);

  const [cameraOpen, setCameraOpen] = useState(false);
  const [showTips, setShowTips] = useState(false);

  const [capturedUri, setCapturedUri] = useState(null);
  const [capturedAsset, setCapturedAsset] = useState(null);
  const [loading, setLoading] = useState(false);
  const [uploadProgress, setUploadProgress] = useState(0);
  const [statusLabel, setStatusLabel] = useState('');
  const [error, setError] = useState('');
  const [errorIsNetwork, setErrorIsNetwork] = useState(false);
  const [result, setResult] = useState(null);
  const [plantDetail, setPlantDetail] = useState(null);
  const [detailPlantId, setDetailPlantId] = useState(null);

  // Skin 5-step flow state
  const [skinAwaitingApproval, setSkinAwaitingApproval] = useState(false);
  const [skinRegion, setSkinRegion] = useState({ x: 0.5, y: 0.5, ratio: 0.36 });
  const [confirmedSkinRegion, setConfirmedSkinRegion] = useState(null);
  const [skinRemedy, setSkinRemedy] = useState(null);
  const [skinFileMeta, setSkinFileMeta] = useState(null);

  // Optional follow-up Skin Q&A state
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

  const scanBeam = useRef(new Animated.Value(20)).current;

  useEffect(() => {
    const m = route?.params?.mode;
    if (m === 'skin' || m === 'plant') setMode(m);
  }, [route?.params?.mode]);

  useEffect(() => {
    zoomRef.current = zoom;
  }, [zoom]);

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

  // Two-finger pinch-to-zoom PanResponder (only activates when 2 fingers touch)
  const pinchResponder = useMemo(
    () =>
      PanResponder.create({
        onStartShouldSetPanResponder: (evt) => evt.nativeEvent.touches.length === 2,
        onMoveShouldSetPanResponder: (evt) => evt.nativeEvent.touches.length === 2,
        onPanResponderGrant: (evt) => {
          const touches = evt.nativeEvent.touches;
          if (touches.length === 2) {
            const dx = touches[0].pageX - touches[1].pageX;
            const dy = touches[0].pageY - touches[1].pageY;
            pinchStartDist.current = Math.hypot(dx, dy);
            pinchStartZoom.current = zoomRef.current;
          }
        },
        onPanResponderMove: (evt) => {
          const touches = evt.nativeEvent.touches;
          if (touches.length === 2 && pinchStartDist.current) {
            const dx = touches[0].pageX - touches[1].pageX;
            const dy = touches[0].pageY - touches[1].pageY;
            const dist = Math.hypot(dx, dy);
            const delta = (dist - pinchStartDist.current) / 360;
            const next = Math.max(0, Math.min(1, pinchStartZoom.current + delta));
            setZoom(next);
          }
        },
        onPanResponderRelease: () => {
          pinchStartDist.current = null;
        },
        onPanResponderTerminate: () => {
          pinchStartDist.current = null;
        },
      }),
    []
  );

  const adjustZoom = (delta) => {
    triggerHaptic('selection');
    setZoom((z) => Math.max(0, Math.min(1, Number((z + delta).toFixed(2)))));
  };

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

  const resetAllScanState = () => {
    setCapturedUri(null);
    setCapturedAsset(null);
    setResult(null);
    setPlantDetail(null);
    setSkinAwaitingApproval(false);
    setConfirmedSkinRegion(null);
    setSkinRegion({ x: 0.5, y: 0.5, ratio: 0.36 });
    setSkinRemedy(null);
    setError('');
    setErrorIsNetwork(false);
    setCameraOpen(false);
    resetSkinQa();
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
      setSkinQaError(err?.message || 'Unable to contact backend for guided check.');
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
    const meta = {
      fileName: asset?.fileName || validated.filePart.name,
      mimeType: asset?.mimeType || validated.filePart.type,
    };

    setLoading(true);
    setUploadProgress(0);
    setStatusLabel('Checking backend connection...');
    setError('');
    setErrorIsNetwork(false);
    setResult(null);
    setPlantDetail(null);
    setSkinRemedy(null);
    resetSkinQa();
    setSkinFileMeta(scanType === 'skin' ? meta : null);

    try {
      let currentHealth = backendHealth;
      if (!currentHealth) {
        currentHealth = await checkBackendHealth(settings.apiBaseUrl);
        setBackendHealth(currentHealth);
      }

      setStatusLabel('Uploading image...');
      const lang = settings.language || settings.chatLanguage || 'en';
      const opts = {
        language: lang,
        conversationId: settings.conversationId,
        fileMeta: meta,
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

      // Plant <70% threshold escalation to Gemini Vision (only if not already run)
      if (
        scanType === 'plant' &&
        !parsed.isUnsupportedImage &&
        !parsed.isOpenWorldGemini &&
        !parsed.llmProvider.toLowerCase().includes('gemini') &&
        (parsed.isUncertain || parsed.isLowConfidencePlant) &&
        Boolean(currentHealth?.models_ready?.gemini_configured)
      ) {
        setStatusLabel('Confidence < 70% — verifying with Gemini Vision...');
        try {
          const geminiData = await analyzeChatQuery(settings.apiBaseUrl, {
            symptomText:
              'Identify the exact plant species in this photo carefully. If it is outside the 391-species catalog, state the true common name, scientific name, family, and visual traits accurately.',
            language: lang,
            imageUri: uri,
            imageMode: 'plant',
            fileMeta: meta,
            conversationId: settings.conversationId,
          });
          const geminiParsed = parseAnalysisResponse(geminiData);
          if (geminiParsed.hasResult) {
            finalData = geminiData;
            parsed = geminiParsed;
          }
        } catch {
          // keep local result
        }
      }

      // For plant matches, fetch full verified monograph from Rust Knowledge Base
      if (scanType === 'plant' && !parsed.isUnsupportedImage && !parsed.isUncertain) {
        const tp = parsed.plantPredictions[0];
        const lookupKey =
          tp?.plant_id && !String(tp.plant_id).startsWith('SP_')
            ? tp.plant_id
            : tp?.scientific_name || tp?.common_name;
        if (lookupKey) {
          fetchPlantDetail(settings.apiBaseUrl, lookupKey)
            .then((res) => {
              if (res?.plant) setPlantDetail(res.plant);
            })
            .catch(() => {});
        }
      }

      // Skin: fetch direct visual condition + Ayurvedic medicinal leaf remedies via Gemini Vision
      if (scanType === 'skin' && Boolean(currentHealth?.models_ready?.gemini_configured)) {
        const topName =
          parsed.skinPredictions[0]?.condition_label ||
          parsed.skinPredictions[0]?.condition_name ||
          '';
        const topConf =
          parsed.skinRaw?.top_confidence ?? parsed.skinPredictions[0]?.confidence ?? 0;
        const hintParts = [];
        if (topName) hintParts.push(`DenseNet201 top match: ${topName} (${Math.round(topConf * 100)}%)`);
        if (parsed.skinRaw?.uncertainty_note) hintParts.push(parsed.skinRaw.uncertainty_note);

        setStatusLabel('Matching Ayurvedic medicinal leaves...');
        try {
          const remedyResp = await analyzeChatQuery(settings.apiBaseUrl, {
            symptomText: buildSkinAyurvedicRemedyPrompt({
              initialHint: hintParts.join('. '),
              language: lang,
            }),
            language: lang,
            imageUri: uri,
            imageMode: 'skin',
            fileMeta: meta,
            conversationId: `skinrem_${Date.now()}`,
          });
          const parsedRemedy = parseSkinAyurvedicRemedy(remedyResp?.answer);
          if (parsedRemedy?.ok) setSkinRemedy(parsedRemedy);
        } catch {
          // keep DenseNet201 result
        }
      }

      setResult(finalData);

      const reportTitle =
        scanType === 'skin'
          ? parsed.skinPredictions[0]?.condition_label ||
            parsed.skinPredictions[0]?.condition_name ||
            'Skin Screening'
          : parsed.plantPredictions[0]?.common_name || 'Plant Scan';

      if (!parsed.isUnsupportedImage) {
        addReport({
          type: scanType === 'skin' ? 'Skin' : 'Plant',
          title: parsed.isUncertain ? `${reportTitle} (Uncertain)` : reportTitle,
          mocked: parsed.isMock,
          summary: parsed.oodWarning || parsed.answer || parsed.disclaimer || '',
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

  const handleImagePickedOrCaptured = async (asset) => {
    setCapturedUri(asset.uri);
    setCapturedAsset(asset);
    setCameraOpen(false);
    setResult(null);
    setPlantDetail(null);
    setSkinRemedy(null);
    setError('');
    setErrorIsNetwork(false);
    resetSkinQa();

    if (mode === 'skin') {
      // STEP 1–2: Show uploaded image + affected area circle and ask user approval before analyzing
      setSkinRegion({ x: 0.5, y: 0.5, ratio: 0.36 });
      setConfirmedSkinRegion(null);
      setSkinAwaitingApproval(true);
    } else {
      await handlePhotoAnalysis(asset, 'plant');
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
      setSkinAwaitingApproval(false);
      setZoom(0);
      return;
    }
    if (!cameraRef.current || loading) return;
    try {
      triggerHaptic('selection');
      const photo = await cameraRef.current.takePictureAsync({ quality: 0.9 });
      if (photo?.uri) {
        await handleImagePickedOrCaptured(photo);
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
      await handleImagePickedOrCaptured(picked.assets[0]);
    }
  };

  const parsedResult = parseAnalysisResponse(result);
  const topPlant = parsedResult.plantPredictions[0] || null;
  const flashMode = FLASH_CYCLE[flashIdx];
  const initials = (settings.userName || 'EX').slice(0, 2).toUpperCase();

  return (
    <BotanicalCanvas>
      <SafeAreaView style={{ flex: 1 }} edges={['top']}>
        <GlassHeader
          title={t.identify.title}
          subtitle={t.identify.subtitle}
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
          {/* 2-Mode Switcher: Leaf Scan | Skin Scan */}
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
                    if (item.id !== mode) resetAllScanState();
                    setMode(item.id);
                  }}
                  style={[styles.modePill, active && { backgroundColor: theme.lime }]}
                >
                  <Ionicons
                    name={item.icon}
                    size={15}
                    color={active ? theme.accentText : theme.sage}
                  />
                  <Text
                    numberOfLines={1}
                    style={[
                      styles.modeLabel,
                      { color: active ? theme.accentText : theme.sage },
                    ]}
                  >
                    {item.label}
                  </Text>
                </Pressable>
              );
            })}
          </LiquidGlass>

          {/* SKIN STEP 1–2: Area Selection & User Approval */}
          {mode === 'skin' && skinAwaitingApproval && capturedUri && !loading && (
            <SkinRegionSelector
              imageUri={capturedUri}
              region={skinRegion}
              onChangeRegion={setSkinRegion}
              backendLocalized={false}
              onReselectPhoto={() => {
                setSkinAwaitingApproval(false);
                setCapturedUri(null);
                setCapturedAsset(null);
              }}
              onApprove={async () => {
                setConfirmedSkinRegion({ ...skinRegion });
                setSkinAwaitingApproval(false);
                if (capturedAsset) {
                  await handlePhotoAnalysis(capturedAsset, 'skin');
                }
              }}
            />
          )}

          {/* LIVE CAMERA / SCANNER CARD (hidden while viewing Skin approval step) */}
          {!(mode === 'skin' && skinAwaitingApproval) && !result && (
            <LiquidGlass level={2} borderRadius={28} contentStyle={{ padding: 12 }}>
              <View
                style={[styles.scanFrame, { backgroundColor: theme.bg }]}
                {...(cameraOpen ? pinchResponder.panHandlers : {})}
              >
                {cameraOpen ? (
                  <CameraView
                    ref={cameraRef}
                    style={styles.previewMedia}
                    facing={facing}
                    zoom={zoom}
                    flash={facing === 'back' ? flashMode : 'off'}
                    enableTorch={facing === 'back' && flashMode === 'on'}
                  />
                ) : capturedUri ? (
                  <Image source={{ uri: capturedUri }} style={styles.previewMedia} />
                ) : mode === 'plant' ? (
                  <Image source={HERO_IMAGES.tulsi} style={styles.previewMedia} />
                ) : (
                  <View style={[styles.skinGuideWrap, { backgroundColor: 'rgba(11, 59, 43, 0.92)' }]}>
                    <View style={styles.skinReticleOuter}>
                      <View style={styles.skinReticleInner}>
                        <Ionicons name="scan-outline" size={32} color="#8BCB55" />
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

                {/* Live Camera Controls: Flash / Flip + Zoom */}
                {cameraOpen && (
                  <>
                    <View style={styles.camControls}>
                      {facing === 'back' && (
                        <Pressable
                          onPress={() => {
                            triggerHaptic('selection');
                            setFlashIdx((i) => (i + 1) % FLASH_CYCLE.length);
                          }}
                          hitSlop={8}
                          style={[
                            styles.camCtrlPill,
                            flashMode !== 'off' && { borderColor: '#8BCB55' },
                          ]}
                        >
                          <Ionicons
                            name={flashMode === 'off' ? 'flash-off-outline' : 'flash'}
                            size={15}
                            color={flashMode !== 'off' ? '#8BCB55' : '#F8F6ED'}
                          />
                          <Text style={styles.camCtrlText}>{flashMode.toUpperCase()}</Text>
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
                        style={styles.camCtrlPill}
                      >
                        <Ionicons name="camera-reverse-outline" size={16} color="#F8F6ED" />
                      </Pressable>
                    </View>

                    {/* Zoom Bar (− / 1.0× / +) */}
                    <View style={styles.zoomBar}>
                      <Pressable
                        onPress={() => adjustZoom(-ZOOM_STEP)}
                        hitSlop={8}
                        style={styles.zoomBtn}
                        accessibilityLabel="Zoom out"
                      >
                        <Ionicons name="remove" size={16} color="#F8F6ED" />
                      </Pressable>
                      <Text style={styles.zoomLabel}>{formatZoomLabel(zoom)}</Text>
                      <Pressable
                        onPress={() => adjustZoom(ZOOM_STEP)}
                        hitSlop={8}
                        style={styles.zoomBtn}
                        accessibilityLabel="Zoom in"
                      >
                        <Ionicons name="add" size={16} color="#F8F6ED" />
                      </Pressable>
                    </View>
                  </>
                )}

                {loading && (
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
              </View>

              <View style={styles.shutterBar}>
                <Pressable onPress={handlePickGallery} style={styles.sideAction}>
                  <View
                    style={[
                      styles.sideCircle,
                      { backgroundColor: theme.surfaceSoft, borderColor: theme.glassBorder },
                    ]}
                  >
                    <Ionicons name="images-outline" size={20} color={theme.ink} />
                  </View>
                  <Text style={[styles.sideLabel, { color: theme.sage }]}>
                    {t.identify.library}
                  </Text>
                </Pressable>

                <Pressable
                  onPress={handleTakePhoto}
                  disabled={loading}
                  style={[styles.shutterBtn, { backgroundColor: theme.lime }]}
                  accessibilityLabel="Capture or open camera"
                >
                  {loading ? (
                    <ActivityIndicator color={theme.accentText} />
                  ) : (
                    <Ionicons
                      name={cameraOpen ? 'aperture' : 'camera'}
                      size={26}
                      color={theme.accentText}
                    />
                  )}
                </Pressable>

                <Pressable
                  onPress={() => {
                    if (capturedUri || cameraOpen) resetAllScanState();
                    else setShowTips((v) => !v);
                  }}
                  style={styles.sideAction}
                >
                  <View
                    style={[
                      styles.sideCircle,
                      { backgroundColor: theme.surfaceSoft, borderColor: theme.glassBorder },
                    ]}
                  >
                    <Ionicons
                      name={capturedUri || cameraOpen ? 'refresh' : 'bulb-outline'}
                      size={20}
                      color={capturedUri || cameraOpen ? theme.ink : theme.sun}
                    />
                  </View>
                  <Text style={[styles.sideLabel, { color: theme.sage }]}>
                    {capturedUri || cameraOpen ? t.identify.retake : t.identify.tips}
                  </Text>
                </Pressable>
              </View>

              {showTips && !capturedUri && (
                <View style={[styles.tipsBanner, { backgroundColor: theme.inputBg, borderColor: theme.divider }]}>
                  <Text style={[styles.tipsText, { color: theme.sage }]}>
                    {mode === 'plant' ? t.identify.leafTip : t.identify.skinTip}
                  </Text>
                </View>
              )}
            </LiquidGlass>
          )}

          {/* Error Banner */}
          {error ? (
            <LiquidGlass
              level={2}
              borderRadius={18}
              style={{ borderColor: theme.redBorder }}
              contentStyle={{ padding: 14, gap: 10 }}
            >
              <Text style={{ color: theme.redText, fontSize: 13 }}>{error}</Text>
              {errorIsNetwork ? (
                <GlassPillButton
                  variant="glass"
                  title="Open Settings"
                  onPress={() => navigation.navigate('Settings')}
                  style={{ minHeight: 38 }}
                />
              ) : null}
            </LiquidGlass>
          ) : null}

          {/* LEAF IDENTIFICATION RESULT PAGE */}
          {result && mode === 'plant' && (
            <LeafResultView
              capturedUri={capturedUri}
              parsedResult={parsedResult}
              plantDetail={plantDetail}
              isSaved={Boolean(topPlant?.plant_id && settings.savedPlants.includes(topPlant.plant_id))}
              onSavePlant={() => topPlant?.plant_id && toggleSavedPlant(topPlant.plant_id)}
              onOpenDetail={(id) => id && setDetailPlantId(id)}
              onScanAnother={resetAllScanState}
              onAskAi={() => {
                if (capturedUri) {
                  setStagedAttachment({ uri: capturedUri, mode: 'plant' });
                } else if (topPlant?.common_name && !parsedResult.isUncertain) {
                  setStagedAiPrompt(`Tell me about ${topPlant.common_name}`);
                }
                navigation.navigate('AI');
              }}
            />
          )}

          {/* SKIN RESULT + MEDICINAL PLANT RECOMMENDATIONS (Steps 4–5) */}
          {result && mode === 'skin' && (
            <>
              <SkinResultView
                capturedUri={capturedUri}
                confirmedRegion={confirmedSkinRegion}
                parsedResult={parsedResult}
                skinRemedy={skinRemedy}
                onOpenPlantDetail={(id) => id && setDetailPlantId(id)}
                onScanAnother={resetAllScanState}
                onStartFollowUp={
                  !skinQaActive && !skinQaFinal
                    ? () => startSkinQa(capturedUri, skinFileMeta, parsedResult)
                    : null
                }
                onAskAi={() => {
                  if (capturedUri) setStagedAttachment({ uri: capturedUri, mode: 'skin' });
                  navigation.navigate('AI');
                }}
              />

              {(skinQaActive || skinQaFinal) && (
                <LiquidGlass
                  level={2}
                  borderRadius={22}
                  contentStyle={{ padding: 14, gap: 10 }}
                >
                  <View style={styles.qaHead}>
                    <View style={{ flexDirection: 'row', alignItems: 'center', gap: 6, flex: 1 }}>
                      <Ionicons name="help-circle" size={16} color={theme.lime} />
                      <Text style={[styles.qaTitle, { color: theme.lime }]}>
                        {skinQaFinal
                          ? 'Follow-Up Summary'
                          : `Follow-Up Question ${Math.min(skinQaHistory.length + 1, SKIN_QA_MAX_QUESTIONS)}/${SKIN_QA_MAX_QUESTIONS}`}
                      </Text>
                    </View>
                    <Pressable onPress={() => startSkinQa(capturedUri, skinFileMeta, parsedResult)}>
                      <Text style={{ color: theme.sage, fontSize: 12, fontWeight: '700' }}>
                        Restart
                      </Text>
                    </Pressable>
                  </View>

                  {skinQaHistory.map((h, i) => (
                    <Text key={i} style={{ color: theme.muted, fontSize: 11, lineHeight: 16 }}>
                      Q{i + 1}: {h.question} → <Text style={{ color: theme.lime }}>{h.answer}</Text>
                    </Text>
                  ))}

                  {skinQaLoading ? (
                    <View style={{ flexDirection: 'row', alignItems: 'center', gap: 8, paddingVertical: 6 }}>
                      <ActivityIndicator size="small" color={theme.lime} />
                      <Text style={{ color: theme.sage, fontSize: 12 }}>Analyzing your answer...</Text>
                    </View>
                  ) : skinQaError ? (
                    <View style={{ gap: 8 }}>
                      <Text style={{ color: theme.redText, fontSize: 12 }}>{skinQaError}</Text>
                      <GlassPillButton
                        variant="glass"
                        title="Retry"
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
                    <View style={{ gap: 8 }}>
                      <Text style={{ color: theme.ink, fontSize: 16, fontWeight: '800' }}>
                        {skinQaFinal.likelyCondition}
                      </Text>
                      {skinQaFinal.summary ? (
                        <Text style={{ color: theme.sage, fontSize: 13, lineHeight: 19 }}>
                          {skinQaFinal.summary}
                        </Text>
                      ) : null}
                      {skinQaFinal.ayurvedicRemedies?.map((item, idx) => (
                        <Text key={idx} style={{ color: theme.ink, fontSize: 12, lineHeight: 18 }}>
                          • {item}
                        </Text>
                      ))}
                      {skinQaFinal.selfCare?.map((item, idx) => (
                        <Text key={idx} style={{ color: theme.sage, fontSize: 12, lineHeight: 18 }}>
                          • {item}
                        </Text>
                      ))}
                    </View>
                  ) : skinQaQuestion ? (
                    <View style={{ gap: 10 }}>
                      <Text style={{ color: theme.ink, fontSize: 15, fontWeight: '700', lineHeight: 21 }}>
                        {skinQaQuestion}
                      </Text>
                      <View style={{ flexDirection: 'row', flexWrap: 'wrap', gap: 8 }}>
                        {skinQaOptions.map((opt) => (
                          <Pressable
                            key={opt}
                            onPress={() => answerSkinQa(opt)}
                            style={[
                              styles.qaOptionChip,
                              { backgroundColor: theme.surfaceSoft, borderColor: theme.glassBorderStrong },
                            ]}
                          >
                            <Text style={{ color: theme.ink, fontSize: 13, fontWeight: '700' }}>
                              {opt}
                            </Text>
                          </Pressable>
                        ))}
                      </View>
                      <View style={{ flexDirection: 'row', gap: 8, alignItems: 'center' }}>
                        <TextInput
                          value={skinQaInput}
                          onChangeText={setSkinQaInput}
                          placeholder="Or type your answer..."
                          placeholderTextColor={theme.muted}
                          style={[
                            styles.qaInput,
                            {
                              color: theme.ink,
                              backgroundColor: theme.inputBg,
                              borderColor: theme.glassBorder,
                            },
                          ]}
                          onSubmitEditing={() => answerSkinQa(skinQaInput)}
                          returnKeyType="send"
                        />
                        <Pressable
                          onPress={() => answerSkinQa(skinQaInput)}
                          style={[styles.qaSendBtn, { backgroundColor: theme.lime }]}
                        >
                          <Ionicons name="send" size={16} color={theme.accentText} />
                        </Pressable>
                      </View>
                    </View>
                  ) : null}
                </LiquidGlass>
              )}
            </>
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
  modeLabel: {
    fontSize: 12,
    fontWeight: '700',
  },
  scanFrame: {
    height: 340,
    borderRadius: 22,
    overflow: 'hidden',
    position: 'relative',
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
  },
  skinReticleOuter: {
    width: 92,
    height: 92,
    borderRadius: 46,
    borderWidth: 1.5,
    borderColor: 'rgba(139, 203, 85, 0.5)',
    backgroundColor: 'rgba(22, 131, 74, 0.35)',
    alignItems: 'center',
    justifyContent: 'center',
  },
  skinReticleInner: {
    width: 64,
    height: 64,
    borderRadius: 32,
    backgroundColor: 'rgba(11, 59, 43, 0.85)',
    alignItems: 'center',
    justifyContent: 'center',
  },
  skinGuideTitle: {
    color: '#F8F6ED',
    fontSize: 16,
    fontWeight: '700',
    textAlign: 'center',
  },
  skinGuideSub: {
    color: '#DCE9C5',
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
    borderColor: 'rgba(248, 246, 237, 0.92)',
  },
  cornerTL: { top: 0, left: 0, borderTopWidth: 3, borderLeftWidth: 3, borderTopLeftRadius: 14 },
  cornerTR: { top: 0, right: 0, borderTopWidth: 3, borderRightWidth: 3, borderTopRightRadius: 14 },
  cornerBL: { bottom: 0, left: 0, borderBottomWidth: 3, borderLeftWidth: 3, borderBottomLeftRadius: 14 },
  cornerBR: { bottom: 0, right: 0, borderBottomWidth: 3, borderRightWidth: 3, borderBottomRightRadius: 14 },
  camControls: {
    position: 'absolute',
    top: 12,
    right: 12,
    zIndex: 20,
    flexDirection: 'row',
    gap: 8,
  },
  camCtrlPill: {
    minHeight: 36,
    flexDirection: 'row',
    alignItems: 'center',
    gap: 5,
    backgroundColor: 'rgba(11, 59, 43, 0.82)',
    paddingHorizontal: 12,
    paddingVertical: 7,
    borderRadius: 999,
    borderWidth: 1,
    borderColor: 'rgba(220, 233, 197, 0.34)',
  },
  camCtrlText: {
    color: '#F8F6ED',
    fontSize: 11,
    fontWeight: '700',
  },
  zoomBar: {
    position: 'absolute',
    bottom: 12,
    alignSelf: 'center',
    zIndex: 20,
    flexDirection: 'row',
    alignItems: 'center',
    gap: 10,
    backgroundColor: 'rgba(11, 59, 43, 0.84)',
    paddingHorizontal: 10,
    paddingVertical: 5,
    borderRadius: 999,
    borderWidth: 1,
    borderColor: 'rgba(220, 233, 197, 0.3)',
  },
  zoomBtn: {
    width: 28,
    height: 28,
    borderRadius: 14,
    backgroundColor: 'rgba(255, 255, 255, 0.12)',
    alignItems: 'center',
    justifyContent: 'center',
  },
  zoomLabel: {
    color: '#F8F6ED',
    fontSize: 12,
    fontWeight: '800',
    minWidth: 34,
    textAlign: 'center',
  },
  scanLaserWrap: {
    position: 'absolute',
    left: 22,
    right: 22,
    top: 16,
  },
  scanLaserLine: {
    height: 2.5,
    backgroundColor: '#8BCB55',
  },
  scanLaserGlow: {
    height: 44,
    backgroundColor: 'rgba(139, 203, 85, 0.25)',
  },
  progressOverlay: {
    position: 'absolute',
    left: 14,
    right: 14,
    bottom: 14,
    borderRadius: 14,
    paddingHorizontal: 12,
    paddingVertical: 10,
    backgroundColor: 'rgba(11, 59, 43, 0.92)',
    borderWidth: 1,
    borderColor: 'rgba(139, 203, 85, 0.45)',
    gap: 6,
  },
  progressText: {
    color: '#8BCB55',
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
    backgroundColor: '#8BCB55',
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
    borderWidth: 1,
    alignItems: 'center',
    justifyContent: 'center',
  },
  sideLabel: {
    fontSize: 11,
    fontWeight: '700',
  },
  shutterBtn: {
    width: 66,
    height: 66,
    borderRadius: 33,
    borderWidth: 4,
    borderColor: 'rgba(139, 203, 85, 0.35)',
    alignItems: 'center',
    justifyContent: 'center',
    shadowColor: '#8BCB55',
    shadowOpacity: 0.4,
    shadowRadius: 14,
    elevation: 8,
  },
  tipsBanner: {
    marginTop: 10,
    borderRadius: 14,
    borderWidth: 1,
    paddingHorizontal: 12,
    paddingVertical: 9,
  },
  tipsText: {
    fontSize: 12,
    lineHeight: 17,
    textAlign: 'center',
  },
  qaHead: {
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
    gap: 8,
  },
  qaTitle: {
    fontSize: 12,
    fontWeight: '800',
    textTransform: 'uppercase',
    letterSpacing: 0.6,
  },
  qaOptionChip: {
    borderWidth: 1,
    borderRadius: 999,
    paddingHorizontal: 14,
    paddingVertical: 8,
  },
  qaInput: {
    flex: 1,
    borderWidth: 1,
    borderRadius: 14,
    paddingHorizontal: 12,
    paddingVertical: 8,
    fontSize: 13,
  },
  qaSendBtn: {
    width: 38,
    height: 38,
    borderRadius: 19,
    alignItems: 'center',
    justifyContent: 'center',
  },
});
