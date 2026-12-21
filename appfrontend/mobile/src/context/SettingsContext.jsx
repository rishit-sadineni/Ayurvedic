import React, { createContext, useContext, useEffect, useState } from 'react';
import AsyncStorage from '@react-native-async-storage/async-storage';
import * as Haptics from 'expo-haptics';
import { NativeModules, Platform, useColorScheme } from 'react-native';
import { MOBILE_TRANSLATIONS } from '../i18n/translations';
import { DARK_COLORS, LIGHT_COLORS } from '../theme/colors';
import {
  ADB_REVERSE_API_URL,
  normalizeBaseUrl,
  validateBackendUrl,
} from '../services/api';

const STORAGE_KEY = 'aurvedha_mobile_settings_v3';
const REPORTS_KEY = 'aurvedha_mobile_reports_v1';

const ENV_API_URL = (process.env.EXPO_PUBLIC_API_BASE_URL || '').trim().replace(/\/+$/, '');

export function detectMetroProxyApiUrl() {
  if (ENV_API_URL) {
    return ENV_API_URL.endsWith('/api') ? ENV_API_URL : `${ENV_API_URL}/api`;
  }
  try {
    const scriptUrl = NativeModules?.SourceCode?.scriptURL || '';
    const match = scriptUrl.match(/^https?:\/\/([^/:]+)/i);
    if (match && match[1]) {
      return `http://${match[1]}:8000/api`;
    }
  } catch {
    // fallback below
  }
  return ADB_REVERSE_API_URL;
}

const DEFAULT_API_URL =
  ENV_API_URL
    ? (ENV_API_URL.endsWith('/api') ? ENV_API_URL : `${ENV_API_URL}/api`)
    : Platform.OS === 'web'
      ? ADB_REVERSE_API_URL
      : detectMetroProxyApiUrl();

function createConversationId() {
  return `mob_${Date.now()}_${Math.random().toString(36).slice(2, 8)}`;
}

const DEFAULT_SETTINGS = {
  apiBaseUrl: DEFAULT_API_URL,
  conversationId: createConversationId(),
  themeMode: 'dark', // 'light' | 'dark' | 'auto'
  language: 'en', // 'en' | 'te' | 'hi'
  chatLanguage: 'auto', // 'auto' | 'en' | 'te'
  defaultScanMode: 'plant', // 'plant' | 'skin'
  hapticsEnabled: true,
  hasSeenWelcome: false,
  careStreak: 1,
  careSchedule: [
    { id: 'c1', plantId: 'P001', plantName: 'Tulsi', task: 'Morning Watering', due: 'Every 2 days', doneToday: false },
    { id: 'c2', plantId: 'P031', plantName: 'Neem', task: 'Sunlight Check', due: 'Daily 4–6h', doneToday: false },
  ],
  userName: 'Explorer',
  userEmail: 'research@aushiq.ai',
  userAvatarUri: null,
  favorites: ['P001', 'P031'],
  savedPlants: ['P001', 'P031'],
  recentPlants: ['P001', 'P007', 'P002'],
};

const SettingsContext = createContext(null);

