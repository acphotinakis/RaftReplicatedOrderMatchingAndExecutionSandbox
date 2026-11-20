"""Isolated OpenCode v2 sessions with bounded subprocess lifetime."""

import json
import os
import queue
import signal
import subprocess
import threading
import time
from collections.abc import Callable
from pathlib import Path
from typing import Any

from . import ControllerError
from .state import atomic_json
from .unsloth import Gateway


def heartbeat(packet: dict[str, Any], gateway: Gateway) -> None:
    """Explain a quiet model request without printing transcript contents."""
    info = gateway.progress_info()
    print(
        f"{packet['task_id']} {packet['phase']}: {info.get('stage', 'starting_harness')}; input={gateway.input_tokens if gateway.input_tokens is not None else 'not counted'}; requests={gateway.requests}; last_tool={info.get('last_tool', 'none')}",
        flush=True,
    )


def permissions(repo: Path, task_dir: Path, phase: str) -> list[dict[str, str]]:
    """Translate task ownership into tools; no role gets shell or nested agents."""
    rules = [{"action": "*", "resource": "*", "effect": "deny"}]
    if phase == "orchestrate":
        return rules
    for action in ("read", "glob", "grep", "list"):
        rules.append({"action": action, "resource": "*", "effect": "allow"})
    paths: list[str] = []
    package = str(task_dir.relative_to(repo))
    if phase == "implementation":
        content = (task_dir / "TASK.md").read_text()
        import re

        paths = re.findall(r"^- `([^`]+)`\s*$", content, re.MULTILINE)
        paths += [package + "/REPORT.md"]
    elif phase == "plan":
        paths = [package + "/TASK.md", package + "/PLAN.md"]
    elif phase == "verification":
        paths = [package + "/evidence/**"]
    for path in paths:
        candidate = Path(path)
        if candidate.is_absolute() or ".." in candidate.parts or path.startswith("."):
            raise ControllerError(f"Unsafe task deliverable path: {path}")
        resource = path + "**" if path.endswith("/") else path
        rules.append({"action": "edit", "resource": resource, "effect": "allow"})
    return rules


def child_environment(directory: Path) -> dict[str, str]:
    """Isolate harness stores and omit upstream credentials and provider overrides."""
    env = {
        key: value
        for key, value in os.environ.items()
        if key
        in {
            "PATH",
            "HOME",
            "USER",
            "SHELL",
            "LANG",
            "TMPDIR",
            "SSL_CERT_FILE",
            "SSL_CERT_DIR",
        }
    }
    for name, subdir in (
        ("XDG_CONFIG_HOME", "config"),
        ("XDG_DATA_HOME", "data"),
        ("XDG_CACHE_HOME", "cache"),
        ("XDG_STATE_HOME", "state"),
    ):
        env[name] = str(directory / subdir)
    env["OPENCODE_DISABLE_AUTOUPDATE"] = "true"
    return env


