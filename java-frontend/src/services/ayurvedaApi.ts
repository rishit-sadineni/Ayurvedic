import type { LiveDiseaseFlowResponse } from '../data/diseaseRemedyFlow';
import { apiRequest } from './apiClient';
import type {
  AIAnalysisResult,
  AnalysisReport,
  AyurvedicPlant,
  BackendHealthInfo,
  PlantIdentificationResult,
  SkinAnalysisResult,
  SymptomAnalysisResult,
  UserProfile,
} from '../types/ayurveda';

interface RawSkinPrediction {
  condition_id?: string | null;
  condition_label?: string;
  condition_name?: string;
  confidence?: number;
  clinical_group?: string | null;
  typical_visible_features?: string | null;
}

interface RawMultimodalPayload {
  isMock?: boolean;
  isUnsupportedImage?: boolean;
  isUncertain?: boolean;
  oodWarning?: string | null;
  answer?: string;
  disclaimer?: string;
  agentTrace?: string[];
  sources?: { title: string; url?: string | null; source?: string | null; snippet?: string | null }[];
  symptomIdentification?: {
    skinAnalysis?: {
      isMock?: boolean;
      predictions?: RawSkinPrediction[];
      raw?: {
        uncertainty_note?: string;
        follow_up_questions?: string[];
        safety_notices?: string[];
      };
    };
  };
  symptomPlantMapping?: {
    supportedMappings?: {
      plant_id?: string;
      Plant_ID?: string;
      common_name?: string;
      Common_Name?: string;
      scientific_name?: string;
      Scientific_Name?: string;
      rationale?: string;
      evidence?: string;
    }[];
  };
  explainableAi?: {
    limitations?: string[];
  };
}

function normalizeSkinPayload(raw: RawMultimodalPayload): SkinAnalysisResult {
  const skinRaw = raw.symptomIdentification?.skinAnalysis;
  const predictions = (skinRaw?.predictions || []).map((p) => ({
    condition_id: p.condition_id ?? null,
    condition_label: p.condition_label || p.condition_name || 'Unspecified category',
    condition_name: p.condition_name || p.condition_label || 'Unspecified category',
    confidence: Number(p.confidence || 0),
    clinical_group: p.clinical_group ?? null,
    typical_visible_features: p.typical_visible_features ?? null,
  }));

  const relatedPlants = (raw.symptomPlantMapping?.supportedMappings || []).map((m) => ({
    plantId: m.plant_id || m.Plant_ID,
    commonName: m.common_name || m.Common_Name,
    scientificName: m.scientific_name || m.Scientific_Name,
    rationale: m.rationale || m.evidence,
  }));

  const precautions =
    raw.explainableAi?.limitations && raw.explainableAi.limitations.length > 0
      ? raw.explainableAi.limitations
      : skinRaw?.raw?.safety_notices || [
          'AI visual skin screening is informational only and is not a medical diagnosis. Consult a qualified dermatologist or clinician.',
        ];

  return {
    isMock: Boolean(skinRaw?.isMock ?? raw.isMock),
    isUnsupportedImage: Boolean(raw.isUnsupportedImage),
    isUncertain: Boolean(raw.isUncertain),
    oodWarning: raw.oodWarning ?? null,
    uncertaintyNote: skinRaw?.raw?.uncertainty_note ?? null,
    answer: raw.answer || '',
    disclaimer:
      raw.disclaimer ||
      'Educational screening support only — not a medical diagnosis. Consult a qualified healthcare professional.',
    predictions,
    followUpQuestions: skinRaw?.raw?.follow_up_questions || [],
    relatedPlants,
    precautions,
    sources: raw.sources || [],
    agentTrace: raw.agentTrace || [],
  };
}

