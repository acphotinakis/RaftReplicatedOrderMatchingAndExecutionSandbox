# m05-t03: Validate persistence-before-response at crash boundaries

- Milestone: m05
- State: Proposed
- Dependencies: m05-t02
- [Task map](../../TASK-MAP.md)

## Goal

Validate persistence-before-response at crash boundaries.

## Scope and authority

In scope: raft-design.md §9; experiments.md F03,F04,F11,F13,F15,F16. Out of scope: successor tasks, snapshots, membership changes and unrelated ingestion/plotting rewrites. Planner-only documentation edits do not authorize changes outside the active role.

## Deliverables

- `src/storage/failpoints.rs`
- `tests/storage_crashes.rs`
- `scripts/test_storage_crashes.sh`

Paths that do not yet exist are proposed output locations, not current implementation evidence.

## Observable exit criteria

Named append/sync/truncate/rename failpoints produce reproducible subprocess histories; failure halts dependent responses; restart retains synchronized protocol prefix under documented storage assumptions; full acknowledged economic effects are accepted in m06.

Guarantee traceability: G1, G3. Use the exact commands and inspection gates in [PLAN.md](PLAN.md); retain revision, nonzero test listing and outputs in REPORT.md/evidence. Reviewer READY and verifier PASS are prerequisites for acceptance. All dependencies must already be accepted.
