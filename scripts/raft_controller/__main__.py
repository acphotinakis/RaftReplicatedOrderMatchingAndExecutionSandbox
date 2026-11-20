"""Command line entry point for explicit, inspectable local campaigns."""

import argparse
import json
import shutil
import subprocess
import sys
import uuid
from pathlib import Path
from typing import Any

from . import ControllerError
from .catalog import git, scan, snapshot
from .config import load_manifest
from .opencode import run_session
from .prompts import ROLES, dispatch_assignment, prepare, result_from_text
from .runner import Runner
from .state import State, atomic_json, lease, model_lock_path
from .status import serve, summary
from .unsloth import Gateway, Unsloth


def workspace(source: Path, destination: Path) -> None:
    """Create a local campaign clone, copying only required ignored instructions."""
    if destination.exists():
        raise ControllerError("Workspace destination already exists")
    if destination.is_relative_to(source):
        raise ControllerError(
            "Place the campaign outside the source tree to avoid inherited project configuration"
        )
    source_identity = snapshot(source)
    extras = git(source, "ls-files", "--others", "--exclude-standard").splitlines()
    destination.parent.mkdir(parents=True, exist_ok=True)
    result = subprocess.run(
        ["git", "clone", "--local", "--no-hardlinks", str(source), str(destination)],
        capture_output=True,
        text=True,
        timeout=60,
        check=False,
    )
    if result.returncode:
        raise ControllerError("Local workspace clone failed: " + result.stderr.strip())
    patch = subprocess.run(
        ["git", "-C", str(source), "diff", "--binary", "HEAD"],
        capture_output=True,
        timeout=30,
        check=True,
    ).stdout
    if patch:
        subprocess.run(
            ["git", "-C", str(destination), "apply", "--binary"],
            input=patch,
            capture_output=True,
            timeout=30,
            check=True,
        )
    for name in extras:
        origin = source / name
        if origin.is_symlink():
            raise ControllerError(f"Unsupported source symlink: {name}")
        target = destination / name
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(origin, target)
    for name in ("opencode.json", "opencode.jsonc", ".opencode"):
        if (destination / name).exists():
            raise ControllerError(
                "Tracked harness configuration prevents isolated checkout"
            )
    for subdir in ("agents", "skills"):
        origin = source / ".agents" / subdir
        if not origin.is_dir():
            raise ControllerError(f"Missing {origin}")
        for path in origin.rglob("*"):
            if path.is_symlink():
                raise ControllerError(f"Instruction symlinks are unsupported: {path}")
        shutil.copytree(origin, destination / ".agents" / subdir, dirs_exist_ok=True)
    if not (destination / "AGENTS.md").is_file():
        raise ControllerError("Campaign clone is missing AGENTS.md")
    with (destination / ".git/info/exclude").open("a") as handle:
        handle.write("\n.raft-controller/\n.agents/\n")
    atomic_json(
        destination / ".raft-controller/workspace.json",
        {
            "source": str(source),
            "baseline": git(destination, "rev-parse", "HEAD").strip(),
            "snapshot": snapshot(destination),
        },
    )
    if snapshot(source) != source_identity:
        raise ControllerError(
            "Source changed while copying; discard this workspace and retry"
        )
    print(f"Created campaign checkout: {destination}")


