"""Regression tests for routing-only orchestration and bounded review inputs."""

import io
import json
import os
import shutil
import unittest
from contextlib import redirect_stdout
from unittest.mock import patch

from test_controller import PROJECT, FakeBackend, Fixture, stream_response

from scripts.raft_controller import ControllerError
from scripts.raft_controller.catalog import scan, snapshot
from scripts.raft_controller.opencode import heartbeat, permissions, run_session
from scripts.raft_controller.prompts import (
    ROLES,
    SKILLS,
    dispatch_assignment,
    prepare,
    result_from_text,
)
from scripts.raft_controller.review import task_scope, write_review
from scripts.raft_controller.runner import files
from scripts.raft_controller.status import summary
from scripts.raft_controller.unsloth import Gateway


class DispatchTests(Fixture):
    def test_result_marker_accepts_model_whitespace_and_markdown_fences(self):
        value = {
            "task_id": "m00-t02",
            "phase": "orchestrate",
            "verdict": "DONE",
            "selected_role": "raft-reviewer",
            "selected_skills": SKILLS["raft-reviewer"],
            "changed_paths": [],
            "findings": [],
            "blockers": [],
            "handoff": "Dispatch reviewer",
        }
        for separator in (" ", "\n", "\r\n", "\t", ""):
            with self.subTest(separator=separator):
                text = (
                    "```json\nRAFT_RESULT"
                    + separator
                    + json.dumps(value, indent=2)
                    + "\n```"
                )
                self.assertEqual(result_from_text(text), value)
        with self.subTest(wrapper="xml"):
            xml_text = "<RAFT_RESULT>\n" + json.dumps(value, indent=2) + "\n</RAFT_RESULT>"
            self.assertEqual(result_from_text(xml_text), value)
        # Formatting tolerance must not turn malformed/missing final results into success.
        for text in (
            "RAFT_RESULT_BAD " + json.dumps(value),
            "RAFT_RESULT\n{broken}",
            "RAFT_RESULT " + json.dumps(value) + "\nRAFT_RESULT\n{broken}",
        ):
            with self.subTest(text=text), self.assertRaises(ControllerError):
                result_from_text(text)

    def assignment(self):
        return {
            "task_id": "m00-t02",
            "phase": "code_review",
            "selected_role": ROLES["code_review"],
            "selected_skills": SKILLS[ROLES["code_review"]],
            "dependencies_satisfied": True,
            "decision_gates_satisfied": True,
        }

    def packet(self):
        return prepare(
            self.repo,
            scan(self.repo)["m00-t02"],
            "orchestrate",
            json.dumps(self.assignment()),
        )

    def test_dispatcher_never_receives_specialist_documents(self):
        task = scan(self.repo)["m00-t02"]
        for name in ("TASK.md", "PLAN.md", "REPORT.md"):
            path = task.directory / name
            path.write_text(path.read_text() + "\nSPECIALIST_ONLY_CONTENT\n")
        packet = self.packet()
        self.assertNotIn("SPECIALIST_ONLY_CONTENT", packet["prompt"])
        self.assertNotIn("review.diff", packet["prompt"])
        self.assertIn("Skill: raft-rust-router", packet["prompt"])
        self.assertIn("one model response", packet["prompt"])
        self.assertEqual(
            permissions(self.repo, task.directory, "orchestrate"),
            [{"action": "*", "resource": "*", "effect": "deny"}],
        )

    def test_dispatcher_rejects_arbitrary_handoff_payloads(self):
        assignment = {**self.assignment(), "review_diff": "UNRELATED_SOURCE"}
        with self.assertRaisesRegex(ControllerError, "routing metadata"):
            prepare(
                self.repo,
                scan(self.repo)["m00-t02"],
                "orchestrate",
                json.dumps(assignment),
            )

    def test_dispatcher_has_one_tool_free_generation_and_small_reply(self):
        gateway = Gateway(
            FakeBackend(),
            self.config["model"],
            self.state.directory,
            phase="orchestrate",
        )
        payload = gateway.admit(
            {"messages": [], "tools": [{"function": {"name": "read"}}]}
        )
        self.assertNotIn("tools", payload)
        self.assertEqual(payload["tool_choice"], "none")
        self.assertEqual(payload["max_tokens"], 2048)
        with self.assertRaisesRegex(ControllerError, "more than one"):
            gateway.admit({"messages": []})

    def test_dispatcher_oversized_prompt_fails_instead_of_rotating(self):
        backend = FakeBackend()
        backend.counts = [8193]
        gateway = Gateway(
            backend, self.config["model"], self.state.directory, phase="orchestrate"
        )
        with self.assertRaisesRegex(ControllerError, "input budget exceeded"):
            gateway.admit({"messages": []})
        self.assertFalse(gateway.rotation)

    def test_tool_result_cap_preserves_full_output_and_stable_reference(self):
        gateway = Gateway(FakeBackend(), self.config["model"], self.state.directory)
        text = "large source " * 5000
        original = {"role": "tool", "tool_call_id": "read1", "content": text}
        first = gateway.admit({"messages": [original]})
        second = gateway.admit({"messages": [original]})
        bounded = first["messages"][0]["content"]
        self.assertLessEqual(len(bounded.encode()), 16000)
        self.assertEqual(bounded, second["messages"][0]["content"])
        self.assertIn("omitted text has not been reviewed", bounded)
        archived = list((self.state.directory / "tool-results").glob("*.txt"))
        self.assertEqual(len(archived), 1)
        self.assertEqual(archived[0].read_text(), text)
        self.assertEqual(original["content"], text)

    def test_dispatcher_continue_is_rejected_without_retry_loop(self):
        def harness(*args):
            value = {
                "task_id": "m00-t02",
                "phase": "orchestrate",
                "verdict": "CONTINUE",
                "changed_paths": [],
                "findings": [],
                "handoff": "Keep reading",
            }
            return "RAFT_RESULT " + json.dumps(value), "finished"

        runner, backend = self.make_runner(harness)
        with self.assertRaisesRegex(ControllerError, "CONTINUE"):
            runner.run()
        self.assertEqual(backend.reloads, 1)

    def test_progress_exposes_stage_and_age_without_prompt_contents(self):
        runner, _ = self.make_runner()
        with patch(
            "scripts.raft_controller.runner.execute",
            lambda *args: (0, "fixture: test\ntest result: ok. 1 passed"),
        ):
            runner.run()
        value = summary(self.state)
        self.assertEqual(value["sessions"][-1]["progress"]["stage"], "finished")
        self.assertIn("stage_seconds", value["sessions"][-1]["progress"])
        self.assertNotIn("prompt", value["sessions"][-1]["progress"])

    def test_heartbeat_explains_waiting_without_dumping_context(self):
        gateway = Gateway(
            FakeBackend(),
            self.config["model"],
            self.state.directory,
            phase="orchestrate",
        )
        gateway.admit({"messages": [{"role": "system", "content": "PRIVATE_CONTEXT"}]})
        output = io.StringIO()
        with redirect_stdout(output):
            heartbeat(self.packet(), gateway)
        self.assertIn("waiting_for_inference", output.getvalue())
        self.assertIn("requests=1", output.getvalue())
        self.assertNotIn("PRIVATE_CONTEXT", output.getvalue())

    @unittest.skipUnless(
        os.environ.get("RAFT_TEST_OPENCODE") == "1",
        "Installed dispatch-only harness integration",
    )
    def test_installed_dispatcher_uses_no_tool_catalog(self):
        seen = []
        value = {
            "task_id": "m00-t02",
            "phase": "orchestrate",
            "verdict": "DONE",
            "changed_paths": [],
            "findings": [],
            "handoff": "Dispatch reviewer",
            "selected_role": "raft-reviewer",
            "selected_skills": SKILLS["raft-reviewer"],
        }

        class Backend(FakeBackend):
            def open(self, path, payload):
                seen.append(payload)
                return stream_response(
                    {"role": "assistant", "content": "RAFT_RESULT " + json.dumps(value)}
                )

        task = scan(self.repo)["m00-t02"]
        directory = self.state.directory / "native-dispatch"
        gateway = Gateway(
            Backend(), self.config["model"], directory, phase="orchestrate"
        )
        text, reason = run_session(
            self.repo,
            self.packet(),
            task.directory,
            gateway,
            directory,
            30,
            lambda pid: None,
        )
        self.assertEqual(reason, "finished")
        self.assertIn("RAFT_RESULT", text)
        self.assertEqual(len(seen), 1)
        self.assertNotIn("tools", seen[0])
        self.assertEqual(seen[0]["messages"][-1]["role"], "user")
        self.assertNotIn("MAXIMUM STEPS REACHED", json.dumps(seen[0]["messages"]))
        events = (directory / "events.jsonl").read_text()
        self.assertNotIn('"type":"tool_use"', events)

    @unittest.skipUnless(
        os.environ.get("RAFT_TEST_OPENCODE") == "1",
        "Installed empty-completion integration",
    )
    def test_empty_completion_is_diagnosed_without_accepting_dispatch(self):
        class Backend(FakeBackend):
            def open(self, path, payload):
                return stream_response({"role": "assistant", "content": ""})

        task = scan(self.repo)["m00-t02"]
        directory = self.state.directory / "empty-dispatch"
        gateway = Gateway(
            Backend(), self.config["model"], directory, phase="orchestrate"
        )
        with self.assertRaisesRegex(ControllerError, "empty completion"):
            run_session(
                self.repo,
                self.packet(),
                task.directory,
                gateway,
                directory,
                30,
                lambda pid: None,
            )
        completion = json.loads((directory / "completion.json").read_text())
        self.assertEqual(completion["assistant_characters"], 0)
        self.assertEqual(completion["finish_reason"], "stop")


