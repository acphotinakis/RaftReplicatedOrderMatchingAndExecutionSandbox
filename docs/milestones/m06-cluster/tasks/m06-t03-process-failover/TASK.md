# m06-t03: Demonstrate real-process leader failure and recovery

- Milestone: m06
- State: Proposed
- Dependencies: m06-t02
- [Task map](../../TASK-MAP.md)

## Goal

Demonstrate real-process leader failure and recovery.

## Scope and authority

In scope: experiments.md §5–6. Out of scope: successor tasks, snapshots, membership changes and unrelated ingestion/plotting rewrites. Planner-only documentation edits do not authorize changes outside the active role.

## Deliverables

- `tests/end_to_end.rs`
- `scripts/run_cluster.sh`
- `scripts/run_failover.sh`
- `results/README.md`

Paths that do not yet exist are proposed output locations, not current implementation evidence.

## Observable exit criteria

Three nodes converge at common applied indexes; kill after apply-before-reply retries once; follower catch-up, quorum loss, stale leader rejoin, and cold restart preserve declared invariants.

Guarantee traceability: G1, G2, G3, G4, G5. Use the exact commands and inspection gates in [PLAN.md](PLAN.md); retain revision, nonzero test listing and outputs in REPORT.md/evidence. Reviewer READY and verifier PASS are prerequisites for acceptance. All dependencies must already be accepted.
