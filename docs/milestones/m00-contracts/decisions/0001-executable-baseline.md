# ADR 0001: Freeze an executable baseline before implementation

- Status: Accepted policy baseline; detailed successor schemas remain gated
- Date: 2026-11-18
- Milestone: m00
- Acceptance: Explicit project-user policy acceptance on 2026-11-18, recorded below. Documentation-only m00-t01 correction is authorized by the current project-user request; independent completion verification remains required.

## Context

The current program implements ingestion, dataset storage and plots. Raft, strategy, execution and replay are stubs. Specifications remain proposed and include stale implementation-status prose and conflicting scenario labels. [Baseline](../../BASELINE.md) distinguishes current behavior from desired guarantees.

## Policy baseline and successor freeze gates

Policy choices below were explicitly accepted by the project user on 2026-11-18 as bounded by the exact acceptance record. Detailed schema/model values and transport selection retain named downstream gates. No task is accepted by this record.

| # | Question | Accepted policy / retained successor output | Alternatives/consequences | Status |
|---|---|---|---|---|
| 1 | Execution contract | Follow execution-model CLOB with GTC limits, partial fills, quote-driven external liquidity; trade events update reference only | Archived market-order exact next-open model is simpler but does not exercise matching; choosing it requires revising active scope | **Accepted policy — 2026-11-18; technical freeze gates retained** |
| 2 | OHLCV conversion | Emit opening synthetic quote then clear; manifest pins half-spread, size, collar, bar-close callback schedule, final-bar order policy | Synthetic spread prices are not exact open; no claim of real opening liquidity or intrabar ordering | **Accepted policy — 2026-11-18; technical freeze gates retained** |
| 3 | Command encoding | Freeze version/tags/field widths/endian/max lengths and payload mismatch behavior for repeated key | JSON/protobuf may be transport; canonical economic/log encoding must remain explicit and stable | **Accepted policy — 2026-11-18; technical freeze gates retained** |
| 4 | Persist effect contract | One outstanding token, dependent sends withheld, reentrant completion ordering and in-flight apply acknowledgments specified | Multiple outstanding effects add scheduling hazards and are deferred | **Accepted policy — 2026-11-18; technical freeze gates retained** |
| 5 | Reply correlation | Tag responses with request/log range so delayed failures cannot undo newer progress | One in-flight request without response identity is insufficient against delayed duplicates | **Accepted policy — 2026-11-18; technical freeze gates retained** |
| 6 | WAL corruption | Define recoverable unacknowledged torn-tail policy and refusal for synchronized corruption; assess final-record ambiguity explicitly | A final CRC failure cannot by itself prove the bytes were unsynchronized. Do not promise safe truncation of every invalid final record | **Accepted policy — 2026-11-18; technical freeze gates retained** |
| 7 | Restart initialization | Define durable empty WAL/hardstate creation transaction and partial-creation recovery | Existing prose refusing startup when only one exists conflicts with interrupted fresh initialization unless crash windows are specified | **Accepted policy — 2026-11-18; technical freeze gates retained** |
| 8 | Runtime location | Effectful WAL in src/storage, owner driver src/node, transport src/transport; raft/storage.rs remains pure recovery input contracts or unused | Never place filesystem or Tokio work inside pure src/raft merely because a placeholder name exists | **Accepted policy — 2026-11-18; technical freeze gates retained** |
| 9 | CLI | Preserve bars/quotes/trades/plot/list and add explicit node/replay/inspect/simulate controls | Architecture D-16 description of current CLI is stale; no unrelated compiler commands exist | **Accepted policy — 2026-11-18; technical freeze gates retained** |
| 10 | Campaign | Track F01–F16 as mandatory non-snapshot experiments; F17 deferred | Align cross-references that use older F17/F18 corruption/storage numbering; unsynced write may survive a crash and is not necessarily torn | **Accepted policy — 2026-11-18; technical freeze gates retained** |
| 11 | Liveness | Test eventual progress after a stable majority under stated bounds; record observed failover distribution | A fixed two-election-timeout bound is an empirical hypothesis, not a general Raft guarantee | **Accepted policy — 2026-11-18; technical freeze gates retained** |
| 12 | Formal model | Fix model states, bounds, fair scheduling assumptions and dedup abstraction before TLC campaign | Passing bounded model checks does not prove Rust or real filesystem semantics | **Accepted policy — 2026-11-18; technical freeze gates retained** |

