import { useEffect, useState } from 'react';
import { BrowserRouter, Navigate, Route, Routes, useLocation } from 'react-router-dom';
import { AnalysisProvider } from './context/AnalysisContext';
import { MobileAppProvider } from './context/MobileAppContext';
import Layout from './components/Layout';
import MobileShell from './components/mobile/MobileShell';
import HomePage from './pages/HomePage';
import AboutPage from './pages/AboutPage';
import DashboardPage from './pages/DashboardPage';
import PlantIdentificationPage from './pages/PlantIdentificationPage';
import SymptomAnalysisPage from './pages/SymptomAnalysisPage';
import SkinAnalysisPage from './pages/SkinAnalysisPage';
import MultimodalAnalysisPage from './pages/MultimodalAnalysisPage';
import KnowledgeBasePage from './pages/KnowledgeBasePage';
import ExplainableAiPage from './pages/ExplainableAiPage';
import AgentsInfoPage from './pages/AgentsInfoPage';
import MobileHomePage from './pages/mobile/MobileHomePage';
import MobileIdentifyPage from './pages/mobile/MobileIdentifyPage';
import MobileAiPage from './pages/mobile/MobileAiPage';
import MobileExplorePage from './pages/mobile/MobileExplorePage';
import MobileProfilePage from './pages/mobile/MobileProfilePage';
import MobilePlantDetailPage from './pages/mobile/MobilePlantDetailPage';

function useIsMobileViewport() {
  const [isMobile, setIsMobile] = useState(() =>
    typeof window !== 'undefined' ? window.innerWidth < 768 : false
  );

  useEffect(() => {
    const mq = window.matchMedia('(max-width: 767px)');
    const update = () => setIsMobile(mq.matches);
    update();
    mq.addEventListener('change', update);
    return () => mq.removeEventListener('change', update);
  }, []);

  return isMobile;
}

function AppRoutes() {
  const location = useLocation();
  const isMobileViewport = useIsMobileViewport();
  const forceDesktop = new URLSearchParams(location.search).get('view') === 'desktop';
  const isMobileRoute = location.pathname.startsWith('/m');
  const useMobileExperience = isMobileRoute || (isMobileViewport && !forceDesktop);

  if (useMobileExperience) {
    return (
      <Routes>
        <Route
          path="/m"
          element={
            <MobileShell isHome basePath="/m">
              <MobileHomePage basePath="/m" />
            </MobileShell>
          }
        />
        <Route
          path="/m/identify"
          element={
            <MobileShell title="Scan" basePath="/m">
              <MobileIdentifyPage basePath="/m" />
            </MobileShell>
          }
        />
        <Route
          path="/m/ai"
          element={
            <MobileShell title="AyurVeda AI" basePath="/m">
              <MobileAiPage />
            </MobileShell>
          }
        />
        <Route
          path="/m/explore"
          element={
            <MobileShell title="Explore" basePath="/m">
              <MobileExplorePage basePath="/m" />
            </MobileShell>
          }
        />
        <Route
          path="/m/plant/:id"
          element={
            <MobileShell title="Plant Profile" basePath="/m">
              <MobilePlantDetailPage basePath="/m" />
            </MobileShell>
          }
        />
        <Route
          path="/m/profile"
          element={
            <MobileShell title="Profile" basePath="/m">
              <MobileProfilePage basePath="/m" />
            </MobileShell>
          }
        />

        {/* Automatic Mobile-First Adaptation for Root & Existing Routes on < 768px */}
        <Route
          path="/"
          element={
            <MobileShell isHome basePath="">
              <MobileHomePage basePath="" />
            </MobileShell>
          }
        />
        <Route
          path="/identify"
          element={
            <MobileShell title="Scan" basePath="">
              <MobileIdentifyPage basePath="" />
            </MobileShell>
          }
        />
        <Route
          path="/ai"
          element={
            <MobileShell title="AyurVeda AI" basePath="">
              <MobileAiPage />
            </MobileShell>
          }
        />
        <Route
          path="/explore"
          element={
            <MobileShell title="Explore" basePath="">
              <MobileExplorePage basePath="" />
            </MobileShell>
          }
        />
        <Route
          path="/plant/:id"
          element={
            <MobileShell title="Plant Profile" basePath="">
              <MobilePlantDetailPage basePath="" />
            </MobileShell>
          }
        />
        <Route
          path="/profile"
          element={
            <MobileShell title="Profile" basePath="">
              <MobileProfilePage basePath="" />
            </MobileShell>
          }
        />
        <Route path="/plant-identification" element={<Navigate to="/identify?mode=plant" replace />} />
        <Route path="/skin-analysis" element={<Navigate to="/identify?mode=skin" replace />} />
        <Route path="/symptom-analysis" element={<Navigate to="/identify?mode=symptoms" replace />} />
        <Route path="/dashboard" element={<Navigate to="/identify" replace />} />
        <Route path="/multimodal" element={<Navigate to="/ai" replace />} />
        <Route path="/knowledge-base" element={<Navigate to="/explore" replace />} />
        <Route path="/explainable-ai" element={<Navigate to="/profile?tab=reports" replace />} />
        <Route path="/about" element={<Navigate to="/" replace />} />
        <Route path="/agents" element={<Navigate to="/" replace />} />
      </Routes>
    );
  }

  return (
    <Layout>
      <Routes>
        <Route path="/" element={<HomePage />} />
        <Route path="/about" element={<AboutPage />} />
        <Route path="/dashboard" element={<DashboardPage />} />
        <Route path="/plant-identification" element={<PlantIdentificationPage />} />
        <Route path="/symptom-analysis" element={<SymptomAnalysisPage />} />
        <Route path="/skin-analysis" element={<SkinAnalysisPage />} />
        <Route path="/multimodal" element={<MultimodalAnalysisPage />} />
        <Route path="/knowledge-base" element={<KnowledgeBasePage />} />
        <Route path="/explainable-ai" element={<ExplainableAiPage />} />
        <Route path="/agents" element={<AgentsInfoPage />} />
      </Routes>
    </Layout>
  );
}

export default function App() {
  return (
    <AnalysisProvider>
      <MobileAppProvider>
        <BrowserRouter>
          <AppRoutes />
        </BrowserRouter>
      </MobileAppProvider>
    </AnalysisProvider>
  );
}
