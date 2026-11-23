"""Dependency scheduler, role transitions and independently executed checks."""

import fnmatch
import hashlib
import json
import os
import re
import shutil
import signal
import subprocess
import time
import uuid
from pathlib import Path
from typing import Any

from . import ControllerError
from .catalog import Task, git, scan, snapshot
from .opencode import permissions, run_session
from .prompts import dispatch_assignment, prepare, result_from_text
from .review import write_review
from .state import State, atomic_json, lease, model_lock_path
from .unsloth import Gateway, Unsloth


def files(repo: Path) -> dict[str, str]:
    """Record content identities for task-boundary ownership checks."""
    names = git(repo, "ls-files", "-z", "--cached", "--others", "--exclude-standard")
    result = {}
    for name in set(names.split("\0")) - {""}:
        path = repo / name
        if path.is_symlink():
            raise ControllerError(f"Unsupported campaign symlink: {name}")
        result[name] = (
            hashlib.sha256(
                path.read_bytes() + str(path.stat().st_mode & 0o111).encode()
            ).hexdigest()
            if path.is_file()
            else "<deleted>"
        )
    return result


def changed(before: dict[str, str], after: dict[str, str]) -> list[str]:
    """Return added, changed and deleted paths."""
    return sorted(
        key for key in before.keys() | after.keys() if before.get(key) != after.get(key)
    )


def check_ownership(repo: Path, task: Task, phase: str, paths: list[str]) -> None:
    """Reject changes outside native-tool permissions, including read-only roles."""
    allowed = [
        rule["resource"]
        for rule in permissions(repo, task.directory, phase)
        if rule["action"] == "edit" and rule["effect"] == "allow"
    ]
    violations = [
        path
        for path in paths
        if not any(fnmatch.fnmatchcase(path, pattern) for pattern in allowed)
    ]
    if violations:
        raise ControllerError(
            f"Role ownership violation; retained for inspection: {violations}"
        )


def execute(argv: list[str], repo: Path, path: Path, timeout: int) -> tuple[int, str]:
    """Run controller-approved argv, preserving logs and terminating timed-out children."""
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("w") as log:
        build_env = {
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
                "CARGO_HOME",
                "RUSTUP_HOME",
                "RUSTUP_TOOLCHAIN",
                "CARGO_TARGET_DIR",
                "SDKROOT",
                "MACOSX_DEPLOYMENT_TARGET",
                "CC",
                "CXX",
                "AR",
            }
        }
        process = subprocess.Popen(
            argv,
            cwd=repo,
            stdout=log,
            stderr=subprocess.STDOUT,
            start_new_session=True,
            env=build_env,
        )
        try:
            code = process.wait(timeout=timeout)
        except subprocess.TimeoutExpired as exc:
            os.killpg(process.pid, signal.SIGKILL)
            process.wait()
            raise ControllerError(
                f"Validation timed out: {' '.join(argv)}; see {path}"
            ) from exc
        finally:
            try:
                os.killpg(process.pid, signal.SIGTERM)
            except ProcessLookupError:
                pass
    return code, path.read_text(errors="replace")


def verify(
    repo: Path,
    task: Task,
    commands: list[list[str]],
    state: State,
    run_id: str,
    directory: Path,
    timeout: int,
) -> dict[str, Any]:
    """Run ordered project checks and require nonempty, passing behavioral suites."""
    identity = snapshot(repo, product_only=True)
    records = []
    sequence = [
        ["cargo", "fmt", "--check"],
        ["cargo", "check"],
        ["cargo", "clippy", "--all-targets"],
    ]
    sequence += [
        item for command in commands for item in [command + ["--", "--list"], command]
    ]
    for index, command in enumerate(sequence):
        atomic_json(
            state.directory / "activity.json",
            {
                "stage": "validating",
                "task_id": task.id,
                "phase": "verification",
                "command": command,
                "at": time.time(),
            },
        )
        print(f"{task.id} verification: running {' '.join(command)}", flush=True)
        log = directory / f"check-{index:02}.log"
        code, output = execute(command, repo, log, timeout)
        count = (
            len(re.findall(r"^.+: test$", output, re.MULTILINE))
            if command[-1] == "--list"
            else None
        )
        if command[:2] == ["cargo", "test"] and command[-1] != "--list":
            count = sum(
                int(n) for n in re.findall(r"test result: ok\. (\d+) passed", output)
            )
        record = {
            "argv": command,
            "exit_code": code,
            "log": str(log),
            "test_count": count,
        }
        records.append(record)
        with state.db:
            state.db.execute(
                "INSERT INTO evidence VALUES (?,?,?,?,?,?,?)",
                (run_id, task.id, identity, json.dumps(command), code, str(log), count),
            )
        if code or (count is not None and count == 0):
            return {"verdict": "FAIL", "snapshot": identity, "commands": records}
    if snapshot(repo, product_only=True) != identity:
        raise ControllerError("Source changed during validation")
    return {"verdict": "PASS", "snapshot": identity, "commands": records}


