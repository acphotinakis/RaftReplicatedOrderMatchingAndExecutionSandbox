# m00-t01: Resolve executable specification decisions

- Milestone: m00
- State: Complete (documentation only; independent READY and verification PASS)
- Dependencies: None
- [Task map](../../TASK-MAP.md)

## Goal

Resolve executable specification decisions.

## Scope and authority

In scope: docs/specs/architecture.md §12; execution-model.md §2, §5.3; raft-design.md §9–10. Out of scope: successor tasks, snapshots, membership changes and unrelated ingestion/plotting rewrites. Planner-only documentation edits do not authorize changes outside the active role.

## Deliverables

- `docs/specs/architecture.md`
- `docs/specs/raft-design.md`
- `docs/specs/execution-model.md`
- `docs/specs/experiments.md`
- `docs/specs/limitations.md`

- `docs/milestones/m00-contracts/decisions/0001-executable-baseline.md`

Paths that do not yet exist are proposed output locations, not current implementation evidence.

## Observable exit criteria

m00-t01 is complete only when all of the following hold:

1. The project owner has **explicitly accepted every mandatory field** in the m00 ADR (execution contract, OHLCV conversion, command encoding, persist effect contract, reply correlation, WAL corruption, restart initialization, runtime location, CLI, campaign, liveness, formal-model setup). A proposal, a build, or silence is not acceptance.
2. The acceptance record names the owner, date, exact accepted scope, and affected specification section and task IDs for each row.
3. All five owned specifications are reconciled to the accepted choices, with no remaining "Proposed/Unresolved" contradiction for an accepted field.
4. Record binding successor exit gates: m00-t02 pins/reviews exact tags, configured bounds and golden vectors before its consumers; m04-t03 increment B pins/reviews model bounds and fairness before its model run. Closing m00-t01 requires the gates to be assigned consistently, not those successor outputs to exist.

The project user's focused documentation-correction request authorizes this task. Acceptance still requires review and verification of these documentation conditions. No successor implementation or G1–G5 behavior is accepted by closing this task.

Guarantee traceability: G1, G2, G3, G4, G5. Use the exact commands and inspection gates in [PLAN.md](PLAN.md); retain revision, baseline test output, decision acceptance records and inspection results in REPORT.md/evidence. Reviewer READY and verifier PASS are prerequisites for acceptance. All dependencies must already be accepted.
