# Focused re-review response

The following is the independent reviewer's returned response before the final narrow status reconciliation. Original finding IDs refer to [gpt-readiness-review.md](gpt-readiness-review.md). Subsequent results must be appended separately.

Focused re-review verdict: **NEEDS REVISION**. The m00-t01 documentation task is **not yet ready for an unconditional acceptance recommendation**, because accepted policy records contradict current consumer documents. No implementation is authorized.

This review inspected the actual working-tree documentation changes and untracked `gpt` review artifacts. Original findings remain historical; this assessment does not replace them. All **8 milestones / 24 TASK/PLAN pairs** remain accounted for. The two m04-t03 increments preserve the task inventory and provide separate acceptance/review/verification boundaries.

Snapshot evidence:

| File | SHA-256 |
|---|---|
| m00 ADR | `033132bcdc29d8f908e7e5aa0aed5afbf880f442e4b5d0deb1be00989fb70eb0` |
| `docs/specs/raft-design.md` | `98803a738565a8a1d24c83c471f42f5fd3e256f43f4f5718e3d56cd33a051d86` |
| `docs/specs/experiments.md` | `5bbdfc511d56842e7bb923c63ad84678d2bf975ee05239f149511f5179fc8096` |
| `docs/milestones/README.md` | `c812629d5e89b650687691d649102cfa9322dd076a8d0859a61bb12f1ae41dbc` |

### Material residual defects

1. **HIGH — R01/R03/R12: accepted effect ordering is called unresolved in its normative consumer.**  
   ADR `:6`, `:37–39`, and its acceptance table record accepted persistence/scheduling policy. `docs/specs/raft-design.md:305` instead states these remain Proposed in the ADR and that exact callback draining/application tracking remain unresolved. `docs/milestones/README.md:57` likewise blocks the interface on acceptance of those policies.  
   **Required correction:** synchronize these references to the accepted policy; keep concrete implementation and substantive callback tests as future m00-t03 outputs. Do not present accepted policy as an unanswered owner question.

2. **HIGH — R01/R02/R08/R12: accepted recovery policy remains “pending owner acceptance” downstream.**  
   ADR `:43–51` records accepted conservative EOF-short recovery and initialization. `docs/specs/raft-design.md:392` still labels the tail policy pending acceptance. `docs/specs/experiments.md:141`, `:151`, and `:167` repeat that condition.  
   **Required correction:** reference the accepted policy and retain unimplemented recovery/crash fixtures as task gates. No change to the conservative policy is needed.

3. **MEDIUM — R01/R07/R12: liveness decision is reopened despite accepted scope.**  
   ADR acceptance records conditional stable-majority progress and empirical failover measurements. `docs/specs/experiments.md:170–185` labels `LIVE-01` undecided and requires another owner choice.  
   **Required correction:** record the accepted eventual-progress/distribution rule; keep the two-timeout expression a reported hypothesis, not a universal PASS threshold.

4. **MEDIUM — R01/R06/R12: supplier eligibility contradicts accepted execution and units policy.**  
   `docs/milestones/README.md:52` says no tick/lot unit convention is accepted today; `:60–61` block matching/application on D-02/D-11 acceptance. These conflict with the ADR’s accepted CLOB/GTC policy and scale `-4` encoding policy.  
   **Required correction:** separate accepted policy from pending detailed schema freezes and unaccepted implementation prerequisites. D-05 transport selection may remain a distinct downstream gate if no explicit transport choice was accepted; it must not be conflated with canonical economic encoding.

### Finding-by-finding disposition

| Finding | Focused assessment |
|---|---|
| R01 | **PARTIAL / NEEDS REVISION:** explicit policy acceptance recorded, but cross-document status contradicts it; task acceptance still absent |
| R02 | **PARTIAL / NEEDS REVISION:** accepted conservative policy and staged initialization are concrete; stale pending-acceptance references remain |
| R03 | **PARTIAL / NEEDS REVISION:** accepted scheduling details and adverse fixture requirements exist; normative status still says unresolved |
| R04 | **RESOLVED as planning correction:** current transport proposal uses scoped `src/transport/wire.rs`; evidence lives in task packages; benchmark paths and report authoring lanes are scoped |
| R05 | **RESOLVED:** m00 contracts/effects test targets are explicitly owned and require meaningful adverse fixtures |
| R06 | **PARTIAL:** module wiring, SHA dependency ownership, m02-t03 `state.rs`, and m03-t02 `core.rs` integration ownership are corrected; supplier acceptance-status table still conflicts |
| R07 | **PARTIAL:** minority safety expectations and conditional acceptance rule corrected; LIVE-01 still incorrectly undecided |
| R08 | **PARTIAL:** logical effects, unsynchronized survival, corruption refusal, cold-restart index, and scenario attribution corrected; recovery acceptance references remain stale |
| R09 | **RESOLVED:** existing/prerequisite-created file classifications corrected |
| R10 | **RESOLVED as planning correction:** operational script commands and substantive output requirements added; required platform runs remain future gates |
| R11 | **RESOLVED as decomposition proposal:** independent simulator/model increments have distinct explicit acceptance and evidence boundaries |
| R12 | **PARTIAL:** documentation-only scope and substantive baseline command corrected; accepted-decision synchronization still fails |

