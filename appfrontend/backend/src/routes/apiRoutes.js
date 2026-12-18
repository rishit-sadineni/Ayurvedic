import express from 'express';
import { upload } from '../middleware/uploadMiddleware.js';
import {
  analyzeMultimodal,
  analyzePlant,
  analyzeSkin,
  analyzeSymptoms,
  getRecommendations,
} from '../controllers/analysisController.js';
import {
  getConditions,
  getPlantDetail,
  getPlants,
  getSources,
} from '../controllers/knowledgeController.js';
import { getAgents, getHealth, getHistory } from '../controllers/systemController.js';

const router = express.Router();

// System & Architecture
router.get('/health', getHealth);
router.get('/agents', getAgents);
router.get('/history', getHistory);

// Knowledge Base
router.get('/plants', getPlants);
router.get('/plants/:id', getPlantDetail);
router.get('/conditions', getConditions);
router.get('/sources', getSources);

// Multi-Agent Analysis Endpoints
router.post('/analyze/plant', upload.single('leafImage'), analyzePlant);
router.post('/analyze/symptoms', analyzeSymptoms);
router.post('/analyze/skin', upload.single('skinImage'), analyzeSkin);
router.post(
  '/analyze/multimodal',
  upload.fields([
    { name: 'leafImage', maxCount: 1 },
    { name: 'skinImage', maxCount: 1 },
  ]),
  analyzeMultimodal
);
router.post('/recommendations', getRecommendations);

export default router;
