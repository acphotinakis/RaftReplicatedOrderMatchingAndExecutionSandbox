# m07-t03 implementation plan

Status: Proposed. [Contract](TASK.md). Dependencies: m07-t02.

## Baseline evidence

[Observed baseline](../../../BASELINE.md), reviewed 2026-11-18, HEAD 1ddd700 plus working-tree changes. Current specs are design proposals rather than implementation evidence. No future scenario is already validated. Reinspect files and predecessor reports before starting.

## Architectural assumptions and decisions

experiments.md §1, §8; limitations.md §3–4. Resolve mandatory ambiguities through the [m00 ADR](../../../m00-contracts/decisions/0001-executable-baseline.md). All economic changes traverse committed commands; integer i64 ticks and integer lots; seeded PRNG; no Tokio/sockets/filesystem/wall clock in pure raft/execution cores. No proposal here silently becomes an accepted decision. This task is not eligible to start while any decision it depends on remains Proposed or Unresolved in the m00 ADR or the architecture.md §12 decision register.

## File changes

* `docs/report.md`: planner-owned documentation; do not create from the implementer role.
* `docs/demo.md`: planner-owned documentation; do not create from the implementer role.
* `scripts/verify_artifacts.sh`: proposed new file; confirm absence before creation.
* `tests/artifact_manifest.rs`: proposed new file; confirm absence before creation.

Ownership: raft-implementer authors scripts/tests only; raft-planner alone authors docs/report.md and docs/demo.md; raft-verifier records the evidence manifest under `evidence/manifest.json` in this task package. Coordinator sequences these phases within this one task. No implementer deliverable lies outside `src/` , `tests/` , `scripts/` , `config/` , `Cargo.toml` , or this task package.

## Dependency-ordered atomic checklist

* [ ] Confirm predecessor evidence and relevant contract. Condition: experiments.md §1, §8; limitations.md §3–4 assumptions and required decisions recorded.
* [ ] Implement deliver scientific report, demo and verified claims in scoped deliverables. Condition: Every G1–G5 claim links to a recorded campaign; failed/unrun scenarios explicit; model bounds and financial realism limits stated; no HFT or exactly-once delivery claim.
* [ ] Add substantive adverse fixtures to artifact_manifest. Condition: nonzero listed cases and assertions that detect the named regressions.
* [ ] Execute validation commands below. Condition: exact revision/output and existing-versus-new warnings recorded in REPORT.md.
* [ ] Obtain reviewer READY, resolve findings, and independent verifier PASS. Condition: no pending required exit criterion.

## Exact validation commands

The integration target below is PLANNED, not baseline coverage. The task must create it and list nonzero cases; a zero-match filter is never success.

```bash
export PATH="/opt/homebrew/bin:$HOME/.cargo/bin:$PATH"
cargo fmt --check
cargo check
cargo clippy --all-targets
test "$(cargo test --test artifact_manifest -- --list | grep -c ': test$')" -ge 3   # nonzero listed cases; a zero-test target is never success
cargo test --test artifact_manifest
bash scripts/verify_artifacts.sh --manifest docs/milestones/m07-evaluation/tasks/m07-t03-report/evidence/manifest.json
```

Loopback/process tests require socket permissions. Record environment blocks without skipping or weakening assertions.

The script invocation above is a required proposed CLI contract to implement in this task. A successful integration test alone is insufficient. Exit nonzero for missing, empty, malformed, or incomplete scenario/baseline evidence; retain the exact revision, seed, workload, platform, durability policy and command output.

## Residual risks and rollback

Adversarial schedules and incomplete contracts can invalidate apparently correct happy paths. Preserve unrelated working-tree changes. Keep task changes isolated and revert only owned increments if review fails. Do not modify tests to conceal protocol or storage failures.
