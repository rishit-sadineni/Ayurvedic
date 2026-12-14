# Skin Condition Image Dataset & Fine-Tuned Classifier (`DenseNet121`)

A curated, watermark-free dermatology image dataset combining **Google SCIN** smartphone uploads and **Fitzpatrick17k** clinical photographs across **12 common skin-condition categories**, along with a regularized fine-tuned **DenseNet121** classifier (`checkpoints/best_densenet121.pt`, **13.68 MB**) and a ready-to-use agent tool (`skin_tool.py`).

## Dataset Summary
- **Total Images:** **2,957** RGB JPEGs (standardized max 640px long side)
- **Categories (`condition_id`):** **12** (Eczema / Atopic Dermatitis, Contact Dermatitis, Psoriasis, Acne, Vitiligo, Urticaria, Fungal Infection / Tinea, Folliculitis, Impetigo / Bacterial, Herpes Simplex / Zoster, Drug Rash / Eruption, Insect Bite)
- **Source Breakdown:**
  - `SCIN`: **1,757** (**59.4%**) — Real smartphone photos with dermatologist consensus, Fitzpatrick & Monk skin tones, age group, duration, and symptom flags
  - `Fitzpatrick17k`: **1,200** (**40.6%**) — Clinical dermatology photos balanced across Fitzpatrick I–VI skin tones
- **Stratified Splits:** `train`: **2,363** | `val`: **297** | `test`: **297**

## Fine-Tuned Model Performance (`best_densenet121.pt`, 256×256)
Trained with anti-overfitting regularization (`Dropout=0.45`, `WeightDecay=0.05`, `LabelSmoothing=0.1`, `Mixup alpha=0.35`, `RandomErasing p=0.3`, differential learning rates, early stopping, and 2-view horizontal-flip TTA in BF16 AMP):
- **Held-Out Test Top-1 Accuracy:** **48.48%** (up from `41.41%` on baseline ResNet50; 12-class random baseline: `8.3%`)
- **Held-Out Test Top-3 Accuracy:** **74.41%** (differential top-3 match)
- **Held-Out Test Macro-F1:** **0.4675** (strongest classes: `COND_VITILIGO` F1 `0.82`, `COND_ACNE` F1 `0.82`, `COND_FOLLICULITIS` F1 `0.60`, `COND_HERPES` F1 `0.56`, `COND_PSORIASIS` F1 `0.56`)
- Full per-class breakdown: [`evaluation_report.json`](evaluation_report.json)

## Using the Skin Condition Analysis Tool
**As a Python tool in your Symptom Identification Agent:**
```python
from skin_tool import analyze_skin_condition

result = analyze_skin_condition("images/test/COND_VITILIGO/SKIN_00642.jpg", top_k=3)
print(result)
```

**Or via CLI:**
```bash
pip install -r requirements.txt
python skin_tool.py --image path/to/skin_photo.jpg --top-k 3
```

## Re-Training / Fine-Tuning
```bash
python finetune.py --model densenet121 --img-size 256 --warmup-epochs 1 --epochs 16 --patience 6 --batch-size 32
```

## Metadata Schema (`metadata.csv`)
`image_id`, `image_path`, `condition_id`, `condition_name`, `original_diagnosis`, `body_location`, `image_type`, `image_quality`, `visible_features`, `age_group`, `skin_tone_category`, `source`, `license`, `diagnosis_method`, `label_verification_status`, `width`, `height`, `split`

> **Medical Disclaimer:** AI predictions and dataset labels are for decision-support and educational research only and do **not** constitute confirmed medical diagnoses. Always consult a qualified dermatologist or healthcare professional.
