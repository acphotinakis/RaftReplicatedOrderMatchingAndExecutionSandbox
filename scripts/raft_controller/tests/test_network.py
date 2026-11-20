"""Loopback HTTP admission and read-only dashboard integration tests."""

import io
import json
import os
import queue
import threading
import unittest
from contextlib import contextmanager
from unittest.mock import patch
from urllib.error import HTTPError, URLError
from urllib.request import Request, urlopen

from test_controller import FakeBackend, Fixture, stream_response

from scripts.raft_controller import ControllerError
from scripts.raft_controller.metrics import read_metrics
from scripts.raft_controller.status import serve
from scripts.raft_controller.unsloth import Gateway, Unsloth


class TransportTests(Fixture):
    def test_transport_errors_do_not_disclose_response_or_key(self):
        with patch.dict(os.environ, {"UNSLOTH_API_KEY": "private-secret"}):
            backend = Unsloth(self.config["model"])
        for error in (
            HTTPError(backend.base, 401, "private-secret", {}, None),
            URLError("private-secret"),
        ):
            with patch.object(backend.opener, "open", side_effect=error):
                with self.assertRaises(ControllerError) as caught:
                    backend.open("/status")
                self.assertNotIn("private-secret", str(caught.exception))

        @contextmanager
        def malformed(*args, **kwargs):
            yield io.StringIO("not JSON")

        with patch.object(backend, "open", malformed), self.assertRaises(
            ControllerError
        ):
            backend.json("/status")

    def test_reload_rejects_runtime_mismatch(self):
        with patch.dict(os.environ, {"UNSLOTH_API_KEY": "fixture"}):
            backend = Unsloth(self.config["model"])
        identity = self.config["model"]["load"]["model_path"]
        with patch.object(
            backend,
            "status",
            return_value={"model_identifier": identity, "context_length": 32768},
        ), patch.object(
            backend, "json", return_value={"status": "ok"}
        ), self.assertRaisesRegex(
            ControllerError, "mismatch"
        ):
            backend.reload()

    @unittest.skipUnless(
        os.environ.get("RAFT_TEST_OPENCODE") == "1",
        "Loopback socket permission required",
    )
    def test_gateway_auth_streaming_and_admission_errors(self):
        class Backend(FakeBackend):
            def open(self, path, payload):
                self.payload = payload
                response = stream_response({"role": "assistant", "content": "fixture"})
                raw = response.read().replace(
                    b"data: [DONE]",
                    b'data: {"usage":{"completion_tokens":80},"timings":{"predicted_per_second":20,"prompt_per_second":200}}\n\ndata: [DONE]',
                )
                response.seek(0)
                response.write(raw)
                response.seek(0)
                return response

        gateway = Gateway(Backend(), self.config["model"], self.state.directory)
        with gateway.serve() as url:
            body = json.dumps({"messages": [], "stream": True}).encode()
            with self.assertRaises(HTTPError) as caught:
                urlopen(Request(url + "/chat/completions", data=body), timeout=5)
            self.assertEqual(caught.exception.code, 403)
            caught.exception.close()
            request = Request(
                url + "/chat/completions",
                data=body,
                headers={"Authorization": "Bearer " + gateway.token},
            )
            with urlopen(request, timeout=5) as response:
                self.assertIn(b"fixture", response.read())
            self.assertEqual(gateway.input_tokens, 100)
            self.assertTrue(gateway.backend.payload["stream_options"]["include_usage"])
            metrics = read_metrics(self.state.directory)
            self.assertEqual(metrics["output_tokens"], 80)
            self.assertEqual(metrics["generation_tps"], 20)
            self.assertEqual(metrics["prefill_tps"], 200)
            self.assertEqual(metrics["status"], "complete")
            invalid = Request(
                url + "/chat/completions",
                data=b"null",
                headers={"Authorization": "Bearer " + gateway.token},
            )
            with self.assertRaises(HTTPError) as caught:
                urlopen(invalid, timeout=5)
            self.assertEqual(caught.exception.code, 400)
            caught.exception.close()

    @unittest.skipUnless(
        os.environ.get("RAFT_TEST_OPENCODE") == "1",
        "Loopback socket permission required",
    )
    def test_dashboard_is_read_only_and_excludes_manifest(self):
        ready = queue.Queue()
        thread = threading.Thread(
            target=serve, args=(self.state.directory, 0, ready.put), daemon=True
        )
        thread.start()
        server = ready.get(timeout=5)
        base = f"http://127.0.0.1:{server.server_port}"
        try:
            with urlopen(base, timeout=5) as response:
                self.assertIn(b"Raft task tracker", response.read())
            with urlopen(base + "/api/status", timeout=5) as response:
                value = json.load(response)
                self.assertIn("tasks", value)
                self.assertNotIn("manifest", value)
            for request, expected in (
                (Request(base + "/missing"), 404),
                (Request(base, data=b"{}"), 501),
            ):
                with self.assertRaises(HTTPError) as caught:
                    urlopen(request, timeout=5)
                self.assertEqual(caught.exception.code, expected)
                caught.exception.close()
        finally:
            server.shutdown()
            thread.join(timeout=5)
