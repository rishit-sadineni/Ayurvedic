import React, { useMemo, useState } from 'react';
import {
  Building2,
  ExternalLink,
  FlaskConical,
  Map as MapIcon,
  MapPin,
  ShieldAlert,
  Sprout,
  Store,
  Wrench,
} from 'lucide-react';
import type { LiveDiseaseFlowResponse, LiveLocationEntry } from '../../data/diseaseRemedyFlow';

interface DiseaseFlowCardProps {
  flow: LiveDiseaseFlowResponse;
  userLocation: string;
  onLocationChange: (loc: string) => void;
  onSearchWithLocation?: (loc: string) => void;
}

export const DiseaseFlowCard: React.FC<DiseaseFlowCardProps> = ({
  flow,
  userLocation,
  onLocationChange,
  onSearchWithLocation,
}) => {
  const [failedImages, setFailedImages] = useState<Record<string, boolean>>({});
  const [showTools, setShowTools] = useState(false);
  const [showMap, setShowMap] = useState(true);
  const [focusedIdx, setFocusedIdx] = useState<number>(0);

  const activeLocation = userLocation.trim() || flow.location || '';
  const pharmacyLocations = flow.locations.filter((l) =>
    /pharm|store|clinic|shop|medical/i.test(l.category)
  );
  const plantLocations = flow.locations.filter(
    (l) => !/pharm|store|clinic|shop|medical/i.test(l.category)
  );

  const mappableLocations = useMemo(
    () =>
      flow.locations.filter(
        (l): l is LiveLocationEntry & { lat: string; lon: string } =>
          Boolean(l.lat && l.lon && !Number.isNaN(Number(l.lat)) && !Number.isNaN(Number(l.lon)))
      ),
    [flow.locations]
  );

  const focusedPlace = mappableLocations[Math.min(focusedIdx, Math.max(0, mappableLocations.length - 1))] || null;

  const osmEmbedUrl = useMemo(() => {
    if (!focusedPlace) return null;
    const lat = Number(focusedPlace.lat);
    const lon = Number(focusedPlace.lon);
    const delta = 0.025;
    const bbox = `${(lon - delta).toFixed(5)},${(lat - delta).toFixed(5)},${(lon + delta).toFixed(5)},${(lat + delta).toFixed(5)}`;
    return `https://www.openstreetmap.org/export/embed.html?bbox=${encodeURIComponent(bbox)}&layer=mapnik&marker=${lat.toFixed(5)},${lon.toFixed(5)}`;
  }, [focusedPlace]);

  return (
    <div className="space-y-3.5 text-xs">
      {/* Header */}
      <div className="flex flex-wrap items-center justify-between gap-2">
        <span className="font-heading text-base font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
          {flow.diseaseName}
        </span>
        <div className="flex flex-wrap items-center gap-1.5">
          {flow.model && (
            <span className="rounded-full bg-[#E9F4EC] dark:bg-[#16834A]/30 px-2.5 py-0.5 text-[10px] font-medium text-[#123D2A] dark:text-[#8BCB55]">
              {flow.model}
            </span>
          )}
          {flow.timingsMs && (
            <span className="rounded-full border border-[#123D2A]/16 dark:border-[#A8C2AE]/25 bg-white/80 dark:bg-[#0D3324] px-2.5 py-0.5 text-[10px] font-medium text-[#123D2A] dark:text-[#F8F6ED]">
              {flow.sessionReused ? 'Reused session' : 'New session'} · {(flow.timingsMs.totalMs / 1000).toFixed(1)}s
            </span>
          )}
          {flow.toolsUsed && flow.toolsUsed.length > 0 && (
            <button
              type="button"
              onClick={() => setShowTools((prev) => !prev)}
              className="inline-flex items-center gap-1 rounded-full border border-[#123D2A]/16 dark:border-[#A8C2AE]/25 bg-white/80 dark:bg-[#0D3324] px-2.5 py-0.5 text-[10px] font-medium text-[#123D2A] dark:text-[#F8F6ED]"
            >
              <Wrench className="h-3 w-3 text-[#16834A] dark:text-[#8BCB55]" />
              {flow.toolsUsed.length} tool call{flow.toolsUsed.length === 1 ? '' : 's'}
            </button>
          )}
        </div>
      </div>

      {showTools && flow.toolsUsed && flow.toolsUsed.length > 0 && (
        <div className="rounded-[10px] border border-[#123D2A]/12 dark:border-[#A8C2AE]/20 bg-[#F6F8F5] dark:bg-[#0D3324] p-2.5 space-y-1">
          {flow.toolsUsed.map((t, idx) => (
            <div key={`${t.tool}-${idx}`} className="flex flex-wrap items-center justify-between gap-2 text-[10.5px]">
              <code className="font-semibold text-[#16834A] dark:text-[#8BCB55]">{t.tool}</code>
              <span className="text-[#62756B] dark:text-[#A8C2AE]">{t.summary}</span>
            </div>
          ))}
        </div>
      )}

      {/* Step 1: Strictly 2-Line Disease Overview */}
      <div className="rounded-[12px] border border-[#123D2A]/12 dark:border-[#A8C2AE]/20 bg-white/80 dark:bg-[#0D3324]/80 p-3.5 space-y-1.5">
        <div className="flex items-center gap-2 text-[10.5px] font-semibold uppercase tracking-wider text-[#16834A] dark:text-[#8BCB55]">
          <span className="inline-flex h-4 w-4 items-center justify-center rounded-full bg-[#123D2A] text-[10px] text-white">
            1
          </span>
          About the Disease (2 Lines)
        </div>
        <p className="whitespace-pre-line line-clamp-2 text-[12.5px] leading-relaxed text-[#1E2E26] dark:text-[#F8F6ED]">
          {flow.twoLineSummary}
        </p>
      </div>

      {/* Step 2: Live Tool-Fetched Plant Images */}
      <div className="rounded-[12px] border border-[#123D2A]/12 dark:border-[#A8C2AE]/20 bg-white/80 dark:bg-[#0D3324]/80 p-3.5 space-y-2.5">
        <div className="flex items-center gap-2 text-[10.5px] font-semibold uppercase tracking-wider text-[#16834A] dark:text-[#8BCB55]">
          <span className="inline-flex h-4 w-4 items-center justify-center rounded-full bg-[#123D2A] text-[10px] text-white">
            2
          </span>
          <Sprout className="h-3.5 w-3.5" />
          Plants (Live Image Search)
        </div>
        {flow.plants.length === 0 ? (
          <p className="text-[11px] text-[#62756B] dark:text-[#A8C2AE]">
            No plant entries returned by the LLM tool search for this query.
          </p>
        ) : (
          <div className="grid grid-cols-1 sm:grid-cols-3 gap-2.5">
            {flow.plants.map((plant) => {
              const imgKey = `${plant.commonName}-${plant.imageUrl || ''}`;
              const hasImg = Boolean(plant.imageUrl) && !failedImages[imgKey];
              return (
                <div
                  key={plant.commonName}
                  className="overflow-hidden rounded-[10px] border border-[#123D2A]/12 dark:border-[#A8C2AE]/20 bg-[#F6F8F5] dark:bg-[#103828]"
                >
                  <div className="aspect-[16/10] w-full overflow-hidden bg-[#EAEFEA] dark:bg-[#0A261B] flex items-center justify-center">
                    {hasImg ? (
                      <img
                        src={plant.imageUrl}
                        alt={plant.commonName}
                        loading="lazy"
                        onError={() =>
                          setFailedImages((prev) => ({ ...prev, [imgKey]: true }))
                        }
                        className="h-full w-full object-cover"
                      />
                    ) : (
                      <Sprout className="h-6 w-6 text-[#16834A]/50" />
                    )}
                  </div>
                  <div className="p-2.5 space-y-0.5">
                    <div className="truncate font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
                      {plant.commonName}
                    </div>
                    <div className="truncate text-[10.5px] italic text-[#397A5B] dark:text-[#8BCB55]">
                      {plant.scientificName}
                    </div>
                    {plant.imageSourceUrl && (
                      <a
                        href={plant.imageSourceUrl}
                        target="_blank"
                        rel="noopener noreferrer"
                        className="inline-flex items-center gap-1 pt-0.5 text-[10px] text-[#62756B] dark:text-[#A8C2AE] hover:underline"
                      >
                        Image source
                        <ExternalLink className="h-2.5 w-2.5" />
                      </a>
                    )}
                  </div>
                </div>
              );
            })}
          </div>
        )}
      </div>

      {/* Step 3: Preparation Methods */}
      <div className="rounded-[12px] border border-[#123D2A]/12 dark:border-[#A8C2AE]/20 bg-white/80 dark:bg-[#0D3324]/80 p-3.5 space-y-2.5">
        <div className="flex items-center gap-2 text-[10.5px] font-semibold uppercase tracking-wider text-[#16834A] dark:text-[#8BCB55]">
          <span className="inline-flex h-4 w-4 items-center justify-center rounded-full bg-[#123D2A] text-[10px] text-white">
            3
          </span>
          <FlaskConical className="h-3.5 w-3.5" />
          Preparation Methods
        </div>
        <div className="space-y-2">
          {flow.plants.map((plant) => (
            <div
              key={`prep-${plant.commonName}`}
              className="rounded-[10px] bg-[#F6F8F5] dark:bg-[#103828] p-2.5 space-y-1"
            >
              <div className="font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
                {plant.commonName}
              </div>
              <ul className="space-y-0.5 text-[11.5px] text-[#26332D] dark:text-[#D7E5DA]">
                {plant.preparationMethods.map((method) => (
                  <li key={method}>• {method}</li>
                ))}
              </ul>
              {plant.caution && (
                <p className="pt-0.5 text-[10.5px] text-[#8A4B08] dark:text-[#E7B567]">
                  Note: {plant.caution}
                </p>
              )}
            </div>
          ))}
        </div>
      </div>

      {/* Step 4: Live Web-Searched Ayurvedic Medicine Availability */}
      <div className="rounded-[12px] border border-[#123D2A]/12 dark:border-[#A8C2AE]/20 bg-white/80 dark:bg-[#0D3324]/80 p-3.5 space-y-2.5">
        <div className="flex items-center gap-2 text-[10.5px] font-semibold uppercase tracking-wider text-[#16834A] dark:text-[#8BCB55]">
          <span className="inline-flex h-4 w-4 items-center justify-center rounded-full bg-[#123D2A] text-[10px] text-white">
            4
          </span>
          <Store className="h-3.5 w-3.5" />
          Where Ayurvedic Medicine Is Available
        </div>

        {flow.medicines.length > 0 && (
          <div className="grid grid-cols-1 sm:grid-cols-2 gap-2">
            {flow.medicines.map((med) => (
              <div
                key={med.name}
                className="rounded-[10px] border border-[#123D2A]/12 dark:border-[#A8C2AE]/20 bg-[#F6F8F5] dark:bg-[#103828] p-2.5 space-y-1"
              >
                <div className="font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
                  {med.name}
                </div>
                <div className="text-[10.5px] text-[#397A5B] dark:text-[#8BCB55]">{med.form}</div>
                <div className="text-[10.5px] text-[#62756B] dark:text-[#A8C2AE]">
                  {med.availability}
                </div>
                {med.url && (
                  <a
                    href={med.url}
                    target="_blank"
                    rel="noopener noreferrer"
                    className="inline-flex items-center gap-1 text-[10.5px] font-medium text-[#16834A] dark:text-[#8BCB55] hover:underline"
                  >
                    Open listing
                    <ExternalLink className="h-2.5 w-2.5" />
                  </a>
                )}
              </div>
            ))}
          </div>
        )}

        {pharmacyLocations.length > 0 && (
          <div className="space-y-1.5 pt-1">
            {pharmacyLocations.map((loc, idx) => (
              <div
                key={`${loc.name}-${idx}`}
                className="flex flex-wrap items-center justify-between gap-2 rounded-[8px] bg-[#F6F8F5] dark:bg-[#103828] px-3 py-2"
              >
                <div className="min-w-0">
                  <div className="font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
                    {loc.name}
                  </div>
                  <div className="truncate text-[10.5px] text-[#62756B] dark:text-[#A8C2AE]">
                    {loc.address}
                  </div>
                </div>
                {loc.mapsUrl && (
                  <a
                    href={loc.mapsUrl}
                    target="_blank"
                    rel="noopener noreferrer"
                    className="inline-flex items-center gap-1 text-[10.5px] font-semibold text-[#16834A] dark:text-[#8BCB55] hover:underline shrink-0"
                  >
                    Map
                    <ExternalLink className="h-2.5 w-2.5" />
                  </a>
                )}
              </div>
            ))}
          </div>
        )}
      </div>

      {/* Step 5: Live OpenStreetMap Plant Locations */}
      <div className="rounded-[12px] border border-[#123D2A]/12 dark:border-[#A8C2AE]/20 bg-white/80 dark:bg-[#0D3324]/80 p-3.5 space-y-2.5">
        <div className="flex items-center gap-2 text-[10.5px] font-semibold uppercase tracking-wider text-[#16834A] dark:text-[#8BCB55]">
          <span className="inline-flex h-4 w-4 items-center justify-center rounded-full bg-[#123D2A] text-[10px] text-white">
            5
          </span>
          <Building2 className="h-3.5 w-3.5" />
          Where Plants Are Available{activeLocation ? ` in ${activeLocation}` : ''}
        </div>

        <form
          onSubmit={(e) => {
            e.preventDefault();
            if (userLocation.trim() && onSearchWithLocation) {
              onSearchWithLocation(userLocation.trim());
            }
          }}
          className="flex flex-col sm:flex-row gap-2"
        >
          <div className="flex flex-1 items-center gap-2 rounded-[8px] border border-[#123D2A]/16 dark:border-[#A8C2AE]/24 bg-[#F6F8F5] dark:bg-[#103828] px-3 py-1.5">
            <MapPin className="h-3.5 w-3.5 shrink-0 text-[#16834A] dark:text-[#8BCB55]" />
            <input
              type="text"
              value={userLocation}
              onChange={(e) => onLocationChange(e.target.value)}
              placeholder="Enter city or area to search real nearby nurseries..."
              className="w-full bg-transparent text-[11.5px] text-[#0B3B2B] dark:text-[#F8F6ED] placeholder:text-[#62756B] dark:placeholder:text-[#A8C2AE] focus:outline-none"
            />
          </div>
          {onSearchWithLocation && (
            <button
              type="submit"
              disabled={!userLocation.trim()}
              className="rounded-[8px] bg-[#123D2A] dark:bg-[#16834A] px-3 py-1.5 text-[11px] font-semibold text-white hover:bg-[#0B3B2B] disabled:opacity-45 shrink-0"
            >
              Search Location
            </button>
          )}
        </form>

        {plantLocations.length > 0 ? (
          <div className="space-y-1.5">
            {plantLocations.map((loc, idx) => {
              const mapIdx = mappableLocations.findIndex((m) => m.address === loc.address);
              const isFocused = mapIdx !== -1 && mapIdx === focusedIdx;
              return (
                <div
                  key={`${loc.name}-${idx}`}
                  onClick={() => {
                    if (mapIdx !== -1) {
                      setFocusedIdx(mapIdx);
                      setShowMap(true);
                    }
                  }}
                  className={`flex flex-wrap items-center justify-between gap-2 rounded-[8px] px-3 py-2 cursor-pointer transition border ${
                    isFocused
                      ? 'border-[#16834A]/55 bg-[#E9F4EC] dark:bg-[#16834A]/25'
                      : 'border-transparent bg-[#F6F8F5] dark:bg-[#103828] hover:border-[#123D2A]/18'
                  }`}
                >
                  <div className="min-w-0">
                    <div className="font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
                      {loc.name}
                    </div>
                    <div className="truncate text-[10.5px] text-[#62756B] dark:text-[#A8C2AE]">
                      {loc.address}
                    </div>
                  </div>
                  <div className="flex items-center gap-2 shrink-0" onClick={(e) => e.stopPropagation()}>
                    {loc.mapsUrl && (
                      <a
                        href={loc.mapsUrl}
                        target="_blank"
                        rel="noopener noreferrer"
                        className="inline-flex items-center gap-1 text-[10.5px] font-semibold text-[#16834A] dark:text-[#8BCB55] hover:underline"
                      >
                        Google Maps
                        <ExternalLink className="h-2.5 w-2.5" />
                      </a>
                    )}
                    {loc.osmUrl && (
                      <a
                        href={loc.osmUrl}
                        target="_blank"
                        rel="noopener noreferrer"
                        className="inline-flex items-center gap-1 text-[10.5px] text-[#62756B] dark:text-[#A8C2AE] hover:underline"
                      >
                        OSM
                        <ExternalLink className="h-2.5 w-2.5" />
                      </a>
                    )}
                  </div>
                </div>
              );
            })}
          </div>
        ) : (
          <p className="text-[11px] text-[#62756B] dark:text-[#A8C2AE]">
            {activeLocation
              ? 'No OpenStreetMap nursery places were returned for this query — try a broader city/area.'
              : 'Enter your city or area above and click Search Location so the AI calls its live location tool.'}
          </p>
        )}

        {/* Embedded Interactive OpenStreetMap Right Inside the Chat */}
        {osmEmbedUrl && focusedPlace && (
          <div className="pt-2 space-y-2">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="inline-flex items-center gap-1.5 text-[11px] font-semibold text-[#0B3B2B] dark:text-[#F8F6ED]">
                <MapIcon className="h-3.5 w-3.5 text-[#16834A] dark:text-[#8BCB55]" />
                <span>Map: {focusedPlace.name}</span>
              </div>
              <button
                type="button"
                onClick={() => setShowMap((prev) => !prev)}
                className="text-[10.5px] font-medium text-[#16834A] dark:text-[#8BCB55] hover:underline"
              >
                {showMap ? 'Hide Map' : 'Show Map'}
              </button>
            </div>

            {mappableLocations.length > 1 && showMap && (
              <div className="flex flex-wrap gap-1.5">
                {mappableLocations.map((place, idx) => (
                  <button
                    key={`pin-${place.name}-${idx}`}
                    type="button"
                    onClick={() => setFocusedIdx(idx)}
                    className={`inline-flex items-center gap-1 rounded-full border px-2.5 py-0.5 text-[10px] font-medium transition ${
                      idx === focusedIdx
                        ? 'border-[#123D2A] bg-[#123D2A] text-white'
                        : 'border-[#123D2A]/14 dark:border-[#A8C2AE]/22 bg-[#F6F8F5] dark:bg-[#103828] text-[#123D2A] dark:text-[#F8F6ED]'
                    }`}
                  >
                    <MapPin className="h-2.5 w-2.5" />
                    {place.name}
                  </button>
                ))}
              </div>
            )}

            {showMap && (
              <div className="overflow-hidden rounded-[10px] border border-[#123D2A]/14 dark:border-[#A8C2AE]/22 bg-[#EAEFEA] dark:bg-[#0A261B]">
                <iframe
                  title={`Map of ${focusedPlace.name}`}
                  src={osmEmbedUrl}
                  loading="lazy"
                  className="h-60 w-full border-0"
                  referrerPolicy="no-referrer-when-downgrade"
                />
              </div>
            )}
          </div>
        )}
      </div>

      {/* Sources returned by live tools */}
      {flow.sources && flow.sources.length > 0 && (
        <div className="flex flex-wrap items-center gap-1.5">
          <span className="text-[10.5px] font-medium text-[#62756B] dark:text-[#A8C2AE]">
            Verified sources:
          </span>
          {flow.sources.slice(0, 5).map((s, idx) =>
            s.url ? (
              <a
                key={`${s.title}-${idx}`}
                href={s.url}
                target="_blank"
                rel="noopener noreferrer"
                className="inline-flex items-center gap-1 rounded-full bg-[#E9F4EC] dark:bg-[#08291D]/80 px-2.5 py-0.5 text-[10px] text-[#123D2A] dark:text-[#A8C2AE] hover:underline"
              >
                {s.title}
                <ExternalLink className="h-2.5 w-2.5" />
              </a>
            ) : (
              <span
                key={`${s.title}-${idx}`}
                className="rounded-full bg-[#E9F4EC] dark:bg-[#08291D]/80 px-2.5 py-0.5 text-[10px] text-[#123D2A] dark:text-[#A8C2AE]"
              >
                {s.title}
              </span>
            )
          )}
        </div>
      )}

      {/* One-line disclaimer */}
      <div className="flex items-center gap-1.5 text-[10.5px] text-[#7C5A1E] dark:text-[#E7B567]">
        <ShieldAlert className="h-3.5 w-3.5 shrink-0" />
        <span>
          {flow.disclaimer ||
            'Educational Ayurvedic support only — not a medical diagnosis. Consult a qualified doctor.'}
        </span>
      </div>
    </div>
  );
};
