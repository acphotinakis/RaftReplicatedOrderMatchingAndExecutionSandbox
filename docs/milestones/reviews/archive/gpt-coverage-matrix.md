# Complete readiness coverage matrix

Date: 2026-11-18. Independent reviewer: `raft-reviewer` (`readiness_audit`). Initial assessments below are preserved from the review response; focused re-review results will be added separately. No entry is credited implemented. All discovered milestone briefs/maps and TASK/PLAN pairs were inspected.

Observed inventory: **8 milestones / 24 tasks**. “BLOCKED” identifies pending design/dependency acceptance; finding IDs identify planning defects. Every task row's inspected files are its milestone README/TASK-MAP and both TASK.md and PLAN.md in the linked directory. The original assessment remains historical after correction.

| Milestone | Files inspected | Initial assessment | Finding IDs | Pending dependencies/decisions |
|---|---|---|---|---|
| m00 | README, TASK-MAP, ADR, all TASK/PLAN pairs | NEEDS REVISION / BLOCKED | R01–R06, R09, R12 | Owner decisions and next-task acceptance |
| m01 | README, TASK-MAP, all TASK/PLAN pairs | NEEDS REVISION / BLOCKED | R01, R06 | Accepted m00; exact input/encoding/hash suppliers; execution choice |
| m02 | README, TASK-MAP, all TASK/PLAN pairs | NEEDS REVISION / BLOCKED | R01, R06 | Accepted m00/m01; execution contract |
| m03 | README, TASK-MAP, all TASK/PLAN pairs | BLOCKED | R01–R03, R06–R08 | Accepted m00; ordering, correlation, liveness contracts |
| m04 | README, TASK-MAP, all TASK/PLAN pairs | NEEDS REVISION / BLOCKED | R01, R03, R06–R08, R11 | Accepted m02/m03; formal abstraction/conditional liveness |
| m05 | README, TASK-MAP, all TASK/PLAN pairs | NEEDS REVISION / BLOCKED | R01–R03, R06, R08, R10 | Accepted m03; storage/restart contract |
| m06 | README, TASK-MAP, all TASK/PLAN pairs | NEEDS REVISION / BLOCKED | R01–R04, R07–R10 | Accepted m04/m05; transport/edit lanes |
| m07 | README, TASK-MAP, all TASK/PLAN pairs | NEEDS REVISION / BLOCKED | R01, R04, R07, R08, R10 | Accepted m06; evidence lanes/platform availability |

