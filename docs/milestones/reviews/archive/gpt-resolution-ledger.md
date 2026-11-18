# Finding-to-resolution ledger

The exact explicit user policy scopes are preserved independently of the ADR in [gpt-policy-acceptances.md](gpt-policy-acceptances.md). Policy approval does not grant task execution approval.

Date: 2026-11-18. Author: raft-planner. Review boundary is the actual documentation working-tree diff; unrelated .gitignore, .vscode/settings.json, opencode.jsonc and concurrently appearing deepseek review artifacts are preserved. No source/test/config/manifest implementation edits were made. All correction assessments below await independent focused re-review; none is a reviewer verdict.

| Finding | Correction and affected files | Current status / remaining decision | Focused re-review |
|---|---|---|---|
| R01 | m00 ADR has exact dated project-user acceptances for CLOB, strict persistence policy and conservative EOF-short WAL policy; remaining recommendations are explicitly Proposed; m00 exit distinguishes policy acceptance from downstream schema/model pins | PARTIAL: remaining owner choices and next-task acceptance pending | Pending |
| R02 | raft-design §10.4 now uses accepted crash-only EOF-short policy and refuses complete invalid final records; ADR gives explicit staged initialization transaction and ambiguous-final validation rules; m05 recovery remains gated | PARTIAL: fresh-init protocol owner acceptance pending | Pending |
| R03 | architecture §10 removes duplicate apply; ADR defines prior-Ready draining, callback queue, separate delivered/acknowledged position and matching callbacks; m00-t03 PLAN requires reentrant/multi-entry/delayed completion fixtures | PARTIAL: exact scheduler owner acceptance pending | Pending |
| R04 | m06 TASK/PLAN/map relocate schema to src/transport and build script to scripts with Cargo build path; m07 benchmark sources use scripts/bench with explicit Cargo paths; task artifacts live in active evidence directories; m07-t03 planner-only docs/report/demo handoff explicit | Corrected proposal; no role permission changes or implementation authorization | Pending |
| R05 | m00-t02/t03 TASK/PLAN/maps explicitly own tests/contracts.rs and tests/raft_contracts.rs; PLAN fixtures test golden malformed/bounds and callback/persistence gating, not only nonzero listings | Corrected proposal | Pending |
| R06 | m02-t02, m04-t02, m05-t02/t03 own module-root exports in TASK/PLAN/maps; m00-t02 explicitly supplies SHA-256 dependency; m01-t02 owns any needed manifest features; roadmap interface supplier/consumer table records public ownership and prerequisites | Corrected proposal; interfaces remain unimplemented | Pending |
| R07 | experiments F08/F14 require no minority commit/apply success while permitting timeout/uncommitted proposals; acceptance §6 states conditional eventual progress and empirical latency distribution | Corrected proposed expectations; no check-quorum added | Pending |
| R08 | experiments F02 logical effect not log-copy count; F03 valid unsynced survival; F13 accepted EOF-short-only policy; F15 N then new Noop N+1; raft-design removes stale F18/F17 identifiers; typed corruption refusal | Corrected policy/attribution | Pending |
| R09 | m00-t01 ADR classified existing, m06 configs existing, src/client/mod.rs prerequisite-created by m04-t02; BASELINE distinguishes historical HEAD from reinspection | Corrected factual classifications | Pending |
| R10 | m05-t03 and all m07 PLANs invoke actual subprocess/campaign/benchmark/artifact scripts with explicit output contracts and nonempty/failure-propagation requirements | Corrected proposed validation; unavailable Linux runs remain BLOCKED | Pending |
| R11 | m04-t03 TASK/PLAN/map retains one task ID for common invariant revision but separates simulator A and formal B into independently accepted/reviewed/verified increments; B requires explicit abstraction/bounds/fairness/tool provenance | Corrected decomposition proposal; no increment authorized | Pending |
| R12 | m00-t01 TASK/PLAN/map owns five affected specs and acceptance synchronization; adds existing substantive storage test after ordered cargo gates; architecture current ingestion/Cargo/CLI facts supersede historical scaffold prose | Corrected task scope/facts; task still Proposed and unaccepted | Pending |

The reviewed inventory remains 8 milestones / 24 tasks; no task has been marked implemented, accepted or verified. Document checks establish plan consistency only, never Raft safety or physical crash durability. Detailed command outcomes and independent conclusions belong in gpt-verification-report.md and appended focused review respectively.

## Focused-review residual corrections

The reviewer requested three further corrections; these edits await the next focused conclusion rather than being labeled reviewer PASS:

- R01/R12: architecture §12 now links the dated partial m00 acceptances; D-02 and D-11 identify accepted CLOB/GTC/partial-fill scope without accepting bar parameters or promising exact next-open fills.
- R06: supplier table names actual book.rs and sessions.rs outputs; m02-t03 TASK/PLAN/map explicitly own prerequisite-created state.rs for atomic dedup/digest apply wiring; m03-t02 TASK/PLAN/map explicitly own prerequisite-created core.rs for replication dispatch/progress. Task-map output columns were synchronized from declared TASK deliverables, repairing missing path separators.
- R04/R10: experiments §8 defines active task evidence as canonical output; optional results exports require an already-authorized coordinator/owner and do not expand authoring envelopes.

