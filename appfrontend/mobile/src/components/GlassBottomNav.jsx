import React, { useEffect, useRef } from 'react';
import { Animated, Image, Platform, Pressable, StyleSheet, Text, View } from 'react-native';
import { BlurView } from 'expo-blur';
import { useSafeAreaInsets } from 'react-native-safe-area-context';
import { Ionicons } from '@expo/vector-icons';
import { COLORS } from '../theme/colors';
import { useSettings } from '../context/SettingsContext';

const AI_SYMBOL_ICON = require('../../assets/ai-symbol.png');
const AI_SYMBOL_BADGE = require('../../assets/ai-symbol-badge.png');

const ICONS = {
  Home: { active: 'home', inactive: 'home-outline' },
  Identify: { active: 'scan-circle', inactive: 'scan-outline' },
  AI: { active: 'sparkles', inactive: 'sparkles-outline' },
  Explore: { active: 'compass', inactive: 'compass-outline' },
  Profile: { active: 'person', inactive: 'person-outline' },
};

function CapsuleTabButton({ route, label, focused, onPress }) {
  const scale = useRef(new Animated.Value(focused ? 1.05 : 1)).current;

  useEffect(() => {
    Animated.spring(scale, {
      toValue: focused ? 1.05 : 1,
      useNativeDriver: true,
      speed: 22,
      bounciness: 10,
    }).start();
  }, [focused, scale]);

  const iconDef = ICONS[route.name] || ICONS.Home;

  return (
    <Pressable onPress={onPress} style={styles.tabPress} accessibilityRole="button">
      <Animated.View
        style={[
          styles.tabInner,
          focused && styles.tabInnerActive,
          { transform: [{ scale }] },
        ]}
      >
        {route.name === 'AI' ? (
          focused ? (
            <Image source={AI_SYMBOL_BADGE} style={{ width: 22, height: 22, borderRadius: 11 }} />
          ) : (
            <Image source={AI_SYMBOL_ICON} style={{ width: 20, height: 20, resizeMode: 'contain' }} />
          )
        ) : (
          <Ionicons
            name={focused ? iconDef.active : iconDef.inactive}
            size={19}
            color={focused ? '#0E1F15' : COLORS.sage}
          />
        )}
        <Text
          numberOfLines={1}
          style={[
            styles.tabLabel,
            { color: focused ? '#0E1F15' : COLORS.sage },
          ]}
        >
          {label}
        </Text>
      </Animated.View>
    </Pressable>
  );
}

export default function GlassBottomNav({ state, navigation }) {
  const insets = useSafeAreaInsets();
  const { t, triggerHaptic } = useSettings();

  const labelMap = {
    Home: t.tabs.home,
    Identify: t.tabs.identify,
    AI: t.tabs.ai,
    Explore: t.tabs.explore,
    Profile: t.tabs.profile,
  };

  const currentRoute = state.routes[state.index]?.name;

  return (
    <View
      pointerEvents="box-none"
      style={[
        styles.wrapper,
        { paddingBottom: Math.max(insets.bottom, 10) },
      ]}
    >
      {currentRoute !== 'AI' && (
        <Pressable
          onPress={() => {
            triggerHaptic('selection');
            navigation.navigate('AI');
          }}
          style={styles.fabAi}
          accessibilityLabel="Open AUSHIQ AI Assistant"
        >
          <Image
            source={AI_SYMBOL_BADGE}
            style={{ width: 46, height: 46, borderRadius: 23 }}
          />
        </Pressable>
      )}

      <View style={styles.capsule}>
        <BlurView
          intensity={Platform.OS === 'android' ? 32 : 48}
          tint="dark"
          style={StyleSheet.absoluteFill}
        />
        <View style={styles.capsuleRow}>
          {state.routes.map((route, idx) => {
            const focused = state.index === idx;
            return (
              <CapsuleTabButton
                key={route.key}
                route={route}
                label={labelMap[route.name] || route.name}
                focused={focused}
                onPress={() => {
                  triggerHaptic('selection');
                  const event = navigation.emit({
                    type: 'tabPress',
                    target: route.key,
                    canPreventDefault: true,
                  });
                  if (!focused && !event.defaultPrevented) {
                    navigation.navigate(route.name);
                  }
                }}
              />
            );
          })}
        </View>
      </View>
    </View>
  );
}

const styles = StyleSheet.create({
  wrapper: {
    position: 'absolute',
    left: 14,
    right: 14,
    bottom: 0,
    zIndex: 40,
  },
  fabAi: {
    alignSelf: 'flex-end',
    marginBottom: 10,
    marginRight: 4,
    width: 46,
    height: 46,
    borderRadius: 23,
    backgroundColor: 'rgba(18, 61, 42, 0.94)',
    borderWidth: 1.4,
    borderColor: 'rgba(201, 164, 76, 0.65)',
    alignItems: 'center',
    justifyContent: 'center',
    shadowColor: COLORS.lime,
    shadowOpacity: 0.35,
    shadowRadius: 12,
    elevation: 6,
  },
  capsule: {
    borderRadius: 999,
    overflow: 'hidden',
    backgroundColor: 'rgba(24, 61, 40, 0.86)',
    borderWidth: 1,
    borderColor: 'rgba(220, 233, 197, 0.3)',
    padding: 5,
    shadowColor: '#020804',
    shadowOpacity: 0.55,
    shadowRadius: 18,
    shadowOffset: { width: 0, height: 10 },
    elevation: 12,
  },
  capsuleRow: {
    flexDirection: 'row',
    alignItems: 'center',
    justifyContent: 'space-between',
    gap: 2,
  },
  tabPress: {
    flex: 1,
  },
  tabInner: {
    minHeight: 48,
    borderRadius: 999,
    alignItems: 'center',
    justifyContent: 'center',
    paddingVertical: 4,
    paddingHorizontal: 4,
  },
  tabInnerActive: {
    backgroundColor: COLORS.lime,
    shadowColor: COLORS.lime,
    shadowOpacity: 0.55,
    shadowRadius: 12,
    elevation: 4,
  },
  tabLabel: {
    fontSize: 10,
    fontWeight: '700',
    marginTop: 2,
  },
});