export function SettingsProvider({ children }) {
  const systemColorScheme = useColorScheme();
  const [settings, setSettings] = useState(DEFAULT_SETTINGS);
  const [reports, setReports] = useState([]);
  const [loaded, setLoaded] = useState(false);
  const [backendHealth, setBackendHealth] = useState(null);

  const resolvedIsDark =
    settings.themeMode === 'auto'
      ? systemColorScheme !== 'light'
      : settings.themeMode !== 'light';
  const theme = resolvedIsDark ? DARK_COLORS : LIGHT_COLORS;

  // Shared cross-tab navigation state
  const [stagedAttachment, setStagedAttachment] = useState(null);
  const [stagedAiPrompt, setStagedAiPrompt] = useState('');
  const [activePlantId, setActivePlantId] = useState(null);
  const [compareIds, setCompareIds] = useState(['P001', 'P002']);

  useEffect(() => {
    Promise.all([AsyncStorage.getItem(STORAGE_KEY), AsyncStorage.getItem(REPORTS_KEY)])
      .then(([rawSettings, rawReports]) => {
        if (rawSettings) {
          const parsed = JSON.parse(rawSettings);
          const validated = validateBackendUrl(parsed.apiBaseUrl);
          parsed.apiBaseUrl =
            !validated.ok || (ENV_API_URL && validated.normalized.includes('127.0.0.1'))
              ? DEFAULT_API_URL
              : validated.normalized;
          if (!parsed.conversationId) {
            parsed.conversationId = createConversationId();
          }
          setSettings((prev) => ({ ...prev, ...parsed }));
        }
        if (rawReports) {
          const parsedReports = JSON.parse(rawReports);
          if (Array.isArray(parsedReports)) setReports(parsedReports);
        }
      })
      .catch(() => {})
      .finally(() => setLoaded(true));
  }, []);

  const persistSettings = async (next) => {
    setSettings(next);
    try {
      await AsyncStorage.setItem(STORAGE_KEY, JSON.stringify(next));
    } catch {
      // ignore storage quota failures
    }
  };

  const updateSettings = async (patch) => {
    const cleanPatch = { ...patch };
    if (typeof cleanPatch.apiBaseUrl === 'string') {
      cleanPatch.apiBaseUrl = normalizeBaseUrl(cleanPatch.apiBaseUrl);
    }
    const next = { ...settings, ...cleanPatch };
    await persistSettings(next);
  };

  const rotateConversationId = async () => {
    const conversationId = createConversationId();
    await updateSettings({ conversationId });
    return conversationId;
  };

  const triggerHaptic = (kind = 'light') => {
    if (!settings.hapticsEnabled) return;
    try {
      if (kind === 'selection') {
        Haptics.selectionAsync().catch(() => {});
      } else {
        Haptics.impactAsync(Haptics.ImpactFeedbackStyle.Light).catch(() => {});
      }
    } catch {
      // ignore on unsupported devices
    }
  };

  const toggleFavorite = (plantId) => {
    if (!plantId || plantId === 'TURMERIC') return;
    triggerHaptic('selection');
    const exists = settings.favorites.includes(plantId);
    const favorites = exists
      ? settings.favorites.filter((id) => id !== plantId)
      : [plantId, ...settings.favorites];
    updateSettings({ favorites });
  };

  const toggleSavedPlant = (plantId) => {
    if (!plantId || plantId === 'TURMERIC') return;
    triggerHaptic('selection');
    const exists = settings.savedPlants.includes(plantId);
    const savedPlants = exists
      ? settings.savedPlants.filter((id) => id !== plantId)
      : [plantId, ...settings.savedPlants];
    updateSettings({ savedPlants });
  };

  const recordRecentPlant = (plantId) => {
    if (!plantId || plantId === 'TURMERIC') return;
    const next = [plantId, ...settings.recentPlants.filter((id) => id !== plantId)].slice(0, 8);
    updateSettings({ recentPlants: next });
  };

  const toggleCareDone = (careId) => {
    triggerHaptic('selection');
    const careSchedule = (settings.careSchedule || DEFAULT_SETTINGS.careSchedule).map((c) =>
      c.id === careId ? { ...c, doneToday: !c.doneToday } : c
    );
    updateSettings({ careSchedule });
  };

  const toggleCompare = (plantId) => {
    triggerHaptic('selection');
    setCompareIds((prev) => {
      if (prev.includes(plantId)) return prev.filter((id) => id !== plantId);
      if (prev.length >= 2) return [prev[1], plantId];
      return [...prev, plantId];
    });
  };

  const addReport = (report) => {
    const entry = {
      id: `rep-${Date.now()}`,
      createdAt: new Date().toISOString(),
      ...report,
    };
    setReports((prev) => {
      const next = [entry, ...prev].slice(0, 25);
      AsyncStorage.setItem(REPORTS_KEY, JSON.stringify(next)).catch(() => {});
      return next;
    });
  };

  const clearReports = async () => {
    setReports([]);
    try {
      await AsyncStorage.removeItem(REPORTS_KEY);
    } catch {
      // ignore
    }
  };

  const resetSettings = async () => {
    await persistSettings(DEFAULT_SETTINGS);
  };

  const t = MOBILE_TRANSLATIONS[settings.language] || MOBILE_TRANSLATIONS.en;

  return (
    <SettingsContext.Provider
      value={{
        settings,
        loaded,
        t,
        theme,
        isDark: resolvedIsDark,
        reports,
        backendHealth,
        setBackendHealth,
        updateSettings,
        rotateConversationId,
        resetSettings,
        triggerHaptic,
        toggleFavorite,
        toggleSavedPlant,
        recordRecentPlant,
        toggleCareDone,
        toggleCompare,
        compareIds,
        addReport,
        clearReports,
        stagedAttachment,
        setStagedAttachment,
        stagedAiPrompt,
        setStagedAiPrompt,
        activePlantId,
        setActivePlantId,
      }}
    >
      {children}
    </SettingsContext.Provider>
  );
}

export function useSettings() {
  const ctx = useContext(SettingsContext);
  if (!ctx) throw new Error('useSettings must be used inside SettingsProvider');
  return ctx;
}

export function useTheme() {
  const { theme, isDark } = useSettings();
  return { theme, isDark };
}
