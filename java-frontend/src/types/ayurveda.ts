export interface AyurvedicPlant {
  id: string;
  plantId?: string;
  commonName: string;
  sanskritName: string;
  teluguName?: string;
  scientificName: string;
  family: string;
  category: string;
  nativeRegion: string;
  imageUrl: string;
  doshaEffect: string;
  rasa: string;
  virya: string;
  vipaka: string;
  medicinalProperties: string[];
  traditionalUses: string[];
  partsUsed: string[];
  preparationMethods: string[];
  associatedSymptoms: string[];
  precautions: string[];
  references: string[];
  summary: string;
  morphology?: {
    shape?: string;
    margin?: string;
    texture?: string;
  };
}

export interface PlantIdentificationResult {
  plantId?: string;
  commonName: string;
  scientificName: string;
  family: string;
  category: string;
  confidence: number;
  nativeRegion: string;
  ayurvedicClassification: string;
  regionalNames?: {
    ayurvedic?: string;
    sanskrit?: string;
    telugu?: string;
  };
  morphology?: {
    shape?: string;
    margin?: string;
    texture?: string;
  };
  topCandidates?: {
    plantId?: string;
    commonName: string;
    scientificName: string;
    family?: string;
    confidence: number;
  }[];
  medicinalProperties: string[];
  traditionalUses: string[];
  partsUsed: string[];
  preparationMethods: string[];
  precautions: string[];
  sources?: { title: string; url?: string | null; source?: string | null; snippet?: string | null }[];
  oodWarning?: string | null;
  isUnsupportedImage?: boolean;
  isUncertain?: boolean;
  answer?: string;
  isSamplePreview?: boolean;
}

export type SymptomCategory =
  | 'Digestive'
  | 'Respiratory'
  | 'Skin'
  | 'General Wellness'
  | 'Musculoskeletal'
  | 'Neurological';

export interface SymptomOption {
  id: string;
  label: string;
  category: SymptomCategory;
}

export interface SymptomAnalysisResult {
  summary: string;
  ayurvedicConcepts: string[];
  doshaInformation: string;
  relatedPlants: {
    name: string;
    scientificName: string;
    rationale: string;
  }[];
  traditionalApplications: string[];
  supportingReferences: string[];
  precautions: string[];
  isSamplePreview?: boolean;
}

export interface AIAnalysisResult {
  query: string;
  plantIntelligence: string;
  medicinalProperties: string[];
  ayurvedicClassification: string;
  traditionalApplications: string[];
  plantToSymptomRelationships: string[];
  knowledgeReferences: string[];
  precautions: string[];
  isSamplePreview?: boolean;
}

export type ReportType = 'Plant Identification' | 'Skin Analysis' | 'Symptom Analysis' | 'AI Analysis';

export interface SkinPredictionItem {
  condition_id?: string | null;
  condition_label: string;
  condition_name: string;
  confidence: number;
  clinical_group?: string | null;
  typical_visible_features?: string | null;
}

export interface SkinAnalysisResult {
  isMock: boolean;
  isUnsupportedImage?: boolean;
  isUncertain?: boolean;
  oodWarning?: string | null;
  uncertaintyNote?: string | null;
  answer: string;
  disclaimer: string;
  predictions: SkinPredictionItem[];
  followUpQuestions: string[];
  relatedPlants: {
    plantId?: string;
    commonName?: string;
    scientificName?: string;
    rationale?: string;
  }[];
  precautions: string[];
  sources: { title: string; url?: string | null; source?: string | null; snippet?: string | null }[];
  agentTrace: string[];
}

export interface BackendHealthInfo {
  status: string;
  version?: string;
  backend?: string;
  database?: string;
  models_ready?: {
    plant_domain_net?: boolean;
    plant_bioclip_2_5?: boolean;
    skin_densenet201_onnx?: boolean;
    hybrid_rag?: boolean;
    gemini_configured?: boolean;
  };
  datasets_ready?: {
    plant_species?: number;
    monographs?: number;
    skin_conditions?: number;
    symptom_records?: number;
  };
}

export interface IdentifiedHistoryItem {
  id: string;
  plantId?: string;
  commonName: string;
  scientificName: string;
  family: string;
  confidence: number;
  timestamp: string;
  isUnsupportedImage?: boolean;
}

export interface AnalysisReport {
  id: string;
  title: string;
  type: ReportType;
  subject: string;
  createdAt: string;
  status: 'Completed' | 'Saved' | 'Archived';
  confidenceOrScore?: string;
  summary: string;
  details: Record<string, string | string[]>;
}

export interface ChatMessage {
  id: string;
  role: 'user' | 'assistant' | 'error';
  content: string;
  timestamp: string;
  endpointHint?: string;
}

export interface UserProfile {
  fullName: string;
  email: string;
  role: string;
  avatarUrl?: string;
  preferences: {
    theme: 'Soft Mint (Default)' | 'Pure Botanical White' | 'Warm Ayurvedic Beige' | 'AUSHIQ Dark (Botanical)';
    language: 'English' | 'Hindi' | 'Telugu' | 'Sanskrit & English';
    notifications: boolean;
    compactDashboard: boolean;
  };
  aiPreferences: {
    preferredLanguage: 'English' | 'Sanskrit Terminology' | 'Simple Everyday';
    responseDetail: 'Concise' | 'Balanced' | 'Comprehensive';
    includeReferences: boolean;
    educationalDisclaimers: boolean;
  };
}

export interface NotificationItem {
  id: string;
  title: string;
  description: string;
  time: string;
  unread: boolean;
  route: string;
}
