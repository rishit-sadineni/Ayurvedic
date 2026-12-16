import mongoose from 'mongoose';

const conditionSchema = new mongoose.Schema(
  {
    conditionId: { type: String, required: true, unique: true, index: true },
    conditionLabel: { type: String, required: true, trim: true },
    classLabel: { type: String, default: '' },
    modality: {
      type: String,
      enum: ['symptom_text', 'skin_image', 'both'],
      default: 'symptom_text',
    },
    clinicalCodeOrCategory: { type: String, default: '' },
    defaultUrgencyLevel: { type: Number, min: 1, max: 5, default: 4 },
    description: { type: String, default: '' },
    datasetStats: {
      totalRecords: { type: Number, default: 0 },
      englishRecords: { type: Number, default: 0 },
      teluguRecords: { type: Number, default: 0 },
      trainRecords: { type: Number, default: 0 },
      validationRecords: { type: Number, default: 0 },
      testRecords: { type: Number, default: 0 },
    },
  },
  { timestamps: true }
);

export const Condition = mongoose.model('Condition', conditionSchema);
