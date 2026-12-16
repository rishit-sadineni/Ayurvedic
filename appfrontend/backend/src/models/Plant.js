import mongoose from 'mongoose';

const plantSchema = new mongoose.Schema(
  {
    plantId: { type: String, required: true, unique: true, index: true },
    classLabel: { type: String, required: true, unique: true },
    commonName: { type: String, required: true, trim: true },
    scientificName: { type: String, required: true, trim: true, index: true },
    ayurvedicName: { type: String, default: '' },
    teluguName: { type: String, default: '' },
    sanskritName: { type: String, default: '' },
    botanicalFamily: { type: String, default: '' },
    plantPartsUsed: { type: [String], default: ['Leaf'] },
    leafTraits: {
      shape: { type: String, default: '' },
      margin: { type: String, default: '' },
      color: { type: String, default: '' },
      texture: { type: String, default: '' },
    },
    associatedSymptoms: { type: [String], default: [] },
    traditionalUses: { type: String, default: '' },
    preparationMethods: { type: String, default: '' },
    administrationRoute: { type: String, default: '' },
    contraindications: { type: String, default: '' },
    sideEffects: { type: String, default: '' },
    drugInteractions: { type: String, default: '' },
    safetyWarnings: { type: String, default: '' },
    dosageReportedInReference: { type: String, default: '' },
    dosageUnitOrContext: { type: String, default: '' },
    sourceId: { type: String, required: true },
    sourceTitle: { type: String, default: '' },
    sourceType: { type: String, default: '' },
    sourceReferenceDetails: { type: String, default: '' },
    sourceUrlOrDoi: { type: String, default: '' },
    evidenceNotes: { type: String, default: '' },
    verificationStatus: {
      type: String,
      enum: ['Unreviewed', 'Source-checked', 'Clinically-reviewed', 'Rejected'],
      default: 'Unreviewed',
    },
    reviewer: { type: String, default: '' },
    lastReviewed: { type: Date, default: null },
  },
  { timestamps: true }
);

export const Plant = mongoose.model('Plant', plantSchema);
