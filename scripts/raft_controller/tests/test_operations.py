"""Operational CLI, manifest and interruption regression tests."""

import copy
import io
import json
import os
from contextlib import redirect_stderr, redirect_stdout
from unittest.mock import patch

from test_controller import PROJECT, Fixture

from scripts.raft_controller import ControllerError
from scripts.raft_controller.__main__ import main
from scripts.raft_controller.catalog import scan, snapshot
from scripts.raft_controller.config import load_manifest
from scripts.raft_controller.state import atomic_json, model_lock_path
from scripts.raft_controller.unsloth import Unsloth


class OperationTests(Fixture):
    def manifest(self):
        path = self.state.directory / "run.toml"
        text = (PROJECT / "config/raft-controller.example.toml").read_text()
        text = text.replace("REPLACE_WITH_API_MODEL_ID", "fixture-model")
        text = text.replace("http://127.0.0.1:8888", self.config["model"]["url"])
        text = text.replace(
            "REPLACE_WITH_EXACT_STATUS_MODEL_IDENTIFIER", "/fixture/model.gguf"
        )
        text = text.replace('review_base = "fbedbea"', 'review_base = "HEAD"')
        path.write_text(text)
        return path

    def invoke(self, *args):
        output, errors = io.StringIO(), io.StringIO()
        with redirect_stdout(output), redirect_stderr(errors):
            code = main(["--repo", str(self.repo), *args])
        return code, output.getvalue(), errors.getvalue()

    def test_manifest_accepts_pinned_profile(self):
        result = load_manifest(self.manifest(), scan(self.repo))
        self.assertEqual(result["model"]["load"]["n_ubatch"], 1024)

    def test_manifest_rejects_authorization_and_credential_errors(self):
        path = self.manifest()
        mutations = [
            lambda c: c["run"].update(tasks=[]),
            lambda c: c["run"].update(accepted=["m00-t02"]),
            lambda c: c["run"].update(tasks=["m99-t99"]),
            lambda c: c["model"].update(context=32768),
            lambda c: c["model"]["load"].update(model_path=""),
            lambda c: c["model"]["load"].update(model_path="REPLACE_MODEL"),
            lambda c: c["model"]["load"].update(gguf_variant="Q8_0"),
            lambda c: c["model"]["load"].update(cache_type_kv="f16"),
            lambda c: c["model"]["verify"].update(parallel_slots=2),
            lambda c: c["model"].update(handoff_tokens=110000),
            lambda c: c["run"].update(deadline_seconds=-1),
            lambda c: c["run"].update(max_attempts=4),
            lambda c: c["tasks"]["m00-t02"].update(phase="complete"),
            lambda c: c["tasks"]["m00-t02"].update(review_base=""),
            lambda c: c["tasks"]["m00-t02"].update(tests=[]),
            lambda c: c["tasks"]["m00-t02"].update(tests=[["sh", "-c", "cargo test"]]),
            lambda c: c["model"]["load"].update(hf_token="secret"),
        ]
        for mutate in mutations:
            config = copy.deepcopy(self.config)
            mutate(config)
            with self.subTest(config=config), patch(
                "scripts.raft_controller.config.tomllib.load", return_value=config
            ), self.assertRaises(ControllerError):
                load_manifest(path, scan(self.repo))

    def test_cli_scan_status_prepare_stop(self):
        code, output, _ = self.invoke("scan")
        self.assertEqual(code, 0)
        self.assertEqual(len(json.loads(output)), 2)
        self.assertEqual(
            self.invoke("prepare", "--task", "m00-t02", "--phase", "code_review")[0], 0
        )
        self.assertTrue(
            (self.state.directory / "prepared/m00-t02-code_review.json").is_file()
        )
        self.assertEqual(self.invoke("stop", "--after-phase")[0], 0)
        self.assertTrue(json.loads(self.invoke("status")[1])["stop_requested"])
        self.assertEqual(self.invoke("clear-stop")[0], 0)
        self.assertFalse(json.loads(self.invoke("status")[1])["stop_requested"])
        self.assertEqual(
            self.invoke("prepare", "--task", "missing", "--phase", "code_review")[0], 1
        )

    def test_preflight_is_read_only_unless_online(self):
        manifest = self.manifest()
        with patch("scripts.raft_controller.__main__.Unsloth") as backend:
            code, output, _ = self.invoke("preflight", "--manifest", str(manifest))
            self.assertEqual(code, 0)
            backend.assert_not_called()
            backend.return_value.status.return_value = {
                "model_identifier": "/fixture/model.gguf",
                "context_length": 131072,
            }
            code, output, _ = self.invoke(
                "preflight", "--manifest", str(manifest), "--online"
            )
            self.assertEqual(code, 0)
            self.assertTrue(json.loads(output)["model_contacted"])
            backend.return_value.reload.assert_not_called()

    def test_configure_discovers_identity_without_reload(self):
        path = self.state.directory / "discovered.toml"
        with patch("scripts.raft_controller.__main__.Unsloth") as backend:
            backend.return_value.status.return_value = {
                "model_identifier": "/fixture/model.gguf",
                "active_model": "fixture-model",
            }
            backend.return_value.json.return_value = {"data": [{"id": "fixture-model"}]}
            self.assertEqual(self.invoke("configure", "--output", str(path))[0], 0)
            backend.return_value.reload.assert_not_called()
            self.assertEqual(
                load_manifest(path, scan(self.repo))["model"]["model"], "fixture-model"
            )
            self.assertEqual(self.invoke("configure", "--output", str(path))[0], 1)
            backend.return_value.json.return_value = {
                "data": [{"id": "one"}, {"id": "two"}]
            }
            self.assertEqual(
                self.invoke(
                    "configure", "--output", str(path.with_name("ambiguous.toml"))
                )[0],
                1,
            )

    def test_smoke_cli_requires_workspace_and_reload(self):
        manifest = self.manifest()
        text = 'RAFT_RESULT {"task_id":"m00-t02","phase":"code_review","verdict":"READY","changed_paths":[],"findings":[],"handoff":"done"}'
        with patch("scripts.raft_controller.__main__.Unsloth") as backend, patch(
            "scripts.raft_controller.__main__.run_session",
            return_value=(text, "finished"),
        ):
            backend.return_value.reload.return_value = {"status": "loaded"}
            self.assertEqual(
                self.invoke("smoke", "--manifest", str(manifest), "--reload")[0], 0
            )
            self.assertEqual(backend.return_value.reload.call_count, 1)
            (self.state.directory / "workspace.json").unlink()
            self.assertEqual(
                self.invoke("smoke", "--manifest", str(manifest), "--reload")[0], 1
            )

    def test_cli_run_resume_use_selected_checkout(self):
        manifest = self.manifest()
        with patch("scripts.raft_controller.__main__.Runner") as runner:
            runner.return_value.run.return_value = "campaign"
            self.assertEqual(self.invoke("run", "--manifest", str(manifest))[0], 0)
            runner.return_value.run.assert_called_with(None)
            self.assertEqual(
                self.invoke("resume", "--manifest", str(manifest), "--run", "campaign")[
                    0
                ],
                0,
            )
            runner.return_value.run.assert_called_with("campaign")

    def test_dispatch_preview_and_smoke_leave_campaign_unadvanced(self):
        manifest = self.manifest()
        self.assertEqual(
            self.invoke(
                "prepare",
                "--task",
                "m00-t02",
                "--phase",
                "orchestrate",
                "--next-phase",
                "code_review",
            )[0],
            0,
        )
        packet = json.loads(
            (self.state.directory / "prepared/m00-t02-orchestrate.json").read_text()
        )
        self.assertIn('"selected_role": "raft-reviewer"', packet["prompt"])
        value = {
            "task_id": "m00-t02",
            "phase": "orchestrate",
            "verdict": "DONE",
            "selected_role": "raft-reviewer",
            "selected_skills": ["raft-rust-router", "raft-debug-review"],
            "changed_paths": [],
            "findings": [],
            "handoff": "Dispatch reviewer",
        }

        def harness(*args, **kwargs):
            args[3].requests = 1
            args[3].input_tokens = 4096
            return "RAFT_RESULT " + json.dumps(value), "finished"

        with patch("scripts.raft_controller.__main__.Unsloth") as backend, patch(
            "scripts.raft_controller.__main__.run_session", side_effect=harness
        ):
            backend.return_value.reload.return_value = {"verified": True}
            code, output, _ = self.invoke(
                "smoke", "--manifest", str(manifest), "--reload", "--dispatch"
            )
            self.assertEqual(code, 0)
            self.assertEqual(json.loads(output)["requests"], 1)
            value["selected_role"] = "raft-implementer"
            self.assertEqual(
                self.invoke(
                    "smoke", "--manifest", str(manifest), "--reload", "--dispatch"
                )[0],
                1,
            )
        self.assertEqual(self.state.rows("runs"), [])
        self.assertEqual(self.state.rows("tasks"), [])

    def test_legacy_dispatch_resume_does_not_inject_old_review_transcript(self):
        failed = False

        def harness(*args):
            nonlocal failed
            if not failed:
                failed = True
                atomic_json(
                    args[4] / "checkpoint.json",
                    {
                        "messages": [
                            {"role": "tool", "content": "OLD_WHOLE_REPOSITORY_DIFF"}
                        ]
                    },
                )
                raise ControllerError("old dispatcher interrupted")
            self.assertNotIn("OLD_WHOLE_REPOSITORY_DIFF", args[1]["prompt"])
            return self.harness(*args)

        runner, _backend = self.make_runner(harness)
        with self.assertRaises(ControllerError):
            runner.run()
        run_id = self.state.rows("runs")[0]["id"]
        with patch(
            "scripts.raft_controller.runner.execute",
            lambda *args: (0, "fixture: test\ntest result: ok. 1 passed"),
        ):
            runner.run(run_id)
        self.assertEqual(self.state.rows("runs")[0]["status"], "complete")

    def test_auth_and_remote_transport_validation(self):
        with patch.dict(os.environ, {}, clear=True), self.assertRaisesRegex(
            ControllerError, "Set UNSLOTH"
        ):
            Unsloth(self.config["model"])
        for url in (
            "ftp://localhost",
            "http://remote.invalid",
            "https://key:secret@remote.invalid",
        ):
            with self.assertRaises(ControllerError):
                Unsloth({"url": url})
        self.assertEqual(
            model_lock_path("http://localhost:8888/"),
            model_lock_path("http://127.0.0.1:8888"),
        )

    def test_exact_count_rejects_missing_or_approximate_values(self):
        with patch.dict(os.environ, {"UNSLOTH_API_KEY": "fixture"}):
            backend = Unsloth(self.config["model"])
        for value in (
            {},
            {"input_tokens": True},
            {"input_tokens": -1},
            {"input_tokens": "100"},
        ):
            with patch.object(backend, "json", return_value=value), self.assertRaises(
                ControllerError
            ):
                backend.count({"messages": []})

    def test_resume_uses_checkpoint_and_rejects_changed_manifest(self):
        self.config["run"]["max_sessions"] = 8
        fail = True

        def harness(*args):
            nonlocal fail
            if args[1]["phase"] == "code_review" and fail:
                fail = False
                atomic_json(
                    args[4] / "checkpoint.json",
                    {"messages": [{"role": "tool", "content": "uncertain edit"}]},
                )
                raise ControllerError("Disconnected")
            return self.harness(*args)

        runner, _backend = self.make_runner(harness)
        with self.assertRaisesRegex(ControllerError, "Disconnected"):
            runner.run()
        run_id = self.state.rows("runs")[0]["id"]
        with patch(
            "scripts.raft_controller.runner.execute",
            lambda *args: (0, "fixture: test\ntest result: ok. 1 passed"),
        ):
            runner.run(run_id)
        self.assertEqual(self.state.rows("runs")[0]["status"], "complete")
        self.config["run"]["max_sessions"] = 9
        with self.assertRaisesRegex(ControllerError, "manifest differs"):
            runner.run(run_id)

    def test_identical_continuations_stop_without_resetting_budget(self):
        def harness(*args):
            packet = args[1]
            if packet["phase"] == "orchestrate":
                return self.harness(*args)
            args[3].requests = 1
            value = {
                "task_id": packet["task_id"],
                "phase": packet["phase"],
                "verdict": "CONTINUE",
                "handoff": "same state",
                "changed_paths": [],
                "findings": [],
            }
            return "RAFT_RESULT " + json.dumps(value), "finished"

        runner, backend = self.make_runner(harness)
        runner.run()
        self.assertEqual(backend.reloads, 6)
        self.assertEqual(self.state.rows("tasks")[0]["phase"], "failed")

    def test_budget_deadline_and_ownership_cannot_accept(self):
        def harness(*args):
            (args[0] / "AGENTS.md").write_text("unauthorized")
            return self.harness(*args)

        runner, _backend = self.make_runner(harness)
        with self.assertRaisesRegex(ControllerError, "ownership violation"):
            runner.run()
        self.assertNotEqual(self.state.rows("tasks")[0]["phase"], "complete")

    def test_plan_audit_implementation_and_verification_pipeline(self):
        self.config["tasks"]["m00-t02"]["phase"] = "plan_review"
        runner, backend = self.make_runner()
        with patch(
            "scripts.raft_controller.runner.execute",
            lambda *args: (0, "fixture: test\ntest result: ok. 1 passed"),
        ):
            runner.run()
        self.assertEqual(self.state.rows("tasks")[0]["phase"], "complete")
        self.assertEqual(backend.reloads, 8)

    def test_d05_blocked_branch_does_not_stop_other_eligible_tasks(self):
        self.add_task("m01-t01", "None")
        self.add_task("m06-t01", "None")
        self.config["run"].update(tasks=["m01-t01", "m06-t01"], accepted=[])
        self.config["tasks"]["m01-t01"] = copy.deepcopy(self.config["tasks"]["m00-t02"])
        self.config["tasks"]["m06-t01"] = copy.deepcopy(self.config["tasks"]["m00-t02"])
        atomic_json(
            self.state.directory / "workspace.json", {"snapshot": snapshot(self.repo)}
        )
        runner, backend = self.make_runner()
        with patch(
            "scripts.raft_controller.runner.execute",
            lambda *args: (0, "fixture: test\ntest result: ok. 1 passed"),
        ):
            runner.run()
        phases = {row["id"]: row["phase"] for row in self.state.rows("tasks")}
        self.assertEqual(phases["m01-t01"], "complete")
        self.assertEqual(phases["m06-t01"], "code_review")
        self.assertEqual(self.state.rows("runs")[0]["status"], "blocked")
        self.assertEqual(backend.reloads, 4)

    def test_changed_source_invalidates_prior_review(self):
        reviewed = False

        def harness(*args):
            nonlocal reviewed
            result = self.harness(*args)
            if args[1]["phase"] == "code_review" and not reviewed:
                reviewed = True
                (self.state.directory / "stop-after-phase").touch()
            return result

        runner, _backend = self.make_runner(harness)
        run_id = runner.run()
        self.assertEqual(self.state.rows("tasks")[0]["phase"], "verification")
        (self.repo / "src").mkdir()
        (self.repo / "src/value.rs").write_text("changed after review")
        (self.state.directory / "stop-after-phase").unlink()
        with patch(
            "scripts.raft_controller.runner.execute",
            lambda *args: (0, "fixture: test\ntest result: ok. 1 passed"),
        ):
            runner.run(run_id)
        self.assertEqual(
            len(
                [s for s in self.state.rows("sessions") if s["phase"] == "code_review"]
            ),
            2,
        )
        self.assertEqual(self.state.rows("tasks")[0]["phase"], "complete")

    def test_model_cannot_choose_unauthorized_role(self):
        def harness(*args):
            text, reason = self.harness(*args)
            return text.replace('"raft-reviewer"', '"raft-implementer"'), reason

        runner, _backend = self.make_runner(harness)
        with self.assertRaisesRegex(ControllerError, "unauthorized role"):
            runner.run()

    def test_existing_live_pid_blocks_resume(self):
        runner, _backend = self.make_runner()
        (self.state.directory / "stop-after-phase").touch()
        run_id = runner.run()
        with self.state.db:
            self.state.db.execute(
                "INSERT INTO sessions(id,run_id,status,pid) VALUES (?,?,?,?)",
                ("orphan", run_id, "running", os.getpid()),
            )
        with self.assertRaisesRegex(ControllerError, "still be alive"):
            runner.run(run_id)

    def test_agent_blocker_is_preserved_without_acceptance(self):
        def harness(*args):
            args[3].requests = 1
            value = {
                "task_id": args[1]["task_id"],
                "phase": args[1]["phase"],
                "verdict": "BLOCKED",
                "handoff": "Owner decision required",
                "changed_paths": [],
                "findings": [],
            }
            return "RAFT_RESULT " + json.dumps(value), "finished"

        runner, _backend = self.make_runner(harness)
        runner.run()
        self.assertEqual(self.state.rows("tasks")[0]["phase"], "needs_decision")

    def test_hard_rollover_resumes_with_new_session_and_preserved_tool_result(self):
        rotated = False

        def harness(*args):
            nonlocal rotated
            if args[1]["phase"] == "code_review" and not rotated:
                rotated = True
                args[3].checkpoint = {
                    "messages": [{"role": "tool", "content": "last write completed"}]
                }
                return "", "rollover"
            return self.harness(*args)

        runner, backend = self.make_runner(harness)
        with patch(
            "scripts.raft_controller.runner.execute",
            lambda *args: (0, "fixture: test\ntest result: ok. 1 passed"),
        ):
            runner.run()
        sessions = self.state.rows("sessions")
        self.assertEqual(len({row["id"] for row in sessions}), 6)
        self.assertEqual(backend.reloads, 6)
        self.assertEqual(self.state.rows("tasks")[0]["phase"], "complete")
        checkpoint_result = json.loads(
            (
                self.state.directory / "sessions" / sessions[1]["id"] / "result.json"
            ).read_text()
        )
        self.assertIn("last write completed", checkpoint_result["handoff"])

    def test_soft_rollover_prefers_explicit_model_handoff(self):
        rotated = False

        def harness(*args):
            nonlocal rotated
            if args[1]["phase"] == "code_review" and not rotated:
                rotated = True
                value = {
                    "task_id": "m00-t02",
                    "phase": "code_review",
                    "verdict": "CONTINUE",
                    "handoff": "Reviewed codec; continue adverse fixtures",
                    "changed_paths": [],
                    "findings": [],
                }
                return "RAFT_RESULT " + json.dumps(value), "rollover"
            return self.harness(*args)

        runner, _backend = self.make_runner(harness)
        with patch(
            "scripts.raft_controller.runner.execute",
            lambda *args: (0, "fixture: test\ntest result: ok. 1 passed"),
        ):
            runner.run()
        session = self.state.rows("sessions")[1]
        result = json.loads(
            (
                self.state.directory / "sessions" / session["id"] / "result.json"
            ).read_text()
        )
        self.assertEqual(result["handoff"], "Reviewed codec; continue adverse fixtures")

    def test_planner_cannot_silently_expand_the_accepted_contract(self):
        self.config["tasks"]["m00-t02"]["phase"] = "plan"

        def harness(*args):
            if args[1]["phase"] != "plan":
                return self.harness(*args)
            contract = args[2] / "TASK.md"
            contract.write_text(
                contract.read_text() + "\nAdditional scope requested.\n"
            )
            result = {
                "task_id": "m00-t02",
                "phase": "plan",
                "verdict": "DONE",
                "handoff": "Scope revised",
                "changed_paths": [],
                "findings": [],
            }
            return "RAFT_RESULT " + json.dumps(result), "finished"

        runner, _backend = self.make_runner(harness)
        runner.run()
        self.assertEqual(self.state.rows("tasks")[0]["phase"], "needs_decision")
