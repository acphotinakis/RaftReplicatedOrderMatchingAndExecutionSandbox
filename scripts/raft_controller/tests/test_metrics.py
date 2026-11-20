"""Inference metrics tests with controlled clocks and fragmented server responses."""

import json
import math
import tempfile
import unittest
from pathlib import Path

from scripts.raft_controller.metrics import (
    RequestMetrics,
    legacy_metrics,
    number,
    read_metrics,
    save_metrics,
)
from scripts.raft_controller.state import atomic_json


def frame(value):
    return b"data: " + json.dumps(value, ensure_ascii=False).encode() + b"\n\n"


class MetricsTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.directory = Path(self.temp.name)

    def tearDown(self):
        self.temp.cleanup()

    def test_backend_decode_rate_is_distinct_from_end_to_end_throughput(self):
        metric = RequestMetrics(1, 100, started=100)
        metric.feed(frame({"choices": [{"delta": {"role": "assistant"}}]}), now=101)
        self.assertIsNone(metric.values["first_output_seconds"])
        metric.feed(
            frame({"choices": [{"delta": {"reasoning_content": "thinking"}}]}), now=102
        )
        metric.feed(
            frame(
                {
                    "choices": [],
                    "usage": {
                        "completion_tokens": 80,
                        "completion_tokens_details": {"reasoning_tokens": 20},
                        "prompt_tokens_details": {"cached_tokens": 50},
                    },
                    "timings": {
                        "predicted_n": 80,
                        "predicted_ms": 4000,
                        "prompt_per_second": 200,
                    },
                }
            ),
            now=110,
        )
        value = metric.finish(now=110)
        self.assertEqual(value["generation_tps"], 20)
        self.assertEqual(value["request_output_tps"], 8)
        self.assertEqual(value["prefill_tps"], 200)
        self.assertEqual(value["output_tokens"], 80)  # Reasoning is not added again.
        self.assertEqual(value["reasoning_tokens"], 20)
        self.assertEqual(value["first_output_seconds"], 2)
        self.assertEqual(value["cached_tokens"], 50)

    def test_chunks_and_characters_are_never_counted_as_tokens(self):
        metric = RequestMetrics(1, 10, started=0)
        for _ in range(20):
            metric.feed(
                frame({"choices": [{"delta": {"content": "a whole sentence"}}]}), now=2
            )
        metric.feed(b"data: [DONE]\n\n", now=3)
        value = metric.finish(now=3)
        self.assertIsNone(value["output_tokens"])
        self.assertIsNone(value["generation_tps"])
        self.assertIsNone(value["request_output_tps"])

    def test_fragmented_utf8_crlf_and_multiline_data(self):
        metric = RequestMetrics(1, 10, started=0)
        raw = ': heartbeat\r\n\r\ndata: {"choices":[{"delta":{"content":"\u03bb"}}],\r\ndata: "usage":{"completion_tokens":4}}\r\n\r\ndata: [DONE]\r\n\r\n'.encode()
        for byte in raw:
            metric.feed(bytes([byte]), now=2)
        value = metric.finish(now=4)
        self.assertEqual(value["output_tokens"], 4)
        self.assertEqual(value["request_output_tps"], 1)
        self.assertEqual(value["first_output_seconds"], 2)
        self.assertEqual(value["parse_errors"], 0)

    def test_live_timings_update_without_adding_repeated_cumulative_counts(self):
        metric = RequestMetrics(2, 10, started=0)
        metric.feed(
            frame({"timings": {"predicted_n": 10, "predicted_ms": 1000}}), now=2
        )
        self.assertEqual(metric.values["generation_tps"], 10)
        metric.feed(
            frame({"timings": {"predicted_n": 30, "predicted_ms": 2000}}), now=3
        )
        self.assertEqual(metric.values["generation_tps"], 15)
        metric.feed(
            frame(
                {
                    "usage": {"completion_tokens": 32},
                    "choices": [{"finish_reason": "stop"}],
                }
            ),
            now=4,
        )
        metric.feed(
            frame({"timings": {"predicted_n": 30, "predicted_per_second": 15}}), now=4
        )
        value = metric.finish(now=4)
        self.assertEqual(value["output_tokens"], 32)
        self.assertEqual(value["output_source"], "provider_usage")

    def test_nonstreaming_json_and_zero_duration_are_safe(self):
        metric = RequestMetrics(1, 10, started=5)
        raw = json.dumps(
            {
                "choices": [{"message": {"content": "hello"}, "finish_reason": "stop"}],
                "usage": {"completion_tokens": 0},
            }
        ).encode()
        metric.feed(raw[:10], now=5, streaming=False)
        metric.feed(raw[10:], now=5, streaming=False)
        value = metric.finish(now=5)
        self.assertEqual(value["output_tokens"], 0)
        self.assertEqual(value["first_output_seconds"], 0)
        self.assertIsNone(value["request_output_tps"])

    def test_invalid_metrics_do_not_break_stream_and_incomplete_stream_is_labelled(
        self,
    ):
        metric = RequestMetrics(1, 0, started=0)
        metric.feed(b"data: {broken}\n\n", now=1)
        metric.observe(
            {"timings": {"predicted_per_second": math.nan, "prompt_per_second": -2}},
            now=1,
        )
        value = metric.finish(now=1)
        self.assertEqual(value["parse_errors"], 1)
        self.assertEqual(value["status"], "closed_without_finish")
        self.assertIsNone(value["generation_tps"])
        self.assertIsNone(value["prefill_tps"])
        self.assertIsNone(number(True))
        self.assertIsNone(number(10**1000))

    def test_failed_requests_and_frozen_duration(self):
        metric = RequestMetrics(1, 0, started=0)
        value = metric.finish("failed", now=4)
        self.assertEqual(value["status"], "failed")
        self.assertEqual(metric.sample(now=500)["elapsed_seconds"], 4)

    def test_bounded_parser_and_trailing_done(self):
        metric = RequestMetrics(1, 0, started=0)
        metric.feed(b"x" * 2_000_001, now=1)
        self.assertEqual(metric.buffer, b"")
        metric.feed(b"data: [DONE]", now=2)
        self.assertEqual(metric.finish(now=3)["status"], "complete")

    def test_persistence_and_matching_harness_fallback(self):
        metric = RequestMetrics(1, 10, started=0)
        metric.feed(b"data: [DONE]\n\n", now=4)
        metric.finish(now=4)
        save_metrics(self.directory, metric, final=True)
        self.assertTrue((self.directory / "metrics/request-0001.json").is_file())
        atomic_json(
            self.directory / "completion.json",
            {"step_index": 1, "tokens": {"output": 12, "reasoning": 5}},
        )
        value = read_metrics(self.directory)
        self.assertEqual(value["output_tokens"], 12)
        self.assertEqual(value["request_output_tps"], 3)
        self.assertIsNone(value["generation_tps"])
        atomic_json(
            self.directory / "completion.json",
            {"step_index": 2, "tokens": {"output": 99}},
        )
        self.assertIsNone(read_metrics(self.directory)["output_tokens"])

    def test_legacy_events_have_labelled_step_rate_and_never_fake_decode_rate(self):
        events = [
            {"type": "step_start", "timestamp": 1000, "part": {"messageID": "m1"}},
            {
                "type": "step_finish",
                "timestamp": 5000,
                "part": {
                    "messageID": "m1",
                    "reason": "stop",
                    "tokens": {"output": 20, "reasoning": 5, "cache": {"read": 90}},
                },
            },
        ]
        path = self.directory / "events.jsonl"
        path.write_text("\n".join(json.dumps(event) for event in events))
        value = legacy_metrics(self.directory)
        self.assertEqual(value["source"], "harness_step")
        self.assertEqual(value["request_output_tps"], 5)
        self.assertEqual(value["cached_tokens"], 90)
        self.assertEqual(value["output_tokens"], 20)
        self.assertIsNone(value["generation_tps"])
        path.write_text(json.dumps(events[1]))
        self.assertIsNone(legacy_metrics(self.directory)["request_output_tps"])

    def test_provider_counts_take_precedence_over_harness_fallback(self):
        metric = RequestMetrics(1, 0, started=0)
        metric.observe({"usage": {"completion_tokens": 100}}, now=1)
        metric.finish(now=2)
        save_metrics(self.directory, metric, final=True)
        atomic_json(
            self.directory / "completion.json",
            {"step_index": 1, "tokens": {"output": 77}},
        )
        self.assertEqual(read_metrics(self.directory)["output_tokens"], 100)
