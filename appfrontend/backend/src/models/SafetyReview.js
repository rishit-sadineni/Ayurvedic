import mongoose from 'mongoose';

const safetyReviewSchema = new mongoose.Schema(
  {
    safetyId: { type: String, required: true, unique: true },
    plantId: { type: String, required: true, index: true },
    riskCategory: { type: String, default: 'General Precaution' },
    riskDetail: { type: String, required: true },
    affectedPopulation: { type: String, default: '' },
    interactionOrContraindication: { type: String, default: '' },
    requiredAction: { type: String, default: '' },
    sourceId: { type: String, required: true },
    sourceReferenceDetails: { type: String, required: true },
    reviewer: { type: String, default: '' },
    reviewDate: { type: Date, default: null },
  },
  { timestamps: true }
);

export const SafetyReview = mongoose.model('SafetyReview', safetyReviewSchema);
