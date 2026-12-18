import { callSkinClassifier, callSymptomClassifier } from '../services/mlClient.js';

export const SymptomIdentificationAgent = {
  name: 'Symptom Identification Agent',
  order: 3,
  status: 'active-phase2',

  async execute({ symptomPayload = null, skinImage = null }) {
    const result = {
      agent: this.name,
      symptomAnalysis: null,
      skinAnalysis: null,
    };

    if (symptomPayload) {
      try {
        const mlSymptom = await callSymptomClassifier(
          symptomPayload.originalText,
          symptomPayload.detectedLanguage
        );
        const predictions = (mlSymptom.predictions || []).map((p) => ({
          rank: p.rank,
          condition_id: p.id,
          condition_label: p.metadata?.condition_label || p.display_name,
          clinical_category: p.metadata?.clinical_category || '',
          default_urgency_level: p.metadata?.default_urgency_level ?? 4,
          confidence: p.confidence,
          is_mock: Boolean(p.is_mock),
        }));

        result.symptomAnalysis = {
          mlServiceReachable: true,
          isMock: Boolean(mlSymptom.is_mock),
          modelName: mlSymptom.model_name,
          modelStatus: mlSymptom.model_status,
          evaluationSummary: mlSymptom.evaluation_summary || null,
          detectedLanguage: mlSymptom.explanation?.detected_language || symptomPayload.detectedLanguage,
          extractedTokens: mlSymptom.explanation?.tokens || [],
          redFlagWarning: Boolean(mlSymptom.explanation?.red_flag_warning),
          predictions,
          safetyNotice: mlSymptom.safety_notice,
          limitations: mlSymptom.limitations || [],
        };
      } catch (error) {
        result.symptomAnalysis = {
          mlServiceReachable: false,
          mlFallbackReason: error.message,
          isMock: true,
          modelName: 'Node Offline Fallback Mock (FastAPI unreachable)',
          modelStatus: 'mock_offline_fallback',
          detectedLanguage: symptomPayload.detectedLanguage,
          extractedTokens: symptomPayload.normalizedText.split(/\s+/).slice(0, 10),
          redFlagWarning: false,
          predictions: [
            {
              rank: 1,
              condition_id: 'C09',
              condition_label: 'Allergy',
              clinical_category: 'Clinical Category (General Medicine / Dermatology)',
              confidence: 0.35,
              default_urgency_level: 4,
              is_mock: true,
            },
          ],
          limitations: [
            'FastAPI ML service was unreachable; using Node offline fallback mock.',
          ],
        };
      }
    }

    if (skinImage) {
      try {
        const mlSkin = await callSkinClassifier(skinImage);
        const predictions = (mlSkin.predictions || []).map((p) => ({
          rank: p.rank,
          condition_id: p.id,
          condition_name: p.metadata?.condition_name || p.display_name,
          class_label: p.label,
          confidence: p.confidence,
          is_mock: Boolean(p.is_mock),
        }));

        result.skinAnalysis = {
          mlServiceReachable: true,
          isMock: Boolean(mlSkin.is_mock),
          modelName: mlSkin.model_name,
          modelStatus: mlSkin.model_status,
          evaluationSummary: mlSkin.evaluation_summary || null,
          predictions,
          imageInspection: mlSkin.input_metadata || null,
          gradcam: mlSkin.explanation?.gradcam || null,
          clinicalSafetyNotice: mlSkin.safety_notice,
          limitations: mlSkin.limitations || [],
        };
      } catch (error) {
        result.skinAnalysis = {
          mlServiceReachable: false,
          mlFallbackReason: error.message,
          isMock: true,
          modelName: 'Node Offline Fallback Mock (FastAPI unreachable)',
          modelStatus: 'mock_offline_fallback',
          predictions: [
            {
              rank: 1,
              condition_id: 'P02',
              condition_name: 'Eczema',
              class_label: 'eczema',
              confidence: 0.45,
              is_mock: true,
            },
          ],
          imageInspection: {
            filename: skinImage.originalname,
            content_type: skinImage.mimetype,
          },
          gradcam: {
            available: false,
            is_mock: true,
            summary: 'Start Python FastAPI ML service (port 8000) to generate real Grad-CAM overlays.',
            attention_regions: [],
          },
          clinicalSafetyNotice:
            'Skin image analysis is not a medical diagnosis. Consult a qualified dermatologist.',
          limitations: [
            'FastAPI ML service was unreachable; using Node offline fallback mock.',
          ],
        };
      }
    }

    return result;
  },
};
