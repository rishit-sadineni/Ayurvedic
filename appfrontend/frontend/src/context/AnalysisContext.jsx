import { createContext, useContext, useEffect, useState } from 'react';
import { fetchHealth } from '../services/api';

const AnalysisContext = createContext(null);
const STORAGE_KEY = 'aurvedha_latest_analysis_v1';

export function AnalysisProvider({ children }) {
  const [latestAnalysis, setLatestAnalysisState] = useState(() => {
    try {
      const saved = sessionStorage.getItem(STORAGE_KEY);
      return saved ? JSON.parse(saved) : null;
    } catch {
      return null;
    }
  });

  const [systemHealth, setSystemHealth] = useState(null);

  const setLatestAnalysis = (result) => {
    setLatestAnalysisState(result);
    try {
      if (result) {
        sessionStorage.setItem(STORAGE_KEY, JSON.stringify(result));
      } else {
        sessionStorage.removeItem(STORAGE_KEY);
      }
    } catch {
      // Ignore storage quota issues
    }
  };

  useEffect(() => {
    fetchHealth()
      .then((data) => setSystemHealth(data))
      .catch(() => setSystemHealth({ status: 'offline' }));
  }, []);

  return (
    <AnalysisContext.Provider
      value={{ latestAnalysis, setLatestAnalysis, systemHealth, setSystemHealth }}
    >
      {children}
    </AnalysisContext.Provider>
  );
}

export function useAnalysis() {
  const ctx = useContext(AnalysisContext);
  if (!ctx) throw new Error('useAnalysis must be used inside AnalysisProvider');
  return ctx;
}
