import mongoose from 'mongoose';

const symptomSchema = new mongoose.Schema(
  {
    symptomTerm: { type: String, required: true, index: true },
    language: { type: String, enum: ['en', 'te'], required: true, default: 'en' },
    conditionId: { type: String, required: true, index: true },
    conditionLabel: { type: String, required: true },
    recordCount: { type: Number, default: 0 },
  },
  { timestamps: true }
);

symptomSchema.index({ symptomTerm: 1, language: 1, conditionId: 1 }, { unique: true });

export const Symptom = mongoose.model('Symptom', symptomSchema);
