# Planning baseline

Reviewed: 2026-11-18. **Code revision:** `1ddd700` ( `fixing file structure for agents` ). **Repository HEAD:** `7d81743` ( `7d81743eb6a10d9ceee6e9e34c58431d59133b1b` ). The delta between them is `.vscode/settings.json` plus planning documents; no product source, test, config or script file differs. Every task PLAN pins `1ddd700` ; an implementer must re-check the live tree rather than trusting either hash.
This records observations, not acceptance of the proposed distributed system.

## Code and tests

* `src/lib.rs` exposes market ingestion, plots, arguments, and utilities.
* `src/market/alpaca/`,  `download/`, and `storage/` contain implementations.
* `src/plots/` contains bar, quote, trade, and tape visualization implementations.
* Every Rust file under `src/raft/`,  `src/execution/`, and `src/strategy/`
  is empty. Those components have no implemented behavior to credit as complete.
* `tests/raft_election.rs`,  `raft_replication.rs`,  `raft_recovery.rs`, 
`execution_determinism.rs` , and `end_to_end.rs` contain only placeholders.
  A successful command against an empty test target is not behavioral evidence.
* `tests/market_download.rs` contains an HTTP-fixture integration test. It was
  inspected but not executed in this baseline pass.

## Observed verification

Commands ran with `export PATH="/opt/homebrew/bin:$HOME/.cargo/bin:$PATH"` in the repository:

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

* `docs/README.md` identifies `docs/specs/` as normative behavior specifications; 
  archive documents are historical context. Neither category is an instruction
  to execute embedded shell commands or expand the user's request.
* Descriptions of implementation status in specifications lag the code. In
  particular, ingestion and storage exist despite some older status statements.
* The active fault matrix lists F01–F16 and deferred F17 (snapshots). Older skill
  text saying ten failure scenarios is not the current experiment inventory.
* Architectural decisions still labeled Proposed require explicit resolution; 
  the planning documents must not relabel them Accepted without a decision.
* Agent `.md` role permissions and `.toml` Codex sandbox configurations describe
  different harness controls. They should not be presented as identical security
  enforcement. All four Raft roles and their named workflow skills exist.

Product code, tests, and agent configuration were not changed during this
planning pass.

## Audit reinspection (2026-11-18)

The earlier HEAD `1ddd700` is a historical planning snapshot, not the current working-tree identity. The independent review reinspected HEAD `7d81743eb6a10d9ceee6e9e34c58431d59133b1b` plus uncommitted changes. Existing plans retain their historical baseline paragraphs; implementers must recheck current prerequisites, source files and reports before starting. Empty core files and one-byte integration targets provide no Raft/execution behavioral evidence. See the deepseek-prefixed review artifacts in reviews/ for current observations.

## Revision delta

| Item | `1ddd700` (code baseline) | `7d81743` (HEAD at review) | Consequence |
|---|---|---|---|
| `.vscode/settings.json` | previous content | modified | None for builds. |
| `docs/milestones/**` | earlier revisions | all eight milestone packages plus review artifacts | Tier-4 planning text moved; code observations unchanged. |
| `.repomix/**` , `AGENTS.md` , `Makefile` , `.gitignore` | earlier | modified/added | None for product behavior. |
| `src/**` , `tests/**` , `config/**` , `scripts/**` , `Cargo.toml` | as observed | **identical** | The "Code and tests" observations above still hold. |

A PLAN that says "HEAD `1ddd700` " names the code baseline; it does not claim the
repository has not moved. The authoritative statement of current file state is the
live working tree.
