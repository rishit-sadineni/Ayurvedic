"""Export BioCLIP 2.5 Huge (base visual + fine-tuned Ayurvedic 391-species head + text encoder) to ONNX."""

from __future__ import annotations

import json
import os
import shutil
import tempfile
from pathlib import Path

import numpy as np
import onnx
import onnxruntime as ort
import open_clip
import torch
import torch.nn as nn
import torch.nn.functional as F
from huggingface_hub import snapshot_download

from ayurvedic_adapter import AyurvedicAdapterHead

REPO_ID = "imageomics/bioclip-2.5-vith14"
MODEL_ID = f"hf-hub:{REPO_ID}"


class DualBioCLIPVisualONNX(nn.Module):
    """Single shared ViT-H/14 backbone producing both base and fine-tuned Ayurvedic outputs."""

    def __init__(self, base_visual: nn.Module, adapter: AyurvedicAdapterHead) -> None:
        super().__init__()
        self.base_visual = base_visual
        self.adapter = adapter
        self.split_idx = adapter.split_idx

    def forward(self, pixel_values: torch.Tensor):
        x = self.base_visual._embeds(pixel_values)
        for blk in self.base_visual.transformer.resblocks[: self.split_idx]:
            x = blk(x)

        # Branch A: pristine BioCLIP 2.5 Huge upper blocks
        xb = x
        for blk in self.base_visual.transformer.resblocks[self.split_idx :]:
            xb = blk(xb)
        pooled_b, _ = self.base_visual._pool(xb)
        if self.base_visual.proj is not None:
            pooled_b = pooled_b @ self.base_visual.proj
        base_embedding = F.normalize(pooled_b, dim=-1)

        # Branch B: fine-tuned Ayurvedic 391-species upper blocks + cosine logits
        ayur_embedding = self.adapter.encode_features_from_prefix(x)
        protos = F.normalize(self.adapter.class_prototypes.float(), dim=-1)
        scale = self.adapter.logit_scale.exp().clamp(min=1.0, max=100.0)
        ayurvedic_logits = scale * (ayur_embedding @ protos.T)

        return base_embedding, ayur_embedding, ayurvedic_logits


class BioCLIPTextONNX(nn.Module):
    """BioCLIP 2.5 Huge text encoder returning L2-normalized 1024-d embeddings."""

    def __init__(self, model: nn.Module) -> None:
        super().__init__()
        self.model = model

    def forward(self, input_ids: torch.Tensor) -> torch.Tensor:
        feats = self.model.encode_text(input_ids)
        return F.normalize(feats, dim=-1)


def _export_packed_onnx(
    module: nn.Module,
    dummy_input: tuple,
    final_onnx_path: Path,
    input_names: list[str],
    output_names: list[str],
    dynamic_axes: dict,
) -> None:
    """Export an ONNX model and pack all external weights into a single .onnx.data file."""
    with tempfile.TemporaryDirectory() as tmpdir:
        tmp_onnx = Path(tmpdir) / final_onnx_path.name
        torch.onnx.export(
            module,
            dummy_input,
            str(tmp_onnx),
            input_names=input_names,
            output_names=output_names,
            dynamic_axes=dynamic_axes,
            opset_version=17,
            dynamo=False,
        )
        proto = onnx.load(str(tmp_onnx), load_external_data=True)
        data_name = f"{final_onnx_path.name}.data"
        onnx.save_model(
            proto,
            str(final_onnx_path),
            save_as_external_data=True,
            all_tensors_to_one_file=True,
            location=data_name,
            size_threshold=1024,
        )


