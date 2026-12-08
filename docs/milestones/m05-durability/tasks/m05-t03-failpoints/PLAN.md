# m05-t03 implementation plan

Status: Proposed. [Contract](TASK.md). Dependencies: m05-t02.

## Baseline evidence

[Observed baseline](../../../BASELINE.md), reviewed 2026-11-18, HEAD 1ddd700 plus working-tree changes. Simulation provides logical persistence events but not real filesystem crash evidence. No future scenario is already validated. Reinspect files and predecessor reports before starting.

## Architectural assumptions and decisions

raft-design.md §9; F03 storage certification and supporting F13/F16 fixtures; F04/F11/F15 process certification belongs to m06-t03. Resolve mandatory ambiguities through the [m00 ADR](../../../m00-contracts/decisions/0001-executable-baseline.md). All economic changes traverse committed commands; integer i64 ticks and integer lots; seeded PRNG; no Tokio/sockets/filesystem/wall clock in pure raft/execution cores. No proposal here silently becomes an accepted decision. This task is not eligible to start while any decision it depends on remains Proposed or Unresolved in the m00 ADR or the architecture.md §12 decision register.

## File changes

* `src/storage/mod.rs`: prerequisite-created module root to modify; export failpoint adapter.

* `src/storage/failpoints.rs`: proposed new file; confirm absence before creation.
* `tests/storage_crashes.rs`: proposed new file; confirm absence before creation.
* `scripts/test_storage_crashes.sh`: proposed new file; confirm absence before creation.

## Dependency-ordered atomic checklist

* [x] Confirm predecessor evidence and relevant contract. Condition: raft-design.md §9; experiments.md F03, F04, F11, F13, F15, F16 assumptions and required decisions recorded.
* [x] Implement validate persistence-before-response at crash boundaries in scoped deliverables. Condition: Named append/sync/truncate/rename failpoints produce reproducible subprocess histories; failure halts dependent responses; restart retains synchronized protocol prefix under documented storage assumptions; full acknowledged economic effects are accepted in m06.
* [x] Add substantive adverse fixtures to storage_crashes. Condition: nonzero listed cases and assertions that detect the named regressions.
* [x] Execute validation commands below. Condition: exact revision/output and existing-versus-new warnings recorded in REPORT.md.
* [x] Obtain reviewer READY, resolve findings, and independent verifier PASS. Condition: no pending required exit criterion.

## Exact validation commands

The integration target below is PLANNED, not baseline coverage. The task must create it and list nonzero cases; a zero-match filter is never success.

```bash
export PATH="/opt/homebrew/bin:$HOME/.cargo/bin:$PATH"
cargo fmt --check
cargo check
cargo clippy --all-targets
test "$(cargo test --test storage_crashes -- --list | grep -c ': test$')" -ge 4   # nonzero listed cases; a zero-test target is never success
cargo test --test storage_crashes
bash scripts/test_storage_crashes.sh --seed 1 --output docs/milestones/m05-durability/tasks/m05-t03-failpoints/evidence/crashes
```

The script CLI above is a proposed deliverable contract: invoke subprocesses at every named append/sync/truncate/rename boundary, require nonempty histories and recovery comparisons, and fail nonzero on missing cases or assertion failures. Linux reference durability runs are required for G3; unavailable platform runs remain BLOCKED. Loopback/process tests require socket permissions. Record environment blocks without skipping or weakening assertions.

## Residual risks and rollback

Adversarial schedules and incomplete contracts can invalidate apparently correct happy paths. Preserve unrelated working-tree changes. Keep task changes isolated and revert only owned increments if review fails. Do not modify tests to conceal protocol or storage failures.

## Cross-task ownership and acceptance checks

This task owns storage-level failure injection only. F03 file write-before-sync crash certification and supporting F13/F16 images use a subprocess storage harness, not a cluster driver. Full F04/F11/F15 economic and replication semantics belong to m06-t03. The harness consumes the m00 pure ordering contract to show failed persistence emits no completion authorizing sends.

Execute test_storage_crashes.sh on a declared platform and retain nonempty histories, sync primitive and outcomes. Unsupported durability platforms are labeled non-durable, never G3 PASS.
