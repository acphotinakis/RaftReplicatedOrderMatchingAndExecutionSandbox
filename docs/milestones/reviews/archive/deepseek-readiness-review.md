# Readiness review: milestone plans (independent audit)

- Coordinator: `raft-orchestrator` (DeepSeek V4.1 Flash)
- Date: 2026-11-18
- Repository revision reviewed: `7d81743` plus working tree (`M .gitignore`, `M .vscode/settings.json`, `?? opencode.jsonc`)
- Audit lanes: two independent read-only `raft-reviewer` sessions
  - Lane A: m00–m03 (12 tasks) + execution/raft spec consistency
  - Lane B: m04–m07 (12 tasks) + repository-wide DAG, ownership, envelope, validation adequacy
- Scope reviewed: all 8 milestone briefs, all 8 `TASK-MAP.md`, all 24 `TASK.md`, all 24 `PLAN.md`, the m00 ADR, the five normative specs, `docs/README.md`, and observed source/test/config state.
- Review artifacts: [coverage matrix](deepseek-coverage-matrix.md), [resolution ledger](deepseek-resolution-ledger.md), [readiness verification](../deepseek-verification-report.md).

## Overall verdict

**BLOCKED — planning is not ready for implementation.**

Both independent reviewer lanes returned `BLOCKED`. The milestone DAG is acyclic and the task packages are internally consistent at the TASK/PLAN level, but:

1. The m00 gate cannot close under its assigned role or edit envelope (A-01); the ADR already exists and requires project-owner decisions.
2. Two m00 contract tasks validate test targets they never declare, so the persist-token/effect-ordering contract can pass with zero tests (A-03).
3. G3/G4 fault-scenario ownership is triple-claimed, and simulated storage can be quoted as durability evidence (A-02, B-11).
4. No task owns per-applied-index digest emission or the common-index checker, so the G1/G2 evidence protocol in `experiments.md` §7.2 has no producer (B-01).
5. Four late tasks cannot meet their own exit criteria with declared dependencies, deliverables, and edit envelopes: `m05-t03`, `m06-t01`, `m06-t03`, `m07-t01`, `m07-t02` (B-03, B-05, B-06, B-13, B-15).
6. Wire format `D-05` is Unresolved while `m06-t01` hardcodes Protobuf + `build.rs` (B-06).
7. Required evidence artifacts (`results/`, `benches/`, per-index logs) are outside the implementer envelope (B-05).

A successful build is not plan readiness. No implementation has been started.

## Reviewer A report (m00–m03) — preserved without modification

### A. Prioritized findings

#### CRITICAL

**A-01 — m00-t01 is non-executable by its assigned role and its deliverable already exists.**
`docs/milestones/m00-contracts/tasks/m00-t01-decisions/PLAN.md:15` says the ADR is a "proposed new file; confirm absence before creation", but `docs/milestones/m00-contracts/decisions/0001-executable-baseline.md:1-43` already exists with full content. `TASK.md:24` requires "Review acceptance records with no unresolved mandatory … fields", and that file itself says `:3` Status: Proposed, `:6` "Pending project-owner decision", `:31` "record accepted policy, owner/date … before its downstream task begins". The only write path is `docs/milestones/m00-contracts/decisions/…`, which is outside the implementer envelope (`.agents/agents/raft-implementer.md:6` allows only `docs/milestones/**/tasks/**`) and `AGENT-WORKFLOW.md:7-8` assigns ADRs to raft-planner, not raft-implementer.
Impact: t01 cannot be closed by the assigned role; m00 acceptance gates m01/m02/m03 (`README.md:14-16`), and every task says "All dependencies must already be accepted." A verifier could also PASS t01 with a zero-line diff.
Correction: reclassify m00-t01 as a planner/owner decision checkpoint (or delete it from the implementer queue), name the decision owner in the ADR acceptance table, fix `PLAN.md:15` to "existing file — update, do not recreate", and add a nonzero-diff requirement.

**A-02 — G3/G4 scenario ownership is triple-claimed and can be satisfied with simulated storage.**
`docs/specs/experiments.md:280` assigns F02, F04, F05, F06, F07 to `tests/end_to_end.rs` (owned by m06-t03, `m06-cluster/TASK-MAP.md:15`). `m04-simulation/tasks/m04-t03-faults/TASK.md:28` claims "F01,F02,F05–F10,F12,F14 pass under simulated storage assumptions"; `m05-durability/tasks/m05-t03-failpoints/TASK.md:14` claims "F04". `AGENT-WORKFLOW.md:20` states "simulated storage do not support real durability claims."
Impact: F05 (quorum synchronized, crash before commit reply) is a G3 scenario; it can PASS against an in-memory disk and be quoted as durability evidence. F04/F02 may be claimed twice or by nobody.
Correction: one owner per scenario in experiments.md §9.1; restrict m04-t03 to G1/G2/G4 message-level outcomes with an explicit "non-durable" label; require m05/m06 adapters for F02/F04/F05/F06/F07.

#### HIGH

**A-03 — m00-t02 / m00-t03 run test targets that no deliverable declares.**
`m00-t02/PLAN.md:39-40` runs `--test contracts`; `m00-t03/PLAN.md:37-38` runs `--test raft_contracts`. Neither file appears in `m00-t02/TASK.md:18-23`, `m00-t03/TASK.md:18-21`, or `m00-contracts/TASK-MAP.md:14-15`. Yet `m00-t03/TASK.md:27` demands "test proves dependent sends cannot escape before completion" while `TASK.md:10` only says "Define … protocol".
Impact: both exit criteria are unverifiable; a zero-`#[test]` file exits 0 under `--list` and under `cargo test`, so acceptance is possible with no evidence. This is the R11/persist-token contract gate for G3.
Correction: add `tests/contracts.rs` and `tests/raft_contracts.rs` to deliverables, TASK-MAP outputs and PLAN "File changes"; require named cases (token withheld → send withheld, reentrant completion ordering, payload-mismatch outcome).

**A-04 — experiments.md §9.1 scenario ownership contradicts the m03 task contracts.**
`experiments.md:276` assigns F01, F09 to `tests/raft_election.rs`; `:277` assigns F01, F08, F10, F12 to `tests/raft_replication.rs`. `m03-t01/TASK.md:16-22,:28` owns `raft_election.rs` but its criteria omit F01/F09 (term inflation, stale candidate). `m03-t02/TASK.md:27` omits F08/F10/F12. F10 (5% drop, 200 ms delay, reorder) requires the seeded Transport port owned by m04-t01 (`m04-simulation/TASK-MAP.md:13`, `src/simulator/network.rs`), which m03-t02 neither depends on nor may create.
Impact: m03 can be accepted without the evidence its own test files are supposed to carry; or two fake transports get built.
Correction: extend m03-t01/t02 exit criteria with the message-level parts of F08/F09/F12, move F10 to m04-t03, and update `experiments.md:276-277`.

