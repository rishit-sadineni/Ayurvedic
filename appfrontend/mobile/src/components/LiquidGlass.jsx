import React, { useRef } from 'react';
import {
  Animated,
  Image,
  Platform,
  Pressable,
  StyleSheet,
  Text,
  View,
} from 'react-native';
import { BlurView } from 'expo-blur';
import { LinearGradient } from 'expo-linear-gradient';
import { Ionicons } from '@expo/vector-icons';
import { useSettings, useTheme } from '../context/SettingsContext';

const AI_SYMBOL_BADGE = require('../../assets/ai-symbol-badge.png');

export function LiquidGlass({
  children,
  level = 2,
  style,
  contentStyle,
  borderRadius = 24,
  interactive = false,
  onPress,
}) {
  const scale = useRef(new Animated.Value(1)).current;
  const { triggerHaptic } = useSettings();
  const { theme, isDark } = useTheme();

  const intensity = level === 1 ? 24 : level === 3 ? 48 : level === 4 ? 38 : 30;
  const borderColor = level === 4 ? theme.glassBorderStrong : theme.glassBorder;

  const gradientColors = isDark
    ? level === 3
      ? ['rgba(24, 61, 40, 0.9)', 'rgba(14, 31, 21, 0.95)']
      : level === 4
        ? ['rgba(36, 122, 66, 0.44)', 'rgba(14, 31, 21, 0.82)']
        : ['rgba(255, 255, 255, 0.14)', 'rgba(24, 61, 40, 0.56)']
    : level === 3
      ? ['rgba(255, 255, 255, 0.96)', 'rgba(240, 246, 235, 0.95)']
      : level === 4
        ? ['rgba(22, 131, 74, 0.12)', 'rgba(255, 255, 255, 0.92)']
        : ['rgba(255, 255, 255, 0.94)', 'rgba(237, 245, 232, 0.86)'];

  const handlePressIn = () => {
    if (!interactive) return;
    Animated.spring(scale, {
      toValue: 0.97,
      useNativeDriver: true,
      speed: 28,
      bounciness: 6,
    }).start();
  };

  const handlePressOut = () => {
    if (!interactive) return;
    Animated.spring(scale, {
      toValue: 1,
      useNativeDriver: true,
      speed: 22,
      bounciness: 8,
    }).start();
  };

  const inner = (
    <View
      style={[
        styles.glassOuter,
        {
          borderRadius,
          borderColor,
          backgroundColor: theme.glass,
          shadowColor: isDark ? '#040C07' : '#123D2A',
          shadowOpacity: isDark ? 0.45 : 0.12,
        },
        interactive || onPress ? null : style,
      ]}
    >
      <BlurView
        intensity={Platform.OS === 'android' ? Math.min(intensity, 28) : intensity}
        tint={theme.blurTint}
        style={[StyleSheet.absoluteFill, { borderRadius }]}
      />
      <LinearGradient
        colors={gradientColors}
        start={{ x: 0, y: 0 }}
        end={{ x: 1, y: 1 }}
        style={[StyleSheet.absoluteFill, { borderRadius }]}
      />
      <View style={contentStyle}>{children}</View>
    </View>
  );

  if (interactive || onPress) {
    return (
      <Pressable
        style={style}
        onPress={() => {
          triggerHaptic('light');
          onPress?.();
        }}
        onPressIn={handlePressIn}
        onPressOut={handlePressOut}
      >
        <Animated.View style={{ transform: [{ scale }] }}>{inner}</Animated.View>
      </Pressable>
    );
  }

  return inner;
}

export function GlassPillButton({
  title,
  onPress,
  variant = 'pill-white', // 'pill-white' | 'emerald' | 'glass' | 'gold'
  icon,
  style,
  textStyle,
  disabled = false,
}) {
  const scale = useRef(new Animated.Value(1)).current;
  const { triggerHaptic } = useSettings();
  const { theme, isDark } = useTheme();

  const onPressIn = () => {
    if (disabled) return;
    Animated.spring(scale, {
      toValue: 0.94,
      useNativeDriver: true,
      speed: 30,
      bounciness: 8,
    }).start();
  };

  const onPressOut = () => {
    Animated.spring(scale, {
      toValue: 1,
      useNativeDriver: true,
      speed: 22,
      bounciness: 10,
    }).start();
  };

  const labelColor =
    variant === 'emerald'
      ? theme.accentText
      : variant === 'pill-white'
        ? '#0B3B2B'
        : variant === 'gold'
          ? '#0B3B2B'
          : theme.ink;

  const bgStyle =
    variant === 'pill-white'
      ? { backgroundColor: '#F8F6ED', borderWidth: 1, borderColor: 'rgba(11, 59, 43, 0.14)' }
      : variant === 'emerald'
        ? {
            backgroundColor: theme.lime,
            shadowColor: theme.lime,
            shadowOpacity: isDark ? 0.45 : 0.25,
            shadowRadius: 12,
            elevation: 5,
          }
        : variant === 'gold'
          ? { backgroundColor: '#C9A44C' }
          : {
              backgroundColor: theme.surfaceSoft,
              borderWidth: 1,
              borderColor: theme.glassBorder,
            };

  return (
    <Pressable
      disabled={disabled}
      onPress={() => {
        triggerHaptic('selection');
        onPress?.();
      }}
      onPressIn={onPressIn}
      onPressOut={onPressOut}
    >
      <Animated.View
        style={[
          styles.pillBtn,
          bgStyle,
          disabled && { opacity: 0.5 },
          { transform: [{ scale }] },
          style,
        ]}
      >
        {icon}
        {title ? (
          <Text style={[styles.pillText, { color: labelColor }, textStyle]}>{title}</Text>
        ) : null}
      </Animated.View>
    </Pressable>
  );
}

