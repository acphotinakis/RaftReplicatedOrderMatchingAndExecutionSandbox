# Resolution ledger: findings to corrections

- Coordinator: `raft-orchestrator` (DeepSeek V4.1 Flash)
- Date: 2026-11-18
- Inputs: [readiness review](deepseek-readiness-review.md) (findings A-01…A-24, B-01…B-32), [coverage matrix](deepseek-coverage-matrix.md)
- Status vocabulary: `Open`, `Corrected`, `Rejected (reason)`, `Deferred (consequence)`, `Awaiting owner decision`
- No finding is marked `Corrected` until a focused re-review and the readiness verifier confirm it.

## Correction work packages

| ID | Correction | Primary files | Status | User decision |
|---|---|---|---|---|
| C-01 | Reclassify m00-t01 as a planner/owner decision checkpoint on the existing ADR; add `experiments.md` §6.5 and spec-hygiene scope; require nonzero diff and named decision owner; do not recreate the ADR | `m00-contracts/tasks/m00-t01-decisions/{TASK,PLAN}.md`, `m00-contracts/TASK-MAP.md`, `m00-contracts/README.md`, ADR | Open | Yes: ADR rows 1–7, 10–12 |
| C-02 | Declare `tests/contracts.rs` and `tests/raft_contracts.rs` as m00 deliverables and TASK-MAP outputs; name the persist-token / payload-mismatch cases | `m00-t02-domain/*`, `m00-t03-effects/*`, `m00-contracts/TASK-MAP.md` | Open | No (structural) |
| C-03 | Replace bare `cargo test --test X -- --list` with an explicit nonzero-count gate in every PLAN | all 24 `PLAN.md` | Open | No (structural) |
| C-04 | Rewrite `experiments.md` §9.1 as a scenario→task→test-target ownership matrix with exactly one certification owner per scenario; label simulation evidence non-durable; move F10 to m04; add F04 to m06-t03; map `tests/raft_commit.rs` | `experiments.md`, m03/m04/m05/m06/m07 `TASK-MAP.md`, affected `TASK.md` | Open | Partly: campaign scope row 10 |
| C-05 | Assign per-applied-index digest record + sink + checker: pure `DigestRecord`/observer in m04-t01, production sink in m06-t01, offline checker in m07-t01; extend inspection contract with history | `m04-t01`, `m06-t01`, `m07-t01`, `architecture.md` §8.5 | Open | No (structural), but API shape is a design choice |
| C-06 | Name `src/execution/state.rs::apply` as the single composed apply/digest entry point in m02-t02; make m02-t03 drive it; assign `D_market` field ownership | `m02-t02`, `m02-t03`, `m02/TASK-MAP.md` | Open | No |
| C-07 | Define checked-in golden fixtures and expected `D_book`/`D_fills` for m02-t01; no self-generated goldens | `m02-t01` | Open | No |
| C-08 | Freeze a `StrategyCallback` trait in m01-t03; require m06-t02 to implement that exact trait | `m01-t03`, `m06-t02`, `m01/TASK-MAP.md` | Open | No |
| C-09 | Require m01-t02 to consume the m00-t02 canonical encoder and add a byte-equality cross-check against `Command::MarketEvent` payloads | `m01-t02` | Open | No |
| C-10 | Add "no binary-float parse" criterion and f64-hostile decimal fixtures to m01-t01 | `m01-t01` | Open | No |
| C-11 | Freeze the `rng_seed: u64` constructor and PRNG type/location in m00-t03; name the dependency/location in m03-t01; give m04-t01 a declared dependency or a no-dependency PRNG | `m00-t03`, `m03-t01`, `m04-t01`, `architecture.md` §8.1 | Open | No |
| C-12 | Add an in-test deterministic persist-token harness to m03-t03, assert no send before completion, record "G3 not claimed"; define the commit-injection fixture for m03-t02 | `m03-t03`, `m03-t02` | Open | No |
| C-13 | Add m00-t03 dependency and `raft-design.md` §9.2 order citation to m05-t01; add platform sync module (`fdatasync`/`fsync`+dir vs `F_FULLFSYNC`); add m05-t02 fixtures for zero-length WAL, WAL-only, hardstate-only, valid-prefix+invalid-tail | `m05-t01`, `m05-t02`, `m05/TASK-MAP.md` | Open | Yes: WAL corruption/restart policy rows 6–7 |
| C-14 | Narrow m05-t03 to storage-level failpoints; move F04/F11/F15 to m06-t03; make `scripts/test_storage_crashes.sh` an executed validation command | `m05-t03`, `m06-t03`, `m05/README.md`, `experiments.md` | Open | Partly: campaign ownership row 10 |
| C-15 | Make m06-t01 conditional on D-05; default to length-prefixed frames carrying opaque canonical bytes in `src/transport/wire.rs`; remove `proto/`/`build.rs` unless the envelope is explicitly extended; reclassify existing config files | `m06-t01`, `m06/TASK-MAP.md`, `architecture.md` D-05 | Open | Yes: transport + envelope |
| C-16 | Give the replay driver one owner (`src/replay/driver.rs` in m06-t02); make m06-t02 modify, not create, `src/client/mod.rs`; rename transport `rpc.rs` to `wire.rs`/`frame.rs` | `m06-t02`, `m04-t02`, `m06/TASK-MAP.md` | Open | No |
| C-17 | Make `scripts/run_failover.sh` the authoritative real-process driver with ephemeral ports, PID files, cleanup trap, timeouts, serialized/ignored test; add it to validation | `m06-t03` | Open | No |
| C-18 | Assign B2/B3 capabilities: storage-mode/durability-none adapter in m05-t01; config field in m06-t01; require `cargo bench` + `scripts/run_benchmarks.sh` in m07-t02 | `m05-t01`, `m06-t01`, `m07-t02` | Open | No (technical) |
| C-19 | Separate evidence ownership: `results/**` to verifier, `docs/report.md`/`docs/demo.md` to planner; extend provenance schema; put `verify_artifacts.sh` in commands | `m06-t03`, `m07-t01`, `m07-t02`, `m07-t03`, `AGENT-WORKFLOW.md`, `experiments.md` §8 | Open | Yes: edit envelope |
| C-20 | Fix file classification and dependency precision: config files are existing/empty; `src/client/mod.rs` is a prerequisite output; core.rs is absent at baseline but present at task start; milestone-level deps replaced by specific task deps | all affected `TASK.md`/`PLAN.md`/`TASK-MAP.md` | Open | No |
| C-21 | Give every orphan a disposition: `src/common/{error,config}.rs`, `src/execution/{faults,metrics}.rs`, `src/raft/{node,transport,storage}.rs`, `config/market.toml`, legacy `scripts/*.sh`; prefer reusing existing script names | `m00-t02`, `m00-t03`, `m05-t01`, `m06-t01`, `m07/*`, `TASK-MAP.md` | Open | No |
| C-22 | Extract the pure effect-ordering/driver decision into one owned module (m03-t03 or m04-t02) and require m06-t01 to reuse it and replay a simulated history | `m03-t03`, `m04-t02`, `m06-t01` | Open | No |
| C-23 | Require m04-t01 global observer (R1/R2/R6/R8/R9/R10), pairwise log comparison (R3), leader-completeness ledger (R4), cross-node `D_state(i)` equality; m04-t03 names R1–R11/A1–A8; add a storage-model subsection or explicit citations | `m04-t01`, `m04-t02`, `m04-t03`, `limitations.md`/`architecture.md` | Open | No |
| C-24 | Pin TLC and JDK versions in `scripts/check_model.sh`; declare a host/evidence location; record absence as BLOCKED, not skipped | `m04-t03` | Open | No |
| C-25 | Decompose oversized tasks into named acceptance checks without changing the 24-task inventory; record any future split as deferred with consequence | `m02-t01`, `m03-t01`, `m06-t01`, `m06-t02`, `m07-t01`, `m07-t02` | Open | No (inventory preserved) |
| C-26 | Spec hygiene: refresh `architecture.md` §11; fix `experiments.md` header and F16 wording; fix `docs/README.md` count and broken link; fix `raft-design.md` F18/F17; state baseline revision delta | `architecture.md`, `experiments.md`, `docs/README.md`, `raft-design.md`, `BASELINE.md` | Open | No |
| C-27 | Restate `experiments.md` §6.5 as a recorded failover distribution with PASS = eventual commit under stated assumptions; bound reported, not asserted | `experiments.md`, `m07/*` | Open | Yes: liveness policy |
| C-28 | Name exact outcomes in tautological criteria: `Rejected(KeyConflict)` and the dedup table; no caching of KeyConflict | `m00-t02`, `m02-t03` | Open | No |
| C-29 | Add ingestion regression commands to m06-t02; add required provenance keys (arch, sync primitive, config hash, per-artifact revision) validated by `tests/artifact_manifest.rs` | `m06-t02`, `m07-t03`, `experiments.md` §8 | Open | No |
| C-30 | Add ADR decision-dependency lines to every task that cannot proceed before an owner decision; keep statuses Proposed/Unresolved | all affected `TASK.md` | Open | Yes (by definition) |