**A-05 — m01-t03 uses a strategy callback interface before its defining task.**
`m01-t03/TASK.md:27` requires "future open never reaches strategy decision callback"; `:5` depends only on m01-t02; `:16-21` exposes no trait/module for the callback. The strategy module belongs to m06-t02 (`m06-cluster/TASK-MAP.md:14`, `m06-t02/TASK.md:21-22`).
Impact: m01-t03 must invent the boundary interface, and m06-t02 will implement a different one; the no-lookahead proof then tests a mock that no production path uses.
Correction: declare the frozen trait (e.g. `src/market/bar_adapter.rs::StrategyCallback`) as an m01-t03 deliverable, and add a m06-t02 criterion "implement the trait frozen in m01-t03".

**A-06 — The composed deterministic `apply` has no owner between m02-t02 and m02-t03.**
`architecture.md:214-219` defines `AppState::apply(...) -> (AppState, ApplyResult)` and `digest`. `m02-t02/TASK.md:18-21` owns `state.rs` but `:27` covers only reservations/conservation/overfills. `m02-t03/TASK.md:28` requires "repeated prefix application produces identical component SHA-256 digests", which is only meaningful through the composed `apply`.
Impact: digest determinism can be "proved" on a toy pipeline that never runs the book/portfolio, or two divergent apply paths appear.
Correction: name `state.rs::apply` explicitly in m02-t02 deliverables and criteria; make m02-t03's digest test drive that entry point with book+portfolio+sessions.

**A-07 — "Golden traces" is an undefined artifact.**
`m02-t01/TASK.md:26` and `m02-execution/README.md:27` require price-time priority "match golden traces"; `TASK.md:18-20`, `PLAN.md:15-17` list no fixture path, format, or expected digest.
Impact: criterion is unfalsifiable; implementer can self-author "golden" output from the implementation under test.
Correction: add checked-in fixtures plus expected `D_book`/`D_fills` (e.g. `tests/fixtures/golden/*.json`) as declared deliverables.

**A-08 — Liveness acceptance bound conflicts across normative and planning documents.**
`experiments.md:165` makes `T_failover <= 2 × E_max` a PASS condition; `ADR:26` calls a fixed two-election-timeout bound "an empirical hypothesis, not a general Raft guarantee"; `raft-design.md:434-442` states G5 conditions with no such bound. `m00-t01/TASK.md:14` scope is architecture §12, execution §2/§5.3, raft §9–10 — experiments.md §6 is excluded, so no task reconciles it.
Impact: m07 will either fail correct runs or pass a session that violates the claim it reports.
Correction: add experiments.md §6.5 to m00-t01 scope; restate §6.5 as a recorded distribution with FAIL only on sustained no-progress, or adopt the bound explicitly in the ADR.

**A-09 — Stale normative status prose and a broken link.**
`architecture.md:4-5` and `:339-347` assert every file under `src/market/`, `tests/`, `config/`, `scripts/` is empty and the crate did not compile at `791de25`; observed code contradicts this and `BASELINE.md:8-29` already records passing `cargo check` and implemented ingestion. `experiments.md:5` similarly claims no storage implementation exists. `docs/README.md:26` says "10 failure scenarios" (matrix is F01–F17) and `:62` links `docs/milestones/_reference-m02/`, which does not exist. `BASELINE.md:3` pins `1ddd700` while HEAD is `7d81743`.
Impact: tier-1 documents contradict tier-4 plans and reality; implementers cannot tell which "reinspect before starting" statement is authoritative.
Correction: add a spec-hygiene item (to m00-t01 or a new m00 task) updating architecture §11, experiments.md header, and docs/README §1/§4; state "code state = 1ddd700, HEAD 7d81743 differs only in .vscode".

**A-10 — Fault-matrix numbering is wrong in raft-design.**
`raft-design.md:325` cites `F18`, which does not exist (`experiments.md:136-152` ends at F17); `raft-design.md:396` cites `F17` for mid-log corruption, but mid-log corruption is `F16` (`experiments.md:151`) and F17 is deferred snapshot installation (`:152`). ADR:25 acknowledges the mismatch; m00-t01's scope covers raft §9–10 but its exit criteria (`TASK.md:24`) never require the audit.
Correction: F18 → new scenario id or prose; F17 → F16 at `:396`; add a grep-based cross-reference check to the m00-t01 checklist.

#### MEDIUM

**A-11 — Empty stubs owned by no task, including purity-ambiguous ones.**
Zero-byte and unreferenced by m00–m03 outputs: `src/common/config.rs`, `src/common/error.rs`, `src/execution/metrics.rs`, `src/execution/faults.rs`, `src/raft/node.rs`, `src/raft/storage.rs`, `src/raft/transport.rs`. `architecture.md:360-362` recommends moving `faults`/`metrics` out of `src/execution`; `ADR:23` says `raft/storage.rs` stays "unused". Only `m05-t01/PLAN.md:7` names `raft/storage.rs`.
Impact: an empty `src/raft/transport.rs` invites I/O into the pure core; `common/error.rs` leaves the `Outcome`/`Rejected` types homeless while m00-t02 rewrites the same module.
Correction: assign delete-or-repurpose for each stub in m00-t02/m00-t03 (or m05-t01) and list it in TASK-MAP outputs.

**A-12 — Seeded PRNG plumbing is unowned.**
`m03/README.md:27` and `AGENTS.md` require seeded draws; `m00-t03/TASK.md:27` covers only tokens/acks; `m03-t01/TASK.md:28` requires "seed replay reproduces timeout draws" and `:22` lists `Cargo.toml` without naming a crate or the PRNG type/location. `rng_seed: u64` appears only in `architecture.md:8.1` sketch.
Correction: freeze the constructor (`rng_seed`) and PRNG module in m00-t03, and name the exact dependency in m03-t01.

**A-13 — m03-t03 requires durability-completion behavior with no storage adapter.**
`m03-t03/TASK.md:26` requires "Self counts only after persistence completion"; the WAL/hardstate adapter is m05-t01 (`m05-durability/TASK-MAP.md:13`), and m03-t03 deliverables (`:18-20`) contain no fake storage.
Impact: the only possible evidence is synthetic `PersistCompleted` injection, and nothing states that G3 is not claimed here; no failpoint covers the send-before-completion interleaving.
Correction: require an in-test deterministic persist-token harness in `tests/raft_commit.rs`, assert "no send before completion", and record "G3 not claimed".

**A-14 — m03-t02 asserts against a commit rule delivered by m03-t03.**
`m03-t02/TASK.md:27` requires "committed entries never truncate", but commit advancement is m03-t03's deliverable (`m03/TASK-MAP.md:15`).
Correction: state the fixture rule (inject `commit_index` directly) or move the assertion to t03.

**A-15 — Market reference state has no declared owner.**
`m02-t01/TASK.md:26` requires "trades update reference only", but `D_market` (`last_trade_px`, `last_trace_seq`) is state (`execution-model.md:332`), and `state.rs` belongs to m02-t02 (`m02/TASK-MAP.md:14`).
Correction: declare the field ownership and the testing task.

**A-16 — Existing-vs-new classification is copy-paste fiction in several places.**
`m00-t02/PLAN.md:19-20` labels `src/lib.rs` and `Cargo.toml` as "existing file to modify; some are empty stubs" (they are non-empty, 11 and 18 lines). `m01-t01/PLAN.md:16` applies the stub phrase to `src/market/mod.rs`, which has content. `m03-t01/PLAN.md:15` says core.rs is "created by m00-t03; … absent at reviewed baseline" — self-contradictory for the task that starts after m00-t03.
Correction: state per-file status precisely; core.rs → "created by m00-t03, present when this task starts".

