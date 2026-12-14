# Ayurvedic Multi-Modal Datasets & Fine-Tuning Templates

This repository contains **three self-contained, GitHub-ready ML datasets** with PyTorch / HuggingFace fine-tuning starter code:

```text
Ayurvedic/
├── medicinal_plant_dataset/   # Topic 1: 4,993 leaf & plant photos across 391 botanical species
├── symptom_text_dataset/      # Topic 2: 1,700 structured symptom-to-triage NLP records
└── skin_condition_dataset/    # Topic 3: 2,957 skin condition photos across 12 clinical categories
```

---

## 1. [`medicinal_plant_dataset/`](medicinal_plant_dataset/README.md) — Plant Identification Agent
- **4,993 RGB JPEGs** (`train`: 3,934 | `val`: 553 | `test`: 506) across **391 species**
- **Sources:** Pl@ntNet-300K (`50.1%`), Indian Medicinal Leaves DIMPSAR-40 (`36.1%`), AI-MedLeafX Raw (`13.9%`)
- **Fine-tune:**
  ```bash
  cd medicinal_plant_dataset
  pip install -r requirements.txt
  python finetune.py --model convnext_tiny --epochs 10 --batch-size 32
  ```

---

## 2. [`symptom_text_dataset/`](symptom_text_dataset/README.md) — Symptom Identification Agent (Text)
- **1,700 deduplicated symptom descriptions** (`train`: 1,354 | `val`: 173 | `test`: 173) across **309 conditions** and **15 clinical categories**
- **Sources:** `sweatSmile/medical-symptom-triage-structured` (`80.0%`), `gretelai/symptom_to_diagnosis` (`10.0%`), `NeuronZero/Symptom2Disease` (`10.0%`)
- **Fine-tune:**
  ```bash
  cd symptom_text_dataset
  pip install -r requirements.txt
  python finetune.py --target condition_category --epochs 5 --batch-size 16
  ```

---

## 3. [`skin_condition_dataset/`](skin_condition_dataset/README.md) — Symptom Identification Agent (Skin Vision)
- **2,957 RGB JPEGs** (`train`: 2,363 | `val`: 297 | `test`: 297) across **12 clinical skin-condition categories** (*Eczema, Contact Dermatitis, Psoriasis, Acne, Vitiligo, Urticaria, Fungal/Tinea, Folliculitis, Impetigo, Herpes, Drug Rash, Insect Bite*)
- **Sources:** Google **SCIN** (`59.4%`) + **Fitzpatrick17k** (`40.6%`), watermark-free across Fitzpatrick I–VI & Monk skin tones
- **Fine-tune:**
  ```bash
  cd skin_condition_dataset
  pip install -r requirements.txt
  python finetune.py --model convnext_tiny --epochs 12 --batch-size 32
  ```

---

> **Medical & Research Disclaimer:** All datasets are provided strictly for academic, botanical, and machine-learning research purposes. Predictions and clinical labels do **not** constitute confirmed medical diagnoses and must be reviewed by qualified medical/botanical professionals before any real-world deployment.
