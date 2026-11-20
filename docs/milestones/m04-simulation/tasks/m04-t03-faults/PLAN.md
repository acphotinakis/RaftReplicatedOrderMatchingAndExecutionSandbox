# m04-t03 implementation plan

Status: Proposed. [Contract](TASK.md). Dependencies: m04-t02.

## Baseline evidence

[Observed baseline](../../../BASELINE.md), reviewed 2026-11-18, HEAD 1ddd700 plus working-tree changes. TLA+/TLC artifacts and simulated fault tests are absent. No future scenario is already validated. Reinspect files and predecessor reports before starting.

## Architectural assumptions and decisions

experiments.md §5–6; raft-design.md §11–12. Resolve mandatory ambiguities through the [m00 ADR](../../../m00-contracts/decisions/0001-executable-baseline.md). All economic changes traverse committed commands; integer i64 ticks and integer lots; seeded PRNG; no Tokio/sockets/filesystem/wall clock in pure raft/execution cores. No proposal here silently becomes an accepted decision. This task is not eligible to start while any decision it depends on remains Proposed or Unresolved in the m00 ADR or the architecture.md §12 decision register.

## File changes

* `tests/simulation_faults.rs`: proposed new file; confirm absence before creation.
* `scripts/tla/raft.tla`: proposed new file; confirm absence before creation.
* `scripts/tla/raft.cfg`: proposed new file; confirm absence before creation.
* `scripts/check_model.sh`: proposed new file; confirm absence before creation.

## Atomic authoring and acceptance increments

Retain one task ID because the milestone exit compares model invariants and the concrete simulator at one pinned contract revision; neither tool's pass substitutes for the other. Work is sequenced into two independently accepted, reviewed and verified increments, rather than one combined implementation batch:

* A: simulator F01, F02, F05–F10, F12, F14 cases, fixed seed set, expected assertions and replayable histories. Its accepted scope excludes TLA/model files.
* B: TLA specification/configuration and TLC driver only, after a separate explicit acceptance of node/log/term bounds, dedup abstraction, message duplication/loss abstraction, fairness and checked invariants. Retain tool version/hash, explored-state count and invariant outcomes; unavailable TLC is BLOCKED.

Both increments must pass before the task is accepted. Neither increment is authorized by this planning correction. Model-specific numeric bounds may be resolved at the B gate; m00 must accept the policy that these are bounded-model claims and cannot establish Rust/storage correctness. This boundary preserves the 24-task roadmap while preventing an unreviewable mixed batch.

## Dependency-ordered atomic checklist

* [ ] Confirm predecessor evidence and relevant contract. Condition: experiments.md §5–6; raft-design.md §11–12 assumptions and required decisions recorded.
* [ ] Implement run protocol fault matrix and bounded formal model in scoped deliverables. Condition: F01, F02, F05–F10, F12, F14 pass under simulated storage assumptions; every failure records seed/history; bounded model checks declared invariants with retained TLC output.
* [ ] Add substantive adverse fixtures to simulation_faults. Condition: nonzero listed cases and assertions that detect the named regressions.
* [ ] Execute validation commands below. Condition: exact revision/output and existing-versus-new warnings recorded in REPORT.md.
* [ ] Obtain reviewer READY, resolve findings, and independent verifier PASS. Condition: no pending required exit criterion.

## Exact validation commands

The integration target below is PLANNED, not baseline coverage. The task must create it and list nonzero cases; a zero-match filter is never success.

```bash
export PATH="/opt/homebrew/bin:$HOME/.cargo/bin:$PATH"
cargo fmt --check
cargo check
cargo clippy --all-targets
test "$(cargo test --test simulation_faults -- --list | grep -c ': test$')" -ge 9   # nonzero listed cases; a zero-test target is never success
cargo test --test simulation_faults
bash scripts/check_model.sh
```

The planned check_model.sh must invoke TLC against scripts/tla/raft.tla and raft.cfg with pinned tool provenance, exit nonzero on invariant violations, and retain state counts, bounds and full output in task evidence. Loopback/process tests require socket permissions. Record missing TLC/Java or environment blocks without skipping or weakening assertions.

## Residual risks and rollback

Adversarial schedules and incomplete contracts can invalidate apparently correct happy paths. Preserve unrelated working-tree changes. Keep task changes isolated and revert only owned increments if review fails. Do not modify tests to conceal protocol or storage failures.

## Cross-task ownership and acceptance checks

Increment A checks R1–R11 and A1–A8 through the m04 observer; all simulation fault histories are supporting non-durable evidence under experiments §9.1. Increment B pins TLC release/JAR checksum and JDK version plus finite node/log/term bounds, fairness, message and session abstractions in its script/config and REPORT before running. Required host capabilities and exact tool provenance are recorded in task evidence; absent tools block that increment rather than the preceding simulation work.

Separately review/verify A and B. Require fixed seed history replay for A; for B require a deliberately violated invariant to make check_model.sh fail, then retain actual TLC invariant verdicts/state counts. No Cargo.toml modification is needed solely for TLC.

TLC/JDK release and hash and the exact finite configuration are technical outputs of increment B, pinned/reviewed before execution, not another request to reaccept the policy that bounded models have limits. Output path: this task's evidence/formal/. The check_model.sh driver must accept --output or document that fixed task evidence path.
