# Coverage matrix: milestones and tasks

- Coordinator: `raft-orchestrator` (DeepSeek V4.1 Flash)
- Date: 2026-11-18
- Revision: `7d81743` + working tree
- Sources: [readiness review](deepseek-readiness-review.md), [resolution ledger](deepseek-resolution-ledger.md)
- Rule: every milestone and task discovered in the repository appears below. Nothing is omitted. "Verdict" is the independent reviewer verdict, not the coordinator's preference.

## Discovery summary

| Item | Observed |
|---|---|
| Milestones | 8 (`m00`–`m07`) |
| Tasks | 24 (3 per milestone) |
| `TASK.md` + `PLAN.md` pairs | 24 / 24 present and readable |
| `REPORT.md` files | 0 |
| `evidence/` directories | 0 |
| Existing review artifacts before this pass | 0 |
| Implemented behavior in `src/raft`, `src/execution`, `src/strategy`, `src/common` | none (all files 0 bytes) |
| Protocol test files | 5 present, 1 byte each (zero tests) |

## Milestone-level assessment

| Milestone | Files inspected | Verdict | Finding IDs | Unresolved dependencies / decisions |
|---|---|---|---|---|
| m00-contracts | `README.md`, `TASK-MAP.md`, `decisions/0001-executable-baseline.md`, 3× `TASK.md`, 3× `PLAN.md`, `AGENT-WORKFLOW.md`, `BASELINE.md`, `architecture.md` §12, `execution-model.md` §2–4/§9, `raft-design.md` §4–10, `experiments.md` §5–6 | **BLOCKED** | A-01, A-02, A-03, A-08, A-09, A-10, A-11, A-12, A-16, A-17, A-19, A-20, A-21, A-23, B-32 | Owner acceptance of ADR rows 1–7, 10–12; planner/owner execution path for ADR; D-05 transport |
| m01-trace | `README.md`, `TASK-MAP.md`, 3× `TASK.md`, 3× `PLAN.md`, `execution-model.md` §2/§5.3/§11, `experiments.md` §2.2/§8, `limitations.md` §4.5, `src/market/**` | **NEEDS REVISION** | A-05, A-17, A-18, A-19, A-23, A-24 | Strategy callback interface (needs m00 decision on boundary ownership); encoder reuse from m00-t02 |
| m02-execution | `README.md`, `TASK-MAP.md`, 3× `TASK.md`, 3× `PLAN.md`, `execution-model.md` §3–10, `src/execution/**` | **NEEDS REVISION** | A-06, A-07, A-15, A-19, A-20, A-22, A-24 | Composed `apply` ownership; golden fixture policy; m01 dependency granularity |
| m03-raft-core | `README.md`, `TASK-MAP.md`, 3× `TASK.md`, 3× `PLAN.md`, `raft-design.md` §3–12, `src/raft/**` | **NEEDS REVISION** | A-04, A-12, A-13, A-14, A-19, A-22, B-31 | Fault ownership (F01/F08/F09/F10/F12); PRNG plumbing; synthetic persist harness |
| m04-simulation | `README.md`, `TASK-MAP.md`, 3× `TASK.md`, 3× `PLAN.md`, `architecture.md` §7–10, `experiments.md` §5–7.1, `raft-design.md` §11–12 | **NEEDS REVISION** | B-01, B-11, B-16, B-20, B-21, B-24, B-25 | Digest-log/observer ownership; TLA pinning/evidence path; shared driver abstraction |
| m05-durability | `README.md`, `TASK-MAP.md`, 3× `TASK.md`, 3× `PLAN.md`, `raft-design.md` §9–10, `limitations.md` §4.3, `experiments.md` F03/F04/F11/F13/F15/F16 | **BLOCKED** | B-02, B-03, B-09, B-11, B-14, B-15, B-19 | WAL corruption/restart policy (ADR rows 6–7); storage-mode/B2 adapter; macOS sync primitive |
| m06-cluster | `README.md`, `TASK-MAP.md`, 3× `TASK.md`, 3× `PLAN.md`, `architecture.md` §7–8/§11, `raft-design.md` §7/§9, `execution-model.md` §10–11 | **BLOCKED** | B-01, B-03, B-04, B-05, B-06, B-07, B-08, B-11, B-13, B-15, B-18, B-21, B-22, B-26, B-30 | D-05 wire format; edit envelope for `proto/`/`build.rs`/`results/`; digest-log API; replay-driver ownership |
| m07-evaluation | `README.md`, `TASK-MAP.md`, 3× `TASK.md`, 3× `PLAN.md`, `experiments.md` §1–9, `limitations.md` §3–4, `architecture.md` §4 | **BLOCKED** | B-01, B-02, B-05, B-11, B-12, B-14, B-15, B-22, B-23, B-31 | Liveness acceptance policy; B2/B3 modes; benchmark evidence path; envelope for `benches/`/`results/`/`docs/`; provenance schema |