**A-17 — Two canonical byte formats can emerge (trace vs log payload).**
m00-t02 owns the versioned envelope (`TASK.md:18-23`); m01-t02 asserts "identical event bytes/hash" (`TASK.md:26`) with no requirement to reuse that encoder, while `raft-design.md:97-100` requires payloads be produced once and never re-encoded.
Impact: trace digest ≠ log payload digest, surfacing as a G2 mismatch at integration and forcing a rework of two tasks.
Correction: m01-t02 must consume the m00-t02 encoder and add a cross-check test that a normalized trace line's bytes equal `Command::MarketEvent` payload bytes.

**A-18 — Exact tick conversion is not protected against f64 parsing.**
`m01-t01/TASK.md:26` says "Representable decimal prices map exactly to ticks"; `execution-model.md:254-258` forbids decoding through binary floating point. A `f64` parse followed by `round()` passes small fixtures and fails at magnitude.
Correction: add criterion "no binary-float parse in the trace builder" and fixtures at f64-hostile magnitudes/4-decimal values (`470.9605`, `9007199.2547`, `471.001212` rejection).

**A-19 — No task encodes the "nonzero test listing" rule.**
All 12 PLANs run `cargo test --test X -- --list` (e.g. `m01-t01/PLAN.md:36-37`, `m03-t02/PLAN.md:37-38`) while `milestones/README.md:46` requires nonzero listings; `--list` exits 0 on zero tests.
Correction: require an explicit count assertion (`| grep -q '^test '`) or a recorded count with acceptance gated on >0 named cases.

**A-20 — Tautological / unnamed acceptance clauses.**
`m00-t02/TASK.md:29` "same key with different payload has a defined outcome" — must name `Rejected(KeyConflict)` (`execution-model.md:120`), and the caching exclusion. `m02-t03/TASK.md:28` "sequences follow contract" names no contract (should reference the `execution-model.md:116-122` table).

**A-21 — Guarantee claims exceed what m00/m01/m03 can evidence.**
`m00/README.md:9` says m00 "establish[es] G1…G5" though it only freezes contracts; `m00/TASK-MAP.md:30` has a G1–G5 risk row with no m00 adverse scenario. `m01/TASK-MAP.md:33-34` carries G4/G3 rows irrelevant to m01's claimed G2/G4; `m03/TASK-MAP.md:32` carries the integer-ticks row, which does not apply to Raft.
Correction: "define the contract each guarantee is measured against"; prune inapplicable risk rows.

**A-22 — Two tasks are too broad to verify as one unit.**
m03-t01 (`TASK.md:18-22`) creates the RaftCore skeleton, election, timer, seeded PRNG and Cargo deps; m02-t01 (`:18-20`, exit `:26`) covers book, quote liquidity, expiry, bid-before-ask, resting remainders, reference updates and golden traces. Each has one test binary and one review gate.
Correction: split m02-t01's reference update into m02-t02, and/or separate the core state skeleton from the election logic in m03.

#### LOW

**A-23 — Baseline revision drift.** `BASELINE.md:3` and every `PLAN.md:7` pin `1ddd700`; HEAD is `7d81743`, which changes only `.vscode/settings.json`. Not fatal, but reproduced in 20 files. Correction: state both revisions and the delta.

**A-24 — Over-coupled dependencies.** `m02-t01/TASK.md:5` requires `m00, m01` although only m00-t02 types are needed; m02 work is blocked behind trace tooling. `m01-t01/TASK.md:5` and `m03-t01/TASK.md:5` use milestone-level `m00` instead of naming m00-t02 as the API-freeze gate.

### B. Per-task verdicts (Lane A)

| Task | Verdict | Reason |
|---|---|---|
| m00-t01 | **BLOCKED** | Deliverable already exists, is outside the implementer envelope, and its exit requires a project-owner decision (`ADR:3,:6,:31`; `PLAN.md:15`). |
| m00-t02 | **NEEDS REVISION** | `--test contracts` target is in no deliverable (A-03); exit criteria can pass with zero tests. |
| m00-t03 | **NEEDS REVISION** | `--test raft_contracts` target undeclared (A-03); behavior test demanded while scope says "define"; PRNG/constructor unowned (A-12). |
| m01-t01 | **NEEDS REVISION** | Exactness criterion does not exclude f64 parsing or name adverse decimals (A-18). |
| m01-t02 | **READY** | Deliverables, deps and test target agree; only caveat is encoder reuse (A-17), which is a cross-task correction. |
| m01-t03 | **NEEDS REVISION** | Strategy callback interface has no defining task or deliverable (A-05). |
| m02-t01 | **NEEDS REVISION** | "Golden traces" fixture undefined (A-07); market-reference ownership unassigned (A-15); task too broad (A-22). |
| m02-t02 | **NEEDS REVISION** | Composed `apply` entry point not declared despite being the natural owner (A-06). |
| m02-t03 | **NEEDS REVISION** | Digest criterion unreachable without the composed apply (A-06); "sequences follow contract" tautological (A-20); SHA-256 dependency unspecified. |
| m03-t01 | **NEEDS REVISION** | F01/F09 evidence attributed by experiments.md §9.1 absent from criteria (A-04); seed plumbing unowned (A-12); too broad (A-22). |
| m03-t02 | **NEEDS REVISION** | F08/F10/F12 absent; F10 requires the m04 transport port (A-04); commit-dependent assertion ordered before t03 (A-14). |
| m03-t03 | **NEEDS REVISION** | Persistence-completion criterion has no adapter or stated synthetic harness and no "G3 not claimed" note (A-13). |

### C. Per-milestone verdict (Lane A)

| Milestone | Verdict | Single most important blocker |
|---|---|---|
| m00 | **BLOCKED** | m00-t01 cannot be closed by its assigned role: the ADR already exists, lives outside `docs/milestones/**/tasks/**`, and needs owner acceptance. |
| m01 | **NEEDS REVISION** | m01-t03's strategy boundary is used before the task that defines it (m06-t02), with no trait deliverable. |
| m02 | **NEEDS REVISION** | No task owns the composed deterministic `apply`, so m02-t03's G2 digest evidence has no valid entry point. |
| m03 | **NEEDS REVISION** | Scenario evidence that experiments.md §9.1 assigns to m03's test files (F01, F08, F09, F10, F12) is not in any m03 acceptance criterion. |

### D. Overall verdict (Lane A)

**BLOCKED.**

The task packages are structurally consistent (TASK/PLAN/TASK-MAP agree on file sets for 10 of 12 tasks, dependencies are acyclic and correctly ordered) but the m00 gate cannot close under the assigned role, and two evidence chains are not forced: the effect-ordering/persist-token contract (m00-t03) has no test deliverable, and G3 scenario evidence can be produced under simulated storage. Resolve A-01 first; A-02 through A-08 must be corrected before any downstream milestone is accepted as implemented.

