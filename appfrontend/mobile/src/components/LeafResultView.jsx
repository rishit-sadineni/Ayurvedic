import React, { useState } from 'react';
import { Image, Pressable, StyleSheet, Text, View } from 'react-native';
import { Ionicons } from '@expo/vector-icons';
import { useTheme } from '../context/SettingsContext';
import { getExactBundledPlantPhoto } from '../assets/plantImages';
import { GlassPillButton, LiquidGlass } from './LiquidGlass';
import SafetyNoticeCard from './SafetyNoticeCard';

function splitList(raw, maxItems = 4) {
  if (!raw || typeof raw !== 'string') return [];
  const clean = raw
    .split(/[;•|\n]|,(?![^(]*\))/)
    .map((s) => s.trim().replace(/^[-*•\d.)\s]+/, ''))
    .filter((s) => s.length >= 3 && !/^unknown\b/i.test(s));
  return clean.slice(0, maxItems);
}

function isKnown(val) {
  return (
    typeof val === 'string' &&
    val.trim().length > 0 &&
    !/^unknown\b/i.test(val.trim()) &&
    !/not verified in local/i.test(val.trim())
  );
}

function ExpandableRow({ title, icon, children, defaultOpen = false, theme }) {
  const [open, setOpen] = useState(defaultOpen);
  return (
    <View
      style={[
        styles.expandBox,
        { backgroundColor: theme.inputBg, borderColor: theme.divider },
      ]}
    >
      <Pressable onPress={() => setOpen((o) => !o)} style={styles.expandHead}>
        <View style={{ flexDirection: 'row', alignItems: 'center', gap: 8, flex: 1 }}>
          <Ionicons name={icon} size={16} color={theme.lime} />
          <Text style={[styles.expandTitle, { color: theme.ink }]}>{title}</Text>
        </View>
        <Ionicons
          name={open ? 'chevron-up' : 'chevron-down'}
          size={18}
          color={theme.sage}
        />
      </Pressable>
      {open ? <View style={styles.expandBody}>{children}</View> : null}
    </View>
  );
}

