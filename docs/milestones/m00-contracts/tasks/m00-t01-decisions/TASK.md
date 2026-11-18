# m00-t01: Resolve executable specification decisions

- Milestone: m00
- State: Proposed
- Dependencies: None
- [Task map](../../TASK-MAP.md)

## Goal

Resolve executable specification decisions.

## Scope and authority

In scope: docs/specs/architecture.md §12; execution-model.md §2, §5.3; raft-design.md §9–10. Out of scope: successor tasks, snapshots, membership changes and unrelated ingestion/plotting rewrites. Planner-only documentation edits do not authorize changes outside the active role.

## Deliverables

- `docs/milestones/m00-contracts/decisions/0001-executable-baseline.md`

Paths that do not yet exist are proposed output locations, not current implementation evidence.

## Observable exit criteria

Review acceptance records with no unresolved mandatory wire, effect ordering, recovery, or execution policy fields.

Guarantee traceability: G1, G2, G3, G4, G5. Use the exact commands and inspection gates in [PLAN.md](PLAN.md); retain revision, nonzero test listing and outputs in REPORT.md/evidence. Reviewer READY and verifier PASS are prerequisites for acceptance. All dependencies must already be accepted.
