# Independent readiness review

Date: 2026-11-18. Reviewer: `raft-reviewer` (`readiness_audit`). Initial audit response below preserved verbatim; original line citations refer to the inspected pre-correction files. Focused re-review is recorded separately after corrections. Coverage tables returned in the same response are preserved in [gpt-coverage-matrix.md](gpt-coverage-matrix.md).

Independent readiness audit completed read-only. **Verdict: NEEDS REVISION; implementation is BLOCKED pending mandatory m00 decisions and explicit next-task acceptance.**

Boundary: all eight milestone briefs, eight task maps, 24 TASK/PLAN pairs, roadmap, baseline, workflow, m00 ADR; compared against current source, integration-test placeholders, Cargo manifest, active system specifications, and agent edit envelopes. No files were modified. Review concerns the current working tree at `7d81743eb6a10d9ceee6e9e34c58431d59133b1b`, including unrelated changes in `.gitignore`, `.vscode/settings.json`, and untracked `opencode.jsonc`; it does not infer scope from `HEAD~1`.

### Findings

**R01 — HIGH — Mandatory policies remain proposals, so no implementation task is ready.**

Evidence: `docs/milestones/m00-contracts/decisions/0001-executable-baseline.md:3–6`, its decision table at `:16–29`; `docs/milestones/m00-contracts/tasks/m00-t01-decisions/TASK.md:24`.

Impact: execution semantics, persistence visibility/completion ordering, reply correlation, WAL tail classification, initialization recovery, transport, liveness expectations, and formal-model bounds are not accepted contracts. A successful cargo gate cannot resolve those choices.

Correction: present concrete alternatives to the owner, retain Proposed status until explicit choices arrive, record accepted policy/owner/date/affected specifications and tasks. Keep downstream tasks blocked rather than inventing acceptance.

**R02 — HIGH — Recovery requirements conflict with corruption safety and the initialization crash window.**

Evidence: `docs/specs/raft-design.md:383–396`; `docs/milestones/m05-durability/tasks/m05-t02-recovery/TASK.md:27`; ADR WAL corruption and restart initialization rows.

Impact: the normative scanner calls any invalid final record without a later valid record a safely truncatable tail. That cannot distinguish unsynchronized torn bytes from damage to a synchronized final record. Refusing startup whenever exactly one durable file exists also leaves interrupted fresh initialization undefined.

Correction: add explicit Proposed alternatives and a decision gate to the affected plans/spec sections. Define synchronized-data integrity assumptions, final-record ambiguity handling, durable initialization transaction, partial-creation restart behavior, and mandatory fixtures. Do not silently choose truncation or broaden the failure model.

**R03 — HIGH — Persistence and application interface promises do not yet resolve their own scheduling hazards.**

Evidence: `docs/specs/raft-design.md:128–148`, `:264–267`, `:309–317`; `docs/specs/architecture.md:315–321`; `docs/milestones/m00-contracts/tasks/m00-t03-effects/TASK.md:27`.

Impact: `PersistCompleted` can generate another Ready before the original Ready finishes; application callbacks can emit further Ready values; `last_applied` alone cannot distinguish delivered-but-not-acknowledged entries. Architecture pseudocode calls `driver.execute(ready)` and then separately applies `ready.apply`, while the driver contract already includes application. Implementers could reorder dependent effects, apply twice, or lose callback-generated work.

Correction: define one explicit owner queue and effect-draining protocol, one outstanding persistence token policy, callback Ready handling, delivery versus acknowledged-application progress, duplicate/stale callback behavior, and client outcome ownership. Add concrete reentrant-completion and multi-entry application fixtures to m00-t03; preserve policies as Proposed pending owner choice.

**R04 — HIGH — Assigned outputs exceed the implementer’s permitted edit scope.**

Evidence: `.agents/agents/raft-implementer.md:5–11` and its edit-envelope prose; `docs/milestones/m06-cluster/tasks/m06-t01-runtime/TASK.md:22–23` assigns `proto/raft.proto` and root `build.rs`; `docs/milestones/m06-cluster/tasks/m06-t03-process-failover/TASK.md:21` assigns `results/README.md`; `docs/milestones/m07-evaluation/tasks/m07-t02-benchmarks/TASK.md:18–23` assigns `benches/**` and `results/**`; `docs/milestones/m07-evaluation/tasks/m07-t03-report/TASK.md:18–22` mixes planner-only report documents, generated results, scripts, and tests.

Impact: following the packages literally violates the authoring role’s boundary; shell permission does not authorize these edits. The final report task cannot be executed solely by either planner or implementer under current roles.

