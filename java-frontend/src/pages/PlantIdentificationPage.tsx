import React, { useState } from 'react';
import { useNavigate } from 'react-router-dom';
import {
  AlertTriangle,
  Bookmark,
  BookmarkCheck,
  BookOpen,
  BrainCircuit,
  CheckCircle2,
  ChevronDown,
  FilePlus,
  Leaf,
  ScanSearch,
  ShieldAlert,
  Sprout,
} from 'lucide-react';
import { BackendStatusNotice } from '../components/common/BackendStatusNotice';
import { CameraImageCapture } from '../components/common/CameraImageCapture';
import { FormattedAnswer } from '../components/common/FormattedAnswer';
import { useApp } from '../context/AppContext';
import { AYURVEDIC_PLANTS } from '../data/knowledgeBase';
import { ApiRequestError } from '../services/apiClient';
import { ayurvedaApi } from '../services/ayurvedaApi';
import type { PlantIdentificationResult } from '../types/ayurveda';
import { getLocalizedStrings } from '../utils/i18n';

function orNotAvailable(value?: string | null): string {
  const cleaned = value?.trim();
  return cleaned ? cleaned : 'Not available';
}

export const PlantIdentificationPage: React.FC = () => {
  const navigate = useNavigate();
  const {
    savedPlantIds,
    toggleSavePlant,
    addReport,
    setLatestIdentification,
    addIdentificationRecord,
    userProfile,
  } = useApp();
  const strings = getLocalizedStrings(userProfile.preferences.language);

  const [selectedFile, setSelectedFile] = useState<File | null>(null);
  const [previewUrl, setPreviewUrl] = useState<string | null>(null);
  const [isAnalyzing, setIsAnalyzing] = useState(false);
  const [result, setResult] = useState<PlantIdentificationResult | null>(null);
  const [errorState, setErrorState] = useState<{ endpoint: string; message: string } | null>(null);
  const [actionFeedback, setActionFeedback] = useState<string | null>(null);
  const [openAccordion, setOpenAccordion] = useState<string>('description');

  const handleFileSelected = (file: File | undefined) => {
    if (!file) return;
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
      addIdentificationRecord(apiRes);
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
      ) || null
    : null;

  const targetPlantKey = matchedKbPlant?.id || result?.plantId || '';
  const isSaved = targetPlantKey ? savedPlantIds.includes(targetPlantKey) : false;

  const handleSavePlant = () => {
    if (!targetPlantKey || !result) return;
    toggleSavePlant(targetPlantKey);
    setActionFeedback(
      isSaved
        ? `${result.commonName} removed from My Saved Plants.`
        : `${result.commonName} saved to My Saved Plants.`
    );
  };

  const handleGenerateReport = () => {
    if (!result) return;
    const created = addReport({
      title: `${result.commonName} Identification`,
      type: 'Plant Identification',
      subject: `${result.commonName} (${orNotAvailable(result.scientificName)})`,
      status: 'Completed',
      confidenceOrScore: `${result.confidence}% Match`,
      summary: `Botanical identification of ${result.commonName} (${orNotAvailable(result.family)}). Classification: ${orNotAvailable(result.ayurvedicClassification)}.`,
      details: {
        'Common Name': result.commonName,
        'Scientific Name': orNotAvailable(result.scientificName),
        Family: orNotAvailable(result.family),
        'Sanskrit Name': orNotAvailable(result.regionalNames?.sanskrit),
        'Telugu Name': orNotAvailable(result.regionalNames?.telugu),
        'Medicinal Properties': result.medicinalProperties,
        'Traditional Uses': result.traditionalUses,
        'Parts Used': result.partsUsed,
        Precautions: result.precautions,
      },
    });
    setActionFeedback(`Report ${created.id} added to Reports.`);
  };

  const statusLabel = result
    ? result.isUnsupportedImage
      ? 'Unsupported / Non-Plant Image'
      : result.isUncertain
        ? 'Uncertain Match — Needs Clearer Photo'
        : 'Identified in 391-Species Catalog'
    : '';

  const morphologyLabel =
    result?.morphology?.shape || result?.morphology?.margin || result?.morphology?.texture
      ? [
          result.morphology.shape ? `Shape: ${result.morphology.shape}` : '',
          result.morphology.margin ? `Margin: ${result.morphology.margin}` : '',
          result.morphology.texture ? `Texture: ${result.morphology.texture}` : '',
        ]
          .filter(Boolean)
          .join(' · ')
      : 'Not available';

  const expandableSections = result
    ? [
        {
          id: 'description',
          title: 'Plant Description & Explainable Reasoning',
          body: result.answer || 'No extended botanical explanation returned for this specimen.',
        },
        {
          id: 'parts',
          title: 'Plant Parts Used',
          list: result.partsUsed,
        },
        {
          id: 'preparations',
          title: 'Traditional Preparation Methods',
          list: result.preparationMethods,
        },
        {
          id: 'applications',
          title: 'Traditional Ayurvedic Applications',
          list: result.traditionalUses,
        },
        {
          id: 'precautions',
          title: 'Precautions & Contraindications',
          list: result.precautions,
        },
        {
          id: 'sources',
          title: 'Knowledge Base Sources',
          sources: result.sources || [],
        },
      ]
    : [];

  return (
    <div className="space-y-6 animate-fade-slide">
      {/* Header */}
      <div className="flex flex-col gap-2 sm:flex-row sm:items-end sm:justify-between">
        <div>
          <span className="inline-flex items-center gap-1.5 rounded-full bg-[#E9F4EC] dark:bg-[#16834A]/25 px-3 py-1 text-[11px] font-semibold text-[#123D2A] dark:text-[#8BCB55]">
            <ScanSearch className="h-3.5 w-3.5" />
            AUSHIQ Botanical Vision · BioCLIP 2.5 + PlantDomainNet
          </span>
          <h1 className="mt-2 font-heading text-3xl sm:text-4xl font-light tracking-tight text-[#0B3B2B] dark:text-[#F8F6ED]">
            {strings.identifyTitle}
          </h1>
          <p className="mt-1.5 text-sm text-[#62756B] dark:text-[#A8C2AE]">
            {strings.identifySubtitle}
          </p>
        </div>
      </div>

      <div className="grid grid-cols-1 lg:grid-cols-12 gap-6 items-start">
        {/* LEFT: Desktop Camera Capture + Image Upload */}
        <section className="lg:col-span-5">
          <CameraImageCapture
            title={strings.dragDropPhoto}
            subtitle="Drop a leaf or flower photo (JPG, PNG, WEBP) or capture using your desktop webcam."
            selectedFile={selectedFile}
            previewUrl={previewUrl}
            isAnalyzing={isAnalyzing}
            analyzeLabel="Identify Plant"
            analyzeIcon={<ScanSearch className="h-4 w-4" />}
            onFileSelected={handleFileSelected}
            onRemoveImage={handleRemoveImage}
            onAnalyze={() => void handleAnalyze()}
          />
        </section>

        {/* RIGHT: Mobile-Inspired Desktop Identification Result Layout */}
        <section className="lg:col-span-7 space-y-5">
          {errorState && (
            <BackendStatusNotice
              endpoint={errorState.endpoint}
              errorMessage={errorState.message}
              onRetry={() => void handleAnalyze()}
            />
          )}

          {actionFeedback && (
            <div className="flex items-center gap-2 rounded-2xl border border-[#16834A]/35 bg-[#E9F4EC] dark:bg-[#16834A]/25 px-4 py-3 text-xs font-medium text-[#123D2A] dark:text-[#F8F6ED]">
              <CheckCircle2 className="h-4 w-4 text-[#16834A] dark:text-[#8BCB55]" />
              <span>{actionFeedback}</span>
            </div>
          )}

          {!result && !errorState && (
            <div className="ayur-card p-8 text-center space-y-3">
              <div className="mx-auto flex h-14 w-14 items-center justify-center rounded-2xl bg-[#E9F4EC] dark:bg-[#16834A]/25 text-[#123D2A] dark:text-[#8BCB55]">
                <Sprout className="h-7 w-7" />
              </div>
              <h2 className="font-heading text-xl font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
                Ready for Botanical Identification
              </h2>
              <p className="mx-auto max-w-md text-xs leading-relaxed text-[#62756B] dark:text-[#A8C2AE]">
                Upload a photo or capture from your camera on the left. Real BioCLIP 2.5 and
                PlantDomainNet predictions, regional names, morphology, and KB sources will appear
                here without simulated placeholders.
              </p>
            </div>
          )}

          {result && (
            <div className="space-y-5">
              {/* Identification Summary Hero Card */}
              <div className="ayur-card p-6 space-y-5">
                {result.oodWarning && (
                  <div className="flex items-start gap-2.5 rounded-2xl border border-[#C9A44C]/45 bg-[#F8F6ED] dark:bg-[#123D2A] p-3.5 text-xs text-[#123D2A] dark:text-[#F8F6ED]">
                    <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0 text-[#C9A44C]" />
                    <span>{result.oodWarning}</span>
                  </div>
                )}

                <div className="flex flex-col sm:flex-row gap-5 items-start">
                  {previewUrl && (
                    <img
                      src={previewUrl}
                      alt={result.commonName}
                      className="h-28 w-28 shrink-0 rounded-[20px] object-cover border border-[#C9A44C]/35 bg-white"
                    />
                  )}

                  <div className="flex-1 min-w-0 space-y-2">
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <span
                        className={`inline-flex items-center gap-1.5 rounded-full px-3 py-1 text-[11px] font-semibold ${
                          result.isUnsupportedImage || result.isUncertain
                            ? 'bg-[#C9A44C]/20 text-[#123D2A] dark:text-[#C9A44C]'
                            : 'bg-[#E9F4EC] dark:bg-[#16834A]/30 text-[#123D2A] dark:text-[#8BCB55]'
                        }`}
                      >
                        <Leaf className="h-3 w-3" />
                        {statusLabel}
                      </span>

                      <span className="rounded-full bg-[#123D2A] px-3.5 py-1 text-xs font-semibold text-[#C9A44C]">
                        {result.confidence}% Model Confidence
                      </span>
                    </div>

                    <h2 className="font-heading text-2xl sm:text-3xl font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
                      {orNotAvailable(result.commonName)}
                    </h2>
                    <p className="text-sm italic text-[#16834A] dark:text-[#8BCB55]">
                      {orNotAvailable(result.scientificName)}
                    </p>
                  </div>
                </div>

                {/* Alternative Top-3 Predictions */}
                {result.topCandidates && result.topCandidates.length > 0 && (
                  <div className="pt-3 border-t border-[#123D2A]/10 dark:border-[#C9A44C]/20 space-y-2">
                    <div className="text-[11px] font-semibold uppercase tracking-wider text-[#62756B] dark:text-[#A8C2AE]">
                      Top Candidate Matches (Model Output)
                    </div>
                    <div className="grid grid-cols-1 sm:grid-cols-3 gap-2">
                      {result.topCandidates.slice(0, 3).map((cand, idx) => (
                        <div
                          key={`${cand.scientificName}-${idx}`}
                          className="rounded-2xl glass-level-1 px-3 py-2 text-xs"
                        >
                          <div className="flex items-center justify-between gap-1 font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
                            <span className="truncate">
                              #{idx + 1} {cand.commonName || cand.scientificName}
                            </span>
                            <span className="text-[#16834A] dark:text-[#8BCB55]">
                              {cand.confidence}%
                            </span>
                          </div>
                          <div className="truncate text-[11px] italic text-[#62756B] dark:text-[#A8C2AE]">
                            {orNotAvailable(cand.scientificName)}
                          </div>
                        </div>
                      ))}
                    </div>
                  </div>
                )}

                {/* Action Toolbar */}
                <div className="grid grid-cols-2 sm:grid-cols-4 gap-2.5 pt-1">
                  <button
                    type="button"
                    onClick={() =>
                      navigate(
                        `/assistant?prompt=${encodeURIComponent(
                          `Provide structured Ayurvedic details, preparations, and safety precautions for ${result.commonName} (${result.scientificName})`
                        )}`
                      )
                    }
                    className="inline-flex items-center justify-center gap-1.5 rounded-xl bg-[#123D2A] px-3 py-2.5 text-xs font-semibold text-white hover:bg-[#0B3B2B]"
                  >
                    <BrainCircuit className="h-3.5 w-3.5 text-[#C9A44C]" />
                    Analyze with AI
                  </button>

                  <button
                    type="button"
                    onClick={() =>
                      navigate(
                        matchedKbPlant
                          ? `/knowledge-base?plant=${matchedKbPlant.id}`
                          : `/knowledge-base`
                      )
                    }
                    className="inline-flex items-center justify-center gap-1.5 rounded-xl glass-level-1 px-3 py-2.5 text-xs font-semibold text-[#123D2A] dark:text-[#F8F6ED]"
                  >
                    <BookOpen className="h-3.5 w-3.5 text-[#16834A] dark:text-[#8BCB55]" />
                    View Full Details
                  </button>

                  <button
                    type="button"
                    disabled={!targetPlantKey}
                    onClick={handleSavePlant}
                    className="inline-flex items-center justify-center gap-1.5 rounded-xl glass-level-1 px-3 py-2.5 text-xs font-semibold text-[#123D2A] dark:text-[#F8F6ED] disabled:opacity-50"
                  >
                    {isSaved ? (
                      <BookmarkCheck className="h-3.5 w-3.5 text-[#C9A44C]" />
                    ) : (
                      <Bookmark className="h-3.5 w-3.5 text-[#16834A] dark:text-[#8BCB55]" />
                    )}
                    {isSaved ? 'Saved' : 'Save to My Plants'}
                  </button>

                  <button
                    type="button"
                    onClick={handleGenerateReport}
                    className="inline-flex items-center justify-center gap-1.5 rounded-xl glass-level-1 px-3 py-2.5 text-xs font-semibold text-[#123D2A] dark:text-[#F8F6ED]"
                  >
                    <FilePlus className="h-3.5 w-3.5 text-[#16834A] dark:text-[#8BCB55]" />
                    Generate Report
                  </button>
                </div>
              </div>

              {/* Organized Botanical Info Grid */}
              <div className="ayur-card p-6 space-y-4">
                <h3 className="font-heading text-lg font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
                  Botanical Information
                </h3>
                <div className="grid grid-cols-1 sm:grid-cols-2 lg:grid-cols-3 gap-3 text-xs">
                  <div className="rounded-2xl glass-level-1 p-3.5">
                    <div className="text-[10.5px] font-semibold uppercase tracking-wider text-[#62756B] dark:text-[#A8C2AE]">
                      Sanskrit Name
                    </div>
                    <div className="mt-1 font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
                      {orNotAvailable(result.regionalNames?.sanskrit)}
                    </div>
                  </div>
                  <div className="rounded-2xl glass-level-1 p-3.5">
                    <div className="text-[10.5px] font-semibold uppercase tracking-wider text-[#62756B] dark:text-[#A8C2AE]">
                      Telugu Name
                    </div>
                    <div className="mt-1 font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
                      {orNotAvailable(result.regionalNames?.telugu)}
                    </div>
                  </div>
                  <div className="rounded-2xl glass-level-1 p-3.5">
                    <div className="text-[10.5px] font-semibold uppercase tracking-wider text-[#62756B] dark:text-[#A8C2AE]">
                      Plant Family
                    </div>
                    <div className="mt-1 font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
                      {orNotAvailable(result.family)}
                    </div>
                  </div>
                  <div className="rounded-2xl glass-level-1 p-3.5">
                    <div className="text-[10.5px] font-semibold uppercase tracking-wider text-[#62756B] dark:text-[#A8C2AE]">
                      Native Region
                    </div>
                    <div className="mt-1 font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
                      {orNotAvailable(result.nativeRegion)}
                    </div>
                  </div>
                  <div className="rounded-2xl glass-level-1 p-3.5 sm:col-span-2">
                    <div className="text-[10.5px] font-semibold uppercase tracking-wider text-[#62756B] dark:text-[#A8C2AE]">
                      Plant Characteristics (Leaf Morphology)
                    </div>
                    <div className="mt-1 font-medium text-[#0B3B2B] dark:text-[#F8F6ED]">
                      {morphologyLabel}
                    </div>
                  </div>
                </div>
              </div>

              {/* Medicinal Properties vs Traditional Uses */}
              <div className="grid grid-cols-1 md:grid-cols-2 gap-5">
                <div className="ayur-card p-5 space-y-3">
                  <div className="flex items-center gap-2">
                    <Sprout className="h-4 w-4 text-[#16834A] dark:text-[#8BCB55]" />
                    <h3 className="font-heading text-base font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
                      Traditional Ayurvedic Uses
                    </h3>
                  </div>
                  <p className="text-[11px] text-[#62756B] dark:text-[#A8C2AE]">
                    Documented in classical Ayurvedic literature (historical practice, not clinical proof).
                  </p>
                  {result.traditionalUses.length === 0 ? (
                    <p className="text-xs text-[#62756B] dark:text-[#A8C2AE]">Not available</p>
                  ) : (
                    <ul className="space-y-1.5 text-xs text-[#1E2E26] dark:text-[#F8F6ED]">
                      {result.traditionalUses.map((u) => (
                        <li key={u} className="flex items-start gap-2">
                          <span className="mt-1.5 h-1.5 w-1.5 rounded-full bg-[#16834A] dark:bg-[#8BCB55] shrink-0" />
                          <span>{u}</span>
                        </li>
                      ))}
                    </ul>
                  )}
                </div>

                <div className="ayur-card p-5 space-y-3">
                  <div className="flex items-center gap-2">
                    <ShieldAlert className="h-4 w-4 text-[#C9A44C]" />
                    <h3 className="font-heading text-base font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
                      Medicinal Properties & Evidence Scope
                    </h3>
                  </div>
                  <p className="text-[11px] text-[#62756B] dark:text-[#A8C2AE]">
                    Bioactive keywords from monographs — consult a clinician before therapeutic use.
                  </p>
                  {result.medicinalProperties.length === 0 ? (
                    <p className="text-xs text-[#62756B] dark:text-[#A8C2AE]">Not available</p>
                  ) : (
                    <div className="flex flex-wrap gap-1.5">
                      {result.medicinalProperties.map((prop) => (
                        <span
                          key={prop}
                          className="rounded-full bg-[#E9F4EC] dark:bg-[#16834A]/25 px-2.5 py-1 text-[11px] font-medium text-[#123D2A] dark:text-[#F8F6ED]"
                        >
                          {prop}
                        </span>
                      ))}
                    </div>
                  )}
                </div>
              </div>

              {/* Expandable Additional Information */}
              <div className="ayur-card p-5 space-y-2">
                <h3 className="font-heading text-base font-semibold text-[#0B3B2B] dark:text-[#F8F6ED] pb-2">
                  Additional Botanical & Source Details
                </h3>
                {expandableSections.map((sec) => {
                  const open = openAccordion === sec.id;
                  return (
                    <div
                      key={sec.id}
                      className="rounded-2xl glass-level-1 overflow-hidden"
                    >
                      <button
                        type="button"
                        onClick={() => setOpenAccordion(open ? '' : sec.id)}
                        className="flex w-full items-center justify-between px-4 py-3 text-left text-xs font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]"
                      >
                        <span>{sec.title}</span>
                        <ChevronDown
                          className={`h-4 w-4 text-[#16834A] dark:text-[#8BCB55] transition-transform ${
                            open ? 'rotate-180' : ''
                          }`}
                        />
                      </button>
                      {open && (
                        <div className="border-t border-[#123D2A]/10 dark:border-[#C9A44C]/18 px-4 py-3 text-xs leading-relaxed text-[#1E2E26] dark:text-[#F8F6ED]/90">
                          {sec.body && <FormattedAnswer text={sec.body} />}
                          {sec.list &&
                            (sec.list.length === 0 ? (
                              <p className="text-[#62756B] dark:text-[#A8C2AE]">Not available</p>
                            ) : (
                              <ul className="space-y-1.5">
                                {sec.list.map((item) => (
                                  <li key={item} className="flex items-start gap-2">
                                    <span className="mt-1.5 h-1.5 w-1.5 rounded-full bg-[#C9A44C] shrink-0" />
                                    <span>{item}</span>
                                  </li>
                                ))}
                              </ul>
                            ))}
                          {sec.sources &&
                            (sec.sources.length === 0 ? (
                              <p className="text-[#62756B] dark:text-[#A8C2AE]">Not available</p>
                            ) : (
                              <ul className="space-y-1.5">
                                {sec.sources.map((src, i) => (
                                  <li key={`${src.title}-${i}`} className="flex items-start gap-2">
                                    <span className="mt-1.5 h-1.5 w-1.5 rounded-full bg-[#16834A] dark:bg-[#8BCB55] shrink-0" />
                                    <span>
                                      <strong className="font-medium">{src.title}</strong>
                                      {src.source ? ` (${src.source})` : ''}
                                    </span>
                                  </li>
                                ))}
                              </ul>
                            ))}
                        </div>
                      )}
                    </div>
                  );
                })}
              </div>
            </div>
          )}
        </section>
      </div>
    </div>
  );
};
