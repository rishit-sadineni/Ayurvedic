import React, { useState } from 'react';
import { Image, Pressable, StyleSheet, Text, View } from 'react-native';
import { Ionicons } from '@expo/vector-icons';
import { useTheme } from '../context/SettingsContext';
import { getExactBundledPlantPhoto } from '../assets/plantImages';
import { GlassPillButton, LiquidGlass } from './LiquidGlass';
import SafetyNoticeCard from './SafetyNoticeCard';

export default function SkinResultView({
  capturedUri,
  confirmedRegion,
  parsedResult,
  skinRemedy,
  onOpenPlantDetail,
  onStartFollowUp,
  onAskAi,
  onScanAnother,
}) {
  const { theme } = useTheme();
  const [box, setBox] = useState({ width: 1, height: 1 });

  const topSkin = parsedResult.skinPredictions[0] || null;
  const conditionTitle =
    skinRemedy?.conditionName ||
    topSkin?.condition_label ||
    topSkin?.condition_name ||
    'Uncertain Skin Pattern';
  const confidencePct =
    skinRemedy?.confidencePct != null
      ? skinRemedy.confidencePct
      : typeof topSkin?.confidence === 'number'
        ? Math.round(topSkin.confidence * 100)
        : typeof parsedResult.skinRaw?.top_confidence === 'number'
          ? Math.round(parsedResult.skinRaw.top_confidence * 100)
          : null;

  const isReliable = !parsedResult.isUncertain && (confidencePct == null || confidencePct >= 70);
  const badgeColor = skinRemedy?.isOpenWound
    ? theme.redText
    : isReliable
      ? theme.lime
      : theme.gold;

  const diameter = Math.min(box.width, box.height) * (confirmedRegion?.ratio || 0.36);
  const cx = (confirmedRegion?.x ?? 0.5) * box.width;
  const cy = (confirmedRegion?.y ?? 0.5) * box.height;

  const summary =
    skinRemedy?.visualSummary ||
    parsedResult.skinRaw?.uncertainty_note ||
    parsedResult.answer ||
    '';

  const observations = [
    parsedResult.skinRaw?.clinical_group && `Group: ${parsedResult.skinRaw.clinical_group}`,
    topSkin?.typical_visible_features && `Features: ${topSkin.typical_visible_features}`,
  ].filter(Boolean);

  return (
    <View style={{ gap: 12 }}>
      {/* STEP 4: IMAGE WITH CONFIRMED HIGHLIGHTED AREA + RESULT */}
      <LiquidGlass level={2} borderRadius={24} contentStyle={{ padding: 14, gap: 12 }}>
        <View
          onLayout={(e) => {
            const { width, height } = e.nativeEvent.layout;
            if (width > 0 && height > 0) setBox({ width, height });
          }}
          style={[styles.imgWrap, { borderColor: badgeColor }]}
        >
          <Image source={{ uri: capturedUri }} style={styles.img} resizeMode="cover" />
          {confirmedRegion ? (
            <View
              pointerEvents="none"
              style={[
                styles.circle,
                {
                  width: diameter,
                  height: diameter,
                  borderRadius: diameter / 2,
                  left: cx - diameter / 2,
                  top: cy - diameter / 2,
                  borderColor: badgeColor,
                },
              ]}
            />
          ) : null}
          <View style={[styles.badgeOverlay, { backgroundColor: 'rgba(11, 59, 43, 0.88)' }]}>
            <Ionicons name="checkmark-circle" size={13} color="#8BCB55" />
            <Text style={{ color: '#F8F6ED', fontSize: 11, fontWeight: '700' }}>
              Confirmed Area
            </Text>
          </View>
        </View>

        <View style={styles.headRow}>
          <Text style={[styles.conditionTitle, { color: theme.ink }]}>{conditionTitle}</Text>
          {confidencePct != null && (
            <View style={[styles.confPill, { backgroundColor: theme.surfaceSoft, borderColor: badgeColor }]}>
              <Text style={{ color: badgeColor, fontSize: 12, fontWeight: '800' }}>
                {confidencePct}%
              </Text>
            </View>
          )}
        </View>

        {summary ? (
          <Text style={[styles.bodyText, { color: theme.sage }]}>{summary}</Text>
        ) : null}

        {observations.length > 0 && (
          <View style={[styles.obsBox, { backgroundColor: theme.inputBg, borderColor: theme.divider }]}>
            <Text style={[styles.subLabel, { color: theme.lime }]}>Observations</Text>
            {observations.map((o, i) => (
              <Text key={i} style={[styles.bodyText, { color: theme.sage }]}>• {o}</Text>
            ))}
          </View>
        )}

        <SafetyNoticeCard
          urgent={Boolean(skinRemedy?.isOpenWound)}
          notice={
            skinRemedy?.isOpenWound
              ? 'Broken skin / wound detected: do NOT apply raw herbal pastes or juices inside an open wound. Clean gently with mild soap and water, cover cleanly, watch for infection signs, and check tetanus vaccination if scratched by metal.'
              : 'AI screening is educational support only — NOT a confirmed medical diagnosis.'
          }
        />

        {onStartFollowUp && (
          <GlassPillButton
            variant="glass"
            title="Refine with Follow-Up Questions"
            onPress={onStartFollowUp}
            icon={<Ionicons name="help-circle-outline" size={16} color={theme.lime} />}
          />
        )}
      </LiquidGlass>

      {/* STEP 5: MEDICINAL PLANT RECOMMENDATIONS */}
      <LiquidGlass level={2} borderRadius={24} contentStyle={{ padding: 14, gap: 10 }}>
        <View style={styles.headRow}>
          <View style={{ flexDirection: 'row', alignItems: 'center', gap: 6, flex: 1 }}>
            <Ionicons name="leaf" size={17} color={theme.lime} />
            <Text style={[styles.sectionTitle, { color: theme.ink }]}>
              Medicinal Plant Support
            </Text>
          </View>
          <View style={[styles.tagPill, { backgroundColor: theme.amberBg }]}>
            <Text style={{ color: theme.amberText, fontSize: 10, fontWeight: '700' }}>
              Traditional
            </Text>
          </View>
        </View>

        {skinRemedy?.recommendedPlants?.length > 0 ? (
          <View style={{ gap: 10 }}>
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
                  onPress={() => onOpenPlantDetail?.(lookupId)}
                  style={[
                    styles.plantCard,
                    { backgroundColor: theme.inputBg, borderColor: theme.divider },
                  ]}
                >
                  <View style={styles.plantTop}>
                    {matchedImg?.source ? (
                      <Image
                        source={matchedImg.source}
                        style={[styles.plantThumb, { borderColor: theme.glassBorderStrong }]}
                      />
                    ) : (
                      <View
                        style={[
                          styles.plantThumbFallback,
                          { backgroundColor: theme.surfaceSoft, borderColor: theme.glassBorder },
                        ]}
                      >
                        <Ionicons name="leaf" size={24} color={theme.lime} />
                      </View>
                    )}
                    <View style={{ flex: 1, gap: 2 }}>
                      <Text style={[styles.plantName, { color: theme.ink }]}>
                        {plant.commonName}
                      </Text>
                      {plant.scientificName ? (
                        <Text style={[styles.plantSci, { color: theme.sage }]}>
                          {plant.scientificName}
                        </Text>
                      ) : null}
                      <View style={styles.metaRow}>
                        <View style={[styles.methodPill, { backgroundColor: theme.surfaceSoft }]}>
                          <Text style={{ color: theme.lime, fontSize: 10, fontWeight: '700' }}>
                            {plant.method}
                          </Text>
                        </View>
                        <Text style={{ color: theme.muted, fontSize: 11 }}>{plant.partUsed}</Text>
                      </View>
                    </View>
                    <Ionicons name="chevron-forward" size={16} color={theme.lime} />
                  </View>

                  {plant.howToUse ? (
                    <Text style={[styles.bodyText, { color: theme.sage }]}>
                      <Text style={{ fontWeight: '700', color: theme.ink }}>How to use: </Text>
                      {plant.howToUse}
                    </Text>
                  ) : null}
                  {plant.safetyNote ? (
                    <Text style={{ color: theme.amberText, fontSize: 11, lineHeight: 16 }}>
                      Precaution: {plant.safetyNote}
                    </Text>
                  ) : null}
                </Pressable>
              );
            })}
            <Text style={{ color: theme.muted, fontSize: 11, lineHeight: 15 }}>
              Traditional Ayurvedic guidance only — no guaranteed cure or recovery time. Always patch test before topical use.
            </Text>
          </View>
        ) : (
          <Text style={[styles.bodyText, { color: theme.muted }]}>
            No suitable and safe plant recommendation was returned for this image. Consult a qualified clinician or Ayurvedic practitioner.
          </Text>
        )}

        {skinRemedy?.generalCare?.length > 0 && (
          <View style={[styles.obsBox, { backgroundColor: theme.inputBg, borderColor: theme.divider }]}>
            <Text style={[styles.subLabel, { color: theme.lime }]}>General Care</Text>
            {skinRemedy.generalCare.map((c, i) => (
              <Text key={i} style={[styles.bodyText, { color: theme.sage }]}>• {c}</Text>
            ))}
          </View>
        )}

        {skinRemedy?.whenToSeeDoctor?.length > 0 && (
          <View style={[styles.obsBox, { backgroundColor: theme.redBg, borderColor: theme.redBorder }]}>
            <Text style={[styles.subLabel, { color: theme.redText }]}>When to See a Doctor</Text>
            {skinRemedy.whenToSeeDoctor.map((c, i) => (
              <Text key={i} style={{ color: theme.redText, fontSize: 12, lineHeight: 17 }}>• {c}</Text>
            ))}
          </View>
        )}
      </LiquidGlass>

      <View style={{ flexDirection: 'row', gap: 10 }}>
        <GlassPillButton
          variant="glass"
          title="Scan Again"
          onPress={onScanAnother}
          icon={<Ionicons name="camera-outline" size={16} color={theme.ink} />}
          style={{ flex: 1 }}
        />
        <GlassPillButton
          variant="emerald"
          title="Ask AI"
          onPress={onAskAi}
          icon={<Ionicons name="sparkles" size={16} color={theme.accentText} />}
          style={{ flex: 1 }}
        />
      </View>
    </View>
  );
}

