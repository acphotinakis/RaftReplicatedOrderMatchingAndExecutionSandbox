# m00: Freeze contracts and reconcile specification gaps

- State: Accepted (contract milestone; READY + PASS for all three tasks)
- Predecessors: None
- Last reviewed: 2026-11-23

## Goal

Freeze contracts and reconcile specification gaps. m00 *defines the contract each
of G1, G2, G3, G4 and G5 is measured against*; it does not establish, demonstrate
or evidence any guarantee. Evidence starts in m03 (core) and is only complete in
m06/m07.

## In scope

- Resolve executable specification decisions through the existing ADR, with the
  project user as decision owner.
- Define shared command and outcome contracts, including the canonical encoder and
  the seeded PRNG.
- Define pure Raft inputs, effects, and the persistence-completion protocol, each
  with a declared test target (`tests/contracts.rs`, `tests/raft_contracts.rs`).
- Reconcile specification hygiene: `architecture.md` §11, `experiments.md` header,
  §6.5 and §9.1, `raft-design.md` fault-ID cross-references, `docs/README.md`
  counts and links, and the `BASELINE.md` revision delta.

## Out of scope

Snapshots, membership changes, real brokerage, cancellation extensions and speculative performance optimization. [Limitations](../../specs/limitations.md) bound claims.

## Authority and design

[Architecture](../../specs/architecture.md), [Raft](../../specs/raft-design.md), [execution](../../specs/execution-model.md), [experiments](../../specs/experiments.md), and accepted-policy [m00 decision gate](../m00-contracts/decisions/0001-executable-baseline.md). [Observed baseline](../BASELINE.md) is not implementation acceptance.

## Exit criteria

1. Every ADR row records an explicit policy, a named decision owner (project user) and its affected specification section; a row without an owner stays Open and blocks only its dependent task. `m00-t01` is a planner/owner checkpoint, not implementer work, and must leave a **nonzero documentation diff** (or a per-row "no change required" justification). Exact tag/bounds/golden-vector schema fields must be pinned and reviewed within m00-t02 before any consumer; model bounds/fairness before m04-t03 increment B.
2. Newtypes reject invalid tick/lot bounds; the versioned envelope round-trips canonically; an equal key with a different canonical payload yields `Rejected(KeyConflict)` and is not cached. `tests/contracts.rs` lists at least six named cases.
3. The pure step interface exposes persistence tokens and applied acknowledgments; `tests/raft_contracts.rs` proves a dependent send is withheld until the matching `PersistCompleted`, that a wrong or duplicate token releases nothing, and that a reentrant completion cannot overtake an older `Ready`.
4. `rng_seed: u64` and the PRNG type/module are frozen; no core path draws system entropy, clock, process or address bits.

All three tasks require substantive tests/inspection, reviewer READY and verifier PASS. See [TASK-MAP](TASK-MAP.md). Accepted owner policies remain accepted; the original scope correction did not itself accept an implementation task. Current implementation acceptance is recorded below. m00-t01 records downstream freeze gates rather than waiting for m00-t02 or the formal model. Its documentation-only execution is authorized by the current user request; independent review/verification still determines completion.

## Acceptance record — 2026-11-23

The project user authorized closing the independent m00-t02 review/verification
gap and recording m00 acceptance. All three task exits now have agreeing
artifacts and READY/PASS evidence:

| Task | Accepted result | Evidence |
|---|---|---|
| m00-t01 | Documentation complete; independent READY and observed PASS | [Report](tasks/m00-t01-decisions/REPORT.md), [verification](../reviews/scope-correction-verification.md) |
| m00-t02 | Independent READY after three contract fixes; independent PASS (22 contract tests, 29 library tests) | [Report](tasks/m00-t02-domain/REPORT.md), [review](tasks/m00-t02-domain/evidence/independent-review.md), [verification](tasks/m00-t02-domain/evidence/independent-verification.md) |
| m00-t03 | Independent READY and PASS; current shared-contract regression run passes all 21 Raft contract tests | [Report](tasks/m00-t03-effects/REPORT.md), [review](tasks/m00-t03-effects/evidence/review.txt), [verification](tasks/m00-t03-effects/evidence/independent-verification.md), [current regression](tasks/m00-t02-domain/evidence/independent-raft-contracts.txt) |

**m00 is accepted and m01-t01's m00 prerequisite is satisfied.** Acceptance is
limited to frozen contracts, policy reconciliation and deterministic fixtures;
it does not establish G1–G5. D-05 transport and formal-model bounds remain gated
in their owning successor tasks. Earlier reports and raw evidence retain their
historical dates and pending labels; this record closes the former m00-t02 gap.
