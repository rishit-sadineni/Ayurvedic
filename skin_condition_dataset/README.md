# Skin Condition Image Dataset & Fine-Tuned Classifier (`ResNet50`)

A curated, watermark-free dermatology image dataset combining **Google SCIN** smartphone uploads and **Fitzpatrick17k** clinical photographs across **12 common skin-condition categories**, along with a fine-tuned **ResNet50** classifier (`checkpoints/best_resnet50.pt`, **45.08 MB**) and a ready-to-use agent tool (`skin_tool.py`).

## Dataset Summary
- **Total Images:** **2,957** RGB JPEGs (standardized max 640px long side)
- **Categories (`condition_id`):** **12** (Eczema / Atopic Dermatitis, Contact Dermatitis, Psoriasis, Acne, Vitiligo, Urticaria, Fungal Infection / Tinea, Folliculitis, Impetigo / Bacterial, Herpes Simplex / Zoster, Drug Rash / Eruption, Insect Bite)
- **Source Breakdown:**
  - `SCIN`: **1,757** (**59.4%**) — Real smartphone photos with dermatologist consensus, Fitzpatrick & Monk skin tones, age group, duration, and symptom flags
  - `Fitzpatrick17k`: **1,200** (**40.6%**) — Clinical dermatology photos balanced across Fitzpatrick I–VI skin tones
- **Stratified Splits:** `train`: **2,363** | `val`: **297** | `test`: **297**

## Fine-Tuned Model Performance (`best_resnet50.pt`, 256×256)
Trained with two-stage transfer learning (1 warmup epoch + 15 cosine epochs, class-weighted CrossEntropyLoss, BF16 AMP):
- **Held-Out Test Top-1 Accuracy:** **41.41%** (12-class random baseline: 8.3%)
- **Held-Out Test Top-3 Accuracy:** **70.71%** (differential top-3 match)
- **Held-Out Test Macro-F1:** **0.3851** (strongest classes: `COND_ACNE` F1 `0.73`, `COND_VITILIGO` F1 `0.65`, `COND_FOLLICULITIS` F1 `0.53`)
- Full per-class breakdown: [`evaluation_report.json`](evaluation_report.json)

## Using the Skin Condition Analysis Tool
**As a Python tool in your Symptom Identification Agent:**
```python
from skin_tool import analyze_skin_condition

result = analyze_skin_condition("images/test/COND_VITILIGO/SKIN_02678.jpg", top_k=3)
print(result)
```

**Or via CLI:**
```bash
pip install -r requirements.txt
python skin_tool.py --image path/to/skin_photo.jpg --top-k 3
```

## Re-Training / Fine-Tuning
```bash
python finetune.py --model resnet50 --img-size 256 --warmup-epochs 1 --epochs 15 --batch-size 32
```

## Metadata Schema (`metadata.csv`)
`image_id`, `image_path`, `condition_id`, `condition_name`, `original_diagnosis`, `body_location`, `image_type`, `image_quality`, `visible_features`, `age_group`, `skin_tone_category`, `source`, `license`, `diagnosis_method`, `label_verification_status`, `width`, `height`, `split`

> **Medical Disclaimer:** AI predictions and dataset labels are for decision-support and educational research only and do **not** constitute confirmed medical diagnoses. Always consult a qualified dermatologist or healthcare professional.
