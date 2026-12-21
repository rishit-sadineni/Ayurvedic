import React, { useRef, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import {
  AlertTriangle,
  BookmarkCheck,
  BookmarkPlus,
  BookOpen,
  Brain,
  Camera,
  CheckCircle2,
  FilePlus2,
  Leaf,
  Loader2,
  ShieldAlert,
  Sparkles,
  Trash2,
  Upload,
} from 'lucide-react';
import { BackendStatusNotice } from '../components/common/BackendStatusNotice';
import { useApp } from '../context/AppContext';
import { AYURVEDIC_PLANTS } from '../data/knowledgeBase';
import { ApiRequestError } from '../services/apiClient';
import { ayurvedaApi } from '../services/ayurvedaApi';
import type { PlantIdentificationResult } from '../types/ayurveda';
import { getLocalizedStrings } from '../utils/i18n';

const SAMPLE_IDENTIFICATION_RESULT: PlantIdentificationResult = {
  commonName: 'Tulsi (Holy Basil)',
  scientificName: 'Ocimum tenuiflorum',
  family: 'Lamiaceae',
  category: 'Adaptogenic & Respiratory Herb',
  confidence: 98.5,
  nativeRegion: 'Indian Subcontinent & Southeast Asia',
  ayurvedicClassification: 'Kapha-Vata Shamaka · Ushna Virya · Rasayana',
  medicinalProperties: AYURVEDIC_PLANTS[0].medicinalProperties,
  traditionalUses: AYURVEDIC_PLANTS[0].traditionalUses,
  partsUsed: AYURVEDIC_PLANTS[0].partsUsed,
  preparationMethods: AYURVEDIC_PLANTS[0].preparationMethods,
  precautions: AYURVEDIC_PLANTS[0].precautions,
  isSamplePreview: true,
};

export const PlantIdentificationPage: React.FC = () => {
  const navigate = useNavigate();
  const { savedPlantIds, toggleSavePlant, addReport, setLatestIdentification, userProfile } = useApp();
  const strings = getLocalizedStrings(userProfile.preferences.language);

  const fileInputRef = useRef<HTMLInputElement>(null);
  const cameraInputRef = useRef<HTMLInputElement>(null);

  const [selectedFile, setSelectedFile] = useState<File | null>(null);
  const [previewUrl, setPreviewUrl] = useState<string | null>(null);
  const [isDragging, setIsDragging] = useState(false);
  const [isAnalyzing, setIsAnalyzing] = useState(false);
  const [result, setResult] = useState<PlantIdentificationResult | null>(null);
  const [errorState, setErrorState] = useState<{ endpoint: string; message: string } | null>(
    null
  );
  const [actionFeedback, setActionFeedback] = useState<string | null>(null);

  const handleFileSelected = (file: File | undefined) => {
    if (!file) return;
    if (!file.type.startsWith('image/')) {
      setErrorState({
        endpoint: 'Local Image Validation',
        message: 'Please select a valid image file (JPG, PNG, or WEBP).',
      });
      return;
    }

    if (previewUrl) URL.revokeObjectURL(previewUrl);
    setSelectedFile(file);
    setPreviewUrl(URL.createObjectURL(file));
    setResult(null);
    setErrorState(null);
    setActionFeedback(null);
  };

  const handleRemoveImage = () => {
    if (previewUrl) URL.revokeObjectURL(previewUrl);
    setSelectedFile(null);
    setPreviewUrl(null);
    setResult(null);
    setErrorState(null);
    setActionFeedback(null);
    if (fileInputRef.current) fileInputRef.current.value = '';
    if (cameraInputRef.current) cameraInputRef.current.value = '';
  };

  const handleAnalyze = async () => {
    if (!selectedFile) return;
    setIsAnalyzing(true);
    setErrorState(null);
    setResult(null);
    setActionFeedback(null);

    try {
      const apiLang =
        userProfile.preferences.language === 'Telugu'
          ? 'te'
          : userProfile.preferences.language === 'Hindi'
            ? 'hi'
            : 'en';
      const apiRes = await ayurvedaApi.identifyPlant(selectedFile, apiLang);
      setResult(apiRes);
      setLatestIdentification(apiRes);
    } catch (err) {
      const endpoint =
        err instanceof ApiRequestError
          ? `${err.method} ${err.endpoint}`
          : 'POST /api/plants/identify';
      setErrorState({
        endpoint,
        message:
          err instanceof Error
            ? err.message
            : 'Failed to connect to plant identification service.',
      });
    } finally {
      setIsAnalyzing(false);
    }
  };

  const matchedKbPlant = result
    ? AYURVEDIC_PLANTS.find(
        (p) =>
          p.scientificName.toLowerCase() === result.scientificName.toLowerCase() ||
          p.commonName.toLowerCase().includes(result.commonName.split(' ')[0].toLowerCase())
      ) || AYURVEDIC_PLANTS[0]
    : null;

  const isSaved = matchedKbPlant ? savedPlantIds.includes(matchedKbPlant.id) : false;

  const handleSavePlant = () => {
    if (!matchedKbPlant) return;
    toggleSavePlant(matchedKbPlant.id);
    setActionFeedback(
      isSaved
        ? `${matchedKbPlant.commonName} removed from My Plants.`
        : `${matchedKbPlant.commonName} saved to My Plants.`
    );
  };

  const handleGenerateReport = () => {
    if (!result) return;
    const created = addReport({
      title: `${result.commonName} Identification`,
      type: 'Plant Identification',
      subject: `${result.commonName} (${result.scientificName})`,
      status: result.isSamplePreview ? 'Saved' : 'Completed',
      confidenceOrScore: `${result.confidence}% Match`,
      summary: `Botanical identification of ${result.commonName} (${result.family}). Classification: ${result.ayurvedicClassification}.`,
      details: {
        'Common Name': result.commonName,
        'Scientific Name': result.scientificName,
        Family: result.family,
        Category: result.category,
        'Medicinal Properties': result.medicinalProperties,
        'Traditional Uses': result.traditionalUses,
        'Parts Used': result.partsUsed,
        Precautions: result.precautions,
      },
    });
    setActionFeedback(`Report ${created.id} added to Previous Reports.`);
  };

  return (
    <div className="space-y-6 animate-fade-slide">
      {/* Page Header */}
      <div className="flex flex-col gap-2 sm:flex-row sm:items-end sm:justify-between">
        <div>
          <span className="inline-flex items-center gap-1.5 rounded-full bg-[#E8EFE5] px-3 py-1 text-[11px] font-semibold text-[#183D32]">
            <Leaf className="h-3.5 w-3.5" />
            {strings.visionBadge}
          </span>
          <h1 className="mt-2 font-heading text-3xl sm:text-4xl font-light tracking-tight text-[#26332D]">
            {strings.identifyTitle}
          </h1>
          <p className="mt-1.5 text-sm text-[#77877C]">
            {strings.identifySubtitle}
          </p>
        </div>
      </div>

      <div className="grid grid-cols-1 lg:grid-cols-12 gap-6 items-start">
        {/* Left: Upload & Preview Workspace */}
        <section className="lg:col-span-5 ayur-card bg-white p-6 space-y-5">
          <div
            onDragOver={(e) => {
              e.preventDefault();
              setIsDragging(true);
            }}
            onDragLeave={() => setIsDragging(false)}
            onDrop={(e) => {
              e.preventDefault();
              setIsDragging(false);
              handleFileSelected(e.dataTransfer.files?.[0]);
            }}
            className={`relative flex flex-col items-center justify-center rounded-[22px] border-2 border-dashed p-6 text-center transition-all ${
              isDragging
                ? 'border-[#397A5B] bg-[#E8EFE5]/35'
                : 'border-[#183D32]/15 bg-[#F7F5ED]/65 hover:border-[#397A5B]/40'
            }`}
          >
            {previewUrl ? (
              <div className="relative w-full">
                <img
                  src={previewUrl}
                  alt="Selected medicinal plant preview"
                  className="mx-auto max-h-[300px] w-full rounded-[18px] object-contain bg-white p-2 shadow-xs"
                />
                <button
                  type="button"
                  onClick={handleRemoveImage}
                  className="mt-3 inline-flex items-center gap-1.5 rounded-full bg-[#F7F5ED] px-3.5 py-1.5 text-xs font-medium text-[#183D32] transition hover:bg-[#183D32] hover:text-white"
                >
                  <Trash2 className="h-3.5 w-3.5" />
                  {strings.removeImage}
                </button>
              </div>
            ) : (
              <div className="py-6">
                <div className="mx-auto flex h-14 w-14 items-center justify-center rounded-2xl bg-[#E8EFE5] text-[#183D32]">
                  <Upload className="h-6 w-6" />
                </div>
                <h3 className="mt-4 font-heading text-base font-semibold text-[#26332D]">
                  {strings.dragDropPhoto}
                </h3>
                <p className="mt-1 text-xs text-[#77877C]">
                  {strings.supportedFormats}
                </p>

                <button
                  type="button"
                  onClick={() => {
                    fetch('/images/tulsi-hero.jpg')
                      .then((res) => res.blob())
                      .then((blob) => {
                        const demoFile = new File([blob], 'tulsi-specimen.jpg', {
                          type: 'image/jpeg',
                        });
                        handleFileSelected(demoFile);
                      })
                      .catch(() => {});
                  }}
                  className="mt-4 inline-flex items-center gap-1.5 rounded-full bg-white px-3.5 py-1.5 text-[11px] font-medium text-[#397A5B] border border-[#183D32]/12 hover:bg-[#E8EFE5]/50"
                >
                  <Sparkles className="h-3 w-3" />
                  {strings.useSampleTulsi}
                </button>
              </div>
            )}
          </div>

          <input
            ref={fileInputRef}
            type="file"
            accept="image/jpeg,image/png,image/webp"
            className="hidden"
            onChange={(e) => handleFileSelected(e.target.files?.[0])}
          />
          <input
            ref={cameraInputRef}
            type="file"
            accept="image/*"
            capture="environment"
            className="hidden"
            onChange={(e) => handleFileSelected(e.target.files?.[0])}
          />

          <div className="grid grid-cols-2 gap-3">
            <button
              type="button"
              onClick={() => fileInputRef.current?.click()}
              className="inline-flex items-center justify-center gap-2 rounded-full border border-[#183D32]/15 bg-white px-4 py-2.5 text-xs font-medium text-[#26332D] transition hover:bg-[#F7F5ED]"
            >
              <Upload className="h-4 w-4 text-[#397A5B]" />
              {strings.uploadImage}
            </button>
            <button
              type="button"
              onClick={() => cameraInputRef.current?.click()}
              className="inline-flex items-center justify-center gap-2 rounded-full border border-[#183D32]/15 bg-white px-4 py-2.5 text-xs font-medium text-[#26332D] transition hover:bg-[#F7F5ED]"
            >
              <Camera className="h-4 w-4 text-[#397A5B]" />
              {strings.cameraCapture}
            </button>
          </div>

          <button
            type="button"
            disabled={!selectedFile || isAnalyzing}
            onClick={() => void handleAnalyze()}
            className="inline-flex w-full items-center justify-center gap-2 rounded-full bg-[#183D32] px-6 py-3.5 text-sm font-medium text-white shadow-sm transition hover:bg-[#397A5B] disabled:opacity-45"
          >
            {isAnalyzing ? (
              <>
                <Loader2 className="h-4 w-4 animate-spin" />
                {strings.analyzingSpecimen}
              </>
            ) : (
              <>
                <Sparkles className="h-4 w-4 text-[#C2A36C]" />
                {strings.analyzePlant}
              </>
            )}
          </button>
        </section>

        {/* Right: Results Workspace */}
        <section className="lg:col-span-7 space-y-4">
          {errorState && (
            <BackendStatusNotice
              endpoint={errorState.endpoint}
              errorMessage={errorState.message}
              onRetry={() => void handleAnalyze()}
              onLoadSample={() => {
                setErrorState(null);
                setResult(SAMPLE_IDENTIFICATION_RESULT);
              }}
            />
          )}

          {!result && !errorState && !isAnalyzing && (
            <div className="ayur-card bg-white/85 p-8 text-center flex flex-col items-center justify-center min-h-[380px]">
              <div className="flex h-16 w-16 items-center justify-center rounded-3xl bg-[#E8EFE5]/60 text-[#183D32]">
                <Leaf className="h-7 w-7" />
              </div>
              <h3 className="mt-4 font-heading text-xl font-medium text-[#26332D]">
                {strings.readyForIdTitle}
              </h3>
              <p className="mt-2 max-w-md text-sm text-[#77877C]">
                {strings.readyForIdDesc}
              </p>
            </div>
          )}

          {isAnalyzing && (
            <div className="ayur-card bg-white p-10 text-center flex flex-col items-center justify-center min-h-[380px]">
              <Loader2 className="h-10 w-10 animate-spin text-[#397A5B]" />
              <h3 className="mt-4 font-heading text-lg font-medium text-[#26332D]">
                {strings.extractingMorphology}
              </h3>
              <p className="mt-1 text-xs text-[#77877C]">
                {strings.contactingEndpoint}
              </p>
            </div>
          )}

          {result && (
            <div className="space-y-4 animate-fade-slide">
              {result.isSamplePreview && (
                <div className="flex items-center gap-2 rounded-2xl bg-[#F7F5ED] px-4 py-2.5 text-xs text-[#183D32]">
                  <AlertTriangle className="h-4 w-4 shrink-0 text-amber-600" />
                  <span>
                    Showing <strong>Sample Reference Preview</strong> while Java backend{' '}
                    <code>POST /api/plants/identify</code> is offline.
                  </span>
                </div>
              )}

              {result.oodWarning && (
                <div className="flex items-start gap-2 rounded-2xl bg-amber-50 border border-amber-200 px-4 py-3 text-xs text-amber-900">
                  <AlertTriangle className="h-4 w-4 shrink-0 text-amber-600 mt-0.5" />
                  <span>{result.oodWarning}</span>
                </div>
              )}

              {actionFeedback && (
                <div className="flex items-center gap-2 rounded-2xl bg-[#E8EFE5] px-4 py-2.5 text-xs font-medium text-[#183D32]">
                  <CheckCircle2 className="h-4 w-4 shrink-0" />
                  <span>{actionFeedback}</span>
                </div>
              )}

              {/* Primary Identification Summary Card */}
              <div className="ayur-card bg-white p-6">
                <div className="flex flex-col sm:flex-row gap-5 items-start">
                  <img
                    src={previewUrl || matchedKbPlant?.imageUrl || '/images/tulsi-hero.jpg'}
                    alt={result.commonName}
                    className="h-32 w-32 rounded-[22px] object-cover bg-[#F7F5ED] shrink-0 border border-[#183D32]/8"
                  />
                  <div className="flex-1 min-w-0">
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <div className="flex flex-wrap items-center gap-2">
                        <span className="rounded-full bg-[#E8EFE5] px-3 py-1 text-xs font-semibold text-[#183D32]">
                          {result.confidence}% {strings.confidenceMatch}
                        </span>
                        {result.plantId && (
                          <span className="rounded-full bg-[#F7F5ED] px-2.5 py-1 text-[11px] font-mono font-semibold text-[#397A5B]">
                            {result.plantId}
                          </span>
                        )}
                      </div>
                      <span className="text-xs font-medium text-[#77877C]">
                        {strings.familyLabel}: {result.family}
                      </span>
                    </div>

                    <h2 className="mt-2 font-heading text-2xl font-semibold text-[#26332D]">
                      {result.commonName}
                    </h2>
                    <p className="text-sm italic text-[#397A5B]">{result.scientificName}</p>

                    {(result.regionalNames?.sanskrit || result.regionalNames?.telugu) && (
                      <p className="mt-1 text-xs text-[#77877C]">
                        {[
                          result.regionalNames?.sanskrit && `Sanskrit: ${result.regionalNames.sanskrit}`,
                          result.regionalNames?.telugu && `Telugu: ${result.regionalNames.telugu}`,
                        ]
                          .filter(Boolean)
                          .join(' · ')}
                      </p>
                    )}

                    <div className="mt-3 grid grid-cols-1 sm:grid-cols-2 gap-2 text-xs">
                      <div className="rounded-xl bg-[#F7F5ED] px-3 py-2">
                        <span className="text-[#77877C]">{strings.categoryLabel}: </span>
                        <span className="font-medium text-[#26332D]">{result.category}</span>
                      </div>
                      <div className="rounded-xl bg-[#F7F5ED] px-3 py-2">
                        <span className="text-[#77877C]">{strings.nativeRegion}: </span>
                        <span className="font-medium text-[#26332D]">
                          {result.nativeRegion}
                        </span>
                      </div>
                    </div>

                    {result.topCandidates && result.topCandidates.length > 1 && (
                      <div className="mt-3 flex flex-wrap gap-1.5">
                        {result.topCandidates.slice(0, 3).map((c, idx) => (
                          <span
                            key={`${c.scientificName}-${idx}`}
                            className="rounded-full bg-[#F7F5ED] border border-[#183D32]/10 px-2.5 py-1 text-[11px] text-[#26332D]"
                          >
                            #{idx + 1} {c.commonName || c.scientificName} ({c.confidence}%)
                          </span>
                        ))}
                      </div>
                    )}
                  </div>
                </div>

                {/* Action Buttons */}
                <div className="mt-5 flex flex-wrap gap-2.5 pt-4 border-t border-[#183D32]/8">
                  <button
                    type="button"
                    onClick={() =>
                      navigate(
                        `/ai-analysis?query=${encodeURIComponent(
                          `Explain the medicinal properties and Ayurvedic profile of ${result.commonName}`
                        )}`
                      )
                    }
                    className="inline-flex items-center gap-1.5 rounded-full bg-[#183D32] px-4 py-2 text-xs font-medium text-white transition hover:bg-[#397A5B]"
                  >
                    <Brain className="h-3.5 w-3.5 text-[#C2A36C]" />
                    {strings.analyzeWithAi}
                  </button>
                  <button
                    type="button"
                    onClick={() =>
                      navigate(
                        `/knowledge-base?plant=${matchedKbPlant?.id || 'tulsi'}`
                      )
                    }
                    className="inline-flex items-center gap-1.5 rounded-full bg-[#E8EFE5] px-4 py-2 text-xs font-medium text-[#183D32] transition hover:bg-[#C2A36C]"
                  >
                    <BookOpen className="h-3.5 w-3.5" />
                    {strings.viewFullDetails}
                  </button>
                  <button
                    type="button"
                    onClick={handleSavePlant}
                    className="inline-flex items-center gap-1.5 rounded-full border border-[#183D32]/15 bg-white px-4 py-2 text-xs font-medium text-[#26332D] transition hover:bg-[#F7F5ED]"
                  >
                    {isSaved ? (
                      <>
                        <BookmarkCheck className="h-3.5 w-3.5 text-[#397A5B]" />
                        {strings.savedToMyPlants}
                      </>
                    ) : (
                      <>
                        <BookmarkPlus className="h-3.5 w-3.5 text-[#397A5B]" />
                        {strings.saveToMyPlants}
                      </>
                    )}
                  </button>
                  <button
                    type="button"
                    onClick={handleGenerateReport}
                    className="inline-flex items-center gap-1.5 rounded-full border border-[#183D32]/15 bg-white px-4 py-2 text-xs font-medium text-[#26332D] transition hover:bg-[#F7F5ED]"
                  >
                    <FilePlus2 className="h-3.5 w-3.5 text-[#397A5B]" />
                    {strings.generateReport}
                  </button>
                </div>
              </div>

              {/* Organized Ayurvedic Breakdown Cards */}
              <div className="grid grid-cols-1 sm:grid-cols-2 gap-4">
                <div className="ayur-card bg-white p-5">
                  <h3 className="font-heading text-sm font-semibold text-[#26332D]">
                    {strings.medicinalProperties}
                  </h3>
                  <div className="mt-3 flex flex-wrap gap-1.5">
                    {result.medicinalProperties.map((prop) => (
                      <span
                        key={prop}
                        className="rounded-full bg-[#E8EFE5] px-3 py-1 text-xs font-medium text-[#183D32]"
                      >
                        {prop}
                      </span>
                    ))}
                  </div>

                  <h4 className="mt-4 font-heading text-xs font-semibold uppercase tracking-wider text-[#77877C]">
                    {strings.plantPartsUsed}
                  </h4>
                  <p className="mt-1 text-xs text-[#26332D]">
                    {result.partsUsed.join(' · ')}
                  </p>
                </div>

                <div className="ayur-card bg-white p-5">
                  <h3 className="font-heading text-sm font-semibold text-[#26332D]">
                    {strings.traditionalAyurvedicUses}
                  </h3>
                  <ul className="mt-2.5 space-y-1.5 text-xs leading-relaxed text-[#26332D]/85">
                    {result.traditionalUses.map((use) => (
                      <li key={use} className="flex items-start gap-2">
                        <span className="mt-1.5 h-1.5 w-1.5 rounded-full bg-[#397A5B] shrink-0" />
                        <span>{use}</span>
                      </li>
                    ))}
                  </ul>
                </div>

                <div className="ayur-card bg-[#E8EFE5]/45 p-5">
                  <h3 className="font-heading text-sm font-semibold text-[#183D32]">
                    {strings.prepMethodsTitle}
                  </h3>
                  <ul className="mt-2.5 space-y-1.5 text-xs leading-relaxed text-[#26332D]">
                    {result.preparationMethods.map((method) => (
                      <li key={method} className="flex items-start gap-2">
                        <span className="mt-1.5 h-1.5 w-1.5 rounded-full bg-[#183D32] shrink-0" />
                        <span>{method}</span>
                      </li>
                    ))}
                  </ul>
                </div>

                <div className="ayur-card bg-[#F7F5ED] p-5">
                  <h3 className="flex items-center gap-1.5 font-heading text-sm font-semibold text-[#183D32]">
                    <ShieldAlert className="h-4 w-4 text-[#397A5B]" />
                    {strings.precautionsTitle}
                  </h3>
                  <ul className="mt-2.5 space-y-1.5 text-xs leading-relaxed text-[#26332D]/85">
                    {result.precautions.map((item) => (
                      <li key={item} className="flex items-start gap-2">
                        <span className="mt-1.5 h-1.5 w-1.5 rounded-full bg-amber-600 shrink-0" />
                        <span>{item}</span>
                      </li>
                    ))}
                  </ul>
                </div>
              </div>
            </div>
          )}
        </section>
      </div>
    </div>
  );
};
