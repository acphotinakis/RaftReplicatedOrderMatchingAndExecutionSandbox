"""Read milestone contracts without treating documentation as acceptance."""

import hashlib
import re
import subprocess
from dataclasses import dataclass
from pathlib import Path

from . import ControllerError


@dataclass(frozen=True)
class Task:
    """A discovered contract and its expanded supplier dependencies."""

    id: str
    directory: Path
    dependencies: tuple[str, ...]
    declared_state: str
    report_exists: bool


def git(repo: Path, *args: str) -> str:
    """Run a read-only git query with a bounded timeout."""
    result = subprocess.run(
        ["git", "-C", str(repo), *args],
        capture_output=True,
        text=True,
        timeout=30,
        check=False,
    )
    if result.returncode:
        raise ControllerError(result.stderr.strip() or "git query failed")
    return result.stdout


def scan(repo: Path) -> dict[str, Task]:
    """Discover contracts, expand milestone dependencies and reject malformed DAGs."""
    raw: dict[str, tuple[Path, str, str]] = {}
    for path in sorted((repo / "docs/milestones").glob("m*/tasks/*/TASK.md")):
        content = path.read_text()
        match = re.search(r"^# (m\d{2}-t\d{2}):", content, re.MULTILINE)
        deps = re.search(r"^- Dependencies:\s*(.+)$", content, re.MULTILINE)
        state = re.search(r"^- State:\s*(.+)$", content, re.MULTILINE)
        if (
            not match
            or not deps
            or not state
            or not path.with_name("PLAN.md").is_file()
        ):
            raise ControllerError(f"Incomplete TASK/PLAN metadata: {path}")
        task_id = match[1]
        if task_id in raw or not path.parent.name.startswith(task_id + "-"):
            raise ControllerError(f"Duplicate or mismatched task ID: {task_id}")
        task_map = path.parents[2] / "TASK-MAP.md"
        rows = [
            line
            for line in task_map.read_text().splitlines()
            if re.match(r"\|\s*\[" + re.escape(task_id) + r"\]", line)
        ]
        if len(rows) != 1:
            raise ControllerError(f"Missing/duplicate map row: {task_id}")
        map_deps = set(re.findall(r"m\d{2}(?:-t\d{2})?", rows[0].split("|")[4]))
        task_deps = set(re.findall(r"m\d{2}(?:-t\d{2})?", deps[1]))
        if map_deps != task_deps:
            raise ControllerError(f"TASK/map dependency disagreement: {task_id}")
        raw[task_id] = (path.parent, deps[1], state[1])
    if not raw:
        raise ControllerError("No milestone tasks found")
    tasks: dict[str, Task] = {}
    for task_id, (directory, dependencies_text, state_text) in raw.items():
        expanded: set[str] = set()
        for dep in re.findall(r"m\d{2}(?:-t\d{2})?", dependencies_text):
            matches = [key for key in raw if key == dep or key.startswith(dep + "-")]
            if not matches:
                raise ControllerError(f"Unknown dependency {dep} in {task_id}")
            expanded.update(matches)
        tasks[task_id] = Task(
            task_id,
            directory,
            tuple(sorted(expanded)),
            state_text,
            (directory / "REPORT.md").is_file(),
        )
    visiting: set[str] = set()
    visited: set[str] = set()

    def visit(key: str) -> None:
        if key in visiting:
            raise ControllerError(f"Dependency cycle at {key}")
        if key in visited:
            return
        visiting.add(key)
        for dep in tasks[key].dependencies:
            visit(dep)
        visiting.remove(key)
        visited.add(key)

    for key in tasks:
        visit(key)
    return tasks


def snapshot(repo: Path, *, product_only: bool = False) -> str:
    """Hash tracked and nonignored files, including uncommitted and added files."""
    names = git(repo, "ls-files", "-z", "--cached", "--others", "--exclude-standard")
    digest = hashlib.sha256()
    for name in sorted(set(names.split("\0")) - {""}):
        if name.startswith(".raft-controller/"):
            continue
        if (
            product_only
            and name.startswith("docs/milestones/")
            and ("/evidence/" in name or name.endswith("/REPORT.md"))
        ):
            continue
        path = repo / name
        if path.is_symlink():
            raise ControllerError(
                f"Symlinks are unsupported in campaign snapshots: {name}"
            )
        digest.update(name.encode() + b"\0")
        digest.update(path.read_bytes() if path.is_file() else b"<deleted>")
        if path.is_file():
            digest.update(str(path.stat().st_mode & 0o111).encode())
        digest.update(b"\0")
    return digest.hexdigest()
