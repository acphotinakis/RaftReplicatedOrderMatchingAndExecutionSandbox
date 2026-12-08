# m05-t03 Execution Report: Persistence-Before-Response Crash Failpoints

- **Task:** `m05-t03` — Validate persistence-before-response at crash boundaries
- **Base revision:** `04d5f09` (plus `m05-t03` working-tree deliverables)
- **Checklist:** 5/5 completed (`raft-reviewer` `READY` with 2 LOW non-blocking notes; `raft-verifier` `PASS`)
- **Predecessor check:** `m05-t02` confirmed `READY` + `PASS` (`docs/milestones/m05-durability/tasks/m05-t02-recovery/REPORT.md`, `evidence/review.md`, `evidence/verification.md`).

## Summary of Changes Implemented

1. **`src/storage/failpoints.rs`**:
   - Implemented `FailpointIo<S>` wrapping `StorageIo` with named failpoint boundaries (`FailpointTarget::{AppendWrite, SyncAppend, TruncateSetLen, SyncTruncate, SyncHardState, RenameHardState}`) and actions (`FailpointAction::{ReturnError, ProcessExit, PartialWriteAndExit}`).
   - Recorded `FailpointEvent` history and exposed `PlatformDurabilityReport` (`os`, `durability`, `g3_certifiable`), ensuring non-Linux platforms are explicitly labeled `non-durable` and `g3_certifiable = false`.
2. **`src/storage/mod.rs`**:
   - Exported `pub mod failpoints;`.
3. **`tests/storage_crashes.rs`**:
   - Implemented a subprocess storage crash harness (7 integration tests) consuming `EffectCoordinator` + `drive_persist_batch` to prove that failed/crashed persistence emits no `PersistCompleted` and releases no dependent `Effect::Send`, and that restart via `recover_node_os` retains the synchronized prefix with `commit_index = 0`:
     - `f03_append_before_sync_crash_and_recovery` (F03)
     - `f03_f13_append_partial_write_torn_tail_and_recovery` (F03/F13)
     - `sync_failpoint_error_halts_coordinator_without_dependent_sends`
     - `truncate_failpoint_crash_before_sync_and_recovery`
     - `rename_failpoint_hardstate_preserves_prior_atomic_state`
     - `f16_mid_log_corruption_subprocess_refuses_startup` (F16)
     - `platform_durability_label_never_claims_g3_on_non_linux`
4. **`scripts/test_storage_crashes.sh`**:
   - Implemented `--seed <N> --output <DIR>` harness script running the subprocess crash matrix, verifying non-empty history logs for all 7 scenarios, and recording platform sync primitive and `non-durable` / `durable` label in `manifest.txt`.

## Validation Commands & Observed Output

- `cargo fmt --check`: PASS (exit 0)
- `cargo check`: PASS (exit 0)
- `cargo clippy --all-targets`: PASS (exit 0); 0 warnings in `src/storage/` or `tests/storage_crashes.rs`.
- `cargo test --test storage_crashes -- --list`: PASS; 7 named tests (`7 tests, 0 benchmarks`).
- `cargo test --test storage_crashes`: PASS (`test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out`).
- `bash scripts/test_storage_crashes.sh --seed 1 --output docs/milestones/m05-durability/tasks/m05-t03-failpoints/evidence/crashes`: PASS (`All 7 storage crash scenarios verified (durability=non-durable, ...)`).

## Deviations from Plan

- None.

## Residual Risks & Follow-Up

- This run executes on macOS (`durability_label=non-durable`, `sync_primitive=macos-f-fullfsync-non-reference-platform`, `g3_certifiable=false`); Linux reference durability certification and full F04/F11/F15 process-level economic/replication tests belong to `m06-t03` and Linux hardware verification.
