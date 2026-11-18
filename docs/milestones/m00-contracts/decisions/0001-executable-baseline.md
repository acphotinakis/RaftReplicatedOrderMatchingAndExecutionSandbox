# ADR 0001: Freeze an executable baseline before implementation

- Status: Proposed
- Date: 2026-11-18
- Milestone: m00
- Acceptance: Pending project-owner decision; no policy below is newly accepted by this planning task.

## Context

The current program implements ingestion, dataset storage and plots. Raft, strategy, execution and replay are stubs. Specifications remain proposed and include stale implementation-status prose and conflicting scenario labels. [Baseline](../../BASELINE.md) distinguishes current behavior from desired guarantees.

## Proposed decisions requiring acceptance

| Question | Recommendation | Alternatives/consequences |
|---|---|---|
| Execution contract | Follow execution-model CLOB with GTC limits, partial fills, quote-driven external liquidity; trade events update reference only | Archived market-order exact next-open model is simpler but does not exercise matching; choosing it requires revising active scope |
| OHLCV conversion | Emit opening synthetic quote then clear; manifest pins half-spread, size, collar, bar-close callback schedule, final-bar order policy | Synthetic spread prices are not exact open; no claim of real opening liquidity or intrabar ordering |
| Command encoding | Freeze version/tags/field widths/endian/max lengths and payload mismatch behavior for repeated key | JSON/protobuf may be transport; canonical economic/log encoding must remain explicit and stable |
| Persist effect contract | One outstanding token, dependent sends withheld, reentrant completion ordering and in-flight apply acknowledgments specified | Multiple outstanding effects add scheduling hazards and are deferred |
| Reply correlation | Tag responses with request/log range so delayed failures cannot undo newer progress | One in-flight request without response identity is insufficient against delayed duplicates |
| WAL corruption | Define recoverable unacknowledged torn-tail policy and refusal for synchronized corruption; assess final-record ambiguity explicitly | A final CRC failure cannot by itself prove the bytes were unsynchronized. Do not promise safe truncation of every invalid final record |
| Restart initialization | Define durable empty WAL/hardstate creation transaction and partial-creation recovery | Existing prose refusing startup when only one exists conflicts with interrupted fresh initialization unless crash windows are specified |
| Runtime location | Effectful WAL in src/storage, owner driver src/node, transport src/transport; raft/storage.rs remains pure recovery input contracts or unused | Never place filesystem or Tokio work inside pure src/raft merely because a placeholder name exists |
| CLI | Preserve bars/quotes/trades/plot/list and add explicit node/replay/inspect/simulate controls | Architecture D-16 description of current CLI is stale; no unrelated compiler commands exist |
| Campaign | Track F01–F16 as mandatory non-snapshot experiments; F17 deferred | Align cross-references that use older F17/F18 corruption/storage numbering; unsynced write may survive a crash and is not necessarily torn |
| Liveness | Test eventual progress after a stable majority under stated bounds; record observed failover distribution | A fixed two-election-timeout bound is an empirical hypothesis, not a general Raft guarantee |
| Formal model | Fix model states, bounds, fair scheduling assumptions and dedup abstraction before TLC campaign | Passing bounded model checks does not prove Rust or real filesystem semantics |

## Acceptance record

For each row, record accepted policy, owner/date, affected spec sections and task IDs before its downstream task begins. Unresolved mandatory rows block only dependent tasks, not independent evidence collection. No source-code modification belongs to this ADR task.

## Consequences

G1–G5 remain claims under test. All state-changing events traverse the log; integer normalization separates raw f64 provider models from deterministic cores. Linux is the durability/performance reference; weaker development adapters are explicitly labeled. Snapshots, cancellation, membership changes and optimizer extensions remain deferred.

## References

- [Architecture decisions](../../../specs/architecture.md), §12.
- [Raft](../../../specs/raft-design.md), §7–10; Ongaro Figure 2 and dissertation Chapters 3,6,10.
- [Execution](../../../specs/execution-model.md), §2,4,5.3,9–11.
- [Experiments](../../../specs/experiments.md), §5–7, and [limitations](../../../specs/limitations.md).
- [Gjengset guide](../../../research/markdown/gjengset2016-raft-guide.md): heartbeat prefix checks, truncation, current-term commitment.
