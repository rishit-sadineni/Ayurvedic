import mongoose from 'mongoose';

const plantMappingSchema = new mongoose.Schema(
  {
    mappingId: { type: String, required: true, unique: true },
    symptomTerm: { type: String, required: true, index: true },
    language: { type: String, enum: ['en', 'te', 'both'], default: 'en' },
    conditionId: { type: String, index: true },
    plantId: { type: String, required: true, index: true },
    relationshipType: {
      type: String,
      enum: ['Traditional-use association', 'Research-reported association'],
      required: true,
    },
    traditionalRationale: { type: String, default: '' },
    evidenceLevel: { type: String, default: 'Unverified' },
    sourceId: { type: String, required: true },
    sourceReferenceDetails: { type: String, required: true },
    safetyReviewStatus: {
      type: String,
      enum: ['Pending', 'Passed', 'Restricted', 'Rejected'],
      default: 'Pending',
    },
    reviewerNotes: { type: String, default: '' },
  },
  { timestamps: true }
);

export const PlantMapping = mongoose.model('PlantMapping', plantMappingSchema);