### E. Checks not performed (Lane A)

- `cargo fmt --check`, `cargo check`, `cargo clippy --all-targets`, and any `cargo test` (read-only audit; avoided writing `target/`). Baseline command results were taken from `BASELINE.md:23-29` only, not re-verified.
- `tests/market_download.rs` and other loopback/socket tests (no loopback permission run attempted).
- Any live Alpaca request or cluster process.
- TLC/Java/formal model: `scripts/tla/` does not exist, so no model check was possible.
- Equivalence of `.agents/agents/*.toml` sandbox settings with the `.md` permission envelopes (only `raft-implementer.md` was read).
- Working-tree diff beyond `git status` (`M .gitignore`, `M .vscode/settings.json`, `?? opencode.jsonc`) and its effect on baseline facts — commit `7d81743` changes only `.vscode`.

## Reviewer B report (m04–m07 + cross-cutting) — preserved without modification

### Observed-fact corrections to the brief (verified)

- `results/` **does exist**, but contains only `results/.DS_Store`; no experiment artifacts.
- The five Raft/execution test files contain exactly one newline (`0x0a`), not 0 bytes.
- `config/{cluster,strategy,market}.toml` exist at 0 bytes; `scripts/*.sh` exist at 0 bytes.
- `benches/`, `proto/`, `build.rs` do not exist. No `.github/workflows` CI exists.

### A. Prioritized findings

#### CRITICAL

**B-01 — No owner for the per-applied-index digest log or the common-index checker; G1/G2 evidence is structurally unobtainable.**
`docs/specs/experiments.md:190-195` requires every node to emit an append-only `Record(i)=<i,term,D_log,D_state>` and a checker to compare at `I_common`; `docs/specs/architecture.md:248-251` (Inspection API) exposes only `digests@last_applied`. No task in the 24-task DAG owns (a) per-index digest record emission, (b) a digest-log sink, or (c) a checker/harness (`architecture.md:178` names a "Checker / harness" component that no TASK-MAP output maps). m06-t03 (`TASK.md:27`) and m07-t01 (`TASK.md:26`) both require "common applied indexes" / "same applied index" evidence that nothing can produce. A single post-quiescence `Status()` poll yields one trivially-equal index, not `∀i∈[1,N]` as `experiments.md:160-161` requires.
Correction: add one task (or extend m06-t01 scope) for a per-index digest log record format + sink, and a checker that consumes two/three logs and fails on any `i` mismatch; make m06-t03 and m07-t01 depend on that output explicitly.

**B-02 — m07-t02's B2/B3 baselines require runtime capabilities no task owns; the benchmark deliverables can pass without ever measuring a baseline.**
`experiments.md:122-123` defines B2 (single-node durable WAL) and B3 (3-node, storage bypasses `fsync`). No task delivers a single-node mode, a storage-mode switch, or an fsync-bypass WAL variant: m05-t01 (`TASK.md:18-23`) has no mode parameter, m06-t01 (`TASK.md:18-26`) configures only `config/cluster.toml`, and m07-t02 delivers only `benches/*`, a script, `Cargo.toml`, `tests/benchmark_contract.rs`, and a README (`TASK.md:18-23`). Its entire validation block is `cargo test --test benchmark_contract` (`PLAN.md:34-40`) — benchmarks are never compiled-and-run as measurement, so `benches/matcher.rs`/`benches/cluster.rs` and `scripts/run_benchmarks.sh` are unvalidated deliverables.
Correction: assign storage-mode/single-node adapters to m05-t01 (+ a m06-t01 config field), require `cargo bench --bench matcher -- --save-baseline ...` and `scripts/run_benchmarks.sh` in m07-t02's commands, and add an acceptance gate that raw histograms exist for each of B1–B4.

**B-03 — m05-t03 claims multi-node crash scenarios and "failure halts dependent responses" with single-node deps and no driver/failpoint owner.**
`m05-t03 TASK.md:14` claims `F04` (crash before replication), `F11` (follower catch-up), `F15` (full-cluster cold restart), and `TASK.md:26` requires "failure halts dependent responses". Its deps are `m05-t02` only (`TASK.md:5`), and its deliverables are `src/storage/failpoints.rs`, `tests/storage_crashes.rs`, `scripts/test_storage_crashes.sh` (`TASK.md:18-20`). There is no cluster driver (m04-t02 `src/simulator/cluster.rs`), no node lifecycle, and no reply-path failpoint. F04/F11/F15 cannot be produced by a WAL unit test.
Correction: narrow m05-t03 to storage-level failpoints (append/sync/truncate/rename, torn tail, mid-log refusal) and move F02/F04/F05/F06/F07/F11/F15 to m06-t03 with an explicit node-level failpoint deliverable (crash after apply, before reply) and a cluster driver dependency.

#### HIGH

**B-04 — Inspection API contract cannot support the campaign's comparison protocol.**
`architecture.md:250-251` returns `digests@last_applied` only; no history, no term, no `D_log`, and it is explicitly non-linearizable (`:252-253`). `experiments.md:191` requires the four-tuple per index and `:192-195` offline comparison. m06-t02's "inspect CLI" (`TASK.md:10`) inherits the weaker contract.
Correction: revise `architecture.md` §8.5 to expose a paginated digest history (or a file-based digest log) with `(i, term, D_log, D_state)` and state clearly that evidence reads are post-quiescence only.

**B-05 — Out-of-envelope deliverables throughout m06/m07.**
`AGENT-WORKFLOW.md:8` limits the implementer to `src/tests/scripts/config/Cargo.toml` + active task report. Violations: `results/README.md` (`m06-t03 TASK.md:21`), `results/correctness/README.md` (`m07-t01 TASK.md:20`), `results/performance/README.md` (`m07-t02 TASK.md:23`), `results/manifest.json` and `docs/report.md`/`docs/demo.md` (`m07-t03 TASK.md:18-22`), `benches/*` (`m07-t02 TASK.md:18-19`), `proto/raft.proto` + `build.rs` (`m06-t01 TASK.md:22-23`).
Correction: `docs/report.md`, `docs/demo.md` → planner-owned documentation task; `results/**` → verifier evidence (`AGENT-WORKFLOW.md:10`); `benches/**`, `proto/**`, `build.rs` require an explicit, user-approved envelope extension or relocation into `src/` (e.g. `src/transport/wire.rs`, `#[bench]`-free harness) — do not silently widen the envelope.

**B-06 — m06-t01 commits to a wire format while D-05 is Unresolved.**
`architecture.md:379` lists D-05 (wire format/transport) as **Unresolved**; `m06-t01 TASK.md:22-23` delivers `proto/raft.proto` + `build.rs`, i.e. a protobuf/prost commitment. ADR `0001:31` requires the mandatory decision to be recorded before dependent tasks begin, and `AGENT-WORKFLOW.md:17` forbids treating proposed packages as pre-approved.
Correction: make m06-t01 conditional on an accepted D-05 ADR row; until then scope it to "length-prefixed frames carrying opaque canonical bytes" (`architecture.md:379` recommendation) with no codegen.

