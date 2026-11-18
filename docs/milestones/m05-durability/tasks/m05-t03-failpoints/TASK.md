# m05-t03: Validate persistence-before-response at crash boundaries

- Milestone: m05
- State: Proposed
- Dependencies: m05-t02
- [Task map](../../TASK-MAP.md)

## Goal

Validate persistence-before-response at crash boundaries.

## Scope and authority

In scope: raft-design.md §9; F03 storage certification and supporting F13/F16 fixtures. F04/F11/F15 process certification belongs to m06-t03. Out of scope: successor tasks, snapshots, membership changes and unrelated ingestion/plotting rewrites. Planner-only documentation edits do not authorize changes outside the active role.

## Deliverables

- `src/storage/mod.rs`

- `src/storage/failpoints.rs`
- `tests/storage_crashes.rs`
- `scripts/test_storage_crashes.sh`

Paths that do not yet exist are proposed output locations, not current implementation evidence.

## Observable exit criteria

Named append/sync/truncate/rename failpoints produce reproducible subprocess histories; failure halts dependent responses; restart retains synchronized protocol prefix under documented storage assumptions; full acknowledged economic effects are accepted in m06.

Guarantee traceability: G1, G3. Use the exact commands and inspection gates in [PLAN.md](PLAN.md); retain revision, nonzero test listing and outputs in REPORT.md/evidence. Reviewer READY and verifier PASS are prerequisites for acceptance. All dependencies must already be accepted.

## Cross-task ownership and acceptance checks

This task owns storage-level failure injection only. F03 file write-before-sync crash certification and supporting F13/F16 images use a subprocess storage harness, not a cluster driver. Full F04/F11/F15 economic and replication semantics belong to m06-t03. The harness consumes the m00 pure ordering contract to show failed persistence emits no completion authorizing sends.

Execute test_storage_crashes.sh on a declared platform and retain nonempty histories, sync primitive and outcomes. Unsupported durability platforms are labeled non-durable, never G3 PASS.
