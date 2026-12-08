# m05-t03 Independent Verification Report

- **Task:** `m05-t03` — Validate persistence-before-response at crash boundaries
- **Verifier:** `raft-verifier`
- **Base revision:** `04d5f09` (recorded in `revision.txt`)
- **Final Verdict:** **PASS**

## Verification Command Table

| Gate | Command | Exit | Result | Evidence |
| :--- | :--- | :---: | :--- | :--- |
| Format check | `cargo fmt --check` | 0 | PASS | [fmt.txt](fmt.txt) |
| Compile check | `cargo check` | 0 | PASS | [check.txt](check.txt) |
| Lint check | `cargo clippy --all-targets` | 0 | PASS (0 warnings) | [clippy.txt](clippy.txt) |
| Test discovery | `cargo test --test storage_crashes -- --list` | 0 | PASS (7 tests >= 4) | [list.txt](list.txt) |
| Integration suite | `cargo test --test storage_crashes` | 0 | PASS (7 passed; 0 failed) | [storage_crashes.txt](storage_crashes.txt) |
| Crash matrix script | `bash scripts/test_storage_crashes.sh --seed 1 --output docs/milestones/m05-durability/tasks/m05-t03-failpoints/evidence/crashes` | 0 | PASS (7 nonempty `.log` files + `manifest.txt`) | [script.txt](script.txt), [manifest.txt](crashes/manifest.txt) |
| Pure-core isolation | `grep -rnE "tokio\|std::fs\|std::net\|SystemTime\|Utc::now\|std::time::Instant" src/raft/ src/execution/` | 1 | PASS (0 matches) | [purity.txt](purity.txt) |

## Platform Durability Note

- Executed on macOS (`os=Darwin`), `sync_primitive=macos-f-fullfsync-non-reference-platform`, `durability_label=non-durable`, `g3_certifiable=false`.
- Non-Linux hosts are explicitly labeled `non-durable` in `crashes/manifest.txt` and `PlatformDurabilityReport`; Linux reference durability certification (G3) requires a Linux target run.

## Purity Check

- `grep -rnE "tokio|std::fs|std::net|SystemTime|Utc::now|std::time::Instant" src/raft/ src/execution/` returned 0 lines (`purity.txt`). Pure core isolation is intact.

## Integrity Artifacts

- Git revision: [revision.txt](revision.txt) (`04d5f09`)
- Working tree status: [status.txt](status.txt)
- Source SHA-256 checksums: [source-sha256.txt](source-sha256.txt)
