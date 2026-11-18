# m04-t03: Run protocol fault matrix and bounded formal model

- Milestone: m04
- State: Proposed
- Dependencies: m04-t02
- [Task map](../../TASK-MAP.md)

## Goal

Run protocol fault matrix and bounded formal model.

## Scope and authority

In scope: experiments.md §5–6; raft-design.md §11–12. Out of scope: successor tasks, snapshots, membership changes and unrelated ingestion/plotting rewrites. Planner-only documentation edits do not authorize changes outside the active role.

## Deliverables

- `tests/simulation_faults.rs`
- `scripts/tla/raft.tla`
- `scripts/tla/raft.cfg`
- `scripts/check_model.sh`

Paths that do not yet exist are proposed output locations, not current implementation evidence.

## Atomic authoring and acceptance increments

Retain one task ID because the milestone exit compares model invariants and the concrete simulator at one pinned contract revision; neither tool's pass substitutes for the other. Work is sequenced into two independently accepted, reviewed and verified increments, rather than one combined implementation batch:

- A: simulator F01,F02,F05–F10,F12,F14 cases, fixed seed set, expected assertions and replayable histories. Its accepted scope excludes TLA/model files.
- B: TLA specification/configuration and TLC driver only, after a separate explicit acceptance of node/log/term bounds, dedup abstraction, message duplication/loss abstraction, fairness and checked invariants. Retain tool version/hash, explored-state count and invariant outcomes; unavailable TLC is BLOCKED.

Both increments must pass before the task is accepted. Neither increment is authorized by this planning correction. Model-specific numeric bounds may be resolved at the B gate; m00 must accept the policy that these are bounded-model claims and cannot establish Rust/storage correctness. This boundary preserves the 24-task roadmap while preventing an unreviewable mixed batch.

## Observable exit criteria

F01,F02,F05–F10,F12,F14 pass under simulated storage assumptions; every failure records seed/history; bounded model checks declared invariants with retained TLC output.

Guarantee traceability: G1, G2, G4, G5. Use the exact commands and inspection gates in [PLAN.md](PLAN.md); retain revision, nonzero test listing and outputs in REPORT.md/evidence. Reviewer READY and verifier PASS are prerequisites for acceptance. All dependencies must already be accepted.

## Cross-task ownership and acceptance checks

Increment A checks R1–R11 and A1–A8 through the m04 observer; all simulation fault histories are supporting non-durable evidence under experiments §9.1. Increment B pins TLC release/JAR checksum and JDK version plus finite node/log/term bounds, fairness, message and session abstractions in its script/config and REPORT before running. Required host capabilities and exact tool provenance are recorded in task evidence; absent tools block that increment rather than the preceding simulation work.

Separately review/verify A and B. Require fixed seed history replay for A; for B require a deliberately violated invariant to make check_model.sh fail, then retain actual TLC invariant verdicts/state counts. No Cargo.toml modification is needed solely for TLC.
