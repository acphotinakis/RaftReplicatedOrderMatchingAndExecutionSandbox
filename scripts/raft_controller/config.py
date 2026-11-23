"""Strict campaign manifests and model settings."""

import json
import re
import tomllib
from pathlib import Path
from typing import Any

from . import ControllerError
from .catalog import Task


def load_manifest(path: Path, tasks: dict[str, Task]) -> dict[str, Any]:
    """Validate authorization, budgets and explicit task test commands."""
    with path.open("rb") as handle:
        config = tomllib.load(handle)
    run, model = config.get("run", {}), config.get("model", {})
    if (
        not isinstance(run, dict)
        or not isinstance(model, dict)
        or not isinstance(config.get("tasks", {}), dict)
    ):
        raise ControllerError("run, model and tasks must be TOML tables")
    for field in ("tasks", "accepted"):
        value = run.get(field, [])
        if not isinstance(value, list) or any(
            not isinstance(key, str) or key not in tasks for key in value
        ):
            raise ControllerError(f"run.{field} must contain known task IDs")
    if not run.get("tasks") or set(run["tasks"]) & set(run.get("accepted", [])):
        raise ControllerError(
            "Specify nonempty task authorization disjoint from accepted suppliers"
        )
    decisions = run.get("decisions", [])
    if not isinstance(decisions, list) or any(
        not isinstance(value, str) for value in decisions
    ):
        raise ControllerError(
            "run.decisions must be an explicit list of accepted decision IDs"
        )
    if (
        model.get("context") != 131072
        or not isinstance(model.get("model"), str)
        or not model["model"]
    ):
        raise ControllerError("Pin model identity and context=131072")
    if not isinstance(model.get("url"), str):
        raise ControllerError("Set model.url to the Unsloth server address")
    profile = model.get("load", {})
    verify = model.get("verify", {})
    if not isinstance(profile, dict) or not isinstance(verify, dict):
        raise ControllerError("model.load and model.verify must be TOML tables")
    expected = {
        "max_seq_length": 131072,
        "n_parallel": 1,
        "n_batch": 2048,
        "n_ubatch": 1024,
        "load_mode": "mmap",
        "gpu_layers": -1,
        "n_cpu_moe": 0,
        "tensor_parallel": False,
        "disable_vision": True,
    }
    if not isinstance(profile.get("model_path"), str) or not profile["model_path"]:
        raise ControllerError(
            "Set model.load.model_path to the actual local model identifier"
        )
    if "REPLACE_" in profile["model_path"] or "REPLACE_" in model["model"]:
        raise ControllerError(
            "Replace the example model identifiers before running preflight"
        )
    if profile.get("gguf_variant") != "UD-Q4_K_XL":
        raise ControllerError("Pin model.load.gguf_variant=UD-Q4_K_XL")
    if profile.get("cache_type_kv") not in {"f16", "q4_0"}:
        raise ControllerError("Pin model.load.cache_type_kv to f16 or q4_0")
    if profile.get("speculative_type") not in {"mtp", "auto"}:
        raise ControllerError("Pin model.load.speculative_type to mtp or auto")
    if (
        type(profile.get("reasoning_budget")) is not int
        or profile["reasoning_budget"] < -1
    ):
        raise ControllerError("Pin model.load.reasoning_budget to an integer >= -1")
    for key, value in expected.items():
        if profile.get(key) != value:
            raise ControllerError(f"Pin corrected run setting model.load.{key}={value}")
    required_verify = {
        "context_length": 131072,
        "parallel_slots": 1,
        "cache_type_kv": profile["cache_type_kv"],
        "reasoning_budget": profile["reasoning_budget"],
        "spec_drafter_kind": "mtp",
        "requested_n_batch": 2048,
        "requested_n_ubatch": 1024,
        "requested_load_mode": "mmap",
        "tensor_parallel": False,
        "disable_vision": True,
        "n_cpu_moe": 0,
        "gpu_layers": -1,
    }
    if verify.get("speculative_type") not in {"mtp", "auto"} or any(
        verify.get(key) != value for key, value in required_verify.items()
    ):
        raise ControllerError("Require verification of every pinned runtime setting")
    soft, hard = model.get("handoff_tokens", 85000), model.get("rotate_tokens", 100000)
    output = model.get("output_tokens", 8192)
    if (
        any(type(value) is not int for value in (soft, hard, output))
        or not 1 <= output <= 32768
    ):
        raise ControllerError(
            "Context and output budgets must be positive integer token counts"
        )
    if not (0 < soft < hard < 131072 - output - 4096):
        raise ControllerError("Invalid context handoff/rotation/output budgets")
    for field, default in (
        ("max_sessions", 100),
        ("deadline_seconds", 28800),
        ("session_timeout", 1800),
        ("max_attempts", 3),
    ):
        value = run.setdefault(field, default)
        if type(value) is not int or value < 1:
            raise ControllerError(f"run.{field} must be a positive integer")
    if run["max_attempts"] > 3:
        raise ControllerError("Maximum phase correction attempts is three")
    task_config = config.get("tasks", {})
    for key in run["tasks"]:
        entry = task_config.get(key, {})
        supporting = entry.get("supporting_paths", [])
        if not isinstance(supporting, list) or any(
            not isinstance(name, str)
            or not name
            or Path(name).is_absolute()
            or ".." in Path(name).parts
            or name.startswith(".")
            for name in supporting
        ):
            raise ControllerError(
                f"tasks.{key}.supporting_paths must contain safe repository-relative paths"
            )
        if entry.get("phase", "plan_review") not in {
            "plan",
            "plan_review",
            "implementation",
            "code_review",
        }:
            raise ControllerError(f"Invalid initial phase for {key}")
        if entry.get("phase") == "code_review" and not re.fullmatch(
            r"[A-Za-z0-9_./-]+", entry.get("review_base", "")
        ):
            raise ControllerError(
                f"Pin tasks.{key}.review_base for the adopted implementation"
            )
        commands = entry.get("tests", [])
        if not commands:
            raise ControllerError(f"Pin substantive test argv for {key}")
        for command in commands:
            valid = (
                isinstance(command, list)
                and len(command) == 4
                and command[:2] == ["cargo", "test"]
                and command[2] in {"--test", "--lib"}
                and isinstance(command[3], str)
                and re.fullmatch(r"[A-Za-z0-9_:]+", command[3])
            )
            if not valid:
                raise ControllerError(
                    f"Use cargo test --test TARGET or cargo test --lib FILTER for {key}"
                )
    # Ensure the persisted manifest cannot contain credentials by construction.
    if re.search(
        r'"(?:api_?key|password|secret|authorization|\w*token)"\s*:',
        json.dumps(config),
        re.IGNORECASE,
    ):
        raise ControllerError(
            "Credentials belong in environment variables, not the manifest"
        )
    return config
