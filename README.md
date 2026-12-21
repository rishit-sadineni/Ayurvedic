# AUSHIQ — Nature Meets Intelligence
### AI-Powered Ayurvedic Intelligence & Multi-Modal Botanical / Clinical System

This repository combines **four ML datasets**, **two pre-trained neural models** (**BioCLIP 2.5 Huge** for 391-species plant identification and **DenseNet201** for 12-class skin condition classification), a **Rust Axum backend (`rust-backend/`)** implementing all six agents (`A1`–`A6`), deterministic local Q&A, SQLite session persistence, ONNX Runtime inference, and SSRF-protected web search — alongside the preserved **FastAPI Python backend (`backend/`)** and single-session chat frontend (`frontend/`).

```text
Ayurvedic/
├── rust-backend/              # Rust Axum server, A1–A6, BioCLIP 2.5 + DenseNet201 ONNX, SQLite & Reqwest web search
├── backend/                   # Preserved FastAPI Python server (kept alongside Rust until removal approved)
├── frontend/                  # Clean single-session chat UI (http://127.0.0.1:8000/)
├── medicinal_plant_dataset/   # 4,993 leaf & plant photos across 391 botanical species
├── symptom_text_dataset/      # 1,700 structured symptom-to-triage NLP records
├── skin_condition_dataset/    # 7,951 skin condition photos across 12 clinical categories + DenseNet201 (.pt & .onnx)
├── bioclip_2_5_ayurvedic/     # BioCLIP 2.5 Huge fine-tuned 391-species checkpoint, ONNX exports, Web UI & benchmarks
├── docs/                      # Architecture and Python-to-Rust migration documentation
└── requirements.txt           # Backend + inference Python dependencies
```

---

## Quick Start — Rust Backend (Recommended / Active on Port 8000)

```powershell
# 1. Install Rust (GNU toolchain) + MinGW-w64 on Windows (if not already installed)
winget install --id Rustlang.Rust.GNU --accept-package-agreements --accept-source-agreements
winget install --id BrechtSanders.WinLibs.POSIX.MSVCRT --accept-package-agreements --accept-source-agreements

# 2. Ensure Rust & MinGW-w64 binaries are on PATH
$winlibs = Get-ChildItem "$env:LOCALAPPDATA\Microsoft\WinGet\Packages\BrechtSanders.WinLibs*" -Directory | Select-Object -First 1 -ExpandProperty FullName
$env:PATH = "C:\Program Files\Rust stable GNU 1.100\bin;$winlibs\mingw64\bin;$env:PATH"

# 3. Run unit & integration tests (offline after crates cached)
cd rust-backend
cargo test --offline -- --nocapture

# 4. Build release binary & run server (from repository root)
cargo build --release --offline
cd ..
$env:AYURVEDIC_PROJECT_ROOT = (Get-Location).Path
.\rust-backend\target\release\ayurvedic-rust-backend.exe
```

Open **http://127.0.0.1:8000/** in your browser (API endpoint summary: **http://127.0.0.1:8000/docs**, Health: **http://127.0.0.1:8000/api/v1/health**).

---

## Run Servers Standalone for Mobile App (4G/5G / Away from PC)

You can run the Rust backend and Expo mobile server directly in your own terminals with no IDE or AI assistant open. Keep the terminal windows open and prevent the PC from sleeping while using your phone remotely.

### Option A — Windows Native (`start-desktop-for-phone.ps1`)

**Terminal 1 — Rust Backend + Cloudflare HTTPS Tunnel:**
```powershell
cd <repo-root>
.\start-desktop-for-phone.ps1
```
*(Requires `rust-backend\target\release\ayurvedic-rust-backend.exe` and `cloudflared` installed.)*

### Option B — WSL 2 (Linux Release Binary + Cloudflare HTTPS Tunnel)

If Rust is built inside WSL 2 instead of native Windows, run the standalone launcher script:
```powershell
# Terminal 1 — Rust backend (:8000) + Cloudflare HTTPS Quick Tunnel
wsl -e bash /mnt/d/aushiq-server/start-remote.sh
# (Or double-click: D:\aushiq-server\start-aushiq-backend.bat)
```

### Terminal 2 — Mobile App Server (Expo Dev Client over 4G/5G)

Only needed while using the Expo Dev Client (not needed after building a standalone APK with EAS Build):
```powershell
cd <repo-root>\appfrontend\mobile
npx expo start --tunnel ngrok --port 8081
# (Or double-click: D:\aushiq-server\start-expo-remote.bat)
```

### Connect the Phone App
1. Copy the `https://*.trycloudflare.com` URL printed by Terminal 1 and append `/api`.
2. On your phone, open **AUSHIQ → Settings → Backend & ML Connection**.
3. Paste `https://<your-tunnel>.trycloudflare.com/api`, tap **Save**, then tap **Test Connection**.
4. Confirm it displays `Connected • rust-axum v0.2.0`.

