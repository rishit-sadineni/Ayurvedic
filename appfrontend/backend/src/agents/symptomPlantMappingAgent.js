import { findVerifiedMappings, getPlantById } from '../services/knowledgeBaseService.js';

export const SymptomPlantMappingAgent = {
  name: 'Symptom–Plant Mapping Agent',
  order: 4,
  status: 'knowledge-base-gated-phase1',

  async execute({ plantResult = null, symptomResult = null }) {
    const conditionIds = [];
    const symptomTerms = [];

    if (symptomResult?.symptomAnalysis?.predictions) {
      for (const pred of symptomResult.symptomAnalysis.predictions) {
        if (pred.condition_id) conditionIds.push(pred.condition_id);
        if (pred.condition_label) symptomTerms.push(pred.condition_label);
      }
    }

    if (symptomResult?.skinAnalysis?.predictions) {
      for (const pred of symptomResult.skinAnalysis.predictions) {
        if (pred.condition_id) conditionIds.push(pred.condition_id);
        if (pred.condition_name) symptomTerms.push(pred.condition_name);
      }
    }

    const mappingLookup = await findVerifiedMappings({ conditionIds, symptomTerms });

    const identifiedPlantDetails = [];
    if (plantResult && !plantResult.skipped && Array.isArray(plantResult.topPredictions)) {
      for (const pred of plantResult.topPredictions) {
        const record = await getPlantById(pred.plant_id || pred.class_label);
        if (record?.plant) {
          identifiedPlantDetails.push({
            predictionRank: pred.rank,
            confidence: pred.confidence,
            isMockPrediction: Boolean(pred.is_mock),
            plant: record.plant,
            safetyReviews: record.safetyReviews || [],
            verifiedMappings: record.verifiedMappings || [],
          });
        }
      }
    }

    return {
      agent: this.name,
      verifiedOnlyPolicy: true,
      knowledgeBaseSource: mappingLookup.source,
      supportedMappings: mappingLookup.mappings,
      identifiedPlantDetails,
      notice: mappingLookup.notice,
      safetyDisclaimer:
        'AURVEDHA never invents unverified medicinal uses, personalized dosages, or curative claims. Only source-checked and safety-reviewed associations are surfaced.',
    };
  },
};
