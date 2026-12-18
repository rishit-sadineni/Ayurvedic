import fs from 'fs';
import path from 'path';
import { fileURLToPath } from 'url';
import { getDatabaseStatus } from '../config/db.js';
import { Plant } from '../models/Plant.js';
import { Condition } from '../models/Condition.js';
import { PlantMapping } from '../models/PlantMapping.js';
import { Source } from '../models/Source.js';
import { SafetyReview } from '../models/SafetyReview.js';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const dataDir = path.resolve(__dirname, '../data');

function loadJson(fileName) {
  const fullPath = path.join(dataDir, fileName);
  if (!fs.existsSync(fullPath)) return [];
  return JSON.parse(fs.readFileSync(fullPath, 'utf-8'));
}

const referencePlantsRaw = loadJson('plantClassesCatalog.json');
const referenceSymptomConditionsRaw = loadJson('symptomConditionsCatalog.json');
const referenceSkinConditionsRaw = loadJson('skinConditionClasses.json');
const referenceSourcesRaw = loadJson('referenceSourcesCatalog.json');

function mapCatalogPlant(row) {
  return {
    plantId: row.Plant_ID,
    classLabel: row.Class_Label,
    commonName: row.Common_Name,
    scientificName: row.Scientific_Name,
    ayurvedicName: '',
    teluguName: '',
    sanskritName: '',
    botanicalFamily: row.Botanical_Family,
    plantPartsUsed: [row.Plant_Part || 'Leaf'],
    leafTraits: {
      shape: row.Leaf_Shape || '',
      margin: row.Leaf_Margin || '',
      color: row.Leaf_Color || '',
      texture: row.Leaf_Texture || '',
    },
    associatedSymptoms: [],
    traditionalUses: '',
    preparationMethods: '',
    administrationRoute: '',
    contraindications: '',
    sideEffects: '',
    drugInteractions: '',
    safetyWarnings:
      'Ayurvedic clinical indications and contraindications are awaiting Phase 3 source-checked entry. Do not self-medicate.',
    dosageReportedInReference: '',
    dosageUnitOrContext: '',
    sourceId: 'DIMPSAR_S001',
    sourceTitle: 'DIMPSAR: Indian Medicinal Leaves Image Datasets (AgML Curated Subset)',
    sourceType: 'Botanical Image Dataset',
    sourceUrlOrDoi: '10.17632/748f8jkphb.3',
    verificationStatus: 'Unreviewed',
    evidenceNotes:
      'Botanical identity & leaf morphology sourced from Medicinal_Plant_Leaf_Image_Dataset. Ayurvedic therapeutic records pending Phase 3.',
  };
}

export async function listPlants({ search = '', family = '', verificationStatus = '' } = {}) {
  const { connected } = getDatabaseStatus();
  if (connected) {
    const query = {};
    if (search) {
      const regex = new RegExp(search.trim(), 'i');
      query.$or = [
        { commonName: regex },
        { scientificName: regex },
        { botanicalFamily: regex },
        { plantId: regex },
        { classLabel: regex },
      ];
    }
    if (family) query.botanicalFamily = new RegExp(family.trim(), 'i');
    if (verificationStatus) query.verificationStatus = verificationStatus;

    const docs = await Plant.find(query).sort({ plantId: 1 }).lean();
    if (docs.length > 0) {
      return { source: 'mongodb', plants: docs };
    }
  }

  let items = referencePlantsRaw.map(mapCatalogPlant);
  if (search) {
    const q = search.trim().toLowerCase();
    items = items.filter(
      (p) =>
        p.commonName.toLowerCase().includes(q) ||
        p.scientificName.toLowerCase().includes(q) ||
        p.botanicalFamily.toLowerCase().includes(q) ||
        p.plantId.toLowerCase().includes(q)
    );
  }
  if (family) {
    const f = family.trim().toLowerCase();
    items = items.filter((p) => p.botanicalFamily.toLowerCase().includes(f));
  }
  if (verificationStatus) {
    items = items.filter((p) => p.verificationStatus === verificationStatus);
  }
  return { source: 'reference_catalog', plants: items };
}

