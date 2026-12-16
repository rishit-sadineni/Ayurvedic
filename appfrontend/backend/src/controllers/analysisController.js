import { runMultiAgentPipeline } from '../orchestrator/multiAgentOrchestrator.js';
import { SymptomPlantMappingAgent } from '../agents/symptomPlantMappingAgent.js';

export async function analyzePlant(req, res, next) {
  try {
    const leafImage = req.file || req.files?.leafImage?.[0] || null;
    const result = await runMultiAgentPipeline({
      analysisType: 'plant',
      leafImage,
    });
    res.json(result);
  } catch (error) {
    next(error);
  }
}

export async function analyzeSymptoms(req, res, next) {
  try {
    const { symptomText = '', text = '', language = 'auto' } = req.body || {};
    const finalSymptomText = symptomText || text;
    const result = await runMultiAgentPipeline({
      analysisType: 'symptoms',
      symptomText: finalSymptomText,
      language,
    });
    res.json(result);
  } catch (error) {
    next(error);
  }
}

export async function analyzeSkin(req, res, next) {
  try {
    const skinImage = req.file || req.files?.skinImage?.[0] || null;
    const result = await runMultiAgentPipeline({
      analysisType: 'skin',
      skinImage,
    });
    res.json(result);
  } catch (error) {
    next(error);
  }
}

export async function analyzeMultimodal(req, res, next) {
  try {
    const leafImage = req.files?.leafImage?.[0] || null;
    const skinImage = req.files?.skinImage?.[0] || null;
    const { symptomText = '', text = '', language = 'auto' } = req.body || {};
    const result = await runMultiAgentPipeline({
      analysisType: 'multimodal',
      leafImage,
      skinImage,
      symptomText: symptomText || text,
      language,
    });
    res.json(result);
  } catch (error) {
    next(error);
  }
}

export async function getRecommendations(req, res, next) {
  try {
    const { conditionIds = [], symptomTerms = [], symptomText = '', language = 'auto' } = req.body || {};

    if (symptomText && conditionIds.length === 0 && symptomTerms.length === 0) {
      const pipelineResult = await runMultiAgentPipeline({
        analysisType: 'recommendation',
        symptomText,
        language,
      });
      return res.json(pipelineResult);
    }

    const fakeSymptomResult = {
      symptomAnalysis: {
        predictions: conditionIds.map((cid, idx) => ({
          condition_id: cid,
          condition_label: symptomTerms[idx] || cid,
        })),
      },
    };

    const mappingResult = await SymptomPlantMappingAgent.execute({
      plantResult: null,
      symptomResult: fakeSymptomResult,
    });

    res.json({
      analysisType: 'recommendation',
      phase: 'phase-1',
      verifiedOnlyPolicy: true,
      symptomPlantMapping: mappingResult,
      disclaimer:
        'Educational reference only. Only safety-reviewed, source-backed Ayurvedic associations are displayed.',
    });
  } catch (error) {
    next(error);
  }
}
