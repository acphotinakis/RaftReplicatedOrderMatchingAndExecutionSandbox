# m02-t03 implementation plan

Status: Complete; reviewer READY and verifier PASS. [Contract](TASK.md). Dependencies: m02-t02.

## Baseline evidence

[Observed baseline](../../../BASELINE.md), reviewed 2026-11-18, HEAD 1ddd700 plus working-tree changes. Existing execution_determinism test is a placeholder. No future scenario is already validated. Reinspect files and predecessor reports before starting.

## Architectural assumptions and decisions

execution-model.md §4, §9–10. Resolve mandatory ambiguities through the [m00 ADR](../../../m00-contracts/decisions/0001-executable-baseline.md). All economic changes traverse committed commands; integer i64 ticks and integer lots; seeded PRNG; no Tokio/sockets/filesystem/wall clock in pure raft/execution cores. No proposal here silently becomes an accepted decision. This task is not eligible to start while any decision it depends on remains Proposed or Unresolved in the m00 ADR or the architecture.md §12 decision register.

## File changes

* `src/execution/state.rs`: prerequisite-created by m02-t02; modify atomic apply to wire session deduplication and canonical digest outcomes.

* `src/execution/sessions.rs`: new file to create; absent at reviewed baseline.
* `src/execution/digest.rs`: new file to create; absent at reviewed baseline.
* `src/execution/mod.rs`: existing file to modify; some are empty stubs.
* `tests/execution_determinism.rs`: existing file to modify; some are empty stubs.
* `Cargo.toml`: existing file to modify; some are empty stubs.

## Dependency-ordered atomic checklist

* [x] Confirm predecessor evidence and relevant contract. Condition: execution-model.md §4, §9–10 assumptions and required decisions recorded.
* [x] Implement add replicated sessions and canonical state digests in scoped deliverables. Condition: Duplicate requests return original outcomes without repeat effects; sequences follow contract; repeated prefix application produces identical component SHA-256 digests.
* [x] Add substantive adverse fixtures to execution_determinism. Condition: nonzero listed cases and assertions that detect the named regressions.
* [x] Execute validation commands below. Condition: exact revision/output and existing-versus-new warnings recorded in REPORT.md.
* [x] Obtain reviewer READY, resolve findings, and independent verifier PASS. Condition: no pending required exit criterion.

## Exact validation commands

The integration target below is PLANNED, not baseline coverage. The task must create it and list nonzero cases; a zero-match filter is never success.

```bash
export PATH="/opt/homebrew/bin:$HOME/.cargo/bin:$PATH"
cargo fmt --check
cargo check
cargo clippy --all-targets
test "$(cargo test --test execution_determinism -- --list | grep -c ': test$')" -ge 3   # nonzero listed cases; a zero-test target is never success
cargo test --test execution_determinism
```

Loopback/process tests require socket permissions. Record environment blocks without skipping or weakening assertions.

## Residual risks and rollback

Adversarial schedules and incomplete contracts can invalidate apparently correct happy paths. Preserve unrelated working-tree changes. Keep task changes isolated and revert only owned increments if review fails. Do not modify tests to conceal protocol or storage failures.

## Cross-task ownership and acceptance checks

Extend that same `AppState::apply` with replicated sessions before economic mutation; do not add a parallel apply path for digest tests. Own canonical D_market with the other component digests. SHA-256 comes from m00-t02's dependency/codec freeze.

Replay complete book/portfolio/session command prefixes through composed apply. Check exact golden state encodings, expected component hashes from independent byte fixtures, duplicate last response, KeyConflict without caching, stale/gap/exhaustion cases, and no repeated economic effects.

## Completion evidence

See [REPORT.md](REPORT.md), independent [review](evidence/review.md), and [verification](evidence/verification.md). The final determinism target lists and passes eight tests; all three m02 integration suites pass.