const styles = StyleSheet.create({
  imgWrap: {
    height: 230,
    borderRadius: 18,
    overflow: 'hidden',
    borderWidth: 1.5,
    position: 'relative',
  },
  img: {
    width: '100%',
    height: '100%',
  },
  circle: {
    position: 'absolute',
    borderWidth: 3,
    backgroundColor: 'rgba(139, 203, 85, 0.14)',
  },
  badgeOverlay: {
    position: 'absolute',
    top: 10,
    left: 10,
    flexDirection: 'row',
    alignItems: 'center',
    gap: 5,
    borderRadius: 999,
    paddingHorizontal: 10,
    paddingVertical: 4,
  },
  headRow: {
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
    gap: 8,
  },
  conditionTitle: {
    flex: 1,
    fontSize: 19,
    fontWeight: '800',
  },
  confPill: {
    borderWidth: 1,
    borderRadius: 999,
    paddingHorizontal: 10,
    paddingVertical: 4,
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
  subLabel: {
    fontSize: 11,
    fontWeight: '800',
    textTransform: 'uppercase',
    letterSpacing: 0.6,
  },
  bodyText: {
    fontSize: 13,
    lineHeight: 19,
  },
  obsBox: {
    borderWidth: 1,
    borderRadius: 14,
    padding: 10,
    gap: 4,
  },
  plantCard: {
    borderWidth: 1,
    borderRadius: 16,
    padding: 12,
    gap: 8,
  },
  plantTop: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 12,
  },
  plantThumb: {
    width: 62,
    height: 62,
    borderRadius: 14,
    borderWidth: 1,
  },
  plantThumbFallback: {
    width: 62,
    height: 62,
    borderRadius: 14,
    borderWidth: 1,
    alignItems: 'center',
    justifyContent: 'center',
  },
  plantName: {
    fontSize: 15,
    fontWeight: '700',
  },
  plantSci: {
    fontSize: 12,
    fontStyle: 'italic',
  },
  metaRow: {
    flexDirection: 'row',
    alignItems: 'center',
    flexWrap: 'wrap',
    gap: 6,
    marginTop: 2,
  },
  methodPill: {
    borderRadius: 999,
    paddingHorizontal: 8,
    paddingVertical: 2,
  },
});
