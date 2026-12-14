# Skin Condition Image Dataset (GitHub Fine-Tuning Template)

A curated, watermark-free dermatology image dataset combining **Google SCIN** smartphone uploads and **Fitzpatrick17k** clinical photographs across **12 common skin-condition categories**, built for the Symptom Identification Agent.

## Dataset Summary
- **Total Images:** **2,957** RGB JPEGs (standardized max 640px long side)
- **Categories (`condition_id`):** **12** (Eczema / Atopic Dermatitis, Contact Dermatitis, Psoriasis, Acne, Vitiligo, Urticaria, Fungal Infection / Tinea, Folliculitis, Impetigo / Bacterial, Herpes Simplex / Zoster, Drug Rash / Eruption, Insect Bite)
- **Source Breakdown:**
  - `SCIN`: **1,757** (**59.4%**) — Real smartphone photos with dermatologist teledermatology consensus, Fitzpatrick & Monk skin tones, age group, duration, and symptom flags
  - `Fitzpatrick17k`: **1,200** (**40.6%**) — Clinical dermatology photos balanced across Fitzpatrick I–VI skin tones
- **Stratified Splits:** `train`: **2,363** | `val`: **297** | `test`: **297**

## Quick Start (Fine-Tuning)
```bash
pip install -r requirements.txt
python finetune.py --model convnext_tiny --epochs 12 --batch-size 32
```

## Metadata Schema (`metadata.csv`)
`image_id`, `image_path`, `condition_id`, `condition_name`, `original_diagnosis`, `body_location`, `image_type`, `image_quality`, `visible_features`, `age_group`, `skin_tone_category`, `source`, `license`, `diagnosis_method`, `label_verification_status`, `width`, `height`, `split`

> **Medical Disclaimer:** Image classifications are for research and educational prototyping only and do **not** constitute confirmed medical diagnoses. Labels carry `label_verification_status` and should be reviewed by qualified dermatologists/clinicians before any clinical or patient-facing use.
