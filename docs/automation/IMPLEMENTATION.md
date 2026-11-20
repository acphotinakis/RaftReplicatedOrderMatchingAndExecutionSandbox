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
| Full controller suite, including loopback/native-harness tests | 57 passed |
| Controller production-module statement coverage | 971 / 1078 statements, approximately 90.1% |
| Ruff check | PASS |
| Black formatting | PASS |
| Mypy strict, ten production modules | PASS |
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

No live Qwen generation or Unsloth model reload was performed. `UNSLOTH_API_KEY`
was absent from the execution environment. The live adapter was checked against
the installed Unsloth route/schema implementation, but lifecycle authentication,
runtime-profile reporting, exact tokenizer identity and a full live Qwen tool loop
remain to be confirmed by the documented `preflight --online` and `smoke --reload`
commands. These commands fail explicitly on unavailable routes or mismatched
settings. Fake-server success does not establish live-model reliability.

No product milestone was executed, accepted, or marked complete by this work.
Existing Raft/execution implementation files were unchanged. The initial example
manifest authorizes m00-t02 review/verification only; a broader overnight task
range must be named explicitly in its run manifest.