export async function getPlantById(id) {
  const { connected } = getDatabaseStatus();
  const normalizedId = id.trim();

  if (connected) {
    const plant = await Plant.findOne({
      $or: [{ plantId: normalizedId.toUpperCase() }, { classLabel: normalizedId.toLowerCase() }],
    }).lean();
    if (plant) {
      const safetyReviews = await SafetyReview.find({ plantId: plant.plantId }).lean();
      const mappings = await PlantMapping.find({
        plantId: plant.plantId,
        safetyReviewStatus: 'Passed',
      }).lean();
      return { source: 'mongodb', plant, safetyReviews, verifiedMappings: mappings };
    }
  }

  const found = referencePlantsRaw.find(
    (p) =>
      p.Plant_ID.toUpperCase() === normalizedId.toUpperCase() ||
      p.Class_Label.toLowerCase() === normalizedId.toLowerCase()
  );
  if (!found) return null;
  return {
    source: 'reference_catalog',
    plant: mapCatalogPlant(found),
    safetyReviews: [],
    verifiedMappings: [],
  };
}

export async function listConditions() {
  const { connected } = getDatabaseStatus();
  if (connected) {
    const docs = await Condition.find().sort({ conditionId: 1 }).lean();
    if (docs.length > 0) return { source: 'mongodb', conditions: docs };
  }

  const symptomConds = referenceSymptomConditionsRaw.map((c) => ({
    conditionId: c.Condition_ID,
    conditionLabel: c.Condition_Label,
    modality: 'symptom_text',
    clinicalCodeOrCategory: c.Clinical_Code_or_Category,
    defaultUrgencyLevel: Number(c.Default_Urgency_Level || 4),
    datasetStats: {
      totalRecords: Number(c.Total_Records || 0),
      englishRecords: Number(c.English_Records || 0),
      teluguRecords: Number(c.Telugu_Records || 0),
    },
  }));
  const skinConds = referenceSkinConditionsRaw.map((c) => ({
    conditionId: c.Condition_ID,
    conditionLabel: c.Condition_Name,
    classLabel: c.Class_Label,
    modality: 'skin_image',
    clinicalCodeOrCategory: 'Dermatology Image Dataset',
    defaultUrgencyLevel: 4,
    description: c.Description,
  }));

  return { source: 'reference_catalog', conditions: [...skinConds, ...symptomConds] };
}

export async function listSources() {
  const { connected } = getDatabaseStatus();
  if (connected) {
    const docs = await Source.find().sort({ sourceId: 1 }).lean();
    if (docs.length > 0) return { source: 'mongodb', sources: docs };
  }
  return {
    source: 'reference_catalog',
    sources: referenceSourcesRaw.map((s) => ({
      sourceId: s.Source_ID || s.source_id,
      sourceTitle: s.Source_Name || s.source_name,
      sourceType: s.Collection_Type || s.collection_type,
      licenseNotes: s.License || s.license,
      urlOrDoi: s.Source_URL || s.source_url,
      authenticationOrQualityNotes: s.Notes || s.notes,
      verificationStatus: 'Source-checked',
    })),
  };
}

export async function findVerifiedMappings({ conditionIds = [], symptomTerms = [] } = {}) {
  const { connected } = getDatabaseStatus();
  if (!connected) {
    return {
      source: 'reference_catalog',
      verifiedOnly: true,
      mappings: [],
      notice:
        'Phase 1 safety policy: Only source-checked & safety-passed Ayurvedic mappings are returned. Connect MongoDB and complete Phase 3 verified citation review to populate plant–symptom mappings.',
    };
  }

  const orFilters = [];
  if (conditionIds.length > 0) {
    orFilters.push({ conditionId: { $in: conditionIds } });
  }
  if (symptomTerms.length > 0) {
    orFilters.push({
      symptomTerm: { $in: symptomTerms.map((t) => new RegExp(t, 'i')) },
    });
  }

  if (orFilters.length === 0) {
    return { source: 'mongodb', verifiedOnly: true, mappings: [] };
  }

  const verifiedMappings = await PlantMapping.find({
    $and: [{ $or: orFilters }, { safetyReviewStatus: 'Passed' }],
  }).lean();

  return {
    source: 'mongodb',
    verifiedOnly: true,
    mappings: verifiedMappings,
    notice:
      verifiedMappings.length === 0
        ? 'No safety-reviewed Ayurvedic plant mappings matched in the verified knowledge base yet (Phase 3 pending).'
        : 'Showing only safety-reviewed, source-backed associations.',
  };
}
