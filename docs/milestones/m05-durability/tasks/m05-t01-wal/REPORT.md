# m05-t01 Execution Report: Bounded Checksummed WAL Records

- **Task:** `m05-t01` — Implement bounded checksummed WAL records
- **Base revision:** `b441ec7` (plus `m05-t01` working-tree deliverables)
- **Checklist:** 5/5 completed (`raft-reviewer`: `READY` with 1 LOW non-blocking note; `raft-verifier`: `PASS`; see `evidence/review.md` and `evidence/verification.md`)
- **Predecessor check:** `m03-t01`, `m03-t02`, `m03-t03` all confirmed `READY` + `PASS` under `docs/milestones/m03-raft-core/tasks/*/evidence/`.

## Summary of Changes Implemented

1. **`Cargo.toml`**:
   - Pinned `crc32c = "0.6.9"` (Castagnoli CRC32C) and `libc = "0.2"` (platform sync primitives).
2. **`src/storage/sync.rs`**:
   - Implemented `DurabilityLabel` (`Durable` on Linux `fdatasync`/`fsync` + dir `fsync`; `NonDurable` on macOS `fcntl(F_FULLFSYNC)` non-reference platform, other platforms, and memory adapter).
   - Implemented `StorageIo` trait and `OsStorageIo` adapter with positioned `write_all_at` / `read_exact_at` looping on short writes and `EINTR`, plus `sync_file_retry` / `sync_dir_retry`.
3. **`src/storage/hard_state.rs`**:
   - Implemented canonical 22-byte big-endian `HardState` layout: `schema_version:u16 (1) | current_term:u64 | voted_for:u64 (0 = None) | crc32c:u32`.
   - Enforced atomic replacement (`hardstate.tmp` -> `sync_file` -> `rename` -> `sync_dir`) and strict validation (rejecting empty/truncated/oversized files, bad CRC32C, unsupported schema, and `voted_for == Some(0)`).
4. **`src/storage/wal.rs`**:
   - Implemented canonical big-endian WAL record layout (`WAL_MAGIC = 0x5257414C`, `WAL_SCHEMA_VERSION = 1`, `RECORD_TYPE_ENTRY = 1`, `ENTRY_KIND_NOOP = 0`, `ENTRY_KIND_COMMAND = 1`, `payload_len:u32`, `term:u64`, `index:u64`, `payload`, `crc32c:u32` over `schema_version..payload`).
   - Enforced `WalConfig { max_payload_len }` bounds, `Noop` zero-payload check, 1-based contiguous index and non-zero term validation, zero-length WAL validity, and `WalFile::truncate_from` + `WalFile::append` with positioned writes and sync.
5. **`src/storage/memory.rs`**:
   - Implemented `MemoryStorage` as an explicit non-durable `PersistencePort` adapter (`DurabilityLabel::NonDurable`) for `B3` that executes `HardState -> Truncate -> Append -> LogicalComplete(token)` in order and supports fault injection.
6. **`src/storage/mod.rs` & `src/lib.rs`**:
   - Exported `pub mod storage;` in `src/lib.rs`; kept `src/raft/storage.rs` unexported with zero I/O in `src/raft/`.
   - Implemented `PersistencePort`, `NodeStorage` (with explicit staged-directory fresh initialization `init_fresh` / `init_fresh_os` and fail-closed `open` / `open_os` with no implicit creation), and `drive_persist_batch` enforcing `PersistToken` gating and fail-stop `PersistFailed` delivery.
7. **`tests/wal_format.rs`**:
   - Added 8 integration tests covering canonical roundtrip, length bounds & corruption rejection, zero-length valid WAL & staged-directory fresh init, invalid hardstate rejection, short writes / `EINTR` / `WriteZero` handling, exact `hardstate -> truncate -> append` flush call order, `PersistToken` completion gating with `EffectCoordinator`, and `MemoryStorage` non-durable labeling.

## Validation Commands & Observed Output

- `cargo fmt --check`: PASS (exit 0)
- `cargo check`: PASS (exit 0)
- `cargo clippy --all-targets`: PASS (exit 0); 28 pre-existing warnings in `market`/`plots`, 0 warnings in `src/storage/` or `tests/wal_format.rs`.
- `cargo test --test wal_format -- --list`: PASS; 8 named tests (`8 tests, 0 benchmarks`).
- `cargo test --test wal_format`: PASS (`test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out`).

## Deviations from Plan

- None.

## Residual Risks & Follow-Up

- This task (`m05-t01`) runs on macOS (`DurabilityLabel::NonDurable { reason: "macos-f-fullfsync-non-reference-platform" }`); Linux `fdatasync`/`fsync` durability evidence and crash-recovery torn-tail truncation / mid-log corruption refusal belong to `m05-t02` and `m05-t03`.
