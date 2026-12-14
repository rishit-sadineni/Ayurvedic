"""Adapted BioCLIP 2.5 Huge visual head for the 391-species Ayurvedic dataset."""

from __future__ import annotations

import copy
from pathlib import Path
from typing import Any

import torch
import torch.nn as nn
import torch.nn.functional as F


def encode_prefix_tokens(
    visual: nn.Module,
    images: torch.Tensor,
    split_idx: int = 28,
) -> torch.Tensor:
    """Run frozen stem and lower transformer blocks (0..split_idx-1) without gradients."""
    with torch.no_grad():
        x = visual._embeds(images)
        for blk in visual.transformer.resblocks[:split_idx]:
            x = blk(x)
    return x


class AyurvedicAdapterHead(nn.Module):
    """Fine-tunable upper ViT-H/14 blocks + text-initialized cosine classifier."""

    def __init__(
        self,
        resblocks: nn.ModuleList,
        ln_post: nn.Module,
        proj: torch.Tensor,
        init_prototypes: torch.Tensor,
        init_logit_scale: float = 40.0,
        split_idx: int = 28,
    ) -> None:
        super().__init__()
        self.split_idx = split_idx
        self.resblocks = copy.deepcopy(resblocks)
        self.ln_post = copy.deepcopy(ln_post)
        self.proj = nn.Parameter(proj.detach().clone())
        normed_proto = F.normalize(init_prototypes.detach().clone().float(), dim=-1)
        self.class_prototypes = nn.Parameter(normed_proto)
        self.logit_scale = nn.Parameter(
            torch.tensor(float(init_logit_scale), dtype=torch.float32).log()
        )

    def encode_features_from_prefix(self, prefix_tokens: torch.Tensor) -> torch.Tensor:
        x = prefix_tokens
        for blk in self.resblocks:
            x = blk(x)
        x = self.ln_post(x)
        pooled = x[:, 0, :]
        pooled = pooled @ self.proj
        return F.normalize(pooled.float(), dim=-1)

    def forward(self, prefix_tokens: torch.Tensor) -> torch.Tensor:
        feats = self.encode_features_from_prefix(prefix_tokens)
        protos = F.normalize(self.class_prototypes.float(), dim=-1)
        scale = self.logit_scale.exp().clamp(min=1.0, max=100.0)
        return scale * (feats @ protos.T)

    def save_checkpoint(self, path: Path, metadata: dict[str, Any]) -> None:
        path.parent.mkdir(parents=True, exist_ok=True)
        payload = {
            "split_idx": self.split_idx,
            "num_classes": int(self.class_prototypes.shape[0]),
            "embed_dim": int(self.class_prototypes.shape[1]),
            "state_dict": self.state_dict(),
            "metadata": metadata,
        }
        torch.save(payload, path)

    @classmethod
    def from_checkpoint(
        cls,
        checkpoint_path: Path,
        base_visual: nn.Module,
        device: torch.device,
        dtype: torch.dtype,
    ) -> tuple["AyurvedicAdapterHead", dict[str, Any]]:
        ckpt = torch.load(checkpoint_path, map_location="cpu", weights_only=False)
        split_idx = int(ckpt["split_idx"])
        num_classes = int(ckpt["num_classes"])
        embed_dim = int(ckpt["embed_dim"])

        adapter = cls(
            resblocks=base_visual.transformer.resblocks[split_idx:],
            ln_post=base_visual.ln_post,
            proj=base_visual.proj,
            init_prototypes=torch.zeros((num_classes, embed_dim), dtype=torch.float32),
            split_idx=split_idx,
        )
        adapter.load_state_dict(ckpt["state_dict"])
        adapter.to(device=device, dtype=dtype)
        # Keep prototypes and logit_scale in float32 for precise cosine logits.
        adapter.class_prototypes.data = adapter.class_prototypes.data.float()
        adapter.logit_scale.data = adapter.logit_scale.data.float()
        adapter.eval()
        return adapter, ckpt.get("metadata", {})
