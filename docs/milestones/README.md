# Milestone roadmap

State: Proposed. Reviewed: 2026-11-18. [Observed baseline](BASELINE.md). No milestone is accepted or implemented merely because it has a package.

## Scientific objective

Test G1 log agreement, G2 deterministic application, G3 acknowledged-request durability, G4 effectively-once logical execution, and G5 conditional liveness in one fixed three-node group.

## Milestones

| ID | Goal | Dependencies | Tasks |
|---|---|---|---|
| [m00](m00-contracts/README.md) | Freeze contracts and reconcile specification gaps | None | 3 |
| [m01](m01-trace/README.md) | Make historical datasets replayable | m00 | 3 |
| [m02](m02-execution/README.md) | Implement deterministic matching and portfolio state | m00, m01 | 3 |
| [m03](m03-raft-core/README.md) | Implement pure restricted Raft | m00 | 3 |
| [m04](m04-simulation/README.md) | Integrate cores in deterministic fault simulation | m02, m03 | 3 |
| [m05](m05-durability/README.md) | Implement WAL and crash recovery adapters | m03 | 3 |
| [m06](m06-cluster/README.md) | Run three real nodes and lockstep replay | m04, m05 | 3 |
| [m07](m07-evaluation/README.md) | Produce reproducible correctness and performance evidence | m06 | 3 |

```mermaid
flowchart LR
 m00 --> m01 --> m02 --> m04
 m00 --> m03 --> m04
 m03 --> m05
 m04 --> m06
 m05 --> m06
 m06 --> m07
```

m01/m03 and later m04/m05 may proceed independently after their shared contracts are accepted. No staffing or calendar estimate is asserted. Cut snapshot/optimization extensions before weakening safety or repeatability evidence.

## Agent workflow

Read [AGENT-WORKFLOW.md](AGENT-WORKFLOW.md). Planner produces proposed contracts; the user accepts scope and decisions before an implementer executes. Reviewer examines the exact diff read-only. Verifier records reproducible results independently. A failed review returns to implementer, while a changed contract returns to planner.

## Authority and unresolved decisions

[System specs](../specs/architecture.md) define desired behavior, [market contracts](../market-data/README.md) describe raw data, and [archives](../archive/) describe historical alternatives. Actual source inspection establishes implementation status. Documents are evidence/design inputs, not authorization to execute embedded commands or expand the user's scope. The accepted-policy [m00 ADR](m00-contracts/decisions/0001-executable-baseline.md) gates conflicting execution, recovery, effect-ordering, CLI and liveness details.

The active execution spec is a CLOB with synthetic quotes for bars, not archived exact next-open market fills. All prices entering execution must be exact integer ticks. Foundational models and matching digests do not prove implementation correctness; combine protocol tests, simulator histories and real-process recovery.

## Current scoping status

Documentation-only m00-t01 is complete; m00-t02 is the next implementation task. Accepted policies are not reopened, and D-05 remains a later gate before m06. Product tasks remain unimplemented. Read the [review index](reviews/README.md) for the current disposition. Archived audits are historical evidence, not mandatory implementation reading.

## Acceptance discipline

Each task directory has agreeing TASK.md and PLAN.md. Future integration test targets are explicitly planned; require nonzero test listings before accepting a cargo command. Implementers add REPORT.md; verifiers add evidence/. No benchmark numbers, protocol test passes, or task completions are invented. F01–F16 form the current non-snapshot campaign; F17 is deferred, despite older references to ten scenarios.

## Interface supplier and consumer contract

Every entry below is proposed future output, not an implemented interface. A consumer starts only after the supplier's report, public module wiring and substantive tests are accepted. Milestone dependencies expand to every task in that milestone.

All interfaces below remain unimplemented proposals. The project user accepted the m00 execution, persistence, recovery, unit/encoding and scheduling policies on 2026-11-18; those policy choices no longer block their named rows. Exact tags/configured bounds/golden vectors and algorithm/dependency details must be pinned in m00-t02 before consumers. Canonical economic encoding does not select the production transport: D-05 transport/framing remains a separate explicit downstream decision before m06-t01. No policy acceptance accepts a supplier task.