> **Note:** Free `trycloudflare.com` quick tunnel URLs change each time you restart Terminal 1 — simply paste the new URL into **Settings → Backend & ML Connection** and tap **Save**. For local USB debugging instead, run `adb reverse tcp:8000 tcp:8000` and use `http://127.0.0.1:8000/api`.

---

## Quick Start — Preserved Python Backend

```powershell
# Create & activate virtual environment (Python 3.12+)
uv venv --python 3.12 .venv
.\.venv\Scripts\activate

# Install backend + inference dependencies
uv pip install -r requirements.txt

# Start the FastAPI backend
.\.venv\Scripts\python.exe -m uvicorn backend.main:app --host 127.0.0.1 --port 8000
```

### Run Python Automated Tests

```powershell
.\.venv\Scripts\python.exe -m pytest backend/tests -v
```

---

## Existing Datasets & Pre-Trained Models

### 1. [`medicinal_plant_dataset/`](medicinal_plant_dataset/README.md) — Plant Identification Dataset
- **4,993 RGB JPEGs** (`train`: 3,934 | `val`: 553 | `test`: 506) across **391 species**
- **Sources:** Pl@ntNet-300K (`50.1%`), Indian Medicinal Leaves DIMPSAR-40 (`36.1%`), AI-MedLeafX Raw (`13.9%`)
- **Catalog:** `species_catalog.csv` provides botanical family, leaf morphology (`leaf_shape`, `leaf_margin`, `leaf_texture`), and traditional medicinal uses.

### 2. [`symptom_text_dataset/`](symptom_text_dataset/README.md) — Symptom Triage Dataset (Text)
- **1,700 deduplicated symptom descriptions** (`train`: 1,354 | `val`: 173 | `test`: 173) across **309 conditions** and **15 clinical categories**
- **Sources:** `sweatSmile/medical-symptom-triage-structured` (`80.0%`), `gretelai/symptom_to_diagnosis` (`10.0%`), `NeuronZero/Symptom2Disease` (`10.0%`)

### 3. [`skin_condition_dataset/`](skin_condition_dataset/README.md) — Skin Vision Dataset & DenseNet201
- **7,951 RGB JPEGs** (`train`: 7,357 | `val`: 297 | `test`: 297) across **12 clinical skin-condition categories** (*Eczema, Contact Dermatitis, Psoriasis, Acne, Vitiligo, Urticaria, Fungal/Tinea, Folliculitis, Impetigo, Herpes, Drug Rash, Insect Bite*)
- **Pre-trained Models:** `skin_condition_dataset/checkpoints/best_densenet201.pt` (`35.37 MB`) and ONNX export `skin_condition_dataset/models/onnx/skin_densenet201.onnx` (`70.12 MB`, `288×288` with 2-view TTA)

### 4. [`bioclip_2_5_ayurvedic/`](bioclip_2_5_ayurvedic/README.md) — BioCLIP 2.5 Huge Fine-Tuned Plant Model
- **Model:** **BioCLIP 2.5 Huge** (`imageomics/bioclip-2.5-vith14`, ViT-H/14) fine-tuned on `medicinal_plant_dataset/` (391 species) with WiSE-FT (`alpha=0.80`)
- **Included Checkpoint:** `bioclip_2_5_ayurvedic/models/bioclip25_ayurvedic_391.pt` (`79.19 MB` — `85.18%` Top-1 / `98.02%` Top-5 on the 506-image test set)

---

## Architecture & Zero-API-Key Note

- **Rust Backend (`rust-backend/`) Active Capabilities (AUSHIQ 6-Agent Architecture):**
  - **A1** Input Validation & Routing, **A2** Model-Exact Image Preprocessing, **A4** Skin Condition Classification (`DenseNet201` ONNX) + Symptom Triage Retrieval (`symptom_text_dataset`, 1,700 records), **A5** Medicinal Plant Identification (`BioCLIP 2.5 Huge` ONNX + 391-species adapter + zero-shot non-plant check), **A6** Botanical Knowledge & Safety Mapping (`species_catalog.csv`), **A3** Grounded Factual Explanation Assembly, **SQLite Session History (`data/rust_backend.sqlite`)**, and **SSRF-Protected Public Web Search / Webpage Reader**.
- **Deterministic Local Q&A (`general_chat`):**
  - Arithmetic (`1 + 1`), greetings, assistant identity, predefined FAQs, programming fundamentals (e.g., Java constructors), follow-up session queries, and botanical lookups are handled locally via rule/dataset matching without external LLM API keys or Ollama, falling back transparently to live public web search/page extraction (`Reqwest` + `Scraper`) for open-ended queries. This deterministic engine does not imitate general-purpose generative AI reasoning.

> **Medical & Research Disclaimer:** All datasets, predictions, and botanical notes are provided for educational, botanical, and decision-support research only. They do **not** constitute confirmed medical diagnoses or prescriptions; always consult qualified healthcare and botanical professionals.
