"""Measure inference throughput without treating chunks or characters as tokens."""

import json
import math
import re
import time
from pathlib import Path
from typing import Any

from .state import atomic_json


def number(value: Any) -> float | None:
    """Accept finite nonnegative measurements, excluding booleans."""
    if isinstance(value, (int, float)) and not isinstance(value, bool):
        try:
            result = float(value)
        except (OverflowError, ValueError):
            return None
        if math.isfinite(result) and result >= 0:
            return result
    return None


def token_count(value: Any) -> int | None:
    """Accept explicit nonnegative integral token counts only."""
    return value if type(value) is int and 0 <= value <= 2**63 - 1 else None


def throughput(count: Any, seconds: Any) -> float | None:
    """Return a finite rate only when both its count and time are known."""
    tokens, duration = token_count(count), number(seconds)
    if tokens is None or duration is None or duration <= 0:
        return None
    return number(tokens / duration)


class RequestMetrics:
    """Incrementally inspect SSE while forwarding the original bytes unchanged."""

    def __init__(
        self, index: int, input_tokens: int, started: float | None = None
    ) -> None:
        self.started = time.monotonic() if started is None else started
        self.buffer = b""
        self.streaming = True
        self.last_saved = -math.inf
        self.done = False
        self.saw_done = False
        self.values: dict[str, Any] = {
            "request_index": index,
            "status": "running",
            "source": "gateway",
            "started_at": time.time(),
            "input_tokens": input_tokens,
            "output_tokens": None,
            "output_source": None,
            "reasoning_tokens": None,
            "generation_tps": None,
            "prefill_tps": None,
            "cached_tokens": None,
            "first_output_seconds": None,
            "elapsed_seconds": 0.0,
            "request_output_tps": None,
            "finish_reason": None,
            "parse_errors": 0,
        }

    def observe(self, value: Any, now: float) -> None:
        """Read provider usage/timings; never add reasoning to completion tokens."""
        if not isinstance(value, dict):
            return
        usage = value.get("usage")
        if isinstance(usage, dict):
            count = token_count(usage.get("completion_tokens"))
            if count is not None:
                self.values.update(output_tokens=count, output_source="provider_usage")
            details = usage.get("completion_tokens_details") or {}
            prompt = usage.get("prompt_tokens_details") or {}
            if isinstance(details, dict):
                self.values["reasoning_tokens"] = token_count(
                    details.get("reasoning_tokens")
                )
            if (
                isinstance(prompt, dict)
                and token_count(prompt.get("cached_tokens")) is not None
            ):
                self.values["cached_tokens"] = prompt["cached_tokens"]
        timings = value.get("timings")
        if isinstance(timings, dict):
            for source, target in (
                ("predicted_per_second", "generation_tps"),
                ("prompt_per_second", "prefill_tps"),
            ):
                rate = number(timings.get(source))
                if rate is not None:
                    self.values[target] = rate
            predicted = token_count(timings.get("predicted_n"))
            if (
                predicted is not None
                and self.values["output_source"] != "provider_usage"
            ):
                self.values.update(
                    output_tokens=predicted, output_source="server_timings"
                )
            if number(timings.get("predicted_per_second")) is None:
                milliseconds = number(timings.get("predicted_ms"))
                if predicted is not None and milliseconds and milliseconds > 0:
                    self.values["generation_tps"] = throughput(
                        predicted, milliseconds / 1000
                    )
            cache = token_count(timings.get("cache_n"))
            if cache is not None:
                self.values["cached_tokens"] = cache
        choices = value.get("choices") or []
        for choice in choices if isinstance(choices, list) else []:
            if not isinstance(choice, dict):
                continue
            if isinstance(choice.get("finish_reason"), str) and choice["finish_reason"]:
                self.values["finish_reason"] = choice["finish_reason"]
            delta = choice.get("delta") or choice.get("message") or {}
            if not isinstance(delta, dict):
                continue
            calls = delta.get("tool_calls") or []
            generated = any(
                delta.get(key) for key in ("content", "reasoning_content", "reasoning")
            )
            if isinstance(calls, list):
                generated = generated or any(
                    isinstance(call, dict)
                    and isinstance(call.get("function"), dict)
                    and (
                        call["function"].get("name")
                        or call["function"].get("arguments")
                    )
                    for call in calls
                )
            if generated and self.values["first_output_seconds"] is None:
                self.values["first_output_seconds"] = max(0, now - self.started)

    def _json(self, raw: bytes, now: float) -> None:
        try:
            self.observe(json.loads(raw), now)
        except (ValueError, UnicodeError):
            self.values["parse_errors"] += 1

    def feed(
        self, chunk: bytes, now: float | None = None, *, streaming: bool = True
    ) -> None:
        """Handle partial UTF-8, CRLF, multi-line SSE data and usage-only events."""
        current = time.monotonic() if now is None else now
        self.streaming = streaming
        self.buffer += chunk
        if len(self.buffer) > 2_000_000:
            self.buffer = b""
            self.values["parse_errors"] += 1
            return
        if not streaming:
            return
        while match := re.search(rb"\r?\n\r?\n", self.buffer):
            frame, self.buffer = (
                self.buffer[: match.start()],
                self.buffer[match.end() :],
            )
            data = b"\n".join(
                line[5:].lstrip(b" ")
                for line in frame.splitlines()
                if line.startswith(b"data:")
            )
            if data.strip() == b"[DONE]":
                self.saw_done = True
            elif data:
                self._json(data, current)
        self.sample(current)

    def sample(self, now: float | None = None) -> dict[str, Any]:
        """Compute observed output/request-time throughput, including prefill and I/O."""
        if not self.done:
            current = time.monotonic() if now is None else now
            elapsed = max(0.0, current - self.started)
            self.values["elapsed_seconds"] = elapsed
            output = self.values["output_tokens"]
            self.values["request_output_tps"] = throughput(output, elapsed)
            self.values["updated_at"] = time.time()
        return dict(self.values)

    def finish(
        self, status: str = "complete", now: float | None = None
    ) -> dict[str, Any]:
        """Freeze elapsed time; a stream error is never labelled complete."""
        current = time.monotonic() if now is None else now
        if not self.streaming and self.buffer:
            self._json(self.buffer, current)
            self.buffer = b""
        elif self.streaming and self.buffer.startswith(b"data:"):
            raw = self.buffer[5:].strip()
            if raw == b"[DONE]":
                self.saw_done = True
            else:
                self._json(raw, current)
            self.buffer = b""
        self.sample(current)
        self.values["status"] = (
            "closed_without_finish"
            if status == "complete"
            and self.streaming
            and not self.saw_done
            and not self.values["finish_reason"]
            else status
        )
        self.done = True
        return dict(self.values)


