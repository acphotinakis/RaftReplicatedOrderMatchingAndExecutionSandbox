# Agent structure and handoffs

Implementation reading order: milestone brief, active TASK.md and PLAN.md,
referenced specifications and required predecessor reports. The
[review index](reviews/README.md) identifies current readiness evidence. Archived
audits are consulted only for task-referenced findings or a concrete ambiguity;
completed audit history is not mandatory reading for each implementation.

Reviewed: 2026-11-18. These are roles, not four independent product services.

| Role | Inputs | Permitted work | Required outputs |
|---|---|---|---|
| raft-planner | docs/specs, research, current code and baseline | Documentation/plans only; no src or tests | README, TASK-MAP, ADRs, TASK/PLAN, `docs/report.md`, `docs/demo.md` |
| raft-implementer | Accepted agreeing task contract and plan | Scoped src/tests/scripts/config/Cargo.toml and active task report | Code, regression tests, REPORT.md |
| raft-reviewer | Named task diff/revision and contract | Read-only diagnosis; no fixes or report edits | Prioritized file:line findings; READY, NEEDS REVISION or BLOCKED |
| raft-verifier | Brief, TASK, PLAN, implementation REPORT | Checks and active task report/evidence only | Commands, logs, revision and PASS/FAIL/BLOCKED; exported artifacts under `results/**` |

The .agents/agents directory supplies paired .md and .toml files for each role. Markdown definitions contain mode, tool/skill allowlists, shell permission rules and edit envelopes; TOML defines Codex name, sandbox_mode and developer_instructions. They are harness-specific representations, not identical enforcement mechanisms. In particular workspace-write alone does not restrict a planner to docs or a verifier to evidence; the role instructions still govern those boundaries.

Relevant skill routes are raft-rust-router; planner uses raft-research-planning and raft-implementation-planner; implementer uses raft-implementation-executor and raft-rust-development; reviewer uses raft-debug-review; verifier uses raft-evidence-verification. These routes currently exist. Planning does not authorize product implementation.

1. Planner records evidence, scope, dependencies and unresolved decisions.
2. User accepts the next task and mandatory decisions. Proposed packages are not an execution queue already approved in bulk.
3. Implementer checks baseline, completes only that contract, records results and residual limitations.
4. Reviewer checks exact diff against contract and invariants. Findings return to implementer; changed requirements return to planner.
5. Verifier runs format, check, clippy and substantive targeted tests on the reviewed revision. Zero-test filters, compilation alone and simulated storage do not support real durability claims.
6. Task is accepted only with agreeing artifacts, resolved findings and PASS evidence; milestone acceptance requires all predecessor/task exits.

Pure raft/execution code has no I/O or wall-clock access; storage/network runtime adapters belong outside those directories. PRNG seed, integer prices, stable client request keys and canonical digests must be traced throughout all handoffs. Agents must preserve unrelated working-tree changes and never modify tests merely to force a pass.

## Evidence ownership

Retained evidence belongs to exactly one role. A task may *reference* another
role's output; it may not author it.

| Path | Owner | Rule |
|---|---|---|
| `docs/milestones/<m>/tasks/<t>/REPORT.md` | raft-implementer (that task) | Written after implementation; never pre-authored. |
| `docs/milestones/<m>/tasks/<t>/evidence/**` | raft-verifier | Commands, raw logs, digest histories, manifests. |
| `results/**` | raft-verifier | Export only, under an explicit coordinator request. Existence is not required for task acceptance. |
| `docs/report.md`, `docs/demo.md` | raft-planner | Authored only after verified evidence exists; may not contain unverified numbers. |
| `benches/**`, `proto/**`, root `build.rs` | **undecided** (`ENV-01`) | Not authorized by any current envelope. Until the owner rules, benchmark and codegen paths stay inside `src/`/`scripts/` as registered by their task. |

A task-package evidence path inside its own directory is always preferred to a
shared top-level directory, because it keeps the artifact next to the contract
that demanded it and inside the verifier's existing envelope. Simulated storage
never produces durability evidence, and a zero-test listing is never acceptance.
