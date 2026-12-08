# m07-t01 Execution Report: Package Reproducible Correctness Campaign

- **Task:** `m07-t01` (`docs/milestones/m07-evaluation/tasks/m07-t01-campaign/TASK.md`, `PLAN.md`)
- **Base revision:** `03da5a3` (plus `m07-t01` working-tree deliverables)
- **Prerequisite check:** `m06` (`m06-t01..t03`) confirmed `Accepted` (`READY` + `PASS`) in `docs/milestones/m06-cluster/TASK-MAP.md` and `docs/milestones/m06-cluster/tasks/*/REPORT.md`.

## Deliverables Implemented

1. `Cargo.toml` — Registered explicit `[[bin]]` targets for `raft_replicated_order_matching_and_execution_sandbox` (`src/main.rs`) and `check-digest-history` (`scripts/check_digest_history.rs`).
2. `scripts/check_digest_history.rs` — Offline common-index digest history checker consuming `m04`/`m06` `DigestRecord` JSONL/JSON histories via `--input <PATH>... --output <PATH>`. Validates:
   - Non-empty input with at least 2 distinct `(node, incarnation)` streams and `index >= 1`.
   - Contiguous per-incarnation index ranges starting at index `1` (`missing_index` / `non_monotonic_index`).
   - Term monotonicity within each `(node, incarnation)` stream (`term_regression`).
   - Exact equality of `term`, `d_log`, `d_state`, and `component_digests` at **every** common index (not only the final `Status` hash).
3. `tests/fixtures/digest_history/` — Adverse and baseline fixtures:
   - `valid_3node.jsonl`
   - `missing_internal_index.jsonl`
   - `term_mismatch.jsonl`
   - `log_mismatch.jsonl`
   - `equal_final_earlier_mismatch.jsonl`
   - `component_mismatch.jsonl`
4. `scripts/run_fault_campaign.sh` — Reproducible correctness campaign runner requiring `--output <dir>` (with optional `--seed` and `--group all|core|simulation|file|process`). Executes `core`, `simulation`, `file`, and `process` groups covering `F01–F16` (marking `F17` as `DEFERRED`), runs `check-digest-history`, emits `campaign_manifest.json` (`experiments.md` §8 schema), records honest platform durability labels (`non-durable` for `Core`/`Sim` and on non-Linux hosts such as macOS `Darwin`; `g3_eligible=false` when `non-durable`), and propagates nonzero failures.
5. `tests/fault_campaign.rs` — Integration tests exercising `check-digest-history` (`--help`, valid 3-node fixture, missing internal index, term/log mismatches, equal final hashes hiding earlier mismatch, component digest mismatch with matching state hash, single-stream/empty rejection) and `scripts/run_fault_campaign.sh` CLI argument validation.

## Implementer Validation Results

- `cargo fmt --check`: PASS (exit 0)
- `cargo check`: PASS (exit 0)
- `cargo clippy --bin check-digest-history --test fault_campaign`: PASS (exit 0; 28 pre-existing warnings in `src/market/` and `src/plots/`, 0 warnings in `scripts/check_digest_history.rs` or `tests/fault_campaign.rs`)
- `test "$(cargo test --test fault_campaign -- --list | grep -c ': test$')" -ge 5`: PASS (`7` named tests listed)
- `cargo test --test fault_campaign`: PASS (`7 passed; 0 failed; 0 ignored`)

No `evidence/` files were authored by the implementer; `evidence/correctness/` is owned by `raft-verifier`.

## Reviewer (`raft-reviewer`) Assessment

- **Scope:** `Cargo.toml`, `scripts/check_digest_history.rs`, `scripts/run_fault_campaign.sh`, `tests/fixtures/digest_history/`, `tests/fault_campaign.rs`, `docs/milestones/m07-evaluation/tasks/m07-t01-campaign/REPORT.md`.
- **Findings:** 0 Critical, 0 High, 0 Medium, 0 Low. Pure core isolation (`src/raft/`, `src/execution/`), integer-only pricing, and `experiments.md` §9.1 scenario ownership boundaries are preserved.
- **Reviewer Verdict:** `READY`

## Verifier (`raft-verifier`) Gate Results

- `cargo fmt --check`: PASS (exit 0)
- `cargo check`: PASS (exit 0)
- `cargo clippy --all-targets`: PASS (exit 0; 28 pre-existing warnings in `src/market/` and `src/plots/`, 0 warnings in `m07-t01` deliverables)
- `cargo test --test fault_campaign -- --list`: PASS (`7 tests, 0 benchmarks`)
- `cargo test --test fault_campaign`: PASS (`7 passed; 0 failed; 0 ignored`)
- `bash scripts/run_fault_campaign.sh --output docs/milestones/m07-evaluation/tasks/m07-t01-campaign/evidence/correctness`: PASS (exit 0; `group=all`, `durability=non-durable` on `Darwin 25.6.0` `arm64`, `g3_eligible=false` for all groups on macOS; `F01–F16` `PASS`, `F17` `DEFERRED`)
- **Evidence recorded at:**
  - `docs/milestones/m07-evaluation/tasks/m07-t01-campaign/evidence/correctness/campaign_manifest.json`
  - `docs/milestones/m07-evaluation/tasks/m07-t01-campaign/evidence/correctness/digest_history_check.json`
  - `docs/milestones/m07-evaluation/tasks/m07-t01-campaign/evidence/correctness/{core,simulation,file,process}/`
- **Verifier Verdict:** `PASS`
