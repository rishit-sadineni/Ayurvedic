"""Core inference engine for BioCLIP 2.5 Huge (imageomics/bioclip-2.5-vith14)."""

from __future__ import annotations

import hashlib
import json
import os
import threading
import time
import uuid
from collections import OrderedDict
from pathlib import Path
from typing import Any

import numpy as np
import open_clip
import torch
from huggingface_hub import snapshot_download
from PIL import Image, ImageOps

from ayurvedic_adapter import AyurvedicAdapterHead, encode_prefix_tokens

REPO_ID = "imageomics/bioclip-2.5-vith14"
MODEL_ID = f"hf-hub:{REPO_ID}"
DEFAULT_AYURVEDIC_CKPT = Path(__file__).resolve().parent / "models" / "bioclip25_ayurvedic_391.pt"


def _open_rgb_image(source: Image.Image | str | Path) -> Image.Image:
    """Load an image, normalize EXIF orientation, and convert to RGB."""
    if isinstance(source, Image.Image):
        img = source
    else:
        img = Image.open(source)
    img = ImageOps.exif_transpose(img)
    if img.mode != "RGB":
        img = img.convert("RGB")
    return img


class BioCLIP25Engine:
    """Thread-safe wrapper around BioCLIP 2.5 Huge (ViT-H/14) via OpenCLIP."""

    def __init__(self, max_text_cache: int = 256) -> None:
        self._lock = threading.RLock()
        self._model = None
        self._preprocess = None
        self._tokenizer = None
        self._device = torch.device("cuda" if torch.cuda.is_available() else "cpu")
        self._dtype = (
            torch.bfloat16
            if self._device.type == "cuda" and torch.cuda.is_bf16_supported()
            else torch.float32
        )
        self._load_time_sec: float | None = None
        self._cache_path: str | None = None
        self._text_cache: OrderedDict[tuple[str, ...], torch.Tensor] = OrderedDict()
        self._max_text_cache = max_text_cache
        self._ayurvedic_adapter: AyurvedicAdapterHead | None = None
        self._ayurvedic_meta: dict[str, Any] = {}

    @property
    def is_loaded(self) -> bool:
        return self._model is not None

    def ensure_loaded(self) -> None:
        """Load BioCLIP 2.5 Huge onto GPU/CPU if not already loaded."""
        if self._model is not None:
            return
        with self._lock:
            if self._model is not None:
                return
            t0 = time.perf_counter()

            # Prefer local Hugging Face cache when already downloaded so startup works offline.
            try:
                self._cache_path = snapshot_download(REPO_ID, local_files_only=True)
                os.environ.setdefault("HF_HUB_OFFLINE", "1")
            except Exception:
                self._cache_path = None

            model, _, preprocess_val = open_clip.create_model_and_transforms(MODEL_ID)
            tokenizer = open_clip.get_tokenizer(MODEL_ID)

            model = model.to(device=self._device, dtype=self._dtype)
            model.eval()

            self._model = model
            self._preprocess = preprocess_val
            self._tokenizer = tokenizer
            self._load_time_sec = round(time.perf_counter() - t0, 2)

    def get_status(self) -> dict[str, Any]:
        """Return model metadata, cache location, and GPU/VRAM status."""
        gpu_name = (
            torch.cuda.get_device_name(0) if torch.cuda.is_available() else "CPU only"
        )
        vram_allocated_mb = (
            round(torch.cuda.memory_allocated(0) / (1024 ** 2), 1)
            if torch.cuda.is_available()
            else 0.0
        )
        vram_total_mb = (
            round(torch.cuda.get_device_properties(0).total_memory / (1024 ** 2), 1)
            if torch.cuda.is_available()
            else 0.0
        )
        cache_ready = False
        cache_path = self._cache_path
        if cache_path is None:
            try:
                cache_path = snapshot_download(REPO_ID, local_files_only=True)
                cache_ready = True
            except Exception:
                cache_ready = False
        else:
            cache_ready = True

        param_count = (
            sum(p.numel() for p in self._model.parameters())
            if self._model is not None
            else None
        )
        return {
            "model_name": "BioCLIP 2.5 Huge",
            "repo_id": REPO_ID,
            "backbone": "ViT-H/14 (224x224, embed_dim=1024)",
            "loaded": self.is_loaded,
            "cached_locally": cache_ready,
            "cache_path": cache_path,
            "device": str(self._device),
            "dtype": str(self._dtype).replace("torch.", ""),
            "gpu_name": gpu_name,
            "vram_allocated_mb": vram_allocated_mb,
            "vram_total_mb": vram_total_mb,
            "load_time_sec": self._load_time_sec,
            "parameters": param_count,
            "ayurvedic_model_available": DEFAULT_AYURVEDIC_CKPT.exists(),
            "ayurvedic_model_loaded": self._ayurvedic_adapter is not None,
        }

    def ensure_ayurvedic_loaded(self, ckpt_path: Path = DEFAULT_AYURVEDIC_CKPT) -> None:
        """Load fine-tuned 391-species Ayurvedic adapter sharing the base stem & blocks 0..27."""
        self.ensure_loaded()
        if self._ayurvedic_adapter is not None:
            return
        with self._lock:
            if self._ayurvedic_adapter is not None:
                return
            if not ckpt_path.exists():
                raise FileNotFoundError(
                    f"Fine-tuned Ayurvedic checkpoint not found at {ckpt_path}."
                )
            adapter, meta = AyurvedicAdapterHead.from_checkpoint(
                ckpt_path, self._model.visual, self._device, self._dtype
            )
            self._ayurvedic_adapter = adapter
            self._ayurvedic_meta = meta

    def get_ayurvedic_report(self) -> dict[str, Any] | None:
        report_path = DEFAULT_AYURVEDIC_CKPT.parent / "ayurvedic_training_report.json"
        if report_path.exists():
            return json.loads(report_path.read_text(encoding="utf-8"))
        return self._ayurvedic_meta.get("training_report")

    def classify_ayurvedic(
        self,
        image: Image.Image | str | Path,
        top_k: int = 5,
    ) -> dict[str, Any]:
        """Classify an image using the fine-tuned BioCLIP 2.5 Huge 391-species Ayurvedic model."""
        self.ensure_ayurvedic_loaded()
        t0 = time.perf_counter()
        img = _open_rgb_image(image)
        tensor = self._preprocess(img).unsqueeze(0).to(device=self._device, dtype=self._dtype)

        with self._lock, torch.no_grad():
            prefix = encode_prefix_tokens(
                self._model.visual, tensor, split_idx=self._ayurvedic_adapter.split_idx
            )
            with torch.amp.autocast(
                "cuda", dtype=self._dtype, enabled=(self._device.type == "cuda")
            ):
                logits = self._ayurvedic_adapter(prefix).float()
            probs = logits.softmax(dim=-1)[0].cpu().numpy()

        top_indices = np.argsort(probs)[::-1][:top_k]
        catalog = self._ayurvedic_meta.get("catalog", [])
        predictions = []
        for idx in top_indices.tolist():
            info = catalog[idx] if idx < len(catalog) else {}
            predictions.append(
                {
                    "class_id": idx,
                    "class_label": info.get("class_label", f"class_{idx}"),
                    "scientific_name": info.get("scientific_name", ""),
                    "common_name": info.get("common_name", ""),
                    "botanical_family": info.get("botanical_family", ""),
                    "leaf_shape": info.get("leaf_shape", ""),
                    "leaf_margin": info.get("leaf_margin", ""),
                    "leaf_texture": info.get("leaf_texture", ""),
                    "medicinal_uses": info.get("medicinal_uses", ""),
                    "probability": float(probs[idx]),
                }
            )

        return {
            "predictions": predictions,
            "num_species": len(catalog) or int(probs.shape[0]),
            "inference_ms": round((time.perf_counter() - t0) * 1000, 1),
            "image_size": list(img.size),
        }

    def _encode_image_tensor(self, image: Image.Image) -> torch.Tensor:
        self.ensure_loaded()
        img = _open_rgb_image(image)
        tensor = self._preprocess(img).unsqueeze(0).to(device=self._device, dtype=self._dtype)
        with self._lock, torch.no_grad():
            features = self._model.encode_image(tensor).float()
            features = features / features.norm(dim=-1, keepdim=True)
        return features

    def _encode_text_prompts(self, prompts: list[str]) -> torch.Tensor:
        self.ensure_loaded()
        key = tuple(prompts)
        with self._lock:
            cached = self._text_cache.get(key)
            if cached is not None:
                self._text_cache.move_to_end(key)
                return cached

            tokens = self._tokenizer(prompts).to(self._device)
            with torch.no_grad():
                features = self._model.encode_text(tokens).float()
                features = features / features.norm(dim=-1, keepdim=True)
            features_f32 = features

            self._text_cache[key] = features_f32
            if len(self._text_cache) > self._max_text_cache:
                self._text_cache.popitem(last=False)
            return features_f32

    def encode_image(self, image: Image.Image | str | Path) -> list[float]:
        """Return a 1024-d L2-normalized image embedding."""
        img = _open_rgb_image(image)
        feats = self._encode_image_tensor(img)
        return feats[0].cpu().tolist()

    def classify_zero_shot(
        self,
        image: Image.Image | str | Path,
        labels: list[str],
        template: str = "{label}",
        top_k: int | None = None,
        temperature_scale: float | None = None,
    ) -> dict[str, Any]:
        """Classify an image against candidate text labels."""
        cleaned_labels = [lbl.strip() for lbl in labels if lbl and lbl.strip()]
        if not cleaned_labels:
            raise ValueError("At least one non-empty candidate label is required.")

        t0 = time.perf_counter()
        img = _open_rgb_image(image)
        prompts = [
            template.format(label=lbl) if "{label}" in template else f"{template} {lbl}".strip()
            for lbl in cleaned_labels
        ]

        img_features = self._encode_image_tensor(img)
        text_features = self._encode_text_prompts(prompts)

        with self._lock:
            scale = (
                float(temperature_scale)
                if temperature_scale is not None
                else float(self._model.logit_scale.exp().clamp(max=100.0).item())
            )

        similarities = (img_features @ text_features.T)[0]
        probs = (scale * similarities).softmax(dim=-1)

        results = []
        for idx, label in enumerate(cleaned_labels):
            results.append(
                {
                    "label": label,
                    "prompt": prompts[idx],
                    "probability": float(probs[idx].item()),
                    "cosine_similarity": float(similarities[idx].item()),
                }
            )
        results.sort(key=lambda r: r["probability"], reverse=True)
        if top_k is not None and top_k > 0:
            results = results[:top_k]

        return {
            "predictions": results,
            "logit_scale": round(scale, 2),
            "inference_ms": round((time.perf_counter() - t0) * 1000, 1),
            "image_size": list(img.size),
        }

    def compare_images(
        self,
        image_a: Image.Image | str | Path,
        image_b: Image.Image | str | Path,
    ) -> dict[str, Any]:
        """Compute BioCLIP 2.5 Huge visual cosine similarity between two images."""
        t0 = time.perf_counter()
        feat_a = self._encode_image_tensor(_open_rgb_image(image_a))
        feat_b = self._encode_image_tensor(_open_rgb_image(image_b))
        sim = float((feat_a @ feat_b.T)[0, 0].clamp(-1.0, 1.0).item())
        return {
            "cosine_similarity": round(sim, 6),
            "similarity_percent": round(max(0.0, sim) * 100.0, 2),
            "inference_ms": round((time.perf_counter() - t0) * 1000, 1),
        }


