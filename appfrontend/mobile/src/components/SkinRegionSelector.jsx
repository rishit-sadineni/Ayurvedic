import React, { useState } from 'react';
import { Image, Pressable, StyleSheet, Text, View } from 'react-native';
import { Ionicons } from '@expo/vector-icons';
import { useTheme } from '../context/SettingsContext';
import { GlassPillButton, LiquidGlass } from './LiquidGlass';

const SIZES = [
  { id: 'sm', label: 'Small', ratio: 0.24 },
  { id: 'md', label: 'Medium', ratio: 0.36 },
  { id: 'lg', label: 'Large', ratio: 0.5 },
];

export default function SkinRegionSelector({
  imageUri,
  region,
  onChangeRegion,
  onApprove,
  onReselectPhoto,
  backendLocalized = false,
}) {
  const { theme } = useTheme();
  const [box, setBox] = useState({ width: 1, height: 1 });
  const [adjusting, setAdjusting] = useState(false);

  const diameter = Math.min(box.width, box.height) * (region?.ratio || 0.36);
  const cx = (region?.x ?? 0.5) * box.width;
  const cy = (region?.y ?? 0.5) * box.height;

  const handleTouch = (evt) => {
    const { locationX, locationY } = evt.nativeEvent;
    if (!box.width || !box.height) return;
    const x = Math.max(0.1, Math.min(0.9, locationX / box.width));
    const y = Math.max(0.1, Math.min(0.9, locationY / box.height));
    onChangeRegion({ ...region, x, y });
  };

  return (
    <LiquidGlass level={2} borderRadius={24} contentStyle={{ padding: 14, gap: 12 }}>
      <View style={styles.stepHead}>
        <View style={[styles.stepBadge, { backgroundColor: theme.lime }]}>
          <Text style={[styles.stepBadgeText, { color: theme.accentText }]}>
            {adjusting ? 'ADJUST' : 'STEP 1–2'}
          </Text>
        </View>
        <Text style={[styles.title, { color: theme.ink }]}>
          Is this the area you want to analyse?
        </Text>
      </View>

      <Text style={[styles.hint, { color: theme.muted }]}>
        {backendLocalized
          ? 'Highlighted area returned by backend localization. Tap to reposition if needed.'
          : 'Automatic lesion coordinates are not provided by DenseNet201 — tap anywhere on the photo to circle the affected area.'}
      </Text>

      <Pressable
        onPress={handleTouch}
        onLayout={(e) => {
          const { width, height } = e.nativeEvent.layout;
          if (width > 0 && height > 0) setBox({ width, height });
        }}
        style={[styles.imgWrap, { borderColor: theme.glassBorderStrong }]}
      >
        <Image source={{ uri: imageUri }} style={styles.img} resizeMode="cover" />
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
              borderColor: theme.lime,
            },
          ]}
        />
        <View
          pointerEvents="none"
          style={[styles.tapHintPill, { backgroundColor: 'rgba(11, 59, 43, 0.85)' }]}
        >
          <Ionicons name="hand-left-outline" size={12} color="#8BCB55" />
          <Text style={styles.tapHintText}>Tap to move circle</Text>
        </View>
      </Pressable>

      {/* Size Selector */}
      <View style={styles.sizeRow}>
        <Text style={[styles.sizeLabel, { color: theme.sage }]}>Area size:</Text>
        {SIZES.map((s) => {
          const active = Math.abs((region?.ratio || 0.36) - s.ratio) < 0.02;
          return (
            <Pressable
              key={s.id}
              onPress={() => onChangeRegion({ ...region, ratio: s.ratio })}
              style={[
                styles.sizeChip,
                {
                  backgroundColor: active ? theme.lime : theme.surfaceSoft,
                  borderColor: active ? theme.lime : theme.glassBorder,
                },
              ]}
            >
              <Text
                style={{
                  color: active ? theme.accentText : theme.ink,
                  fontSize: 12,
                  fontWeight: '700',
                }}
              >
                {s.label}
              </Text>
            </Pressable>
          );
        })}
      </View>

      <View style={{ flexDirection: 'row', gap: 10 }}>
        <GlassPillButton
          variant="glass"
          title="NO, SELECT AGAIN"
          onPress={() => {
            setAdjusting(true);
            onReselectPhoto?.();
          }}
          style={{ flex: 1 }}
        />
        <GlassPillButton
          variant="emerald"
          title="YES, CONTINUE"
          onPress={onApprove}
          icon={<Ionicons name="checkmark-circle" size={16} color={theme.accentText} />}
          style={{ flex: 1 }}
        />
      </View>
    </LiquidGlass>
  );
}

const styles = StyleSheet.create({
  stepHead: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 8,
  },
  stepBadge: {
    borderRadius: 999,
    paddingHorizontal: 8,
    paddingVertical: 3,
  },
  stepBadgeText: {
    fontSize: 10,
    fontWeight: '800',
  },
  title: {
    flex: 1,
    fontSize: 16,
    fontWeight: '700',
  },
  hint: {
    fontSize: 12,
    lineHeight: 17,
  },
  imgWrap: {
    height: 300,
    borderRadius: 20,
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
    backgroundColor: 'rgba(139, 203, 85, 0.16)',
  },
  tapHintPill: {
    position: 'absolute',
    bottom: 10,
    alignSelf: 'center',
    flexDirection: 'row',
    alignItems: 'center',
    gap: 5,
    paddingHorizontal: 10,
    paddingVertical: 5,
    borderRadius: 999,
  },
  tapHintText: {
    color: '#F8F6ED',
    fontSize: 11,
    fontWeight: '600',
  },
  sizeRow: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 8,
  },
  sizeLabel: {
    fontSize: 12,
    fontWeight: '600',
  },
  sizeChip: {
    borderWidth: 1,
    borderRadius: 999,
    paddingHorizontal: 12,
    paddingVertical: 6,
  },
});
