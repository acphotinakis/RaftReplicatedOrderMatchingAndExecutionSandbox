# m01-t02 implementation plan

Status: Complete; independent reviewer READY and verifier PASS. [Contract](TASK.md). Dependencies: m01-t01.

## Baseline evidence

[Observed baseline](../../../BASELINE.md), reviewed 2026-11-18, HEAD 1ddd700 plus working-tree changes. Downloads have exact-query checkpoints but no cryptographic replay manifest. No future scenario is already validated. Reinspect files and predecessor reports before starting.

## Architectural assumptions and decisions

experiments.md §2.2, §8. Resolve mandatory ambiguities through the [m00 ADR](../../../m00-contracts/decisions/0001-executable-baseline.md). All economic changes traverse committed commands; integer i64 ticks and integer lots; seeded PRNG; no Tokio/sockets/filesystem/wall clock in pure raft/execution cores. No proposal here silently becomes an accepted decision. This task is not eligible to start while any decision it depends on remains Proposed or Unresolved in the m00 ADR or the architecture.md §12 decision register.

## File changes

* `Cargo.toml`: existing manifest to modify only if the hashing dependency supplied by m00-t02 needs features.

* `src/market/trace.rs`: proposed new file; confirm absence before creation.
* `src/market/mod.rs`: existing file to modify; some are empty stubs.
* `tests/trace_manifest.rs`: proposed new file; confirm absence before creation.

## Dependency-ordered atomic checklist

* [x] Confirm predecessor evidence and relevant contract. Condition: experiments.md §2.2, §8 assumptions and required decisions recorded.
* [x] Implement publish immutable traces and verified manifests in scoped deliverables. Condition: Identical normalized inputs produce identical event bytes/hash; changing or truncating a trace fails verification before replay.
* [x] Add substantive adverse fixtures to trace_manifest. Condition: nonzero listed cases and assertions that detect the named regressions.
* [x] Execute validation commands below. Condition: exact revision/output and existing-versus-new warnings recorded in REPORT.md.
* [x] Obtain reviewer READY, resolve findings, and independent verifier PASS. Condition: no pending required exit criterion.

## Exact validation commands

The integration target below is PLANNED, not baseline coverage. The task must create it and list nonzero cases; a zero-match filter is never success.

```bash
export PATH="/opt/homebrew/bin:$HOME/.cargo/bin:$PATH"
cargo fmt --check
cargo check
cargo clippy --all-targets
test "$(cargo test --test trace_manifest -- --list | grep -c ': test$')" -ge 3   # nonzero listed cases; a zero-test target is never success
cargo test --test trace_manifest
```

Loopback/process tests require socket permissions. Record environment blocks without skipping or weakening assertions.

## Residual risks and rollback

Adversarial schedules and incomplete contracts can invalidate apparently correct happy paths. Preserve unrelated working-tree changes. Keep task changes isolated and revert only owned increments if review fails. Do not modify tests to conceal protocol or storage failures.

## Cross-task ownership and acceptance checks

Reuse the canonical Command:: MarketEvent payload encoder from m00-t02. Trace framing/manifest bytes are distinct from command payload bytes; the payload embedded in each trace record is byte-identical to the payload proposed to Raft. No second economic codec is permitted.

Verify byte equality between stored trace payload and m00-t02 encoding, mutation/truncation rejection, and stable manifest hashes.

## Completion evidence

All five checklist items are complete; see [REPORT.md](REPORT.md), [review](evidence/review.md), and [verification](evidence/verification.md).
