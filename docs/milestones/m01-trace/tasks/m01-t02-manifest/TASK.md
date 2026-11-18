# m01-t02: Publish immutable traces and verified manifests

- Milestone: m01
- State: Proposed
- Dependencies: m01-t01
- [Task map](../../TASK-MAP.md)

## Goal

Publish immutable traces and verified manifests.

## Scope and authority

In scope: experiments.md §2.2, §8. Out of scope: successor tasks, snapshots, membership changes and unrelated ingestion/plotting rewrites. Planner-only documentation edits do not authorize changes outside the active role.

## Deliverables

- `Cargo.toml`

- `src/market/trace.rs`
- `src/market/mod.rs`
- `tests/trace_manifest.rs`

Paths that do not yet exist are proposed output locations, not current implementation evidence.

## Observable exit criteria

Identical normalized inputs produce identical event bytes/hash; changing or truncating a trace fails verification before replay.

Guarantee traceability: G2, G4. Use the exact commands and inspection gates in [PLAN.md](PLAN.md); retain revision, nonzero test listing and outputs in REPORT.md/evidence. Reviewer READY and verifier PASS are prerequisites for acceptance. All dependencies must already be accepted.

## Cross-task ownership and acceptance checks

Reuse the canonical Command::MarketEvent payload encoder from m00-t02. Trace framing/manifest bytes are distinct from command payload bytes; the payload embedded in each trace record is byte-identical to the payload proposed to Raft. No second economic codec is permitted.

Verify byte equality between stored trace payload and m00-t02 encoding, mutation/truncation rejection, and stable manifest hashes.
