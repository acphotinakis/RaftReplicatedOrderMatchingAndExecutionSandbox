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
