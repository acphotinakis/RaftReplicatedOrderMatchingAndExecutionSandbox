# m01-t01 implementation plan

Status: Complete; independent reviewer READY and verifier PASS (2026-11-23). [Contract](TASK.md). Dependencies: m00 (accepted with READY/PASS).

## Baseline evidence

[Observed baseline](../../../BASELINE.md), reviewed 2026-11-18, HEAD 1ddd700 plus working-tree changes. Alpaca models and Parquet schemas currently carry f64 prices; src/market/replay.rs is empty. No future scenario is already validated. Reinspect files and predecessor reports before starting.

## Architectural assumptions and decisions

experiments.md §2.2; execution-model.md §2. Resolve mandatory ambiguities through the [m00 ADR](../../../m00-contracts/decisions/0001-executable-baseline.md). All economic changes traverse committed commands; integer i64 ticks and integer lots; seeded PRNG; no Tokio/sockets/filesystem/wall clock in pure raft/execution cores. No proposal here silently becomes an accepted decision. This task is not eligible to start while any decision it depends on remains Proposed or Unresolved in the m00 ADR or the architecture.md §12 decision register.

## File changes

* `src/market/normalize.rs`: proposed new file; confirm absence before creation.
* `src/market/mod.rs`: existing file to modify; some are empty stubs.
* `tests/market_normalization.rs`: proposed new file; confirm absence before creation.

## Dependency-ordered atomic checklist

* [x] Confirm predecessor evidence and relevant contract. Condition: experiments.md §2.2; execution-model.md §2 assumptions and required decisions recorded.
* [x] Implement normalize raw records into exact integer events in scoped deliverables. Condition: Representable decimal prices map exactly to ticks; invalid/nonrepresentable inputs fail; timestamps and tie order remain stable.
* [x] Add substantive adverse fixtures to market_normalization. Condition: nonzero listed cases and assertions that detect the named regressions.
* [x] Execute validation commands below. Condition: exact revision/output and existing-versus-new warnings recorded in REPORT.md.
* [x] Obtain reviewer READY, resolve findings, and independent verifier PASS. Condition: no pending required exit criterion.

## Exact validation commands

The integration target below is PLANNED, not baseline coverage. The task must create it and list nonzero cases; a zero-match filter is never success.

```bash
export PATH="/opt/homebrew/bin:$HOME/.cargo/bin:$PATH"
cargo fmt --check
cargo check
cargo clippy --all-targets
test "$(cargo test --test market_normalization -- --list | grep -c ': test$')" -ge 4   # nonzero listed cases; a zero-test target is never success
cargo test --test market_normalization
```

Loopback/process tests require socket permissions. Record environment blocks without skipping or weakening assertions.

## Residual risks and rollback

Adversarial schedules and incomplete contracts can invalidate apparently correct happy paths. Preserve unrelated working-tree changes. Keep task changes isolated and revert only owned increments if review fails. Do not modify tests to conceal protocol or storage failures.

## Cross-task ownership and acceptance checks

Parse original JSON decimal tokens or decimal text with checked integer scaling; never normalize from f64 DTOs or round binary floats. Price 470.9605 must map to 4709605 ticks; 9007199.2547 must map exactly to 90071992547; 471.001212 must reject as unrepresentable. Preserve source token precision and reject invalid/nonfinite/overflow quantities and times.

The normalization target must include these adversarial decimal fixtures, integer overflow, malformed timestamps and stable tie ordering.

## Completion evidence — 2026-11-23

All five items are complete. The [implementation report](REPORT.md) records
policies, limits and validation. Independent [review](evidence/review.md) is
READY with no actionable findings; independent
[verification](evidence/verification.md) is PASS. The final target lists and
passes 13 substantive cases, including all required decimal, overflow,
malformed timestamp and stable ordering fixtures. No new task-file warnings,
purity violations or reviewed-source changes were observed.
