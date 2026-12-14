# BioCLIP 2.5 Huge — Local Inference & Web Interface

Local GPU-accelerated interface for **BioCLIP 2.5 Huge** (`imageomics/bioclip-2.5-vith14`, ViT-H/14 backbone).

## Features

- **Zero-Shot Classifier**: Classify biological, botanical, and Ayurvedic plant images against custom labels or curated presets (`Ayurvedic & Medicinal Plants`, `Plant Organs & Morphology`, `Plant Health & Leaf Pathology`, `Tree of Life — Broad Taxa`, `Ecological Habitats`, `Medicinal & Wild Fungi`).
- **Few-Shot Reference Library**: Save verified specimen photos locally (`reference_library/`) and classify query images against your custom embedding library.
- **Image Similarity & Embeddings**: Compare visual cosine similarity between two images or export 1024-dimensional L2-normalized feature vectors as JSON.
- **Batch Classifier**: Classify multiple images at once and export CSV results.
- **CLI Support**: Run quick classifications or image comparisons directly from the terminal.

## Quick Start

### Web Interface
```powershell
python app.py
```
Then open `http://127.0.0.1:7860` (or double-click `run_app.bat`).

### CLI
```powershell
python cli.py status
python cli.py classify path\to\image.jpg --preset ayurvedic_plants
python cli.py classify path\to\image.jpg --labels "Azadirachta indica" "Ocimum tenuiflorum" "Curcuma longa"
python cli.py compare path\to\img1.jpg path\to\img2.jpg
```
