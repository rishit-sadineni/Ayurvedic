import React from 'react';
import { BrowserRouter, Navigate, Route, Routes } from 'react-router-dom';
import { MotionConfig } from 'motion/react';
import { AppLayout } from './components/layout/AppLayout';
import { AppProvider } from './context/AppContext';
import { AiAnalysisPage } from './pages/AiAnalysisPage';
import { AiAssistantPage } from './pages/AiAssistantPage';
import { DashboardPage } from './pages/DashboardPage';
import { KnowledgeBasePage } from './pages/KnowledgeBasePage';
import { KnowledgeGraphPage } from './pages/KnowledgeGraphPage';
import { PlantComparisonPage } from './pages/PlantComparisonPage';
import { PlantIdentificationPage } from './pages/PlantIdentificationPage';
import { ReportsPage } from './pages/ReportsPage';
import { SavedPlantsPage } from './pages/SavedPlantsPage';
import { SettingsPage } from './pages/SettingsPage';
import { SkinAnalysisPage } from './pages/SkinAnalysisPage';
import { SymptomAnalysisPage } from './pages/SymptomAnalysisPage';

export const App: React.FC = () => {
  return (
    <MotionConfig reducedMotion="user">
      <AppProvider>
        <BrowserRouter>
          <Routes>
            <Route element={<AppLayout />}>
              <Route path="/" element={<DashboardPage />} />
              <Route path="/identify" element={<PlantIdentificationPage />} />
              <Route path="/skin" element={<SkinAnalysisPage />} />
              <Route path="/assistant" element={<AiAssistantPage />} />
              <Route path="/symptoms" element={<SymptomAnalysisPage />} />
              <Route path="/ai-analysis" element={<AiAnalysisPage />} />
              <Route path="/knowledge-base" element={<KnowledgeBasePage />} />
              <Route path="/saved" element={<SavedPlantsPage />} />
              <Route path="/compare" element={<PlantComparisonPage />} />
              <Route path="/knowledge-graph" element={<KnowledgeGraphPage />} />
              <Route path="/reports" element={<ReportsPage />} />
              <Route path="/settings" element={<SettingsPage />} />
              <Route path="*" element={<Navigate to="/" replace />} />
            </Route>
          </Routes>
        </BrowserRouter>
      </AppProvider>
    </MotionConfig>
  );
};

export default App;
