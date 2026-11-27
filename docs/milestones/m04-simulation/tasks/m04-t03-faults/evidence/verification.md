# m04-t03 Increment A Independent Verification Record

- **Task:** `m04-t03` — Run protocol fault matrix and bounded formal model (Increment A only)
- **Verifier Role:** `raft-verifier`
- **Pinned Revision:** `65a5779bc54dac5441dffe97c0e42b5976608b7e`
- **Source SHA-256 (`tests/simulation_faults.rs`):** `11dc254d97937a0b8f6de4d0c5d0c152682a557bf50edb278209944cbee1f2c9`
- **Increment A Verdict:** `PASS`
- **Increment B Status:** Excluded / Pending (`scripts/tla/raft.tla`, `scripts/tla/raft.cfg`, `scripts/check_model.sh` do not exist yet; `PLAN.md` checklist items remain unchecked until Increment B is completed and verified)

## Gate Results

| Gate | Command | Outcome | Evidence File |
| :--- | :--- | :--- | :--- |
| Revision | `git rev-parse HEAD` | `65a5779bc54dac5441dffe97c0e42b5976608b7e` | `evidence/revision.txt` |
| Working tree | `git status -s` | Clean of unintended edits; `tests/simulation_faults.rs`, `REPORT.md`, `evidence/` only | `evidence/status.txt` |
| Source digest | `shasum -a 256 tests/simulation_faults.rs` | `11dc254d97937a0b8f6de4d0c5d0c152682a557bf50edb278209944cbee1f2c9` | `evidence/source-sha256.txt` |
| Formatting | `cargo fmt --check` | `EXIT:0` | `evidence/fmt.txt` |
| Typecheck | `cargo check` | `EXIT:0` | `evidence/check.txt` |
| Linting | `cargo clippy --all-targets` | `EXIT:0` (0 warnings in `tests/simulation_faults.rs`; 28 pre-existing warnings in `src/market/` and `src/plots/`) | `evidence/clippy.txt` |
| Test listing | `cargo test --test simulation_faults -- --list` | `EXIT:0`, `11 tests, 0 benchmarks` (`>= 9` required) | `evidence/list.txt` |
| Test execution | `cargo test --test simulation_faults` | `EXIT:0`, `11 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s` | `evidence/simulation_faults.txt` |
| Review gate | `raft-reviewer` | `READY` (0 Critical/High/Medium, 3 Low informational notes) | `evidence/review.md` |

## Increment A Scope Verification

Verified in `tests/simulation_faults.rs`:
- **Fault matrix coverage:** `F01`, `F02`, `F05`, `F06`, `F07`, `F08`, `F09`, `F10`, `F12`, `F14`.
- **Fixed-seed replay:** `FIXED_SEEDS = [0x0403_0001, 0x0403_0002, 0x0403_0003]` verified across all 3 seeds in `fixed_seed_set_replays_identical_histories_non_durable`, with `EventScheduler::reproduction_hint` failure reporting.
- **Observer invariants:** `GlobalObserver` (`R1`–`R11`, `A1`–`A8`) checked across all simulated scenarios.
- **Durability class:** Non-durable (`SIM_DURABILITY_CLASS = "non-durable"`), supporting non-durable simulation evidence under `experiments.md` §9.1.
- **Increment B exclusion:** Confirmed `scripts/tla/raft.tla`, `scripts/tla/raft.cfg`, and `scripts/check_model.sh` are absent; `PLAN.md` remains unchecked pending Increment B.
