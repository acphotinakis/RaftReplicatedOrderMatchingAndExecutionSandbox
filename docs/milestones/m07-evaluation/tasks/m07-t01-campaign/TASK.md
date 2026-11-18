# m07-t01: Package reproducible correctness campaign

- Milestone: m07
- State: Proposed
- Dependencies: m06
- [Task map](../../TASK-MAP.md)

## Goal

Package reproducible correctness campaign.

## Scope and authority

In scope: experiments.md F01–F16, §6–8; limitations.md §3. Out of scope: successor tasks, snapshots, membership changes and unrelated ingestion/plotting rewrites. Planner-only documentation edits do not authorize changes outside the active role.

## Deliverables

- `tests/fixtures/digest_history/`

- `scripts/check_digest_history.rs`
- `Cargo.toml`

- `scripts/run_fault_campaign.sh`
- `tests/fault_campaign.rs`

Paths that do not yet exist are proposed output locations, not current implementation evidence. The script must require an explicit `--output` directory. The verifier owns the `evidence/correctness/` directory and records all campaign evidence there; the implementer authors no evidence files and no checked-in evidence README.

## Required execution evidence

Run the campaign/measurement/artifact-verification script specified in PLAN.md. Nonempty machine-readable outputs must cover every claimed scenario or B1–B4 baseline; an unrun/missing case is BLOCKED, a failed assertion is FAIL. Contract tests alone cannot satisfy measurement or campaign claims. All evidence stays in this task package.

## Observable exit criteria

All non-snapshot scenarios have recorded pass/fail and provenance; memory-only evidence cannot satisfy G3; deterministic comparison uses same applied index and economic projections across runs.

Guarantee traceability: G1, G2, G3, G4, G5. Use the exact commands and inspection gates in [PLAN.md](PLAN.md); retain revision, nonzero test listing and outputs in REPORT.md/evidence. Reviewer READY and verifier PASS are prerequisites for acceptance. All dependencies must already be accepted.

## Cross-task ownership and acceptance checks

Own offline common-index checker `scripts/check_digest_history.rs`, exposed as a Cargo binary via explicit [[bin]] path in Cargo.toml. Consume m04/m06 DigestRecord histories; verify contiguous per-incarnation index ranges, term/log-prefix consistency, and equality of canonical component/state digests at every common index. A final Status hash alone is insufficient. Packaging owns no scenario certification; consume each unique owner from experiments §9.1. Run named core/simulation/file/process groups and propagate any missing/failed evidence.

Adverse fixtures must detect missing internal indexes, same-index/different-term or log, equal final hashes hiding earlier mismatch, and state/component mismatches. One passing comparison is not a substitute for all common indexes.

Deliver deliberate history-gap/log/term/state mismatch fixtures under tests/fixtures/digest_history/. Verify the compiled checker via fault_campaign integration tests and its required --input/--output CLI; script failures propagate nonzero.