**B-07 — Existing-vs-new classification errors.**
- `m06-t01 PLAN.md:22`: `config/cluster.toml` "proposed new file; confirm absence before creation" — file exists at 0 bytes and `architecture.md:157` already calls it "Currently empty."
- `m06-t02 PLAN.md:21`: same error for `config/strategy.toml` (exists, 0 bytes).
- `m06-t02 PLAN.md:17`: `src/client/mod.rs` "proposed new file" — it is created by `m04-t02 TASK.md:19` and depends on m04 transitively via m06-t01.
Correction: reclassify as "existing, must modify; do not overwrite"; state current contents.

**B-08 — Duplicate file ownership and an unowned lockstep replay driver.**
`src/client/mod.rs` is owned by m04-t02 (`TASK.md:19`) and again created by m06-t02 (`TASK.md:20`). `m06-t02 TASK.md:31` requires "seeded lockstep replay submits Genesis and normalized events", but its deliverables (`TASK.md:18-25`) contain no replay-driver module; `src/market/replay.rs` is owned by m01-t03 (`TASK.md:19`), which depends only on m01 and cannot submit to a cluster. `execution-model.md:414-424` specifies a driver with two client IDs, ordering and apply-stage awaits — no deliverable owns it.
Correction: assign the driver loop to a single task (recommended: new `src/replay/driver.rs` under m06-t02, depending on m04-t02's client and m01-t03's trace adapter); keep m01-t03 read-only over bars/traces.

**B-09 — m05 does not depend on, or cite, the m00-t03 persistence/effect protocol it must implement against.**
`m05-t01 TASK.md:5` deps = m03; `m05-t03 TASK.md:5` deps = m05-t02. Neither TASK/PLAN references `PersistToken`/`PersistCompleted` or `raft-design.md:303-318`, yet `m05-t01 TASK.md:29` requires "hard state/truncation/append flush order". ADR `0001:19` fixes "one outstanding token, dependent sends withheld".
Correction: add `m00-t03` to m05-t01's dependencies, cite `raft-design.md` §9.2 steps 1a–1d, and state the exact expected order (hardstate sync → truncate sync → append sync → `PersistCompleted` → sends).

**B-10 — Fault-ID cross-reference corruption (undefined F18, wrong F17).**
`raft-design.md:325` cites `F18` — no such scenario exists (`experiments.md:134-152` ends at F17). `raft-design.md:396` cites `F17` for mid-log corruption, but F17 is the deferred snapshot scenario (`experiments.md:152`); mid-log corruption is **F16** (`experiments.md:151`). ADR `0001:25` explicitly flags this alignment as required.
Correction: `:325` → `F03`/`F16` as intended (failed sync is not currently a named scenario — add one or cite F03); `:396` → `F16`.

**B-11 — `experiments.md` §9.1 scenario ownership contradicts m05/m06 packages.**
`experiments.md:278` assigns F03,F11,F13,F15,F16 to `tests/raft_recovery.rs`; m05-t03 puts them in `tests/storage_crashes.rs` (`TASK.md:19`) and m06-t03 covers F11/F15 via `tests/end_to_end.rs`. `experiments.md:280` assigns F02,F04,F05,F06,F07 to `end_to_end.rs`; m06-t03's exit (`TASK.md:27`) omits F02 and F04 entirely, and F02 is only simulated in m04-t03. F02/F04 therefore have no process-level owner.
Correction: rewrite §9.1 as a scenario→task→test-target matrix for the 8-milestone DAG, and add F04 to m06-t03's exit criteria.

**B-12 — Fixed `T_failover ≤ 2·E_max` acceptance bound contradicts the liveness model.**
`experiments.md:165` makes a hard two-election-timeout bound a pass/fail criterion. `raft-design.md:432-442` only guarantees progress under "broadcast time well below `E_min`", randomized timeouts "wide enough that split votes stop recurring", and no pre-vote is present (`:446-447`). ADR `0001:26` states: "A fixed two-election-timeout bound is an empirical hypothesis, not a general Raft guarantee."
Correction: replace with "record observed failover distribution; PASS requires eventual commit, bound reported as measured, not asserted" — or accept the ADR row and mark §6.5 non-normative.

**B-13 — Real-process failover is specified as a normal `cargo test` with no flake/port/lifecycle protocol.**
`m06-t03 TASK.md:18` puts the demo in `tests/end_to_end.rs`; `PLAN.md:37-38` validates only that target. No serialization (`--test-threads=1`), no pinned process/port allocation (`architecture.md:155` fixes 7001–7003), no child-process cleanup guard, no per-scenario timeout, no `#[ignore]`/manual-run split, and no artifact path for evidence — while m06-t01's `runtime_transport` and m07-t01's `fault_campaign` also contend for the same ports. Parallel test binaries will collide.
Correction: make `scripts/run_failover.sh` the authoritative driver (ephemeral ports from config, PID files, `trap` cleanup, bounded retries) and have `end_to_end` invoke it once under `#[ignore]` or a serialized single-test harness; add the script to validation commands.

**B-14 — macOS durability gap is unowned; crash evidence on this host cannot support G3.**
`raft-design.md:333-340` and `limitations.md:119-125` require `F_FULLFSYNC` on macOS and label weaker runs non-durable; `architecture.md:389` D-15 is still Proposed. `m05-t01 TASK.md:18-23` has no platform sync module or requirement; `m05-t03 TASK.md:26` says only "documented storage assumptions". Repo CI is absent (`.github/` contains only agent/skill files), and the baseline host is darwin.
Correction: add `src/storage/sync.rs` (or explicit requirement inside `hard_state.rs`) selecting `fdatasync`/`fsync`+dir-sync vs `fcntl(F_FULLFSYNC)`; require every durability run to record host OS + primitive; state that macOS runs are non-durable evidence or add a Linux CI job.

**B-15 — Scripts/benchmarks/results/manifest deliverables are never executed by any listed command.**
Never run: `scripts/test_storage_crashes.sh` (`m05-t03 TASK.md:20` vs `PLAN.md:31-38`), `scripts/run_cluster.sh`, `scripts/run_failover.sh`, `results/README.md` (`m06-t03 TASK.md:19-21` vs `PLAN.md:37-38`), `scripts/run_fault_campaign.sh`, `results/correctness/README.md` (`m07-t01 TASK.md:18-20` vs `PLAN.md:36-37`), `benches/*`, `scripts/run_benchmarks.sh`, `results/performance/README.md` (`m07-t02 TASK.md:18-23`), `docs/report.md`, `docs/demo.md`, `scripts/verify_artifacts.sh`, `results/manifest.json` (`m07-t03 TASK.md:18-22`).
Correction: each script must appear in its task's exact command block, and docs/results must be produced by a declared command, or be reclassified as verifier/planner outputs.

**B-16 — m04's simulator acceptance omits the invariant observer and cross-node digest equality that G1/G2 depend on.**
`raft-design.md:415-427` says R1/R3/R4/R5 are checked by a "Simulator global observer … pairwise log comparison after every event"; m04-t01's exit (`TASK.md:28`) requires only seeded replay identity and a memory-crash model, and m04-t02's exit (`TASK.md:27`) requires only "only committed entries apply". No acceptance criterion requires per-index `D_state` equality across simulated nodes. m04-t03's "declared invariants" (`TASK.md:28`) is circular — no invariant list is named.
Correction: require in m04-t01: global observer checking R1/R2/R6/R8/R9/R10 after every event, pairwise log comparison (R3), leader-completeness ledger (R4), and `D_state(i)` equality across nodes; in m04-t03 name `R1–R11`, `A1–A8` explicitly.