export const ayurvedaApi = {
  checkHealth: () => apiRequest<BackendHealthInfo>('/health', { timeoutMs: 12000 }),

  identifyPlant: (file: File, language?: string) => {
    const formData = new FormData();
    formData.append('image', file);
    if (language) formData.append('language', language);
    return apiRequest<PlantIdentificationResult>('/plants/identify', {
      method: 'POST',
      body: formData,
      timeoutMs: 90000,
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
      timeoutMs: 45000,
    }),

  runAiAnalysis: (payload: { query: string; context?: string; language?: string }) =>
    apiRequest<AIAnalysisResult>('/ai/analyze', {
      method: 'POST',
      body: JSON.stringify(payload),
      timeoutMs: 60000,
    }),

  askDiseaseFlow: (payload: {
    query: string;
    location?: string;
    language?: string;
    conversation_id?: string;
  }) =>
    apiRequest<LiveDiseaseFlowResponse>('/assistant/disease-flow', {
      method: 'POST',
      body: JSON.stringify(payload),
      timeoutMs: 120000,
    }),

  resetAssistantSession: (conversationId?: string) =>
    apiRequest<{ cleared: string[] }>(
      `/assistant/reset${conversationId ? `?conversation_id=${encodeURIComponent(conversationId)}` : ''}`,
      { method: 'POST', timeoutMs: 8000 }
    ),

  askPlantChat: (payload: {
    plant_name: string;
    scientific_name?: string;
    question: string;
    conversation_id?: string;
    language?: string;
    model?: string;
  }) =>
    apiRequest<{
      reply: string;
      conversation_id: string;
      session_key: string;
      session_reused: boolean;
      model: string;
      duration_ms: number;
      sources?: { title: string; url?: string | null }[];
    }>('/plants/chat', {
      method: 'POST',
      body: JSON.stringify(payload),
      timeoutMs: 120000,
    }),

  resetPlantChatSession: (plantName: string, conversationId?: string) =>
    apiRequest<{ cleared: string[]; session_key: string }>(
      `/plants/chat/reset?plant_name=${encodeURIComponent(plantName)}${
        conversationId ? `&conversation_id=${encodeURIComponent(conversationId)}` : ''
      }`,
      { method: 'POST', timeoutMs: 8000 }
    ),

  sendChatMessage: (payload: {
    message: string;
    history: { role: 'user' | 'assistant'; content: string }[];
    conversation_id?: string;
    language?: string;
  }) =>
    apiRequest<{
      reply: string;
      conversation_id?: string;
      sources?: { title: string; url?: string | null; source?: string | null }[];
    }>('/chat', {
      method: 'POST',
      body: JSON.stringify(payload),
      timeoutMs: 60000,
    }),

  analyzeSkin: async (
    file: File,
    options?: { observations?: string; affectedArea?: string; language?: string }
  ): Promise<SkinAnalysisResult> => {
    const formData = new FormData();
    formData.append('skinImage', file);
    const contextParts = [
      options?.affectedArea ? `Affected area: ${options.affectedArea}` : '',
      options?.observations?.trim() || '',
    ].filter(Boolean);
    if (contextParts.length > 0) {
      formData.append('symptomText', contextParts.join('. '));
    }
    if (options?.language) {
      formData.append('language', options.language);
    }
    const endpoint =
      contextParts.length > 0 ? '/analyze/multimodal' : '/analyze/skin';
    const raw = await apiRequest<RawMultimodalPayload>(endpoint, {
      method: 'POST',
      body: formData,
      timeoutMs: 90000,
    });
    return normalizeSkinPayload(raw);
  },

  sendAssistantMessage: async (payload: {
    message: string;
    imageFile?: File | null;
    imageMode?: 'plant' | 'skin';
    history: { role: 'user' | 'assistant'; content: string }[];
    language?: string;
  }) => {
    if (payload.imageFile) {
      const formData = new FormData();
      const fieldName = payload.imageMode === 'skin' ? 'skinImage' : 'leafImage';
      formData.append(fieldName, payload.imageFile);
      if (payload.message.trim()) {
        formData.append('symptomText', payload.message.trim());
      }
      if (payload.language) {
        formData.append('language', payload.language);
      }
      const res = await apiRequest<RawMultimodalPayload>('/analyze/multimodal', {
        method: 'POST',
        body: formData,
        timeoutMs: 90000,
      });
      return {
        reply: res.answer || 'Multimodal analysis completed.',
        sources: res.sources || [],
        agentTrace: res.agentTrace || [],
      };
    }

    const res = await apiRequest<{
      reply: string;
      conversation_id?: string;
      sources?: { title: string; url?: string | null; source?: string | null }[];
    }>('/chat', {
      method: 'POST',
      body: JSON.stringify({
        message: payload.message,
        history: payload.history,
        language: payload.language,
      }),
      timeoutMs: 60000,
    });
    return {
      reply: res.reply,
      sources: res.sources || [],
      agentTrace: [],
    };
  },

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
