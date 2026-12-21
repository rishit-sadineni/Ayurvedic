# `dshbackend` — AUSHIQ (Nature Meets Intelligence) Rust Backend + Web UI

Self-contained Rust Axum backend, DSH web interface, Antigravity CLI (`agy`) host fallback, multilingual (English / Telugu / Hindi) & preparation Q&A routing, phone LAN `/api/*` endpoints, and the calibrated ConvNeXt-Small ONNX skin classifier (`skin_densenet201.onnx`, Git LFS).

## Key Features
- **Local Vision ONNX Inference (`rust-backend/`):**
  - Plant classification & OOD guard via BioCLIP 2.5 (`391` species + broad taxonomy, with relaxed high-confidence guard for in-catalog succulents such as `Aloe vera`).
  - Calibrated **ConvNeXt-Small (`288x288`, `T=1.1775`)** 12-class skin classifier exported to `dshbackend/skin_condition_dataset/models/onnx/skin_densenet201.onnx` (`55.89%` held-out Test Top-1, `78.45%` Top-3, `53.73%` Macro-F1).
- **Antigravity Host (`agy`) Fallback & Preparation Q&A:**
  - Automatically escalates uncertain/out-of-domain plant/skin images, unmapped queries, and preparation/treatment questions (e.g., grinding leaves into paste/*lepa* vs. decoction/juice + safety precautions) to `agy`.
- **Multilingual Support (`English` / `తెలుగు` / `हिन्दी`):**
  - Understands Telugu, Hindi, and English scripts & keywords cleanly across intent detection, follow-up resolution, UI language dropdown, and `agy` prompts.
- **DSH UI (`dshbackend/frontend/index.html`):**
  - Clipboard `Ctrl+V` image paste, drag-and-drop upload, 1-click `⇄ Skin` / `⇄ Leaf` attachment toggle, language selector, and phone LAN server URL indicator.
- **Phone-to-PC LAN Ready (`0.0.0.0:8000`):**
  - Exposes mobile-compatible `/api/health`, `/api/plants`, `/api/plants/{id}`, `/api/analyze/plant`, `/api/analyze/skin`, `/api/analyze/multimodal`, `/api/analyze/symptoms`, and `/api/recommendations`.

## Running Locally
Make sure Git LFS pulled `skin_densenet201.onnx` and that BioCLIP 2.5 ONNX files exist under `../bioclip_2_5_ayurvedic/models/onnx/` from the repo root:

```powershell
git lfs pull
cd dshbackend\rust-backend
cargo build --release --offline
.\target\release\ayurvedic-rust-backend.exe
```

Then open `http://127.0.0.1:8000/` on this PC or connect the mobile app to `http://<YOUR_PC_LAN_IP>:8000/api`.
