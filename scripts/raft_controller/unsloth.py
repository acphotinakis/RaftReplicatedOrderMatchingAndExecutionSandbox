"""Authenticated Unsloth lifecycle and exact pre-dispatch context gateway."""

import hashlib
import json
import os
import secrets
import threading
import time
from collections.abc import Iterator
from contextlib import contextmanager
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from typing import Any
from urllib.error import HTTPError, URLError
from urllib.parse import urlparse
from urllib.request import HTTPRedirectHandler, Request, build_opener

from . import ControllerError
from .metrics import RequestMetrics, save_metrics
from .state import atomic_json


class NoRedirect(HTTPRedirectHandler):
    """Never forward an authorization header to a redirect destination."""

    def redirect_request(
        self, req: Any, fp: Any, code: int, msg: str, headers: Any, newurl: str
    ) -> None:
        return None


class Unsloth:
    """Small version-tested HTTP adapter; credentials never enter persisted data."""

    def __init__(self, config: dict[str, Any]) -> None:
        self.config = config
        self.base = str(config["url"]).rstrip("/")
        parsed = urlparse(self.base)
        if parsed.scheme not in {"http", "https"} or parsed.username or parsed.password:
            raise ControllerError(
                "Unsloth URL must be HTTP(S), without embedded credentials"
            )
        if parsed.scheme == "http" and parsed.hostname not in {
            "localhost",
            "127.0.0.1",
            "::1",
        }:
            raise ControllerError("Remote Unsloth connections require HTTPS")
        env = str(config.get("key_env", "UNSLOTH_API_KEY"))
        self.key = os.environ.get(env, "")
        if not self.key:
            raise ControllerError(f"Set {env} to an Unsloth credential")
        self.opener = build_opener(NoRedirect())

    def open(self, path: str, payload: Any = None, timeout: float = 600) -> Any:
        """Open a request without disclosing error bodies or credentials."""
        request = Request(
            self.base + path,
            data=None if payload is None else json.dumps(payload).encode(),
            headers={
                "Authorization": f"Bearer {self.key}",
                "Content-Type": "application/json",
            },
        )
        try:
            return self.opener.open(request, timeout=timeout)
        except HTTPError as exc:
            exc.close()
            raise ControllerError(f"Unsloth {path}: HTTP {exc.code}") from exc
        except (URLError, TimeoutError, OSError) as exc:
            raise ControllerError(
                f"Unsloth {path}: connection failed ({type(exc).__name__})"
            ) from exc

    def json(self, path: str, payload: Any = None) -> dict[str, Any]:
        """Decode JSON and reject deferred errors returned with HTTP 200."""
        with self.open(path, payload) as response:
            try:
                value = json.load(response)
            except (ValueError, UnicodeError) as exc:
                raise ControllerError(f"Unsloth {path}: invalid JSON") from exc
        if (
            not isinstance(value, dict)
            or value.get("error")
            or value.get("status") in {"error", "failed"}
        ):
            raise ControllerError(f"Unsloth {path}: deferred error or invalid response")
        return value

    def status(self) -> dict[str, Any]:
        """Read runtime state without loading or interrupting the model."""
        return self.json("/api/inference/status")

    def reload(self) -> dict[str, Any]:
        """Explicitly unload without force-cancelling, then reload the pinned profile."""
        profile = dict(self.config["load"])
        current = self.status()
        identity = current.get("model_identifier") or current.get("active_model")
        if identity and identity != profile["model_path"]:
            raise ControllerError("Another model is active; refusing to replace it")
        # Unload is an idle check enforced by the server, including Desktop generations.
        if identity:
            self.json(
                "/api/inference/unload",
                {"model_path": identity, "force_cancel_active": False},
            )
        loaded = self.json("/api/inference/load", {**profile, "force_reload": True})
        deadline = time.monotonic() + float(self.config.get("ready_timeout", 600))
        while time.monotonic() < deadline:
            status = self.status()
            if (
                not status.get("loading")
                and status.get("model_identifier") == profile["model_path"]
            ):
                for field, expected in self.config["verify"].items():
                    if status.get(field) != expected:
                        raise ControllerError(
                            f"Reload profile mismatch/unverified setting: {field}"
                        )
                if status.get("spec_fallback_reason"):
                    raise ControllerError(
                        "Requested MTP decoding fell back to another mode"
                    )
                return {
                    "load_status": loaded.get("status"),
                    "verified": {
                        field: status[field] for field in self.config["verify"]
                    },
                }
            time.sleep(0.5)
        raise ControllerError("Unsloth model readiness deadline exceeded")

    def count(self, payload: dict[str, Any]) -> int:
        """Count the assembled messages and tools using the resident tokenizer."""
        result = self.json("/api/inference/chat/count_tokens", payload)
        expected_model = self.config.get("load", {}).get("model_path")
        if expected_model and result.get("model") != expected_model:
            raise ControllerError(
                "Tokenizer model identity does not match the pinned load"
            )
        count = result.get("input_tokens")
        if type(count) is not int or count < 0:
            raise ControllerError("Unsloth count endpoint omitted exact input_tokens")
        return count


