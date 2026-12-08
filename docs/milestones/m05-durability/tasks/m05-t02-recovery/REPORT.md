# m05-t02 Execution Report: Conservative Crash Recovery

- **Task:** `m05-t02` — Recover validated logs without inventing commitment
- **Base revision:** `e84172b` (plus `m05-t02` working-tree deliverables)
- **Checklist:** 5/5 completed (`raft-reviewer` `READY` with 0 findings; `raft-verifier` `PASS`)
- **Predecessor check:** `m05-t01` confirmed `READY` + `PASS` (`docs/milestones/m05-durability/tasks/m05-t01-wal/REPORT.md`, `evidence/review.md`, `evidence/verification.md`).

## Summary of Changes Implemented

1. **`src/storage/recovery.rs`**:
   - Implemented `recover_node` / `recover_node_os` and `RecoveryOutcome` (`storage`, `hard_state`, `entries`, `truncated_torn_tail`, `truncated_bytes`).
   - Enforced fail-closed startup on missing node directory, missing `hardstate`, or missing WAL (no implicit fresh initialization).
   - Enforced `raft-design.md` §10.4 validation rules: valid magic, schema, bounded `payload_len`, valid CRC32C, contiguous 1-based `index`, non-decreasing `term >= 1`, and `term <= hard_state.current_term`.
   - Enforced the accepted conservative EOF-short-only tail policy: only demonstrably EOF-short trailing header/payload/checksum records (`StorageError::TruncatedWalRecord`) are truncated to the validated prefix and synchronized (`set_len` + `sync_file_retry`). Complete invalid records (including bad final CRC) and mid-log corruption refuse startup without scanning ahead.
   - Implemented `RecoveryOutcome::into_replication_core`, restoring `ReplicationCore` as `State::Follower` with `commit_index = 0` and `last_applied = 0` (`committed = 0`).
2. **`src/storage/mod.rs` & `src/storage/wal.rs`**:
   - Exported `pub mod recovery;` in `src/storage/mod.rs` and added `NonMonotonicEntryTerm` and `TermExceedsHardState` variants to `StorageError`.
   - Updated `decode_wal_record` to validate partial header fields (`magic`, `schema_version`, `record_type`, `entry_kind`, `payload_len`) as they become available before returning `TruncatedWalRecord`.
3. **`tests/raft_recovery.rs`**:
   - Added 7 integration tests covering:
     - Valid empty WAL + `hardstate` restoring `Follower` at `commit_index = 0, last_applied = 0`
     - WAL-only, `hardstate`-only, staging-only init (with retry), and empty final directory requiring explicit init
     - Every header/payload/trailer byte cut (`1..40`) truncating and syncing to the validated prefix
     - Valid prefix + complete bad final CRC refusing startup without truncation
     - Mid-log corruption refusing startup without scanning ahead
     - Invalid length, index gap, decreasing term, and `entry.term > hard_state.current_term` refusing startup
     - Non-empty log recovery restoring `current_term`, `voted_for`, and log while keeping `commit_index = 0`, `delivered = 0`, and `last_applied = 0`

## Validation Commands & Observed Output

- `cargo fmt --check`: PASS (exit 0)
- `cargo check`: PASS (exit 0)
- `cargo clippy --all-targets`: PASS (exit 0); 28 pre-existing warnings in `market`/`plots`, 0 warnings in `src/storage/` or `tests/raft_recovery.rs`.
- `cargo test --test raft_recovery -- --list`: PASS; 7 named tests (`7 tests, 0 benchmarks`).
- `cargo test --test raft_recovery`: PASS (`test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out`).
- `cargo test --test wal_format`: PASS (`test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out`).

## Deviations from Plan

- None.

## Residual Risks & Follow-Up

- Subprocess crash/failpoint matrix validation (`F03`, `F04`, `F11`, `F13`, `F15`, `F16`) belongs to `m05-t03`.
