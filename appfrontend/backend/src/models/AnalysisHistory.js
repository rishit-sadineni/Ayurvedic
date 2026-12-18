import mongoose from 'mongoose';

const analysisHistorySchema = new mongoose.Schema(
  {
    analysisType: {
      type: String,
      enum: ['plant', 'symptoms', 'skin', 'multimodal', 'recommendation'],
      required: true,
    },
    inputSummary: {
      hasLeafImage: { type: Boolean, default: false },
      hasSkinImage: { type: Boolean, default: false },
      hasSymptomText: { type: Boolean, default: false },
      language: { type: String, default: 'en' },
      symptomTextPreview: { type: String, default: '' },
    },
    plantPredictions: { type: Array, default: [] },
    symptomPredictions: { type: Array, default: [] },
    skinPredictions: { type: Array, default: [] },
    mappedPlants: { type: Array, default: [] },
    explainableReasoning: { type: Object, default: {} },
    agentTrace: { type: Array, default: [] },
    isMock: { type: Boolean, default: true },
    limitations: { type: [String], default: [] },
  },
  { timestamps: true }
);

export const AnalysisHistory = mongoose.model('AnalysisHistory', analysisHistorySchema);
