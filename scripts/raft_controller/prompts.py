"""Explicit role and skill bootstrapping with bounded task packets."""

import hashlib
import json
import re
from pathlib import Path
from typing import Any

from . import ControllerError
from .catalog import Task

ROLES = {
    "plan": "raft-planner",
    "plan_review": "raft-reviewer",
    "implementation": "raft-implementer",
    "code_review": "raft-reviewer",
    "verification": "raft-verifier",
    "orchestrate": "raft-orchestrator",
}
SKILLS = {
    "raft-planner": ["raft-rust-router", "raft-implementation-planner"],
    "raft-implementer": [
        "raft-rust-router",
        "raft-implementation-executor",
        "raft-rust-development",
    ],
    "raft-reviewer": ["raft-rust-router", "raft-debug-review"],
    "raft-verifier": ["raft-rust-router", "raft-evidence-verification"],
    "raft-orchestrator": ["raft-rust-router"],
}


def dispatch_assignment(task_id: str, phase: str) -> dict[str, Any]:
    """Build the small, controller-validated assignment used for routing."""
    if phase not in ROLES or phase == "orchestrate":
        raise ControllerError("Dispatch requires a specialist phase")
    return {
        "task_id": task_id,
        "phase": phase,
        "selected_role": ROLES[phase],
        "selected_skills": SKILLS[ROLES[phase]],
        "dependencies_satisfied": True,
        "decision_gates_satisfied": True,
    }


def body(path: Path) -> str:
    """Load an instruction file, excluding harness-specific YAML front matter."""
    if not path.is_file():
        raise ControllerError(f"Required instruction file is missing: {path}")
    return re.sub(r"\A---\n.*?\n---\n", "", path.read_text(), count=1, flags=re.DOTALL)


def prepare(
    repo: Path,
    task: Task,
    phase: str,
    handoff: str = "",
    extra_skills: tuple[str, ...] = (),
) -> dict[str, Any]:
    """Build a reproducible bootstrap packet without contacting the model."""
    if phase not in ROLES:
        raise ControllerError(f"Unknown phase {phase}")
    role = ROLES[phase]
    role_path = repo / ".agents/agents" / f"{role}.md"
    role_raw = role_path.read_text() if role_path.is_file() else ""
    allowed = re.findall(r"resource:\s*([\w-]+), effect: allow", role_raw)
    skills = list(dict.fromkeys([*SKILLS[role], *extra_skills]))
    if any(skill not in allowed for skill in skills):
        raise ControllerError(f"Skill outside {role} allowlist: {skills}")
    static = body(
        Path(__file__).parent
        / "prompts"
        / ("dispatch.md" if phase == "orchestrate" else "bootstrap.md")
    )
    sections = [
        ("Repository instructions", body(repo / "AGENTS.md")),
        (role, body(role_path)),
    ]
    for skill in skills:
        sections.append(
            (f"Skill: {skill}", body(repo / ".agents/skills" / skill / "SKILL.md"))
        )
    if phase == "orchestrate":
        assignment = (
            json.loads(handoff)
            if handoff
            else dispatch_assignment(task.id, "plan_review")
        )
        allowed_fields = {
            "task_id",
            "phase",
            "selected_role",
            "selected_skills",
            "dependencies_satisfied",
            "decision_gates_satisfied",
        }
        if not isinstance(assignment, dict) or set(assignment) - allowed_fields:
            raise ControllerError("Dispatcher accepts only structured routing metadata")
        if (
            assignment.get("task_id") != task.id
            or assignment.get("phase") not in ROLES
            or assignment.get("phase") == "orchestrate"
        ):
            raise ControllerError(
                "Dispatcher assignment has an invalid task or specialist phase"
            )
        sections += [
            ("Controller dispatch contract", static),
            ("Eligible assignment", json.dumps(assignment, indent=2)),
        ]
        prompt = "\n\n".join(f"## {title}\n\n{text}" for title, text in sections)
        return {
            "task_id": task.id,
            "phase": phase,
            "role": role,
            "skills": skills,
            "prompt": prompt,
            "prompt_hash": hashlib.sha256(prompt.encode()).hexdigest(),
        }
    sections.append(("Controller execution contract", static))
    for path in (
        task.directory.parents[1] / "README.md",
        task.directory / "TASK.md",
        task.directory / "PLAN.md",
    ):
        sections.append((str(path.relative_to(repo)), body(path)))
    for dep in task.dependencies:
        matches = list((repo / "docs/milestones").glob(f"m*/tasks/{dep}-*/REPORT.md"))
        if matches:
            sections.append((f"Supplier report {dep}", matches[0].read_text()))
    report = task.directory / "REPORT.md"
    if report.is_file():
        sections.append(
            ("Existing implementation report (not acceptance)", report.read_text())
        )
    sections.append(
        (
            "Current assignment",
            json.dumps(
                {"task_id": task.id, "phase": phase, "role": role, "handoff": handoff},
                indent=2,
            ),
        )
    )
    prompt = "\n\n".join(f"## {title}\n\n{text}" for title, text in sections)
    if len(prompt.encode()) > 220_000:
        raise ControllerError(
            "Bootstrap packet exceeds 220 KB; narrow supplier context"
        )
    return {
        "task_id": task.id,
        "phase": phase,
        "role": role,
        "skills": skills,
        "prompt": prompt,
        "prompt_hash": hashlib.sha256(prompt.encode()).hexdigest(),
    }


def result_from_text(text: str) -> dict[str, Any]:
    """Decode the final explicit result object, rejecting incomplete output."""
    markers = list(re.finditer(r"(?:<RAFT_RESULT>|(?<![</])\bRAFT_RESULT\b)\s*", text))
    if not markers:
        raise ControllerError("Agent omitted its RAFT_RESULT JSON object")
    try:
        value, _ = json.JSONDecoder().raw_decode(text[markers[-1].end() :].lstrip())
    except json.JSONDecodeError as exc:
        raise ControllerError("Agent returned malformed result JSON") from exc
    if not isinstance(value, dict) or not isinstance(value.get("handoff"), str):
        raise ControllerError("Result requires an object and string handoff")
    return value