## Task-level assessment

### m00 — contracts

| Task | Files inspected | Verdict | Finding IDs | Unresolved deps / decisions |
|---|---|---|---|---|
| m00-t01 decisions | `TASK.md`, `PLAN.md`, `m00/README.md`, `m00/TASK-MAP.md`, `decisions/0001-executable-baseline.md`, `architecture.md` §12, `execution-model.md` §2/§5.3, `raft-design.md` §9–10, `experiments.md` §5–6, `.agents/agents/raft-{planner,implementer}.md`, `AGENT-WORKFLOW.md` | **BLOCKED** | A-01, A-08, A-09, A-10, A-21, A-23 | Owner acceptance of all mandatory ADR rows; planner-vs-implementer ownership; addition of `experiments.md` §6.5 and spec-hygiene scope |
| m00-t02 domain | `TASK.md`, `PLAN.md`, `m00/README.md`, `m00/TASK-MAP.md`, `execution-model.md` §2–4/§9, `architecture.md` §8.2, `src/common/**`, `src/execution/command.rs`, `src/lib.rs`, `Cargo.toml` | **NEEDS REVISION** | A-03, A-11, A-16, A-17, A-19, A-20, A-21, B-32 | Declare `tests/contracts.rs`; freeze encoder/PRNG constructor; assign orphan `src/common/{error,config}.rs`; command-encoding decision (ADR row 3) |
| m00-t03 effects | `TASK.md`, `PLAN.md`, `m00/README.md`, `m00/TASK-MAP.md`, `raft-design.md` §4–10, `architecture.md` §8.1, `src/raft/**`, `src/lib.rs` | **NEEDS REVISION** | A-03, A-11, A-12, A-19, A-21, B-32 | Declare `tests/raft_contracts.rs`; freeze `rng_seed`/PRNG module; persist-token policy (ADR rows 4–5); `src/raft/{node,transport,storage}.rs` disposition |

### m01 — trace

| Task | Files inspected | Verdict | Finding IDs | Unresolved deps / decisions |
|---|---|---|---|---|
| m01-t01 normalize | `TASK.md`, `PLAN.md`, `m01/README.md`, `m01/TASK-MAP.md`, `experiments.md` §2.2, `execution-model.md` §2/§6, `src/market/alpaca/models/**`, `src/market/storage/**`, `src/market/replay.rs` | **NEEDS REVISION** | A-18, A-19, A-24 | Exact-decimal parsing policy; dependency on m00-t02 integer types |
| m01-t02 manifest | `TASK.md`, `PLAN.md`, `m01/README.md`, `m01/TASK-MAP.md`, `experiments.md` §2.2/§8, `execution-model.md` §9.1, `src/market/download/checkpoint.rs`, `src/market/storage/**` | **READY** (reviewer A) with cross-task caveat | A-17, A-19, A-23 | Must consume m00-t02 canonical encoder; nonzero test gate |
| m01-t03 bar-adapter | `TASK.md`, `PLAN.md`, `m01/README.md`, `m01/TASK-MAP.md`, `execution-model.md` §5.3/§11, `limitations.md` §4.5, `src/market/replay.rs`, `src/strategy/**` | **NEEDS REVISION** | A-05, A-19 | Strategy callback trait ownership (m01-t03 vs m06-t02); bar-conversion parameters (ADR row 2) |

