---
name: raft-research-planning
description: Research Raft consensus, deterministic execution, WAL durability, and market data simulation architecture questions. Produces durable Architecture Decision Records (ADRs) and authoritative system designs for milestones.
metadata:
  project: raft-replicated-order-matching-and-execution-sandbox
  role: research-planning
---

# Raft Research and Planning

Produce architectural decisions, design specifications, and analytical plans that are grounded in distributed systems theory, established project invariants, and verified codebase evidence.

Operate in **planning/research mode only**. Do not modify product code in `src/` or `tests/`.

---

## Authoritative Authority Chain

Before researching or formulating decisions, ground the inquiry in:
1. **Foundational Literature (`docs/research/`):**
   - **Schneider (1990):** *The State Machine Approach* (RSM) — deterministic state machines, command ordering, output stability, and crash-recovery boundaries.
   - **Ongaro & Ousterhout (2014) & Ongaro's Thesis:** Canonical Raft protocol, Figure 2 rules, election restrictions, current-term commit rule, leader no-ops, and replicated client sessions.
   - **Gjengset (2016):** *Students' Guide to Raft* — election timer reset rules, log backtracking, and persistence guarantees.
2. **Project System Specifications (`docs/specs/`):**
   - `architecture.md`: Overall 3-node cluster and pure-core/effect-adapter boundary.
   - `raft-design.md`: Wire protocol, RPC formats, state transitions, and persistent hard state.
   - `execution-model.md`: Deterministic CLOB matching, order lifecycle, portfolio reservations, and SHA-256 state digests.
   - `experiments.md`: Verification test matrix (10 failure scenarios, 4 performance baselines).
3. **Repository Constitution (`AGENTS.md`):**
   - Pure core isolation (no Tokio/sockets/filesystem/wall-clock in `src/raft/` or `src/execution/`).
   - Seeded determinism via `rng_seed: u64`.
   - Integer ticks ($10^{-4}$ USD) and integer share lots.
   - Client deduplication keys `(client_id, request_sequence)`.
   - Guarantees $G1$–$G5$.

---

## Deliverables & Artifact Formats

### 1. Architecture Decision Records (ADRs)
Place milestone-specific decisions in:
`docs/milestones/<milestone-id>-<slug>/decisions/<NNNN>-<title>.md`

```markdown
# ADR <NNNN>: <Title>

- **Status:** Proposed | Accepted | Superseded by <ADR-XXXX>
- **Date:** YYYY-MM-DD
- **Milestone:** <milestone-id>
- **Context:** Problem statement, research question, distributed systems trade-offs, and empirical constraints.
- **Decision:** The authoritative choice adopted, with explicit contract boundaries.
- **Consequences:** 
  - Guarantees preserved (e.g., impact on G1–G5).
  - Positive outcomes (determinism, verifiable state, performance).
  - Trade-offs and non-goals.
- **References:** Citations to papers in `docs/research/`, code in `src/`, or specifications in `docs/`.
```

### 2. Authoritative System Designs
Place detailed design documents in:
`docs/milestones/<milestone-id>-<slug>/design/<system-design-slug>.md`

- Define exact wire formats, state transition formulas, and record schemas.
- Specify contract freezes, deterministic state digest algorithms, and invariant verification rules.
- Identify explicit decomposition seams for downstream milestone task packages.

---

## Research Workflow

1. **State the Unresolved Question:** Clearly isolate the design decision, trade-off, or failure mode under investigation.
2. **Review Existing Evidence:** Inspect current `src/` modules, `tests/`, and active milestone briefs before proposing new structures.
3. **Compare Alternatives:** Evaluate options against determinism ($\Delta D = 0$), crash-consistency, recovery safety, implementation cost, and testability.
4. **Enforce Invariant Traceability:** Confirm that every proposal maintains the pure core isolation and integer-only accounting guardrails.
5. **Freeze Decisions:** Produce the ADR or design specification before generating executable task packages.