| Task | Files inspected | Initial assessment | Finding IDs | Unresolved dependency/decision |
|---|---|---|---|---|
| m00-t01-decisions | [TASK](../../m00-contracts/tasks/m00-t01-decisions/TASK.md) + [PLAN](../../m00-contracts/tasks/m00-t01-decisions/PLAN.md) | NEEDS REVISION / BLOCKED | R01, R02, R03, R07, R08, R09, R12 | Owner acceptance; spec reconciliation |
| m00-t02-domain | [TASK](../../m00-contracts/tasks/m00-t02-domain/TASK.md) + [PLAN](../../m00-contracts/tasks/m00-t02-domain/PLAN.md) | NEEDS REVISION / BLOCKED | R01, R05, R06 | m00-t01; canonical contracts |
| m00-t03-effects | [TASK](../../m00-contracts/tasks/m00-t03-effects/TASK.md) + [PLAN](../../m00-contracts/tasks/m00-t03-effects/PLAN.md) | NEEDS REVISION / BLOCKED | R01, R03, R05, R06 | m00-t02; ordering/correlation |
| m01-t01-normalize | [TASK](../../m01-trace/tasks/m01-t01-normalize/TASK.md) + [PLAN](../../m01-trace/tasks/m01-t01-normalize/PLAN.md) | BLOCKED | R01, R06 | m00; exact decimal input/source contract |
| m01-t02-manifest | [TASK](../../m01-trace/tasks/m01-t02-manifest/TASK.md) + [PLAN](../../m01-trace/tasks/m01-t02-manifest/PLAN.md) | NEEDS REVISION / BLOCKED | R01, R06 | m01-t01; encoding/hash supplier |
| m01-t03-bar-adapter | [TASK](../../m01-trace/tasks/m01-t03-bar-adapter/TASK.md) + [PLAN](../../m01-trace/tasks/m01-t03-bar-adapter/PLAN.md) | BLOCKED | R01 | m01-t02; CLOB/bar policy |
| m02-t01-book | [TASK](../../m02-execution/tasks/m02-t01-book/TASK.md) + [PLAN](../../m02-execution/tasks/m02-t01-book/PLAN.md) | BLOCKED | R01, R06 | m00/m01; matching contracts |
| m02-t02-accounting | [TASK](../../m02-execution/tasks/m02-t02-accounting/TASK.md) + [PLAN](../../m02-execution/tasks/m02-t02-accounting/PLAN.md) | NEEDS REVISION / BLOCKED | R01, R06 | m02-t01; module/export ownership |
| m02-t03-sessions-digests | [TASK](../../m02-execution/tasks/m02-t03-sessions-digests/TASK.md) + [PLAN](../../m02-execution/tasks/m02-t03-sessions-digests/PLAN.md) | BLOCKED | R01, R06 | m02-t02; AppState/digest supplier agreement |
| m03-t01-election | [TASK](../../m03-raft-core/tasks/m03-t01-election/TASK.md) + [PLAN](../../m03-raft-core/tasks/m03-t01-election/PLAN.md) | BLOCKED | R01, R03, R06 | m00; durable vote/log metadata interfaces |
| m03-t02-replication | [TASK](../../m03-raft-core/tasks/m03-t02-replication/TASK.md) + [PLAN](../../m03-raft-core/tasks/m03-t02-replication/PLAN.md) | BLOCKED | R01, R03, R06 | m03-t01; request correlation/wiring |
| m03-t03-commit-apply | [TASK](../../m03-raft-core/tasks/m03-t03-commit-apply/TASK.md) + [PLAN](../../m03-raft-core/tasks/m03-t03-commit-apply/PLAN.md) | BLOCKED | R01, R03 | m03-t02; delivery/application tracking |
| m04-t01-scheduler | [TASK](../../m04-simulation/tasks/m04-t01-scheduler/TASK.md) + [PLAN](../../m04-simulation/tasks/m04-t01-scheduler/PLAN.md) | BLOCKED | R01, R03, R06 | m02/m03; storage/event scheduling |
| m04-t02-integration | [TASK](../../m04-simulation/tasks/m04-t02-integration/TASK.md) + [PLAN](../../m04-simulation/tasks/m04-t02-integration/PLAN.md) | NEEDS REVISION / BLOCKED | R01, R03, R06 | m04-t01; cluster module/client interface |
| m04-t03-faults | [TASK](../../m04-simulation/tasks/m04-t03-faults/TASK.md) + [PLAN](../../m04-simulation/tasks/m04-t03-faults/PLAN.md) | NEEDS REVISION / BLOCKED | R01, R07, R08, R11 | m04-t02; model boundaries; fault semantics |
| m05-t01-wal | [TASK](../../m05-durability/tasks/m05-t01-wal/TASK.md) + [PLAN](../../m05-durability/tasks/m05-t01-wal/PLAN.md) | BLOCKED | R01, R02, R03 | m03; storage/initialization policy |
| m05-t02-recovery | [TASK](../../m05-durability/tasks/m05-t02-recovery/TASK.md) + [PLAN](../../m05-durability/tasks/m05-t02-recovery/PLAN.md) | NEEDS REVISION / BLOCKED | R01, R02, R06, R08 | m05-t01; recovery and module ownership |
| m05-t03-failpoints | [TASK](../../m05-durability/tasks/m05-t03-failpoints/TASK.md) + [PLAN](../../m05-durability/tasks/m05-t03-failpoints/PLAN.md) | NEEDS REVISION / BLOCKED | R01, R02, R03, R08, R10 | m05-t02; crash harness/commands |
| m06-t01-runtime | [TASK](../../m06-cluster/tasks/m06-t01-runtime/TASK.md) + [PLAN](../../m06-cluster/tasks/m06-t01-runtime/PLAN.md) | NEEDS REVISION / BLOCKED | R01, R03, R04, R06, R09 | m04/m05; transport choice/lane |
| m06-t02-replay-client | [TASK](../../m06-cluster/tasks/m06-t02-replay-client/TASK.md) + [PLAN](../../m06-cluster/tasks/m06-t02-replay-client/PLAN.md) | NEEDS REVISION / BLOCKED | R01, R09, R12 | m06-t01; client prerequisite output/CLI policy |
| m06-t03-process-failover | [TASK](../../m06-cluster/tasks/m06-t03-process-failover/TASK.md) + [PLAN](../../m06-cluster/tasks/m06-t03-process-failover/PLAN.md) | NEEDS REVISION / BLOCKED | R01, R02, R04, R07, R08 | m06-t02; evidence lane/accepted fault semantics |
| m07-t01-campaign | [TASK](../../m07-evaluation/tasks/m07-t01-campaign/TASK.md) + [PLAN](../../m07-evaluation/tasks/m07-t01-campaign/PLAN.md) | NEEDS REVISION / BLOCKED | R01, R04, R07, R08, R10 | m06; Linux durability campaign availability |
| m07-t02-benchmarks | [TASK](../../m07-evaluation/tasks/m07-t02-benchmarks/TASK.md) + [PLAN](../../m07-evaluation/tasks/m07-t02-benchmarks/PLAN.md) | NEEDS REVISION / BLOCKED | R01, R04, R10 | m07-t01; benchmark lane/actual measurement commands |
| m07-t03-report | [TASK](../../m07-evaluation/tasks/m07-t03-report/TASK.md) + [PLAN](../../m07-evaluation/tasks/m07-t03-report/PLAN.md) | NEEDS REVISION / BLOCKED | R01, R04, R10 | m07-t02; mixed authoring lanes/full artifact check |

