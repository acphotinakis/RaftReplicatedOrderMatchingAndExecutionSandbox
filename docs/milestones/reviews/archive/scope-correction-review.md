# Focused scoping correction

Date: 2026-11-18. Status: authoring pass complete; independent review/verification pending.

## Authorization and boundary

The project user authorized one documentation correction pass for findings 1–4 and completion of implementation scoping. Product code/tests, agent definitions, configuration and the preexisting staged changes are not rewritten or staged by this pass. Original GPT/DeepSeek review files are immutable historical inputs.

## Corrections

1. m00-t01 closes on consistent accepted policies and assigned successor freeze gates. It does not wait for m00-t02's implementation or the later formal model. Current user authorization executes this documentation-only task; no redundant owner policy vote is required.
2. m00-t02/t03 and architecture decision statuses distinguish accepted unit/encoding/persistence policies from technical schema/dependency outputs. Rust and full-event replication follow AGENTS.md. D-05 alone remains the explicit production-transport decision before m06.
3. Digest evidence has named suppliers: shared common/types record; simulator observer and mismatch fixtures; production history sink/inspection; campaign offline checker. Missing-index and earlier-divergence cases are required, not just final-status equality.
4. The consolidated ledger covers all 56 DeepSeek findings and all 12 GPT findings against current scoping. Missing historical DeepSeek verification is recorded as absent, not invented. Independent current re-review is separate from those historical verdicts.

Additional missing ownership exposed by those findings is now explicit: raw decimal normalization, canonical trace payload reuse, strategy callback, composed apply/reference state, PRNG and shared pure effect scheduling, storage synchronization/memory modes, runtime failpoints, production replay, isolated process lifecycle, and four benchmark baseline assemblies. All corresponding TASK/PLAN/maps must agree.

## Readiness boundary

After independent review and verification, the next product task is m00-t02. Exact tags/configured bounds/golden fixtures are its implementation outputs before consumers; they need not exist to scope or start that task. Formal numeric bounds/tool pins are a later technical increment output. D-05 can be selected later without blocking pure contracts, execution, simulation or storage work. No product implementation is executed here.

## Coverage and evidence

See [finding ledger](../scope-correction-ledger.md), [coverage matrix](scope-correction-coverage.md), and [task report](../../m00-contracts/tasks/m00-t01-decisions/REPORT.md). Final independent reviewer/verifier outcomes are to be appended by their own lanes; authoring completion is not self-certification.

## Final independent disposition

The parent received independent raft-reviewer READY and recorded verification PASS.
Authoring-time pending labels above are historical. Documentation-only m00-t01
is complete; the next product task is m00-t02. All product milestones retain their
implementation and test gates. See [verification](../scope-correction-verification.md).
