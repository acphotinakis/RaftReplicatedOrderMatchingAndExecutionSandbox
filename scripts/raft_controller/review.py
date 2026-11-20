"""Task-scoped review artifacts with explicit inventories of excluded changes."""

import difflib
import fnmatch
import hashlib
import re
from collections.abc import Iterable
from pathlib import Path
from typing import Any

from . import ControllerError
from .catalog import Task
from .state import atomic_json


def task_scope(repo: Path, task: Task, supporting: Iterable[str] = ()) -> list[str]:
    """Resolve declared deliverables and explicitly authorized supporting paths."""
    content = (task.directory / "TASK.md").read_text()
    paths = re.findall(r"^- `([^`]+)`\s*$", content, re.MULTILINE)
    package = str(task.directory.relative_to(repo))
    paths += [f"{package}/{name}" for name in ("TASK.md", "PLAN.md", "REPORT.md")]
    paths += list(supporting)
    if "Cargo.toml" in paths:
        paths.append("Cargo.lock")
    for name in paths:
        path = Path(name)
        if not name or path.is_absolute() or ".." in path.parts or name.startswith("."):
            raise ControllerError(f"Unsafe review scope path: {name}")
    return sorted(set(paths))


def in_scope(name: str, scope: Iterable[str]) -> bool:
    """Match declared files, directory trees and explicit glob patterns."""
    return any(
        fnmatch.fnmatchcase(name, item + "**" if item.endswith("/") else item)
        for item in scope
    )


def write_review(
    repo: Path,
    task: Task,
    baseline: Path,
    output: Path,
    current_paths: Iterable[str],
    identity: str,
    supporting: Iterable[str] = (),
) -> dict[str, Any]:
    """Write only task-scoped diff contents; retain excluded filenames and hashes."""
    scope = task_scope(repo, task, supporting)
    previous = {
        str(path.relative_to(baseline))
        for path in baseline.rglob("*")
        if path.is_file()
    }
    included: list[dict[str, Any]] = []
    excluded: list[dict[str, Any]] = []
    combined: list[str] = []
    patch_directory = output / "patches"
    patch_directory.mkdir(parents=True, exist_ok=True)
    for name in sorted(previous | set(current_paths)):
        if name.startswith("docs/milestones/") and "/evidence/" in name:
            continue
        if Path(name).is_absolute() or ".." in Path(name).parts:
            raise ControllerError("Unsafe review artifact path")
        old, new = baseline / name, repo / name
        if old.is_symlink() or new.is_symlink():
            raise ControllerError(f"Unsupported review symlink: {name}")
        before = old.read_bytes() if old.is_file() else b""
        after = new.read_bytes() if new.is_file() else b""
        # An empty added/deleted file is still an observable change.
        if before == after and old.is_file() == new.is_file():
            continue
        row: dict[str, Any] = {
            "path": name,
            "before": hashlib.sha256(before).hexdigest() if old.is_file() else None,
            "after": hashlib.sha256(after).hexdigest() if new.is_file() else None,
        }
        if not in_scope(name, scope):
            excluded.append(row)
            continue
        patch = "".join(
            difflib.unified_diff(
                before.decode(errors="replace").splitlines(True),
                after.decode(errors="replace").splitlines(True),
                fromfile="a/" + name,
                tofile="b/" + name,
            )
        )
        patch_path = patch_directory / (
            hashlib.sha256(name.encode()).hexdigest()[:24] + ".diff"
        )
        patch_path.write_text(patch)
        row.update(patch=str(patch_path), bytes=len(patch.encode()))
        included.append(row)
        combined.append(patch)
    (output / "review.diff").write_text("".join(combined))
    manifest = {
        "task_id": task.id,
        "source_snapshot": identity,
        "scope": scope,
        "files": included,
        "outside_scope": excluded,
        "outside_scope_policy": "Inventory only. These historical changes are not attributed to this task. Request explicit supporting_paths to expand review scope.",
    }
    atomic_json(output / "review.json", manifest)
    return manifest
