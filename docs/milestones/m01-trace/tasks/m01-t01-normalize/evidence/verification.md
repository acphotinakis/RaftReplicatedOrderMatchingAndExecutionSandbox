# Independent m01-t01 verification — 2026-11-23

Verdict: **PASS** for exact market normalization.

Revision: HEAD `9d2a14fecaa47c134239d99c6f552601a4590e5a` plus the scoped
normalizer/module/test working-tree changes. Exact file fingerprints are in
[source-sha256.txt](source-sha256.txt); they remained unchanged across all gates.
Environment and starting working-tree state are in [revision.txt](revision.txt).
Read milestone README/TASK-MAP, TASK, PLAN, REPORT, referenced specs, repository
instructions and the evidence-verification skill. The existing m00 acceptance
record confirms READY/PASS for all three prerequisites. Independent reviewer
READY is retained in [review.md](review.md).

## Required gates

The independent verifier ran these commands in order, with no skipped gates:

| Command | Observed result | Raw log |
|---|---|---|
| `cargo fmt --check` | PASS, exit 0 | [fmt.txt](fmt.txt) |
| `cargo check` | PASS, exit 0, no warnings | [check.txt](check.txt) |
| `cargo clippy --all-targets` | PASS, exit 0; 28 existing warnings in unchanged market/download and plots, no task-file warning | [clippy.txt](clippy.txt) |
| `cargo test --test market_normalization -- --list` | PASS, 13 named cases, exceeding >=4 gate | [test-list.txt](test-list.txt) |
| `cargo test --test market_normalization` | PASS, 13 passed, 0 failed/ignored/filtered | [market-normalization.txt](market-normalization.txt) |
| Scoped normalizer and pure-core purity scan | PASS, exit 1 means no forbidden matches | [purity.txt](purity.txt) |
| `git diff --check` | PASS, exit 0 | [diff-check.txt](diff-check.txt) |

Exact commands, exits, test count and source stability are also retained in
[gates.json](gates.json). No environment block or permission retry was required.

## Exit-criterion inspection

Required schema-independent assertions are present and pass:

- `470.9605` maps to exactly 4709605 ticks.
- `9007199.2547` maps to exactly 90071992547 ticks.
- `471.001212` rejects as unrepresentable, without rounding.
- Tick and lot i64 boundaries, positive overflow, fractional lots, malformed and
  nonfinite tokens are checked. Exact trailing-zero/exponent cancellation is
  preserved; a 10,000-digit exponent cannot cause exponent-sized allocation or
  work. Checked integer arithmetic, not binary numeric DTO conversion, performs
  scaling.
- Explicit RFC3339 offsets normalize to UTC nanoseconds. Malformed calendars,
  missing zones, leap seconds, nonzero sub-nanosecond precision and timestamp
  i64 overflow reject. Exact i64 minimum/maximum timestamps pass.
- Source order remains stable across equal and regressing timestamps and mixed
  quote/trade kinds. Contiguous trace positions are checked for zero/overflow;
  a failed record returns no partial output. Existing domain body validation
  and canonical request integration remain intact.

Input APIs borrow original decimal text; no source JSON numeric token is routed
through a floating-point provider DTO. Timestamp conversion reads no clock.
The normalizer and src/raft/src/execution contain no forbidden I/O, async,
wall-clock or float tokens in the scoped scan. The existing provider DTOs remain
outside this pure normalization boundary.

This PASS covers task normalization behavior only. G1 replicated log agreement,
G2 live replica digest parity, G3 physical crash durability, G4 replicated
session mutation and G5 majority liveness remain successor evidence. Immutable
trace framing/manifests, bar conversion and replay drivers are not claimed.
No product, test, REPORT, PLAN, milestone metadata or controller files were
modified by this verifier; only this task's evidence directory was written.
