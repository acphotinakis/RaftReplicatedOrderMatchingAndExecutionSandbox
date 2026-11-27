# m03-t03 implementation plan

Status: Proposed. [Contract](TASK.md). Dependencies: m03-t02.

## Baseline evidence

[Observed baseline](../../../BASELINE.md), reviewed 2026-11-18, HEAD 1ddd700 plus working-tree changes. No durable self-index, pending proposal or applied tracking exists. No future scenario is already validated. Reinspect files and predecessor reports before starting.

## Architectural assumptions and decisions

raft-design.md §8.6, §8.8–9. Resolve mandatory ambiguities through the [m00 ADR](../../../m00-contracts/decisions/0001-executable-baseline.md). All economic changes traverse committed commands; integer i64 ticks and integer lots; seeded PRNG; no Tokio/sockets/filesystem/wall clock in pure raft/execution cores. No proposal here silently becomes an accepted decision. This task is not eligible to start while any decision it depends on remains Proposed or Unresolved in the m00 ADR or the architecture.md §12 decision register.

## File changes

* `src/raft/core.rs`: created by m00-t03; modify prerequisite output, absent at reviewed baseline.
* `src/raft/replication.rs`: existing file to modify; some are empty stubs.
* `tests/raft_commit.rs`: proposed new file; confirm absence before creation.

## Dependency-ordered atomic checklist

* [x] Confirm predecessor evidence and relevant contract. Condition: raft-design.md §8.6, §8.8–9 assumptions and required decisions recorded.
* [x] Implement safe commitment, no-op and ordered delivery in scoped deliverables. Condition: Self counts only after persistence completion; direct commitment requires current term; leader no-op advances prior prefix; applies remain contiguous without duplicate in-flight delivery.
* [x] Add substantive adverse fixtures to raft_commit. Condition: nonzero listed cases and assertions that detect the named regressions.
* [x] Execute validation commands below. Condition: exact revision/output and existing-versus-new warnings recorded in REPORT.md.
* [ ] Obtain reviewer READY, resolve findings, and independent verifier PASS. Condition: no pending required exit criterion.

## Exact validation commands

The integration target below is PLANNED, not baseline coverage. The task must create it and list nonzero cases; a zero-match filter is never success.

```bash
export PATH="/opt/homebrew/bin:$HOME/.cargo/bin:$PATH"
cargo fmt --check
cargo check
cargo clippy --all-targets
test "$(cargo test --test raft_commit -- --list | grep -c ': test$')" -ge 4   # nonzero listed cases; a zero-test target is never success
cargo test --test raft_commit
```

Loopback/process tests require socket permissions. Record environment blocks without skipping or weakening assertions.

## Residual risks and rollback

Adversarial schedules and incomplete contracts can invalidate apparently correct happy paths. Preserve unrelated working-tree changes. Keep task changes isolated and revert only owned increments if review fails. Do not modify tests to conceal protocol or storage failures.

## Cross-task ownership and acceptance checks

Reuse m00-t03's pure effect coordinator. `tests/raft_commit.rs` supplies deterministic PersistCompleted/failure and ApplyCompleted inputs; no real disk adapter is required at this stage.

Assert no dependent send/self-quorum credit before matching persistence completion; current-term commitment rule, leader Noop, delayed apply and step-down success suppression. This is non-durable protocol evidence and cannot certify G3.
