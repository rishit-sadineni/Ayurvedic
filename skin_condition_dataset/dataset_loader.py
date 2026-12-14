"""PyTorch Dataset loader for the Skin Condition Image Dataset."""

import json
import os
from typing import Callable, Optional, Tuple

import pandas as pd
from PIL import Image
from torch.utils.data import Dataset


class SkinConditionDataset(Dataset):
    """Loads skin condition images and clinical labels from metadata.csv."""

    def __init__(
        self,
        root_dir: str = ".",
        split: str = "train",
        transform: Optional[Callable] = None,
    ):
        self.root_dir = root_dir
        self.transform = transform

        df = pd.read_csv(os.path.join(root_dir, "metadata.csv"))
        with open(os.path.join(root_dir, "class_to_idx.json"), "r", encoding="utf-8") as f:
            self.class_to_idx = json.load(f)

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
        label = self.class_to_idx[row["condition_id"]]
        return img, label