#### MEDIUM

**B-17 — `cargo test --test X -- --list` remains a zero-test loophole in all 12 tasks.**
Every PLAN uses the same block, e.g. `m06-t03 PLAN.md:37-38`; `tests/end_to_end.rs` is one newline, so `--list` prints `0 tests` and exits 0. Prose says "nonzero listed cases" (e.g. `m04-simulation/TASK-MAP.md:24`) but no command enforces a count.
Correction: add `test "$(cargo test --test X -- --list | grep -c ': test$')" -ge 3`.

**B-18 — Pre-existing empty files and one config file are owned by no task.**
Unowned, 0-byte, verified: `src/common/error.rs`, `src/common/config.rs`, `src/execution/faults.rs`, `src/execution/metrics.rs`, `src/raft/node.rs`, `src/raft/transport.rs`, `src/raft/storage.rs`, plus `config/market.toml`. Legacy duplicate scripts with no owner: `scripts/start_cluster.sh`, `scripts/stop_cluster.sh`, `scripts/fetch_spy.sh`, `scripts/run_experiment.sh` — while m06-t03/m07-t01 invent `run_cluster.sh`/`run_failover.sh`/`run_fault_campaign.sh`. Also no task owns config *parsing* for `config/cluster.toml`/`config/strategy.toml` (`src/common/config.rs` is orphaned) though both are deliverables.
Correction: each file gets one of: owning task, explicit deletion, or explicit "reserved, do not export" note in the active task; prefer reusing `start_cluster.sh`/`stop_cluster.sh`/`run_experiment.sh` names instead of inventing parallel ones.

**B-19 — m05-t02 leaves the final-record ambiguity and interrupted fresh initialization unresolved.**
`m05-t02 TASK.md:25` accepts "approved prefix or refusal", but `raft-design.md:390-396` mandates unconditional truncation of any invalid tail with no valid successor; ADR `0001:21` says a final CRC failure "cannot by itself prove the bytes were unsynchronized. Do not promise safe truncation of every invalid final record." ADR `0001:22` (restart initialization: durable empty WAL/hardstate creation and partial-creation recovery) is not reflected in m05-t02's exit at all.
Correction: cite ADR rows 21–22; add fixtures for zero-length WAL, WAL-without-hardstate, hardstate-without-WAL, and "valid prefix + invalid final record" and state the chosen policy explicitly.

**B-20 — Dependency-manifest and spurious-deliverable inconsistencies in m04.**
`m04-t01 TASK.md:18-22` omits `Cargo.toml` although the task requires a seeded PRNG (`TASK.md:28`) and `m03-t01 TASK.md:25` already reserves `Cargo.toml` for the same reason; an implementer cannot add a PRNG dependency inside its declared envelope. `m04-t03 TASK.md:22` lists `Cargo.toml` but nothing in its scope needs a crate dependency (TLC is external).
Correction: add `Cargo.toml` to m04-t01 (or mandate a hand-rolled SplitMix64/xoshiro with no dependency) and drop `Cargo.toml` from m04-t03.

**B-21 — Two independent drivers of the same cores; divergent effect ordering is likely.**
`m04-t02 TASK.md:18` builds `src/simulator/cluster.rs`; `m06-t01 TASK.md:18` builds `src/node/mod.rs`. `architecture.md:309-328` requires production and simulation to execute the same cores and ordering. Nothing owns a shared pure ordering/step abstraction, so persist→send→apply→reply ordering (`raft-design.md:303-318`) will be implemented twice.
Correction: extract the ordering decision into a pure module owned once (e.g. `src/raft/driver.rs` in m03-t03/m04-t02) and require m06-t01 to reuse it and to replay an m04 history.

**B-22 — Tasks too broad to implement and verify coherently.**
`m06-t01` (TASK.md:18-26): owner loop + framed bounded transport + peer identity + wire schema + build script + config + tests. `m06-t02` (TASK.md:18-25): CLI rewrite (node/replay/inspect/simulate), client library, replay driver, SMA strategy, config, tests. `m07-t01` (TASK.md:18-20): the entire F01–F16 campaign as one `cargo test`. `m07-t02`: four baselines including two unimplemented modes.
Correction: split m06-t01 into (wire/framing) + (owner loop); m06-t02 into (client+replay driver) + (CLI/SMA); m07-t01 into per-scenario groups behind one driver script.

**B-23 — Provenance schema is insufficient for the reproducibility claims m07 makes.**
`experiments.md:221-247` records git commit/dirty, config, seed and OS/CPU/rustc, but not host architecture, actual sync primitive used per run, per-scenario seeds for the whole campaign, config-file hashes, or the exact git revision of the results themselves; m07-t03 `TASK.md:28` requires "every G1–G5 claim links to a recorded campaign".
Correction: extend the schema and make `tests/artifact_manifest.rs` validate required keys (arch, sync primitive, seed, config hash, revision per artifact).

**B-24 — "Explicit model" / "documented storage assumptions" have no author.**
`m04-simulation/README.md:27` requires memory crash to lose unsynced writes "only by explicit model"; `m05-durability/README.md:29` requires evidence "under documented storage assumptions". No deliverable updates `limitations.md` (planner-owned) or names a model document, and the simulator's written-vs-synchronized semantics (`architecture.md:230`) are the only description.
Correction: add a planner deliverable for a `docs/specs/` storage-model subsection (modeled crash windows, torn-write policy) or cite `architecture.md` §8.3 + ADR rows 21–22 explicitly from both READMEs.

**B-25 — m04-t03 acceptance depends on an unpinned external toolchain.**
`PLAN.md:40-43` requires TLC/Java output but the repo has no version pin, no vendored jar, no CI job, and no allowed evidence path (results/ is out of envelope for m04-t03). "Missing TLC/Java … without skipping" makes a PASS/FAIL decision environment-dependent.
Correction: pin TLC + JDK versions in `scripts/check_model.sh`, document the required host, and give the retained output a declared evidence location.

**B-26 — m06-t02's "existing ingestion commands continue to work" is unverified.**
`TASK.md:31` requires it; `PLAN.md:36-42` runs only `replay_cli`. A regression in `src/args.rs`/`src/cli.rs` (both rewritten by this task) would not be detected.
Correction: add `cargo test --lib market::` and a CLI smoke test (`cargo run -- list`) to the command block.

#### LOW

**B-27 — `architecture.md` §11 is stale status prose.** `architecture.md:341-343` says `src/market/`, `tests/`, `config/`, `scripts/` are "empty" — false for `src/market/` and `tests/market_download.rs`; `:350` says no `results/`/`data/` exist — both exist. Correction: refresh to observed baseline facts (and keep it from aging by pointing at `BASELINE.md`).

