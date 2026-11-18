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

- `scripts/run_fault_campaign.sh`
- `tests/fault_campaign.rs`
- `results/correctness/README.md`

Paths that do not yet exist are proposed output locations, not current implementation evidence.

## Observable exit criteria

All non-snapshot scenarios have recorded pass/fail and provenance; memory-only evidence cannot satisfy G3; deterministic comparison uses same applied index and economic projections across runs.

Guarantee traceability: G1, G2, G3, G4, G5. Use the exact commands and inspection gates in [PLAN.md](PLAN.md); retain revision, nonzero test listing and outputs in REPORT.md/evidence. Reviewer READY and verifier PASS are prerequisites for acceptance. All dependencies must already be accepted.