def parser() -> argparse.ArgumentParser:
    """Define the supported controller operations."""
    result = argparse.ArgumentParser(description=__doc__)
    result.add_argument("--repo", type=Path, default=Path.cwd())
    commands = result.add_subparsers(dest="command", required=True)
    commands.add_parser("scan")
    commands.add_parser("status")
    configure = commands.add_parser("configure")
    configure.add_argument("--url", default="http://127.0.0.1:8888")
    configure.add_argument("--output", type=Path, required=True)
    create = commands.add_parser("workspace")
    create.add_argument("--destination", type=Path, required=True)
    packet = commands.add_parser("prepare")
    packet.add_argument("--task", required=True)
    packet.add_argument("--phase", choices=ROLES, required=True)
    packet.add_argument(
        "--next-phase", choices=[phase for phase in ROLES if phase != "orchestrate"]
    )
    check = commands.add_parser("preflight")
    check.add_argument("--manifest", type=Path, required=True)
    check.add_argument(
        "--online", action="store_true", help="Read Unsloth status without reload"
    )
    smoke = commands.add_parser("smoke")
    smoke.add_argument("--manifest", type=Path, required=True)
    smoke.add_argument("--reload", action="store_true", required=True)
    smoke.add_argument(
        "--dispatch",
        action="store_true",
        help="Test the bounded tool-free dispatcher without advancing the campaign",
    )
    for name in ("run", "resume"):
        command = commands.add_parser(name)
        command.add_argument("--manifest", type=Path, required=True)
        if name == "resume":
            command.add_argument("--run", required=True)
    stop = commands.add_parser("stop")
    stop.add_argument("--after-phase", action="store_true", required=True)
    commands.add_parser("clear-stop")
    dashboard = commands.add_parser("dashboard")
    dashboard.add_argument("--port", type=int, default=8765)
    return result


