import { useEffect, useRef, useState } from 'react';
import { useNavigate, useSearchParams } from 'react-router-dom';
import { AnimatePresence, motion } from 'motion/react';
import {
  ArrowRight,
  Bookmark,
  Camera,
  Check,
  Droplets,
  ImagePlus,
  Leaf,
  Lightbulb,
  RefreshCw,
  ScanLine,
  ShieldAlert,
  Sparkles,
  Sun,
  SwitchCamera,
  Thermometer,
  Zap,
  ZapOff,
} from 'lucide-react';
import { analyzePlant, analyzeSkin } from '../../services/api';
import { useAnalysis } from '../../context/AnalysisContext';
import { useMobileApp } from '../../context/MobileAppContext';
import { GlassButton, GlassCard, GlassTab } from '../../components/mobile/glass';
import { APPLE_SPRING, BOUNCE_SPRING } from '../../theme/mobileMotion';

export default function MobileIdentifyPage({ basePath = '/m' }) {
  const navigate = useNavigate();
  const [searchParams] = useSearchParams();
  const param = searchParams.get('mode');
  const initialTab = param === 'skin' ? 'skin' : 'plant';

  const { setLatestAnalysis } = useAnalysis();
  const { t, prefs, toggleSavedPlant, addReport, triggerHaptic } = useMobileApp();

  const [mode, setMode] = useState(initialTab);
  const [cameraActive, setCameraActive] = useState(false);
  const [torchOn, setTorchOn] = useState(false);
  const [facingMode, setFacingMode] = useState('environment');
  const [cameraError, setCameraError] = useState('');
  const [showTips, setShowTips] = useState(false);
  const [selectedFile, setSelectedFile] = useState(null);
  const [previewUrl, setPreviewUrl] = useState('');
  const [previewBroken, setPreviewBroken] = useState(false);
  const [scanning, setScanning] = useState(false);
  const [error, setError] = useState('');
  const [result, setResult] = useState(null);

  const videoRef = useRef(null);
  const streamRef = useRef(null);
  const fileInputRef = useRef(null);

  useEffect(() => {
    const m = searchParams.get('mode');
    if (m === 'skin' || m === 'plant') {
      setMode(m);
    }
  }, [searchParams]);

  const stopCamera = () => {
    if (streamRef.current) {
      streamRef.current.getTracks().forEach((tr) => tr.stop());
      streamRef.current = null;
    }
    setTorchOn(false);
    setCameraActive(false);
  };

  useEffect(() => () => stopCamera(), []);

  const startLiveCamera = async (nextFacing = facingMode) => {
    setCameraError('');
    setError('');
    if (!navigator.mediaDevices?.getUserMedia) {
      setCameraError('Live camera unavailable in this browser context. Use Library upload below.');
      return;
    }
    if (streamRef.current) {
      streamRef.current.getTracks().forEach((tr) => tr.stop());
      streamRef.current = null;
    }
    setTorchOn(false);
    try {
      const stream = await navigator.mediaDevices.getUserMedia({
        video: { facingMode: { ideal: nextFacing } },
        audio: false,
      });
      streamRef.current = stream;
      setCameraActive(true);
      setTimeout(() => {
        if (videoRef.current) videoRef.current.srcObject = stream;
      }, 60);
    } catch (err) {
      setCameraError(err.message || 'Camera permission denied. Use Library upload below.');
    }
  };

  const toggleTorch = async () => {
    const track = streamRef.current?.getVideoTracks?.()?.[0];
    if (!track?.applyConstraints) {
      setCameraError('Flash torch is unavailable in this browser.');
      return;
    }
    const next = !torchOn;
    try {
      await track.applyConstraints({ advanced: [{ torch: next }] });
      setTorchOn(next);
      setCameraError('');
    } catch {
      setCameraError('Flash torch is not supported on this device/browser camera.');
    }
  };

  const captureFromVideo = () => {
    if (!videoRef.current) return;
    const video = videoRef.current;
    const canvas = document.createElement('canvas');
    canvas.width = video.videoWidth || 640;
    canvas.height = video.videoHeight || 480;
    const ctx = canvas.getContext('2d');
    ctx.drawImage(video, 0, 0, canvas.width, canvas.height);
    canvas.toBlob(
      (blob) => {
        if (!blob) return;
        const captured = new File([blob], `${mode}_capture.jpg`, { type: 'image/jpeg' });
        stopCamera();
        handleFileChosen(captured);
        runImageScan(captured);
      },
      'image/jpeg',
      0.9
    );
  };

  const handleFileChosen = (file) => {
    if (!file) return false;
    const mime = String(file.type || '').toLowerCase();
    const ext = file.name?.split('.').pop()?.toLowerCase() || '';
    const validExt = ['jpg', 'jpeg', 'png', 'webp', 'heic', 'heif', 'avif', 'bmp', 'gif', 'tif', 'tiff'];
    if (mime && !mime.startsWith('image/') && !validExt.includes(ext)) {
      setError('Unsupported file format. Please choose an image file (JPEG, PNG, WebP, HEIC, AVIF, etc.).');
      return false;
    }
    if (file.size > 10 * 1024 * 1024) {
      setError('Image exceeds 10 MB upload limit.');
      return false;
    }
    if (previewUrl) URL.revokeObjectURL(previewUrl);
    setSelectedFile(file);
    setPreviewUrl(URL.createObjectURL(file));
    setPreviewBroken(false);
    setResult(null);
    setError('');
    return true;
  };

  const runImageScan = async (fileOverride) => {
    const targetFile = fileOverride || selectedFile;
    if (!targetFile) {
      setError('Capture or choose an image first.');
      return;
    }
    triggerHaptic(14);
    setScanning(true);
    setError('');
    try {
      const data = mode === 'skin' ? await analyzeSkin(targetFile) : await analyzePlant(targetFile);
      setResult(data);
      setLatestAnalysis(data);
      addReport(data);
    } catch (err) {
      setError(err.response?.data?.error || err.message || 'Scan failed.');
    } finally {
      setScanning(false);
    }
  };

  const plantPreds = result?.plantIdentification?.topPredictions || [];
  const skinPreds = result?.symptomIdentification?.skinAnalysis?.predictions || [];
  const topPlant = plantPreds[0];
  const isTopPlantSaved = topPlant && prefs.savedPlants.includes(topPlant.plant_id);
  const gradcamUrl =
    result?.plantIdentification?.gradcam?.heatmap_preview_data_url ||
    result?.symptomIdentification?.skinAnalysis?.gradcam?.heatmap_preview_data_url;

  return (
    <div className="space-y-5">
      <GlassTab
        activeId={mode}
        onChange={(next) => {
          stopCamera();
          const switchingDomain = next !== mode;
          setMode(next);
          setResult(null);
          if (switchingDomain) {
            setSelectedFile(null);
            setPreviewUrl('');
          }
          setError('');
        }}
        items={[
          { id: 'plant', label: t.identify.modeCamera, icon: <Leaf className="h-3.5 w-3.5" aria-hidden="true" /> },
          { id: 'skin', label: t.identify.modeGallery, icon: <ScanLine className="h-3.5 w-3.5" aria-hidden="true" /> },
        ]}
      />

      <div className="space-y-4">
        {/* Reference Screen 3: Deep Botanical Scanner + Glowing Laser Beam */}
        <GlassCard level={2} className="overflow-hidden p-3">
          <div className="relative flex h-[360px] flex-col items-center justify-center overflow-hidden rounded-[1.75rem] bg-[#0E1F15]">
            {cameraActive ? (
              <>
                <video
                  ref={videoRef}
                  autoPlay
                  playsInline
                  muted
                  className="h-full w-full object-cover"
                />
                <div className="absolute right-3 top-3 z-20 flex items-center gap-2">
                  {facingMode === 'environment' && (
                    <button
                      type="button"
                      onClick={toggleTorch}
                      aria-label={torchOn ? 'Turn flash off' : 'Turn flash on'}
                      className={`inline-flex min-h-[36px] items-center gap-1 rounded-full border px-3 py-1 text-[11px] font-bold backdrop-blur-md transition ${
                        torchOn
                          ? 'border-[#B5F43B] bg-[#247A42]/85 text-[#B5F43B]'
                          : 'border-white/25 bg-[#0E1F15]/80 text-[#F5F2DF]'
                      }`}
                    >
                      {torchOn ? <Zap className="h-3.5 w-3.5" /> : <ZapOff className="h-3.5 w-3.5" />}
                      {torchOn ? 'ON' : 'OFF'}
                    </button>
                  )}
                  <button
                    type="button"
                    onClick={() => {
                      const next = facingMode === 'environment' ? 'user' : 'environment';
                      setFacingMode(next);
                      startLiveCamera(next);
                    }}
                    aria-label="Flip camera"
                    className="inline-flex h-9 w-9 items-center justify-center rounded-full border border-white/25 bg-[#0E1F15]/80 text-[#F5F2DF] backdrop-blur-md"
                  >
                    <SwitchCamera className="h-4 w-4" />
                  </button>
                </div>
              </>
            ) : previewUrl && !previewBroken ? (
              <img
                src={previewUrl}
                alt="Uploaded specimen preview"
                onError={() => setPreviewBroken(true)}
                className="h-full w-full object-cover"
              />
            ) : previewUrl && previewBroken ? (
              gradcamUrl ? (
                <img
                  src={gradcamUrl}
                  alt="Grad-CAM analyzed specimen view"
                  className="h-full w-full object-cover"
                />
              ) : (
                <div className="flex h-full w-full flex-col items-center justify-center gap-2 bg-[#122C1D] px-6 text-center">
                  <Sparkles className="h-9 w-9 text-[#B5F43B]" aria-hidden="true" />
                  <p className="font-editorial text-base font-bold text-[#F5F2DF]">
                    {selectedFile?.name || 'Image Uploaded'}
                  </p>
                  <p className="text-xs text-[#DCE9C5]">
                    {scanning ? 'Processing image format on server...' : 'Decoded cleanly for AI analysis'}
                  </p>
                </div>
              )
            ) : mode === 'plant' ? (
              <img
                src="/images/hero/tulsi-pot.jpg"
                alt="Botanical leaf scan guide"
                className="h-full w-full object-cover"
              />
            ) : (
              /* Clean Minimalist Deep Botanical Skin Scan Guide */
              <div className="flex h-full w-full flex-col items-center justify-center gap-3 bg-gradient-to-b from-[#183D28]/90 via-[#122C1D] to-[#0B1910] px-8 text-center">
                <div className="flex h-24 w-24 items-center justify-center rounded-full border border-[#B5F43B]/45 bg-[#247A42]/35 shadow-[0_0_28px_rgba(181,244,59,0.28)]">
                  <div className="flex h-16 w-16 items-center justify-center rounded-full bg-[#0E1F15]/80">
                    <ScanLine className="h-8 w-8 text-[#B5F43B]" aria-hidden="true" />
                  </div>
                </div>
                <p className="font-editorial text-lg font-bold text-[#F5F2DF]">
                  Skin Condition Scanner
                </p>
                <p className="max-w-xs text-xs leading-relaxed text-[#DCE9C5]">
                  Tap Capture to start live camera or pick a clear close-up photo from Library.
                </p>
              </div>
            )}

            {/* Glowing Focus Corner Brackets */}
            <div aria-hidden="true" className="pointer-events-none absolute inset-6">
              <span className="absolute left-0 top-0 h-8 w-8 rounded-tl-2xl border-l-[3px] border-t-[3px] border-[#F5F2DF]/90" />
              <span className="absolute right-0 top-0 h-8 w-8 rounded-tr-2xl border-r-[3px] border-t-[3px] border-[#F5F2DF]/90" />
              <span className="absolute bottom-0 left-0 h-8 w-8 rounded-bl-2xl border-b-[3px] border-l-[3px] border-[#F5F2DF]/90" />
              <span className="absolute bottom-0 right-0 h-8 w-8 rounded-br-2xl border-b-[3px] border-r-[3px] border-[#F5F2DF]/90" />
            </div>

            {/* Neon Lime Laser Scan Beam (Reference Screen 3) */}
            {!result && (
              <div aria-hidden="true" className="pointer-events-none absolute inset-x-6 top-8 bottom-16 overflow-hidden rounded-2xl">
                <div className="animate-scan-beam">
                  <div className="h-[2.5px] w-full bg-[#B5F43B] shadow-[0_0_22px_5px_rgba(181,244,59,0.85)]" />
                  <div className="h-16 w-full bg-gradient-to-b from-[#B5F43B]/30 to-transparent" />
                </div>
              </div>
            )}

            {/* Screen 3 Translucent Floating Result Card inside Scan Frame */}
            <AnimatePresence>
              {(topPlant || skinPreds[0]) && !scanning && (
                <motion.div
                  initial={{ opacity: 0, y: 20, scale: 0.96 }}
                  animate={{ opacity: 1, y: 0, scale: 1 }}
                  exit={{ opacity: 0, y: 20 }}
                  transition={APPLE_SPRING}
                  className="glass-level-3 absolute inset-x-3 bottom-3 flex items-center justify-between gap-3 rounded-2xl p-3"
                >
                  <div className="flex min-w-0 items-center gap-3">
                    <img
                      src={topPlant ? `/images/species/${topPlant.plant_id}.jpg` : !previewBroken ? previewUrl : gradcamUrl || '/images/hero/tulsi-pot.jpg'}
                      alt=""
                      className="h-12 w-12 shrink-0 rounded-xl object-cover"
                    />
                    <div className="min-w-0">
                      <div className="flex items-center gap-1.5">
                        <p className="truncate font-editorial text-sm font-bold text-[#F5F2DF]">
                          {topPlant ? topPlant.common_name : skinPreds[0].condition_label || skinPreds[0].condition_name}
                        </p>
                        <span className="shrink-0 rounded-full bg-[#B5F43B] px-2 py-0.5 text-[10px] font-bold text-[#0E1F15]">
                          ✓ {Math.round(((topPlant || skinPreds[0]).confidence || 0) * 100)}%
                        </span>
                      </div>
                      <p className="truncate text-[11px] text-[#DCE9C5]">
                        {topPlant ? topPlant.scientific_name : skinPreds[0].condition_id}
                      </p>
                    </div>
                  </div>

                  {topPlant && (
                    <button
                      type="button"
                      onClick={() => navigate(`${basePath}/plant/${encodeURIComponent(topPlant.plant_id)}`)}
                      aria-label="Open full plant details"
                      className="inline-flex h-10 w-10 shrink-0 items-center justify-center rounded-full bg-[#B5F43B]/20 text-[#B5F43B] hover:bg-[#B5F43B]/35"
                    >
                      <ArrowRight className="h-4 w-4" aria-hidden="true" />
                    </button>
                  )}
                </motion.div>
              )}
            </AnimatePresence>

            {scanning && (
              <div className="glass-level-3 absolute top-4 rounded-full px-4 py-1.5 text-xs font-bold text-[#B5F43B]">
                {t.identify.scanning}
              </div>
            )}
          </div>

          {cameraError && (
            <p className="mt-2.5 rounded-2xl border border-[#F5C94E]/40 bg-[#F5C94E]/15 px-3.5 py-2 text-xs text-[#F5C94E]">
              {cameraError}
            </p>
          )}

          {/* Action Dock: Library | Neon Lime Shutter | Tips / Retake */}
          <div className="mt-4 flex items-center justify-around px-2 pb-1">
            <button
              type="button"
              onClick={() => fileInputRef.current?.click()}
              className="flex flex-col items-center gap-1 text-[11px] font-semibold text-[#DCE9C5] hover:text-white"
            >
              <span className="glass-level-1 flex h-12 w-12 items-center justify-center rounded-full text-[#F5F2DF]">
                <ImagePlus className="h-5 w-5" aria-hidden="true" />
              </span>
              Library
            </button>

            <motion.button
              type="button"
              whileTap={{ scale: 0.9 }}
              transition={BOUNCE_SPRING}
              disabled={scanning}
              onClick={() => {
                if (cameraActive) captureFromVideo();
                else if (selectedFile) runImageScan();
                else startLiveCamera();
              }}
              aria-label={cameraActive ? t.identify.capture : selectedFile ? 'Analyze Specimen' : t.identify.openCamera}
              className="flex h-20 w-20 items-center justify-center rounded-full bg-[#B5F43B]/25 p-2 shadow-[0_0_28px_rgba(181,244,59,0.5)]"
            >
              <span className="flex h-14 w-14 items-center justify-center rounded-full bg-gradient-to-br from-[#B5F43B] to-[#56DE4B] text-[#0E1F15] shadow-lg">
                {cameraActive || !selectedFile ? (
                  <Camera className="h-6 w-6" aria-hidden="true" />
                ) : (
                  <ScanLine className="h-6 w-6" aria-hidden="true" />
                )}
              </span>
            </motion.button>

            <button
              type="button"
              onClick={() => {
                if (previewUrl) {
                  setPreviewUrl('');
                  setSelectedFile(null);
                  setResult(null);
                } else {
                  setShowTips((v) => !v);
                }
              }}
              className="flex flex-col items-center gap-1 text-[11px] font-semibold text-[#DCE9C5] hover:text-white"
            >
              <span className="glass-level-1 flex h-12 w-12 items-center justify-center rounded-full text-[#F5F2DF]">
                {previewUrl ? (
                  <RefreshCw className="h-5 w-5" aria-hidden="true" />
                ) : (
                  <Lightbulb className="h-5 w-5 text-[#F5C94E]" aria-hidden="true" />
                )}
              </span>
              {previewUrl ? t.identify.retake : 'Tips'}
            </button>

            <input
              ref={fileInputRef}
              type="file"
              accept="image/*"
              className="visually-hidden"
              onChange={(e) => {
                const f = e.target.files?.[0];
                e.target.value = '';
                if (f && handleFileChosen(f)) {
                  runImageScan(f);
                }
              }}
            />
          </div>

          {showTips && !previewUrl && (
            <p className="mt-3 rounded-2xl border border-white/15 bg-white/10 px-3.5 py-2.5 text-center text-xs text-[#DCE9C5]">
              {mode === 'plant'
                ? 'Leaf Tip: Center one clean leaf in even daylight for sharpest margin & vein capture.'
                : 'Skin Tip: Hold 15–20 cm away in even light without harsh glare.'}
            </p>
          )}
        </GlassCard>

        {/* Reference Screen 3 Bottom 3-Tile Color-Coded Care Strip */}
        <div className="grid grid-cols-3 gap-2.5">
          <GlassCard level={2} className="flex flex-col items-center p-3 text-center">
            <span className="flex h-8 w-8 items-center justify-center rounded-full bg-[#70C9F5]/20 text-[#70C9F5]">
              <Droplets className="h-4 w-4" aria-hidden="true" />
            </span>
            <p className="mt-1.5 text-[11px] font-bold text-[#F5F2DF]">
              {mode === 'skin' ? 'Skin Model' : 'Water'}
            </p>
            <p className="text-[10px] text-[#DCE9C5]">
              {mode === 'skin' ? '6 Classes' : '1–2× / week'}
            </p>
          </GlassCard>

          <GlassCard level={2} className="flex flex-col items-center p-3 text-center">
            <span className="flex h-8 w-8 items-center justify-center rounded-full bg-[#F5C94E]/20 text-[#F5C94E]">
              <Sun className="h-4 w-4" aria-hidden="true" />
            </span>
            <p className="mt-1.5 text-[11px] font-bold text-[#F5F2DF]">Light</p>
            <p className="text-[10px] text-[#DCE9C5]">Indirect Bright</p>
          </GlassCard>

          <GlassCard level={2} className="flex flex-col items-center p-3 text-center">
            <span className="flex h-8 w-8 items-center justify-center rounded-full bg-[#DCE9C5]/20 text-[#DCE9C5]">
              <Thermometer className="h-4 w-4" aria-hidden="true" />
            </span>
            <p className="mt-1.5 text-[11px] font-bold text-[#F5F2DF]">Temp</p>
            <p className="text-[10px] text-[#DCE9C5]">18–28°C</p>
          </GlassCard>
        </div>
      </div>

      {error && (
        <div role="alert" className="rounded-2xl border border-red-400/40 bg-red-950/70 p-3.5 text-xs font-semibold text-red-100">
          {error}
        </div>
      )}

      {/* Detailed Botanical / Skin Trace Results Card */}
      {result && (
        <motion.section
          initial={{ opacity: 0, y: 16 }}
          animate={{ opacity: 1, y: 0 }}
          transition={APPLE_SPRING}
          aria-live="polite"
          className="space-y-4"
        >
          <GlassCard level={2} className="space-y-4 p-5">
            <div className="flex items-center justify-between gap-2">
              <h2 className="font-editorial text-xl font-bold text-[#F5F2DF]">Botanical &amp; Clinical Trace</h2>
              <span
                className={`rounded-full px-3 py-1 text-[11px] font-bold ${
                  result.isMock
                    ? 'border border-[#F5C94E]/45 bg-[#F5C94E]/15 text-[#F5C94E]'
                    : 'bg-[#B5F43B]/20 text-[#B5F43B]'
                }`}
              >
                {result.isMock ? 'Mock Model' : 'Trained Model'}
              </span>
            </div>

            {result.isMock && (
              <p className="rounded-2xl border border-[#F5C94E]/35 bg-[#F5C94E]/15 px-3.5 py-2.5 text-xs text-[#F5F2DF]">
                {t.identify.mockNotice}
              </p>
            )}

            {plantPreds.length > 0 && (
              <div className="space-y-3">
                {plantPreds.map((p) => (
                  <div key={p.plant_id} className="glass-level-1 rounded-2xl p-3.5">
                    <div className="flex items-center justify-between gap-2">
                      <div className="flex items-center gap-3">
                        <img
                          src={`/images/species/${p.plant_id}.jpg`}
                          alt=""
                          className="h-10 w-10 rounded-xl object-cover"
                        />
                        <div>
                          <p className="font-semibold text-[#F5F2DF]">
                            #{p.rank} {p.common_name}
                          </p>
                          <p className="text-xs italic text-[#DCE9C5]">{p.scientific_name}</p>
                        </div>
                      </div>
                      <span className="text-sm font-bold text-[#B5F43B]">
                        {Math.round((p.confidence || 0) * 100)}%
                      </span>
                    </div>
                    <div className="mt-2.5 h-2 overflow-hidden rounded-full bg-black/30">
                      <div
                        className="h-full rounded-full bg-gradient-to-r from-[#247A42] to-[#B5F43B]"
                        style={{ width: `${Math.round((p.confidence || 0) * 100)}%` }}
                      />
                    </div>
                  </div>
                ))}

                {topPlant && (
                  <div className="flex gap-2.5 pt-1">
                    <GlassButton
                      variant="pill-white"
                      className="flex-1"
                      onClick={() => toggleSavedPlant(topPlant.plant_id)}
                    >
                      {isTopPlantSaved ? <Check className="h-4 w-4" /> : <Bookmark className="h-4 w-4" />}
                      {isTopPlantSaved ? t.identify.saved : t.identify.savePlant}
                    </GlassButton>
                    <GlassButton
                      variant="glass"
                      className="flex-1"
                      onClick={() => navigate(`${basePath}/plant/${encodeURIComponent(topPlant.plant_id)}`)}
                    >
                      {t.identify.viewFullDetails}
                    </GlassButton>
                  </div>
                )}
              </div>
            )}

            {skinPreds.length > 0 && (
              <div className="space-y-2.5">
                {skinPreds.map((s) => (
                  <div key={s.condition_id} className="glass-level-1 flex items-center justify-between rounded-2xl p-3.5">
                    <div>
                      <p className="text-sm font-semibold text-[#F5F2DF]">{s.condition_label || s.condition_name}</p>
                      <p className="text-xs text-[#DCE9C5]">{s.condition_id}</p>
                    </div>
                    <span className="text-sm font-bold text-[#B5F43B]">
                      {Math.round((s.confidence || 0) * 100)}%
                    </span>
                  </div>
                ))}
              </div>
            )}

            {gradcamUrl && (
              <div className="space-y-2">
                <p className="text-xs font-semibold text-[#DCE9C5]">Grad-CAM Attention Map</p>
                <img
                  src={gradcamUrl}
                  alt="Grad-CAM attention overlay"
                  className="w-full rounded-2xl border border-white/15"
                />
              </div>
            )}

            <div className="flex items-start gap-2 rounded-2xl border border-[#F5C94E]/35 bg-[#F5C94E]/12 p-3 text-xs text-[#F5F2DF]">
              <ShieldAlert className="mt-0.5 h-4 w-4 shrink-0 text-[#F5C94E]" aria-hidden="true" />
              <p>{t.identify.safetyNotice}</p>
            </div>
          </GlassCard>
        </motion.section>
      )}
    </div>
  );
}
