# Agent structure and handoffs

Reviewed: 2026-11-18. These are roles, not four independent product services.

| Role | Inputs | Permitted work | Required outputs |
|---|---|---|---|
| raft-planner | docs/specs, research, current code and baseline | Documentation/plans only; no src or tests | README, TASK-MAP, ADRs, TASK/PLAN |
| raft-implementer | Accepted agreeing task contract and plan | Scoped src/tests/scripts/config/Cargo.toml and active task report | Code, regression tests, REPORT.md |
| raft-reviewer | Named task diff/revision and contract | Read-only diagnosis; no fixes or report edits | Prioritized file:line findings; READY, NEEDS REVISION or BLOCKED |
| raft-verifier | Brief, TASK, PLAN, implementation REPORT | Checks and active task report/evidence only | Commands, logs, revision and PASS/FAIL/BLOCKED |

The .agents/agents directory supplies paired .md and .toml files for each role. Markdown definitions contain mode, tool/skill allowlists, shell permission rules and edit envelopes; TOML defines Codex name, sandbox_mode and developer_instructions. They are harness-specific representations, not identical enforcement mechanisms. In particular workspace-write alone does not restrict a planner to docs or a verifier to evidence; the role instructions still govern those boundaries.

Relevant skill routes are raft-rust-router; planner uses raft-research-planning and raft-implementation-planner; implementer uses raft-implementation-executor and raft-rust-development; reviewer uses raft-debug-review; verifier uses raft-evidence-verification. These routes currently exist. Planning does not authorize product implementation.

1. Planner records evidence, scope, dependencies and unresolved decisions.
2. User accepts the next task and mandatory decisions. Proposed packages are not an execution queue already approved in bulk.
3. Implementer checks baseline, completes only that contract, records results and residual limitations.
4. Reviewer checks exact diff against contract and invariants. Findings return to implementer; changed requirements return to planner.
5. Verifier runs format, check, clippy and substantive targeted tests on the reviewed revision. Zero-test filters, compilation alone and simulated storage do not support real durability claims.
6. Task is accepted only with agreeing artifacts, resolved findings and PASS evidence; milestone acceptance requires all predecessor/task exits.

Pure raft/execution code has no I/O or wall-clock access; storage/network runtime adapters belong outside those directories. PRNG seed, integer prices, stable client request keys and canonical digests must be traced throughout all handoffs. Agents must preserve unrelated working-tree changes and never modify tests merely to force a pass.
