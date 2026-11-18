# Consolidated current-scope disposition

Date: 2026-11-18. Scope: actual revised documentation, not execution of product tasks. Author: raft-planner; independent re-review pending.

Original `gpt-*` and `deepseek-*` reviews are preserved as historical evidence. This ledger supersedes their current-status interpretation only after independent re-review; it does not rewrite their observations. DeepSeek's linked `deepseek-verification-report.md` does not exist: no independent DeepSeek verification is claimed. The GPT final PASS was limited to proposing m00-t01, not blanket implementation acceptance.

Status `Addressed in scope` means concrete correction or explicit justified disposition exists; it does not mean code is implemented or behavior verified. `Retained gate` denotes future technical task output or D-05 before m06, not an unanswered repeat of accepted execution/persistence policy.

| Finding | Current disposition | Evidence / owning task | Resolution and retained gate |
|---|---|---|---|
| A-01 | Addressed in scope; re-review pending | [t01](../m00-contracts/tasks/m00-t01-decisions/TASK.md) | Planner-only existing ADR update; current user authorizes documentation task; exit records successor gates rather than waiting for them. |
| A-02 | Addressed in scope; re-review pending | [exp](../../specs/experiments.md) | Single certification owner per F01–F16; Core/Sim evidence labeled non-durable; m06 owns real-process G3/G4. |
| A-03 | Addressed in scope; re-review pending | [effects](../m00-contracts/tasks/m00-t03-effects/TASK.md) | Both m00 test targets declared in TASK/PLAN/maps; adverse callback/token fixtures required. |
| A-04 | Addressed in scope; re-review pending | [repl](../m03-raft-core/tasks/m03-t02-replication/TASK.md) | F08/F12 message fixtures explicit; F09 in election; F10 certifies through m04-t02. |
| A-05 | Addressed in scope; re-review pending | [bar](../m01-trace/tasks/m01-t03-bar-adapter/TASK.md) | StrategyCallback frozen in bar adapter and implemented unchanged by m06-t02. |
| A-06 | Addressed in scope; re-review pending | [app](../m02-execution/tasks/m02-t02-accounting/TASK.md) | AppState::apply is the composed book/account/reference path; sessions/digests extend it. |
| A-07 | Addressed in scope; re-review pending | [book](../m02-execution/tasks/m02-t01-book/TASK.md) | Hand-calculated checked-in matching fixtures declared; expected logical values independent of implementation. |
| A-08 | Addressed in scope; re-review pending | [exp](../../specs/experiments.md) | Conditional stable-majority progress; report empirical failover distribution, no universal two-timeout PASS threshold. |
| A-09 | Addressed in scope; re-review pending | [base](../BASELINE.md) | Current-code baseline linked; spec status, counts and obsolete reference corrected in prior staged changes. |
| A-10 | Addressed in scope; re-review pending | [exp](../../specs/experiments.md) | F01–F16 certification map and F17 snapshot deferral; no undefined F18 requirement. |
| A-11 | Addressed in scope; re-review pending | [road](../README.md) | Reserved unexported stubs and active config/error owners now explicit; no implicit effect adapters in pure modules. |
| A-12 | Addressed in scope; re-review pending | [effects](../m00-contracts/tasks/m00-t03-effects/TASK.md) | Seed constructor and common/rng.rs owned once; reviewed std-only generator reused by election and simulator. |
| A-13 | Addressed in scope; re-review pending | [commit](../m03-raft-core/tasks/m03-t03-commit-apply/TASK.md) | Deterministic persist/apply completion harness; no physical G3 claim. |
| A-14 | Addressed in scope; re-review pending | [repl](../m03-raft-core/tasks/m03-t02-replication/TASK.md) | Injected valid committed-prefix fixture before t03 owns advancement. |
| A-15 | Addressed in scope; re-review pending | [app](../m02-execution/tasks/m02-t02-accounting/TASK.md) | Market-reference fields and trade-only updates belong to composed AppState::apply. |
| A-16 | Addressed in scope; re-review pending | [domain](../m00-contracts/tasks/m00-t02-domain/TASK.md) | File lists classify existing and prerequisite outputs; remaining generic baseline phrase does not grant stub status. |
| A-17 | Addressed in scope; re-review pending | [trace](../m01-trace/tasks/m01-t02-manifest/TASK.md) | Trace uses canonical Command::MarketEvent payload encoder with byte-equality fixture. |
| A-18 | Addressed in scope; re-review pending | [norm](../m01-trace/tasks/m01-t01-normalize/TASK.md) | No f64 normalization; exact raw decimal source and adversarial magnitudes/precision required. |
| A-19 | Addressed in scope; re-review pending | [domain](../m00-contracts/tasks/m00-t02-domain/TASK.md) | Listed-case count gates plus named adverse fixtures; zero tests cannot accept task. |
| A-20 | Addressed in scope; re-review pending | [session](../m02-execution/tasks/m02-t03-sessions-digests/TASK.md) | KeyConflict has no effect/cache insertion; sequence-table cases named. |
| A-21 | Addressed in scope; re-review pending | [base](../BASELINE.md) | Contracts define future guarantees, not evidence of implemented consensus or physical durability. |
| A-22 | Addressed in scope; re-review pending | [book](../m02-execution/tasks/m02-t01-book/TASK.md) | Book/reference responsibilities separated; book and election work sequenced into reviewed increments. |
| A-23 | Addressed in scope; re-review pending | [base](../BASELINE.md) | Historical revision baseline retained and reinspection delta explicit; not falsely relabeled current behavior. |
| A-24 | Deliberate conservative dependency; not a cycle | [road](../README.md) | Conservative milestone-level dependencies retained deliberately: fewer parallel edits to shared roots; no execution cycle. Optimize task granularity later only if useful. |
| B-01 | Addressed in scope; re-review pending | [runtime](../m06-cluster/tasks/m06-t01-runtime/TASK.md) | Shared DigestRecord supplied m00-t02; simulator observer m04-t01, production history m06-t01, offline checker m07-t01. |
| B-02 | Addressed in scope; re-review pending | [bench](../m07-evaluation/tasks/m07-t02-benchmarks/TASK.md) | B2 harness owns WAL+apply assembly; B3 memory storage m05-t01 plus runtime selection m06-t01; actual benchmark script evidence required. |
| B-03 | Addressed in scope; re-review pending | [crash](../m05-durability/tasks/m05-t03-failpoints/TASK.md) | Storage-only crash scope; replicated/economic F04/F11/F15 remain m06-t03. |
| B-04 | Addressed in scope; re-review pending | [runtime](../m06-cluster/tasks/m06-t01-runtime/TASK.md) | Inspection retains per-index records, fails on gaps/overflow; final Status alone cannot certify. |
| B-05 | Addressed in scope; re-review pending | [runtime](../m06-cluster/tasks/m06-t01-runtime/TASK.md) | No proto/build.rs before D-05; task-local evidence and planner report lanes retain role envelopes. |
| B-06 | Retained D-05 gate before m06 | [runtime](../m06-cluster/tasks/m06-t01-runtime/TASK.md) | D-05 explicitly deferred before m06; framed-wire baseline is a proposal, not silent acceptance. |
| B-07 | Addressed in scope; re-review pending | [replay](../m06-cluster/tasks/m06-t02-replay-client/TASK.md) | Existing configs modified; client supplied by m04, module-root ownership retained. |
| B-08 | Addressed in scope; re-review pending | [replay](../m06-cluster/tasks/m06-t02-replay-client/TASK.md) | Production replay loop owns src/replay/driver.rs; m01 market/replay is pure schedule only. |
| B-09 | Addressed in scope; re-review pending | [wal](../m05-durability/tasks/m05-t01-wal/TASK.md) | m03 transitively depends on m00 effects; explicit PersistToken/sync order citation added without redundant graph edge. |
| B-10 | Addressed in scope; re-review pending | [exp](../../specs/experiments.md) | Correct fault labels and typed corruption refusal already staged. |
| B-11 | Addressed in scope; re-review pending | [exp](../../specs/experiments.md) | Exactly one certification owner per scenario; supporting observations cannot close certification. |
| B-12 | Addressed in scope; re-review pending | [exp](../../specs/experiments.md) | Eventual progress under stated assumptions; observed distribution replaces universal deterministic bound. |
| B-13 | Addressed in scope; re-review pending | [process](../m06-cluster/tasks/m06-t03-process-failover/TASK.md) | Unique runtime roots/ports, PID ownership, cleanup traps and bounded waits; named failpoints instead of sleep timing. |
| B-14 | Addressed in scope; re-review pending | [wal](../m05-durability/tasks/m05-t01-wal/TASK.md) | Platform sync module owned; Linux reference evidence, weaker runs labeled non-durable. |
| B-15 | Addressed in scope; re-review pending | [report](../m07-evaluation/tasks/m07-t03-report/TASK.md) | Scripts invoked by owning PLAN; Cargo bench and artifact verifier commands retained; evidence captured under active task. |
| B-16 | Addressed in scope; re-review pending | [obs](../m04-simulation/tasks/m04-t01-scheduler/TASK.md) | Global observer/leader-completeness ledger/pairwise logs/shared-index hashes plus deliberately failing fixtures required. |
| B-17 | Addressed in scope; re-review pending | [domain](../m00-contracts/tasks/m00-t02-domain/TASK.md) | Explicit listed-case gates and adverse behavior assertions replace bare --list. |
| B-18 | Addressed in scope; re-review pending | [road](../README.md) | Orphan source/config/script dispositions assigned or explicitly reserved/unexported. |
| B-19 | Addressed in scope; re-review pending | [recover](../m05-durability/tasks/m05-t02-recovery/TASK.md) | EOF-short-only truncation, complete corrupt refusal, staged-init and missing-component fixtures explicit. |
| B-20 | Addressed in scope; re-review pending | [effects](../m00-contracts/tasks/m00-t03-effects/TASK.md) | Single std-only seeded generator supplied m00-t03; simulator may modify Cargo only for explicit needs; TLC alone needs no Cargo edit. |
| B-21 | Addressed in scope; re-review pending | [effects](../m00-contracts/tasks/m00-t03-effects/TASK.md) | Pure raft/effects.rs coordinator reused by m04 and m06, with replayed history parity test. |
| B-22 | Addressed in scope; re-review pending | [runtime](../m06-cluster/tasks/m06-t01-runtime/TASK.md) | Wire/runtime/sink increments and replay/CLI increments independently reviewed; campaign groups and benchmark baselines named. 24 IDs retained. |
| B-23 | Addressed in scope; re-review pending | [report](../m07-evaluation/tasks/m07-t03-report/TASK.md) | Active experiments schema includes host_arch, sync primitive, config hashes, seed/revision and artifact hashes; report manifest validates them. |
| B-24 | Addressed in scope; re-review pending | [obs](../m04-simulation/tasks/m04-t01-scheduler/TASK.md) | Model references architecture ports + accepted ADR crash assumptions; physical durability remains separately evidenced. |
| B-25 | Addressed in scope; re-review pending | [formal](../m04-simulation/tasks/m04-t03-faults/TASK.md) | Increment B pins reviewed TLC/JDK provenance/configuration before execution and stores formal evidence; missing tooling blocks B, not scoping. |
| B-26 | Addressed in scope; re-review pending | [replay](../m06-cluster/tasks/m06-t02-replay-client/TASK.md) | Explicit market unit/integration and list smoke commands supplement replay CLI regressions. |
| B-27 | Addressed in scope; re-review pending | [base](../BASELINE.md) | Implemented market storage/plotting and empty core facts reconciled in staged architecture baseline. |
| B-28 | Addressed in scope; re-review pending | [road](../README.md) | Corrected docs index reference/count; future reports clearly future outputs. |
| B-29 | Addressed in scope; re-review pending | [exp](../../specs/experiments.md) | Corruption refusal is typed nonzero diagnostic, not required panic. |
| B-30 | Addressed in scope; re-review pending | [runtime](../m06-cluster/tasks/m06-t01-runtime/TASK.md) | Transport wire.rs distinct from pure raft/rpc.rs. |
| B-31 | Addressed in scope; re-review pending | [commit](../m03-raft-core/tasks/m03-t03-commit-apply/TASK.md) | raft_commit mapped as supporting current-term/Noop/ordered-apply evidence in experiments §9.1. |
| B-32 | Addressed in scope; re-review pending | [effects](../m00-contracts/tasks/m00-t03-effects/TASK.md) | contracts.rs/raft_contracts.rs explicitly owned; malformed/gating tests and nonzero acceptance required. |