Correction: record a file-by-file authoring lane. Route docs to planner, results packaging/evidence to an authorized coordinator lane, and generation to owned scripts. Put implementation artifacts inside permitted paths where reasonable or explicitly block the selected layout pending a scoped role change. Do not modify agent permissions implicitly. Split a mixed task if necessary.

**R05 — HIGH — Foundational test targets are required but absent from task ownership.**

Evidence: m00-t02 PLAN file list `:15–20` versus validation `:39–40`; m00-t03 PLAN file list `:15–18` versus validation `:37–38`; corresponding TASK deliverables omit `tests/contracts.rs` and `tests/raft_contracts.rs`.

Impact: executors cannot satisfy the prescribed integration-test commands while staying within the package’s declared file scope.

Correction: add each test target consistently to TASK, PLAN, and task-map outputs, classified as new. State concrete required fixtures for canonical encoding, malformed data, bounds, persistence gating, and callback ordering. Nonzero listing remains mandatory.

**R06 — HIGH — Module wiring and prerequisite interface suppliers are incompletely owned.**

Evidence: `docs/milestones/m02-execution/tasks/m02-t02-accounting/TASK.md:18–21` creates portfolio/state modules without owning `src/execution/mod.rs`; `docs/milestones/m05-durability/tasks/m05-t02-recovery/TASK.md:18–19` creates recovery without `src/storage/mod.rs`; `docs/milestones/m04-simulation/tasks/m04-t02-integration/TASK.md:18–21` creates cluster without `src/simulator/mod.rs`; current `src/lib.rs:3–6` exports none of these systems. `m01-t02` requires SHA-256 trace publication but its file list has no manifest change and no predecessor explicitly supplies the hashing dependency.

Impact: tasks may require unplanned predecessor edits, test-only module inclusion, or undeclared dependency changes to compile public functionality. The roadmap names concepts but does not consistently specify who supplies each consumed interface.

Correction: add required module declarations and dependency ownership to the relevant packages/maps. Provide a compact supplier/consumer table for domain encoding, normalization, trace verification, AppState/apply/digests, Raft inputs/effects/log metadata, storage load/persist, simulation client, and production transport. A prerequisite must actually expose what a consumer uses; avoid delegating successor implementation into m00.

**R07 — HIGH — Fault expectations demand behavior excluded by the proposed Raft design.**

Evidence: `docs/specs/experiments.md:145` F08 expects old leader to reject writes; `:151` F14 expects `Retryable(Unavailable)`; `docs/specs/raft-design.md:470` defers check-quorum. `docs/specs/experiments.md:165` requires failover within `2 × Emax`, while ADR Liveness row treats that as empirical rather than a general guarantee.

Impact: a safe minority leader can accept uncommitted proposals without learning a higher term; it cannot necessarily detect partition promptly. Randomized elections do not give a universal two-timeout completion guarantee. Downstream fault/campaign packages inherit contradictory exits.

Correction: require no commitment/application acknowledgment in minority, eventual step-down upon higher-term evidence, bounded resource handling, and eventual progress under declared stable-majority scheduling assumptions. Record latency distributions separately; mark any fixed bound a workload hypothesis. Keep any new check-quorum feature an explicit scope decision.

**R08 — HIGH — Fault artifacts conflict with allowed retries and unsynchronized-write semantics.**

Evidence: `docs/specs/experiments.md:139` F02 demands “single entry logged across all cluster nodes”; `:140` F03 assumes recovered unsynchronized tail is truncated; `:150` F13 treats invalid EOF CRC as sufficient truncation evidence; `:152` F15 says restored applied index is N while its evidence checks N+1; `docs/specs/raft-design.md:325` refers to nonexistent F18 and `:396` calls corruption F17, which is now the deferred snapshot case.

Impact: a correct effectively-once implementation may log duplicate requests; unsynchronized writes may survive completely; an EOF checksum failure does not establish its durability history. Campaign attribution and cold-restart acceptance become inconsistent.

Correction: test one logical economic effect rather than one physical log record; allow valid surviving uncommitted suffixes; distinguish deliberately injected incomplete unsynchronized tails from synchronized corruption; reconcile cold-restart Noop index and F01–F16 identifiers. Preserve explicit owner gating for actual recovery policy.

**R09 — MEDIUM — File classifications are demonstrably wrong.**

Evidence: `docs/milestones/m00-contracts/tasks/m00-t01-decisions/PLAN.md:15` calls the existing ADR new; m06-t01 PLAN `:22` calls existing `config/cluster.toml` new; m06-t02 PLAN `:21` calls existing `config/strategy.toml` new; m06-t02 PLAN `:17` calls `src/client/mod.rs` new although m04-t02 creates it in a prerequisite.