The local Markdown file-path check found no missing links in the inspected milestone documents excluding independently authored `deepseek` review files; fragment anchors were not validated.

The supplier matrix is substantially improved and now assigns the missing integration edits. It is **not eligible for an interface-completeness PASS** while its policy-status column contradicts the ADR. Actual interfaces remain future outputs, not implemented evidence.

The earliest task remains **m00-t01-decisions**, with documentation-only scope: reconcile the accepted ADR and five named specifications, verify explicit policy versus successor schema/model gates, produce its REPORT/evidence, then obtain independent review and verification. Exact numeric tags, configured bounds and golden vectors remain an explicit **m00-t02 exit gate before consumers**; formal bounds/fairness/dedup abstraction remain a **separate m04-t03 formal-increment gate**. Neither deferred freeze authorizes implementation now.

No source/test changes, cluster behavior, durability, model checks, or measurements were credited as passing. **Final focused verdict: NEEDS REVISION; task execution remains BLOCKED pending artifact consistency and explicit task acceptance.**

## Coordinator attribution note

Observed contradictions above establish inconsistent current bytes. Apart from the observed ADR acceptance reversal, there is no proof these paragraphs were changed after a prior correction; they may have been stale leftovers. Author/cause is unverified. The user subsequently confirmed the competing task was paused and authorized narrow reconciliation; its independent re-review belongs below.

## Terminal narrow re-review after consumer corrections

Terminal narrow re-review: **NEEDS REVISION; execution remains BLOCKED.**

The four supplied document hashes match, and their previously identified stale policy paragraphs are corrected. Effect scheduling, conservative recovery, conditional liveness, and supplier-policy eligibility now agree with the accepted policy scope in those files.

However, the ADR’s current observed hash is:

`f23d6109f5eb9475268e1c56d23a4b6631a6fb3e7164a7d3939088c9c2f92cbd`

It does **not** match the supplied accepted-record snapshot `033132…`.

Current ADR evidence:

- `:3`: Status Proposed.
- `:6`: acceptance pending; no policy accepted.
- `:14`: no row decided.
- `:63`: no owner decision recorded.
- `:67–69`: execution, ordering, and recovery all Proposed.
- `:71`: acceptance procedure “nothing recorded yet.”

This contradicts the corrected normative consumers and the owner choices relayed by the coordinator. It is an observed byte reversal relative to the earlier accepted ADR snapshot; author and cause are unverified.

Disposition:

| Findings | Current result |
|---|---|
| R01, R02, R03, R12 | **NEEDS REVISION:** authoritative acceptance record contradicts corrected consumers |
| R04, R05, R06, R07, R08, R09, R10, R11 | Earlier substantive planning corrections stand; narrow consumer-status residuals are corrected |
| Task execution | **BLOCKED:** m00-t01 remains unaccepted, and acceptance-record consistency fails |

The earliest proposed task remains documentation-only **m00-t01**, but I cannot issue READY to propose it against these actual bytes. No downstream product readiness, test correctness, safety, or durability PASS is implied. No files were modified by this reviewer.

## Final restored-snapshot re-review

**READY to propose documentation-only m00-t01. Product implementation remains BLOCKED.**

Current-byte checks confirmed:

- ADR: `ab5a6499294b6b8c516e577851de5e30af35348ac2a1f8f138259fbb0c320ec3` — checked twice, unchanged.
- Raft specification: `b4402ab6…`
- Experiments: `18b6c767…`
- Roadmap: `bae78744…`
- Execution specification: `8d1566c2…`

The previously reported acceptance-status contradictions are resolved. The ADR, mirrored policy record, scheduling/recovery consumers, liveness rule, and supplier matrix consistently distinguish accepted policies from unimplemented task outputs.

All R01–R12 planning findings now have a correction or explicit downstream gate. No policy decision accepts a task or establishes behavioral correctness.

One clarification belongs in the exact m00-t01 acceptance scope: TASK.md `:30–37` must mean **record and enforce successor freeze gates**, not complete the successor outputs now. Otherwise its literal completion wording would require m00-t02 before its own prerequisite m00-t01 completes. PLAN.md `:44` already describes the intended division.

The proposed task should therefore:

- Reconcile accepted policies across the ADR and five named specifications.
- Record m00-t02’s exact tag/bounds/golden-vector exit gate before consumers.
- Record the formal increment’s bounds/fairness/dedup gate.
- Preserve D-05 transport selection as a separate downstream gate.
- Produce documentation REPORT/evidence and undergo independent review and verification.

No additional transport choice, hash/checksum variant, numeric default, implementation, or completed task was accepted or verified by this re-review.
