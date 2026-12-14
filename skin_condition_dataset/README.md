# Skin Condition Image Dataset & Fine-Tuned Classifier (`DenseNet201`)

A curated, watermark-free dermatology image dataset combining **Google SCIN** smartphone uploads, **Fitzpatrick17k** clinical photographs, **DermNet** (`train` split), and **Neperl Acne** (`train`/`val`) across **12 common skin-condition categories**, along with a regularized fine-tuned **DenseNet201** classifier (`checkpoints/best_densenet201.pt`, **35.37 MB**) and a ready-to-use agent tool (`skin_tool.py`).

## Dataset Summary
- **Total Images:** **7,951** RGB JPEGs (`train`: **7,357** | `val`: **297** | `test`: **297**)
- **Categories (`condition_id`):** **12** (Eczema / Atopic Dermatitis, Contact Dermatitis, Psoriasis, Acne, Vitiligo, Urticaria, Fungal Infection / Tinea, Folliculitis, Impetigo / Bacterial, Herpes Simplex / Zoster, Drug Rash / Eruption, Insect Bite)
- **Frozen Benchmarks:** Held-out `val` (`297`) & `test` (`297`) plus an independent `189`-image external unclean benchmark ([`unclean_external_report.json`](unclean_external_report.json))

## Fine-Tuned Model Performance (`best_densenet201.pt`, 288×288)
Trained with anti-overfitting regularization (`Dropout=0.45`, `WeightDecay=0.05`, `LabelSmoothing=0.1`, `Mixup alpha=0.25`, `RandomErasing p=0.25`, Gaussian blur + JPEG compression smartphone augmentations, differential learning rates, and 2-view horizontal-flip TTA in BF16 AMP):
- **Held-Out Test (`297` images):** **49.49%** Top-1 | **78.79%** Top-3 | **0.4997** Macro-F1 | **60.61%** 6-Group Clinical Accuracy
- **Real-World Unclean Shots (`189` unseen images):** **53.44%** Top-1 | **81.48%** Top-3 | **0.5102** Macro-F1 *(including **93.33% Top-1 / 100.00% Top-3** on external Neperl Acne and **80.00% Top-3** on unseen SCIN smartphone uploads)*
- **Degraded Smartphone Stress Test (`189` blurry/dim/compressed shots):** **46.56%** Top-1 | **79.89%** Top-3 *(up +31.75 pp Top-1 over baseline)*
- Full reports: [`evaluation_report.json`](evaluation_report.json) & [`unclean_external_report.json`](unclean_external_report.json)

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
python finetune.py --model densenet201 --img-size 288 --warmup-epochs 1 --epochs 18 --patience 6 --batch-size 32
```

## Native Rust Inference & DSH Harness (`dsh-rs`) ToolRegistry
Export to ONNX (`models/onnx/skin_densenet201.onnx`, `70.12 MB`) and build the `dsh-rs` (`0.2.0`) ToolRegistry + `dsh-plugin-contract` (`0.2.0`) crates in [`skin-dsh-rust/`](skin-dsh-rust/README.md):
```powershell
python export_onnx.py
cd skin-dsh-rust
cargo test
cargo build --release
```
Exposes `skin_analyze_condition` and `skin_list_conditions` via `register_skin_tools`, `skin_dynamic_tool_specs`, `skin_tools_plugin`, and `dsh_plugin_skin.dll`.

## Metadata Schema (`metadata.csv`)
`image_id`, `image_path`, `condition_id`, `condition_name`, `original_diagnosis`, `body_location`, `image_type`, `image_quality`, `visible_features`, `age_group`, `skin_tone_category`, `source`, `license`, `diagnosis_method`, `label_verification_status`, `width`, `height`, `split`

> **Medical Disclaimer:** AI predictions and dataset labels are for decision-support and educational research only and do **not** constitute confirmed medical diagnoses. Always consult a qualified dermatologist or healthcare professional.
