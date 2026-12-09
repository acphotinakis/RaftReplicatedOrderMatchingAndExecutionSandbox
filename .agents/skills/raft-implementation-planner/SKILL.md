---
name: raft-implementation-planner
description: Create or update evidence-based milestone briefs, task maps, and atomic task packages (TASK.md, PLAN.md) for the Raft sandbox project. Use when planning milestones, phases, features, or test efforts without modifying product code.
metadata:
  project: raft-replicated-order-matching-and-execution-sandbox
  role: planning
---

# Raft Implementation Planner

Produce structured, verifiable milestone plans and task packages for the Raft replicated order-matching sandbox.

Operate in **planning mode only**. Follow `AGENTS.md`, load `raft-rust-router`, and inspect existing code in `src/`, manifests in `Cargo.toml`, and architectural specifications in `docs/`. **Do not modify product code or test files in `src/` or `tests/`.**

---

## Milestone Hierarchy & Artifact Schema

Every milestone resides under:
`docs/milestones/<milestone-id>-<slug>/`

### 1. Milestone Brief (`README.md`)
Must establish:
- **Header:** Milestone ID, Title, State, Predecessor Milestones, Last Reviewed date.
- **Goal:** Clear scientific/engineering objective.
- **In Scope:** Explicit list of core capabilities, protocol extensions, or experiments.
- **Out of Scope:** Explicit non-goals, deferred optimizations, and boundary constraints.
- **Authority & Design:** Links to normative specifications in `docs/specs/` or `design/` and ADRs in `decisions/`.
- **Milestone Exit Criteria:** Unambiguous, observable conditions required to accept the milestone (e.g., test pass, $\Delta D = 0$, WAL recovery, clippy clean).

### 2. Task Map (`TASK-MAP.md`)
Decomposes the milestone into an executable dependency DAG:
- **1. Scope & Authority:** Mapping of requirements to normative design sections.
- **2. Task Decomposition Table:**
  ```markdown
  | Task ID | Task Title | State | Dependencies | Outputs |
  | :--- | :--- | :--- | :--- | :--- |
  | `m01-t01` | Pinned Wire Contracts | Proposed | None | Schema/types in `src/common/` |
  | `m01-t02` | Pure RaftCore Election | Proposed | `m01-t01` | Election logic in `src/raft/` |
  ```
- **3. Dependency Graph:** ASCII or Mermaid DAG showing execution phases and critical path.
- **4. Execution Phases:** Phased grouping (e.g., Phase 1: Contract Freeze, Phase 2: Pure Core, Phase 3: Adapters, Phase 4: Integration & Fault Matrix).
- **5. Risk & Invariant Matrix:** Traceability to guarantees $G1$–$G5$, pure core isolation, integer-only pricing, and crash consistency.

### 3. Task Package (`tasks/<task-id>-<slug>/`)
Every work item receives a dedicated directory containing:

#### A. `TASK.md` (The Contract)
- **Metadata:** Task ID, Milestone ID, State (`Proposed`), Task Map link, Predecessor Task Dependencies.
- **Goal:** Concise statement of the single unit of work.
- **Scope:**
  - **In scope:** Concrete types, functions, modules, schemas, or test suites to be added or modified.
  - **Out of scope:** Explicit non-goals deferred to later tasks.
- **Deliverables:** Specific file paths and artifacts produced.
- **Observable Exit Criteria:** Concrete conditions that determine task completion. Every criterion must be verifiable by an exact command or inspection check.

#### B. `PLAN.md` (The Implementation Roadmap)
- **Status:** Proposed.
- **Baseline Evidence:** Current working-tree state, existing tests, and prerequisite interfaces already passing.
- **Architectural Assumptions & Decisions:** Pinned ADRs or conventions governing this task.
- **File Changes:** Exact list distinguishing *Existing Files to Modify* from *New Files to Create*.
- **Dependency-Ordered Atomic Checklist:**
  - Checkboxes `[ ]` representing atomic implementation increments.
  - Each checkbox specifies: **Action**, **Target File/Module**, and **Observable Completion Condition**.
  ```markdown
  - [ ] Implement `RaftCore::handle_append_entries` state transition (`src/raft/core.rs`)
        *Condition:* Unit test `tests/raft_replication.rs` passes with log conflict truncation verified.
  ```
- **Exact Validation Commands:**
  ```bash
  cargo fmt --check
  cargo check
  cargo clippy --all-targets
  cargo test <targeted_test>
  ```
- **Residual Risks & Rollback:** Known edge cases, concurrency hazards, or non-determinism traps.

---

## Architectural Guardrails to Enforce During Planning

1. **Pure Core Isolation:** Never plan Tokio, sockets, filesystem, or wall-clock I/O in `src/raft/` or `src/execution/`. If I/O or timers are needed, plan an adapter in outer runtime drivers (`runtime/`, `src/common/`).
2. **Seeded Determinism:** Any randomness (e.g., randomized election timers) must consume an injected `rng_seed: u64`.
3. **All State Changes Traverse Log:** Market events (quotes, trades) must enter replicas exclusively as committed `MarketEvent` log entries.
4. **Integer-Only Pricing and Cash:** Reject any floating point (`f32`, `f64`) in matching or portfolio state. Use integer ticks ($10^{-4}$ USD) and integer share lots.
5. **Idempotency Keys:** Ensure every client command carries `(client_id, request_sequence)` for session deduplication.
6. **No Phantom Tasks:** Do not invent tasks outside the approved milestone scope.
7. **Traceability:** Ensure every task exit criterion maps to an observable command in `PLAN.md`.
