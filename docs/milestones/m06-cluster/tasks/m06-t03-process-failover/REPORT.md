# m06-t03 Execution Report: Real-Process Leader Failure and Recovery

- **Task:** `m06-t03` — Demonstrate real-process leader failure and recovery
- **Base revision:** `b2514f5` (plus `m06-t01`, `m06-t02`, and `m06-t03` working-tree deliverables)
- **Predecessor check:** `m06-t02` confirmed accepted (`docs/milestones/m06-cluster/tasks/m06-t02-replay-client/REPORT.md`, reviewer `READY`, verifier `PASS`).

## Summary of Changes Implemented

1. **`tests/end_to_end.rs`**:
   - Implemented 6 multi-node end-to-end tests using durable `NodeStorage` (WAL + hardstate), bounded TCP `PeerTransport` on dynamically allocated ephemeral ports (`127.0.0.1:0`), `NodeOwner`, `RetryingClient`, and `m06-t01` `RuntimeFailpoint`s:
     - `f01_golden_reference_replay_three_nodes_converge` (`F01`)
     - `f02_crash_before_append_retries_safely` (`F02` via `RuntimeFailpoint::BeforeAppend`)
     - `f04_f05_crash_after_sync_and_after_majority_replication` (`F04`, `F05` via `RuntimeFailpoint::AfterDurableMajority`)
     - `f06_f07_crash_after_apply_before_reply_and_network_response_loss` (`F06` via `RuntimeFailpoint::AfterApplyBeforeReply` — deterministic, zero sleep timing — and `F07`)
     - `f11_f15_follower_catchup_and_full_cluster_cold_restart` (`F11`, `F15`)
     - `f08_f14_supporting_stale_leader_stepdown_and_quorum_loss` (`F08`/`F14` supporting re-observations)
   - Every test compares `DigestRecord` histories across all three nodes at every common applied index and asserts original retry outcomes.
2. **`scripts/run_cluster.sh`**:
   - Launches 3 independent `rromes node` processes using per-run temporary/explicit runtime roots, dynamically allocated free loopback ports (never fixed `7001–7003`), explicit PID files, bounded startup waits, and `EXIT`/`INT`/`TERM` traps for guaranteed child cleanup.
3. **`scripts/run_failover.sh`**:
   - Authoritative real-process lifecycle driver accepting `--output <DIR>` (and `--scenario`, `--timeout`), running `scripts/run_cluster.sh --smoke` + leaked-PID check, running `cargo test --test end_to_end` with `RROMES_E2E_EVIDENCE_DIR`, verifying all scenario logs, and recording the platform durability label honestly.
4. **`src/cli.rs` (bug fix surfaced by `run_cluster.sh`)**:
   - Moved `DigestSink::with_file_sink` initialization after `NodeStorage::init_fresh_os` / `NodeStorage::open_os` in `MarketCommand::Node` so `--init-fresh` does not collide with `create_dir_all` on the node directory.

## Validation Commands & Observed Output

- `cargo fmt --check`: PASS (exit 0)
- `cargo check`: PASS (exit 0)
- `cargo clippy --all-targets`: PASS (exit 0); 28 pre-existing warnings in `market`/`plots`, 0 warnings in `tests/end_to_end.rs` or `m06` modules.
- `cargo test --test end_to_end -- --list`: PASS (`6 tests, 0 benchmarks`).
- `cargo test --test end_to_end`: PASS (`6 passed; 0 failed; 0 ignored`).
- `./scripts/run_failover.sh --output /tmp/rromes_m06_t03_smoke`: PASS (exit 0, 9 scenario logs verified, `durability_label=non-durable` on macOS Darwin, 0 leaked PIDs; temp dir removed).

## Deviations from Plan

- Fixed `DigestSink::with_file_sink` ordering in `src/cli.rs` so `rromes node --init-fresh` initializes `NodeStorage` before creating `digest-<incarnation>.log` inside the node directory.
