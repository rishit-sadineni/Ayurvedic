import { callPlantClassifier } from '../services/mlClient.js';
import { listPlants } from '../services/knowledgeBaseService.js';

export const PlantIdentificationAgent = {
  name: 'Plant Identification Agent',
  order: 2,
  status: 'active-phase2',

  async execute({ leafImage }) {
    if (!leafImage) {
      return { agent: this.name, skipped: true, reason: 'No leaf image supplied.' };
    }

    try {
      const mlResult = await callPlantClassifier(leafImage);
      const topPredictions = (mlResult.predictions || []).map((p) => ({
        rank: p.rank,
        plant_id: p.id,
        class_label: p.label,
        common_name: p.metadata?.common_name || p.display_name,
        scientific_name: p.metadata?.scientific_name || '',
        botanical_family: p.metadata?.botanical_family || '',
        confidence: p.confidence,
        is_mock: Boolean(p.is_mock),
      }));

      return {
        agent: this.name,
        mlServiceReachable: true,
        isMock: Boolean(mlResult.is_mock),
        modelName: mlResult.model_name,
        modelStatus: mlResult.model_status,
        evaluationSummary: mlResult.evaluation_summary || null,
        topPredictions,
        imageInspection: mlResult.input_metadata || null,
        gradcam: mlResult.explanation?.gradcam || null,
        safetyNotice: mlResult.safety_notice,
        limitations: mlResult.limitations || [],
      };
    } catch (error) {
      const { plants } = await listPlants();
      const picks = plants.slice(0, 3);
      return {
        agent: this.name,
        mlServiceReachable: false,
        mlFallbackReason: error.message,
        isMock: true,
        modelName: 'Node Offline Fallback Mock (FastAPI unreachable)',
        modelStatus: 'mock_offline_fallback',
        evaluationSummary: null,
        topPredictions: picks.map((p, idx) => ({
          rank: idx + 1,
          plant_id: p.plantId,
          class_label: p.classLabel,
          common_name: p.commonName,
          scientific_name: p.scientificName,
          confidence: [0.55, 0.25, 0.12][idx] || 0.1,
          is_mock: true,
        })),
        imageInspection: {
          filename: leafImage.originalname,
          content_type: leafImage.mimetype,
        },
        gradcam: {
          available: false,
          is_mock: true,
          summary: 'Start Python FastAPI ML service (port 8000) to generate real Grad-CAM overlays.',
          attention_regions: [],
        },
        limitations: [
          'FastAPI ML service was unreachable; Node returned a clearly labelled offline fallback.',
        ],
      };
    }
  },
};
