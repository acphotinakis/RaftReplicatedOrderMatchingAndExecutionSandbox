# m05-t02: Recover validated logs without inventing commitment

- Milestone: m05
- State: Proposed
- Dependencies: m05-t01
- [Task map](../../TASK-MAP.md)

## Goal

Recover validated logs without inventing commitment.

## Scope and authority

In scope: raft-design.md §10.4–10.5; limitations.md §4.3. Out of scope: successor tasks, snapshots, membership changes and unrelated ingestion/plotting rewrites. Planner-only documentation edits do not authorize changes outside the active role.

## Deliverables

- `src/storage/mod.rs`

- `src/storage/recovery.rs`
- `tests/raft_recovery.rs`

Paths that do not yet exist are proposed output locations, not current implementation evidence.

## Observable exit criteria

Every byte-cut tail fixture yields approved prefix or refusal; mid-log corruption refuses startup; term/vote restored while commit/apply start at zero.

Guarantee traceability: G1, G3, G4. Use the exact commands and inspection gates in [PLAN.md](PLAN.md); retain revision, nonzero test listing and outputs in REPORT.md/evidence. Reviewer READY and verifier PASS are prerequisites for acceptance. All dependencies must already be accepted.

## Cross-task ownership and acceptance checks

Use the accepted conservative EOF-short crash model and staged fresh-init transaction. Never infer commitment from surviving valid unsynced records; restore follower term/vote/log with commit/applied zero and wait for Raft commitment.

Fixtures include valid empty WAL+hardstate; WAL-only; hardstate-only; staging-only initialization; empty final directory requiring explicit init; every header/payload/trailer byte cut; valid prefix+complete bad final CRC; mid-log corruption; invalid length/index/term. Only demonstrably EOF-short final records truncate+sync; complete invalid records refuse startup.
