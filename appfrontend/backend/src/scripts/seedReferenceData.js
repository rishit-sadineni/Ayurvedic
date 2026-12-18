import dotenv from 'dotenv';
dotenv.config();

import fs from 'fs';
import path from 'path';
import { fileURLToPath } from 'url';
import mongoose from 'mongoose';
import { Plant } from '../models/Plant.js';
import { Condition } from '../models/Condition.js';
import { Source } from '../models/Source.js';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const dataDir = path.resolve(__dirname, '../data');

function readJson(name) {
  return JSON.parse(fs.readFileSync(path.join(dataDir, name), 'utf-8'));
}

async function seed() {
  const uri = process.env.MONGODB_URI || 'mongodb://127.0.0.1:27017/aurvedha';
  await mongoose.connect(uri);
  console.log('[Seed] Connected to MongoDB:', mongoose.connection.name);

  const plantsRaw = readJson('plantClassesCatalog.json');
  const symptomConds = readJson('symptomConditionsCatalog.json');
  const skinConds = readJson('skinConditionClasses.json');
  const sourcesRaw = readJson('referenceSourcesCatalog.json');

  await Source.bulkWrite(
    sourcesRaw.map((s) => ({
      updateOne: {
        filter: { sourceId: s.Source_ID || s.source_id },
        update: {
          $set: {
            sourceId: s.Source_ID || s.source_id,
            sourceTitle: s.Source_Name || s.source_name,
            sourceType: s.Collection_Type || s.collection_type,
            licenseOrAccessNotes: s.License || s.license,
            urlOrDoi: s.Source_URL || s.source_url,
            authenticationOrQualityNotes: s.Notes || s.notes,
            verificationStatus: 'Source-checked',
          },
        },
        upsert: true,
      },
    }))
  );

  await Plant.bulkWrite(
    plantsRaw.map((p) => ({
      updateOne: {
        filter: { plantId: p.Plant_ID },
        update: {
          $set: {
            plantId: p.Plant_ID,
            classLabel: p.Class_Label,
            commonName: p.Common_Name,
            scientificName: p.Scientific_Name,
            botanicalFamily: p.Botanical_Family,
            plantPartsUsed: [p.Plant_Part || 'Leaf'],
            leafTraits: {
              shape: p.Leaf_Shape || '',
              margin: p.Leaf_Margin || '',
              color: p.Leaf_Color || '',
              texture: p.Leaf_Texture || '',
            },
            sourceId: 'DIMPSAR_S001',
            sourceTitle: 'DIMPSAR: Indian Medicinal Leaves Image Datasets (AgML Curated Subset)',
            sourceType: 'Botanical Image Dataset',
            sourceUrlOrDoi: '10.17632/748f8jkphb.3',
            verificationStatus: 'Unreviewed',
            safetyWarnings:
              'Botanical taxonomy seeded from dataset; Ayurvedic therapeutic & safety fields pending Phase 3 citation review.',
          },
        },
        upsert: true,
      },
    }))
  );

  const conditionOps = [
    ...symptomConds.map((c) => ({
      updateOne: {
        filter: { conditionId: c.Condition_ID },
        update: {
          $set: {
            conditionId: c.Condition_ID,
            conditionLabel: c.Condition_Label,
            modality: 'symptom_text',
            clinicalCodeOrCategory: c.Clinical_Code_or_Category,
            defaultUrgencyLevel: Number(c.Default_Urgency_Level || 4),
            datasetStats: {
              totalRecords: Number(c.Total_Records || 0),
              englishRecords: Number(c.English_Records || 0),
              teluguRecords: Number(c.Telugu_Records || 0),
              trainRecords: Number(c.Train_Records || 0),
              validationRecords: Number(c.Validation_Records || 0),
              testRecords: Number(c.Test_Records || 0),
            },
          },
        },
        upsert: true,
      },
    })),
    ...skinConds.map((s) => ({
      updateOne: {
        filter: { conditionId: s.Condition_ID },
        update: {
          $set: {
            conditionId: s.Condition_ID,
            conditionLabel: s.Condition_Name,
            classLabel: s.Class_Label,
            modality: 'skin_image',
            clinicalCodeOrCategory: 'Dermatology Image Dataset',
            description: s.Description,
          },
        },
        upsert: true,
      },
    })),
  ];

  await Condition.bulkWrite(conditionOps);

  console.log(`[Seed] Upserted ${plantsRaw.length} plants, ${conditionOps.length} conditions, ${sourcesRaw.length} sources.`);
  await mongoose.disconnect();
}

seed().catch((err) => {
  console.error('[Seed] Error:', err);
  process.exit(1);
});
