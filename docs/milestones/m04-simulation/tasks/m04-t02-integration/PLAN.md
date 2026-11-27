# m04-t02 implementation plan

Status: Proposed. [Contract](TASK.md). Dependencies: m04-t01.

## Baseline evidence

[Observed baseline](../../../BASELINE.md), reviewed 2026-11-18, HEAD 1ddd700 plus working-tree changes. Neither application core nor Raft integration exists before predecessor tasks. No future scenario is already validated. Reinspect files and predecessor reports before starting.

## Architectural assumptions and decisions

execution-model.md §1, §10–11; raft-design.md §8.9. Resolve mandatory ambiguities through the [m00 ADR](../../../m00-contracts/decisions/0001-executable-baseline.md). All economic changes traverse committed commands; integer i64 ticks and integer lots; seeded PRNG; no Tokio/sockets/filesystem/wall clock in pure raft/execution cores. No proposal here silently becomes an accepted decision. This task is not eligible to start while any decision it depends on remains Proposed or Unresolved in the m00 ADR or the architecture.md §12 decision register.

## File changes

* `src/simulator/mod.rs`: prerequisite-created module root to modify; export cluster.

* `src/simulator/cluster.rs`: proposed new file; confirm absence before creation.
* `src/client/mod.rs`: proposed new file; confirm absence before creation.
* `src/lib.rs`: existing file to modify; some are empty stubs.
* `tests/cluster_simulation.rs`: proposed new file; confirm absence before creation.

## Dependency-ordered atomic checklist

* [x] Confirm predecessor evidence and relevant contract. Condition: execution-model.md §1, §10–11; raft-design.md §8.9 assumptions and required decisions recorded.
* [x] Implement wire committed application and retrying clients in scoped deliverables. Condition: Genesis and market events enter log; only committed entries apply; retry after response loss yields one logical order and original outcome at successor.
* [x] Add substantive adverse fixtures to cluster_simulation. Condition: nonzero listed cases and assertions that detect the named regressions.
* [x] Execute validation commands below. Condition: exact revision/output and existing-versus-new warnings recorded in REPORT.md.
* [x] Obtain reviewer READY, resolve findings, and independent verifier PASS. Condition: no pending required exit criterion.

## Exact validation commands

The integration target below is PLANNED, not baseline coverage. The task must create it and list nonzero cases; a zero-match filter is never success.

```bash
export PATH="/opt/homebrew/bin:$HOME/.cargo/bin:$PATH"
cargo fmt --check
cargo check
cargo clippy --all-targets
test "$(cargo test --test cluster_simulation -- --list | grep -c ': test$')" -ge 3   # nonzero listed cases; a zero-test target is never success
cargo test --test cluster_simulation
```

Loopback/process tests require socket permissions. Record environment blocks without skipping or weakening assertions.

## Residual risks and rollback

Adversarial schedules and incomplete contracts can invalidate apparently correct happy paths. Preserve unrelated working-tree changes. Keep task changes isolated and revert only owned increments if review fails. Do not modify tests to conceal protocol or storage failures.

## Cross-task ownership and acceptance checks

Use the m00-t03 pure effect coordinator for simulated node scheduling and m04-t01 observer for invariant/digest history. Correlate all completion callbacks; the production runtime must reuse this ordering contract. This task certifies non-durable F10 transport faults and F14 no-majority progress prohibition under experiments §9.1.

Compare per-index state/log digests across all simulated nodes; inject deliberate observer mismatches and require failure. Retry after lost apply response produces one logical effect. Preserve the explicit non-durable evidence label.
