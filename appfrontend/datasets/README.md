# External Datasets Directory (Not Committed to Git)

Large datasets and raw ZIP archives are intentionally excluded from Git commits via `.gitignore`.
Do **not** modify the original archives or merge their `Train` / `Validation` / `Test` splits.

## Expected Datasets

1. **Ayurvedic_Knowledge_Base.zip**
   - Contains `schema/ayurvedic_knowledge_base_schema.sql`, `docs/data_dictionary.md`, `data/*.csv`, and `reference_input/`.
   - Note: Template CSVs (`plant_records_template.csv`, `symptom_plant_mapping_template.csv`, `safety_review_template.csv`, `source_registry_template.csv`) are intentionally blank until verified classical/scientific references are reviewed.
2. **Symptom_Text_Dataset.zip**
   - `6,604` bilingual records (`5,592` English + `1,012` Telugu) across `74` health conditions (`C01`–`C74`).
   - Preserved splits: `Train` (`4,634`), `Validation` (`995`), `Test` (`975`).
3. **Skin_Condition_Image_Dataset.zip**
   - `5,240` images across `6` classes (`P01` Acne, `P02` Eczema, `P03` Psoriasis, `P04` Vitiligo, `P05` Contact Dermatitis, `P06` Normal Skin).
   - Preserved group splits (`Train` / `Validation` / `Test`) in `image_metadata.csv`.
4. **Medicinal_Plant_Leaf_Image_Dataset.zip**
   - `5,787` verified images across `40` medicinal leaf species (`P001`–`P040`).
   - Preserved stratified splits (`Train`: `4,047`, `Validation`: `869`, `Test`: `871`) in `image_metadata.csv`.

## Recommended Local Layout (Ignored by Git)

```text
datasets/
├── ayurvedic_knowledge_base/
├── symptom_text/
├── skin_condition_images/
└── medicinal_plant_leaf_images/
```