export function GlassHeader({
  title,
  subtitle,
  isHome = false,
  onSearchPress,
  onProfilePress,
  onBackPress,
  initials = 'EX',
  avatarUri = null,
}) {
  const { theme } = useTheme();
  return (
    <View style={styles.header}>
      <View style={styles.headerLeft}>
        {!isHome && onBackPress ? (
          <Pressable
            onPress={onBackPress}
            style={[
              styles.circleBtn,
              { backgroundColor: theme.surfaceSoft, borderColor: theme.glassBorder },
            ]}
            accessibilityLabel="Go back"
          >
            <Ionicons name="chevron-back" size={20} color={theme.ink} />
          </Pressable>
        ) : (
          <Image source={AI_SYMBOL_BADGE} style={{ width: 40, height: 40, borderRadius: 20 }} />
        )}
        <View style={{ flexShrink: 1 }}>
          <Text numberOfLines={1} style={[styles.headerTitle, { color: theme.ink }]}>
            {title}
          </Text>
          {subtitle ? (
            <Text numberOfLines={1} style={[styles.headerSub, { color: theme.sage }]}>
              {subtitle}
            </Text>
          ) : null}
        </View>
      </View>

      <View style={styles.headerActions}>
        {onSearchPress ? (
          <Pressable
            onPress={onSearchPress}
            style={[
              styles.circleBtn,
              { backgroundColor: theme.surfaceSoft, borderColor: theme.glassBorder },
            ]}
            accessibilityLabel="Search"
          >
            <Ionicons name="search" size={18} color={theme.ink} />
          </Pressable>
        ) : null}
        {onProfilePress ? (
          <Pressable
            onPress={onProfilePress}
            style={[
              styles.avatarBtn,
              { backgroundColor: theme.dark, borderColor: theme.lime },
            ]}
            accessibilityLabel="Open Profile"
          >
            {avatarUri ? (
              <Image source={{ uri: avatarUri }} style={styles.avatarImg} />
            ) : (
              <Text style={[styles.avatarText, { color: theme.lime }]}>{initials}</Text>
            )}
          </Pressable>
        ) : null}
      </View>
    </View>
  );
}

const styles = StyleSheet.create({
  glassOuter: {
    overflow: 'hidden',
    borderWidth: 1,
    shadowRadius: 16,
    shadowOffset: { width: 0, height: 10 },
    elevation: 6,
  },
  pillBtn: {
    minHeight: 44,
    paddingHorizontal: 18,
    paddingVertical: 10,
    borderRadius: 999,
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'center',
    gap: 8,
  },
  pillText: {
    fontSize: 13,
    fontWeight: '700',
    letterSpacing: 0.2,
  },
  header: {
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
    paddingHorizontal: 16,
    paddingTop: 8,
    paddingBottom: 10,
  },
  headerLeft: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 10,
    flex: 1,
  },
  headerTitle: {
    fontSize: 18,
    fontWeight: '700',
    letterSpacing: -0.2,
  },
  headerSub: {
    fontSize: 10,
    fontWeight: '700',
    textTransform: 'uppercase',
    letterSpacing: 1.1,
  },
  headerActions: {
    flexDirection: 'row',
    alignItems: 'center',
    gap: 8,
  },
  circleBtn: {
    width: 40,
    height: 40,
    borderRadius: 20,
    borderWidth: 1,
    alignItems: 'center',
    justifyContent: 'center',
  },
  avatarBtn: {
    width: 40,
    height: 40,
    borderRadius: 20,
    borderWidth: 1.5,
    overflow: 'hidden',
    alignItems: 'center',
    justifyContent: 'center',
  },
  avatarImg: {
    width: '100%',
    height: '100%',
  },
  avatarText: {
    fontSize: 12,
    fontWeight: '800',
  },
});