No deepseek review artifact was modified. The snapshot is ready for focused re-review and artifact verification; unresolved owner policy choices remain unresolved unless separately recorded.

## Subsequent explicit policy acceptance (2026-11-18)

The project user accepted FIFO callback/effect scheduling, staged initialization, canonical encoding/configured bound/idempotency/correlation policy, per-run bar parameters/final NoNextBar policy, scope/evidence/liveness/reference-platform policy, and downstream schema/model freeze gates. The ADR records exact accepted scope/date/owner; affected architecture, Raft and execution specs were synchronized. Earlier PARTIAL/pending-choice rows describe the earlier snapshot and are superseded by this record. Exact successor tag/limit/golden/model configurations remain gated task outputs. No task acceptance, execution, report completion or implementation verification follows from policy acceptance. Focused re-review of this final correction snapshot is pending.

## Concurrent ADR drift correction

Concurrent current bytes had reintroduced "No owner decision" / all-Proposed acceptance claims after root relayed explicit choices. Those contradictory status fields were surgically replaced while preserving compatible substantive policy sections and the numbered decision table. Exact author/cause of concurrent writes is unverified. ADR SHA-256 immediately before correction: `1148061ffef06d8fd5a6e7c3fd2bd45a37a09822f8f026f9fd5485eafa76787a`; immediately after: `033132bcdc29d8f908e7e5aa0aed5afbf880f442e4b5d0deb1be00989fb70eb0`. Re-review/certification must use the latter bytes or a freshly verified successor; repeated drift blocks snapshot certification. Task acceptance is still pending.

## Final one-time ADR status restoration

Root authorized one targeted restoration after the ADR again contained all-Proposed/no-owner status. Compatible policy details and numbered alternatives were preserved; contradictory acceptance labels and unaccepted arbitrary numeric caps were corrected. No consumer specifications or task REPORT files were edited. Before SHA-256 `f23d6109f5eb9475268e1c56d23a4b6631a6fb3e7164a7d3939088c9c2f92cbd`; after `ab5a6499294b6b8c516e577851de5e30af35348ac2a1f8f138259fbb0c320ec3`. Further drift must be reported as BLOCKED rather than repaired in a loop.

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

Task m00-t01 remains Proposed and is not accepted or executed. No task REPORT or product implementation follows from these choices. SHA-256/CRC implementation variants and production transport details are not silently accepted by the encoding policy; pin and review required technical details in the owning task before consumers.

## Final independent closure

Reviewer terminal result: READY to propose documentation-only m00-t01. Verifier terminal result: PASS with explicit downstream gates. Accepted ADR ab5a6499294b6b8c516e577851de5e30af35348ac2a1f8f138259fbb0c320ec3 remained unchanged across independent repeated reads; the four corrected authority documents matched their recorded hashes. Earlier failed snapshots and pending table cells above remain historical, superseded only by the final observed results below.

| Finding | Final independent resolution | Remaining consequence/gate |
|---|---|---|
| R01 | Accepted policies and consumer statuses consistent | Specific task acceptance still required; no product correctness claim |
| R02 | Conservative EOF-short policy and staged init accepted consistently | Future format/recovery/crash fixtures mandatory |
| R03 | FIFO persistence/callback/apply protocol accepted consistently | m00-t03 implementation and substantive adverse tests pending |
| R04 | Ownership lanes and scoped output paths corrected | No role permission expansion |
| R05 | Both missing foundational test targets owned | Future nonzero substantive cases required |
| R06 | Supplier table and module/manifest/state/core wiring owned | Interfaces unimplemented; exact predecessor exports must pass before consumers |
| R07 | Conditional liveness and empirical distributions consistent | No universal two-timeout or check-quorum guarantee |
| R08 | Logical dedup, unsynced survival, refusal policy and scenario IDs consistent | Real crash evidence remains future work |
| R09 | Existing/prerequisite-created file classifications corrected | Preserve existing contents when future task executes |
| R10 | Operational commands and nonempty output assertions planned | Campaign, process, benchmark and artifact runs not yet executed |
| R11 | Simulator/formal increments independently gated | Formal abstraction/bounds/fairness/dedup requires explicit increment acceptance |
| R12 | Documentation scope/baseline checks and accepted-policy synchronization corrected | m00-t01 acceptance must clarify it records successor freezes rather than requiring successor implementation |

The exact next-task proposal is documentation-only m00-t01: reconcile accepted ADR plus five specifications, record enforceable m00-t02 exact schema/tag/limit/golden gates and formal-increment gates, retain D-05 transport as an explicit downstream decision, then produce REPORT/evidence and independent review/verification. No transport format, hash/checksum variant or numeric default is silently accepted. No task has been executed by the audit.
