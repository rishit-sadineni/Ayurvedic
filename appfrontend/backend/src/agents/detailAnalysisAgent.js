export const DetailAnalysisAgent = {
  name: 'Detail Analysis Agent',
  order: 5,
  status: 'active-phase1',

  async execute({ inputSummary, plantResult, symptomResult, mappingResult }) {
    const topPlant = plantResult && !plantResult.skipped ? plantResult.topPredictions?.[0] || null : null;
    const topSymptom = symptomResult?.symptomAnalysis?.predictions?.[0] || null;
    const topSkin = symptomResult?.skinAnalysis?.predictions?.[0] || null;

    const redFlagTriggered = Boolean(symptomResult?.symptomAnalysis?.redFlagWarning);
    const activeModalities = Object.entries(inputSummary.modalities)
      .filter(([, active]) => active)
      .map(([key]) => key);

    const botanicalSummary = topPlant
      ? {
          plantId: topPlant.plant_id,
          commonName: topPlant.common_name,
          scientificName: topPlant.scientific_name,
          confidence: topPlant.confidence,
          leafTraits: mappingResult?.identifiedPlantDetails?.[0]?.plant?.leafTraits || null,
        }
      : null;

    const conditionSummary = {
      fromText: topSymptom
        ? {
            conditionId: topSymptom.condition_id,
            label: topSymptom.condition_label,
            confidence: topSymptom.confidence,
            urgencyLevel: topSymptom.default_urgency_level,
          }
        : null,
      fromSkinImage: topSkin
        ? {
            conditionId: topSkin.condition_id,
            label: topSkin.condition_name,
            confidence: topSkin.confidence,
          }
        : null,
    };

    return {
      agent: this.name,
      activeModalities,
      redFlagTriggered,
      urgentCareNotice: redFlagTriggered
        ? 'Potential urgent symptom keywords detected. Seek immediate licensed medical attention rather than relying on herbal or AI tools.'
        : null,
      botanicalSummary,
      conditionSummary,
      verifiedAssociationsCount: mappingResult?.supportedMappings?.length || 0,
      isMockComposite: Boolean(
        (plantResult && !plantResult.skipped && plantResult.isMock) ||
          symptomResult?.symptomAnalysis?.isMock ||
          symptomResult?.skinAnalysis?.isMock
      ),
    };
  },
};