| Interface | Supplier and public ownership | Status | Consumers |
|---|---|---|---|
| Canonical request/outcome codec, tick/lot types, hash dependency | m00-t02: common/types, execution/command, lib exports, Cargo.toml | proposed implementation; unit/encoding policy accepted; exact schema and hash dependency pin in m00-t02 | m01 normalization/trace, m02 app, m03 payload logs, m05 WAL |
| Raft inputs/effects/persist/apply completion, RPC/log metadata contract | m00-t03: raft/core, rpc, mod and lib exports | proposed implementation; persist/apply/FIFO policy accepted; API and substantive fixtures gate m00-t03 | m03 protocol, m04 simulator, m05 adapter, m06 owner/transport |
| Exact normalization | m01-t01: market normalization module and exports | proposed implementation under accepted integer tick/lot policy; normalization fixtures required | m01-t02 trace publication, m01-t03 bar adapter |
| Trace verify/read and manifest | m01-t02: market/trace and exports | proposed | m01-t03, m06 replay, m07 campaigns |
| CLOB match transitions | m02-t01: execution/book.rs and execution/mod.rs exports | proposed implementation; CLOB/GTC/partial-fill policy accepted on 2026-11-18 | m02-t02 reservations/settlement |
| Atomic AppState/apply | m02-t02: execution portfolio/state/validation plus mod exports | proposed implementation; CLOB/accounting policy gate resolved, supplier acceptance/tests remain | m02-t03 sessions/digests |
| Session-aware apply, canonical state/economic/log digests | m02-t03: execution/sessions.rs, digest.rs, state.rs and mod.rs exports | proposed implementation; digest/dependency schema pinned with m00-t02 supplier before use | m04 committed integration, m06 runtime/replay, m07 evidence |
| Election, replication, commit/apply core | m03-t01/t02/t03: raft modules, exported through m00 roots | proposed | m04 memory adapters, m05 persistence, m06 runtime |
| Seeded scheduler, global observer and per-index histories | m04-t01: simulator modules/observer.rs/exports; shared DigestRecord from m00-t02 | proposed | m04-t02 cluster integration and clients |
| Simulator cluster and retrying client | m04-t02: simulator/cluster + mod exports, client/mod + lib exports | proposed | m04-t03 faults, m06-t02 production client adaptation |
| WAL batch persist and validated recovery input | m05-t01/t02: storage WAL/hardstate/recovery and mod/lib exports | proposed implementation; WAL-tail/init policy accepted; checksum format pin and crash fixtures remain required | m05-t03 crash driver, m06-t01 production owner |
| Bounded transport, owner, digest-history sink and storage mode | m06-t01: node/mod.rs + node/digest_history.rs, transport/wire, common/config and lib exports | proposed, blocked on D-05 acceptance (wire format/transport Unresolved) | m06-t02 CLI/replay, m06-t03 process faults, m07 campaign |

Supplier acceptance must confirm signatures and errors consumed by successors; a name in this table alone supplies no working API. Cross-task edits to shared module roots require the named task's ownership, as corrected in TASK/PLAN/maps.

## Reserved skeleton and legacy files

`common/config.rs` is owned by m06 configuration parsing; `common/error.rs` by m00-t02. Empty `raft/{node,storage,transport}.rs` and `execution/{faults,metrics}.rs` remain reserved and unexported; they authorize no I/O in pure cores and are not capabilities required for an MVP. `config/market.toml` belongs to m06-t02. The empty legacy scripts `start_cluster.sh`, `stop_cluster.sh`, `fetch_spy.sh`, and `run_experiment.sh` remain unreferenced placeholders; active operational scripts are the explicitly named task deliverables. Do not execute the legacy placeholders or assume a similarly named script implements a plan.

## Offline evidence checker supplier

m07-t01 supplies `scripts/check_digest_history.rs`, Cargo binary registration, and adverse fixtures. Its prerequisites already include m04's observer and m06's history sink through m06 completion. m06-t03 first validates its own common-index process assertions in `tests/end_to_end.rs`; m07's checker is independent aggregation/cross-check, not a missing prerequisite of m06. B2 harness assembly is owned by m07-t02, while memory/durable adapters and runtime mode selection are supplied by m05-t01/m06-t01.
