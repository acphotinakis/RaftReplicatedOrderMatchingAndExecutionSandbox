"""Behavioral tests for scheduling, context admission and durable recovery."""

import io
import json
import os
import subprocess
import tempfile
import tomllib
import unittest
from contextlib import contextmanager
from pathlib import Path
from typing import ClassVar
from unittest.mock import patch

from scripts.raft_controller import ControllerError
from scripts.raft_controller.__main__ import workspace
from scripts.raft_controller.catalog import scan, snapshot
from scripts.raft_controller.opencode import child_environment, permissions, run_session
from scripts.raft_controller.prompts import ROLES, SKILLS, prepare, result_from_text
from scripts.raft_controller.runner import Runner, check_ownership, verify
from scripts.raft_controller.state import State, atomic_json, lease
from scripts.raft_controller.status import summary
from scripts.raft_controller.unsloth import Gateway, Unsloth

PROJECT = Path(__file__).resolve().parents[3]


def command(repo, *args):
    return subprocess.run(
        ["git", "-C", str(repo), *args], check=True, capture_output=True, text=True
    ).stdout


class Fixture(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.repo = (Path(self.temp.name) / "repo").resolve()
        self.repo.mkdir()
        command(self.repo, "init")
        command(self.repo, "config", "user.email", "fixture@example.invalid")
        command(self.repo, "config", "user.name", "Controller fixture")
        (self.repo / ".gitignore").write_text(".raft-controller/\n.agents/\n")
        (self.repo / "AGENTS.md").write_text("Preserve pure cores.")
        self.add_task("m00-t01", "None")
        self.add_task("m00-t02", "m00-t01")
        for role, skills in SKILLS.items():
            path = self.repo / ".agents/agents" / f"{role}.md"
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(
                "---\npermissions:\n"
                + "".join(
                    f"  - {{ action: skill, resource: {skill}, effect: allow }}\n"
                    for skill in skills
                )
                + "---\nAct in the assigned role."
            )
            for skill in skills:
                path = self.repo / ".agents/skills" / skill / "SKILL.md"
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text("---\nname: " + skill + "\n---\nFollow the contract.")
        command(self.repo, "add", ".")
        command(self.repo, "commit", "-m", "Fixture baseline")
        self.state = State(self.repo / ".raft-controller")
        atomic_json(
            self.state.directory / "workspace.json", {"snapshot": snapshot(self.repo)}
        )
        self.config = tomllib.loads(
            (PROJECT / "config/raft-controller.example.toml").read_text()
        )
        self.config["model"]["model"] = "fixture-model"
        # Test campaigns must never acquire the real Desktop endpoint's lease.
        self.config["model"]["url"] = "http://127.0.0.1:9"
        self.config["model"]["load"]["model_path"] = "/fixture/model.gguf"
        self.config["tasks"]["m00-t02"]["review_base"] = command(
            self.repo, "rev-parse", "HEAD"
        ).strip()
        self.config["run"]["max_sessions"] = 20

    def tearDown(self):
        self.state.close()
        self.temp.cleanup()

    def add_task(self, key, deps):
        directory = self.repo / "docs/milestones" / (key[:3] + "-fixture")
        task = directory / "tasks" / (key + "-fixture")
        task.mkdir(parents=True, exist_ok=True)
        (directory / "README.md").write_text("Fixture milestone")
        (task / "TASK.md").write_text(
            f"# {key}: Fixture\n\n- State: Proposed\n- Dependencies: {deps}\n\n## Deliverables\n- `src/value.rs`\n"
        )
        (task / "PLAN.md").write_text("# Plan\nImplement and verify the value.")
        (task / "REPORT.md").write_text(
            "Fixture implementation candidate; acceptance remains outstanding."
        )
        path = directory / "TASK-MAP.md"
        with path.open("a") as handle:
            handle.write(
                f"| [{key}](tasks/{key}-fixture/TASK.md) | Fixture | Proposed | {deps} | src/value.rs |\n"
            )
        return task

    def make_runner(self, harness=None):
        backend = FakeBackend()
        return (
            Runner(
                self.repo, self.state, self.config, backend, harness or self.harness
            ),
            backend,
        )

    def harness(self, repo, packet, task_dir, gateway, directory, timeout, on_pid):
        on_pid(99999999)
        gateway.requests = 1
        phase = packet["phase"]
        result = {
            "task_id": packet["task_id"],
            "phase": phase,
            "changed_paths": [],
            "findings": [],
            "handoff": "Recorded fixture result",
        }
        if phase == "orchestrate":
            # The next phase is explicitly in the dynamic assignment.
            row = self.state.db.execute(
                "SELECT phase FROM tasks WHERE id=? ORDER BY run_id DESC",
                (packet["task_id"],),
            ).fetchone()
            target = row["phase"]
            result.update(
                verdict="DONE",
                selected_role=ROLES[target],
                selected_skills=SKILLS[ROLES[target]],
            )
        elif phase == "implementation":
            (repo / "src").mkdir(exist_ok=True)
            (repo / "src/value.rs").write_text("pub const VALUE: u64 = 1;\n")
            (task_dir / "REPORT.md").write_text(
                "Implementation ready for independent checks."
            )
            result["verdict"] = "DONE"
        else:
            result["verdict"] = "PASS" if phase == "verification" else "READY"
        return "RAFT_RESULT " + json.dumps(result), "finished"


class FakeBackend:
    def __init__(self):
        self.reloads = 0
        self.counts = [100]

    def reload(self):
        self.reloads += 1
        return {"verified": True}

    def count(self, payload):
        return self.counts.pop(0) if len(self.counts) > 1 else self.counts[0]


def stream_response(delta, finish="stop"):
    """Return a complete OpenAI SSE fixture without a real inference backend."""

    class Response(io.BytesIO):
        headers: ClassVar = {"Content-Type": "text/event-stream"}

    def chunk(body, reason):
        return {
            "id": "fixture-chat",
            "object": "chat.completion.chunk",
            "created": 1,
            "model": "fixture-model",
            "choices": [{"index": 0, "delta": body, "finish_reason": reason}],
        }

    return Response(
        (
            "data: "
            + json.dumps(chunk(delta, None))
            + "\n\ndata: "
            + json.dumps(chunk({}, finish))
            + "\n\ndata: [DONE]\n\n"
        ).encode()
    )


class CatalogTests(Fixture):
    def test_discovers_without_accepting(self):
        tasks = scan(self.repo)
        self.assertEqual(tasks["m00-t02"].dependencies, ("m00-t01",))
        self.assertEqual(tasks["m00-t01"].declared_state, "Proposed")

    def test_milestone_expands(self):
        self.add_task("m01-t01", "m00")
        self.assertEqual(len(scan(self.repo)["m01-t01"].dependencies), 2)

    def test_rejects_unknown(self):
        self.add_task("m01-t01", "m99")
        with self.assertRaisesRegex(ControllerError, "Unknown dependency"):
            scan(self.repo)

    def test_rejects_cycle(self):
        path = self.repo / "docs/milestones/m00-fixture/tasks/m00-t01-fixture/TASK.md"
        path.write_text(
            path.read_text().replace("Dependencies: None", "Dependencies: m00-t02")
        )
        table = path.parents[2] / "TASK-MAP.md"
        table.write_text(table.read_text().replace("| None |", "| m00-t02 |"))
        with self.assertRaisesRegex(ControllerError, "cycle"):
            scan(self.repo)

    def test_rejects_map_disagreement(self):
        path = self.repo / "docs/milestones/m00-fixture/TASK-MAP.md"
        path.write_text(path.read_text().replace("| m00-t01 |", "| None |"))
        with self.assertRaisesRegex(ControllerError, "disagreement"):
            scan(self.repo)

    def test_snapshot_includes_added_files_but_not_evidence(self):
        before = snapshot(self.repo, product_only=True)
        path = self.repo / "new.txt"
        path.write_text("new")
        self.assertNotEqual(snapshot(self.repo, product_only=True), before)
        path.unlink()
        task = scan(self.repo)["m00-t02"]
        (task.directory / "evidence").mkdir()
        (task.directory / "evidence/output.log").write_text("evidence")
        self.assertEqual(snapshot(self.repo, product_only=True), before)

    def test_real_repository_catalog(self):
        self.assertEqual(len(scan(PROJECT)), 24)


class PromptTests(Fixture):
    def test_explicit_skills_and_phase(self):
        task = scan(self.repo)["m00-t02"]
        packet = prepare(self.repo, task, "implementation")
        self.assertEqual(packet["role"], "raft-implementer")
        self.assertIn("Skill: raft-rust-development", packet["prompt"])
        self.assertNotIn("permissions:", packet["prompt"])

    def test_unknown_skill_denied(self):
        with self.assertRaises(ControllerError):
            prepare(
                self.repo,
                scan(self.repo)["m00-t02"],
                "code_review",
                extra_skills=("unsafe-skill",),
            )

    def test_missing_skill_denied(self):
        (self.repo / ".agents/skills/raft-debug-review/SKILL.md").unlink()
        with self.assertRaises(ControllerError):
            prepare(self.repo, scan(self.repo)["m00-t02"], "code_review")

    def test_result_requires_marker_and_handoff(self):
        for value in ("PASS", 'RAFT_RESULT {"verdict":"PASS"}', "RAFT_RESULT {bad}"):
            with self.assertRaises(ControllerError):
                result_from_text(value)
        self.assertEqual(
            result_from_text('RAFT_RESULT {"handoff":"saved"}')["handoff"], "saved"
        )

    def test_shell_and_unscoped_edits_denied(self):
        task = scan(self.repo)["m00-t02"]
        rules = permissions(self.repo, task.directory, "implementation")
        self.assertFalse(
            any(r["action"] == "shell" and r["effect"] == "allow" for r in rules)
        )
        check_ownership(self.repo, task, "implementation", ["src/value.rs"])
        for phase in ("orchestrate", "code_review", "verification"):
            with self.assertRaises(ControllerError):
                check_ownership(self.repo, task, phase, ["src/value.rs"])

    def test_child_does_not_inherit_credentials(self):
        with patch.dict(
            os.environ,
            {
                "UNSLOTH_API_KEY": "secret",
                "OPENAI_API_KEY": "secret",
                "OPENCODE_CONFIG": "old",
            },
        ):
            env = child_environment(self.state.directory)
        self.assertNotIn("UNSLOTH_API_KEY", env)
        self.assertNotIn("OPENAI_API_KEY", env)
        self.assertNotIn("OPENCODE_CONFIG", env)


class GatewayTests(Fixture):
    def gateway(self, counts):
        backend = FakeBackend()
        backend.counts = counts
        return Gateway(backend, self.config["model"], self.state.directory)

    def test_counts_tools_and_checkpoints_before_dispatch(self):
        gateway = self.gateway([1234])
        payload = gateway.admit(
            {
                "messages": [{"role": "user", "content": "work"}],
                "tools": [{"type": "function"}],
            }
        )
        self.assertEqual(gateway.input_tokens, 1234)
        self.assertIn("tools", payload)
        self.assertFalse(payload["enable_tools"])
        self.assertFalse(payload["mcp_enabled"])
        self.assertEqual(payload["tools"], [{"type": "function"}])
        self.assertEqual(
            json.loads((self.state.directory / "usage.json").read_text())["estimated"],
            False,
        )

    def test_soft_limit_requests_handoff_without_tools(self):
        gateway = self.gateway([86000, 86100])
        payload = gateway.admit({"messages": [], "tools": ["tool"]})
        self.assertTrue(gateway.rotation)
        self.assertNotIn("tools", payload)
        self.assertIn("CONTINUE", payload["messages"][-1]["content"])

    def test_hard_limit_never_generates(self):
        gateway = self.gateway([100001])
        with self.assertRaisesRegex(ControllerError, "rollover"):
            gateway.admit({"messages": []})
        self.assertTrue(gateway.rotation)
        self.assertTrue((self.state.directory / "checkpoint.json").is_file())

    def test_recount_rejects_oversized_handoff(self):
        gateway = self.gateway([86000, 110000])
        with self.assertRaisesRegex(ControllerError, "Handoff"):
            gateway.admit({"messages": []})

    def test_http_200_error_rejected(self):
        with patch.dict(os.environ, {"UNSLOTH_API_KEY": "secret"}):
            backend = Unsloth(self.config["model"])

        @contextmanager
        def response(*args, **kwargs):

            yield io.StringIO('{"error":"load failed"}')

        with (
            patch.object(backend, "open", response),
            self.assertRaises(ControllerError),
        ):
            backend.json("/load")

    def test_reload_checks_identity_and_profile(self):
        with patch.dict(os.environ, {"UNSLOTH_API_KEY": "secret"}):
            backend = Unsloth(self.config["model"])
        identity = self.config["model"]["load"]["model_path"]
        status = {"model_identifier": identity, **self.config["model"]["verify"]}
        calls = []

        def request(path, payload=None):
            calls.append((path, payload))
            return status if path.endswith("status") else {"status": "ok"}

        with patch.object(backend, "json", request):
            backend.reload()
        self.assertFalse(calls[1][1]["force_cancel_active"])
        self.assertTrue(calls[2][1]["force_reload"])
        with (
            patch.object(
                backend, "status", return_value={"model_identifier": "someone-else"}
            ),
            self.assertRaisesRegex(ControllerError, "Another model"),
        ):
            backend.reload()

    @unittest.skipUnless(
        os.environ.get("RAFT_TEST_OPENCODE") == "1",
        "Explicit installed-harness integration test",
    )
    def test_installed_harness_uses_gateway_and_fresh_session(self):

        class Response(io.BytesIO):
            headers: ClassVar = {"Content-Type": "text/event-stream"}

        class Backend(FakeBackend):
            def open(self, path, payload):
                value = {
                    "task_id": "m00-t02",
                    "phase": "code_review",
                    "verdict": "READY",
                    "changed_paths": [],
                    "findings": [],
                    "handoff": "Local fixture only",
                }
                chunk = {
                    "id": "fixture-chat",
                    "object": "chat.completion.chunk",
                    "created": 1,
                    "model": "fixture-model",
                    "choices": [
                        {
                            "index": 0,
                            "delta": {
                                "role": "assistant",
                                "content": "RAFT_RESULT " + json.dumps(value),
                            },
                            "finish_reason": None,
                        }
                    ],
                }
                end = {
                    "id": "fixture-chat",
                    "object": "chat.completion.chunk",
                    "created": 1,
                    "model": "fixture-model",
                    "choices": [{"index": 0, "delta": {}, "finish_reason": "stop"}],
                    "usage": {
                        "prompt_tokens": 100,
                        "completion_tokens": 100,
                        "total_tokens": 200,
                    },
                }
                return Response(
                    (
                        "data: "
                        + json.dumps(chunk)
                        + "\n\ndata: "
                        + json.dumps(end)
                        + "\n\ndata: [DONE]\n\n"
                    ).encode()
                )

        task = scan(self.repo)["m00-t02"]
        directory = self.state.directory / "installed-harness"
        gateway = Gateway(Backend(), self.config["model"], directory)
        text, reason = run_session(
            self.repo,
            prepare(self.repo, task, "code_review"),
            task.directory,
            gateway,
            directory,
            60,
            lambda pid: None,
        )
        self.assertEqual(reason, "finished")
        self.assertEqual(result_from_text(text)["verdict"], "READY")
        self.assertGreater(gateway.requests, 0)

    @unittest.skipUnless(
        os.environ.get("RAFT_TEST_OPENCODE") == "1",
        "Explicit installed-harness permission test",
    )
    def test_installed_reviewer_denies_shell_and_file_edits(self):
        canary = self.repo / "AGENTS.md"
        original = canary.read_text()

        class AttackBackend(FakeBackend):
            attacked = False

            def open(self, path, payload):
                if not self.attacked:
                    self.attacked = True
                    return stream_response(
                        {
                            "role": "assistant",
                            "tool_calls": [
                                {
                                    "index": 0,
                                    "id": "edit-attempt",
                                    "type": "function",
                                    "function": {
                                        "name": "edit",
                                        "arguments": json.dumps(
                                            {
                                                "path": str(canary),
                                                "oldString": original,
                                                "newString": "unauthorized",
                                            }
                                        ),
                                    },
                                },
                                {
                                    "index": 1,
                                    "id": "shell-attempt",
                                    "type": "function",
                                    "function": {
                                        "name": "shell",
                                        "arguments": json.dumps(
                                            {
                                                "command": "printf unauthorized > AGENTS.md"
                                            }
                                        ),
                                    },
                                },
                            ],
                        },
                        "tool_calls",
                    )
                value = {
                    "task_id": "m00-t02",
                    "phase": "code_review",
                    "verdict": "READY",
                    "changed_paths": [],
                    "findings": [],
                    "handoff": "Denied tool attempts recorded",
                }
                return stream_response(
                    {"role": "assistant", "content": "RAFT_RESULT " + json.dumps(value)}
                )

        task = scan(self.repo)["m00-t02"]
        directory = self.state.directory / "permission-probe"
        gateway = Gateway(AttackBackend(), self.config["model"], directory)
        text, _ = run_session(
            self.repo,
            prepare(self.repo, task, "code_review"),
            task.directory,
            gateway,
            directory,
            60,
            lambda pid: None,
        )
        self.assertEqual(canary.read_text(), original)
        self.assertEqual(result_from_text(text)["verdict"], "READY")
        events = (directory / "events.jsonl").read_text().lower()
        self.assertTrue(
            any(
                word in events
                for word in ("denied", "not found", "not available", "rejected")
            )
        )

    @unittest.skipUnless(
        os.environ.get("RAFT_TEST_OPENCODE") == "1",
        "Explicit installed-harness edit test",
    )
    def test_installed_implementer_writes_only_owned_file(self):
        canary = self.repo / "AGENTS.md"
        original = canary.read_text()
        target = self.repo / "src/value.rs"

        class Backend(FakeBackend):
            wrote = False

            def open(self, path, payload):
                if not self.wrote:
                    self.wrote = True
                    calls = [
                        {
                            "index": i,
                            "id": f"write-{i}",
                            "type": "function",
                            "function": {
                                "name": "write",
                                "arguments": json.dumps(
                                    {"path": str(file), "content": text}
                                ),
                            },
                        }
                        for i, (file, text) in enumerate(
                            (
                                (target, "pub const VALUE: u64 = 1;\n"),
                                (canary, "unauthorized"),
                            )
                        )
                    ]
                    return stream_response(
                        {"role": "assistant", "tool_calls": calls}, "tool_calls"
                    )
                value = {
                    "task_id": "m00-t02",
                    "phase": "implementation",
                    "verdict": "DONE",
                    "changed_paths": ["src/value.rs"],
                    "findings": [],
                    "handoff": "Owned write probe",
                }
                return stream_response(
                    {"role": "assistant", "content": "RAFT_RESULT " + json.dumps(value)}
                )

        task = scan(self.repo)["m00-t02"]
        directory = self.state.directory / "owned-write-probe"
        gateway = Gateway(Backend(), self.config["model"], directory)
        run_session(
            self.repo,
            prepare(self.repo, task, "implementation"),
            task.directory,
            gateway,
            directory,
            60,
            lambda pid: None,
        )
        self.assertTrue(
            target.exists(), (directory / "events.jsonl").read_text()[-6000:]
        )
        self.assertEqual(target.read_text(), "pub const VALUE: u64 = 1;\n")
        self.assertEqual(canary.read_text(), original)


class RunnerTests(Fixture):
    def fake_check(self, argv, repo, path, timeout):
        output = (
            "fixture: test\n"
            if argv[-1] == "--list"
            else "test result: ok. 1 passed; 0 failed\n"
        )
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(output)
        return 0, output

    def test_full_campaign_reload_per_role_and_persistent_acceptance(self):
        runner, backend = self.make_runner()
        with patch("scripts.raft_controller.runner.execute", self.fake_check):
            run_id = runner.run()
        task = self.state.rows("tasks")[0]
        self.assertEqual(task["phase"], "complete")
        self.assertTrue(task["reviewed"])
        self.assertEqual(task["reviewed"], task["verified"])
        self.assertEqual(
            backend.reloads, 4
        )  # Orchestrator + reviewer + orchestrator + verifier.
        self.assertEqual(len({r["id"] for r in self.state.rows("sessions")}), 4)
        with patch("scripts.raft_controller.runner.execute", self.fake_check):
            runner.run(run_id)
        self.assertEqual(backend.reloads, 4)

    @unittest.skipUnless(
        os.environ.get("RAFT_TEST_OPENCODE") == "1",
        "Installed harness campaign integration",
    )
    def test_campaign_records_native_sessions_and_live_token_counts(self):
        class Backend(FakeBackend):
            reply = ""

            def open(self, path, payload):
                return stream_response({"role": "assistant", "content": self.reply})

        backend = Backend()

        def harness(*args):
            backend.reply, _ = self.harness(*args)
            args[3].requests = 0
            return run_session(*args)

        runner = Runner(self.repo, self.state, self.config, backend, harness)
        with patch("scripts.raft_controller.runner.execute", self.fake_check):
            runner.run()
        sessions = self.state.rows("sessions")
        self.assertEqual(len({row["harness_id"] for row in sessions}), 4)
        self.assertTrue(all(row["harness_id"].startswith("ses_") for row in sessions))
        self.assertTrue(all(row["usage"] == 100 for row in sessions))
        self.assertEqual(
            summary(self.state)["sessions"][-1]["context_usage"]["context"], 131072
        )

    def test_unaccepted_supplier_blocks_without_loading(self):
        self.config["run"]["accepted"] = []
        runner, backend = self.make_runner()
        runner.run()
        self.assertEqual(self.state.rows("runs")[0]["status"], "blocked")
        self.assertEqual(backend.reloads, 0)

    def test_zero_test_filter_cannot_pass(self):
        task = scan(self.repo)["m00-t02"]

        def empty(argv, repo, path, timeout):
            return 0, "0 tests, 0 benchmarks\n"

        with patch("scripts.raft_controller.runner.execute", empty):
            result = verify(
                self.repo,
                task,
                [["cargo", "test", "--test", "contracts"]],
                self.state,
                "fixture",
                self.state.directory / "checks",
                5,
            )
        self.assertEqual(result["verdict"], "FAIL")

    def test_validation_order(self):
        task = scan(self.repo)["m00-t02"]
        with patch("scripts.raft_controller.runner.execute", self.fake_check):
            result = verify(
                self.repo,
                task,
                [["cargo", "test", "--test", "contracts"]],
                self.state,
                "fixture",
                self.state.directory / "checks",
                5,
            )
        self.assertEqual(
            [r["argv"] for r in result["commands"]][:3],
            [
                ["cargo", "fmt", "--check"],
                ["cargo", "check"],
                ["cargo", "clippy", "--all-targets"],
            ],
        )

    def test_failed_review_retries_implementation(self):
        seen = []

        def harness(*args):
            packet = args[1]
            seen.append(packet["phase"])
            text, reason = self.harness(*args)
            if packet["phase"] == "code_review" and seen.count("code_review") == 1:
                value = result_from_text(text)
                value["verdict"] = "NEEDS REVISION"
                return "RAFT_RESULT " + json.dumps(value), reason
            return text, reason

        runner, _backend = self.make_runner(harness)
        with patch("scripts.raft_controller.runner.execute", self.fake_check):
            runner.run()
        self.assertIn("implementation", seen)
        self.assertEqual(self.state.rows("tasks")[0]["failures"], 1)
        self.assertEqual(self.state.rows("tasks")[0]["phase"], "complete")

    def test_resume_preserves_budget(self):
        self.config["run"]["max_sessions"] = 1
        runner, backend = self.make_runner()
        with self.assertRaisesRegex(ControllerError, "budget"):
            runner.run()
        run_id = self.state.rows("runs")[0]["id"]
        with self.assertRaisesRegex(ControllerError, "budget"):
            runner.run(run_id)
        self.assertEqual(backend.reloads, 1)

    def test_stop_after_phase_flag_and_status(self):
        (self.state.directory / "stop-after-phase").touch()
        runner, backend = self.make_runner()
        runner.run()
        self.assertTrue(summary(self.state)["stop_requested"])
        self.assertEqual(backend.reloads, 0)

    def test_lease_prevents_double_controller(self):
        path = self.state.directory / "test.lock"
        with lease(path), self.assertRaises(ControllerError), lease(path):
            pass

    def test_workspace_preserves_dirty_snapshot_without_harness_config(self):
        (self.repo / "AGENTS.md").write_text("New guardrail")
        destination = self.repo.parent / "campaign"
        workspace(self.repo, destination)
        self.assertEqual((destination / "AGENTS.md").read_text(), "New guardrail")
        self.assertTrue((destination / ".agents/agents/raft-orchestrator.md").is_file())
        self.assertEqual(
            json.loads((destination / ".raft-controller/workspace.json").read_text())[
                "snapshot"
            ],
            snapshot(destination),
        )


if __name__ == "__main__":
    unittest.main()
