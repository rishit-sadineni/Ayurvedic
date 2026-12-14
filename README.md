# Ayurvedic Multi-Modal Datasets & Fine-Tuning Templates

This repository contains **two self-contained, GitHub-ready ML datasets** with PyTorch/HuggingFace fine-tuning starter code:

```text
Ayurvedic/
├── medicinal_plant_dataset/   # Topic 1: 4,993 leaf & plant photos across 391 botanical species
└── symptom_text_dataset/      # Topic 2: 1,700 structured symptom-to-triage NLP records
```

---

## 1. [`medicinal_plant_dataset/`](medicinal_plant_dataset/README.md) — Plant Identification Agent
- **4,993 RGB JPEGs** (`train`: 3,934 | `val`: 553 | `test`: 506) across **391 species**
- **Sources:** Pl@ntNet-300K (`50.1%`), Indian Medicinal Leaves DIMPSAR-40 (`36.1%`), AI-MedLeafX Raw (`13.9%`)
- **Metadata:** `scientific_name`, `common_name`, `botanical_family`, `genus`, `leaf_shape`, `leaf_margin`, `leaf_color`, `leaf_texture`, `plant_part`, `health_condition`, `medicinal_uses`
- **Fine-tune:**
  ```bash
  cd medicinal_plant_dataset
  pip install -r requirements.txt
  python finetune.py --model convnext_tiny --epochs 10 --batch-size 32
  ```

---

## 2. [`symptom_text_dataset/`](symptom_text_dataset/README.md) — Symptom Identification Agent
- **1,700 deduplicated symptom descriptions** (`train`: 1,354 | `val`: 173 | `test`: 173) across **309 conditions** and **15 clinical categories**
- **Sources:** `sweatSmile/medical-symptom-triage-structured` (`80.0%`), `gretelai/symptom_to_diagnosis` (`10.0%`), `NeuronZero/Symptom2Disease` (`10.0%`)
- **Metadata:** `original_user_input`, `normalized_text`, `symptom_names`, `body_location`, `duration`, `onset`, `severity`, `frequency`, `associated_symptoms`, `condition_label`, `condition_category`, `possible_conditions`, `urgency_level`, `red_flags`, `confidence_score`, `verification_status`
- **Fine-tune:**
  ```bash
  cd symptom_text_dataset
  pip install -r requirements.txt
  python finetune.py --target condition_category --epochs 5 --batch-size 16
  ```

---

> **Medical & Research Disclaimer:** Both datasets are provided strictly for academic, botanical, and machine-learning research purposes. Clinical condition labels and medicinal notes do **not** constitute medical advice or clinical diagnosis and should be verified by qualified medical/botanical professionals before any real-world deployment.