### m02 — execution

| Task | Files inspected | Verdict | Finding IDs | Unresolved deps / decisions |
|---|---|---|---|---|
| m02-t01 book | `TASK.md`, `PLAN.md`, `m02/README.md`, `m02/TASK-MAP.md`, `execution-model.md` §5–6/§8, `src/execution/**` | **NEEDS REVISION** | A-06, A-07, A-15, A-19, A-22, A-24 | CLOB policy (ADR row 1); golden fixtures; market-reference state ownership |
| m02-t02 accounting | `TASK.md`, `PLAN.md`, `m02/README.md`, `m02/TASK-MAP.md`, `execution-model.md` §3/§7–8, `src/execution/validation.rs` | **NEEDS REVISION** | A-06, A-15, A-19 | Composed `apply` entry point; `D_market` ownership; integer-only policy (D-08) |
| m02-t03 sessions-digests | `TASK.md`, `PLAN.md`, `m02/README.md`, `m02/TASK-MAP.md`, `execution-model.md` §4/§9–10, `src/execution/**`, `Cargo.toml` | **NEEDS REVISION** | A-06, A-19, A-20 | Digest algorithm dependency; composed `apply`; exact dedup outcome table (ADR row 3) |

### m03 — raft core

| Task | Files inspected | Verdict | Finding IDs | Unresolved deps / decisions |
|---|---|---|---|---|
| m03-t01 election | `TASK.md`, `PLAN.md`, `m03/README.md`, `m03/TASK-MAP.md`, `raft-design.md` §3–4/§8.1–8.4/§12, `src/raft/{election,timer}.rs`, `Cargo.toml` | **NEEDS REVISION** | A-04, A-12, A-19, A-22, A-24 | Seeded PRNG crate/location; F01/F09 evidence; task breadth |
| m03-t02 replication | `TASK.md`, `PLAN.md`, `m03/README.md`, `m03/TASK-MAP.md`, `raft-design.md` §8.5/§8.7/§8.11, `src/raft/{log,replication,rpc}.rs` | **NEEDS REVISION** | A-04, A-14, A-19 | F08/F12 evidence; F10 transport ownership; commit fixture rule |
| m03-t03 commit-apply | `TASK.md`, `PLAN.md`, `m03/README.md`, `m03/TASK-MAP.md`, `raft-design.md` §8.6/§8.8–9, `architecture.md` §8.1, `src/raft/core.rs` | **NEEDS REVISION** | A-13, A-19, B-31 | Synthetic persist harness; "G3 not claimed" label; scenario mapping for `raft_commit.rs` |

### m04 — simulation

| Task | Files inspected | Verdict | Finding IDs | Unresolved deps / decisions |
|---|---|---|---|---|
| m04-t01 scheduler | `TASK.md`, `PLAN.md`, `m04/README.md`, `m04/TASK-MAP.md`, `architecture.md` §7–8/§10, `experiments.md` §7.1, `src/lib.rs` | **NEEDS REVISION** | B-01, B-16, B-18, B-20, B-24 | Digest observer ownership; crash-model document; `Cargo.toml` for PRNG |
| m04-t02 integration | `TASK.md`, `PLAN.md`, `m04/README.md`, `m04/TASK-MAP.md`, `execution-model.md` §1/§10–11, `raft-design.md` §8.9, `src/client/**` (absent) | **NEEDS REVISION** | B-01, B-08, B-16, B-21 | Cross-node `D_state(i)` equality; exclusive `src/client/mod.rs` ownership; shared driver abstraction |
| m04-t03 faults | `TASK.md`, `PLAN.md`, `m04/README.md`, `m04/TASK-MAP.md`, `experiments.md` §5–6, `raft-design.md` §11–12, `scripts/tla/**` (absent) | **NEEDS REVISION** | B-11, B-16, B-20, B-25 | Named invariant set; TLC/JDK pinning and evidence path; F17 numbering; spurious `Cargo.toml` |

