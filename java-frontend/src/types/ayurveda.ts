export interface AyurvedicPlant {
  id: string;
  commonName: string;
  sanskritName: string;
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
}

export interface PlantIdentificationResult {
  commonName: string;
  scientificName: string;
  family: string;
  category: string;
  confidence: number;
  nativeRegion: string;
  ayurvedicClassification: string;
  medicinalProperties: string[];
  traditionalUses: string[];
  partsUsed: string[];
  preparationMethods: string[];
  precautions: string[];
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

export type ReportType = 'Plant Identification' | 'Symptom Analysis' | 'AI Analysis';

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
    theme: 'Soft Mint (Default)' | 'Pure Botanical White' | 'Warm Ayurvedic Beige';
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
