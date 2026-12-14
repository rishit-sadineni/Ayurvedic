"""SQLite connection and initialization helpers for Dataset 4."""

from __future__ import annotations

import os
import sqlite3
from pathlib import Path

from .schema import PLANTS_TABLE_SQL, SYMPTOM_MAPPINGS_TABLE_SQL

PROJECT_ROOT = Path(__file__).resolve().parents[2]
DEFAULT_DB_PATH = Path(
    os.environ.get("DATASET4_DB_PATH", str(PROJECT_ROOT / "data" / "dataset4_demo.sqlite"))
)


def get_connection(db_path: Path | str | None = None) -> sqlite3.Connection:
    """Open a SQLite connection with row factory and foreign keys enabled."""
    target = Path(db_path) if db_path is not None else DEFAULT_DB_PATH
    if str(target) != ":memory:":
        target.parent.mkdir(parents=True, exist_ok=True)
    conn = sqlite3.connect(str(target))
    conn.row_factory = sqlite3.Row
    conn.execute("PRAGMA foreign_keys = ON;")
    return conn


def init_database(db_path: Path | str | None = None) -> Path:
    """Create Dataset 4 tables if they do not exist."""
    target = Path(db_path) if db_path is not None else DEFAULT_DB_PATH
    with get_connection(target) as conn:
        conn.execute(PLANTS_TABLE_SQL)
        conn.execute(SYMPTOM_MAPPINGS_TABLE_SQL)
        conn.commit()
    return target