## Accepted concrete policy details

The project user accepted the following policies on 2026-11-18. Their implementation remains a future explicitly accepted task.

### Persistence, application and acknowledgment

Accepted strict baseline: one logical node owner and at most one outstanding `PersistToken`. Queue ordinary Tick/Receive/Propose inputs during persistence. Synchronize hard state first, then truncation, then appended entries; complete the matching token before any dependent network send or success reply. Drain the older Ready's remaining effects in send/apply/respond order before draining effects returned by completion callbacks, so reentrant completion cannot overtake an older batch. Reject unexpected/duplicate tokens without advancing durable state. Storage write/sync errors stop the node and release no dependent effects.

Track a separate delivered/in-flight apply position and acknowledged `last_applied`: emit each committed index once per incarnation, accept only its matching apply completion and outcome, then advance. Client apply-stage success requires that outcome, current leadership/proposal term, and current-term majority-synchronized commitment. Step-down invalidates pending success replies. Persist-then-send costs roughly leader-sync + RTT + follower-sync; pipelining/parallel synchronization is deferred. Affects m00-t03, m03, m04, m05 and m06.

### WAL recovery and storage assumptions

Accepted crash-storage model: a successful required file/directory synchronization survives a crash; later disk loss, post-sync byte mutation and hardware lying about completion are outside recoverable crash semantics. Complete records must pass bounded framing, CRC, schema, contiguous index and term checks. Refuse startup for any complete invalid record, including a final bad CRC. Only EOF-short trailing framing/payload/checksum is eligible for truncation to the complete valid prefix under this explicit crash-only assumption. Unsynchronized writes may survive intact and must not automatically be discarded. Corruption at any position fails closed; CRC location alone cannot prove absence of synchronized data. Affects m05-t01/t02/t03, m06 recovery and F03/F13/F16.

Alternative: refuse every invalid/incomplete tail (simpler but blocks routine mid-write recovery). A broader model permitting post-sync damage requires additional durable-boundary evidence and a revised recovery design; do not silently claim the crash-only policy covers it. The final-CRC ambiguity is resolved conservatively by refusing it, not by scanning for another valid record.

### Fresh initialization and restart

Accepted explicit initialization transaction: create a sibling staging directory under runtime, write term-0/no-vote hard state and empty WAL, synchronize both files and the staging directory, atomically rename the directory to its final node path, then synchronize the runtime parent. No network response or election is enabled before publication synchronization succeeds. A final directory is always validated before interpreting staging remnants; never discard staging as a substitute for validating an ambiguous final state. Staging-only interrupted fresh initialization may be explicitly retried. An existing empty final directory requires explicit initialization; a missing/corrupt component of an existing initialized identity refuses startup, with no automatic reset or identity reuse.

Restart restores durable term/vote/log as follower with empty application, `commit_index = last_applied = 0`. Relearn commitment, then replay only the committed prefix; a new leader's current-term Noop makes the safe prior prefix committable after a full-cluster restart. Affects m05-t01/t02 and m06. Existing flat-file recovery prose must be reconciled to the proposed publication layout in m00-t01.

### Fields still requiring a freeze

No arbitrary numeric payload/instrument/account defaults are accepted. Explicit configured bounds are mandatory; exact values and golden vectors must be pinned/reviewed within m00-t02 before consumers.

Existing proposed schema widths are u16 version; u64 IDs/sequences; i64 ticks/lots; big-endian fixed integers; one-byte tags; u32 lengths/counts; price scale -4. Existing deduplication policy is one outstanding request per declared client, cached latest outcome, KeyConflict for equal key/different canonical payload, StaleSequence and SequenceGap without economic mutation. Versioned fixed-width BE encoding policy and deterministic configurable bound enforcement were explicitly accepted on 2026-11-18. Exact numeric enum tags, configured payload/account/instrument bounds and golden byte fixtures are pinned/reviewed outputs within m00-t02 before its exit and successor use; detailed model bounds/fairness are pinned before m04-t03 increment B. Sequence exhaustion is an accepted typed no-wrap rejection; RPC responses carry request identity and log range. The ADR must identify which fields have explicit owner acceptance and which remain unresolved; a promise to define them is not an accepted contract.

