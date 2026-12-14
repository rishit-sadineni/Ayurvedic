# BioCLIP 2.5 Huge — 100-Species Plant Benchmark Report (`Plant100-CLS`)

## 1. Dataset & Hardware Configuration

- **Model:** `imageomics/bioclip-2.5-vith14` (ViT-H/14, 986M parameters, `bfloat16`)
- **Dataset:** `chandrabhuma/Plant100-CLS` (real mobile-captured photos of **100 tropical & medicinal plant species**)
- **Evaluated Subset:** **1,500 images** (15 images per species across 100 classes, `seed=42`)
  - **1,000 Test Images** (10 per species across 100 species)
  - **500 Support Images** (5 per species across 100 species)
  - **Random-Guess Baseline (100 classes):** **1.00%** Top-1 Accuracy
- **Hardware & Throughput (`NVIDIA RTX 2000 Ada Generation`, `bfloat16`, `batch_size=32`):**
  - Model load time: `5.75 s` • Peak VRAM: `2,140.3 MB`
  - 1,500-image encoding time: `19.897 s` (**`75.39 img/s`**, **`13.26 ms/img`**)

![BioCLIP 2.5 Huge 100-Species Charts](benchmarks/plant100_charts.png)

---

## 2. Zero-Shot Classification (100 Species, 1,000 Test Images)

| Strategy | Correct / 1,000 | Top-1 Acc | Top-3 Acc | Top-5 Acc | Macro-F1 |
|---|---:|---:|---:|---:|---:|
| **Common Names** (`Indian Acalypha`, ...) | 294 / 1,000 | 29.40% | 42.30% | 49.60% | 23.20% |
| **Scientific Names** (`Acalypha indica`, ...) | 485 / 1,000 | 48.50% | 62.70% | 70.50% | 41.48% |
| **Scientific + Common** (`Acalypha indica (Indian Acalypha)`) | 553 / 1,000 | 55.30% | 71.10% | 78.40% | 50.45% |
| **Specimen Template** (`a close-up botanical photo of {sci}, {common}`) | 566 / 1,000 | 56.60% | 71.40% | 79.10% | 50.46% |
| **Botanical Template (Best)** (`a botanical photo of {sci} ({common})`) | **686 / 1,000** | **68.60%** | **83.20%** | **89.10%** | **64.15%** |

- On the full **1,500 extracted images**, the **Botanical Template** achieved **69.27% Top-1** (1,039 / 1,500), **82.73% Top-3**, **88.53% Top-5**, and **64.88% Macro-F1**.
- **45 out of 100 species** reached **100.0% Top-1 accuracy** purely zero-shot (e.g., *Ficus religiosa*, *Calotropis gigantea*, *Datura*, *Bougainvillea glabra*, *Cycas revoluta*, *Araucaria heterophylla*).

### Top Zero-Shot Confusion Pairs (Why Mistakes Happen)
Most zero-shot errors occurred between **same-genus or visually look-alike taxa**:
- *Crassula ovata* (Jade Plant) → *Portulacaria afra* (Elephant Bush): 10 / 10
- *Ficus elastica* (Rubber Plant) → *Ficus benjamina* (Weeping Fig): 10 / 10
- *Jasminum* (Jasmine) → *Jasminum sambac* (Arabian Jasmine): 10 / 10
- *Murraya paniculata* (Orange Jasmine) → *Murraya koenigii* (Curry Leaf): 8 / 10
- *Philodendron* → *Philodendron burle-marxii*: 9 / 10
- *Sida cordifolia* (Bala) → *Hibiscus sabdariffa* (Malvaceae family): 10 / 10

---

## 3. Few-Shot Visual Prototype Scaling (100 Species, Same 1,000 Test Images)

| Regime | Support Images | Trials | Mean Top-1 Acc | Top-3 Acc | Top-5 Acc | Mean Macro-F1 |
|---|---:|---:|---:|---:|---:|---:|
| **Best Zero-Shot (`Botanical Template`)** | 0 | — | 68.60% | 83.20% | 89.10% | 64.15% |
| **1-Shot Prototype** | 100 (1/species) | 5 | **92.58% ± 0.92%** | 97.64% | 98.52% | 92.17% |
| **3-Shot Prototype** | 300 (3/species) | 5 | **97.12% ± 0.29%** | 99.42% | 99.66% | 97.05% |
| **5-Shot Prototype** | 500 (5/species) | 1 | **98.20% ± 0.00%** | **99.60%** | **99.70%** | **98.17%** |

- With **5 reference photos per species**, **90 out of 100 species** reached **100.0% Top-1 accuracy**, and overall Top-5 accuracy across 100 species reached **99.70%**.

---

## 4. Generated Artifacts

- `benchmarks/plant100_results.json`
- `benchmarks/plant100_summary.csv`
- `benchmarks/plant100_per_class.csv`
- `benchmarks/plant100_predictions_1000.csv`
- `benchmarks/plant100_charts.png`
