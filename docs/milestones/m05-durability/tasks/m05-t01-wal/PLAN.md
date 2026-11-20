# m05-t01 implementation plan

Status: Proposed. [Contract](TASK.md). Dependencies: m03.

## Baseline evidence

[Observed baseline](../../../BASELINE.md), reviewed 2026-11-18, HEAD 1ddd700 plus working-tree changes. Market CSV/Parquet persistence is not a Raft WAL; src/raft/storage.rs is an empty misleading location for effectful storage. No future scenario is already validated. Reinspect files and predecessor reports before starting.

## Architectural assumptions and decisions

raft-design.md §10.1–10.3. Resolve mandatory ambiguities through the [m00 ADR](../../../m00-contracts/decisions/0001-executable-baseline.md). All economic changes traverse committed commands; integer i64 ticks and integer lots; seeded PRNG; no Tokio/sockets/filesystem/wall clock in pure raft/execution cores. No proposal here silently becomes an accepted decision. This task is not eligible to start while any decision it depends on remains Proposed or Unresolved in the m00 ADR or the architecture.md §12 decision register.

## File changes

* `src/storage/memory.rs`: create or modify the prerequisite-owned module as specified below.

* `src/storage/sync.rs`: owned output; modify if supplied by a predecessor, otherwise create.

* `src/storage/mod.rs`: proposed new file; confirm absence before creation.
* `src/storage/wal.rs`: proposed new file; confirm absence before creation.
* `src/storage/hard_state.rs`: proposed new file; confirm absence before creation.
* `src/lib.rs`: existing file to modify; some are empty stubs.
* `tests/wal_format.rs`: proposed new file; confirm absence before creation.
* `Cargo.toml`: existing file to modify; some are empty stubs.

## Dependency-ordered atomic checklist

* [ ] Confirm predecessor evidence and relevant contract. Condition: raft-design.md §10.1–10.3 assumptions and required decisions recorded.
* [ ] Implement bounded checksummed wal records in scoped deliverables. Condition: Canonical record roundtrip and length bounds pass; short writes/interruption handled; hard state/truncation/append flush order is observable in tests.
* [ ] Add substantive adverse fixtures to wal_format. Condition: nonzero listed cases and assertions that detect the named regressions.
* [ ] Execute validation commands below. Condition: exact revision/output and existing-versus-new warnings recorded in REPORT.md.
* [ ] Obtain reviewer READY, resolve findings, and independent verifier PASS. Condition: no pending required exit criterion.

## Exact validation commands

The integration target below is PLANNED, not baseline coverage. The task must create it and list nonzero cases; a zero-match filter is never success.

```bash
export PATH="/opt/homebrew/bin:$HOME/.cargo/bin:$PATH"
cargo fmt --check
cargo check
cargo clippy --all-targets
test "$(cargo test --test wal_format -- --list | grep -c ': test$')" -ge 5   # nonzero listed cases; a zero-test target is never success
cargo test --test wal_format
```

Loopback/process tests require socket permissions. Record environment blocks without skipping or weakening assertions.

## Residual risks and rollback

Adversarial schedules and incomplete contracts can invalidate apparently correct happy paths. Preserve unrelated working-tree changes. Keep task changes isolated and revert only owned increments if review fails. Do not modify tests to conceal protocol or storage failures.

## Cross-task ownership and acceptance checks

Implement against m00-t03's PersistToken protocol (transitively supplied by m03), raft-design §9.2: hardstate sync -> truncate sync -> append sync -> PersistCompleted -> dependent sends. `storage/sync.rs` owns the file/directory synchronization adapter. Linux is the reference durable primitive; weaker/macOS execution is labeled non-durable unless the required primitive is implemented and evidenced. Pin CRC32C implementation/version and WAL schema bounds here. The accepted staged-directory fresh initialization is an explicit deliverable, not implicit creation on missing files. Keep raft/storage.rs unexported, with no I/O placed there.

Assert actual call order with injected short writes/interruption/error and completion gating. Zero-length initialized WAL is valid; invalid hardstate is not fresh initialization. Physical sync semantics remain stated assumptions and recorded platform evidence.

The explicit memory-only persistence-port adapter in storage/memory.rs supports B3 without disk synchronization and emits the same logical completion contract, labeled non-durable. Its tests distinguish logical completion from physical synchronization; it can never certify G3.