export default function LeafResultView({
  capturedUri,
  parsedResult,
  plantDetail,
  onSavePlant,
  isSaved,
  onOpenDetail,
  onAskAi,
  onScanAnother,
}) {
  const { theme } = useTheme();
  const topPlant = parsedResult.plantPredictions[0] || null;
  const isUnsupported = parsedResult.isUnsupportedImage;
  const isUncertain = parsedResult.isUncertain;
  const isOpenWorld = parsedResult.isOpenWorldGemini;

  const statusLabel = isUnsupported
    ? 'Unsupported Image'
    : isUncertain
      ? 'Uncertain Match'
      : isOpenWorld
        ? 'Gemini Vision'
        : 'Verified Match';
  const statusColor = isUnsupported || isUncertain ? theme.gold : theme.lime;

  const displayName = isUnsupported
    ? 'Not a Supported Plant'
    : isUncertain && parsedResult.plantRaw?.predicted_common_name
      ? parsedResult.plantRaw.predicted_common_name
      : topPlant?.common_name || plantDetail?.commonName || 'Unconfirmed Specimen';
  const sciName = isUnsupported
    ? parsedResult.imageAnalyses[0]?.detected_domain || 'Outside botanical domain'
    : topPlant?.scientific_name || plantDetail?.scientificName || '';
  const confidenceVal =
    typeof topPlant?.confidence === 'number'
      ? Math.round(topPlant.confidence * 100)
      : typeof parsedResult.plantRaw?.confidence_score === 'number' && !isOpenWorld
        ? Math.round(parsedResult.plantRaw.confidence_score * 100)
        : null;

  const family = plantDetail?.family || topPlant?.family || '';
  const morphShape = plantDetail?.morphology?.shape || topPlant?.morphology?.shape || '';
  const morphMargin = plantDetail?.morphology?.margin || topPlant?.morphology?.margin || '';
  const morphTexture = plantDetail?.morphology?.texture || topPlant?.morphology?.texture || '';
  const characteristics = [morphShape, morphMargin, morphTexture].filter(isKnown).join(' · ');

  const sourceOrigin =
    (isKnown(plantDetail?.sources) && plantDetail.sources.split(';')[0]) ||
    (isOpenWorld ? 'Open-world botanical vision' : '');

  const usesSource = plantDetail?.traditionalUses || plantDetail?.medicinalUses || topPlant?.medicinal_uses || '';
  const benefitItems = !isUnsupported && !isUncertain ? splitList(usesSource, 4) : [];

  const partsUsed =
    Array.isArray(plantDetail?.partsUsed) && plantDetail.partsUsed.length > 0
      ? plantDetail.partsUsed.filter(isKnown).join(', ')
      : '';
  const prepText = isKnown(plantDetail?.preparationMethods) ? plantDetail.preparationMethods : '';
  const prepSteps = prepText
    ? prepText
        .split(/[;.]\s+/)
        .map((s) => s.trim())
        .filter((s) => s.length >= 6)
        .slice(0, 4)
    : [];

  const precautionsList = [
    isKnown(plantDetail?.contraindications) ? `Contraindications: ${plantDetail.contraindications}` : '',
    isKnown(plantDetail?.sideEffects) ? `Possible side effects: ${plantDetail.sideEffects}` : '',
    isKnown(plantDetail?.drugInteractions) ? `Interactions: ${plantDetail.drugInteractions}` : '',
    isKnown(plantDetail?.safetyWarnings) ? plantDetail.safetyWarnings : '',
  ].filter(Boolean);

  const regionalNames = [
    isKnown(plantDetail?.sanskritName || topPlant?.sanskrit_name)
      ? `Sanskrit: ${plantDetail?.sanskritName || topPlant?.sanskrit_name}`
      : '',
    isKnown(plantDetail?.teluguName || topPlant?.telugu_name)
      ? `Telugu: ${plantDetail?.teluguName || topPlant?.telugu_name}`
      : '',
    isKnown(plantDetail?.ayurvedicName || topPlant?.ayurvedic_name)
      ? `Ayurvedic: ${plantDetail?.ayurvedicName || topPlant?.ayurvedic_name}`
      : '',
  ].filter(Boolean);

  const matchedThumb = !isUnsupported && !isUncertain
    ? getExactBundledPlantPhoto(displayName, sciName, false)
    : null;

  const canSave =
    !isUnsupported &&
    !isUncertain &&
    topPlant?.plant_id &&
    !String(topPlant.plant_id).startsWith('SP_');

  const otherCandidates = isOpenWorld
    ? parsedResult.catalogFallbackCandidates.slice(0, 3)
    : parsedResult.plantPredictions.slice(1, 4);

  return (
    <View style={{ gap: 12 }}>
      {/* A. IDENTIFICATION SUMMARY */}
      <LiquidGlass level={2} borderRadius={24} contentStyle={{ padding: 14, gap: 12 }}>
        <View style={styles.summaryRow}>
          <Image
            source={capturedUri ? { uri: capturedUri } : matchedThumb?.source}
            style={[styles.uploadedThumb, { borderColor: statusColor }]}
          />
          <View style={{ flex: 1, gap: 4 }}>
            <View style={[styles.statusBadge, { backgroundColor: theme.surfaceSoft, borderColor: statusColor }]}>
              <Ionicons
                name={isUnsupported || isUncertain ? 'alert-circle' : 'checkmark-circle'}
                size={13}
                color={statusColor}
              />
              <Text style={[styles.statusText, { color: statusColor }]}>
                {statusLabel}
                {confidenceVal != null && !isUnsupported ? ` · ${confidenceVal}%` : ''}
              </Text>
            </View>
            <Text style={[styles.plantTitle, { color: theme.ink }]}>{displayName}</Text>
            {sciName ? (
              <Text style={[styles.plantSci, { color: theme.sage }]}>{sciName}</Text>
            ) : null}
          </View>
        </View>

        {parsedResult.oodWarning && (isUnsupported || isUncertain) ? (
          <View style={[styles.noticeMini, { backgroundColor: theme.amberBg, borderColor: theme.amberBorder }]}>
            <Text style={{ color: theme.amberText, fontSize: 12, lineHeight: 17 }}>
              {parsedResult.oodWarning}
            </Text>
          </View>
        ) : null}

        <View style={{ flexDirection: 'row', gap: 8 }}>
          {canSave ? (
            <GlassPillButton
              variant="glass"
              title={isSaved ? 'Saved' : 'Save Plant'}
              onPress={onSavePlant}
              icon={<Ionicons name={isSaved ? 'bookmark' : 'bookmark-outline'} size={15} color={theme.ink} />}
              style={{ flex: 1, minHeight: 40 }}
            />
          ) : null}
          <GlassPillButton
            variant="emerald"
            title="Ask AI"
            onPress={onAskAi}
            icon={<Ionicons name="sparkles" size={15} color={theme.accentText} />}
            style={{ flex: 1, minHeight: 40 }}
          />
        </View>
      </LiquidGlass>

      {/* B. QUICK INFORMATION CARDS (2x2) */}
      {!isUnsupported && !isUncertain && (
        <View style={styles.quickGrid}>
          {[
            { icon: 'leaf-outline', label: 'Family / Type', value: isKnown(family) ? family : 'Not listed' },
            { icon: 'earth-outline', label: 'Source', value: sourceOrigin || 'Catalog record' },
            { icon: 'eye-outline', label: 'Key Traits', value: characteristics || 'See details below' },
            {
              icon: 'medkit-outline',
              label: 'Common Uses',
              value: benefitItems[0] || (isKnown(plantDetail?.healthConditions) ? plantDetail.healthConditions.split(';')[0] : 'Unverified'),
            },
          ].map((card, idx) => (
            <LiquidGlass
              key={idx}
              level={2}
              borderRadius={18}
              style={styles.quickCard}
              contentStyle={{ padding: 12, gap: 4 }}
            >
              <View style={{ flexDirection: 'row', alignItems: 'center', gap: 5 }}>
                <Ionicons name={card.icon} size={14} color={theme.lime} />
                <Text style={[styles.quickLabel, { color: theme.muted }]}>{card.label}</Text>
              </View>
              <Text numberOfLines={2} style={[styles.quickValue, { color: theme.ink }]}>
                {card.value}
              </Text>
            </LiquidGlass>
          ))}
        </View>
      )}

      {/* C. MEDICINAL BENEFITS (Traditional vs Clinical clearly labeled) */}
      {benefitItems.length > 0 && (
        <LiquidGlass level={2} borderRadius={22} contentStyle={{ padding: 14, gap: 10 }}>
          <View style={styles.sectionHead}>
            <Text style={[styles.sectionTitle, { color: theme.ink }]}>Traditional Uses & Benefits</Text>
            <View style={[styles.tagPill, { backgroundColor: theme.amberBg }]}>
              <Text style={[styles.tagPillText, { color: theme.amberText }]}>Traditional</Text>
            </View>
          </View>
          <View style={{ gap: 8 }}>
            {benefitItems.map((b, idx) => (
              <View
                key={idx}
                style={[styles.benefitRow, { backgroundColor: theme.inputBg, borderColor: theme.divider }]}
              >
                <View style={[styles.benefitDot, { backgroundColor: theme.lime }]}>
                  <Ionicons name="checkmark" size={12} color={theme.accentText} />
                </View>
                <Text style={[styles.benefitText, { color: theme.ink }]}>{b}</Text>
              </View>
            ))}
          </View>
          <Text style={{ color: theme.muted, fontSize: 11, lineHeight: 15 }}>
            Traditional uses are drawn from Ayurvedic reference records and are not proven clinical cures.
          </Text>
        </LiquidGlass>
      )}

      {/* D. HOW TO USE */}
      {!isUnsupported && !isUncertain && (partsUsed || prepSteps.length > 0 || precautionsList.length > 0) && (
        <LiquidGlass level={2} borderRadius={22} contentStyle={{ padding: 14, gap: 10 }}>
          <Text style={[styles.sectionTitle, { color: theme.ink }]}>How to Use & Safety</Text>
          {partsUsed ? (
            <View style={[styles.inlineRow, { backgroundColor: theme.inputBg }]}>
              <Ionicons name="cut-outline" size={15} color={theme.lime} />
              <Text style={[styles.bodyText, { color: theme.sage }]}>
                <Text style={{ fontWeight: '700', color: theme.ink }}>Plant part: </Text>
                {partsUsed}
              </Text>
            </View>
          ) : null}

          {prepSteps.length > 0 ? (
            <View style={{ gap: 6 }}>
              <Text style={[styles.subLabel, { color: theme.lime }]}>Preparation & Application</Text>
              {prepSteps.map((step, i) => (
                <Text key={i} style={[styles.bodyText, { color: theme.sage }]}>
                  {i + 1}. {step}
                </Text>
              ))}
            </View>
          ) : (
            <Text style={[styles.bodyText, { color: theme.muted }]}>
              Verified preparation instructions and dosages are not listed in the local catalog for this species.
            </Text>
          )}

          {precautionsList.length > 0 && (
            <View style={[styles.noticeMini, { backgroundColor: theme.amberBg, borderColor: theme.amberBorder }]}>
              <Text style={[styles.subLabel, { color: theme.amberText, marginBottom: 2 }]}>
                Precautions & Contraindications
              </Text>
              {precautionsList.map((p, i) => (
                <Text key={i} style={{ color: theme.amberText, fontSize: 12, lineHeight: 17 }}>
                  • {p}
                </Text>
              ))}
            </View>
          )}
        </LiquidGlass>
      )}

      {/* E. EXPANDABLE ADDITIONAL INFORMATION */}
      <View style={{ gap: 8 }}>
        {regionalNames.length > 0 && (
          <ExpandableRow title="Botanical & Regional Names" icon="book-outline" theme={theme}>
            {regionalNames.map((n, i) => (
              <Text key={i} style={[styles.bodyText, { color: theme.sage }]}>• {n}</Text>
            ))}
            {isKnown(plantDetail?.sources) ? (
              <Text style={[styles.bodyText, { color: theme.muted, fontSize: 11, marginTop: 4 }]}>
                Source: {plantDetail.sources}
              </Text>
            ) : null}
          </ExpandableRow>
        )}

        {parsedResult.answer ? (
          <ExpandableRow title="Extended AI & Botanical Details" icon="document-text-outline" theme={theme}>
            <Text style={[styles.bodyText, { color: theme.sage }]}>{parsedResult.answer}</Text>
          </ExpandableRow>
        ) : null}

        {otherCandidates.length > 0 && (
          <ExpandableRow
            title={isOpenWorld ? 'Local 391-Species Catalog Scores' : 'Other Candidate Matches'}
            icon="list-outline"
            theme={theme}
          >
            {isOpenWorld && (
              <Text style={{ color: theme.muted, fontSize: 11, marginBottom: 4 }}>
                Species outside the local catalog; nearest local scores shown for transparency only:
              </Text>
            )}
            {otherCandidates.map((c, idx) => (
              <Pressable
                key={idx}
                disabled={!c.scientific_name && !c.plant_id}
                onPress={() => onOpenDetail?.(c.plant_id && !String(c.plant_id).startsWith('SP_') ? c.plant_id : c.scientific_name)}
                style={styles.altRow}
              >
                <Text style={[styles.bodyText, { color: theme.ink, flex: 1 }]}>
                  {c.common_name} {c.scientific_name ? `(${c.scientific_name})` : ''}
                </Text>
                <Text style={{ color: theme.lime, fontSize: 12, fontWeight: '700' }}>
                  {typeof c.confidence === 'number' ? `${Math.round(c.confidence * 100)}%` : ''}
                </Text>
              </Pressable>
            ))}
          </ExpandableRow>
        )}
      </View>

      <SafetyNoticeCard urgent={isUnsupported} notice={parsedResult.disclaimer} />

      <GlassPillButton
        variant="glass"
        title="Scan Another Plant"
        onPress={onScanAnother}
        icon={<Ionicons name="camera-outline" size={16} color={theme.ink} />}
      />
    </View>
  );
}

