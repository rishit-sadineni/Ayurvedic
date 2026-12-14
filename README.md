# Ayurvedic Multi-Modal Datasets & Fine-Tuning Templates

This repository contains **three self-contained, GitHub-ready ML datasets** with PyTorch / HuggingFace fine-tuning starter code:

```text
Ayurvedic/
├── medicinal_plant_dataset/   # Topic 1: 4,993 leaf & plant photos across 391 botanical species
├── symptom_text_dataset/      # Topic 2: 1,700 structured symptom-to-triage NLP records
├── skin_condition_dataset/    # Topic 3: 2,957 skin condition photos across 12 clinical categories
└── bioclip_2_5_ayurvedic/     # Topic 4: BioCLIP 2.5 Huge fine-tuned model, Web UI, benchmarks & Rust DSH tools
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
- **7,951 RGB JPEGs** (`train`: 7,357 | `val`: 297 | `test`: 297) across **12 clinical skin-condition categories** (*Eczema, Contact Dermatitis, Psoriasis, Acne, Vitiligo, Urticaria, Fungal/Tinea, Folliculitis, Impetigo, Herpes, Drug Rash, Insect Bite*)
- **Sources:** Google **SCIN** + **Fitzpatrick17k** + **DermNet** (`train`) + **Neperl Acne** (`train`/`val`)
- **Pre-trained Weights & Tool:** `skin_condition_dataset/checkpoints/best_densenet201.pt` (35.37 MB, `49.49%` Test Top-1 / `78.79%` Top-3; `53.44%` Top-1 / `81.48%` Top-3 on 189 external unclean shots) + [`skin_tool.py`](skin_condition_dataset/skin_tool.py)
- **Fine-tune:**
  ```bash
  cd skin_condition_dataset
  pip install -r requirements.txt
  python finetune.py --model densenet201 --img-size 288 --warmup-epochs 1 --epochs 18 --patience 6 --batch-size 32
  ```

---

## 4. [`bioclip_2_5_ayurvedic/`](bioclip_2_5_ayurvedic/README.md) — BioCLIP 2.5 Huge Inference, Fine-Tuned Model & Rust DSH Tools
- **Model:** **BioCLIP 2.5 Huge** (`imageomics/bioclip-2.5-vith14`, ViT-H/14) fine-tuned on `medicinal_plant_dataset/` (391 botanical & medicinal species) using regularized balanced sampling + WiSE-FT (`alpha=0.80`)
- **Included Checkpoint:** `bioclip_2_5_ayurvedic/models/bioclip25_ayurvedic_391.pt` (`79.19 MB` — `85.18%` Top-1 / `98.02%` Top-5 on the 506-image 391-species test set, `95.0%` on fresh online iNaturalist photos)
- **Web Interface & CLI:** Zero-shot classification, 391-species fine-tuned Ayurvedic classifier with botanical profile cards, few-shot reference library, image similarity & 1024-d embeddings, batch CSV export, and interactive benchmark viewer (`python app.py`)
- **Benchmarks:** Detailed reports for 6-species (`96.89%` zero-shot / `100.0%` 5-shot), 100-species (`Plant100-CLS`: `68.60%` zero-shot / `98.20%` 5-shot), and 391-species evaluations (`BENCHMARK_REPORT.md`, `BENCHMARK_100_REPORT.md`)
- **Rust + DSH Harness ToolRegistry:** Native Rust ONNX inference + `dsh-rs` (`0.2.0`) `ToolRegistry` & `dsh-plugin-contract` (`0.2.0`) dynamic plugin crate (`bioclip_2_5_ayurvedic/bioclip-dsh-rust/`)

---

> **Medical & Research Disclaimer:** All datasets are provided strictly for academic, botanical, and machine-learning research purposes. Predictions and clinical labels do **not** constitute confirmed medical diagnoses and must be reviewed by qualified medical/botanical professionals before any real-world deployment.
