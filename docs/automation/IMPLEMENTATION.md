# Controller implementation and verification

The controller is implemented under `scripts/raft_controller/`. Start with the
[operator guide](README.md); the [build plan](BUILD-PLAN.md) records the design
and intended acceptance scenarios.

Delivered behavior:

- Import all 24 current TASK/PLAN packages, validate their dependency DAG and
  expand milestone suppliers without manufacturing acceptance.
- Create an isolated local campaign checkout, preserving the current tracked
  diff and nonignored new files, with explicit role/skill inputs.
- Discover loaded Unsloth model IDs read-only, validate the corrected 128K
  profile, and explicitly unload/reload before every role session.
- Drive private OpenCode v2.3.0 sessions with injected role/skill bodies, scoped
  file tools, denied shell/subagent tools, and recorded native session IDs.
- Count messages and tools with the resident Unsloth tokenizer before forwarding
  generations; checkpoint, request handoffs, rotate sessions and recover from
  interrupted work with preserved budgets.
- Require review, controller-executed ordered validation, nonzero behavioral test
  counts and verifier PASS against the same source fingerprint. Store completion
  and its evidence identity atomically. Changed contracts require owner acceptance.
- Persist runs, phases, sessions, events and evidence in SQLite; provide status,
  a read-only local dashboard, stop-after-phase, resume, correction limits and
  identical-continuation detection.

## Observed verification

| Check | Result |
|---|---|
| Full controller suite, including loopback/native-harness tests | 72 passed |
| Controller production-module statement coverage (prior 71-test correction pass) | 1130 / 1247 statements, approximately 90.6% |
| Ruff check | PASS |
| Black formatting | PASS |
| Mypy strict, eleven production modules | PASS |
| `cargo fmt --check` | PASS |
| `cargo check` | PASS |
| `cargo clippy --all-targets` | Exit 0; 28 existing warnings in unchanged Rust files |
| `cargo test --test contracts` | 15 passed |
| `git diff --check` | PASS |

The native-harness tests use the installed OpenCode binary and a fake local
OpenAI-compatible streaming server. They prove private-session routing, actual
native-tool permissions (owned writes allowed; out-of-scope/reviewer edits and
shell attempts denied), session-ID recording and end-to-end campaign bookkeeping.
Other tests exercise hard/soft rollover, checkpoint recovery, stale review
invalidation, dependency/decision gates, nonzero-test acceptance and retry limits.

Python test tooling was reused from existing local installations/caches; no new
runtime dependency was added to the project. The test suite uses unittest and
the Python standard library.

## Live integration boundary

The initial live Qwen smoke was subsequently run by the user and its retained
logs inspected: it passed with 12690 input tokens, a successful native read, and a
clean terminal result. The campaign reload receipt confirmed the corrected 128K,
single-slot, q4_0/MTP settings. The first live orchestrator then spent context
reading a repository-wide review diff; that observation motivated the routing and
scope corrections below. The revised dispatch-only path has passed installed
OpenCode/fake-server tests; its live Qwen check is the new `smoke --reload
--dispatch` command. No live model reload was performed during this correction.

## Dispatch and review correction

- Dispatcher input contains role/router/repository instructions plus validated
  routing metadata; specialist contracts, reports, diffs and transcripts are not
  included. No dispatcher tools, one generation, 8192 input tokens, 2048 output
  tokens, and a 180-second harness deadline are enforced.
- Review artifacts contain task-scoped per-file patches and a separate filename/
  hash inventory of excluded historical changes. Supporting paths require an
  explicit manifest declaration. The same source fingerprint still gates review
  and verification; excluded bodies are not silently credited as reviewed.
- On the retained m00-t02 campaign snapshot, the initial dispatcher prompt shrank
  from 36503 to 14932 UTF-8 bytes. Review content shrank from 304061 bytes across
  50 files to 77137 bytes across 11 scoped files, with 39 changes inventoried.
  These are prompt/artifact sizes, not measured revised live token counts.
- Specialist tool results are capped at 16000 UTF-8 bytes in context, with full
  output archived and an explicit omission notice. Source can be read in smaller
  ranges; a capped result does not imply a complete review.
- Terminal heartbeats, validation-command announcements and dashboard stage/age
  fields distinguish observed work from a quiet model request. An older interrupted
  dispatch transcript is retained but not injected into specialist recovery.
- Regression coverage includes native tool-free dispatch, role budgets, scoped
  diff inclusion/exclusion, stable full-output archives, dispatch smoke validation,
  legacy resume compatibility and privacy-preserving progress reporting. Fake
  campaigns use an endpoint lease separate from the real Desktop instance.
- A subsequent live dispatch probe returned an empty one-token stop. Its retained
  request showed that OpenCode's `steps=1` option had appended MAX_STEPS_PROMPT as
  a trailing assistant prefill on the first call. That harness option is now
  omitted for dispatch; the gateway still enforces exactly one generation.
  Native-harness regression tests assert a trailing user request with no max-steps
  prefill, and empty replies retain completion diagnostics and fail explicitly.
- The next live dispatch produced the correct role/skill selection at 5606 input
  tokens in one request. It used `RAFT_RESULT` followed by a newline inside a
  Markdown fence, exposing an overly literal parser delimiter. The parser now
  accepts whitespace after the marker, with unchanged semantic checks. The saved
  live response was replayed through the corrected parser and validated against
  its reload receipt, request count and expected assignment; a PASS receipt was
  saved beside that smoke session without another model generation. Targeted
  regressions cover spaces, tabs, CRLF, newlines, fences and malformed final JSON.

No product milestone was executed, accepted, or marked complete by this work.
Existing Raft/execution implementation files were unchanged. The initial example
manifest authorizes m00-t02 review/verification only; a broader overnight task
range must be named explicitly in its run manifest.
