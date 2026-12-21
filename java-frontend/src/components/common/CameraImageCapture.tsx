import React, { useCallback, useEffect, useRef, useState } from 'react';
import {
  AlertTriangle,
  Camera,
  ImagePlus,
  Loader2,
  RotateCcw,
  Trash2,
  X,
  ZoomIn,
  ZoomOut,
} from 'lucide-react';

interface CameraImageCaptureProps {
  title: string;
  subtitle: string;
  selectedFile: File | null;
  previewUrl: string | null;
  isAnalyzing: boolean;
  analyzeLabel: string;
  analyzeIcon: React.ReactNode;
  analyzeDisabled?: boolean;
  onFileSelected: (file: File | undefined) => void;
  onRemoveImage: () => void;
  onAnalyze: () => void;
  extraFooter?: React.ReactNode;
}

export const CameraImageCapture: React.FC<CameraImageCaptureProps> = ({
  title,
  subtitle,
  selectedFile,
  previewUrl,
  isAnalyzing,
  analyzeLabel,
  analyzeIcon,
  analyzeDisabled = false,
  onFileSelected,
  onRemoveImage,
  onAnalyze,
  extraFooter,
}) => {
  const fileInputRef = useRef<HTMLInputElement>(null);
  const videoRef = useRef<HTMLVideoElement>(null);
  const streamRef = useRef<MediaStream | null>(null);

  const [isDragging, setIsDragging] = useState(false);
  const [cameraSupported, setCameraSupported] = useState(false);
  const [cameraOpen, setCameraOpen] = useState(false);
  const [cameraLoading, setCameraLoading] = useState(false);
  const [cameraError, setCameraError] = useState<string | null>(null);
  const [validationError, setValidationError] = useState<string | null>(null);

  // Camera hardware zoom capabilities vs image preview zoom
  const [hwZoomRange, setHwZoomRange] = useState<{ min: number; max: number; step: number } | null>(
    null
  );
  const [hwZoom, setHwZoom] = useState(1);
  const [previewZoom, setPreviewZoom] = useState(1);

  const stopCameraStream = useCallback(() => {
    if (streamRef.current) {
      streamRef.current.getTracks().forEach((t) => t.stop());
      streamRef.current = null;
    }
    if (videoRef.current) {
      videoRef.current.srcObject = null;
    }
    setCameraOpen(false);
    setHwZoomRange(null);
    setHwZoom(1);
  }, []);

  useEffect(() => {
    let cancelled = false;
    async function detectCamera() {
      if (
        typeof navigator === 'undefined' ||
        !navigator.mediaDevices ||
        typeof navigator.mediaDevices.getUserMedia !== 'function'
      ) {
        if (!cancelled) setCameraSupported(false);
        return;
      }
      try {
        if (typeof navigator.mediaDevices.enumerateDevices === 'function') {
          const devices = await navigator.mediaDevices.enumerateDevices();
          const hasCam = devices.some((d) => d.kind === 'videoinput');
          if (!cancelled) setCameraSupported(hasCam);
        } else if (!cancelled) {
          setCameraSupported(true);
        }
      } catch {
        if (!cancelled) setCameraSupported(false);
      }
    }
    void detectCamera();
    return () => {
      cancelled = true;
      stopCameraStream();
    };
  }, [stopCameraStream]);

  const startCamera = async () => {
    if (!cameraSupported || cameraLoading) return;
    setCameraError(null);
    setValidationError(null);
    setCameraLoading(true);
    try {
      let stream: MediaStream;
      try {
        stream = await navigator.mediaDevices.getUserMedia({
          video: { facingMode: { ideal: 'environment' }, width: { ideal: 1280 }, height: { ideal: 960 } },
          audio: false,
        });
      } catch {
        stream = await navigator.mediaDevices.getUserMedia({ video: true, audio: false });
      }
      streamRef.current = stream;
      setCameraOpen(true);
      setPreviewZoom(1);

      window.requestAnimationFrame(() => {
        if (videoRef.current) {
          videoRef.current.srcObject = stream;
          void videoRef.current.play().catch(() => {});
        }
      });

      const track = stream.getVideoTracks()[0];
      if (track && typeof track.getCapabilities === 'function') {
        const caps = track.getCapabilities() as MediaTrackCapabilities & {
          zoom?: { min?: number; max?: number; step?: number };
        };
        if (caps.zoom && typeof caps.zoom.min === 'number' && typeof caps.zoom.max === 'number') {
          setHwZoomRange({
            min: caps.zoom.min,
            max: caps.zoom.max,
            step: caps.zoom.step || 0.25,
          });
          setHwZoom(caps.zoom.min);
        }
      }
    } catch (err) {
      const msg =
        err instanceof DOMException && err.name === 'NotAllowedError'
          ? 'Camera permission was denied. Allow camera access in your browser settings or upload an image file instead.'
          : err instanceof DOMException && err.name === 'NotFoundError'
            ? 'No camera device was detected. Please upload an image file instead.'
            : 'Unable to open camera stream. Another application may be using the camera.';
      setCameraError(msg);
      stopCameraStream();
    } finally {
      setCameraLoading(false);
    }
  };

  const applyCameraZoom = async (nextZoom: number) => {
    if (!hwZoomRange || !streamRef.current) return;
    const clamped = Math.min(hwZoomRange.max, Math.max(hwZoomRange.min, nextZoom));
    setHwZoom(clamped);
    const track = streamRef.current.getVideoTracks()[0];
    if (track && typeof track.applyConstraints === 'function') {
      try {
        await track.applyConstraints({
          advanced: [{ zoom: clamped } as MediaTrackConstraintSet],
        });
      } catch {
        // Ignore if hardware rejects zoom step
      }
    }
  };

  const handleCaptureSnapshot = () => {
    const video = videoRef.current;
    if (!video || !video.videoWidth || !video.videoHeight) {
      setCameraError('Camera stream is not ready yet. Please wait a moment and try again.');
      return;
    }
    const canvas = document.createElement('canvas');
    canvas.width = video.videoWidth;
    canvas.height = video.videoHeight;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;
    ctx.drawImage(video, 0, 0, canvas.width, canvas.height);
    canvas.toBlob(
      (blob) => {
        if (!blob) return;
        const capturedFile = new File([blob], `aushiq-capture-${Date.now()}.jpg`, {
          type: 'image/jpeg',
        });
        stopCameraStream();
        setPreviewZoom(1);
        onFileSelected(capturedFile);
      },
      'image/jpeg',
      0.92
    );
  };

  const handleFileChange = (file: File | undefined) => {
    if (!file) return;
    if (!file.type.startsWith('image/')) {
      setValidationError('Please select a valid image file (JPG, PNG, or WEBP).');
      return;
    }
    setValidationError(null);
    setCameraError(null);
    stopCameraStream();
    setPreviewZoom(1);
    onFileSelected(file);
  };

  const handleRemove = () => {
    stopCameraStream();
    setPreviewZoom(1);
    setValidationError(null);
    setCameraError(null);
    if (fileInputRef.current) fileInputRef.current.value = '';
    onRemoveImage();
  };

  return (
    <div className="ayur-card p-6 space-y-4">
      <div
        onDragOver={(e) => {
          e.preventDefault();
          setIsDragging(true);
        }}
        onDragLeave={() => setIsDragging(false)}
        onDrop={(e) => {
          e.preventDefault();
          setIsDragging(false);
          handleFileChange(e.dataTransfer.files?.[0]);
        }}
        className={`relative flex flex-col items-center justify-center rounded-[22px] border-2 border-dashed p-5 text-center transition-all ${
          isDragging
            ? 'border-[#16834A] bg-[#E9F4EC]/60 dark:bg-[#16834A]/20'
            : 'border-[#123D2A]/18 dark:border-[#C9A44C]/30 bg-[#F8F6ED]/70 dark:bg-[#08291D]/60 hover:border-[#16834A]/50'
        }`}
      >
        {cameraOpen ? (
          <div className="w-full space-y-3">
            <div className="relative overflow-hidden rounded-[18px] bg-black aspect-[4/3] flex items-center justify-center">
              <video
                ref={videoRef}
                playsInline
                muted
                className="h-full w-full object-cover"
              />
              <button
                type="button"
                onClick={stopCameraStream}
                aria-label="Close camera"
                className="absolute right-3 top-3 flex h-8 w-8 items-center justify-center rounded-full bg-black/60 text-white hover:bg-black/80"
              >
                <X className="h-4 w-4" />
              </button>
            </div>

            <div className="flex flex-wrap items-center justify-between gap-2">
              {hwZoomRange ? (
                <div className="flex items-center gap-1.5 rounded-full glass-level-1 px-2.5 py-1 text-xs">
                  <button
                    type="button"
                    onClick={() => void applyCameraZoom(hwZoom - hwZoomRange.step)}
                    aria-label="Zoom out camera"
                    className="p-1 text-[#123D2A] dark:text-[#F8F6ED] hover:text-[#16834A]"
                  >
                    <ZoomOut className="h-3.5 w-3.5" />
                  </button>
                  <span className="min-w-[42px] text-center font-medium text-[#123D2A] dark:text-[#F8F6ED]">
                    {hwZoom.toFixed(1)}x
                  </span>
                  <button
                    type="button"
                    onClick={() => void applyCameraZoom(hwZoom + hwZoomRange.step)}
                    aria-label="Zoom in camera"
                    className="p-1 text-[#123D2A] dark:text-[#F8F6ED] hover:text-[#16834A]"
                  >
                    <ZoomIn className="h-3.5 w-3.5" />
                  </button>
                </div>
              ) : (
                <span className="text-[11px] text-[#62756B] dark:text-[#A8C2AE]">
                  Position subject clearly in frame
                </span>
              )}

              <button
                type="button"
                onClick={handleCaptureSnapshot}
                className="inline-flex items-center gap-2 rounded-full bg-[#16834A] px-5 py-2 text-xs font-semibold text-white shadow-sm hover:bg-[#123D2A]"
              >
                <Camera className="h-4 w-4" />
                Capture Photo
              </button>
            </div>
          </div>
        ) : previewUrl ? (
          <div className="w-full space-y-3">
            <div className="relative overflow-hidden rounded-[18px] bg-white dark:bg-[#08291D] border border-[#123D2A]/10 dark:border-[#C9A44C]/20 p-2">
              <img
                src={previewUrl}
                alt="Selected image preview"
                style={{ transform: `scale(${previewZoom})` }}
                className="mx-auto max-h-[290px] w-full rounded-[14px] object-contain transition-transform duration-200"
              />
            </div>

            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="inline-flex items-center gap-1 rounded-full glass-level-1 px-2.5 py-1 text-xs">
                <button
                  type="button"
                  onClick={() => setPreviewZoom((z) => Math.max(1, Number((z - 0.25).toFixed(2))))}
                  aria-label="Zoom out preview"
                  className="p-1 text-[#123D2A] dark:text-[#F8F6ED] hover:text-[#16834A]"
                >
                  <ZoomOut className="h-3.5 w-3.5" />
                </button>
                <span className="min-w-[44px] text-center font-medium text-[#123D2A] dark:text-[#F8F6ED]">
                  {previewZoom.toFixed(2).replace(/\.00$/, '')}x
                </span>
                <button
                  type="button"
                  onClick={() => setPreviewZoom((z) => Math.min(2.5, Number((z + 0.25).toFixed(2))))}
                  aria-label="Zoom in preview"
                  className="p-1 text-[#123D2A] dark:text-[#F8F6ED] hover:text-[#16834A]"
                >
                  <ZoomIn className="h-3.5 w-3.5" />
                </button>
              </div>

              <div className="flex items-center gap-2">
                {cameraSupported && (
                  <button
                    type="button"
                    onClick={() => void startCamera()}
                    className="inline-flex items-center gap-1.5 rounded-full glass-level-1 px-3 py-1.5 text-xs font-medium text-[#123D2A] dark:text-[#F8F6ED] hover:bg-white/90 dark:hover:bg-[#16834A]/25"
                  >
                    <RotateCcw className="h-3.5 w-3.5" />
                    Retake
                  </button>
                )}
                <button
                  type="button"
                  onClick={handleRemove}
                  className="inline-flex items-center gap-1.5 rounded-full glass-level-1 px-3 py-1.5 text-xs font-medium text-red-700 dark:text-red-300 hover:bg-red-50 dark:hover:bg-red-950/40"
                >
                  <Trash2 className="h-3.5 w-3.5" />
                  Remove
                </button>
              </div>
            </div>
          </div>
        ) : (
          <div className="py-7 space-y-2">
            <div className="mx-auto flex h-14 w-14 items-center justify-center rounded-2xl bg-[#E9F4EC] dark:bg-[#16834A]/25 text-[#123D2A] dark:text-[#8BCB55]">
              <ImagePlus className="h-6 w-6" />
            </div>
            <h3 className="pt-1 font-heading text-base font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
              {title}
            </h3>
            <p className="text-xs text-[#62756B] dark:text-[#A8C2AE]">{subtitle}</p>
          </div>
        )}
      </div>

      {(cameraError || validationError) && (
        <div className="flex items-start gap-2.5 rounded-2xl border border-[#C9A44C]/40 bg-[#F8F6ED] dark:bg-[#123D2A] px-3.5 py-2.5 text-xs text-[#123D2A] dark:text-[#F8F6ED]">
          <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0 text-[#C9A44C]" />
          <span>{cameraError || validationError}</span>
        </div>
      )}

      <input
        ref={fileInputRef}
        type="file"
        accept="image/*"
        onChange={(e) => handleFileChange(e.target.files?.[0])}
        className="hidden"
      />

      <div className={`grid gap-3 ${cameraSupported ? 'grid-cols-2' : 'grid-cols-1'}`}>
        <button
          type="button"
          onClick={() => fileInputRef.current?.click()}
          className="inline-flex items-center justify-center gap-2 rounded-2xl glass-level-1 px-4 py-3 text-xs font-semibold text-[#123D2A] dark:text-[#F8F6ED] hover:border-[#16834A]/50"
        >
          <ImagePlus className="h-4 w-4 text-[#16834A] dark:text-[#8BCB55]" />
          Upload Image
        </button>

        {cameraSupported && (
          <button
            type="button"
            onClick={() => void startCamera()}
            disabled={cameraLoading}
            className="inline-flex items-center justify-center gap-2 rounded-2xl glass-level-1 px-4 py-3 text-xs font-semibold text-[#123D2A] dark:text-[#F8F6ED] hover:border-[#16834A]/50 disabled:opacity-60"
          >
            {cameraLoading ? (
              <Loader2 className="h-4 w-4 animate-spin text-[#16834A]" />
            ) : (
              <Camera className="h-4 w-4 text-[#16834A] dark:text-[#8BCB55]" />
            )}
            Capture Image
          </button>
        )}
      </div>

      {extraFooter}

      <button
        type="button"
        disabled={!selectedFile || isAnalyzing || analyzeDisabled}
        onClick={onAnalyze}
        className="inline-flex w-full items-center justify-center gap-2 rounded-2xl bg-[#16834A] px-5 py-3.5 text-sm font-semibold text-white shadow-sm transition hover:bg-[#123D2A] disabled:cursor-not-allowed disabled:opacity-50"
      >
        {isAnalyzing ? (
          <Loader2 className="h-4 w-4 animate-spin" />
        ) : (
          analyzeIcon
        )}
        {isAnalyzing ? 'Analyzing...' : analyzeLabel}
      </button>
    </div>
  );
};