class ReviewTests(Fixture):
    def setUp(self):
        super().setUp()
        self.task = scan(self.repo)["m00-t02"]
        (self.repo / "src").mkdir()
        (self.repo / "src/value.rs").write_text("old owned source\n")
        (self.repo / "unrelated.py").write_text("old unrelated source\n")
        self.baseline = self.state.directory / "baseline-test"
        self.baseline.mkdir()
        for name in files(self.repo):
            target = self.baseline / name
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(self.repo / name, target)
        (self.repo / "src/value.rs").write_text("new owned source\n")
        (self.repo / "unrelated.py").write_text("DO_NOT_LOAD_UNRELATED_BODY\n")
        self.output = self.state.directory / "review-test"

    def test_scoped_diff_excludes_unrelated_bodies_but_keeps_inventory(self):
        value = write_review(
            self.repo,
            self.task,
            self.baseline,
            self.output,
            files(self.repo),
            snapshot(self.repo, product_only=True),
        )
        self.assertEqual([row["path"] for row in value["files"]], ["src/value.rs"])
        self.assertEqual(
            [row["path"] for row in value["outside_scope"]], ["unrelated.py"]
        )
        combined = (self.output / "review.diff").read_text()
        self.assertIn("new owned source", combined)
        self.assertNotIn("DO_NOT_LOAD_UNRELATED_BODY", combined)
        self.assertNotIn(
            "DO_NOT_LOAD_UNRELATED_BODY", (self.output / "review.json").read_text()
        )
        self.assertTrue(value["outside_scope"][0]["after"])

    def test_explicit_supporting_path_expands_review(self):
        value = write_review(
            self.repo,
            self.task,
            self.baseline,
            self.output,
            files(self.repo),
            snapshot(self.repo),
            ["unrelated.py"],
        )
        self.assertEqual(len(value["files"]), 2)
        self.assertEqual(value["outside_scope"], [])
        self.assertIn(
            "DO_NOT_LOAD_UNRELATED_BODY", (self.output / "review.diff").read_text()
        )

    def test_scope_rejects_traversal_and_includes_cargo_lock(self):
        with self.assertRaises(ControllerError):
            task_scope(self.repo, self.task, ["../outside"])
        path = self.task.directory / "TASK.md"
        path.write_text(path.read_text() + "\n- `Cargo.toml`\n")
        self.assertIn("Cargo.lock", task_scope(self.repo, self.task))

    def test_all_repository_tasks_prepare_and_scope_cleanly(self):
        tasks = scan(PROJECT)
        self.assertEqual(len(tasks), 24)
        for task in tasks.values():
            task_scope(PROJECT, task)
            for phase in ("plan", "plan_review", "implementation", "code_review", "verification"):
                permissions(PROJECT, task.directory, phase)
                packet = prepare(PROJECT, task, phase)
                self.assertLessEqual(len(packet["prompt"].encode()), 220_000)
            dispatch_packet = prepare(
                PROJECT,
                task,
                "orchestrate",
                handoff=json.dumps(dispatch_assignment(task.id, "plan_review")),
            )
            self.assertIn('literal string "orchestrate"', dispatch_packet["prompt"])
