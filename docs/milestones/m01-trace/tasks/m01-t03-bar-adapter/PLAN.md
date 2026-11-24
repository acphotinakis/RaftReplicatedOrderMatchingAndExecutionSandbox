# m01-t03 implementation plan

Status: Implementation complete; reviewer READY and verifier PASS. GTC state/digest integration remains deferred. [Contract](TASK.md). Dependencies: m01-t02.

## Baseline evidence

[Observed baseline](../../../BASELINE.md), reviewed 2026-11-18, HEAD 1ddd700 plus working-tree changes. Existing bar fetch and plotting do not generate replicated events. No future scenario is already validated. Reinspect files and predecessor reports before starting.

## Architectural assumptions and decisions

execution-model.md §5.3, §11; limitations.md §4.5. Resolve mandatory ambiguities through the [m00 ADR](../../../m00-contracts/decisions/0001-executable-baseline.md). All economic changes traverse committed commands; integer i64 ticks and integer lots; seeded PRNG; no Tokio/sockets/filesystem/wall clock in pure raft/execution cores. No proposal here silently becomes an accepted decision. This task is not eligible to start while any decision it depends on remains Proposed or Unresolved in the m00 ADR or the architecture.md §12 decision register.

## File changes

* `src/market/bar_adapter.rs`: proposed new file; confirm absence before creation.
* `src/market/replay.rs`: existing file to modify; some are empty stubs.
* `src/market/mod.rs`: existing file to modify; some are empty stubs.
* `tests/bar_adapter.rs`: proposed new file; confirm absence before creation.

## Dependency-ordered atomic checklist

* [x] Confirm predecessor evidence and relevant contract. Condition: execution-model.md §5.3, §11; limitations.md §4.5 assumptions and required decisions recorded.
* [x] Implement build explicit ohlcv adapter and strategy information boundary in scoped deliverables. Condition: Opening quote then liquidity-clear ordering is fixed; spread/size/collar parameters are recorded; future open never reaches strategy decision callback.
* [x] Add substantive adverse fixtures to bar_adapter. Condition: nonzero listed cases and assertions that detect the named regressions.
* [x] Execute validation commands below. Condition: exact revision/output and existing-versus-new warnings recorded in REPORT.md.
* [x] Obtain reviewer READY, resolve findings, and independent verifier PASS. Condition: no pending required exit criterion.

## Exact validation commands

The integration target below is PLANNED, not baseline coverage. The task must create it and list nonzero cases; a zero-match filter is never success.

```bash
export PATH="/opt/homebrew/bin:$HOME/.cargo/bin:$PATH"
cargo fmt --check
cargo check
cargo clippy --all-targets
test "$(cargo test --test bar_adapter -- --list | grep -c ': test$')" -ge 3   # nonzero listed cases; a zero-test target is never success
cargo test --test bar_adapter
```

Loopback/process tests require socket permissions. Record environment blocks without skipping or weakening assertions.

## Residual risks and rollback

Adversarial schedules and incomplete contracts can invalidate apparently correct happy paths. Preserve unrelated working-tree changes. Keep task changes isolated and revert only owned increments if review fails. Do not modify tests to conceal protocol or storage failures.

## Cross-task ownership and acceptance checks

Freeze `StrategyCallback` and the observation schedule in `market/bar_adapter.rs` . `market/replay.rs` owns only pure trace iteration/bar reveal scheduling, not cluster submission. m06-t02 implements this exact callback with the SMA strategy and owns the production driver. Final close intents are NotSubmitted(NoNextBar); pre-existing GTC orders remain in state/digests.

A recording callback must observe only closed bars; prove the next open is unavailable until the prior decision is complete. Test final-bar policy and parameterized spread/size/collar.

## Verification evidence

Independent [review](evidence/review.md) is READY and [verification](evidence/verification.md) is PASS. Actual GTC state/digest retention remains a downstream integration check, as the execution state machine is a stub.
