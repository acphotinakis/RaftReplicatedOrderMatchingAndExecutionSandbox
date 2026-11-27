# m04-t03 Increment A Independent Review Record

- **Task:** `m04-t03` — Run protocol fault matrix and bounded formal model (Increment A only)
- **Reviewer Role:** `raft-reviewer`
- **Pinned Revision:** `65a5779bc54dac5441dffe97c0e42b5976608b7e`
- **Target File:** `tests/simulation_faults.rs` (`sha256: 11dc254d97937a0b8f6de4d0c5d0c152682a557bf50edb278209944cbee1f2c9`)
- **Verdict:** `READY`

## Findings Summary

- **Critical:** 0
- **High:** 0
- **Medium:** 0
- **Low (Informational):** 3
  1. `tests/simulation_faults.rs` exercises non-durable simulation (`SIM_DURABILITY_CLASS = "non-durable"`) per `experiments.md` §9.1; physical durability (`G3`) remains out of scope for this target.
  2. `f12_divergent_uncommitted_suffix_repair_non_durable` validates log-monotonicity and divergent suffix repair via `GlobalObserver` directly alongside cluster simulation; full multi-node crash/WAL recovery remains in the durable/runtime lane.
  3. Increment B (`scripts/tla/raft.tla`, `scripts/tla/raft.cfg`, `scripts/check_model.sh`) is intentionally excluded from this increment and remains pending before full `m04-t03` task acceptance.
