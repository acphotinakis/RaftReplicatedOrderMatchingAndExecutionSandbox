# m05-t01: Implement bounded checksummed WAL records

- Milestone: m05
- State: Proposed
- Dependencies: m03
- [Task map](../../TASK-MAP.md)

## Goal

Implement bounded checksummed WAL records.

## Scope and authority

In scope: raft-design.md §10.1–10.3. Out of scope: successor tasks, snapshots, membership changes and unrelated ingestion/plotting rewrites. Planner-only documentation edits do not authorize changes outside the active role.

## Deliverables

- `src/storage/memory.rs`

- `src/storage/sync.rs`

- `src/storage/mod.rs`
- `src/storage/wal.rs`
- `src/storage/hard_state.rs`
- `src/lib.rs`
- `tests/wal_format.rs`
- `Cargo.toml`

Paths that do not yet exist are proposed output locations, not current implementation evidence.

## Observable exit criteria

Canonical record roundtrip and length bounds pass; short writes/interruption handled; hard state/truncation/append flush order is observable in tests.

Guarantee traceability: G1, G3, G4. Use the exact commands and inspection gates in [PLAN.md](PLAN.md); retain revision, nonzero test listing and outputs in REPORT.md/evidence. Reviewer READY and verifier PASS are prerequisites for acceptance. All dependencies must already be accepted.

## Cross-task ownership and acceptance checks

Implement against m00-t03's PersistToken protocol (transitively supplied by m03), raft-design §9.2: hardstate sync -> truncate sync -> append sync -> PersistCompleted -> dependent sends. `storage/sync.rs` owns the file/directory synchronization adapter. Linux is the reference durable primitive; weaker/macOS execution is labeled non-durable unless the required primitive is implemented and evidenced. Pin CRC32C implementation/version and WAL schema bounds here. The accepted staged-directory fresh initialization is an explicit deliverable, not implicit creation on missing files. Keep raft/storage.rs unexported, with no I/O placed there.

Assert actual call order with injected short writes/interruption/error and completion gating. Zero-length initialized WAL is valid; invalid hardstate is not fresh initialization. Physical sync semantics remain stated assumptions and recorded platform evidence.

The explicit memory-only persistence-port adapter in storage/memory.rs supports B3 without disk synchronization and emits the same logical completion contract, labeled non-durable. Its tests distinguish logical completion from physical synchronization; it can never certify G3.