## Finding-to-correction index

| Finding | Severity | Correction | Status | Re-review | Remaining user decision |
|---|---|---|---|---|---|
| A-01 | CRITICAL | C-01 | Open | Pending | Owner acceptance path for ADR |
| A-02 | CRITICAL | C-04 | Open | Pending | Campaign ownership row 10 |
| A-03 | HIGH | C-02, C-03 | Open | Pending | — |
| A-04 | HIGH | C-04 | Open | Pending | — |
| A-05 | HIGH | C-08 | Open | Pending | — |
| A-06 | HIGH | C-06 | Open | Pending | — |
| A-07 | HIGH | C-07 | Open | Pending | — |
| A-08 | HIGH | C-01, C-27 | Open | Pending | Liveness policy |
| A-09 | HIGH | C-26 | Open | Pending | — |
| A-10 | HIGH | C-26 | Open | Pending | — |
| A-11 | MEDIUM | C-21 | Open | Pending | — |
| A-12 | MEDIUM | C-11 | Open | Pending | — |
| A-13 | MEDIUM | C-12 | Open | Pending | — |
| A-14 | MEDIUM | C-12 | Open | Pending | — |
| A-15 | MEDIUM | C-06 | Open | Pending | — |
| A-16 | MEDIUM | C-20 | Open | Pending | — |
| A-17 | MEDIUM | C-09 | Open | Pending | — |
| A-18 | MEDIUM | C-10 | Open | Pending | — |
| A-19 | MEDIUM | C-03 | Open | Pending | — |
| A-20 | MEDIUM | C-28 | Open | Pending | — |
| A-21 | MEDIUM | C-01, C-26 | Open | Pending | — |
| A-22 | MEDIUM | C-25 | Open | Pending | — |
| A-23 | LOW | C-26 | Open | Pending | — |
| A-24 | LOW | C-20 | Open | Pending | — |
| B-01 | CRITICAL | C-05 | Open | Pending | API shape (design choice) |
| B-02 | CRITICAL | C-18 | Open | Pending | — |
| B-03 | CRITICAL | C-14 | Open | Pending | Campaign ownership row 10 |
| B-04 | HIGH | C-05 | Open | Pending | — |
| B-05 | HIGH | C-15, C-19 | Open | Pending | Edit envelope |
| B-06 | HIGH | C-15 | Open | Pending | Transport D-05 |
| B-07 | HIGH | C-20 | Open | Pending | — |
| B-08 | HIGH | C-16 | Open | Pending | — |
| B-09 | HIGH | C-13 | Open | Pending | — |
| B-10 | HIGH | C-26 | Open | Pending | — |
| B-11 | HIGH | C-04 | Open | Pending | Campaign ownership row 10 |
| B-12 | HIGH | C-27 | Open | Pending | Liveness policy |
| B-13 | HIGH | C-17 | Open | Pending | — |
| B-14 | HIGH | C-13 | Open | Pending | Storage assumptions row 7 |
| B-15 | HIGH | C-14, C-17, C-19 | Open | Pending | Edit envelope |
| B-16 | HIGH | C-23 | Open | Pending | — |
| B-17 | MEDIUM | C-03 | Open | Pending | — |
| B-18 | MEDIUM | C-21 | Open | Pending | — |
| B-19 | MEDIUM | C-13 | Open | Pending | WAL policy rows 6–7 |
| B-20 | MEDIUM | C-11 | Open | Pending | — |
| B-21 | MEDIUM | C-22 | Open | Pending | — |
| B-22 | MEDIUM | C-25 | Open | Pending | — |
| B-23 | MEDIUM | C-29 | Open | Pending | — |
| B-24 | MEDIUM | C-23 | Open | Pending | — |
| B-25 | MEDIUM | C-24 | Open | Pending | — |
| B-26 | MEDIUM | C-29 | Open | Pending | — |
| B-27 | LOW | C-26 | Open | Pending | — |
| B-28 | LOW | C-26 | Open | Pending | — |
| B-29 | LOW | C-26 | Open | Pending | — |
| B-30 | LOW | C-15, C-16 | Open | Pending | — |
| B-31 | LOW | C-04 | Open | Pending | — |
| B-32 | LOW | C-02, C-03 | Open | Pending | — |

## Explicitly deferred or rejected

| Item | Decision | Consequence | Owner |
|---|---|---|---|
| Split m06-t01, m06-t02, m07-t01, m02-t01, m03-t01 into new task IDs | **Deferred** in this pass | 24-task inventory preserved; breadth mitigated by named acceptance checks (C-25). A later split requires renumbering and reference updates | Planner + owner |
| Widen implementer envelope to `proto/`, `build.rs`, `benches/`, `results/`, `docs/report.md` | **Awaiting owner decision** | Until decided, m06-t01 defaults to hand-rolled frames without codegen; m07 report/evidence ownership stays split | Owner |
| Accept CLOB vs archived next-open | **Awaiting owner decision** | m01-t03/m02 tasks remain Proposed; no implementation starts | Owner |
| Accept one-outstanding persist token | **Awaiting owner decision** | m00-t03/m03-t03/m05-t01 remain Proposed | Owner |
| Accept final-record truncation policy | **Awaiting owner decision** | m05-t02/m05-t03 remain Proposed | Owner |

## Ledger maintenance rule

The planner updates only the correction status and affected files. The coordinator records re-review and verifier results. The project owner records acceptance of ADR rows. No status advances to `Corrected` on the planner's assertion alone.
