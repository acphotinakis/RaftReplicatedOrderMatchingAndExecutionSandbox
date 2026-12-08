# m07-t02 Execution Report: Measure Four Controlled Baselines and Tail Latency

- **Task:** `m07-t02` (`docs/milestones/m07-evaluation/tasks/m07-t02-benchmarks/TASK.md`, `PLAN.md`)
- **Base revision:** `03da5a3` (plus `m07-t01` and `m07-t02` working-tree deliverables)
- **Prerequisite check:** `m07-t01` confirmed `Accepted` (`READY` + `PASS` in `docs/milestones/m07-evaluation/tasks/m07-t01-campaign/REPORT.md`).

## Deliverables Implemented

1. `Cargo.toml` — Registered explicit `[[bench]]` targets (`harness = false`) for `matcher` (`scripts/bench/matcher.rs`) and `cluster` (`scripts/bench/cluster.rs`).
2. `scripts/bench/common.rs` — Shared deterministic `W4`-style workload and account generator (`Genesis` + 10 trading clients + `MarketEvent` + `SubmitOrder`), open-loop intended-arrival timing (`t_ack - t_scheduled`, `queue_delay_ns`, saturation tracking), raw logarithmic latency histogram, 95% bootstrap CI, and honest platform provenance (`perf_counters.available = false` on non-Linux hosts).
3. `scripts/bench/matcher.rs` — Single-node benchmark harness for `B1` (`AppState::apply` only, no sync/WAL/consensus) and `B2` (`AppState::apply` + `m05` `NodeStorage` WAL persistence, no consensus).
4. `scripts/bench/cluster.rs` — Three-node Raft cluster benchmark harness over loopback TCP (`PeerTransport`) reusing `m06` `NodeRuntime::spawn`: `B3` (`MemoryStorage`, `sync_enabled = false`, `non-durable`) and `B4` (`NodeStorage`, `sync_enabled = true`).
5. `scripts/run_benchmarks.sh` — Requires `--output <dir>`, runs `B1`–`B4` with identical workload/account parameters, verifies cross-baseline `workload_sha256`, `genesis_sha256`, `final_state_digest`, and mode-selection invariants, and writes `benchmark_summary.json`.
6. `tests/benchmark_contract.rs` — Integration tests verifying B1–B4 workload/account equality, sync exclusion (`B1`/`B3`) vs. inclusion (`B2`/`B4`), open-loop intended-arrival queueing/saturation, and rejection of absent platform controls or fabricated hardware counters.

## Implementer Validation Results

- `cargo fmt --check`: PASS (exit 0)
- `cargo check --all-targets`: PASS (exit 0)
- `cargo clippy --bench matcher --bench cluster --test benchmark_contract`: PASS (exit 0; 28 pre-existing warnings in `src/market/` and `src/plots/`, 0 warnings in `m07-t02` deliverables)
- `test "$(cargo test --test benchmark_contract -- --list | grep -c ': test$')" -ge 3`: PASS (`5` named tests listed)
- `cargo test --test benchmark_contract`: PASS (`5 passed; 0 failed; 0 ignored`)

No `evidence/` files were authored by the implementer; `evidence/performance/` is owned by `raft-verifier`.

## Reviewer (`raft-reviewer`) Assessment

- **Scope:** `Cargo.toml`, `scripts/bench/common.rs`, `scripts/bench/matcher.rs`, `scripts/bench/cluster.rs`, `scripts/run_benchmarks.sh`, `tests/benchmark_contract.rs`, `docs/milestones/m07-evaluation/tasks/m07-t02-benchmarks/REPORT.md`.
- **Findings:** 0 Critical, 0 High, 0 Medium, 0 Low. `B1`–`B4` reuse `AppState::apply`, `m05` `NodeStorage`, and `m06` `NodeRuntime` without duplicating consensus/matcher logic, share identical workload/account semantics, and report honest platform provenance.
- **Reviewer Verdict:** `READY`

## Verifier (`raft-verifier`) Gate Results

- `cargo fmt --check`: PASS (exit 0)
- `cargo check`: PASS (exit 0)
- `cargo clippy --all-targets`: PASS (exit 0; 28 pre-existing warnings in `src/market/` and `src/plots/`, 0 warnings in `m07-t02` deliverables)
- `cargo test --test benchmark_contract -- --list`: PASS (`5 tests, 0 benchmarks`)
- `cargo test --test benchmark_contract`: PASS (`5 passed; 0 failed; 0 ignored`)
- `bash scripts/run_benchmarks.sh --output docs/milestones/m07-evaluation/tasks/m07-t02-benchmarks/evidence/performance`: PASS (exit 0; `B1`–`B4` share `workload_sha256=85912bed...`, `genesis_sha256=f1538ffb...`, and `final_state_digest=57af67cf...`; `Darwin 25.6.0` `aarch64`, `Apple M5 Pro`, `perf_counters.available=false`, `durability_class=non-durable`, `g3_eligible=false`)
- **Evidence recorded at:**
  - `docs/milestones/m07-evaluation/tasks/m07-t02-benchmarks/evidence/performance/benchmark_summary.json`
  - `docs/milestones/m07-evaluation/tasks/m07-t02-benchmarks/evidence/performance/{b1,b2,b3,b4}.{json,log}`
- **Verifier Verdict:** `PASS`
