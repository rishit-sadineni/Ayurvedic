# AURVEDHA — Dataset Documentation & Audit Report (Phase 2)

This document records the exact folder structures, schemas, class distributions, split integrity checks, and ethical constraints observed directly from the four project datasets. Original archives remain unmodified and outside Git commits.

---

## 1. Ayurvedic Knowledge Base (`Ayurvedic_Knowledge_Base.zip`)

- **Purpose:** Source-traceable Ayurvedic plant, symptom mapping, safety review, and bibliographic reference foundation for the Symptom–Plant Mapping Agent.
- **Actual Archive Structure:**
  - `Ayurvedic_Knowledge_Base/README.md`
  - `Ayurvedic_Knowledge_Base/Ayurvedic.xlsx`
  - `Ayurvedic_Knowledge_Base/docs/data_dictionary.md`
  - `Ayurvedic_Knowledge_Base/schema/ayurvedic_knowledge_base_schema.sql` (SQLite schema with 5 tables: `source_registry`, `plant_records`, `symptom_condition_index`, `symptom_plant_mapping`, `safety_reviews`)
  - `Ayurvedic_Knowledge_Base/data/`:
    - `plant_records_template.csv` (27 columns, **0 data rows** — intentionally blank pending Phase 3 citation review)
    - `symptom_plant_mapping_template.csv` (12 columns, **0 data rows** — intentionally blank pending Phase 3 citation review)
    - `safety_review_template.csv` (11 columns, **0 data rows**)
    - `source_registry_template.csv` (12 columns, **0 data rows**)
    - `condition_classes_from_reference.csv` (`74` rows)
    - `sources_from_reference.csv` (`5` rows)
    - `symptom_condition_index_from_reference.csv` (`1,468` symptom-term ↔ condition index rows; navigation layer only, NOT therapeutic evidence)
  - `Ayurvedic_Knowledge_Base/reference_input/` (mirrors reference `Symptom_Text_Dataset` files)

---

## 2. Symptom Text Dataset (`Symptom_Text_Dataset.zip`)

- **Purpose:** Multilingual (**English + Telugu**) symptom narrative classification for the Symptom Identification Agent.
- **Actual Archive Structure:**
  - `Symptom_Text_Dataset.xlsx`
  - `Symptom_Text_Dataset_Format.md`
  - `symptom_text_dataset_schema.sql`
  - `condition_classes.csv` (`74` health conditions: `C01`–`C74`)
  - `sources.csv` (`5` sources: `S001` DDXPlus, `S002` Gretel, `S003` Symptom2Disease, `S004` ChatDoctor-5k, `S005` BI55/MedText)
  - `symptom_records.csv` & `symptom_records.jsonl`
- **Columns (`22`):** `Record_ID`, `Original_User_Input`, `Language`, `Normalized_Text`, `Symptom_Names`, `Body_Location`, `Duration`, `Onset`, `Severity`, `Frequency`, `Associated_Symptoms`, `Condition_ID`, `Condition_Label`, `Differential_Candidates`, `Medical_Warning_Signs`, `Source_ID`, `Data_Source`, `License`, `Verification_Status`, `Case_Group_ID`, `Dataset_Split`, `SHA256`
- **Verified Counts & Split Integrity:**
  - Total records: **`6,604`** (`5,592` English `en` + `1,012` Telugu `te`)
  - Note: For Telugu (`te`) rows, `Original_User_Input` contains authentic Telugu script (`తెలుగు`), whereas `Normalized_Text` holds an English normalized gloss. Training on `Original_User_Input` preserves native bilingual EN + TE inference.
  - Preserved Splits: `Train`: **`4,634`** | `Validation`: **`995`** (`994` after excluding 1 `Train`-identical Telugu `SHA256` duplicate `SYM_05183` during preprocessing) | `Test`: **`975`**
  - `Case_Group_ID` split leakage check: **`0` leaks** across splits; `1` exact `SHA256` duplicate (`SYM_05183` in Validation matching `SYM_05190` in Train) is automatically excluded from Validation during preprocessing without modifying source files.

---

