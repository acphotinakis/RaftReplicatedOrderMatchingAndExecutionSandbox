# m07-t03: Deliver scientific report, demo and verified claims

- Milestone: m07
- State: Proposed
- Dependencies: m07-t02
- [Task map](../../TASK-MAP.md)

## Goal

Deliver scientific report, demo and verified claims.

## Scope and authority

In scope: experiments.md §1, §8; limitations.md §3–4. Out of scope: successor tasks, snapshots, membership changes and unrelated ingestion/plotting rewrites. Planner-only documentation edits do not authorize changes outside the active role.

## Deliverables

Implementer-owned:

- `scripts/verify_artifacts.sh`
- `tests/artifact_manifest.rs`

Planner-owned (documentation only; not an implementer deliverable):

- `docs/report.md`
- `docs/demo.md`

Paths that do not yet exist are proposed output locations, not current implementation evidence. The verifier owns `evidence/manifest.json` and all evidence records in this task package; the implementer authors neither. `scripts/verify_artifacts.sh` must accept the manifest path as an argument and must not create evidence content itself.

## Ownership handoff

The implementer owns only scripts/tests and this task package; raft-planner authors `docs/report.md` and `docs/demo.md` after verified evidence is available. The verifier owns this task's evidence/manifest.json and records. Neither handoff expands any role's edit envelope.

## Required execution evidence

Run the campaign/measurement/artifact-verification script specified in PLAN.md. Nonempty machine-readable outputs must cover every claimed scenario or B1–B4 baseline; an unrun/missing case is BLOCKED, a failed assertion is FAIL. Contract tests alone cannot satisfy measurement or campaign claims. All evidence stays in this task package.

## Observable exit criteria

Every G1–G5 claim links to a recorded campaign; failed/unrun scenarios explicit; model bounds and financial realism limits stated; no HFT or exactly-once delivery claim.

Guarantee traceability: G1, G2, G3, G4, G5. Use the exact commands and inspection gates in [PLAN.md](PLAN.md); retain revision, nonzero test listing and outputs in REPORT.md/evidence. Reviewer READY and verifier PASS are prerequisites for acceptance. All dependencies must already be accepted.
