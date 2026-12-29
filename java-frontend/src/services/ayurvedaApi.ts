import { apiRequest } from './apiClient';
import type {
  AIAnalysisResult,
  AnalysisReport,
  AyurvedicPlant,
  PlantIdentificationResult,
  SymptomAnalysisResult,
  UserProfile,
} from '../types/ayurveda';

export const ayurvedaApi = {
  checkHealth: () =>
    apiRequest<{ status: string; version?: string }>('/health', { timeoutMs: 2500 }),

  identifyPlant: (file: File, language?: string) => {
    const formData = new FormData();
    formData.append('image', file);
    if (language) formData.append('language', language);
    return apiRequest<PlantIdentificationResult>('/plants/identify', {
      method: 'POST',
      body: formData,
      timeoutMs: 30000,
    });
  },

  analyzeSymptoms: (payload: {
    symptoms: string[];
    duration: string;
    severity: string;
    observations: string;
    language?: string;
  }) =>
    apiRequest<SymptomAnalysisResult>('/symptoms/analyze', {
      method: 'POST',
      body: JSON.stringify(payload),
      timeoutMs: 25000,
    }),

  runAiAnalysis: (payload: { query: string; context?: string; language?: string }) =>
    apiRequest<AIAnalysisResult>('/ai/analyze', {
      method: 'POST',
      body: JSON.stringify(payload),
      timeoutMs: 30000,
    }),

  sendChatMessage: (payload: {
    message: string;
    history: { role: 'user' | 'assistant'; content: string }[];
    conversation_id?: string;
    language?: string;
  }) =>
    apiRequest<{ reply: string; conversation_id?: string }>('/chat', {
      method: 'POST',
      body: JSON.stringify(payload),
      timeoutMs: 30000,
    }),

  getProfile: () => apiRequest<UserProfile>('/user/profile'),

  getKnowledgeBase: () => apiRequest<AyurvedicPlant[]>('/knowledge-base'),

  getReports: () => apiRequest<AnalysisReport[]>('/reports'),

  saveReport: (report: Omit<AnalysisReport, 'id' | 'createdAt'>) =>
    apiRequest<AnalysisReport>('/reports', {
      method: 'POST',
      body: JSON.stringify(report),
    }),

  deleteReport: (id: string) =>
    apiRequest<{ deleted: boolean }>(`/reports/${encodeURIComponent(id)}`, {
      method: 'DELETE',
    }),

  updateProfile: (profile: UserProfile) =>
    apiRequest<UserProfile>('/user/profile', {
      method: 'PUT',
      body: JSON.stringify(profile),
    }),

  logout: () =>
    apiRequest<{ success: boolean }>('/auth/logout', {
      method: 'POST',
      timeoutMs: 4000,
    }),
};
