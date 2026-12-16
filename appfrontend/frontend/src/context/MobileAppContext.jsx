import { createContext, useContext, useEffect, useState } from 'react';
import { MOBILE_TRANSLATIONS } from '../i18n/mobileTranslations';

const MobileAppContext = createContext(null);

const PREFS_KEY = 'aurvedha_mobile_web_prefs_v1';
const REPORTS_KEY = 'aurvedha_mobile_web_reports_v1';

const DEFAULT_PREFS = {
  language: 'en', // 'en' | 'te' | 'hi'
  userName: 'Explorer',
  userEmail: 'research@aurvedha.local',
  notificationsEnabled: true,
  hapticsEnabled: true,
  glassBlurStrong: true,
  hasSeenWelcome: false,
  careStreak: 1,
  lastWateredAt: null,
  careSchedule: [
    { id: 'c1', plantId: 'P001', plantName: 'Tulsi', task: 'Morning Watering', due: 'Every 2 days', doneToday: false },
    { id: 'c2', plantId: 'P031', plantName: 'Neem', task: 'Bright Sunlight Check', due: 'Daily 4–6h', doneToday: false },
  ],
  favorites: ['P001', 'P031'], // Tulsi & Neem highlighted initially
  savedPlants: ['P001'],
  recentPlantIds: ['P001', 'P002', 'P007'],
};

export function MobileAppProvider({ children }) {
  const [prefs, setPrefs] = useState(() => {
    try {
      const saved = localStorage.getItem(PREFS_KEY);
      return saved ? { ...DEFAULT_PREFS, ...JSON.parse(saved) } : DEFAULT_PREFS;
    } catch {
      return DEFAULT_PREFS;
    }
  });

  const [reports, setReports] = useState(() => {
    try {
      const saved = localStorage.getItem(REPORTS_KEY);
      return saved ? JSON.parse(saved) : [];
    } catch {
      return [];
    }
  });

  const [toast, setToast] = useState(null);
  const [notifications, setNotifications] = useState([
    {
      id: 'notif-1',
      title: 'Symptom NLP Model Active',
      detail: 'Bilingual English & Telugu classifier (74 conditions) is connected.',
      time: 'Live',
    },
    {
      id: 'notif-2',
      title: '40 Botanical Species Indexed',
      detail: 'Explore verified DIMPSAR plant morphology records in Knowledge Base.',
      time: 'KB',
    },
  ]);

  useEffect(() => {
    try {
      localStorage.setItem(PREFS_KEY, JSON.stringify(prefs));
    } catch {
      // ignore storage quota errors
    }
  }, [prefs]);

  useEffect(() => {
    try {
      localStorage.setItem(REPORTS_KEY, JSON.stringify(reports.slice(0, 25)));
    } catch {
      // ignore
    }
  }, [reports]);

  const showToast = (message, tone = 'info') => {
    setToast({ id: Date.now(), message, tone });
    setTimeout(() => {
      setToast((curr) => (curr && Date.now() - curr.id >= 2600 ? null : curr));
    }, 2800);
  };

  const triggerHaptic = (ms = 10) => {
    if (prefs.hapticsEnabled && typeof navigator !== 'undefined' && navigator.vibrate) {
      navigator.vibrate(ms);
    }
  };

  const updatePrefs = (patch) => {
    setPrefs((prev) => ({ ...prev, ...patch }));
  };

  const toggleFavorite = (plantId) => {
    triggerHaptic(12);
    setPrefs((prev) => {
      const exists = prev.favorites.includes(plantId);
      const favorites = exists
        ? prev.favorites.filter((id) => id !== plantId)
        : [plantId, ...prev.favorites];
      return { ...prev, favorites };
    });
  };

  const toggleSavedPlant = (plantId) => {
    triggerHaptic(14);
    setPrefs((prev) => {
      const exists = prev.savedPlants.includes(plantId);
      const savedPlants = exists
        ? prev.savedPlants.filter((id) => id !== plantId)
        : [plantId, ...prev.savedPlants];
      showToast(exists ? 'Removed from My Plants' : 'Saved to My Plants', 'success');
      return { ...prev, savedPlants };
    });
  };

  const recordRecentPlant = (plantId) => {
    setPrefs((prev) => ({
      ...prev,
      recentPlantIds: [plantId, ...prev.recentPlantIds.filter((id) => id !== plantId)].slice(0, 8),
    }));
  };

  const toggleCareDone = (careId) => {
    triggerHaptic(16);
    setPrefs((prev) => {
      const updated = (prev.careSchedule || DEFAULT_PREFS.careSchedule).map((c) =>
        c.id === careId ? { ...c, doneToday: !c.doneToday } : c
      );
      const completedCount = updated.filter((c) => c.doneToday).length;
      const careStreak = Math.max(prev.careStreak || 1, completedCount > 0 ? (prev.careStreak || 1) : 1);
      return {
        ...prev,
        careSchedule: updated,
        careStreak,
        lastWateredAt: new Date().toISOString(),
      };
    });
    showToast('Care schedule updated', 'success');
  };

  const addReport = (analysisPayload) => {
    if (!analysisPayload) return;
    const entry = {
      id: `rep-${Date.now()}`,
      analysisType: analysisPayload.analysisType || 'analysis',
      isMock: Boolean(analysisPayload.isMock),
      timestamp: analysisPayload.timestamp || new Date().toISOString(),
      summary:
        analysisPayload.plantIdentification?.topPredictions?.[0]?.common_name ||
        analysisPayload.symptomIdentification?.symptomAnalysis?.predictions?.[0]?.condition_label ||
        analysisPayload.symptomIdentification?.skinAnalysis?.predictions?.[0]?.condition_label ||
        analysisPayload.symptomIdentification?.skinAnalysis?.predictions?.[0]?.condition_name ||
        'Multimodal Analysis',
      payload: analysisPayload,
    };
    setReports((prev) => [entry, ...prev].slice(0, 25));
  };

  const dismissNotification = (id) => {
    setNotifications((prev) => prev.filter((n) => n.id !== id));
  };

  const t = MOBILE_TRANSLATIONS[prefs.language] || MOBILE_TRANSLATIONS.en;

  return (
    <MobileAppContext.Provider
      value={{
        prefs,
        updatePrefs,
        t,
        toggleFavorite,
        toggleSavedPlant,
        recordRecentPlant,
        toggleCareDone,
        reports,
        addReport,
        toast,
        showToast,
        triggerHaptic,
        notifications,
        dismissNotification,
      }}
    >
      {children}
    </MobileAppContext.Provider>
  );
}

export function useMobileApp() {
  const ctx = useContext(MobileAppContext);
  if (!ctx) throw new Error('useMobileApp must be used inside MobileAppProvider');
  return ctx;
}