def run_session(
    repo: Path,
    packet: dict[str, Any],
    task_dir: Path,
    gateway: Gateway,
    directory: Path,
    timeout: float,
    on_pid: Callable[[int], None],
    executable: str = "opencode",
    lease_fds: tuple[int, ...] = (),
) -> tuple[str, str]:
    """Execute one fresh private harness session and retain newline-delimited events."""
    directory.mkdir(parents=True, exist_ok=True)
    env = child_environment(directory / "harness")
    version = subprocess.run(
        [executable, "--version"],
        capture_output=True,
        text=True,
        env=env,
        timeout=30,
        check=False,
    )
    if version.returncode or version.stdout.strip() != "opencode v2.3.0":
        raise ControllerError(
            "This adapter requires OpenCode v2.3.0; validate before upgrading"
        )
    # A dedicated checkout is required. Do not merge local plugins or provider settings.
    for name in ("opencode.json", "opencode.jsonc", ".opencode"):
        if (repo / name).exists():
            raise ControllerError(
                f"Campaign checkout contains inherited harness configuration: {name}"
            )
    with gateway.serve() as url:
        model = gateway.config["model"]
        config = {
            "$schema": "https://opencode.ai/config.json",
            "model": f"raft_local/{model}",
            "small_model": f"raft_local/{model}",
            "default_agent": "controller",
            "providers": {
                "raft_local": {
                    "name": "Controller Unsloth gateway",
                    "package": "@ai-sdk/openai-compatible",
                    "settings": {
                        "baseURL": url,
                        "apiKey": gateway.token,
                        "timeout": int(timeout * 1000),
                    },
                    "models": {
                        model: {
                            "name": model,
                            "capabilities": {"tools": packet["phase"] != "orchestrate"},
                            "limit": {
                                "context": gateway.config["context"],
                                "output": gateway.output_tokens,
                            },
                        }
                    },
                }
            },
            "agents": {
                "controller": {
                    "mode": "primary",
                    # A steps=1 ceiling injects an assistant max-steps prefill on
                    # the first call. The gateway enforces dispatch's one-call limit.
                    **({"steps": 100} if packet["phase"] != "orchestrate" else {}),
                    "system": packet["prompt"],
                    "model": f"raft_local/{model}",
                    "permissions": permissions(repo, task_dir, packet["phase"]),
                }
            },
            "permissions": permissions(repo, task_dir, packet["phase"]),
            "compaction": {"auto": False},
        }
        config_path = directory / "opencode.json"
        atomic_json(config_path, config)
        config_path.chmod(0o600)
        env["OPENCODE_CONFIG"] = str(config_path)
        env["OPENCODE_CONFIG_CONTENT"] = json.dumps(config)
        command = [
            executable,
            "--standalone",
            "run",
            "--agent",
            "controller",
            "--format",
            "json",
            "--title",
            f"{packet['task_id']} {packet['phase']} {directory.name}",
            "Execute the assigned task phase and return RAFT_RESULT.",
        ]
        output: list[str] = []
        completion: dict[str, Any] = {}
        step_index = 0
        events: queue.Queue[str | None] = queue.Queue()
        with (
            (directory / "stderr.log").open("w") as errors,
            (directory / "events.jsonl").open("w") as log,
        ):
            process = subprocess.Popen(
                command,
                cwd=repo,
                env=env,
                stdout=subprocess.PIPE,
                stderr=errors,
                text=True,
                start_new_session=True,
                pass_fds=lease_fds,
            )
            on_pid(process.pid)

            def read_events() -> None:
                assert process.stdout is not None
                try:
                    for line in process.stdout:
                        events.put(line)
                finally:
                    events.put(None)

            reader = threading.Thread(target=read_events, daemon=True)
            reader.start()
            deadline = time.monotonic() + timeout
            next_heartbeat = time.monotonic() + 30
            try:
                while True:
                    if time.monotonic() >= next_heartbeat:
                        heartbeat(packet, gateway)
                        next_heartbeat = time.monotonic() + 30
                    if time.monotonic() >= deadline:
                        raise ControllerError("Session deadline exceeded")
                    if gateway.failure:
                        if gateway.rotation:
                            return "", "rollover"
                        raise ControllerError(gateway.failure)
                    try:
                        line = events.get(timeout=0.2)
                    except queue.Empty:
                        continue
                    if line is None:
                        break
                    if len(line) > 2_000_000:
                        raise ControllerError("Oversized harness event")
                    log.write(line)
                    log.flush()
                    try:
                        event = json.loads(line)
                    except ValueError as exc:
                        raise ControllerError("Non-JSON harness event") from exc
                    if isinstance(event.get("sessionID"), str):
                        native_path = directory / "native-session.json"
                        if not native_path.exists():
                            atomic_json(native_path, {"id": event["sessionID"]})
                    if event.get("type") == "text":
                        part = event.get("part", {})
                        text = part.get("text", "")
                        if isinstance(text, str):
                            output.append(text)
                    if event.get("type") == "tool_use":
                        part = event.get("part", {})
                        tool_state = part.get("state", {})
                        gateway.progress(
                            last_tool=part.get("tool"),
                            last_tool_status=tool_state.get("status"),
                            last_tool_at=time.time(),
                        )
                        if packet["phase"] == "orchestrate":
                            raise ControllerError(
                                "Dispatcher attempted a tool call; dispatch must be tool-free"
                            )
                    if event.get("type") == "step_finish":
                        step_index += 1
                        part = event.get("part", {})
                        completion = {
                            "step_index": step_index,
                            "finish_reason": part.get("reason"),
                            "tokens": part.get("tokens"),
                            "assistant_characters": sum(len(text) for text in output),
                        }
                        atomic_json(directory / "completion.json", completion)
                    if event.get("type") == "error":
                        raise ControllerError(
                            "Harness reported an error; inspect session events"
                        )
                code = process.wait(timeout=max(1, deadline - time.monotonic()))
                if code:
                    raise ControllerError(
                        f"OpenCode exited {code}; inspect session stderr"
                    )
                if not gateway.requests:
                    raise ControllerError(
                        "Session never reached the pinned local model gateway"
                    )
                text = "\n".join(output)
                if not text.strip() and not gateway.rotation:
                    raise ControllerError(
                        f"Agent returned an empty completion (finish reason: {completion.get('finish_reason', 'unknown')}); inspect {directory / 'completion.json'}"
                    )
                return text, "rollover" if gateway.rotation else "finished"
            finally:
                # Include the private server and any spawned children in termination.
                try:
                    os.killpg(process.pid, signal.SIGTERM)
                except ProcessLookupError:
                    pass
                try:
                    process.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    os.killpg(process.pid, signal.SIGKILL)
                    process.wait(timeout=5)
                if process.stdout:
                    process.stdout.close()
                reader.join(timeout=2)
                config_path.unlink(missing_ok=True)