### m05 — durability

| Task | Files inspected | Verdict | Finding IDs | Unresolved deps / decisions |
|---|---|---|---|---|
| m05-t01 wal | `TASK.md`, `PLAN.md`, `m05/README.md`, `m05/TASK-MAP.md`, `raft-design.md` §9–10.1–10.3, `limitations.md` §4.3, `src/raft/storage.rs`, `Cargo.toml` | **NEEDS REVISION** | B-02, B-09, B-14, B-17 | Dependency on m00-t03 effect protocol; platform sync primitive; storage mode/B2 adapter; WAL format bounds (ADR row 6) |
| m05-t02 recovery | `TASK.md`, `PLAN.md`, `m05/README.md`, `m05/TASK-MAP.md`, `raft-design.md` §10.4–10.5, `limitations.md` §4.3, `tests/raft_recovery.rs` | **NEEDS REVISION** | B-11, B-19 | Final-record truncation policy; interrupted fresh-init protocol (ADR rows 6–7); F16 owner |
| m05-t03 failpoints | `TASK.md`, `PLAN.md`, `m05/README.md`, `m05/TASK-MAP.md`, `raft-design.md` §9, `experiments.md` F03/F04/F11/F13/F15/F16, `scripts/` | **BLOCKED** | B-03, B-11, B-15, B-17, B-19 | Needs cluster driver for F04/F11/F15; script never run; fail-stop response ordering |

### m06 — cluster

| Task | Files inspected | Verdict | Finding IDs | Unresolved deps / decisions |
|---|---|---|---|---|
| m06-t01 runtime | `TASK.md`, `PLAN.md`, `m06/README.md`, `m06/TASK-MAP.md`, `architecture.md` §7–8/§12 D-05/D-16, `raft-design.md` §7/§9, `config/cluster.toml` | **BLOCKED** | B-01, B-04, B-05, B-06, B-07, B-08, B-18, B-21, B-22, B-30 | D-05 transport decision; envelope for `proto/`/`build.rs`; config classification; digest-log API; reply-correlation ownership |
| m06-t02 replay-client | `TASK.md`, `PLAN.md`, `m06/README.md`, `m06/TASK-MAP.md`, `execution-model.md` §10–11, `architecture.md` D-16, `src/args.rs`, `src/cli.rs`, `src/strategy/**`, `config/strategy.toml` | **NEEDS REVISION** | B-04, B-05, B-07, B-08, B-18, B-22, B-26, B-30 | Replay-driver deliverable; `src/client/mod.rs` ownership; config classification; ingestion regression command |
| m06-t03 failover | `TASK.md`, `PLAN.md`, `m06/README.md`, `m06/TASK-MAP.md`, `experiments.md` §5–6, `architecture.md` §6, `scripts/`, `results/` | **BLOCKED** | B-03, B-05, B-11, B-13, B-15, B-22 | Node-level failpoint owner; real-process test protocol; `results/` ownership; F02/F04 coverage |

### m07 — evaluation

| Task | Files inspected | Verdict | Finding IDs | Unresolved deps / decisions |
|---|---|---|---|---|
| m07-t01 campaign | `TASK.md`, `PLAN.md`, `m07/README.md`, `m07/TASK-MAP.md`, `experiments.md` F01–F16/§6–8, `limitations.md` §3, `results/` | **BLOCKED** | B-01, B-05, B-11, B-15, B-22, B-31 | Digest-log/checker owner; F02/F04 owner; campaign evidence path; task breadth |
| m07-t02 benchmarks | `TASK.md`, `PLAN.md`, `m07/README.md`, `m07/TASK-MAP.md`, `experiments.md` §3–4/§7, `limitations.md` §4.4, `benches/` (absent) | **BLOCKED** | B-02, B-05, B-12, B-14, B-15, B-22 | B2/B3 modes unowned; no bench command; envelope for `benches/`/`results/`; Linux pinning |
| m07-t03 report | `TASK.md`, `PLAN.md`, `m07/README.md`, `m07/TASK-MAP.md`, `experiments.md` §1/§8, `limitations.md` §3–4, `docs/report.md` (absent) | **NEEDS REVISION** | B-05, B-15, B-23 | `docs/report.md`/`docs/demo.md` ownership; provenance schema; `verify_artifacts.sh` execution |