def main() -> None:
    base = Path(__file__).resolve().parent
    ckpt_path = base / "models" / "bioclip25_ayurvedic_391.pt"
    out_dir = base / "models" / "onnx"
    out_dir.mkdir(parents=True, exist_ok=True)
    # Remove only stale BioCLIP exports while preserving companion models (e.g. plant_domain_detector.onnx)
    for stale in out_dir.glob("bioclip25_*"):
        stale.unlink(missing_ok=True)
    for fname in ["vocab.json", "merges.txt", "ayurvedic_metadata.json"]:
        (out_dir / fname).unlink(missing_ok=True)

    try:
        snapshot_download(REPO_ID, local_files_only=True)
        os.environ.setdefault("HF_HUB_OFFLINE", "1")
    except Exception:
        pass

    device = torch.device("cpu")
    model, _, _ = open_clip.create_model_and_transforms(MODEL_ID)
    tokenizer = open_clip.get_tokenizer(MODEL_ID)
    model = model.to(device=device, dtype=torch.float32).eval()

    adapter, meta = AyurvedicAdapterHead.from_checkpoint(
        ckpt_path, model.visual, device=device, dtype=torch.float32
    )

    # 1. Export Visual Model
    visual_wrapper = DualBioCLIPVisualONNX(model.visual, adapter).eval()
    dummy_img = torch.randn(1, 3, 224, 224, dtype=torch.float32)
    with torch.no_grad():
        pt_base, pt_ayur, pt_logits = visual_wrapper(dummy_img)

    visual_onnx = out_dir / "bioclip25_visual.onnx"
    print("Exporting packed visual ONNX...")
    _export_packed_onnx(
        visual_wrapper,
        (dummy_img,),
        visual_onnx,
        input_names=["pixel_values"],
        output_names=["base_embedding", "ayurvedic_embedding", "ayurvedic_logits"],
        dynamic_axes={
            "pixel_values": {0: "batch"},
            "base_embedding": {0: "batch"},
            "ayurvedic_embedding": {0: "batch"},
            "ayurvedic_logits": {0: "batch"},
        },
    )

    # 2. Export Text Model
    text_wrapper = BioCLIPTextONNX(model).eval()
    dummy_ids = tokenizer(["a botanical photo of Azadirachta indica (Neem)"])
    with torch.no_grad():
        pt_text = text_wrapper(dummy_ids)

    text_onnx = out_dir / "bioclip25_text.onnx"
    print("Exporting packed text ONNX...")
    _export_packed_onnx(
        text_wrapper,
        (dummy_ids,),
        text_onnx,
        input_names=["input_ids"],
        output_names=["text_embedding"],
        dynamic_axes={
            "input_ids": {0: "batch"},
            "text_embedding": {0: "batch"},
        },
    )

    # 3. Export exact OpenCLIP SimpleTokenizer vocabulary & BPE merges
    (out_dir / "vocab.json").write_text(
        json.dumps(tokenizer.encoder, ensure_ascii=False), encoding="utf-8"
    )
    ordered_merges = [
        f"{pair[0]} {pair[1]}"
        for pair, _rank in sorted(tokenizer.bpe_ranks.items(), key=lambda kv: kv[1])
    ]
    (out_dir / "merges.txt").write_text(
        "#version: 0.2\n" + "\n".join(ordered_merges) + "\n", encoding="utf-8"
    )

    # 4. Copy ONNX Runtime DLLs (with DirectML GPU support)
    ort_capi = Path(ort.__file__).parent / "capi"
    for dll in ["onnxruntime.dll", "DirectML.dll", "onnxruntime_providers_shared.dll"]:
        dll_src = ort_capi / dll
        if dll_src.exists():
            shutil.copy2(dll_src, out_dir / dll)

    meta_out = {
        "base_model": REPO_ID,
        "dataset_repo": meta.get("dataset_repo", "rishit-sadineni/Ayurvedic"),
        "num_classes": len(meta.get("catalog", [])),
        "base_logit_scale": float(model.logit_scale.exp().clamp(max=100.0).item()),
        "image_size": 224,
        "context_length": 77,
        "mean": [0.48145466, 0.4578275, 0.40821073],
        "std": [0.26862954, 0.26130258, 0.27577711],
        "catalog": meta.get("catalog", []),
    }
    (out_dir / "ayurvedic_metadata.json").write_text(
        json.dumps(meta_out, indent=2), encoding="utf-8"
    )

    # 5. Numerical verification in ONNX Runtime
    print("Verifying ONNX outputs vs PyTorch...")
    sess_v = ort.InferenceSession(str(visual_onnx), providers=["CPUExecutionProvider"])
    ort_base, ort_ayur, ort_logits = sess_v.run(
        None, {"pixel_values": dummy_img.numpy()}
    )
    diff_base = float(np.max(np.abs(pt_base.numpy() - ort_base)))
    diff_ayur = float(np.max(np.abs(pt_ayur.numpy() - ort_ayur)))
    diff_logits = float(np.max(np.abs(pt_logits.numpy() - ort_logits)))

    sess_t = ort.InferenceSession(str(text_onnx), providers=["CPUExecutionProvider"])
    (ort_text,) = sess_t.run(None, {"input_ids": dummy_ids.numpy()})
    diff_text = float(np.max(np.abs(pt_text.numpy() - ort_text)))

    print(
        f"ONNX parity max_abs_diff -> base_emb: {diff_base:.6f}, ayur_emb: {diff_ayur:.6f}, logits: {diff_logits:.5f}, text_emb: {diff_text:.6f}"
    )
    print("Exported files:")
    for f in sorted(out_dir.iterdir()):
        print(f"  {f.name}: {round(f.stat().st_size / 1e6, 2)} MB")


if __name__ == "__main__":
    main()
