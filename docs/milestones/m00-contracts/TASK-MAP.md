# m00 task map

## Scope and authority

- Resolve executable specification decisions: docs/specs/architecture.md §12; execution-model.md §2, §5.3; raft-design.md §9–10; experiments.md §5, §6.5, §9.1; architecture.md §11; docs/README.md; BASELINE.md.
- Define shared command and outcome contracts: execution-model.md §2–4, §9.
- Define pure Raft inputs, effects, and completion protocol: raft-design.md §4–7, §9.

## Task decomposition

| ID | Task | State | Dependencies | Outputs |
|---|---|---|---|---|
| [m00-t01](tasks/m00-t01-decisions/TASK.md) | Resolve executable specification decisions (**planner/owner checkpoint**, not implementer work) | Accepted (documentation; READY + PASS) | None | docs/specs/architecture.md; docs/specs/raft-design.md; docs/specs/execution-model.md; docs/specs/experiments.md; docs/specs/limitations.md; docs/milestones/m00-contracts/decisions/0001-executable-baseline.md |
| [m00-t02](tasks/m00-t02-domain/TASK.md) | Define shared command and outcome contracts | Accepted (READY + PASS) | m00-t01 | src/common/error.rs; src/common/mod.rs; src/common/types.rs; src/execution/mod.rs; src/execution/command.rs; src/lib.rs; Cargo.toml; tests/contracts.rs |
| [m00-t03](tasks/m00-t03-effects/TASK.md) | Define pure Raft inputs, effects, and completion protocol | Accepted (READY + PASS) | m00-t02 | src/common/rng.rs; src/common/mod.rs; src/raft/effects.rs; src/raft/mod.rs; src/raft/core.rs; src/raft/rpc.rs; src/lib.rs; tests/raft_contracts.rs |

`m00-t01` is the only task in the roadmap assigned to the **planner plus the
project user**, not to `raft-implementer`: its deliverable already exists, it needs
owner decisions, and `AGENT-WORKFLOW.md` gives ADRs to the planner. It is removed
from the implementer execution queue; the DAG records ordering, not authorization
to execute.

`tests/contracts.rs` and `tests/raft_contracts.rs` are **declared deliverables of
this milestone**, not future integration targets: m00 cannot be accepted with zero
listed cases in either file.

`src/common/config.rs`, `src/raft/node.rs`, `src/raft/transport.rs`,
`src/raft/storage.rs`, `src/execution/faults.rs` and `config/market.toml` are **not**
m00 outputs. Their dispositions are assigned in the tasks that build the replacing
layer (`m02-t01`, `m04-t01`, `m05-t01`, `m06-t01`, `m06-t02`) and recorded in those
TASK-MAPs.

## Dependency graph and execution phases

```mermaid
flowchart LR
 A["Baseline"] --> B["m00-t01 (planner/owner)"] --> C["m00-t02"] --> D["m00-t03"]
```

Phase 1: decision checkpoint (planner + owner). Phase 2: domain contracts.
Phase 3: effect protocol. Confirm predecessors; review each scoped diff;
independently verify before acceptance. Test listings must contain nonzero relevant
cases, enforced by a count gate, not by prose.

## Risk and invariant matrix

| Requirement | Risk | Evidence |
|---|---|---|
| G1, G2, G3, G4, G5 | The *contract* is mis-specified or silently self-approved | ADR row acceptance with named owner plus cross-spec inspection. m00 has no implementation and therefore no adverse scenario; none is claimed. |
| Pure cores | I/O leaks into state transitions | Import inspection and deterministic tests |
| Integer ticks/lots | Rounding or overflow changes economic state | Exact conversion and checked-arithmetic fixtures |
| G4 | Retries duplicate fills | `tests/contracts.rs` `Rejected(KeyConflict)` case plus decoding of the execution-model §4 table |
| G3 | Write confused with sync/commit | `tests/raft_contracts.rs` send-withheld-until-completion case. m00 defines the protocol; it does not demonstrate durability. |

## Milestone acceptance — 2026-11-23

All three tasks are accepted with independent READY and PASS evidence. See the
[milestone acceptance record](README.md#acceptance-record--2026-11-23) and each
linked task report. m00-t02's missing review/verification gate is now closed;
m01-t01's m00 prerequisite is satisfied. Unresolved successor decisions, including
D-05 transport and the later finite formal-model configuration, retain their
original downstream gates.
