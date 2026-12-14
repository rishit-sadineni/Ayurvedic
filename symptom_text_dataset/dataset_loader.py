"""PyTorch Dataset loader for the Structured Symptom Text Dataset."""

import json
import os
from typing import Dict, Optional

import pandas as pd
from torch.utils.data import Dataset


class SymptomTextDataset(Dataset):
    """Loads symptom text records for condition_category, urgency_level, or condition_label classification."""

    def __init__(
        self,
        root_dir: str = ".",
        split: str = "train",
        target_col: str = "condition_category",
        min_samples_per_class: int = 1,
    ):
        self.root_dir = root_dir
        self.target_col = target_col

        meta_path = os.path.join(root_dir, "metadata.csv")
        df = pd.read_csv(meta_path)

        if min_samples_per_class > 1:
            counts = df[target_col].value_counts()
            valid = set(counts[counts >= min_samples_per_class].index)
            df = df[df[target_col].isin(valid)].reset_index(drop=True)

        classes = sorted(df[target_col].astype(str).unique())
        self.label_to_idx: Dict[str, int] = {c: i for i, c in enumerate(classes)}
        self.idx_to_label: Dict[int, str] = {i: c for c, i in self.label_to_idx.items()}

        self.df = df[df["split"] == split].reset_index(drop=True)

    def __len__(self) -> int:
        return len(self.df)

    def __getitem__(self, idx: int) -> dict:
        row = self.df.iloc[idx]
        return {
            "record_id": row["record_id"],
            "text": str(row["original_user_input"]),
            "label": self.label_to_idx[str(row[self.target_col])],
            "symptom_names": str(row["symptom_names"]),
            "urgency_level": str(row["urgency_level"]),
            "red_flags": str(row["red_flags"]),
            "condition_label": str(row["condition_label"]),
        }
