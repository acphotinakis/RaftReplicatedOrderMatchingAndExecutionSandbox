# m03-t01 implementation plan

Status: Complete; reviewer READY and verifier PASS. [Contract](TASK.md). Dependencies: m00.

## Baseline evidence

[Observed baseline](../../../BASELINE.md), reviewed 2026-11-18, HEAD 1ddd700 plus working-tree changes. All Raft source and election tests are placeholders. No future scenario is already validated. Reinspect files and predecessor reports before starting.

## Architectural assumptions and decisions

raft-design.md §3–4, §8.1–8.4. Resolve mandatory ambiguities through the [m00 ADR](../../../m00-contracts/decisions/0001-executable-baseline.md). All economic changes traverse committed commands; integer i64 ticks and integer lots; seeded PRNG; no Tokio/sockets/filesystem/wall clock in pure raft/execution cores. No proposal here silently becomes an accepted decision. This task is not eligible to start while any decision it depends on remains Proposed or Unresolved in the m00 ADR or the architecture.md §12 decision register.

## File changes

* `src/raft/core.rs`: created by m00-t03; modify prerequisite output, absent at reviewed baseline.
* `src/raft/election.rs`: existing file to modify; some are empty stubs.
* `src/raft/timer.rs`: existing file to modify; some are empty stubs.
* `tests/raft_election.rs`: existing file to modify; some are empty stubs.
* `Cargo.toml`: existing file to modify; some are empty stubs.

## Dependency-ordered atomic checklist

* [x] Confirm predecessor evidence and relevant contract. Condition: raft-design.md §3–4, §8.1–8.4 assumptions and required decisions recorded.
* [x] Implement terms, voting, and logical elections in scoped deliverables. Condition: Seed replay reproduces timeout draws; only eligible candidates win; duplicate votes count once; denied/stale traffic does not reset timers.
* [x] Add substantive adverse fixtures to raft_election. Condition: nonzero listed cases and assertions that detect the named regressions.
* [x] Execute validation commands below. Condition: exact revision/output and existing-versus-new warnings recorded in REPORT.md.
* [x] Obtain reviewer READY, resolve findings, and independent verifier PASS. Condition: no pending required exit criterion.

## Exact validation commands

The integration target below is PLANNED, not baseline coverage. The task must create it and list nonzero cases; a zero-match filter is never success.

```bash
export PATH="/opt/homebrew/bin:$HOME/.cargo/bin:$PATH"
cargo fmt --check
cargo check
cargo clippy --all-targets
test "$(cargo test --test raft_election -- --list | grep -c ': test$')" -ge 4   # nonzero listed cases; a zero-test target is never success
cargo test --test raft_election
```

Loopback/process tests require socket permissions. Record environment blocks without skipping or weakening assertions.

## Residual risks and rollback

Adversarial schedules and incomplete contracts can invalidate apparently correct happy paths. Preserve unrelated working-tree changes. Keep task changes isolated and revert only owned increments if review fails. Do not modify tests to conceal protocol or storage failures.

## Cross-task ownership and acceptance checks

Use the constructor `rng_seed: u64` and PRNG algorithm/location frozen in m00-t03; pin the required crate/version in Cargo.toml if selected there. Do not reseed from clocks. Implement and review state construction first, term/vote persistence gates second, randomized logical timers/elections third.

Include F09 stale-candidate log-up-to-date rejection and high-term disruption, duplicate vote counting, denied/stale-message timer behavior, and deterministic seed replay. G5 is conditional progress, not a fixed two-timeout bound.

## Completion evidence

See [REPORT.md](REPORT.md), independent [review](evidence/review.md), and [verification](evidence/verification.md). Eight election tests and 21 frozen contract regressions passed.
