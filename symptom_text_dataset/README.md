# Symptom Text Dataset (GitHub Fine-Tuning Template)

A structured, multi-source English symptom-to-triage NLP dataset built to train the **Symptom Identification Agent** to extract symptoms, assess clinical urgency & red flags, and classify health-condition categories while preserving uncertainty and verification metadata.

## Dataset Composition (80% / 10% / 10%)
- **Total Records:** **1,700** deduplicated symptom descriptions
- **Source Proportions:**
  - `sweatSmile/medical-symptom-triage-structured`: **1,360** (**80.0%**) — structured clinical triage descriptions with duration, severity, urgency, red flags, and differential conditions
  - `gretelai/symptom_to_diagnosis`: **170** (**10.0%**) — conversational first-person patient complaints across 22 conditions
  - `NeuronZero/Symptom2Disease`: **170** (**10.0%**) — natural symptom narratives across 24 conditions (overlap-filtered against `gretelai`)
- **Unique Conditions (`condition_label`):** **309** | **Clinical Categories (`condition_category`):** **15**
- **Stratified Splits:** `train`: **1,354** | `val`: **173** | `test`: **173**

## Repository Layout
```text
.
├── data/
│   ├── train.jsonl        # 1,354 training records
│   ├── val.jsonl          # 173 validation records
│   └── test.jsonl         # 173 test records
├── metadata.csv           # Full 21-column structured dataset
├── metadata.jsonl         # Line-delimited JSON mirror
├── condition_catalog.csv  # Per-condition summary & urgency levels
├── category_to_idx.json   # Deterministic 15-category label index
├── urgency_to_idx.json    # Deterministic urgency label index
├── dataset_loader.py      # PyTorch Dataset class (SymptomTextDataset)
├── finetune.py            # Ready-to-run HuggingFace Transformers starter script
├── requirements.txt
├── .gitignore
└── .gitattributes
```

## Quick Start (Clone from Another Account & Fine-Tune)
```bash
git clone https://github.com/<YOUR_USER>/<YOUR_REPO>.git
cd <YOUR_REPO>
pip install -r requirements.txt

# Fine-tune DistilBERT on the 15 clinical condition categories
python finetune.py --target condition_category --epochs 5 --batch-size 16

# Or fine-tune on urgency_level (Emergency / Urgent / Observation / Routine)
python finetune.py --target urgency_level --epochs 5 --batch-size 16
```

## Metadata Schema (`metadata.csv`)
`record_id`, `original_user_input`, `language`, `normalized_text`, `symptom_names`, `body_location`, `duration`, `onset`, `severity`, `frequency`, `associated_symptoms`, `condition_label`, `condition_category`, `possible_conditions`, `urgency_level`, `red_flags`, `demographic_context`, `confidence_score`, `data_source`, `verification_status`, `split`

> **Medical Verification & Disclaimer:** Records carry `verification_status` (`synthetic_clinical_triage_pending_md_review` or `community_benchmark_pending_md_review`). Condition labels, urgency levels, and red flags are for ML research and educational triage prototyping only and **must be reviewed and verified by qualified medical professionals** before any clinical or patient-facing deployment.
