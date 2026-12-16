import { getDatabaseStatus } from '../config/db.js';
import { checkMlServiceHealth } from '../services/mlClient.js';
import { getAgentRosterMetadata } from '../orchestrator/multiAgentOrchestrator.js';
import { AnalysisHistory } from '../models/AnalysisHistory.js';

export async function getHealth(_req, res) {
  const db = getDatabaseStatus();
  const ml = await checkMlServiceHealth();

  res.json({
    status: 'ok',
    service: 'aurvedha-backend',
    phase: 'phase-1',
    timestamp: new Date().toISOString(),
    database: db,
    mlService: ml,
    endpoints: [
      'POST /api/analyze/plant',
      'POST /api/analyze/symptoms',
      'POST /api/analyze/skin',
      'POST /api/analyze/multimodal',
      'POST /api/recommendations',
      'GET /api/plants',
      'GET /api/plants/:id',
      'GET /api/health',
    ],
  });
}

export function getAgents(_req, res) {
  res.json({
    orchestrator: 'AURVEDHA Central Multi-Agent Orchestrator',
    phase: 'phase-1',
    agents: getAgentRosterMetadata(),
  });
}

export async function getHistory(_req, res, next) {
  try {
    const { connected } = getDatabaseStatus();
    if (!connected) {
      return res.json({
        source: 'none',
        message: 'Connect MongoDB to persist and browse analysis history.',
        records: [],
      });
    }
    const records = await AnalysisHistory.find().sort({ createdAt: -1 }).limit(20).lean();
    res.json({ source: 'mongodb', count: records.length, records });
  } catch (error) {
    next(error);
  }
}
