import {
  getPlantById,
  listConditions,
  listPlants,
  listSources,
} from '../services/knowledgeBaseService.js';

export async function getPlants(req, res, next) {
  try {
    const { search = '', family = '', verificationStatus = '' } = req.query;
    const data = await listPlants({ search, family, verificationStatus });
    res.json({
      count: data.plants.length,
      source: data.source,
      plants: data.plants,
    });
  } catch (error) {
    next(error);
  }
}

export async function getPlantDetail(req, res, next) {
  try {
    const detail = await getPlantById(req.params.id);
    if (!detail) {
      return res.status(404).json({ error: `Plant "${req.params.id}" not found.` });
    }
    res.json(detail);
  } catch (error) {
    next(error);
  }
}

export async function getConditions(_req, res, next) {
  try {
    const data = await listConditions();
    res.json({
      count: data.conditions.length,
      source: data.source,
      conditions: data.conditions,
    });
  } catch (error) {
    next(error);
  }
}

export async function getSources(_req, res, next) {
  try {
    const data = await listSources();
    res.json({
      count: data.sources.length,
      source: data.source,
      sources: data.sources,
    });
  } catch (error) {
    next(error);
  }
}