def legacy_metrics(directory: Path) -> dict[str, Any] | None:
    """Recover labelled step-level rates from bounded tails of older event logs."""
    path = directory / "events.jsonl"
    if not path.is_file():
        return None
    size = path.stat().st_size
    with path.open("rb") as handle:
        handle.seek(max(0, size - 131072))
        if size > 131072:
            handle.readline()
        lines = handle.read().splitlines()
    starts: dict[str, float] = {}
    latest: dict[str, Any] | None = None
    for line in lines:
        try:
            event = json.loads(line)
        except (ValueError, UnicodeError):
            continue
        if not isinstance(event, dict):
            continue
        part = event.get("part") or {}
        if not isinstance(part, dict):
            continue
        stamp = number(event.get("timestamp"))
        if stamp is None:
            continue
        key = str(part.get("messageID", "step"))
        if event.get("type") == "step_start":
            starts[key] = stamp
        if event.get("type") != "step_finish":
            continue
        usage = part.get("tokens") or {}
        if not isinstance(usage, dict):
            continue
        output = token_count(usage.get("output"))
        elapsed = max(0, stamp - starts[key]) / 1000 if key in starts else None
        cache = usage.get("cache") or {}
        latest = {
            "source": "harness_step",
            "status": "complete",
            "output_source": "harness",
            "input_tokens": None,
            "output_tokens": output,
            "generation_tps": None,
            "prefill_tps": None,
            "elapsed_seconds": elapsed,
            "first_output_seconds": None,
            "request_output_tps": throughput(output, elapsed),
            "cached_tokens": (
                token_count(cache.get("read")) if isinstance(cache, dict) else None
            ),
            "finish_reason": part.get("reason"),
            "updated_at": stamp / 1000,
        }
    return latest


def read_metrics(directory: Path) -> dict[str, Any] | None:
    """Read live wire metrics, falling back to the last completed harness step."""
    path = directory / "metrics.json"
    if path.is_file():
        value = json.loads(path.read_text())
        if not isinstance(value, dict):
            return legacy_metrics(directory)
        # SDK counts are a fallback only, never a replacement for backend usage.
        completion = directory / "completion.json"
        if (
            value.get("output_tokens") is None
            and value.get("status") == "complete"
            and completion.is_file()
        ):
            result = json.loads(completion.read_text())
            if result.get("step_index") == value.get("request_index"):
                usage = result.get("tokens") or {}
                output = (
                    token_count(usage.get("output"))
                    if isinstance(usage, dict)
                    else None
                )
                if output is not None:
                    elapsed = value.get("elapsed_seconds")
                    value.update(
                        output_tokens=output,
                        output_source="harness",
                        request_output_tps=throughput(output, elapsed),
                    )
        return value
    return legacy_metrics(directory)


def save_metrics(
    directory: Path, metric: RequestMetrics, *, final: bool = False
) -> None:
    """Publish at most once a second while streaming; retain final request receipts."""
    now = time.monotonic()
    if final or now - metric.last_saved >= 1:
        value = metric.sample()
        atomic_json(directory / "metrics.json", value)
        if final:
            atomic_json(
                directory / "metrics" / f"request-{value['request_index']:04}.json",
                value,
            )
        metric.last_saved = now
