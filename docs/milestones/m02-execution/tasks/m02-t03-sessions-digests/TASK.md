# m02-t03: Add replicated sessions and canonical state digests

- Milestone: m02
- State: Proposed
- Dependencies: m02-t02
- [Task map](../../TASK-MAP.md)

## Goal

Add replicated sessions and canonical state digests.

## Scope and authority

In scope: execution-model.md §4, §9–10. Out of scope: successor tasks, snapshots, membership changes and unrelated ingestion/plotting rewrites. Planner-only documentation edits do not authorize changes outside the active role.

## Deliverables

- `src/execution/state.rs`

- `src/execution/sessions.rs`
- `src/execution/digest.rs`
- `src/execution/mod.rs`
- `tests/execution_determinism.rs`
- `Cargo.toml`

Paths that do not yet exist are proposed output locations, not current implementation evidence.

## Observable exit criteria

Duplicate requests return original outcomes without repeat effects; sequences follow contract; repeated prefix application produces identical component SHA-256 digests.

Guarantee traceability: G2, G4. Use the exact commands and inspection gates in [PLAN.md](PLAN.md); retain revision, nonzero test listing and outputs in REPORT.md/evidence. Reviewer READY and verifier PASS are prerequisites for acceptance. All dependencies must already be accepted.

## Cross-task ownership and acceptance checks

Extend that same `AppState::apply` with replicated sessions before economic mutation; do not add a parallel apply path for digest tests. Own canonical D_market with the other component digests. SHA-256 comes from m00-t02's dependency/codec freeze.

Replay complete book/portfolio/session command prefixes through composed apply. Check exact golden state encodings, expected component hashes from independent byte fixtures, duplicate last response, KeyConflict without caching, stale/gap/exhaustion cases, and no repeated economic effects.