## GPT finding crosswalk

| Finding | Disposition | Evidence / owner | Resolution |
|---|---|---|---|
| R01 | Addressed in scope; re-review pending | [t01](../m00-contracts/tasks/m00-t01-decisions/TASK.md) | Accepted-policy record synchronized; documentation authorization separate from product task acceptance. |
| R02 | Addressed in scope; re-review pending | [recover](../m05-durability/tasks/m05-t02-recovery/TASK.md) | Conservative final-record/staged initialization policy and fixtures explicit. |
| R03 | Addressed in scope; re-review pending | [effects](../m00-contracts/tasks/m00-t03-effects/TASK.md) | FIFO callback scheduling, cursor/completion rules and shared pure coordinator owned. |
| R04 | Addressed in scope; re-review pending | [runtime](../m06-cluster/tasks/m06-t01-runtime/TASK.md) | Transport/codegen gate and role-scoped report/evidence authoring retained. |
| R05 | Addressed in scope; re-review pending | [domain](../m00-contracts/tasks/m00-t02-domain/TASK.md) | Contract test targets and named adverse cases declared. |
| R06 | Addressed in scope; re-review pending | [road](../README.md) | Module roots, codec/dependencies, composed apply and evidence supplier/consumer ownership synchronized. |
| R07 | Addressed in scope; re-review pending | [exp](../../specs/experiments.md) | Minority safety plus conditional liveness; no check-quorum promise. |
| R08 | Addressed in scope; re-review pending | [recover](../m05-durability/tasks/m05-t02-recovery/TASK.md) | Surviving unsynced records do not imply commitment; exact scenario ownership and corruption policy. |
| R09 | Addressed in scope; re-review pending | [base](../BASELINE.md) | Existing/prerequisite-created path classifications retained; no current placeholder counted implemented. |
| R10 | Addressed in scope; re-review pending | [bench](../m07-evaluation/tasks/m07-t02-benchmarks/TASK.md) | Operational scripts/benchmarks/manifest commands required; physical evidence remains future. |
| R11 | Addressed in scope; re-review pending | [formal](../m04-simulation/tasks/m04-t03-faults/TASK.md) | Independent simulator/model acceptance increments retained with technical model freeze gate. |
| R12 | Addressed in scope; re-review pending | [t01](../m00-contracts/tasks/m00-t01-decisions/TASK.md) | m00t01 scope reconciles five specs; circular gate removed; current documentation request authorizes corrections. |

## Remaining work is implementation, not missing scoping

m00-t02 implements/reviews exact schema/tag/bounds/golden fixtures and dependency pins; m00-t03 implements the accepted pure completion contract and seeded generator. m04 formal increment freezes technical model configuration before TLC. D-05 must be selected before m06-t01. These later exit gates do not prevent m00-t01 documentation closure or starting the next eligible implementation task after its prerequisites pass. No code, model run, durability or benchmark result is credited by this ledger.

## Final independent disposition

The parent received independent raft-reviewer READY and recorded verification PASS.
Authoring-time pending labels above are historical. Documentation-only m00-t01
is complete; the next product task is m00-t02. All product milestones retain their
implementation and test gates. See [verification](scope-correction-verification.md).
