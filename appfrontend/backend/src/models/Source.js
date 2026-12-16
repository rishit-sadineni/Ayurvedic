import mongoose from 'mongoose';

const sourceSchema = new mongoose.Schema(
  {
    sourceId: { type: String, required: true, unique: true },
    sourceTitle: { type: String, required: true },
    authorOrOrganization: { type: String, default: '' },
    sourceType: { type: String, default: '' },
    publicationYear: { type: Number, default: null },
    editionOrVolume: { type: String, default: '' },
    pageOrSection: { type: String, default: '' },
    publisherOrJournal: { type: String, default: '' },
    urlOrDoi: { type: String, default: '' },
    authenticationOrQualityNotes: { type: String, default: '' },
    licenseOrAccessNotes: { type: String, default: '' },
    verificationStatus: {
      type: String,
      enum: ['Unreviewed', 'Source-checked', 'Clinically-reviewed', 'Rejected'],
      default: 'Unreviewed',
    },
  },
  { timestamps: true }
);

export const Source = mongoose.model('Source', sourceSchema);
