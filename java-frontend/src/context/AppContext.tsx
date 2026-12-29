import React, { createContext, useCallback, useContext, useEffect, useState } from 'react';
import {
  AYURVEDIC_PLANTS,
  DEFAULT_USER_PROFILE,
  INITIAL_NOTIFICATIONS,
  INITIAL_REPORTS,
} from '../data/knowledgeBase';
import { ayurvedaApi } from '../services/ayurvedaApi';
import type {
  AnalysisReport,
  AyurvedicPlant,
  NotificationItem,
  PlantIdentificationResult,
  UserProfile,
} from '../types/ayurveda';

interface AppContextValue {
  userProfile: UserProfile;
  updateUserProfile: (next: UserProfile) => Promise<{ syncedToBackend: boolean; error?: string }>;
  savedPlantIds: string[];
  toggleSavePlant: (plantId: string) => void;
  savedPlants: AyurvedicPlant[];
  knowledgePlants: AyurvedicPlant[];
  reports: AnalysisReport[];
  addReport: (report: Omit<AnalysisReport, 'id' | 'createdAt'>) => AnalysisReport;
  deleteReport: (id: string) => Promise<void>;
  notifications: NotificationItem[];
  markAllNotificationsRead: () => void;
  markNotificationRead: (id: string) => void;
  backendStatus: 'checking' | 'connected' | 'offline';
  refreshBackendHealth: () => Promise<void>;
  isAuthenticated: boolean;
  logoutMessage: string | null;
  handleLogout: () => Promise<void>;
  signInDemoSession: () => void;
  isChatOpen: boolean;
  setIsChatOpen: (open: boolean) => void;
  chatDraftPrompt: string | null;
  openChatWithPrompt: (prompt: string) => void;
  clearChatDraftPrompt: () => void;
  latestIdentification: PlantIdentificationResult | null;
  setLatestIdentification: (result: PlantIdentificationResult | null) => void;
  setAppLanguage: (language: UserProfile['preferences']['language']) => void;
  isSearchOpen: boolean;
  setIsSearchOpen: (open: boolean) => void;
}

const AppContext = createContext<AppContextValue | null>(null);

const STORAGE_KEYS = {
  profile: 'ayurveda_ai_profile_v1',
  savedPlants: 'ayurveda_ai_saved_plants_v1',
  reports: 'ayurveda_ai_reports_v1',
};

