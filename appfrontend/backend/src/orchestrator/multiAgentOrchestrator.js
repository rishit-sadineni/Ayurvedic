import { InputProcessingAgent } from '../agents/inputProcessingAgent.js';
import { PlantIdentificationAgent } from '../agents/plantIdentificationAgent.js';
import { SymptomIdentificationAgent } from '../agents/symptomIdentificationAgent.js';
import { SymptomPlantMappingAgent } from '../agents/symptomPlantMappingAgent.js';
import { DetailAnalysisAgent } from '../agents/detailAnalysisAgent.js';
import { ExplainableAiReasoningAgent } from '../agents/explainableAiReasoningAgent.js';
import { AnalysisHistory } from '../models/AnalysisHistory.js';
import { getDatabaseStatus } from '../config/db.js';

function timedStep(agentName, order, fn) {
  const start = Date.now();
  return fn().then((output) => ({
    output,
    trace: {
      order,
      agent: agentName,
      status: output?.skipped ? 'skipped' : 'completed',
      durationMs: Date.now() - start,
    },
  }));
}

export async function runMultiAgentPipeline({
  analysisType = 'multimodal',
  leafImage = null,
  skinImage = null,
  symptomText = '',
  language = 'auto',
}) {
  const agentTrace = [];

  // 1. Input Processing Agent
  const step1 = await timedStep(InputProcessingAgent.name, 1, () =>
    InputProcessingAgent.execute({ leafImage, skinImage, symptomText, language })
  );
  agentTrace.push(step1.trace);
  const inputSummary = step1.output;

  // 2 & 3. Plant Identification + Symptom Identification run concurrently
  const [step2, step3] = await Promise.all([
    timedStep(PlantIdentificationAgent.name, 2, () =>
      PlantIdentificationAgent.execute({ leafImage })
    ),
    timedStep(SymptomIdentificationAgent.name, 3, () =>
      SymptomIdentificationAgent.execute({
        symptomPayload: inputSummary.symptomPayload,
        skinImage,
      })
    ),
  ]);
  agentTrace.push(step2.trace, step3.trace);
  const plantResult = step2.output;
  const symptomResult = step3.output;

  // 4. Symptom–Plant Mapping Agent (strictly verified KB associations only)
  const step4 = await timedStep(SymptomPlantMappingAgent.name, 4, () =>
    SymptomPlantMappingAgent.execute({ plantResult, symptomResult })
  );
  agentTrace.push(step4.trace);
  const mappingResult = step4.output;

  // 5. Detail Analysis Agent
  const step5 = await timedStep(DetailAnalysisAgent.name, 5, () =>
    DetailAnalysisAgent.execute({
      inputSummary,
      plantResult,
      symptomResult,
      mappingResult,
    })
  );
  agentTrace.push(step5.trace);
  const detailSummary = step5.output;

  // 6. Explainable AI Reasoning Agent
  const step6 = await timedStep(ExplainableAiReasoningAgent.name, 6, () =>
    ExplainableAiReasoningAgent.execute({
      inputSummary,
      plantResult,
      symptomResult,
      mappingResult,
      detailSummary,
    })
  );
  agentTrace.push(step6.trace);
  const explainableReasoning = step6.output;

  const responsePayload = {
    analysisType,
    phase: detailSummary.isMockComposite ? 'phase-2-fallback' : 'phase-2-trained',
    isMock: detailSummary.isMockComposite,
    disclaimer:
      'Educational & Research Prototype Only — AURVEDHA does not provide medical diagnoses, personalized dosages, or proven cures.',
    inputSummary,
    plantIdentification: plantResult,
    symptomIdentification: symptomResult,
    symptomPlantMapping: mappingResult,
    detailAnalysis: detailSummary,
    explainableAi: explainableReasoning,
    agentTrace,
    timestamp: new Date().toISOString(),
  };

  // Persist to MongoDB if connected
  const { connected } = getDatabaseStatus();
  if (connected) {
    try {
      const saved = await AnalysisHistory.create({
        analysisType,
        inputSummary: {
          hasLeafImage: inputSummary.modalities.hasLeafImage,
          hasSkinImage: inputSummary.modalities.hasSkinImage,
          hasSymptomText: inputSummary.modalities.hasSymptomText,
          language: inputSummary.symptomPayload?.detectedLanguage || 'en',
          symptomTextPreview: inputSummary.symptomPayload?.originalText?.slice(0, 140) || '',
        },
        plantPredictions: plantResult.topPredictions || [],
        symptomPredictions: symptomResult.symptomAnalysis?.predictions || [],
        skinPredictions: symptomResult.skinAnalysis?.predictions || [],
        mappedPlants: mappingResult.supportedMappings || [],
        explainableReasoning,
        agentTrace,
        isMock: responsePayload.isMock,
        limitations: explainableReasoning.limitations || [],
      });
      responsePayload.historyId = saved._id;
    } catch (dbErr) {
      console.warn('[AnalysisHistory] Failed to save analysis record:', dbErr.message);
    }
  }

  return responsePayload;
}

export function getAgentRosterMetadata() {
  return [
    {
      id: 1,
      name: InputProcessingAgent.name,
      status: InputProcessingAgent.status,
      role: 'Validates text (English/Telugu) and leaf/skin images; normalizes payloads.',
      inputs: ['Leaf image', 'Skin image', 'Symptom text'],
      outputs: ['Validated multimodal payload', 'Detected language'],
    },
    {
      id: 2,
      name: PlantIdentificationAgent.name,
      status: PlantIdentificationAgent.status,
      role: 'Classifies medicinal leaf photos via FastAPI CNN and returns Top-3 predictions.',
      inputs: ['Preprocessed leaf image'],
      outputs: ['Top-3 plant predictions', 'Grad-CAM attention overlay'],
    },
    {
      id: 3,
      name: SymptomIdentificationAgent.name,
      status: SymptomIdentificationAgent.status,
      role: 'Analyzes EN/TE symptom text and visible skin images via separate ML models.',
      inputs: ['Normalized symptom text', 'Preprocessed skin image'],
      outputs: ['Condition categories', 'Urgency & red-flag indicators', 'Skin Grad-CAM'],
    },
    {
      id: 4,
      name: SymptomPlantMappingAgent.name,
      status: SymptomPlantMappingAgent.status,
      role: 'Queries verified Ayurvedic Knowledge Base for source-checked, safety-passed plant associations.',
      inputs: ['Condition IDs', 'Plant IDs'],
      outputs: ['Verified associations only', 'Precautions & bibliographic references'],
    },
    {
      id: 5,
      name: DetailAnalysisAgent.name,
      status: DetailAnalysisAgent.status,
      role: 'Extracts and fuses structured features across plant, skin, and symptom model outputs.',
      inputs: ['Model predictions', 'Knowledge base records'],
      outputs: ['Unified summary', 'Urgent-care flags'],
    },
    {
      id: 6,
      name: ExplainableAiReasoningAgent.name,
      status: ExplainableAiReasoningAgent.status,
      role: 'Generates transparent explanations grounded in model metadata, Grad-CAM, and source citations.',
      inputs: ['All upstream agent outputs'],
      outputs: ['Rationale trace', 'Limitations', 'Medical safety precautions'],
    },
  ];
}