Impact: implementations may overwrite existing configuration or reconstruct prerequisite code instead of modifying accepted outputs.

Correction: distinguish current existing files, empty existing stubs, absent new files, and files supplied by named prerequisites. Preserve current contents and unrelated edits. Apply the correction consistently in maps and task packages.

**R10 — MEDIUM — Several validation command sets never execute the work named by their exit criteria.**

Evidence: m05-t03 PLAN `:34–39` runs integration tests but never its subprocess script; m07-t01 PLAN `:34–39` does not invoke the fault campaign; m07-t02 PLAN `:35–40` only runs `benchmark_contract`, never benchmarks or benchmark script; m07-t03 PLAN `:34–39` never invokes `verify_artifacts.sh`.

Impact: a nonzero integration test list can validate fixture shape while no real campaign, benchmark, subprocess crash, or complete artifact verification runs. Claimed measurements and reproducibility would lack observed evidence.

Correction: add exact operational commands and bounded reproducible parameters, or explicitly require a named test to invoke the script and assert produced outputs. Validate required case names/assertions, repetitions, provenance, and failure propagation, not only nonzero total case count. Separate Linux-required measurements from local planning checks; unavailable required runs are BLOCKED.

**R11 — MEDIUM — Independent simulator fault campaign and formal model creation are combined without an atomic boundary.**

Evidence: `docs/milestones/m04-simulation/tasks/m04-t03-faults/TASK.md:10`, `:18–22`, `:28`; its PLAN `:24` combines ten concrete simulation scenarios with an abstract TLA+ model and TLC campaign.

Impact: simulator regression coverage and a bounded formal-model abstraction are separate deliverables with different tools, prerequisites, failure interpretation, and review criteria. The single generic checklist does not pin model state bounds, dedup abstraction, fairness, or which invariant checks are exhaustive versus seeded.

Correction: split these independently verifiable tasks, updating inventory/counts/dependencies, or define separately accepted implementation increments and a documented reason to retain one task. Pin model assumptions in the Proposed ADR; require substantive simulator cases and retained TLC state counts/tool provenance independently. No forced splitting of unaffected tasks.

**R12 — MEDIUM — m00-t01 cannot reconcile authoritative specifications within its declared deliverables.**

Evidence: `docs/milestones/m00-contracts/tasks/m00-t01-decisions/TASK.md:14–18` names spec sections as scope but only delivers the ADR; PLAN `:15` owns only that ADR; `docs/specs/architecture.md:339–354` still says market/tests/config/scripts are empty and Cargo depends only on clap; architecture D-16 at `:390` still describes unrelated compiler commands.

Impact: even after decisions are recorded in the ADR, downstream tasks continue citing conflicting normative specifications. The task also omits the ordered targeted-test gate required by AGENTS, while its TASK’s generic “nonzero test listing” language is unsuitable as proof of a documentation decision.

Correction: explicitly own affected specification reconciliation in the documentation-only task, preserve historical observations as historical, and provide decision-by-decision synchronization checks. Include a substantive existing baseline test command for the mandated cargo sequence, while explaining that owner acceptance and artifact inspection are the decision task’s substantive exit.

Observed inventory is **8 milestones / 24 tasks**. Declared dependency edges have no observed cycle; milestone dependencies are conservative barriers. No local Markdown file link in `docs/milestones/` was found missing by the read-only link-path check. This does not validate fragment anchors or prove interface readiness.

Current implementation evidence supports ingestion/storage/plotting, not the proposed cluster: all files under `src/raft/`, `src/execution/`, `src/strategy/`, and `src/common/` are empty; five distributed integration targets contain one-line placeholders; the crate exports only args, market, plots, and utils. No Raft safety, crash durability, bounded-model, or benchmark result was inferred from those files.

**Final verdict: NEEDS REVISION. Implementation: BLOCKED.**

## Focused re-review history

The independent focused response is preserved in [gpt-focused-review.md](gpt-focused-review.md). It found accepted-policy propagation defects and returned NEEDS REVISION; this does not replace the initial findings above. Later corrections require a separate observed reviewer result.

Latest observed reviewer result: **READY to propose documentation-only m00-t01; product implementation BLOCKED.** Final accepted ADR hash `ab5a6499294b6b8c516e577851de5e30af35348ac2a1f8f138259fbb0c320ec3` was checked twice unchanged. All R01–R12 have corrections or explicit downstream gates. Exact task acceptance must clarify that m00-t01 records successor schema/model freezes rather than requiring successor implementation now. The full returned final result is preserved in the focused-review history.
