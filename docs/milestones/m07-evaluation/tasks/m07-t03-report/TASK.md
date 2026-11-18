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

- `docs/report.md`
- `docs/demo.md`
- `scripts/verify_artifacts.sh`
- `results/manifest.json`
- `tests/artifact_manifest.rs`

Paths that do not yet exist are proposed output locations, not current implementation evidence.

## Observable exit criteria

Every G1–G5 claim links to a recorded campaign; failed/unrun scenarios explicit; model bounds and financial realism limits stated; no HFT or exactly-once delivery claim.

Guarantee traceability: G1, G2, G3, G4, G5. Use the exact commands and inspection gates in [PLAN.md](PLAN.md); retain revision, nonzero test listing and outputs in REPORT.md/evidence. Reviewer READY and verifier PASS are prerequisites for acceptance. All dependencies must already be accepted.
