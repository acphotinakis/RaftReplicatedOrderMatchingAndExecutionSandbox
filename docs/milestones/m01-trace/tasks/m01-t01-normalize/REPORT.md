# m01-t01 implementation report

Date: 2026-11-23. Base revision: `9d2a14fecaa47c134239d99c6f552601a4590e5a` plus the scoped working-tree changes. Complete: independent reviewer **READY** and verifier **PASS**, recorded 2026-11-23.

## Prerequisites and contract

Confirmed [m00 acceptance](../../../m00-contracts/README.md#acceptance-record--2026-11-23): m00-t01, m00-t02 and m00-t03 each have recorded READY/PASS evidence. Read the m01 README/TASK-MAP, this TASK/PLAN, experiments §2.2, execution-model §2, agent workflow and implementation skills. No blocking decision is introduced; D-05 transport and later manifest/bar work retain their successor scope.

The task contract and plan agree. Experiments §2.2 requires exact integer normalization but specifies no timestamp sort or quote/trade tie priority. Execution-model §2 declares timestamps data only and `trace_seq` the strictly increasing trace position. Normalization therefore preserves the caller's original deterministic source order, including equal and regressing timestamps.

## Implementation

- Added `src/market/normalize.rs`, exported through `market::normalize`, without changing ingestion DTOs or adding dependencies/features.
- Scalar parsers consume original decimal text using the JSON number grammar, including optional decimal exponents. USD scales exactly to 10^-4 ticks and shares exactly to integer lots. Checked digit accumulation/scaling rejects integer overflow, negative values, malformed/nonfinite tokens and nonzero fractional ticks/lots. Exact trailing zeroes and scientific notation are accepted. Signed zero remains mathematical zero.
- Decimal conversion uses O(token length) work and constant auxiliary storage. Saturated exponent classification never creates exponent-sized loops or buffers; the final scaling loop is bounded to eighteen iterations. Large mantissas that cancel against exponents or trailing zeroes do not overflow an unnecessary intermediate coefficient.
- RFC3339 parsing requires an explicit offset and converts to checked signed Unix nanoseconds. Malformed calendar/zone values and leap seconds fail. Extra fractional second digits are accepted only if every digit beyond nanoseconds is zero; nonzero discarded precision is rejected rather than silently truncated. Offsets normalize to the same UTC instant without reading a clock.
- `RawMarketRecord`/`RawMarketBody` borrow source text. `normalize_records(records, first_trace_seq)` returns the existing `MarketEvent` domain DTOs, assigns checked contiguous positive positions and performs existing stateless domain validation. It does not construct replay client identities or submit events out of band; replay retains ownership of envelopes and log submission.
- Added thirteen integration fixtures, covering the three required price examples, exact exponent/trailing-zero behavior, malformed/nonfinite and negative inputs, lot representability, i64 bounds and overflow, huge exponents, RFC3339 offsets/precision/bounds, malformed times, source tie/regression ordering, mixed quote/trade order, absent liquidity, crossed quotes, canonical command integration and sequence overflow. On error no partial event vector is returned.

## Observed implementer validation

Required gates ran in order after formatting. These observations do not replace the later independent verification logs, whose ownership remains with `raft-verifier`.

| Command | Result |
|---|---|
| `cargo fmt --check` | exit 0 |
| `cargo check` | exit 0, no warnings |
| `cargo clippy --all-targets` | exit 0; 28 existing warnings in unchanged market/download and plots files, no task-file warnings |
| `cargo test --test market_normalization` | exit 0, **13 passed** |
| `cargo test --test market_normalization -- --list` | exit 0, **13 named cases**, exceeding >=4 gate |
| `cargo test --test contracts` | exit 0, **22 passed** |
| `cargo test --test raft_contracts` | exit 0, **21 passed** |
| `cargo doc --no-deps --lib` | exit 0, no warnings |
| `git diff --check` | exit 0 |
| `rg -n 'tokio\|std::net\|std::fs\|SystemTime\|Utc::now\|f32\|f64\|\basync\b\|\bawait\b' src/market/normalize.rs src/raft src/execution` | exit 1, no matches (clean) |

## Checklist and limits

All **5/5** PLAN items are complete. Independent review is **READY** and independent verification is **PASS**. The verifier authored the durable task evidence; the implementer did not self-certify these verdicts.

This task exposes exact original-text normalization; it does not add raw JSON framing, fetch integration, immutable trace serialization/manifests, bar conversion or replay drivers. Callers must retain original decimal tokens and provide a deterministic merged source order. The normalizer accepts the full nonnegative i64 scalar range; configurable economic order bounds remain the domain/apply layer's responsibility. Arrays are already in memory; outer ingestion imposes trace-size/backpressure limits. Contract fixtures establish normalization behavior only, not replicated execution or G1–G5.

Unrelated working-tree paths, including `scripts/raft_controller/`, were left untouched. Changes are uncommitted.

## Independent review and verification

The `raft-implementer -> raft-reviewer -> raft-verifier` workflow completed on
base revision `9d2a14fecaa47c134239d99c6f552601a4590e5a` plus the scoped task diff.
The reviewer returned **READY** with no actionable findings; see
[evidence/review.md](evidence/review.md). The independent verifier returned
**PASS**; see [evidence/verification.md](evidence/verification.md).

| Independent command / inspection | Result | Raw evidence |
|---|---|---|
| `cargo fmt --check` | PASS, exit 0 | [format](evidence/fmt.txt) |
| `cargo check` | PASS, exit 0, no warnings | [compile](evidence/check.txt) |
| `cargo clippy --all-targets` | PASS, exit 0; 28 unchanged market/plots warnings, no new task warnings | [Clippy](evidence/clippy.txt) |
| `cargo test --test market_normalization -- --list` | 13 named cases, exceeding the >=4 gate | [listing](evidence/test-list.txt) |
| `cargo test --test market_normalization` | PASS, 13 passed, none failed/ignored/filtered | [tests](evidence/market-normalization.txt) |
| Normalizer and pure-core numeric/purity scan | PASS, no forbidden matches | [purity](evidence/purity.txt) |
| `git diff --check` | PASS | [diff](evidence/diff-check.txt) |

All required decimal, overflow, malformed-time and stable-tie assertions pass.
The verifier confirmed that reviewed source fingerprints remained unchanged
through the gates; see [source-sha256.txt](evidence/source-sha256.txt) and
[gates.json](evidence/gates.json). No permissions workaround, skipped gate or
assertion change was required. m00's recorded READY/PASS prerequisite was
confirmed before implementation. These results close m01-t01's normalization
criteria, without accepting the remaining m01 manifest/bar tasks or claiming
replicated execution guarantees.