**B-28 — `docs/README.md` stale/missing references.** `:26` says "10 failure scenarios" (matrix is F01–F16 + deferred F17); `:62` links `milestones/_reference-m02/`, which does not exist; `:58-60` advertise `design/` directories and `REPORT.md` that no milestone contains.

**B-29 — Evidence wording contradicts fail-stop policy.** `experiments.md:151` expects a "Process panic log" for F16, while `raft-design.md:428-430` requires halting with a recorded safety finding and no recoverable error. Correction: require an explicit nonzero-exit diagnostic, not a panic.

**B-30 — Name collision between `src/raft/rpc.rs` and `src/transport/rpc.rs`.** `m00-t03 TASK.md:18` and `m06-t01 TASK.md:20` create same-named modules in different layers; imports become ambiguous to reviewers. Correction: rename the transport one to `frame.rs`/`wire.rs`.

**B-31 — m03-t03's `tests/raft_commit.rs` is unmapped.** `experiments.md:276-280` never lists it, so commit-rule/no-op/ordered-apply evidence has no scenario row. Correction: map it (F01/F05/F15) in §9.1.

**B-32 — m00 tasks have broken validation targets (cross-cutting).** `m00-t02 PLAN.md:39-40` runs `cargo test --test contracts` with no `tests/contracts.rs` deliverable; `m00-t03 PLAN.md:37-38` runs `cargo test --test raft_contracts` with no such deliverable (`TASK.md:18-21`). Both commands fail as written. Correction: declare `tests/contracts.rs` and `tests/raft_contracts.rs` as deliverables (and note the existing empty-test loophole in B-17).

### B. Per-task verdicts (Lane B)

| Task | Verdict | Reason |
|---|---|---|
| m04-t01 scheduler | NEEDS REVISION | No invariant observer/pairwise log check, no explicit crash model doc, no `Cargo.toml` for seeded PRNG (B-16, B-20, B-24). |
| m04-t02 integration | NEEDS REVISION | Exit omits cross-node `D_state(i)` equality; creates `src/client/mod.rs` later re-created by m06-t02; driver duplication risk (B-08, B-16, B-21). |
| m04-t03 faults | NEEDS REVISION | "Declared invariants" undefined; TLC unpinned/no evidence path; spurious `Cargo.toml`; F17 gap from t01 (B-16, B-20, B-25). |
| m05-t01 wal | NEEDS REVISION | No m00-t03/PersistToken dependency or §9.2 order citation; no platform sync primitive; "observable" not assertive (B-09, B-14). |
| m05-t02 recovery | NEEDS REVISION | Final-record policy conflicts with `raft-design.md:390-396`; no interrupted fresh-init recovery (ADR 21–22) (B-19). |
| m05-t03 failpoints | **BLOCKED** | Claims F04/F11/F15 and "halts dependent responses" with single-node deps and no driver/node failpoint; script unrun (B-03, B-15). |
| m06-t01 runtime | **BLOCKED** | D-05 Unresolved yet hardcodes proto+build.rs; proto/build.rs out of envelope; config misclassified; no reply-correlation/digest-log/failpoint deliverables (B-05, B-06, B-07, B-08). |
| m06-t02 replay-client | NEEDS REVISION | Duplicate `src/client/mod.rs` ownership, `config/strategy.toml` misclassified, no replay-driver deliverable, inspect cannot satisfy §7.2 (B-04, B-07, B-08, B-22). |
| m06-t03 failover | **BLOCKED** | No node-level failpoint (kill after apply/before reply); results/ out of envelope; fixed ports + parallel tests; scripts unvalidated; F04/F02 uncovered (B-03, B-05, B-11, B-13, B-15). |
| m07-t01 campaign | **BLOCKED** | Exit unsatisfiable: no per-index digest log/checker; F02/F04 unowned; results/ out of envelope; whole campaign as one cargo test (B-01, B-05, B-11, B-15, B-22). |
| m07-t02 benchmarks | **BLOCKED** | B2/B3 require unowned storage-mode adapters; no command runs benches; benches/results out of envelope; Linux pinning controls unachievable as scoped (B-02, B-05, B-12, B-14, B-15). |
| m07-t03 report | NEEDS REVISION | `docs/report.md`/`docs/demo.md` out of implementer envelope; manifest provenance gaps; `verify_artifacts.sh` never run (B-05, B-15, B-23). |

No TASK.md vs PLAN.md deliverable *content* mismatch was found in these 12 packages; all disagreements are milestone-README/TASK-MAP vs task-level scope, classification, or envelope (B-07, B-11, B-16).

### C. Milestone verdicts (Lane B)

| Milestone | Verdict | Reason |
|---|---|---|
| m04-simulation | NEEDS REVISION | Three tasks implementable in isolation, but exits omit the observer/digest-equality evidence G1/G2 requires, and TLA acceptance is environment-dependent. |
| m05-durability | BLOCKED | m05-t03 cannot meet its own exit criteria; missing m00-t03 effect-protocol link and platform durability primitive. |
| m06-cluster | BLOCKED | t01 blocked on Unresolved D-05 with out-of-envelope codegen; t03 has no failpoint owner and no valid real-process validation; inspection/digest contract insufficient. |
| m07-evaluation | BLOCKED | Dependent on an unobtainable common-index evidence path; B2/B3 modes unowned; benchmark and report deliverables outside the implementer envelope. |

### D. Cross-cutting findings (checklist item 9)

