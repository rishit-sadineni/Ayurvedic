# AUSHIQ — Nature Meets Intelligence
### Multi-Agent AI-Powered Ayurvedic Intelligence Platform

**AUSHIQ** is a full-stack MERN + Python FastAPI multi-agent AI platform for medicinal plant leaf identification, bilingual (English & Telugu) symptom text analysis, visible skin-condition image screening, and source-traceable Ayurvedic knowledge mapping with Explainable AI (XAI) reasoning.

> **Important Medical & Academic Notice (Phase 1)**  
> AUSHIQ is an educational and research platform. It does **not** provide medical diagnoses, personalized dosages, or proven cures. In **Phase 1**, machine learning predictions and Grad-CAM heatmaps are served via clearly labelled mock model interfaces (`isMock: true`) while the three ML models are trained in Phase 2.

---

## Architecture Overview

```text
React + Vite + Tailwind UI (port 5173)
        │  Axios REST + Multipart Uploads
        ▼
Node.js + Express API Gateway & Multi-Agent Orchestrator (port 5000)
   ├── 6 Collaborative AI Agents (modular services)
   ├── MongoDB + Mongoose (7 structured collections)
   └── Axios HTTP Client
        ▼
Python FastAPI ML Inference Service (port 8000)
   ├── models/plant_classification/        (40 medicinal leaf species)
   ├── models/skin_condition_classification/ (6 skin classes + Grad-CAM)
   └── models/symptom_text_classification/ (74 conditions, EN + TE)
```

---

## Project Structure

```text
aurvedha/
├── frontend/                   # React.js + Vite + Tailwind CSS + Recharts
├── backend/                    # Node.js + Express + Mongoose + Multer + 6 AI Agents
├── ml-service/                 # Python FastAPI + 3 modular ML model directories
├── datasets/                   # External dataset mount instructions (git-ignored)
├── .gitignore
└── README.md
```

---

## Development Phases

- **Phase 1 (Current):** Repository structure, React 10-page UI, Express API & MongoDB schemas, Multi-Agent Orchestrator & 6 modular agent placeholders, FastAPI skeleton & 3 ML model interfaces, and dataset catalog integration.
- **Phase 2:** Train & integrate PyTorch/TensorFlow leaf & skin CNNs + Grad-CAM and EN/TE symptom NLP classifier.
- **Phase 3:** Full import & verification of `Ayurvedic_Knowledge_Base.zip` into MongoDB with verified source citations.
- **Phase 4:** End-to-end multimodal fusion across all 6 collaborative agents.
- **Phase 5:** End-to-end testing, optimization, and deployment.

---

## Quick Start

### 1. Prerequisites
- **Node.js** >= 20 (tested with v24)
- **Python** >= 3.11 (tested with 3.14)
- **MongoDB** (local `mongod` on `mongodb://127.0.0.1:27017/aurvedha` or MongoDB Atlas URI)

### 2. Start Python FastAPI ML Service (`port 8000`)
```powershell
cd ml-service
python -m venv .venv
.\.venv\Scripts\Activate.ps1
pip install -r requirements.txt
Copy-Item .env.example .env
uvicorn app.main:app --reload --port 8000
```

### 3. Start Node.js + Express Backend (`port 5000`)
```powershell
cd backend
npm install
Copy-Item .env.example .env
npm run dev
```

*(Optional once MongoDB is running)* Seed reference dataset catalogs:
```powershell
npm run seed
```

### 4. Start React + Vite Frontend (`port 5173`)
```powershell
cd frontend
npm install
Copy-Item .env.example .env
npm run dev
```

---

## Implemented Phase 1 API Endpoints

| Method | Endpoint | Description |
| :--- | :--- | :--- |
| `GET` | `/api/health` | Backend, MongoDB, and FastAPI health status |
| `GET` | `/api/plants` | List & search Ayurvedic/botanical plant catalog |
| `GET` | `/api/plants/:id` | Detailed plant record, safety reviews, and source citations |
| `POST` | `/api/analyze/plant` | Leaf image classification (Top-3 mock predictions in Phase 1) |
| `POST` | `/api/analyze/symptoms` | English/Telugu symptom text analysis (mock classifier in Phase 1) |
| `POST` | `/api/analyze/skin` | Skin-condition image analysis + Grad-CAM metadata (mock in Phase 1) |
| `POST` | `/api/analyze/multimodal` | Combined leaf + symptom + skin analysis via Multi-Agent Orchestrator |
| `POST` | `/api/recommendations` | Source-backed symptom–plant mapping & safety precautions |
| `GET` | `/api/agents` | Metadata & status of all 6 collaborative AI agents |
| `GET` | `/api/history` | Recent analysis records (from MongoDB when connected) |