class FewShotLibrary:
    """Persistent few-shot reference image library powered by BioCLIP 2.5 Huge embeddings."""

    def __init__(self, root_dir: Path, engine: BioCLIP25Engine) -> None:
        self.root_dir = Path(root_dir)
        self.images_dir = self.root_dir / "images"
        self.meta_file = self.root_dir / "metadata.json"
        self.emb_file = self.root_dir / "embeddings.npy"
        self.engine = engine
        self._lock = threading.RLock()
        self.root_dir.mkdir(parents=True, exist_ok=True)
        self.images_dir.mkdir(parents=True, exist_ok=True)
        self._items: list[dict[str, Any]] = []
        self._embeddings: np.ndarray = np.zeros((0, 1024), dtype=np.float32)
        self._load()

    def _load(self) -> None:
        with self._lock:
            if self.meta_file.exists():
                self._items = json.loads(self.meta_file.read_text(encoding="utf-8"))
            else:
                self._items = []
            if self.emb_file.exists() and len(self._items) > 0:
                self._embeddings = np.load(self.emb_file).astype(np.float32)
            else:
                self._embeddings = np.zeros((0, 1024), dtype=np.float32)

    def _save(self) -> None:
        self.meta_file.write_text(
            json.dumps(self._items, indent=2, ensure_ascii=False), encoding="utf-8"
        )
        np.save(self.emb_file, self._embeddings)

    def list_items(self) -> list[dict[str, Any]]:
        with self._lock:
            return list(self._items)

    def add_item(
        self, image: Image.Image, label: str, filename: str = "sample.jpg"
    ) -> dict[str, Any]:
        clean_label = label.strip()
        if not clean_label:
            raise ValueError("Reference label cannot be empty.")

        rgb_img = _open_rgb_image(image)
        emb = np.array(self.engine.encode_image(rgb_img), dtype=np.float32)

        item_id = uuid.uuid4().hex[:12]
        safe_ext = Path(filename).suffix.lower()
        if safe_ext not in {".jpg", ".jpeg", ".png", ".webp", ".bmp"}:
            safe_ext = ".jpg"
        saved_name = f"{item_id}{safe_ext}"
        thumb = rgb_img.copy()
        thumb.thumbnail((512, 512))
        thumb.save(self.images_dir / saved_name, quality=90)

        digest = hashlib.sha256(emb.tobytes()).hexdigest()[:10]
        record = {
            "id": item_id,
            "label": clean_label,
            "image_file": saved_name,
            "original_name": Path(filename).name,
            "embedding_hash": digest,
            "created_at": time.strftime("%Y-%m-%d %H:%M:%S"),
        }

        with self._lock:
            self._items.append(record)
            if self._embeddings.shape[0] == 0:
                self._embeddings = emb.reshape(1, -1)
            else:
                self._embeddings = np.vstack([self._embeddings, emb.reshape(1, -1)])
            self._save()

        return record

    def delete_item(self, item_id: str) -> bool:
        with self._lock:
            idx = next((i for i, it in enumerate(self._items) if it["id"] == item_id), None)
            if idx is None:
                return False
            removed = self._items.pop(idx)
            img_path = self.images_dir / removed["image_file"]
            if img_path.exists():
                img_path.unlink(missing_ok=True)
            if self._embeddings.shape[0] > 0:
                self._embeddings = np.delete(self._embeddings, idx, axis=0)
            self._save()
            return True

    def classify(self, query_image: Image.Image, top_k: int = 5) -> dict[str, Any]:
        with self._lock:
            if len(self._items) == 0:
                raise ValueError(
                    "Reference library is empty. Add labeled reference photos first."
                )
            items_snapshot = list(self._items)
            emb_snapshot = self._embeddings.copy()

        t0 = time.perf_counter()
        query_emb = np.array(self.engine.encode_image(query_image), dtype=np.float32)
        sims = emb_snapshot @ query_emb

        # Aggregate per label: max similarity and mean centroid similarity.
        by_label: dict[str, list[tuple[float, dict[str, Any]]]] = {}
        for sim, item in zip(sims.tolist(), items_snapshot):
            by_label.setdefault(item["label"], []).append((sim, item))

        class_scores = []
        raw_logits = []
        for label, entries in by_label.items():
            entries.sort(key=lambda x: x[0], reverse=True)
            best_sim, best_item = entries[0]
            mean_sim = float(np.mean([s for s, _ in entries]))
            # Combine centroid & nearest-neighbor similarity for stable few-shot scoring.
            combined_sim = 0.6 * best_sim + 0.4 * mean_sim
            raw_logits.append(combined_sim)
            class_scores.append(
                {
                    "label": label,
                    "sample_count": len(entries),
                    "best_similarity": round(best_sim, 4),
                    "mean_similarity": round(mean_sim, 4),
                    "combined_similarity": round(combined_sim, 4),
                    "best_match_image": best_item["image_file"],
                }
            )

        logits_arr = np.array(raw_logits, dtype=np.float32) * 25.0
        logits_arr -= np.max(logits_arr)
        probs = np.exp(logits_arr) / np.sum(np.exp(logits_arr))
        for row, prob in zip(class_scores, probs.tolist()):
            row["probability"] = float(prob)

        class_scores.sort(key=lambda x: x["combined_similarity"], reverse=True)
        nearest_samples = sorted(
            [
                {
                    "id": item["id"],
                    "label": item["label"],
                    "image_file": item["image_file"],
                    "similarity": round(float(sim), 4),
                }
                for sim, item in zip(sims.tolist(), items_snapshot)
            ],
            key=lambda x: x["similarity"],
            reverse=True,
        )[:top_k]

        return {
            "predictions": class_scores[:top_k],
            "nearest_samples": nearest_samples,
            "inference_ms": round((time.perf_counter() - t0) * 1000, 1),
        }