Accepted bar policy requires explicit per-run half-spread/size/collar and schedule in the manifest, final no-next-bar intent NotSubmitted, and pending GTC state/digest retention. Formal bounds/fairness/dedup require a pinned reviewed configuration before the formal increment. No silent numeric defaults or implementation verification are supplied by policy acceptance.

## Exact project-user acceptance record (2026-11-18)

Owner: project user. Explicit choices relayed by root coordinator; these accept policies only, not task execution.

| Policy | Exact accepted choice | Affected specs/tasks and retained gates |
|---|---|---|
| Execution | CLOB with GTC limits, partial fills and synthetic opening quotes; no guarantee of exact next-bar-open price or next-bar fill | execution-model §5.3/§11; m01-t03, m02, m06-t02 |
| Persistence/commit/reply | One outstanding persist token; dependent vote/append sends only after durable completion; current-term majority commitment; ordered apply; client success after matching apply completion; persistence error halts dependent sends/success | raft-design §7–9; m00-t03, m03–m06; Rust API/fixtures remain task outputs |
| Owner scheduling | Single FIFO owner; ordinary inputs queue while persistence pending; older eligible effects precede callback-generated batches; separate delivered/applied cursors; one apply in flight with matching completion | architecture §10; raft-design §7–9; m00-t03/m04/m06 |
| WAL | Recover only EOF-short trailing record under append-only crash model, successful sync survives and synchronized bytes are not later mutated; complete invalid CRC/framing fails closed; valid unsynced survival does not imply commitment | raft-design §10; m05/m06; F03/F13/F16; exact format/checksum details freeze in owning task |
| Initialization | Stage node directory; sync files and staging directory, rename and parent sync before networking; validate final state/fail closed/no implicit reset; staging-only interrupted fresh init may retry; precreated empty final requires explicit init | raft-design §10.4; m05-t01/t02, m06; crash-window tests remain future outputs |
| Encoding/idempotency | Versioned fixed-width big-endian canonical policy with deterministic configured bounds; exact numeric tags/bounds/golden vectors frozen in m00-t02 before consumers; typed sequence exhaustion without wrap; same key/different payload rejected without economic effect | execution-model §2/§4/§9; m00-t02; no arbitrary numeric cap accepted |
| RPC correlation | Request identity and log-range correlation prevent stale responses undoing newer progress | raft-design §6/§8.5; m00-t03/m03-t02 |
| Bars | Explicit per-run half-spread/size/collar and quote/clear/bar-close schedule in manifest; final no-next-bar intent NotSubmitted(NoNextBar); existing pending GTC orders remain state/digest | execution-model §5.3/§11; m01-t03/m06-t02; exact per-run values are inputs |
| Scope | Effectful storage/node/transport outside pure cores; preserve existing CLI and add cluster controls | architecture §7–8/§12; m05/m06; transport selection remains explicit downstream m06 gate |
| Evidence/liveness | F01–F16 mandatory/F17 deferred; conditional stable-majority eventual progress; no universal two-timeout or check-quorum promise; Linux reference durability evidence | experiments §5–8; m04–m07; no observed experiment pass claimed |
| Formal model | Freeze exact bounds/fairness/dedup abstraction before separately accepted formal increment; bounded-model results do not prove Rust or real storage correctness | m04-t03 increment B; exact model config remains gated |

The current project-user request authorizes the documentation-only m00-t01 correction. Its REPORT records work and pending independent review; completion is determined by the review/verifier, not by the policy choices. Product implementation is not performed by this pass. SHA-256/CRC implementation variants and production transport details are not silently accepted by the encoding policy; pin and review required technical details in the owning task before consumers.

## Consequences

G1–G5 remain claims under test. All state-changing events traverse the log; integer normalization separates raw f64 provider models from deterministic cores. Linux is the durability/performance reference; weaker development adapters are explicitly labeled. Snapshots, cancellation, membership changes and optimizer extensions remain deferred.

## References

- [Architecture decisions](../../../specs/architecture.md), §12.
- [Raft](../../../specs/raft-design.md), §7–10; Ongaro Figure 2 and dissertation Chapters 3,6,10.
- [Execution](../../../specs/execution-model.md), §2,4,5.3,9–11.
- [Experiments](../../../specs/experiments.md), §5–7, and [limitations](../../../specs/limitations.md).
- [Gjengset guide](../../../research/markdown/gjengset2016-raft-guide.md): heartbeat prefix checks, truncation, current-term commitment.