## 3. Skin Condition Image Dataset (`Skin_Condition_Image_Dataset.zip`)

- **Purpose:** Dermatological screening image classification for the Symptom Identification Agent (skin vision branch).
- **Actual Archive Structure:**
  - `Skin Condition Image Dataset Dashboard & Audit.xlsx`
  - `Skin_Condition_Image_Dataset_Format.md`
  - `skin_condition_dataset_schema.sql`
  - `condition_classes.csv` (`6` classes: `P01` Acne, `P02` Eczema, `P03` Psoriasis, `P04` Vitiligo, `P05` Contact Dermatitis, `P06` Normal Skin)
  - `sources.csv` (`4` sources: `S001` Google SCIN, `S002` SkinDis-India v2, `S003` Normal_Skin CC BY-ND 4.0, `S004` Neperl acne/normal)
  - `image_metadata.csv`
  - `images/<class_label>/SKIN_xxxxx.jpg`
- **Columns (`20`):** `Image_ID`, `Image_Path`, `Condition_ID`, `Condition_Name`, `Body_Location`, `Image_Type`, `Image_Quality`, `Visible_Features`, `Age_Group`, `Skin_Tone_Category`, `Source`, `License`, `Diagnosis_Method`, `Verification_Status`, `Patient_or_Group_ID`, `Dataset_Split`, `Image_Width`, `Image_Height`, `Image_Format`, `SHA256`
- **Class Distribution (`5,240` images total, `0` missing files):**
  - `Psoriasis` (`psoriasis`): `1,173`
  - `Contact Dermatitis` (`contact_dermatitis`): `930`
  - `Eczema` (`eczema`): `928`
  - `Acne` (`acne`): `773`
  - `Normal Skin` (`normal_skin`): `723`
  - `Vitiligo` (`vitiligo`): `713`
- **Preserved Splits & Integrity:**
  - `Train`: **`3,708`** | `Validation`: **`826`** | `Test`: **`706`**
  - `Patient_or_Group_ID` split leakage check: **`0` leaks** across splits.

---

## 4. Medicinal Plant Leaf Image Dataset (`Medicinal_Plant_Leaf_Image_Dataset.zip`)

- **Purpose:** 40-species Indian medicinal leaf recognition for the Plant Identification Agent.
- **Actual Archive Structure:**
  - `Medicinal_Plant_Leaf_Image_Dataset.xlsx`
  - `Medicinal_Plant_Leaf_Image_Dataset_Format.md`
  - `medicinal_plant_leaf_dataset_schema.sql`
  - `plant_classes.csv` (`40` species: `P001`–`P040`)
  - `sources.csv` (`S001`: DIMPSAR Indian Medicinal Leaves Image Datasets, AgML Curated Subset, `CC-BY-4.0`)
  - `image_metadata.csv`
  - `images/<class_label>/IMGxxxx.jpg`
- **Columns (`11` in `image_metadata.csv`):** `Image_ID`, `Plant_ID`, `Class_Label`, `Lighting_Condition`, `Capture_Angle`, `Background_Type`, `Growth_Stage`, `Image_Path`, `Source_ID`, `Dataset_Split`, `Verification_Status`
- **Verified Counts & Split Integrity (`5,787` images total, `0` missing files):**
  - `40` classes (`96`–`187` images per species)
  - Preserved Stratified Splits: `Train`: **`4,047`** | `Validation`: **`869`** | `Test`: **`871`**

---

## 5. Dataset Governance & Handling Rules

1. **Read-only source zips:** Original `.zip` archives are never modified or overwritten.
2. **Split preservation:** Every preprocessing and training pipeline reads `Dataset_Split` (`Train`, `Validation`, `Test`) verbatim and aborts if any ID, SHA-256 hash, or patient/case group crosses splits.
3. **Outside GitHub:** Extracted files and processed artifacts live under `datasets/` and `ml-service/weights/` (both ignored in `.gitignore`).
4. **No fabricated knowledge:** Blank Ayurvedic therapeutic/dosage templates are preserved as unpopulated/unreviewed until Phase 3 verified citation entry.
