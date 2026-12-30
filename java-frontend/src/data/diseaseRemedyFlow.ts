export interface ToolCallTraceItem {
  tool: string;
  args: Record<string, unknown>;
  summary: string;
}

export interface LivePlantEntry {
  commonName: string;
  scientificName: string;
  sanskritName?: string;
  imageUrl?: string;
  imageSourceUrl?: string;
  preparationMethods: string[];
  caution?: string;
}

export interface LiveMedicineEntry {
  name: string;
  form: string;
  availability: string;
  url?: string;
}

export interface LiveLocationEntry {
  name: string;
  address: string;
  category: string;
  lat?: string;
  lon?: string;
  mapsUrl?: string;
  osmUrl?: string;
}

export interface LiveDiseaseFlowResponse {
  diseaseName: string;
  twoLineSummary: string;
  location?: string;
  plants: LivePlantEntry[];
  medicines: LiveMedicineEntry[];
  locations: LiveLocationEntry[];
  sources: { title: string; url?: string }[];
  disclaimer?: string;
  toolsUsed?: ToolCallTraceItem[];
  model?: string;
  conversationId?: string;
  sessionReused?: boolean;
  timingsMs?: {
    totalMs: number;
    agyMs: number;
    imageLookupMs: number;
    locationLookupMs: number;
    imageCacheHits?: number;
    locationCacheHits?: number;
    overlappedLocations?: boolean;
  };
}