def main(argv: list[str] | None = None) -> int:
    """Execute a command; failures never imply product acceptance."""
    args = parser().parse_args(argv)
    repo = args.repo.resolve()
    state: State | None = None
    try:
        if args.command == "configure":
            backend = Unsloth({"url": args.url})
            status = backend.status()
            identity = status.get("model_identifier")
            models = backend.json("/v1/models").get("data", [])
            ids = [
                entry["id"]
                for entry in models
                if isinstance(entry, dict) and isinstance(entry.get("id"), str)
            ]
            candidates = [
                key for key in ids if key in {identity, status.get("active_model")}
            ]
            model_id = (
                candidates[0]
                if len(candidates) == 1
                else ids[0] if len(ids) == 1 else None
            )
            if not identity or not model_id:
                raise ControllerError(
                    "Cannot unambiguously identify the loaded model; configure the manifest manually"
                )
            if args.output.exists():
                raise ControllerError("Configuration output already exists")
            template = (
                Path(__file__).resolve().parents[2]
                / "config/raft-controller.example.toml"
            )
            text = (
                template.read_text()
                .replace('"REPLACE_WITH_API_MODEL_ID"', json.dumps(model_id))
                .replace(
                    '"REPLACE_WITH_EXACT_STATUS_MODEL_IDENTIFIER"', json.dumps(identity)
                )
                .replace('"http://127.0.0.1:8888"', json.dumps(args.url))
            )
            args.output.parent.mkdir(parents=True, exist_ok=True)
            args.output.write_text(text)
            args.output.chmod(0o600)
            print(
                f"Wrote {args.output}; no reload performed. Review the task range and observed profile with preflight --online."
            )
            return 0
        if args.command == "workspace":
            workspace(repo, args.destination.resolve())
            return 0
        tasks = scan(repo)
        if args.command == "scan":
            print(
                json.dumps(
                    [
                        {
                            "id": task.id,
                            "dependencies": task.dependencies,
                            "declared_state": task.declared_state,
                            "report_exists": task.report_exists,
                            "directory": str(task.directory),
                        }
                        for task in tasks.values()
                    ],
                    indent=2,
                )
            )
            return 0
        directory = repo / ".raft-controller"
        state = State(directory)
        if args.command == "status":
            print(json.dumps(summary(state), indent=2))
        elif args.command == "prepare":
            if args.task not in tasks:
                raise ControllerError(f"Unknown task {args.task}")
            if args.next_phase and args.phase != "orchestrate":
                raise ControllerError(
                    "--next-phase applies only to an orchestrator preview"
                )
            handoff = (
                json.dumps(
                    dispatch_assignment(args.task, args.next_phase or "plan_review")
                )
                if args.phase == "orchestrate"
                else ""
            )
            packet = prepare(repo, tasks[args.task], args.phase, handoff)
            path = directory / "prepared" / f"{args.task}-{args.phase}.json"
            atomic_json(path, packet)
            print(path)
        elif args.command in {"stop", "clear-stop"}:
            stop = directory / "stop-after-phase"
            if args.command == "stop":
                stop.touch()
            else:
                stop.unlink(missing_ok=True)
        elif args.command == "dashboard":
            state.close()
            state = None
            serve(directory, args.port)
        else:
            config = load_manifest(args.manifest, tasks)
            if args.command == "preflight":
                for key in config["run"]["tasks"]:
                    for phase in ROLES:
                        prepare(repo, tasks[key], phase)
                response: dict[str, Any] = {
                    "manifest": "valid",
                    "tasks": config["run"]["tasks"],
                    "dedicated_workspace": (directory / "workspace.json").is_file(),
                    "model_contacted": False,
                }
                if args.online:
                    status = Unsloth(config["model"]).status()
                    response.update(
                        model_contacted=True,
                        observed={
                            key: status.get(key)
                            for key in ["model_identifier", *config["model"]["verify"]]
                        },
                    )
                print(json.dumps(response, indent=2))
            elif args.command == "smoke":
                if not (directory / "workspace.json").is_file():
                    raise ControllerError("Smoke requires a dedicated workspace")
                with lease(directory / "controller.lock") as campaign_fd, lease(
                    model_lock_path(config["model"]["url"])
                ) as model_fd:
                    backend = Unsloth(config["model"])
                    task = tasks[config["run"]["tasks"][0]]
                    phase = "orchestrate" if args.dispatch else "code_review"
                    target_phase = config["tasks"][task.id].get("phase", "plan_review")
                    assignment = dispatch_assignment(task.id, target_phase)
                    packet = prepare(
                        repo,
                        task,
                        phase,
                        json.dumps(assignment) if args.dispatch else "",
                    )
                    if not args.dispatch:
                        packet["prompt"] += (
                            "\nSMOKE ONLY: do not review or edit. Return RAFT_RESULT with task_id "
                            + task.id
                            + ', phase code_review, verdict READY, changed_paths [], findings [], handoff "Smoke complete".'
                        )
                    session_dir = directory / "smoke" / uuid.uuid4().hex
                    session_dir.mkdir(parents=True)
                    atomic_json(session_dir / "reload.json", backend.reload())
                    gateway = Gateway(
                        backend, config["model"], session_dir, phase=phase
                    )
                    text, reason = run_session(
                        repo,
                        packet,
                        task.directory,
                        gateway,
                        session_dir,
                        (
                            min(config["run"]["session_timeout"], 180)
                            if args.dispatch
                            else config["run"]["session_timeout"]
                        ),
                        lambda pid: None,
                        lease_fds=(campaign_fd, model_fd),
                    )
                    value = result_from_text(text)
                    if reason != "finished" or value.get("verdict") != (
                        "DONE" if args.dispatch else "READY"
                    ):
                        raise ControllerError("Smoke did not finish cleanly")
                    if args.dispatch and (
                        value.get("task_id") != task.id
                        or value.get("phase") != "orchestrate"
                        or value.get("selected_role") != assignment["selected_role"]
                        or value.get("selected_skills") != assignment["selected_skills"]
                        or gateway.requests != 1
                    ):
                        raise ControllerError(
                            "Dispatch smoke returned an invalid assignment or request count"
                        )
                    atomic_json(session_dir / "result.json", value)
                    print(
                        json.dumps(
                            {
                                "status": "PASS",
                                "input_tokens": gateway.input_tokens,
                                "mode": "dispatch" if args.dispatch else "read_only",
                                "requests": gateway.requests,
                            }
                        )
                    )
            else:
                run_id = Runner(repo, state, config).run(
                    args.run if args.command == "resume" else None
                )
                print(f"Campaign: {run_id}")
        return 0
    except (ControllerError, OSError, ValueError, subprocess.SubprocessError) as exc:
        print(f"Controller error: {exc}", file=sys.stderr)
        return 1
    except KeyboardInterrupt:
        print("Interrupted; durable state retained for resume", file=sys.stderr)
        return 130
    finally:
        if state is not None:
            state.close()


if __name__ == "__main__":
    sys.exit(main())