1. **Global DAG (24 tasks).** Milestone edges are acyclic and correctly ordered (`milestones/README.md:22-30`); m04 and m05 are genuinely parallel after m00/m02/m03. Two ordering defects survive: (a) m05-t03 requires m04-t02's cluster driver but `m05-durability/README.md:4` lists only m03 (B-03); (b) m04-t03's TLA output has no retention path. m06-t01/m06-t03/m07-t01/m07-t02/m07-t03 are additionally gated on non-task prerequisites (D-05, inspection API, storage modes).
2. **Duplicate file ownership.** `src/client/mod.rs` — m04-t02 (`TASK.md:19`) / m06-t02 (`TASK.md:20`). `src/raft/core.rs` — m00-t03 / m03-t01 / m03-t03 (sequential, classification is correct in m03 PLANs). `src/execution/mod.rs` — m00-t02 / m02-t01 / m02-t03. `src/lib.rs` — nine tasks. `src/raft/rpc.rs` — m00-t03 / m03-t02. `src/strategy/*` — only m06-t02, but m01-t03's exit (`TASK.md:28`) depends on a callback that m06-t02 defines later. `src/market/replay.rs` — only m01-t03, yet the lockstep driver it implies is claimed by m06-t02. No task owns a shared production/simulation driver abstraction (B-21).
3. **Pre-existing empty files owned by no task.** `src/raft/node.rs`, `src/raft/transport.rs`, `src/raft/storage.rs`, `src/execution/faults.rs`, `src/execution/metrics.rs`, `src/common/error.rs`, `src/common/config.rs`, `config/market.toml`, and legacy `scripts/{start_cluster,stop_cluster,fetch_spy,run_experiment}.sh` (B-18). ADR `0001:23` permits `src/raft/storage.rs` to stay unused, but nothing says so in a task record; the rest are silent drift.
4. **Fault-matrix numbering.** `experiments.md:134-152` = F01–F16 + deferred F17. `raft-design.md:325` cites nonexistent **F18**; `raft-design.md:396` cites **F17** for mid-log corruption that is **F16** (B-10). ADR `0001:25` already mandates the alignment; the mapping was never applied.
5. **experiments.md §9.1 vs m04/m05/m06 ownership.** §9.1 maps scenarios to the five legacy empty test files; the DAG splits the same scenarios across `tests/simulation_faults.rs`, `tests/cluster_simulation.rs`, `tests/wal_format.rs`, `tests/raft_recovery.rs`, `tests/storage_crashes.rs`, `tests/end_to_end.rs`. F02/F04/F11/F13/F15 are each claimed by two or more tasks or by none (B-11); F13 (torn tail) is simultaneously an m05-t02 recovery fixture, an m05-t03 crash fixture, and an m04 simulator "storage assumption" exclusion.
6. **§6.5 fixed bound vs ADR liveness row.** `experiments.md:165` hard-fails at `2·E_max`; ADR `0001:26` and `raft-design.md:432-442` treat failover time as an empirical hypothesis under probabilistic assumptions (no pre-vote, no check-quorum, term inflation). A single unlucky split vote fails a correct system (B-12).
7. **docs/README.md and missing reference dir.** `:26` "10 failure scenarios" stale; `:62` points at nonexistent `milestones/_reference-m02/`; `:58-60` describe `design/` and `REPORT.md` conventions that no milestone follows (B-28).
8. **architecture.md §11 stale.** `:341-343` and `:350` still describe an empty skeleton and no `results/`/`data/`, contradicted by `src/market/**`, `tests/market_download.rs`, `data/`, `results/` (B-27). Conversely `:157` correctly describes `config/cluster.toml` as empty, which proves the m06-t01 misclassification.
9. **Evidence-envelope collision.** The campaign's required artifacts (`results/`, `benches/`, per-index digest logs) are exactly the artifacts the implementer envelope forbids. As written, m07 cannot be accepted under `AGENT-WORKFLOW.md:8-10` regardless of implementation quality (B-01, B-02, B-05, B-15).
10. **Orphaned verification obligations.** No task owns the architecture §7 "Checker / harness" (`architecture.md:178`), the §8.3 `Clock` adapter (`:232`), or the reply-correlation tag required by ADR `0001:20`; m06-t03's "retries once" and m07-t01's dedup comparison depend on the last of these.

### E. Overall verdict (Lane B)

**BLOCKED.**

The milestone DAG is acyclic and the task packages are internally consistent at the TASK/PLAN level, but four tasks (m05-t03, m06-t01, m06-t03, m07-t01, m07-t02) cannot reach their stated exit criteria with their declared dependencies, deliverables, and envelope; the correctness campaign has no owner for per-index digest evidence; and D-05 is Unresolved while m06-t01 hardcodes a wire schema. None of this is research-infeasible — it is planner rework plus one explicit envelope decision and one accepted transport ADR.

### F. Checks not performed (Lane B)

- No `cargo fmt/check/clippy/test` execution: every Raft/execution/strategy/common source and all five protocol test targets are empty, so no behavioral or lint result is obtainable; running builds would also write `target/`.
- Whether listed commands pass in this environment: TLC/Java availability, loopback socket permissions, and Linux-only tools (`taskset`, `perf`, `F_FULLFSYNC` vs `fdatasync`) could not be verified; no CI definition exists to check.
- Real durability/failover behavior, file-crash semantics, and port contention cannot be observed without implementation.
- Whether implementers will add the missing dependencies (CRC32C, SHA-256, PRNG, Criterion/HdrHistogram) — `Cargo.toml` currently contains none.
- `.agents`/`.github`/`.opencode` role-file parity and actual sandbox enforcement were not exercised (only `AGENT-WORKFLOW.md` claims were compared to task deliverables).
- Git history of the planning documents beyond `git log` (no diff review of `81a045a`), and whether removal of `docs/milestones/_reference-m02/` was intentional.
- `tests/market_download.rs` was inspected only for existence/size, not executed (requires loopback).

## Coordinator verification of disputed facts

The coordinator independently re-checked the following before accepting the audit into the durable record:

| Fact | Observed | Consequence |
|---|---|---|
| Task inventory | 8 milestones × 3 tasks; every task dir has `TASK.md` and `PLAN.md`; zero `REPORT.md`; zero `evidence/` | 24 tasks confirmed; nothing is implemented or verified |
| `src/raft`, `src/execution`, `src/strategy`, `src/common` | all files 0 bytes | No core behavior exists |
| Five protocol test files | 1 byte each (a newline) | `--list` prints zero tests and exits 0 |
| `config/cluster.toml`, `config/strategy.toml`, `config/market.toml` | exist, 0 bytes | m06-t01/m06-t02 "new file" classification is wrong |
| `results/` | exists: `.DS_Store`, `logs/`, `metrics/`, `validation/`; no artifacts | Reviewer B's correction is right; "no results/" is false |
| `scripts/*.sh` | four 0-byte legacy scripts | Unclaimed; m06/m07 invent parallel names |
| `data/` | exists | `architecture.md` §11 claim "no data/" is false |
| Local docs links | 1 broken: `docs/README.md:62` → `docs/milestones/_reference-m02/` | Concrete hygiene defect |
| `git diff 1ddd700..HEAD` | includes all milestone docs plus `.repomix/*`, `AGENTS.md`, `Makefile`, `.vscode`, `.gitignore`; `7d81743` itself changes only `.vscode/settings.json` | `BASELINE.md`'s pinned revision is stale but its code observations still hold |
| `cargo` gates | Not run in this audit; `BASELINE.md` records prior passes with nine documentation warnings | Not evidence of plan readiness |

## Decision-dependent findings (not resolved by the planner)

These cannot be closed by document edits alone and remain `Proposed` until the project owner accepts a policy:

1. **Execution semantics (A-02/A-07, ADR rows 1–2):** CLOB + synthetic quotes versus archived exact next-bar-open.
2. **Effect ordering and completion (A-03/A-13, ADR rows 4–5):** one outstanding persist token versus multiple; reentrant completion; reply correlation.
3. **WAL corruption and restart (B-19, ADR rows 6–7):** final-record policy, synchronized-corruption refusal, interrupted fresh initialization.
4. **Transport and envelope (B-05/B-06/B-08, D-05):** hand-rolled frames versus Protobuf codegen; ownership of `benches/`, `results/`, `docs/report.md`.
5. **Campaign and liveness (A-08/B-11/B-12, ADR rows 10–11):** F01–F16 ownership, F17 deferral, failover bound as measured distribution.
6. **Formal model (B-25, ADR row 12):** model bounds, invariant set, TLC/JDK pinning.

The resolution ledger records each finding's status and whether it awaits one of these decisions.

## What this review does not establish

- It does not prove Raft safety, determinism, or crash durability.
- It does not validate any implementation, because none exists.
- It does not certify that the current crate builds or that tests pass; no cargo gate was executed in this audit.
- It does not accept any Proposed decision on the owner's behalf.