export const AppProvider: React.FC<{ children: React.ReactNode }> = ({ children }) => {
  const [userProfile, setUserProfile] = useState<UserProfile>(() => {
    try {
      const raw = localStorage.getItem(STORAGE_KEYS.profile);
      return raw ? (JSON.parse(raw) as UserProfile) : DEFAULT_USER_PROFILE;
    } catch {
      return DEFAULT_USER_PROFILE;
    }
  });

  const [savedPlantIds, setSavedPlantIds] = useState<string[]>(() => {
    try {
      const raw = localStorage.getItem(STORAGE_KEYS.savedPlants);
      return raw ? (JSON.parse(raw) as string[]) : ['tulsi', 'neem', 'ashwagandha'];
    } catch {
      return ['tulsi', 'neem', 'ashwagandha'];
    }
  });

  const [reports, setReports] = useState<AnalysisReport[]>(() => {
    try {
      const raw = localStorage.getItem(STORAGE_KEYS.reports);
      return raw ? (JSON.parse(raw) as AnalysisReport[]) : INITIAL_REPORTS;
    } catch {
      return INITIAL_REPORTS;
    }
  });

  const [notifications, setNotifications] = useState<NotificationItem[]>(INITIAL_NOTIFICATIONS);
  const [knowledgePlants, setKnowledgePlants] = useState<AyurvedicPlant[]>(AYURVEDIC_PLANTS);
  const [backendStatus, setBackendStatus] = useState<'checking' | 'connected' | 'offline'>('checking');
  const [isAuthenticated, setIsAuthenticated] = useState(true);
  const [logoutMessage, setLogoutMessage] = useState<string | null>(null);
  const [isChatOpen, setIsChatOpen] = useState(false);
  const [chatDraftPrompt, setChatDraftPrompt] = useState<string | null>(null);
  const [latestIdentification, setLatestIdentification] =
    useState<PlantIdentificationResult | null>(null);
  const [isSearchOpen, setIsSearchOpen] = useState(false);

  const refreshBackendHealth = useCallback(async () => {
    setBackendStatus('checking');
    try {
      await ayurvedaApi.checkHealth();
      setBackendStatus('connected');
      try {
        const [kbRows, dbReports] = await Promise.all([
          ayurvedaApi.getKnowledgeBase().catch(() => null),
          ayurvedaApi.getReports().catch(() => null),
        ]);
        if (Array.isArray(kbRows) && kbRows.length > 0) {
          // Keep rich curated top entries (with local 3D/hero images) first, merged with real API rows
          const curatedBySci = new Map(
            AYURVEDIC_PLANTS.map((p) => [p.scientificName.toLowerCase(), p])
          );
          const merged = kbRows.map((row) => {
            const curated = curatedBySci.get((row.scientificName || '').toLowerCase());
            return curated
              ? {
                  ...row,
                  imageUrl: curated.imageUrl,
                  doshaEffect: curated.doshaEffect,
                  rasa: curated.rasa,
                  virya: curated.virya,
                  vipaka: curated.vipaka,
                }
              : row;
          });
          setKnowledgePlants(merged);
        }
        if (Array.isArray(dbReports) && dbReports.length > 0) {
          setReports(dbReports);
        }
      } catch {
        // Non-fatal hydration error
      }
    } catch {
      setBackendStatus('offline');
    }
  }, []);

  useEffect(() => {
    void refreshBackendHealth();
  }, [refreshBackendHealth]);

  useEffect(() => {
    try {
      localStorage.setItem(STORAGE_KEYS.profile, JSON.stringify(userProfile));
    } catch {
      // ignore storage quota errors
    }
  }, [userProfile]);

  useEffect(() => {
    try {
      localStorage.setItem(STORAGE_KEYS.savedPlants, JSON.stringify(savedPlantIds));
    } catch {
      // ignore storage quota errors
    }
  }, [savedPlantIds]);

  useEffect(() => {
    try {
      localStorage.setItem(STORAGE_KEYS.reports, JSON.stringify(reports));
    } catch {
      // ignore storage quota errors
    }
  }, [reports]);

  const updateUserProfile = useCallback(async (next: UserProfile) => {
    setUserProfile(next);
    try {
      await ayurvedaApi.updateProfile(next);
      return { syncedToBackend: true };
    } catch (err) {
      return {
        syncedToBackend: false,
        error: err instanceof Error ? err.message : 'Backend profile endpoint unavailable',
      };
    }
  }, []);

  const toggleSavePlant = useCallback((plantId: string) => {
    setSavedPlantIds((prev) =>
      prev.includes(plantId) ? prev.filter((id) => id !== plantId) : [plantId, ...prev]
    );
  }, []);

  const savedPlants = knowledgePlants.filter((p) => savedPlantIds.includes(p.id));

  const addReport = useCallback((report: Omit<AnalysisReport, 'id' | 'createdAt'>): AnalysisReport => {
    const now = new Date();
    const formattedDate = `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, '0')}-${String(
      now.getDate()
    ).padStart(2, '0')} ${String(now.getHours()).padStart(2, '0')}:${String(
      now.getMinutes()
    ).padStart(2, '0')}`;

    const created: AnalysisReport = {
      ...report,
      id: `RPT-${now.getFullYear()}-${String(Math.floor(1000 + Math.random() * 9000))}`,
      createdAt: formattedDate,
    };

    setReports((prev) => [created, ...prev]);

    void ayurvedaApi.saveReport(created).catch(() => {
      // Local state still retains saved report if backend is offline
    });

    return created;
  }, []);

  const deleteReport = useCallback(async (id: string) => {
    setReports((prev) => prev.filter((r) => r.id !== id));
    try {
      await ayurvedaApi.deleteReport(id);
    } catch {
      // Local removal completed; backend sync optional when offline
    }
  }, []);

  const markAllNotificationsRead = useCallback(() => {
    setNotifications((prev) => prev.map((n) => ({ ...n, unread: false })));
  }, []);

  const markNotificationRead = useCallback((id: string) => {
    setNotifications((prev) =>
      prev.map((n) => (n.id === id ? { ...n, unread: false } : n))
    );
  }, []);

  const handleLogout = useCallback(async () => {
    try {
      await ayurvedaApi.logout();
      setLogoutMessage('Signed out via backend authentication service.');
    } catch {
      setLogoutMessage(
        'Local session cleared. Backend endpoint POST /api/auth/logout is not currently connected.'
      );
    } finally {
      localStorage.removeItem('ayurveda_auth_token');
      setIsAuthenticated(false);
    }
  }, []);

  const signInDemoSession = useCallback(() => {
    setIsAuthenticated(true);
    setLogoutMessage(null);
  }, []);

  const openChatWithPrompt = useCallback((prompt: string) => {
    setChatDraftPrompt(prompt);
    setIsChatOpen(true);
  }, []);

  const clearChatDraftPrompt = useCallback(() => {
    setChatDraftPrompt(null);
  }, []);

  const setAppLanguage = useCallback(
    (language: UserProfile['preferences']['language']) => {
      setUserProfile((prev) => ({
        ...prev,
        preferences: {
          ...prev.preferences,
          language,
        },
      }));
    },
    []
  );

  useEffect(() => {
    const lang = userProfile.preferences.language;
    document.documentElement.lang =
      lang === 'Hindi' ? 'hi' : lang === 'Telugu' ? 'te' : 'en';
  }, [userProfile.preferences.language]);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault();
        setIsSearchOpen((prev) => !prev);
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, []);

  return (
    <AppContext.Provider
      value={{
        userProfile,
        updateUserProfile,
        savedPlantIds,
        toggleSavePlant,
        savedPlants,
        knowledgePlants,
        reports,
        addReport,
        deleteReport,
        notifications,
        markAllNotificationsRead,
        markNotificationRead,
        backendStatus,
        refreshBackendHealth,
        isAuthenticated,
        logoutMessage,
        handleLogout,
        signInDemoSession,
        isChatOpen,
        setIsChatOpen,
        chatDraftPrompt,
        openChatWithPrompt,
        clearChatDraftPrompt,
        latestIdentification,
        setLatestIdentification,
        setAppLanguage,
        isSearchOpen,
        setIsSearchOpen,
      }}
    >
      {children}
    </AppContext.Provider>
  );
};

export function useApp() {
  const ctx = useContext(AppContext);
  if (!ctx) {
    throw new Error('useApp must be used inside AppProvider');
  }
  return ctx;
}
