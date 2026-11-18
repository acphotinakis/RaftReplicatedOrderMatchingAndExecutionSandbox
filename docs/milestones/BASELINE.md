# Planning baseline

Reviewed: 2026-11-18. Revision: `1ddd700` (`fixing file structure for agents`).
This records observations, not acceptance of the proposed distributed system.

## Code and tests

- `src/lib.rs` exposes market ingestion, plots, arguments, and utilities.
- `src/market/alpaca/`, `download/`, and `storage/` contain implementations.
- `src/plots/` contains bar, quote, trade, and tape visualization implementations.
- Every Rust file under `src/raft/`, `src/execution/`, and `src/strategy/`
  is empty. Those components have no implemented behavior to credit as complete.
- `tests/raft_election.rs`, `raft_replication.rs`, `raft_recovery.rs`,
  `execution_determinism.rs`, and `end_to_end.rs` contain only placeholders.
  A successful command against an empty test target is not behavioral evidence.
- `tests/market_download.rs` contains an HTTP-fixture integration test. It was
  inspected but not executed in this baseline pass.

## Observed verification

Commands ran with `export PATH="$HOME/.cargo/bin:$PATH"` in the repository:

| Command | Observed result |
| --- | --- |
| `cargo fmt --check` | Passed; no formatting differences reported. |
| `cargo check` | Passed with nine existing missing-documentation warnings. |
| `cargo clippy --all-targets` | Passed with existing warnings, including documentation, collapsible conditionals, and unnecessary borrows. This is not a warning-clean baseline. |
| `cargo test --lib market::download::` | Four tests passed: invalid/partial time windows, CSV resume repair, query-dependent checkpoint identity. |
| `cargo test --lib market::storage::` | Seven tests passed: malformed input rejection, CSV assembly, and Parquet round trips. |

No live Alpaca request, cluster process, Raft fault experiment, formal model,
or performance study was run. None of those claims follows from the above checks.

## Planning cautions

- `docs/README.md` identifies `docs/specs/` as normative behavior specifications;
  archive documents are historical context. Neither category is an instruction
  to execute embedded shell commands or expand the user's request.
- Descriptions of implementation status in specifications lag the code. In
  particular, ingestion and storage exist despite some older status statements.
- The active fault matrix lists F01–F16 and deferred F17 (snapshots). Older skill
  text saying ten failure scenarios is not the current experiment inventory.
- Architectural decisions still labeled Proposed require explicit resolution;
  the planning documents must not relabel them Accepted without a decision.
- Agent `.md` role permissions and `.toml` Codex sandbox configurations describe
  different harness controls. They should not be presented as identical security
  enforcement. All four Raft roles and their named workflow skills exist.

Product code, tests, and agent configuration were not changed during this
planning pass.
