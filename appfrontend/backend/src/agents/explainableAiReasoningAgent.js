export const ExplainableAiReasoningAgent = {
  name: 'Explainable AI Reasoning Agent',
  order: 6,
  status: 'active-phase1',

  async execute({ inputSummary, plantResult, symptomResult, mappingResult, detailSummary }) {
    const rationaleSteps = [];
    const limitations = new Set([
      'AURVEDHA provides educational botanical and Ayurvedic reference analysis only; it does not diagnose disease or prescribe treatments.',
    ]);
    const evidenceSources = [];

    if (plantResult && !plantResult.skipped) {
      const top = plantResult.topPredictions?.[0];
      rationaleSteps.push({
        modality: 'Plant Leaf Vision',
        explanation: top
          ? `Plant Identification Agent ranked ${top.common_name} (${top.scientific_name}) #1 with ${(top.confidence * 100).toFixed(0)}% confidence (${plantResult.isMock ? 'Phase 1 mock prediction' : 'ML model'}).`
          : 'Plant leaf image processed.',
        visualEvidence: plantResult.gradcam?.summary || 'Grad-CAM attention pending Phase 2 weights.',
      });
      (plantResult.limitations || []).forEach((l) => limitations.add(l));
      evidenceSources.push({
        type: 'Botanical Dataset',
        title: 'DIMPSAR: Indian Medicinal Leaves Image Datasets (40 species)',
        status: plantResult.isMock ? 'Mock Model Interface (Phase 1)' : 'Model Inference',
      });
    }

    if (symptomResult?.symptomAnalysis) {
      const s = symptomResult.symptomAnalysis;
      const top = s.predictions?.[0];
      rationaleSteps.push({
        modality: `Symptom Text (${s.detectedLanguage.toUpperCase()})`,
        explanation: top
          ? `Symptom Identification Agent detected language "${s.detectedLanguage}" and matched category "${top.condition_label}" (${top.condition_id}) from ${s.extractedTokens.length} normalized tokens.`
          : 'Symptom text processed.',
        tokensUsed: s.extractedTokens,
      });
      (s.limitations || []).forEach((l) => limitations.add(l));
      evidenceSources.push({
        type: 'Symptom Dataset',
        title: 'Symptom_Text_Dataset (6,604 EN/TE records across 74 conditions)',
        status: s.isMock ? 'Mock Keyword Interface (Phase 1)' : 'NLP Inference',
      });
    }

    if (symptomResult?.skinAnalysis) {
      const sk = symptomResult.skinAnalysis;
      const top = sk.predictions?.[0];
      rationaleSteps.push({
        modality: 'Skin Image Vision',
        explanation: top
          ? `Skin classifier ranked "${top.condition_name}" (${top.condition_id}) with ${(top.confidence * 100).toFixed(0)}% confidence (${sk.isMock ? 'Phase 1 mock prediction' : 'ML model'}).`
          : 'Skin image processed.',
        visualEvidence: sk.gradcam?.summary || 'Grad-CAM attention pending Phase 2 weights.',
      });
      (sk.limitations || []).forEach((l) => limitations.add(l));
      evidenceSources.push({
        type: 'Skin Image Dataset',
        title: 'Skin_Condition_Image_Dataset (5,240 images across 6 categories)',
        status: sk.isMock ? 'Mock Model Interface (Phase 1)' : 'CNN Inference',
      });
    }

    rationaleSteps.push({
      modality: 'Knowledge Base Verification',
      explanation: `Symptom–Plant Mapping Agent returned ${mappingResult?.supportedMappings?.length || 0} safety-passed verified associations. ${mappingResult?.notice || ''}`,
    });

    const precautions = [
      'Do not use AI predictions as a substitute for clinical examination by a licensed physician or qualified Ayurvedic practitioner.',
      'Consult a healthcare professional before using any medicinal plant, especially during pregnancy, lactation, pediatric care, or alongside prescription medications.',
      detailSummary?.urgentCareNotice || 'Seek prompt medical care if symptoms worsen, spread rapidly, or involve breathing difficulty or severe pain.',
    ];

    return {
      agent: this.name,
      isMock: detailSummary?.isMockComposite ?? true,
      rationaleSteps,
      evidenceSources,
      limitations: Array.from(limitations),
      precautions,
      inputSummary: inputSummary.modalities,
    };
  },
};
