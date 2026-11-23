# m00-t03 implementation plan

Status: Implementation complete; reviewer READY and independent verifier PASS (2026-11-23). [Contract](TASK.md). Dependencies: m00-t02.

## Baseline evidence

[Observed baseline](../../../BASELINE.md), reviewed 2026-11-18, HEAD 1ddd700 plus working-tree changes. src/raft/*.rs are empty; no runtime drivers exist. No future scenario is already validated. Reinspect files and predecessor reports before starting.

## Architectural assumptions and decisions

raft-design.md §4–7, §9. Resolve mandatory ambiguities through the [m00 ADR](../../../m00-contracts/decisions/0001-executable-baseline.md). All economic changes traverse committed commands; integer i64 ticks and integer lots; seeded PRNG; no Tokio/sockets/filesystem/wall clock in pure raft/execution cores. No proposal here silently becomes an accepted decision. This task is not eligible to start while any decision it depends on remains Proposed or Unresolved in the m00 ADR or the architecture.md §12 decision register.

## File changes

* `src/common/rng.rs`: create or modify the prerequisite-owned module as specified below.
* `src/common/mod.rs`: create or modify the prerequisite-owned module as specified below.

* `src/raft/effects.rs`: owned output; modify if supplied by a predecessor, otherwise create.

* `src/raft/mod.rs`: existing file to modify; some are empty stubs.
* `src/raft/core.rs`: new file to create; absent at reviewed baseline.
* `src/raft/rpc.rs`: existing file to modify; some are empty stubs.
* `src/lib.rs`: existing file to modify; some are empty stubs.

* `tests/raft_contracts.rs`: new substantive integration test target to create; owned by this task.

Required raft_contracts fixtures: dependent vote/append sends withheld until matching persistence completion; wrong/duplicate token cannot release effects; completion-generated Ready cannot overtake older effects; multiple committed entries are delivered once in order while apply completion is delayed; wrong/duplicate Applied does not advance progress; client success waits for matching apply outcome. Detailed FIFO owner/cursor policy is accepted in ADR (2026-11-18); its exact API and substantive fixtures remain task outputs.

## Dependency-ordered atomic checklist

* [x] Confirm predecessor evidence and relevant contract. Condition: raft-design.md §4–7, §9 assumptions and required decisions recorded.
* [x] Implement define pure raft inputs, effects, and completion protocol in scoped deliverables. Condition: Pure step interface exposes persistence tokens and applied acknowledgments; test proves dependent sends cannot escape before completion.
* [x] Add substantive adverse fixtures to raft_contracts. Condition: nonzero listed cases and assertions that detect the named regressions.
* [x] Execute validation commands below. Condition: exact revision/output and existing-versus-new warnings recorded in REPORT.md.
* [x] Obtain reviewer READY, resolve findings, and independent verifier PASS. Condition: no pending required exit criterion.

## Exact validation commands

The integration target below is PLANNED, not baseline coverage. The task must create it and list nonzero cases; a zero-match filter is never success.

```bash
export PATH="/opt/homebrew/bin:$HOME/.cargo/bin:$PATH"
cargo fmt --check
cargo check
cargo clippy --all-targets
test "$(cargo test --test raft_contracts -- --list | grep -c ': test$')" -ge 6   # nonzero listed cases; a zero-test target is never success
cargo test --test raft_contracts
```

Loopback/process tests require socket permissions. Record environment blocks without skipping or weakening assertions.

## Residual risks and rollback

Adversarial schedules and incomplete contracts can invalidate apparently correct happy paths. Preserve unrelated working-tree changes. Keep task changes isolated and revert only owned increments if review fails. Do not modify tests to conceal protocol or storage failures.

## Cross-task ownership and acceptance checks

Own the pure FIFO effect coordinator in `src/raft/effects.rs` , exported through `raft/mod.rs` . It governs Ready ordering, PersistToken validation, one in-flight apply and matching outcomes without I/O. m04-t02 and m06-t01 reuse this coordinator rather than reimplement ordering. Pin the seedable PRNG algorithm/type location at this API freeze; m03-t01 owns the corresponding Cargo dependency if one is needed. Simulator reuses that pinned implementation. Keep `raft/node.rs` , `raft/transport.rs` , and `raft/storage.rs` unexported reserved placeholders: production I/O belongs outside `raft` .

Use deterministic completion-event fixtures for withheld sends, duplicate/wrong tokens, multi-entry contiguous delivery, delayed apply completion, step-down and reentrant callback ordering. Contract tests establish ordering only, not physical G3 durability.

The seedable generator is owned in common/rng.rs and exported here so Raft and simulation reuse the same algorithm. Use a pinned, reviewed std-only generator for deterministic experiments (not cryptography), with seed/output golden vectors; m03-t01 and m04-t01 do not add competing algorithms or reseeding.

## Execution evidence (2026-11-23)

All five atomic items are complete for this implementation. See [REPORT.md](REPORT.md),
[evidence/review.txt](evidence/review.txt) (READY after lifecycle fix), and
[evidence/independent-verification.md](evidence/independent-verification.md) (PASS).
The final integration target lists and passes 21 cases; domain contracts pass 15
and the library passes 29 after the loopback-permission retry. No task-file lint
warnings or purity violations were found. Historical predecessor acceptance remains
separately documented in REPORT.md; no milestone or predecessor acceptance is granted.
