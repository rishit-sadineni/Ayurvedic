# BioCLIP 2.5 Huge — Medicinal Leaf Benchmark Report

## 1. Dataset & Hardware Configuration

- **Model:** `imageomics/bioclip-2.5-vith14` (ViT-H/14, 986M parameters, `bfloat16`)
- **Dataset:** `Project-AgML/medicinal_leaf_species_classification` (`raw` split, natural-light photographs)
- **Evaluated Subset:** **900 images** (150 images per species across 6 medicinal plant classes)
  1. **Arjun Leaf** (*Terminalia arjuna*) — 150 images
  2. **Curry Leaf** (*Murraya koenigii*) — 150 images
  3. **Marsh Pennywort Leaf** (*Hydrocotyle vulgaris*) — 150 images
  4. **Mint Leaf** (*Mentha*) — 150 images
  5. **Neem Leaf** (*Azadirachta indica*) — 150 images
  6. **Rubble Leaf** (*Kalanchoe pinnata*) — 150 images
- **GPU & Throughput:** `NVIDIA RTX 2000 Ada Generation` (`batch_size=32`, `bfloat16`)
  - **Model Load Time:** `5.15 s`
  - **Peak VRAM:** `2,140.3 MB`
  - **900-Image Encoding Time:** `16.906 s` (**`53.24 img/s`**, **`18.78 ms/img`**)

![BioCLIP 2.5 Huge Leaf Benchmark Charts](benchmarks/benchmark_charts.png)

---

## 2. Zero-Shot Classification Results (Full 900 Images)

Prompt formulation has a dramatic impact on BioCLIP 2.5 Huge zero-shot accuracy:

| Strategy | Prompt Format Example | Correct / 900 | Top-1 Acc | Top-2 Acc | Macro-F1 |
|---|---|---:|---:|---:|---:|
| **Common Names** | `Arjun Leaf` | 509 / 900 | 56.56% | 82.22% | 53.27% |
| **Scientific Names** | `Terminalia arjuna` | 610 / 900 | 67.78% | 88.56% | 65.14% |
| **Scientific + Common** | `Terminalia arjuna (Arjun Leaf)` | 805 / 900 | 89.44% | 95.22% | 88.49% |
| **Specimen Template** | `a close-up leaf specimen of Terminalia arjuna, Arjun Leaf` | 833 / 900 | 92.56% | 96.44% | 92.09% |
| **Botanical Template (Best)** | `a botanical photo of Terminalia arjuna (Arjun Leaf)` | **872 / 900** | **96.89%** | **99.11%** | **96.84%** |

### Per-Class Breakdown (`Botanical Template` — 96.89% Overall)

| Species | Support | Correct | Precision | Recall | F1-Score |
|---|---:|---:|---:|---:|---:|
| **Arjun Leaf** (*Terminalia arjuna*) | 150 | 150 | 100.00% | 100.00% | 100.00% |
| **Curry Leaf** (*Murraya koenigii*) | 150 | 150 | 98.68% | 100.00% | 99.34% |
| **Marsh Pennywort Leaf** (*Hydrocotyle vulgaris*) | 150 | 150 | 99.34% | 100.00% | 99.67% |
| **Mint Leaf** (*Mentha*) | 150 | 122 | 100.00% | 81.33% | 89.71% |
| **Neem Leaf** (*Azadirachta indica*) | 150 | 150 | 100.00% | 100.00% | 100.00% |
| **Rubble Leaf** (*Kalanchoe pinnata*) | 150 | 150 | 85.71% | 100.00% | 92.31% |

**Error Analysis:** All 28 errors out of 900 images occurred on **Mint Leaf** (*Mentha*): 25 were predicted as *Kalanchoe pinnata (Rubble Leaf)*, 2 as *Murraya koenigii (Curry Leaf)*, and 1 as *Hydrocotyle vulgaris (Marsh Pennywort Leaf)* (serrated leaf margins visually resemble *Kalanchoe pinnata* in some lighting/angles). Five of the six species achieved **100% recall** with zero-shot prompting alone.

---

## 3. Few-Shot Visual Prototype Scaling (780 Held-Out Images)

Holding out 130 images per class (780 test images total) and drawing `k` reference photos per class from a separate 20-image/class support pool:

| Regime | Trials | Mean Top-1 Acc | Std Dev | Mean Macro-F1 |
|---|---:|---:|---:|---:|
| **Best Zero-Shot (`Botanical Template`)** | — | 96.67% | — | 96.60% |
| **Few-Shot 1-shot** | 5 | **99.44%** | ±1.00% | 99.43% |
| **Few-Shot 5-shot** | 5 | **100.00%** | ±0.00% | 100.00% |
| **Few-Shot 10-shot** | 5 | **100.00%** | ±0.00% | 100.00% |
| **Few-Shot 20-shot** | 1 | **100.00%** | ±0.00% | 100.00% |

---

## 4. Generated Benchmark Artifacts

- `benchmarks/benchmark_results.json` — Complete metrics, confusion matrices, hardware/throughput, and top misclassified samples
- `benchmarks/summary_comparison.csv` — Zero-shot and few-shot summary table
- `benchmarks/per_class_metrics.csv` — Per-species precision/recall/F1 table
- `benchmarks/confusion_matrix.csv` — 6×6 confusion matrix
- `benchmarks/predictions_900.csv` — Sample-by-sample predictions across all 900 images
- `benchmarks/benchmark_charts.png` — Accuracy & confusion matrix visualization
