# m07-t01 implementation plan

Status: Proposed. [Contract](TASK.md). Dependencies: m06.

## Baseline evidence

[Observed baseline](../../../BASELINE.md), reviewed 2026-11-18, HEAD 1ddd700 plus working-tree changes. No checked-in consensus experiment results exist. No future scenario is already validated. Reinspect files and predecessor reports before starting.

## Architectural assumptions and decisions

experiments.md F01–F16, §6–8; limitations.md §3. Resolve mandatory ambiguities through the [m00 ADR](../../../m00-contracts/decisions/0001-executable-baseline.md). All economic changes traverse committed commands; integer i64 ticks and integer lots; seeded PRNG; no Tokio/sockets/filesystem/wall clock in pure raft/execution cores. No proposal here silently becomes an accepted decision. This task is not eligible to start while any decision it depends on remains Proposed or Unresolved in the m00 ADR or the architecture.md §12 decision register.

## File changes

* `tests/fixtures/digest_history/`: create or modify the prerequisite-owned module as specified below.

* `scripts/check_digest_history.rs`: owned output; modify if supplied by a predecessor, otherwise create.
* `Cargo.toml`: owned output; modify if supplied by a predecessor, otherwise create.

* `scripts/run_fault_campaign.sh`: proposed new file; confirm absence before creation.
* `tests/fault_campaign.rs`: proposed new file; confirm absence before creation.

The verifier owns `evidence/correctness/` under this task package and records campaign output there. The implementer authors no evidence path; the script must require an explicit `--output` argument that points at a verifier-owned directory.

## Dependency-ordered atomic checklist

* [ ] Confirm predecessor evidence and relevant contract. Condition: experiments.md F01–F16, §6–8; limitations.md §3 assumptions and required decisions recorded.
* [ ] Implement package reproducible correctness campaign in scoped deliverables. Condition: All non-snapshot scenarios have recorded pass/fail and provenance; memory-only evidence cannot satisfy G3; deterministic comparison uses same applied index and economic projections across runs.
* [ ] Add substantive adverse fixtures to fault_campaign. Condition: nonzero listed cases and assertions that detect the named regressions.
* [ ] Execute validation commands below. Condition: exact revision/output and existing-versus-new warnings recorded in REPORT.md.
* [ ] Obtain reviewer READY, resolve findings, and independent verifier PASS. Condition: no pending required exit criterion.

## Exact validation commands

The integration target below is PLANNED, not baseline coverage. The task must create it and list nonzero cases; a zero-match filter is never success.

```bash
export PATH="/opt/homebrew/bin:$HOME/.cargo/bin:$PATH"
cargo fmt --check
cargo check
cargo clippy --all-targets
test "$(cargo test --test fault_campaign -- --list | grep -c ': test$')" -ge 5   # nonzero listed cases; a zero-test target is never success
cargo test --test fault_campaign
bash scripts/run_fault_campaign.sh --output docs/milestones/m07-evaluation/tasks/m07-t01-campaign/evidence/correctness
```

Loopback/process tests require socket permissions. Record environment blocks without skipping or weakening assertions.

The script invocation above is a required proposed CLI contract to implement in this task. A successful integration test alone is insufficient. Exit nonzero for missing, empty, malformed, or incomplete scenario/baseline evidence; retain the exact revision, seed, workload, platform, durability policy and command output.

## Residual risks and rollback

Adversarial schedules and incomplete contracts can invalidate apparently correct happy paths. Preserve unrelated working-tree changes. Keep task changes isolated and revert only owned increments if review fails. Do not modify tests to conceal protocol or storage failures.

## Cross-task ownership and acceptance checks

Own offline common-index checker `scripts/check_digest_history.rs` , exposed as a Cargo binary via explicit [[bin]] path in Cargo.toml. Consume m04/m06 DigestRecord histories; verify contiguous per-incarnation index ranges, term/log-prefix consistency, and equality of canonical component/state digests at every common index. A final Status hash alone is insufficient. Packaging owns no scenario certification; consume each unique owner from experiments §9.1. Run named core/simulation/file/process groups and propagate any missing/failed evidence.

Adverse fixtures must detect missing internal indexes, same-index/different-term or log, equal final hashes hiding earlier mismatch, and state/component mismatches. One passing comparison is not a substitute for all common indexes.

Deliver deliberate history-gap/log/term/state mismatch fixtures under tests/fixtures/digest_history/. Verify the compiled checker via fault_campaign integration tests and its required --input/--output CLI; script failures propagate nonzero.

Validate checker registration with `cargo run --bin check-digest-history -- --help` ; fault_campaign must invoke that binary against both valid and intentionally corrupted fixtures. Cargo.toml registers name `check-digest-history` with path `scripts/check_digest_history.rs` .
