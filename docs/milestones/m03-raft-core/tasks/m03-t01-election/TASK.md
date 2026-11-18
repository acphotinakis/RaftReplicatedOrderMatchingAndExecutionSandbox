# m03-t01: Implement terms, voting, and logical elections

- Milestone: m03
- State: Proposed
- Dependencies: m00
- [Task map](../../TASK-MAP.md)

## Goal

Implement terms, voting, and logical elections.

## Scope and authority

In scope: raft-design.md §3–4, §8.1–8.4. Out of scope: successor tasks, snapshots, membership changes and unrelated ingestion/plotting rewrites. Planner-only documentation edits do not authorize changes outside the active role.

## Deliverables

- `src/raft/core.rs`
- `src/raft/election.rs`
- `src/raft/timer.rs`
- `tests/raft_election.rs`
- `Cargo.toml`

Paths that do not yet exist are proposed output locations, not current implementation evidence.

## Observable exit criteria

Seed replay reproduces timeout draws; only eligible candidates win; duplicate votes count once; denied/stale traffic does not reset timers.

Guarantee traceability: G1, G5. Use the exact commands and inspection gates in [PLAN.md](PLAN.md); retain revision, nonzero test listing and outputs in REPORT.md/evidence. Reviewer READY and verifier PASS are prerequisites for acceptance. All dependencies must already be accepted.

## Cross-task ownership and acceptance checks

Use the constructor `rng_seed: u64` and PRNG algorithm/location frozen in m00-t03; pin the required crate/version in Cargo.toml if selected there. Do not reseed from clocks. Implement and review state construction first, term/vote persistence gates second, randomized logical timers/elections third.

Include F09 stale-candidate log-up-to-date rejection and high-term disruption, duplicate vote counting, denied/stale-message timer behavior, and deterministic seed replay. G5 is conditional progress, not a fixed two-timeout bound.
