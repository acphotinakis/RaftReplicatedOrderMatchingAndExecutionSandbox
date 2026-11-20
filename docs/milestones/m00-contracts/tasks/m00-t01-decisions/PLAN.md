# m00-t01 implementation plan

Status: Complete (documentation only). [Contract](TASK.md). Dependencies: None. [Independent review and verification](../../../reviews/scope-correction-verification.md).

## Baseline evidence

[Observed baseline](../../../BASELINE.md), reviewed 2026-11-18, HEAD 1ddd700 plus working-tree changes. Existing spec status paragraphs and CLI mappings conflict with actual ingestion code; accepted policy choices are recorded in the ADR; technical schemas remain successor outputs. No future scenario is already validated. Reinspect files and predecessor reports before starting.

## Architectural assumptions and decisions

docs/specs/architecture.md §12; execution-model.md §2, §5.3; raft-design.md §9–10. Resolve mandatory ambiguities through the [m00 ADR](../../../m00-contracts/decisions/0001-executable-baseline.md). All economic changes traverse committed commands; integer i64 ticks and integer lots; seeded PRNG; no Tokio/sockets/filesystem/wall clock in pure raft/execution cores. No proposal here silently becomes an accepted decision. This task is not eligible to start while any decision it depends on remains Proposed or Unresolved in the m00 ADR or the architecture.md §12 decision register.

## File changes

* `docs/specs/architecture.md`: existing specification to reconcile only for accepted choices and observed baseline corrections.
* `docs/specs/raft-design.md`: existing specification to reconcile only for accepted choices and observed baseline corrections.
* `docs/specs/execution-model.md`: existing specification to reconcile only for accepted choices and observed baseline corrections.
* `docs/specs/experiments.md`: existing specification to reconcile only for accepted choices and observed baseline corrections.
* `docs/specs/limitations.md`: existing specification to reconcile only for accepted choices and observed baseline corrections.

* `docs/milestones/m00-contracts/decisions/0001-executable-baseline.md`: existing accepted-policy ADR to reconcile without reopening accepted decisions; do not recreate.

## Dependency-ordered atomic checklist

* [ ] Confirm predecessor evidence and relevant contract. Condition: docs/specs/architecture.md §12; execution-model.md §2, §5.3; raft-design.md §9–10 assumptions and required decisions recorded.
* [ ] Implement resolve executable specification decisions in scoped deliverables. Condition: every mandatory ADR row has explicit owner acceptance with owner/date/scope/affected sections, and all five specs are reconciled; record m00-t02's schema/tag/bounds/golden-vector freeze before consumers and m04-t03 B's model/fairness freeze before model execution. These are successor gates, not prerequisites for m00-t01 closure.
* [ ] Reconcile the existing accepted-policy record. Condition: no accepted execution/persistence/recovery choice is reopened; D-05 remains a later m06 gate and technical freeze ownership is explicit.
* [ ] Execute validation commands below. Condition: exact revision/output and existing-versus-new warnings recorded in REPORT.md.
* [ ] Obtain reviewer READY, resolve findings, and independent verifier PASS. Condition: no pending required exit criterion.

## Exact validation commands

Cargo gates establish baseline, not approval of a design decision. The substantive gate is manual acceptance of the ADR's mandatory decisions.

```bash
export PATH="/opt/homebrew/bin:$HOME/.cargo/bin:$PATH"
cargo fmt --check
cargo check
cargo clippy --all-targets
cargo test --lib market::storage::
# Inspect explicit owner acceptance and synchronize every affected spec/plan field
```

Inspection: compare each accepted ADR policy against all five owned specs and affected successor TASK/PLAN packages; record exact sections and discrepancies. Policy widths/bounds/dedup rules must be accepted here; m00-t02 implements the detailed numeric tag table and golden vectors under that policy. Baseline storage tests establish no consensus/design approval. Verify every mandatory ADR decision has an accepted policy, owner/date and affected specification section; otherwise record the exact unresolved field; do not reopen an already accepted policy.

## Residual risks and rollback

Adversarial schedules and incomplete contracts can invalidate apparently correct happy paths. Preserve unrelated working-tree changes. Keep task changes isolated and revert only owned increments if review fails. Do not modify tests to conceal protocol or storage failures.
