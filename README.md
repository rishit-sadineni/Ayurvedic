# Botanical Medicinal Plant Leaf Dataset (GitHub Fine-Tuning Template)

A self-contained, GitHub-ready botanical plant & medicinal leaf image dataset designed so you can push it once to GitHub, `git clone` it from any other account or GPU environment (Colab, Kaggle, local), and immediately fine-tune an image classifier.

## Dataset Summary
- **Total Images:** 4993 RGB JPEGs (~413.5 MB total; every file is well under GitHub's 100 MB limit)
- **Unique Botanical Species (`class_label`):** 391
- **Source Proportions:**
  - `Pl@ntNet-300K`: **2500** (50.1%) — Wild outdoor field photos
  - `Indian_Medicinal_Leaves_DIMPSAR_40`: **1800** (36.1%) — 40 Indian medicinal species in natural backgrounds
  - `AI-MedLeafX_Raw`: **693** (13.9%) — 4 core medicinal species across 13 healthy & diseased conditions
- **Stratified Splits:** `train`: **3934** | `val`: **553** | `test`: **506**

## Repository Layout (Botanical Template)
```text
.
├── images/
│   ├── train/<Genus_species>/LEAF_XXXXX.jpg
│   ├── val/<Genus_species>/LEAF_XXXXX.jpg
│   └── test/<Genus_species>/LEAF_XXXXX.jpg
├── metadata.csv           # Per-image botanical attributes, split, source, license
├── metadata.jsonl         # JSON Lines mirror for HF Datasets / VLM pipelines
├── species_catalog.csv    # Per-species botanical reference table
├── class_to_idx.json      # Deterministic class index mapping
├── dataset_loader.py      # PyTorch Dataset class (BotanicalLeafDataset)
├── finetune.py            # Ready-to-run timm fine-tuning starter script
├── requirements.txt
├── .gitignore
└── .gitattributes
```

## Quick Start (Clone from Another Account & Fine-Tune)
```bash
git clone https://github.com/<YOUR_USERNAME>/<YOUR_REPO>.git
cd <YOUR_REPO>
pip install -r requirements.txt

# Fine-tune ConvNeXt-Tiny on all classes (or filter --min-samples 5 for dense classes)
python finetune.py --model convnext_tiny --epochs 10 --batch-size 32
```

You can also load `images/train`, `images/val`, `images/test` directly with `torchvision.datasets.ImageFolder` or `tf.keras.utils.image_dataset_from_directory`.

## Metadata Schema (`metadata.csv`)
`image_id`, `common_name`, `scientific_name`, `plant_id`, `botanical_family`, `genus`, `leaf_shape`, `leaf_margin`, `leaf_color`, `leaf_texture`, `plant_part`, `health_condition`, `medicinal_uses`, `image_path`, `width`, `height`, `split`, `source`, `license`, `class_label`

> **Disclaimer:** Medicinal use notes included in this dataset are strictly for academic, botanical, and machine-learning research purposes and do **not** constitute medical advice or clinical diagnosis. Always verify plant identity with a qualified botanist and consult a healthcare professional before medicinal use.