const styles = StyleSheet.create({
  summaryRow: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 12,
  },
  uploadedThumb: {
    width: 82,
    height: 82,
    borderRadius: 18,
    borderWidth: 2,
  },
  statusBadge: {
    alignSelf: 'flex-start',
    flexDirection: 'row',
    alignItems: 'center',
    gap: 5,
    borderWidth: 1,
    borderRadius: 999,
    paddingHorizontal: 9,
    paddingVertical: 3,
  },
  statusText: {
    fontSize: 11,
    fontWeight: '700',
  },
  plantTitle: {
    fontSize: 20,
    fontWeight: '800',
    letterSpacing: -0.3,
  },
  plantSci: {
    fontSize: 13,
    fontStyle: 'italic',
  },
  noticeMini: {
    borderWidth: 1,
    borderRadius: 14,
    padding: 10,
    gap: 3,
  },
  quickGrid: {
    flexDirection: 'row',
    flexWrap: 'wrap',
    justifyContent: 'space-between',
    gap: 10,
  },
  quickCard: {
    width: '48.3%',
  },
  quickLabel: {
    fontSize: 11,
    fontWeight: '700',
  },
  quickValue: {
    fontSize: 13,
    fontWeight: '700',
    lineHeight: 18,
  },
  sectionHead: {
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
    gap: 8,
  },
  sectionTitle: {
    fontSize: 16,
    fontWeight: '700',
  },
  tagPill: {
    borderRadius: 999,
    paddingHorizontal: 9,
    paddingVertical: 3,
  },
  tagPillText: {
    fontSize: 10,
    fontWeight: '700',
  },
  benefitRow: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 10,
    borderWidth: 1,
    borderRadius: 14,
    padding: 10,
  },
  benefitDot: {
    width: 22,
    height: 22,
    borderRadius: 11,
    alignItems: 'center',
    justifyContent: 'center',
  },
  benefitText: {
    flex: 1,
    fontSize: 13,
    fontWeight: '600',
    lineHeight: 18,
  },
  inlineRow: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 8,
    borderRadius: 12,
    padding: 10,
  },
  subLabel: {
    fontSize: 12,
    fontWeight: '800',
    textTransform: 'uppercase',
    letterSpacing: 0.6,
  },
  bodyText: {
    fontSize: 13,
    lineHeight: 19,
  },
  expandBox: {
    borderWidth: 1,
    borderRadius: 18,
    overflow: 'hidden',
  },
  expandHead: {
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
    paddingHorizontal: 14,
    paddingVertical: 13,
  },
  expandTitle: {
    fontSize: 14,
    fontWeight: '700',
  },
  expandBody: {
    paddingHorizontal: 14,
    paddingBottom: 14,
    gap: 6,
  },
  altRow: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 8,
    paddingVertical: 4,
  },
});
