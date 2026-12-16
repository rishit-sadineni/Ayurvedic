import { isAllowedImageUpload } from '../middleware/uploadMiddleware.js';

const TELUGU_REGEX = /[\u0C00-\u0C7F]/;

export const InputProcessingAgent = {
  name: 'Input Processing Agent',
  order: 1,
  status: 'active-phase1',

  async execute({ leafImage = null, skinImage = null, symptomText = '', language = 'auto' } = {}) {
    const errors = [];

    const validateFile = (file, label) => {
      if (!file) return null;
      if (!isAllowedImageUpload(file)) {
        errors.push(`${label} must be a valid image (JPEG, PNG, WebP, HEIC/HEIF, AVIF, BMP, GIF, or TIFF).`);
      }
      if (!file.buffer || file.size === 0) {
        errors.push(`${label} cannot be empty.`);
      }
      return {
        originalname: file.originalname,
        mimetype: file.mimetype,
        sizeBytes: file.size,
      };
    };

    const leafMeta = validateFile(leafImage, 'Leaf image');
    const skinMeta = validateFile(skinImage, 'Skin condition image');

    const cleanedText = typeof symptomText === 'string' ? symptomText.trim() : '';
    if (cleanedText.length > 3000) {
      errors.push('Symptom description must be 3,000 characters or fewer.');
    }

    if (!leafImage && !skinImage && !cleanedText) {
      errors.push('At least one input (leaf image, symptom text, or skin image) is required.');
    }

    if (errors.length > 0) {
      const err = new Error(errors.join(' '));
      err.statusCode = 400;
      throw err;
    }

    const detectedLanguage =
      language === 'en' || language === 'te'
        ? language
        : TELUGU_REGEX.test(cleanedText)
          ? 'te'
          : 'en';

    return {
      agent: this.name,
      validated: true,
      modalities: {
        hasLeafImage: Boolean(leafImage),
        hasSkinImage: Boolean(skinImage),
        hasSymptomText: Boolean(cleanedText),
      },
      leafMeta,
      skinMeta,
      symptomPayload: cleanedText
        ? {
            originalText: cleanedText,
            normalizedText: cleanedText.toLowerCase().replace(/\s+/g, ' '),
            detectedLanguage,
          }
        : null,
    };
  },
};