## Coverage accounting

| Bucket | Count | Tasks |
|---|---:|---|
| Reviewed, BLOCKED | 6 | m00-t01, m05-t03, m06-t01, m06-t03, m07-t01, m07-t02 |
| Reviewed, NEEDS REVISION | 17 | all remaining tasks except m01-t02 |
| Reviewed, READY | 1 | m01-t02 (cross-task caveat A-17) |
| Not reviewed | 0 | — |
| Awaiting owner decision (reviewed) | 8 milestones / 24 tasks | all of the above; decisions are listed in the readiness review |
| Falsely marked implemented | 0 | no `REPORT.md` or `evidence/` exists |

Total: 6 + 17 + 1 = 24 tasks. No task is omitted.

## Guarantee coverage map

| Guarantee | Claimed by | Evidence owner after correction | Current status |
|---|---|---|---|
| G1 log agreement | m03, m04, m06, m07 | m03 protocol tests + m04 global observer + m06 process run + m07 campaign | No implementation; evidence path incomplete (B-01) |
| G2 deterministic application | m02, m04, m06, m07 | m02 composed `apply` digests + m04 cross-node `D_state(i)` + m06 replay + m07 campaign | No implementation; composed `apply` unowned (A-06) |
| G3 acknowledged durability | m05, m06, m07 | m05 durable WAL/failpoints + m06 real-process crash + m07 Linux campaign | No implementation; simulated-storage leakage (A-02); macOS primitive unowned (B-14) |
| G4 effectively-once | m02, m04, m06, m07 | m02 sessions + m04 retry simulation + m06 process failover | No implementation; dedup tests exist only as placeholders |
| G5 conditional liveness | m03, m04, m06, m07 | m03 election tests + m06 process failover + m07 measured distribution | No implementation; fixed bound conflicts with ADR (B-12) |

## Unresolved decisions blocking coverage

| Decision | Affected milestones/tasks | Status |
|---|---|---|
| CLOB + synthetic quotes vs exact next-open | m01-t03, m02-t01..t03, m06-t02, m07 | Proposed (ADR row 1–2) |
| Canonical command encoding and bounds | m00-t02, m01-t02, m02-t03, m04-t01 | Proposed (ADR row 3) |
| One outstanding persist token / reply correlation | m00-t03, m03-t03, m05-t01, m06-t01 | Proposed (ADR rows 4–5) |
| WAL final-record and initialization policy | m05-t02, m05-t03 | Proposed (ADR rows 6–7) |
| Runtime locations and orphan stubs | m00-t02, m00-t03, m05-t01, m06-t01 | Proposed (ADR row 8) |
| CLI surface | m06-t02 | Unresolved (D-16) |
| Fault campaign F01–F16 / F17 deferred | m04-t03, m05-t03, m06-t03, m07-t01 | Proposed (ADR row 10) |
| Liveness bound as measured vs asserted | m07-t01, m07-t02, m07-t03 | Proposed (ADR row 11; conflicts with `experiments.md` §6.5) |
| Formal model bounds/tooling | m04-t03 | Proposed (ADR row 12) |
| Transport wire format | m06-t01 | Unresolved (D-05) |
| Implementer edit envelope for `benches/`, `results/`, `docs/report.md`, `proto/`, `build.rs` | m06-t01, m06-t03, m07-t01..t03 | Not yet a decision row; must be decided before those tasks |
