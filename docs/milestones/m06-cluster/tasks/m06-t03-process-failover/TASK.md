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

Paths that do not yet exist are proposed output locations, not current implementation evidence. Required execution evidence is verifier-owned: the verifier records run artifacts and logs under this task package's `evidence/` directory. The implementer does not author evidence deliverables; scripts and tests must accept the evidence output path as an argument rather than writing a checked-in evidence README.

## Observable exit criteria

Three nodes converge at common applied indexes; kill after apply-before-reply retries once; follower catch-up, quorum loss, stale leader rejoin, and cold restart preserve declared invariants.

Guarantee traceability: G1, G2, G3, G4, G5. Use the exact commands and inspection gates in [PLAN.md](PLAN.md); retain revision, nonzero test listing and outputs in REPORT.md/evidence. Reviewer READY and verifier PASS are prerequisites for acceptance. All dependencies must already be accepted.

## Cross-task ownership and acceptance checks

Use node failpoints supplied by m06-t01; do not rely on sleep timing to hit after-apply/before-reply. run_failover.sh is the authoritative real-process lifecycle driver: per-run temporary runtime root, dynamically allocated ports, PID ownership, cleanup traps, bounded waits and explicit output directory. Do not contend on fixed 7001–7003 test ports. Certify exactly the Process rows F01,F02,F04,F05,F06,F07,F11,F15 of experiments §9.1; F08/F14 re-observations are supporting evidence.

Run end_to_end and run_failover.sh with isolated roots/ports, compare digest histories at shared applied indexes, assert original retry outcome, and require child cleanup after success/failure/timeout.
