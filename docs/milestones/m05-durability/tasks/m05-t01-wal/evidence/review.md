# m05-t01 Independent Review (`raft-reviewer`)

- **Task:** `m05-t01` — Implement bounded checksummed WAL records
- **Base revision:** `b441ec7` (plus working-tree deliverables)
- **Verdict:** **`READY`**

## Scope & Findings

- **Correctness & Safety:**
  - Canonical big-endian `HardState` (22 bytes, Castagnoli CRC32C) and `WAL` record framing (`WAL_MAGIC = 0x5257414C`, `WAL_SCHEMA_VERSION = 1`, `WalConfig { max_payload_len }`) are consistent and fail-closed on corruption, truncation, bad magic, unsupported schema, and `voted_for == Some(0)`.
  - Flush ordering (`HardState` -> `Truncate` -> `Append` -> `PersistCompleted`) and `PersistToken` gating are enforced in `NodeStorage` / `drive_persist_batch` and `MemoryStorage`.
  - Short writes and `EINTR` are retried in `OsStorageIo`; `WriteZero` and I/O errors fail-stop via `PersistFailed`.
  - `DurabilityLabel` accurately marks macOS (`F_FULLFSYNC` non-reference platform) and `MemoryStorage` as `NonDurable` while preserving Linux `fdatasync`/`fsync` + dir `fsync` as `Durable`.
  - Pure-core isolation preserved: zero I/O or floating-point types in `src/raft/` and `src/execution/`, and `src/raft/storage.rs` remains 0 bytes and unexported.
- **Non-Blocking Findings (1 LOW):**
  - **LOW:** Existing pre-existing clippy warnings remain in `src/market/` and `src/plots/` (0 warnings in `src/storage/` and `tests/wal_format.rs`). Non-blocking for `m05-t01`.