All milestones/tasks were reviewed; awaiting a decision is distinct from not reviewed. See [independent findings](gpt-readiness-review.md) and [resolution ledger](gpt-resolution-ledger.md).

## Final observed planning assessment

Independent reviewer: READY to propose documentation-only m00-t01. Independent verifier: PASS with explicit downstream gates. Stable accepted ADR hash ab5a6499294b6b8c516e577851de5e30af35348ac2a1f8f138259fbb0c320ec3. Original initial assessments above remain historical. All 12 findings have corrections or explicit downstream gates; full responses are in gpt-focused-review.md and gpt-verification-report.md.

| Task | Final planning assessment | Execution status / retained gate |
|---|---|---|
| m00-t01-decisions | READY to propose documentation-only scope; record successor freezes, do not implement successors | BLOCKED pending explicit task acceptance and REPORT/review/verification |
| m00-t02-domain | Reviewed; corrected plan with explicit prerequisite gates | BLOCKED pending accepted/completed prerequisites: m00-t01; exact tags/limits/goldens/digest technical freeze required before consumers |
| m00-t03-effects | Reviewed; corrected plan with explicit prerequisite gates | BLOCKED pending accepted/completed prerequisites: m00-t02; substantive persistence/FIFO/apply callback tests required |
| m01-t01-normalize | Reviewed; corrected plan with explicit prerequisite gates | BLOCKED pending accepted/completed prerequisites: m00 |
| m01-t02-manifest | Reviewed; corrected plan with explicit prerequisite gates | BLOCKED pending accepted/completed prerequisites: m01-t01 |
| m01-t03-bar-adapter | Reviewed; corrected plan with explicit prerequisite gates | BLOCKED pending accepted/completed prerequisites: m01-t02 |
| m02-t01-book | Reviewed; corrected plan with explicit prerequisite gates | BLOCKED pending accepted/completed prerequisites: m00, m01 |
| m02-t02-accounting | Reviewed; corrected plan with explicit prerequisite gates | BLOCKED pending accepted/completed prerequisites: m02-t01 |
| m02-t03-sessions-digests | Reviewed; corrected plan with explicit prerequisite gates | BLOCKED pending accepted/completed prerequisites: m02-t02 |
| m03-t01-election | Reviewed; corrected plan with explicit prerequisite gates | BLOCKED pending accepted/completed prerequisites: m00 |
| m03-t02-replication | Reviewed; corrected plan with explicit prerequisite gates | BLOCKED pending accepted/completed prerequisites: m03-t01 |
| m03-t03-commit-apply | Reviewed; corrected plan with explicit prerequisite gates | BLOCKED pending accepted/completed prerequisites: m03-t02 |
| m04-t01-scheduler | Reviewed; corrected plan with explicit prerequisite gates | BLOCKED pending accepted/completed prerequisites: m02, m03 |
| m04-t02-integration | Reviewed; corrected plan with explicit prerequisite gates | BLOCKED pending accepted/completed prerequisites: m04-t01 |
| m04-t03-faults | Reviewed; corrected plan with explicit prerequisite gates | BLOCKED pending accepted/completed prerequisites: m04-t02; separately accepted formal abstraction/bounds/fairness/dedup increment |
| m05-t01-wal | Reviewed; corrected plan with explicit prerequisite gates | BLOCKED pending accepted/completed prerequisites: m03 |
| m05-t02-recovery | Reviewed; corrected plan with explicit prerequisite gates | BLOCKED pending accepted/completed prerequisites: m05-t01 |
| m05-t03-failpoints | Reviewed; corrected plan with explicit prerequisite gates | BLOCKED pending accepted/completed prerequisites: m05-t02 |
| m06-t01-runtime | Reviewed; corrected plan with explicit prerequisite gates | BLOCKED pending accepted/completed prerequisites: m04, m05; D-05 transport decision before execution |
| m06-t02-replay-client | Reviewed; corrected plan with explicit prerequisite gates | BLOCKED pending accepted/completed prerequisites: m06-t01 |
| m06-t03-process-failover | Reviewed; corrected plan with explicit prerequisite gates | BLOCKED pending accepted/completed prerequisites: m06-t02 |
| m07-t01-campaign | Reviewed; corrected plan with explicit prerequisite gates | BLOCKED pending accepted/completed prerequisites: m06 |
| m07-t02-benchmarks | Reviewed; corrected plan with explicit prerequisite gates | BLOCKED pending accepted/completed prerequisites: m07-t01 |
| m07-t03-report | Reviewed; corrected plan with explicit prerequisite gates | BLOCKED pending accepted/completed prerequisites: m07-t02 |

No task has been credited implemented, completed or verified. All eight milestone planning assessments pass with the gates listed in the final verification report; execution is blocked by explicit task acceptance and uncompleted prerequisites.