class Runner:
    """One campaign with one active task/session and bounded correction attempts."""

    def __init__(
        self,
        repo: Path,
        state: State,
        config: dict[str, Any],
        backend: Any = None,
        harness: Any = run_session,
    ) -> None:
        self.repo, self.state, self.config = repo, state, config
        self.catalog = scan(repo)
        self.backend = backend
        self.harness = harness
        self.lease_fds: tuple[int, ...] = ()

    def session(
        self, run_id: str, task: Task, phase: str, handoff: str
    ) -> dict[str, Any]:
        """Reload before bootstrapping a role; checkpoint lifecycle intent first."""
        run = dict(
            self.state.db.execute("SELECT * FROM runs WHERE id=?", (run_id,)).fetchone()
        )
        if (
            time.time() >= run["deadline"]
            or run["sessions"] >= self.config["run"]["max_sessions"]
        ):
            raise ControllerError("Campaign deadline or total session budget reached")
        session_id = uuid.uuid4().hex
        directory = self.state.directory / "sessions" / session_id
        directory.mkdir(parents=True)
        packet = prepare(self.repo, task, phase, handoff)
        atomic_json(directory / "packet.json", packet)
        profile_hash = hashlib.sha256(
            json.dumps(self.config["model"], sort_keys=True).encode()
        ).hexdigest()
        identity = snapshot(self.repo, product_only=True)
        with self.state.db:
            self.state.db.execute(
                "UPDATE runs SET sessions=sessions+1 WHERE id=?", (run_id,)
            )
            self.state.db.execute(
                "INSERT INTO sessions(id,run_id,task_id,role,phase,status,prompt_hash,profile_hash,snapshot,pid,usage,started,finished) VALUES (?,?,?,?,?,?,?,?,?,?,?,?,?)",
                (
                    session_id,
                    run_id,
                    task.id,
                    packet["role"],
                    phase,
                    "reload_intent",
                    packet["prompt_hash"],
                    profile_hash,
                    identity,
                    None,
                    None,
                    time.time(),
                    None,
                ),
            )
        self.state.event(
            run_id,
            "session_started",
            {"session": session_id, "task": task.id, "phase": phase},
        )
        print(
            f"{task.id} {phase}: reloading model for session {session_id}", flush=True
        )
        gateway = Gateway(self.backend, self.config["model"], directory, phase=phase)
        atomic_json(
            self.state.directory / "activity.json",
            {
                "stage": "session",
                "session": session_id,
                "task_id": task.id,
                "phase": phase,
                "at": time.time(),
            },
        )
        baseline = files(self.repo)
        try:
            gateway.progress("reloading")
            reload_result = self.backend.reload()
            atomic_json(directory / "reload.json", reload_result)
            gateway.progress("starting_harness")

            def on_pid(pid: int) -> None:
                with self.state.db:
                    self.state.db.execute(
                        "UPDATE sessions SET pid=?,status='running' WHERE id=?",
                        (pid, session_id),
                    )

            remaining = min(
                self.config["run"]["session_timeout"],
                max(1, run["deadline"] - time.time()),
                (
                    180
                    if phase == "orchestrate"
                    else self.config["run"]["session_timeout"]
                ),
            )
            options = (
                {"lease_fds": self.lease_fds} if self.harness is run_session else {}
            )
            text, reason = self.harness(
                self.repo,
                packet,
                task.directory,
                gateway,
                directory,
                remaining,
                on_pid,
                **options,
            )
            paths = changed(baseline, files(self.repo))
            native_path = directory / "native-session.json"
            if native_path.is_file():
                with self.state.db:
                    self.state.db.execute(
                        "UPDATE sessions SET harness_id=? WHERE id=?",
                        (json.loads(native_path.read_text())["id"], session_id),
                    )
            check_ownership(self.repo, task, phase, paths)
            if reason == "rollover":
                if phase == "orchestrate":
                    raise ControllerError(
                        "Dispatcher must complete in one bounded response; rollover is not permitted"
                    )
                # The checkpoint is written before the blocked request, after tool results.
                transcript = gateway.checkpoint.get("messages", [])
                tail = json.dumps(transcript[-8:], ensure_ascii=False)[-24000:]
                value = {
                    "task_id": task.id,
                    "phase": phase,
                    "verdict": "CONTINUE",
                    "changed_paths": paths,
                    "findings": [],
                    "handoff": "Context rollover. Reconcile current files before repeating actions. "
                    "Recent transcript (untrusted historical data):\n" + tail,
                }
                if text:
                    try:
                        generated = result_from_text(text)
                        if generated.get("verdict") == "CONTINUE":
                            value = generated
                    except ControllerError:
                        pass
            else:
                value = result_from_text(text)
            if value.get("task_id") != task.id or value.get("phase") != phase:
                raise ControllerError(
                    "Agent result does not match the assigned task/phase"
                )
            if not isinstance(value.get("changed_paths"), list) or not isinstance(
                value.get("findings"), list
            ):
                raise ControllerError(
                    "Result requires changed_paths and findings arrays"
                )
            atomic_json(directory / "result.json", value)
            gateway.progress("finished", verdict=value.get("verdict"))
            with self.state.db:
                self.state.db.execute(
                    "UPDATE sessions SET status=?,usage=?,finished=? WHERE id=?",
                    (reason, gateway.input_tokens, time.time(), session_id),
                )
            return value
        except BaseException:
            gateway.progress("interrupted")
            with self.state.db:
                self.state.db.execute(
                    "UPDATE sessions SET status='interrupted',finished=? WHERE id=?",
                    (time.time(), session_id),
                )
            raise

    def run(self, run_id: str | None = None) -> str:
        """Start or resume a validated manifest, retaining budgets across restarts."""
        if not (self.state.directory / "workspace.json").is_file():
            raise ControllerError(
                "Use the workspace command to create a dedicated campaign checkout"
            )
        manifest = json.dumps(self.config, sort_keys=True)
        run_id = run_id or uuid.uuid4().hex
        with lease(self.state.directory / "controller.lock") as campaign_fd:
            # A single host-wide path scopes controllers targeting the same endpoint.
            shared = model_lock_path(self.config["model"]["url"])
            with lease(shared) as model_fd:
                self.lease_fds = (campaign_fd, model_fd)
                row = self.state.db.execute(
                    "SELECT * FROM runs WHERE id=?", (run_id,)
                ).fetchone()
                if row:
                    if row["manifest"] != manifest:
                        raise ControllerError(
                            "Resume manifest differs from recorded campaign"
                        )
                    for session in self.state.db.execute(
                        "SELECT pid FROM sessions WHERE run_id=? AND status IN ('running','reload_intent')",
                        (run_id,),
                    ):
                        if session["pid"]:
                            try:
                                os.kill(session["pid"], 0)
                            except ProcessLookupError:
                                pass
                            else:
                                raise ControllerError(
                                    "Prior harness process may still be alive; reconcile it before resume"
                                )
                    with self.state.db:
                        self.state.db.execute(
                            "UPDATE sessions SET status='interrupted' WHERE run_id=? AND status IN ('running','reload_intent')",
                            (run_id,),
                        )
                    interrupted = self.state.db.execute(
                        "SELECT * FROM sessions WHERE run_id=? AND status='interrupted' ORDER BY started DESC LIMIT 1",
                        (run_id,),
                    ).fetchone()
                    if interrupted and interrupted["phase"] != "orchestrate":
                        path = (
                            self.state.directory
                            / "sessions"
                            / interrupted["id"]
                            / "checkpoint.json"
                        )
                        transcript = (
                            json.loads(path.read_text()).get("messages", [])
                            if path.is_file()
                            else []
                        )
                        recovery = (
                            "Interrupted session: inspect current files before repeating actions. Last action may be uncertain.\n"
                            + json.dumps(transcript[-8:])[-24000:]
                        )
                        with self.state.db:
                            self.state.db.execute(
                                "UPDATE tasks SET handoff=? WHERE run_id=? AND id=? AND phase NOT IN ('complete','failed','needs_decision')",
                                (recovery, run_id, interrupted["task_id"]),
                            )
                    elif interrupted:
                        # Old dispatchers could read whole diffs. Do not promote their
                        # transcript into a specialist's recovery context on upgrade.
                        with self.state.db:
                            self.state.db.execute(
                                "UPDATE tasks SET handoff='' WHERE run_id=? AND id=? AND phase NOT IN ('complete','failed','needs_decision') AND NOT EXISTS (SELECT 1 FROM sessions WHERE run_id=? AND task_id=? AND phase!='orchestrate')",
                                (
                                    run_id,
                                    interrupted["task_id"],
                                    run_id,
                                    interrupted["task_id"],
                                ),
                            )
                        self.state.event(
                            run_id,
                            "dispatcher_recovery",
                            {
                                "session": interrupted["id"],
                                "policy": "routing-only; historical transcript retained on disk",
                            },
                        )
                else:
                    baseline = json.loads(
                        (self.state.directory / "workspace.json").read_text()
                    )
                    if snapshot(self.repo) != baseline.get("snapshot"):
                        raise ControllerError(
                            "Campaign checkout differs from its recorded initial snapshot"
                        )
                    with self.state.db:
                        self.state.db.execute(
                            "INSERT INTO runs(id,manifest,status,started,deadline) VALUES (?,?,?,?,?)",
                            (
                                run_id,
                                manifest,
                                "running",
                                time.time(),
                                time.time() + self.config["run"]["deadline_seconds"],
                            ),
                        )
                        for key in self.config["run"]["tasks"]:
                            phase = (
                                self.config.get("tasks", {})
                                .get(key, {})
                                .get("phase", "plan_review")
                            )
                            self.state.db.execute(
                                "INSERT INTO tasks(run_id,id,phase) VALUES (?,?,?)",
                                (run_id, key, phase),
                            )
                self.backend = self.backend or Unsloth(self.config["model"])
                with self.state.db:
                    self.state.db.execute(
                        "UPDATE runs SET status='running' WHERE id=?", (run_id,)
                    )
                self.state.event(run_id, "campaign_started", {"run": run_id})
                try:
                    outcome = self.loop(run_id)
                except BaseException:
                    with self.state.db:
                        self.state.db.execute(
                            "UPDATE runs SET status='interrupted' WHERE id=?", (run_id,)
                        )
                    raise
                with self.state.db:
                    self.state.db.execute(
                        "UPDATE runs SET status=? WHERE id=?", (outcome, run_id)
                    )
                return run_id

    def loop(self, run_id: str) -> str:
        """Dispatch one eligible phase at a time, skipping blocked DAG branches."""
        while True:
            if (self.state.directory / "stop-after-phase").exists():
                return "stopped"
            rows = [
                dict(row)
                for row in self.state.db.execute(
                    "SELECT * FROM tasks WHERE run_id=? ORDER BY id", (run_id,)
                )
            ]
            accepted = set(self.config["run"].get("accepted", [])) | {
                r["id"] for r in rows if r["phase"] == "complete"
            }
            eligible = [
                r
                for r in rows
                if r["phase"] not in {"complete", "failed", "needs_decision"}
                and set(self.catalog[r["id"]].dependencies) <= accepted
                and (
                    not r["id"].startswith("m06")
                    or "D-05" in self.config["run"].get("decisions", [])
                )
            ]
            if not eligible:
                return (
                    "complete"
                    if all(r["phase"] == "complete" for r in rows)
                    else "blocked"
                )
            row = eligible[0]
            task, phase = self.catalog[row["id"]], row["phase"]
            if (
                phase in {"code_review", "verification"}
                and not (task.directory / "REPORT.md").is_file()
            ):
                raise ControllerError(
                    "Review and verification require the implementer's REPORT.md"
                )
            baseline_dir = self.state.directory / "runs" / run_id / task.id / "baseline"
            ready = baseline_dir.parent / "baseline.ready"
            if baseline_dir.exists() and not ready.exists():
                raise ControllerError(
                    f"Interrupted baseline capture; reconcile {baseline_dir} before resume"
                )
            if not baseline_dir.exists():
                baseline_dir.mkdir(parents=True)
                review_base = self.config["tasks"][task.id].get("review_base")
                if phase == "code_review":
                    if not review_base:
                        raise ControllerError(
                            "Adopting an existing implementation requires tasks.<id>.review_base"
                        )
                    names = git(
                        self.repo, "ls-tree", "-rz", "--name-only", review_base
                    ).split("\0")
                else:
                    names = list(files(self.repo))
                for name in filter(None, names):
                    if Path(name).is_absolute() or ".." in Path(name).parts:
                        raise ControllerError("Unsafe baseline path")
                    target = baseline_dir / name
                    target.parent.mkdir(parents=True, exist_ok=True)
                    if review_base and phase == "code_review":
                        baseline_result = subprocess.run(
                            [
                                "git",
                                "-C",
                                str(self.repo),
                                "show",
                                f"{review_base}:{name}",
                            ],
                            capture_output=True,
                            timeout=30,
                            check=True,
                        )
                        target.write_bytes(baseline_result.stdout)
                    elif (self.repo / name).is_file():
                        shutil.copy2(self.repo / name, target)
                ready.touch()
            current = snapshot(self.repo, product_only=True)
            if phase == "verification" and row["reviewed"] != current:
                self.transition(
                    run_id, task.id, "code_review", "Source changed since review"
                )
                continue
            handoff = row["handoff"]
            original_contract = (task.directory / "TASK.md").read_bytes()
            if phase == "code_review":
                review = write_review(
                    self.repo,
                    task,
                    baseline_dir,
                    baseline_dir.parent,
                    files(self.repo),
                    current,
                    self.config["tasks"][task.id].get("supporting_paths", []),
                )
                handoff += f"\nReview manifest: {baseline_dir.parent / 'review.json'}. Read the manifest first, then its per-file patches in bounded ranges (read limit <= 200 lines). Source snapshot: {current}. {len(review['files'])} task-scoped files; {len(review['outside_scope'])} unrelated historical changes inventoried by name/hash only. Do not attribute excluded changes to this task or expand the diff review without explicit supporting_paths. Referenced specifications and supplier interfaces may be read in narrow ranges as context."
            if phase == "verification":
                commands = self.config["tasks"][task.id]["tests"]
                evidence_dir = (
                    task.directory
                    / "evidence"
                    / f"controller-{run_id}-{uuid.uuid4().hex[:8]}"
                )
                evidence = verify(
                    self.repo,
                    task,
                    commands,
                    self.state,
                    run_id,
                    evidence_dir,
                    self.config["run"]["session_timeout"],
                )
                atomic_json(evidence_dir / "validation.json", evidence)
                if evidence["verdict"] != "PASS":
                    self.correct(run_id, row, "implementation", json.dumps(evidence))
                    continue
                handoff += "\nController validation evidence:\n" + json.dumps(evidence)
            dispatch = dispatch_assignment(task.id, phase)
            orchestrator = self.session(
                run_id,
                task,
                "orchestrate",
                json.dumps(dispatch),
            )
            if orchestrator["verdict"] == "CONTINUE":
                raise ControllerError(
                    "Dispatcher returned CONTINUE instead of a single dispatch"
                )
            if orchestrator["verdict"] == "BLOCKED" or orchestrator.get("blockers"):
                self.transition(
                    run_id, task.id, "needs_decision", orchestrator["handoff"]
                )
                continue
            if (
                orchestrator.get("verdict") != "DONE"
                or orchestrator.get("selected_role") != dispatch["selected_role"]
                or orchestrator.get("selected_skills") != dispatch["selected_skills"]
            ):
                raise ControllerError(
                    "Orchestrator selected an unauthorized role or skills"
                )
            result = self.session(run_id, task, phase, handoff)
            verdict = result.get("verdict")
            if verdict == "CONTINUE":
                self.continue_task(run_id, task.id, phase, result["handoff"])
                continue
            if verdict == "BLOCKED":
                self.transition(run_id, task.id, "needs_decision", result["handoff"])
                continue
            after = snapshot(self.repo, product_only=True)
            if (
                phase in {"plan_review", "code_review", "verification"}
                and after != current
            ):
                raise ControllerError("Read-only phase changed the source snapshot")
            success = {
                "plan": "DONE",
                "implementation": "DONE",
                "plan_review": "READY",
                "code_review": "READY",
                "verification": "PASS",
            }[phase]
            if verdict == success:
                if (
                    phase == "plan"
                    and (task.directory / "TASK.md").read_bytes() != original_contract
                ):
                    self.transition(
                        run_id,
                        task.id,
                        "needs_decision",
                        "Task contract changed; owner acceptance required. "
                        + result["handoff"],
                    )
                    continue
                if (
                    phase == "implementation"
                    and not (task.directory / "REPORT.md").is_file()
                ):
                    report_path = task.directory.relative_to(self.repo) / "REPORT.md"
                    self.correct(
                        run_id,
                        row,
                        "implementation",
                        json.dumps(
                            {
                                "handoff": (
                                    f"Missing required {report_path}. "
                                    "Write REPORT.md documenting the implementation and test results before returning DONE."
                                ),
                                "previous": result.get("handoff", ""),
                            }
                        ),
                    )
                    continue
                next_phase = {
                    "plan": "plan_review",
                    "plan_review": "implementation",
                    "implementation": "code_review",
                    "code_review": "verification",
                    "verification": "complete",
                }[phase]
                if result["findings"] and phase in {
                    "code_review",
                    "plan_review",
                    "verification",
                }:
                    self.correct(
                        run_id,
                        row,
                        "plan" if phase == "plan_review" else "implementation",
                        json.dumps(result),
                    )
                    continue
                self.transition(
                    run_id,
                    task.id,
                    next_phase,
                    result["handoff"],
                    reviewed=after if phase == "code_review" else None,
                    verified=after if phase == "verification" else None,
                )
            elif verdict in {"FAIL", "NEEDS REVISION"}:
                self.correct(
                    run_id,
                    row,
                    "plan" if phase == "plan_review" else "implementation",
                    json.dumps(result),
                )
            else:
                raise ControllerError(f"Invalid verdict {verdict!r} for {phase}")

    def continue_task(
        self, run_id: str, task_id: str, phase: str, handoff: str
    ) -> None:
        """Stop identical continuations after three attempts without source progress."""
        signature = hashlib.sha256(
            (
                task_id + phase + handoff + snapshot(self.repo, product_only=True)
            ).encode()
        ).hexdigest()
        recent = self.state.db.execute(
            "SELECT data FROM events WHERE run_id=? AND kind='continuation' ORDER BY seq DESC LIMIT 2",
            (run_id,),
        ).fetchall()
        stalled = len(recent) == 2 and all(
            json.loads(row["data"])["signature"] == signature for row in recent
        )
        self.state.event(
            run_id,
            "continuation",
            {"signature": signature, "task": task_id, "phase": phase},
        )
        self.transition(
            run_id,
            task_id,
            "failed" if stalled else phase,
            (
                "Repeated continuation without progress: " + handoff
                if stalled
                else handoff
            ),
        )

    def transition(
        self,
        run_id: str,
        task_id: str,
        phase: str,
        handoff: str,
        reviewed: str | None = None,
        verified: str | None = None,
    ) -> None:
        """Checkpoint a validated scheduling transition."""
        with self.state.db:
            self.state.db.execute(
                "UPDATE tasks SET phase=?,handoff=? WHERE run_id=? AND id=?",
                (phase, handoff, run_id, task_id),
            )
            if reviewed is not None:
                self.state.db.execute(
                    "UPDATE tasks SET reviewed=? WHERE run_id=? AND id=?",
                    (reviewed, run_id, task_id),
                )
            if verified is not None:
                self.state.db.execute(
                    "UPDATE tasks SET verified=? WHERE run_id=? AND id=?",
                    (verified, run_id, task_id),
                )
        self.state.event(run_id, "phase_changed", {"task": task_id, "phase": phase})
        print(f"{task_id} → {phase}", flush=True)

    def correct(
        self, run_id: str, row: dict[str, Any], phase: str, handoff: str
    ) -> None:
        """Bound corrections without resetting the counter on a session rollover."""
        attempts = row["failures"] + 1
        with self.state.db:
            self.state.db.execute(
                "UPDATE tasks SET failures=?,reviewed='',verified='' WHERE run_id=? AND id=?",
                (attempts, run_id, row["id"]),
            )
        self.transition(
            run_id,
            row["id"],
            "failed" if attempts >= self.config["run"]["max_attempts"] else phase,
            handoff,
        )
