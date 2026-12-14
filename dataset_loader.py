"""PyTorch Dataset loader for the Botanical Medicinal Plant Leaf Dataset."""

import json
import os
from typing import Callable, Optional, Tuple

import pandas as pd
from PIL import Image
from torch.utils.data import Dataset


class BotanicalLeafDataset(Dataset):
    """Loads leaf images and botanical labels from metadata.csv."""

    def __init__(
        self,
        root_dir: str = ".",
        split: str = "train",
        transform: Optional[Callable] = None,
        min_samples_per_class: int = 1,
    ):
        self.root_dir = root_dir
        self.transform = transform

        meta_path = os.path.join(root_dir, "metadata.csv")
        df = pd.read_csv(meta_path)

        if min_samples_per_class > 1:
            counts = df["class_label"].value_counts()
            valid_classes = set(counts[counts >= min_samples_per_class].index)
            df = df[df["class_label"].isin(valid_classes)].reset_index(drop=True)

        class_map_path = os.path.join(root_dir, "class_to_idx.json")
        if os.path.exists(class_map_path) and min_samples_per_class <= 1:
            with open(class_map_path, "r", encoding="utf-8") as f:
                self.class_to_idx = json.load(f)
        else:
            classes = sorted(df["class_label"].unique())
            self.class_to_idx = {c: i for i, c in enumerate(classes)}

        self.idx_to_class = {i: c for c, i in self.class_to_idx.items()}
        self.df = df[df["split"] == split].reset_index(drop=True)

    def __len__(self) -> int:
        return len(self.df)

    def __getitem__(self, idx: int) -> Tuple:
        row = self.df.iloc[idx]
        img_path = os.path.join(self.root_dir, row["image_path"])
        with Image.open(img_path) as im:
            img = im.convert("RGB")
        if self.transform is not None:
            img = self.transform(img)
        label = self.class_to_idx[row["class_label"]]
        return img, label

    def get_botanical_info(self, class_label: str) -> dict:
        """Return botanical details for a predicted class_label."""
        sub = self.df[self.df["class_label"] == class_label]
        if sub.empty:
            meta_df = pd.read_csv(os.path.join(self.root_dir, "species_catalog.csv"))
            sub = meta_df[meta_df["class_label"] == class_label]
        if sub.empty:
            return {"class_label": class_label}
        r = sub.iloc[0]
        return {
            "class_label": class_label,
            "common_name": r.get("common_name", ""),
            "scientific_name": r.get("scientific_name", ""),
            "botanical_family": r.get("botanical_family", ""),
            "leaf_shape": r.get("leaf_shape", ""),
            "leaf_margin": r.get("leaf_margin", ""),
            "leaf_texture": r.get("leaf_texture", ""),
            "medicinal_uses": r.get("medicinal_uses", ""),
        }