class Gateway:
    """Forward only chat completions; gate each request before model execution."""

    def __init__(
        self, backend: Unsloth, config: dict[str, Any], directory: Path, phase: str = ""
    ) -> None:
        self.backend, self.config, self.directory = backend, config, directory
        self.phase = phase
        self.token = secrets.token_urlsafe(32)
        self.rotation = False
        self.failure = ""
        self.input_tokens: int | None = None
        self.requests = 0
        self.checkpoint: dict[str, Any] = {}
        self.lock = threading.Lock()
        self._progress_lock = threading.Lock()
        self._progress: dict[str, Any] = {}

    @property
    def output_tokens(self) -> int:
        """Reserve a smaller reply for the single-response dispatcher."""
        return (
            2048
            if self.phase == "orchestrate"
            else int(self.config.get("output_tokens", 8192))
        )

    def progress(self, stage: str | None = None, **fields: Any) -> dict[str, Any]:
        """Publish thread-safe stage/activity measurements without prompt contents."""
        with self._progress_lock:
            self._progress.update(fields)
            if stage is not None:
                self._progress["stage"] = stage
                self._progress["stage_started"] = time.time()
            self._progress["at"] = time.time()
            atomic_json(self.directory / "progress.json", self._progress)
            return dict(self._progress)

    def progress_info(self) -> dict[str, Any]:
        """Read current progress for terminal heartbeats."""
        with self._progress_lock:
            return dict(self._progress)

    def bound_tool_results(
        self, messages: list[dict[str, Any]]
    ) -> tuple[list[dict[str, Any]], int]:
        """Keep full results on disk while bounding each tool message in context."""
        bounded = []
        trimmed = 0
        for message in messages:
            if message.get("role") != "tool":
                bounded.append(message)
                continue
            content = message.get("content", "")
            raw = (
                content
                if isinstance(content, str)
                else json.dumps(content, ensure_ascii=False)
            ).encode()
            if len(raw) <= 16000:
                bounded.append(message)
                continue
            archive = (
                self.directory
                / "tool-results"
                / (hashlib.sha256(raw).hexdigest() + ".txt")
            )
            archive.parent.mkdir(parents=True, exist_ok=True)
            if not archive.exists():
                archive.write_bytes(raw)
            notice = f"[Controller capped this tool result. Full result: {archive}. Read relevant source ranges with limit <= 200 lines; omitted text has not been reviewed.]\n"
            bounded.append(
                {
                    **message,
                    "content": notice
                    + raw[: 16000 - len(notice.encode())].decode(errors="ignore"),
                }
            )
            trimmed += 1
        return bounded, trimmed

    def admit(self, payload: dict[str, Any]) -> dict[str, Any]:
        """Checkpoint and price a request, or reject before any generation starts."""
        if not isinstance(payload, dict) or not isinstance(
            payload.get("messages"), list
        ):
            raise ControllerError("Expected a chat request object with messages")
        payload = dict(payload)
        if self.phase == "orchestrate" and self.requests:
            raise ControllerError("Dispatcher attempted more than one model generation")
        payload["model"] = self.config["load"]["model_path"]
        payload["max_tokens"] = self.output_tokens
        payload.pop("max_completion_tokens", None)
        payload.update(context_overflow="error", enable_tools=False, mcp_enabled=False)
        if payload.get("stream") is True:
            options = payload.get("stream_options")
            payload["stream_options"] = {
                **(options if isinstance(options, dict) else {}),
                "include_usage": True,
            }
        if self.phase == "orchestrate":
            payload.pop("tools", None)
            payload["tool_choice"] = "none"
        payload["messages"], trimmed = self.bound_tool_results(payload["messages"])
        self.progress("counting_tokens", request=self.requests + 1)
        count = self.backend.count(payload)
        self.input_tokens = count
        self.requests += 1
        self.checkpoint = {
            "messages": payload.get("messages", []),
            "input_tokens": count,
            "request": self.requests,
            "at": time.time(),
        }
        atomic_json(self.directory / "checkpoint.json", self.checkpoint)
        atomic_json(
            self.directory / "usage.json",
            {
                "input_tokens": count,
                "estimated": False,
                "context": self.config["context"],
                "requests": self.requests,
                "trimmed_tool_results": trimmed,
                "input_limit": (
                    8192
                    if self.phase == "orchestrate"
                    else self.config.get("rotate_tokens", 100000)
                ),
                "output_limit": self.output_tokens,
            },
        )
        if self.phase == "orchestrate":
            if count > 8192:
                raise ControllerError(
                    f"Dispatcher input budget exceeded: {count} > 8192 tokens"
                )
            self.progress(
                "waiting_for_inference", input_tokens=count, request=self.requests
            )
            return payload
        hard = min(
            int(self.config.get("rotate_tokens", 100000)),
            int(self.config["context"]) - payload["max_tokens"] - 4096,
        )
        if count >= hard:
            self.rotation = True
            raise ControllerError("Context rollover required before generation")
        if count >= int(self.config.get("handoff_tokens", 85000)):
            self.rotation = True
            payload.pop("tools", None)
            payload.pop("tool_choice", None)
            payload["messages"] = [
                *payload["messages"],
                {
                    "role": "user",
                    "content": "Stop at this safe boundary. Return RAFT_RESULT with verdict CONTINUE and a concise "
                    "handoff of work, remaining steps, and uncertainties. Do not call tools.",
                },
            ]
            recounted = self.backend.count(payload)
            if recounted >= hard:
                raise ControllerError(
                    "Handoff does not fit; resume from saved checkpoint"
                )
        self.progress(
            "waiting_for_inference",
            input_tokens=count,
            request=self.requests,
            trimmed_tool_results=trimmed,
        )
        return payload

    @contextmanager
    def serve(self) -> Iterator[str]:
        """Expose a per-session loopback endpoint protected by an ephemeral token."""
        gateway = self

        class Handler(BaseHTTPRequestHandler):
            def log_message(self, format: str, *args: Any) -> None:
                return

            def do_POST(self) -> None:
                if (
                    self.path != "/v1/chat/completions"
                    or self.headers.get("Authorization") != f"Bearer {gateway.token}"
                ):
                    self.send_error(403)
                    return
                size = int(self.headers.get("Content-Length", "0"))
                if not 0 < size <= 8_000_000:
                    self.send_error(413)
                    return
                metric: RequestMetrics | None = None
                try:
                    payload = json.loads(self.rfile.read(size))
                    with gateway.lock:
                        payload = gateway.admit(payload)
                        metric = RequestMetrics(
                            gateway.requests, gateway.input_tokens or 0
                        )
                        save_metrics(gateway.directory, metric)
                        with gateway.backend.open(
                            "/v1/chat/completions", payload
                        ) as upstream:
                            self.send_response(200)
                            self.send_header(
                                "Content-Type",
                                upstream.headers.get(
                                    "Content-Type", "application/json"
                                ),
                            )
                            self.send_header("Connection", "close")
                            self.end_headers()
                            streaming = "text/event-stream" in upstream.headers.get(
                                "Content-Type", ""
                            )
                            last_progress = 0.0
                            while chunk := upstream.read1(65536):
                                metric.feed(chunk, streaming=streaming)
                                save_metrics(gateway.directory, metric)
                                if time.monotonic() - last_progress >= 2:
                                    info = gateway.progress_info()
                                    gateway.progress(
                                        (
                                            "receiving_response"
                                            if info.get("stage") != "receiving_response"
                                            else None
                                        ),
                                        last_response_at=time.time(),
                                    )
                                    last_progress = time.monotonic()
                                self.wfile.write(chunk)
                                self.wfile.flush()
                            metric.finish()
                            save_metrics(gateway.directory, metric, final=True)
                            gateway.progress("waiting_for_harness")
                except (ControllerError, ValueError, OSError) as exc:
                    if metric is not None:
                        metric.finish("failed")
                        save_metrics(gateway.directory, metric, final=True)
                    gateway.failure = str(exc)
                    gateway.progress("request_failed", error=str(exc))
                    if not self.wfile.closed:
                        try:
                            self.send_error(
                                400,
                                "Controller request rejected; inspect session state",
                            )
                        except OSError:
                            pass

        server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
        server.daemon_threads = True
        thread = threading.Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            yield f"http://127.0.0.1:{server.server_port}/v1"
        finally:
            server.shutdown()
            server.server_close()
            thread.join(timeout=5)
