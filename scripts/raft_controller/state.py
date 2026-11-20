"""Transactional campaign state and process-scoped exclusive leases."""

import fcntl
import hashlib
import json
import os
import sqlite3
import time
from collections.abc import Iterator
from contextlib import contextmanager
from pathlib import Path
from typing import Any
from urllib.parse import urlparse

from . import ControllerError


def model_lock_path(url: str) -> Path:
    """Use one host-wide lease for equivalent loopback endpoint spellings."""
    parsed = urlparse(url)
    host = parsed.hostname or ""
    if host in {"localhost", "::1"}:
        host = "127.0.0.1"
    endpoint = f"{parsed.scheme}://{host}:{parsed.port or (443 if parsed.scheme == 'https' else 80)}"
    key = hashlib.sha256(endpoint.encode()).hexdigest()[:24]
    return Path(os.environ.get("TMPDIR", "/tmp")) / f"raft-model-{key}.lock"


def atomic_json(path: Path, value: Any) -> None:
    """Replace a JSON checkpoint atomically on the same filesystem."""
    path.parent.mkdir(parents=True, exist_ok=True)
    temporary = path.with_suffix(path.suffix + ".tmp")
    temporary.write_text(json.dumps(value, indent=2) + "\n")
    temporary.replace(path)


@contextmanager
def lease(path: Path) -> Iterator[int]:
    """Hold an exclusive advisory lease, released by the OS after a crash."""
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("a+") as handle:
        try:
            fcntl.flock(handle, fcntl.LOCK_EX | fcntl.LOCK_NB)
        except BlockingIOError as exc:
            raise ControllerError(f"Another controller holds {path}") from exc
        try:
            yield handle.fileno()
        finally:
            fcntl.flock(handle, fcntl.LOCK_UN)


class State:
    """SQLite journal; task completion is separate from discovered metadata."""

    def __init__(self, directory: Path) -> None:
        directory.mkdir(parents=True, exist_ok=True)
        self.directory = directory
        self.db = sqlite3.connect(directory / "state.sqlite3", timeout=10)
        self.db.row_factory = sqlite3.Row
        self.db.executescript("""
            PRAGMA journal_mode=WAL;
            CREATE TABLE IF NOT EXISTS runs (
                id TEXT PRIMARY KEY, manifest TEXT NOT NULL, status TEXT NOT NULL,
                started REAL NOT NULL, deadline REAL NOT NULL, sessions INTEGER DEFAULT 0);
            CREATE TABLE IF NOT EXISTS tasks (
                run_id TEXT, id TEXT, phase TEXT NOT NULL, failures INTEGER DEFAULT 0,
                handoff TEXT DEFAULT '', reviewed TEXT DEFAULT '', verified TEXT DEFAULT '',
                PRIMARY KEY(run_id,id));
            CREATE TABLE IF NOT EXISTS sessions (
                id TEXT PRIMARY KEY, run_id TEXT, task_id TEXT, role TEXT, phase TEXT,
                status TEXT, prompt_hash TEXT, profile_hash TEXT, snapshot TEXT,
                pid INTEGER, usage INTEGER, started REAL, finished REAL);
            CREATE TABLE IF NOT EXISTS events (
                seq INTEGER PRIMARY KEY AUTOINCREMENT, run_id TEXT, at REAL,
                kind TEXT, data TEXT);
            CREATE TABLE IF NOT EXISTS evidence (
                run_id TEXT, task_id TEXT, snapshot TEXT, command TEXT,
                exit_code INTEGER, log TEXT, test_count INTEGER);
        """)
        if "harness_id" not in {
            row[1] for row in self.db.execute("PRAGMA table_info(sessions)")
        }:
            with self.db:
                self.db.execute("ALTER TABLE sessions ADD COLUMN harness_id TEXT")

    def event(self, run_id: str, kind: str, data: Any) -> None:
        """Persist a structured event immediately."""
        with self.db:
            self.db.execute(
                "INSERT INTO events(run_id,at,kind,data) VALUES (?,?,?,?)",
                (run_id, time.time(), kind, json.dumps(data)),
            )

    def rows(self, table: str) -> list[dict[str, Any]]:
        """Return dashboard-safe rows from a fixed set of tables."""
        if table not in {"runs", "tasks", "sessions", "events", "evidence"}:
            raise ControllerError("Unknown state table")
        order = {
            "runs": "started,id",
            "tasks": "run_id,id",
            "sessions": "started,id",
            "events": "seq",
            "evidence": "rowid",
        }[table]
        return [
            dict(row)
            for row in self.db.execute(f"SELECT * FROM {table} ORDER BY {order}")
        ]

    def close(self) -> None:
        """Release the SQLite connection."""
        self.db.close()
