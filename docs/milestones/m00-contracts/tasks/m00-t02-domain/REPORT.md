# m00-t02 execution report — Domain Contracts & Codec Fixtures

Status: **Accepted — 2026-11-23, independent reviewer READY and verifier PASS.**

Initial implementation date: 2026-11-19. Revision: `fbedbea` (plus working-tree changes from m00-t02).

## Summary of changes

1. **`src/common/error.rs`** — added `CommandError::KeyConflict { client_id, request_sequence }` (execution-model §4 row 3); documented the multi-field variants `CrossedQuote`, `SequenceGap`, `StaleSequence` and `ExecutionError`.
2. **`src/execution/command.rs`** — implemented the pure §4 deduplication contract that the codec docs already advertised:
   - `MAX_REQUEST_SEQUENCE: u64 = i64::MAX` (typed no-wrap bound, ADR 0001).
   - `SessionState { last_seq, payload_digest }` with `INITIAL` and checked `next_sequence()` that rejects `SequenceExhausted` instead of wrapping.
   - `DedupeDecision` five-way enum + `dedupe_decision()` (pure, no state) and `rejection_for_decision()` mapping rejection rows to exact `CommandError`s. A session at the bound maps its gap row to `SequenceExhausted`, never to a wrapped expectation.
   - Removed the dead `AdmissionOk` type alias.
3. **Module export boundaries (per task):**
   - `src/common/mod.rs`: `pub mod config;` removed (reserved for m06-t01; file kept, unexported).
   - `src/execution/mod.rs`: `faults`, `metrics`, `validation` stub modules unexported (files kept, land in m02/m04); re-exports now `Command`, `Outcome`, `DedupeDecision`, `MAX_REQUEST_SEQUENCE`, `SessionState`, `dedupe_decision`, `rejection_for_decision`.
   - `src/lib.rs`: restored `#![warn(missing_docs)]` and the baseline re-exports `market::alpaca::{fetch_stock_bars, fetch_stock_quotes}` + `market::alpaca::models::*`.
4. **`tests/contracts.rs`** — rewritten to 15 tests, including:
   - **Schema-authored golden byte vectors** (authored by hand from the frozen v1 schema tables in `command.rs` via independent Python `struct` packing, not from `encode()`): `SubmitOrder`, `Quote`, `Trade`, `Genesis`. Each asserts decode-to-expected-value AND encoder reproduction of the exact golden bytes.
   - Golden SubmitOrder `payload_digest` cross-checked against an independent SHA-256 reference (`cc40ba4b…fb c7`).
   - **KeyConflict fixture**: equal `(client_id, request_sequence)` with differing canonical payload → `DedupeDecision::RejectedKeyConflict` → `CommandError::KeyConflict`, and proves the rejection is *not cached*: stored digest unchanged, original retry still `DuplicateCached`.
   - **Sequence arithmetic exhaustion**: `next_sequence()` at `i64::MAX` → `SequenceExhausted` (no wrap); at-bound gap row maps to `SequenceExhausted`, not a wrapped `SequenceGap`; `INITIAL.next_sequence() == Ok(1)`.
   - **Trailing bytes**: `TrailingBytes(1)` and `TrailingBytes(3)` on golden-vector-plus-junk inputs.
   - Supporting: bounds (`Price`/`Quantity` at 0, -1, max+1), unsupported version, unknown tag, truncation, oversized account count (65 > 64) and instrument length (33 > 32), seed-sensitive deterministic PRNG, canonical roundtrip.
5. **Doc-only fixes** required by the restored `#![warn(missing_docs)]` (crate was warning-free before the restore): module-level docs for `src/args.rs`, `src/utils.rs`, function/field docs in `src/args.rs`, `src/utils.rs`, `src/market/error.rs`. No behavioral changes.

## Commands executed (all in repo root)

| Command | Exit | Verdict |
|---|---|---|
| `cargo fmt --check` | 0 | PASS (`evidence/fmt_check.txt` empty) |
| `cargo check` | 0 | PASS, zero warnings (`evidence/check.txt`) |
| `cargo clippy --all-targets` | 0 | PASS for all task-owned files; 28 pre-existing warnings live only in untouched `src/plots/`, `src/market/`, `src/raft/` code (baseline `fbedbea` had the same) |
| `cargo test --test contracts -- --list \| grep -c ': test$'` | — | **15** ≥ 6 gate |
| `cargo test --test contracts` | 0 | **15 passed, 0 failed** (`evidence/test_contracts_output.txt`) |
| `cargo test --lib` | 0 | 37 passed (no regression in lib unit tests) |
| `cargo test --test raft_contracts` | 0 | 3 passed (m00-t03 target unaffected by export changes) |
| `cargo test --test market_download` | 0 | 1 passed (loopback socket available in this environment) |
| purity grep `tokio|std::net|std::fs|SystemTime|Utc::now|f32|f64` in `src/raft src/execution` | 1 (no match) | PASS (`evidence/purity_check.txt`) |

Environment: `cargo` at `/usr/local/bin/cargo` (this sandbox); macOS host. No network/loopback blocks encountered.

## Checklist status

- [x] Confirm predecessor evidence and relevant contract (execution-model §2–4, §6, §9; ADR 0001; audit1 findings used as the gap list).
- [x] Implement shared command and outcome contracts: newtype bounds reject invalid ticks/lots; versioned envelope round-trips canonically; same-key/different-payload has a defined `KeyConflict` outcome.
- [x] Adverse fixtures: 15 listed cases incl. schema-authored golden vectors, unknown version/tag, truncated/trailing, oversized count/length, invalid bounds, sequence exhaustion, KeyConflict-without-cache.
- [x] Validation commands executed; revision and outputs recorded in `evidence/`.
- [x] Reviewer READY + independent verifier PASS — obtained on the remediated implementation, 2026-11-23; see acceptance record below.

## Deviations and rationale

- The §4 dedup logic (`dedupe_decision`, `SessionState`, `rejection_for_decision`) was documented in `command.rs` but not implemented; without it the required `KeyConflict`/exhaustion fixtures had no target. Added as pure, stateless functions per the guardrails (caller owns the session table; m02-t03 implements the mutation itself).
- `MAX_REQUEST_SEQUENCE = i64::MAX` freezes the exhaustion bound at the ADR level ("typed no-wrap rejection") where the spec gives no smaller number. It is a named constant, so a later owner decision can re-pin it without codec changes.
- `AdmissionOk` (a `pub type AdmissionOk = bool` self-described as "never occurs in v1") deleted as dead contract surface.

## Residual risks / follow-up

- Session-table mutation (storing executed outcomes, building `D_sessions`) is m02-t03; these fixtures pin the decision logic only.
- `src/execution/{faults,metrics,validation}.rs` and `src/common/config.rs` remain on disk as unexported stubs for their owning milestones.
- Golden vectors pin the wire format: any later schema bump must update both the codec docs and these vectors in the same change.

## Independent-review remediation — 2026-11-23

The independent reviewer returned NEEDS REVISION on the implementation at
`4371783834106db033824f09bc1df047757b6cee`. This implementer pass resolves the
three bounded findings; final independent READY/PASS remain pending re-review.

1. `DigestRecord` now carries `u64` term and node identity, matching architecture
   §8.5 and the Raft contracts. `component_digests` is a `BTreeMap<String,
   [u8; 32]>`, with a pinned lexicographic UTF-8 component-name byte order;
   constructor input order cannot affect the representation. Repeated names
   return `DuplicateDigestComponent`, including when their hashes differ.
2. The empty-state policy requires index/term zero, both aggregate hashes zero,
   and no component hashes. Node/incarnation provenance may vary. Constructor,
   predicate and error documentation now agree, and contradictory state hashes
   are rejected rather than mislabeled empty.
3. Implemented the previously advertised `OutcomeRecord` and documented its
   complete v1 schema in `execution/command.rs`: BE u16 version, u64 client and
   offered sequence, stage byte, duplicate byte, result byte, plus one rejection
   reason byte only for Rejected. KeyConflict's exact client and sequence are
   the record key. Admission cannot accept or replay results; duplicate flags
   must be 0/1; key/sequence failures cannot claim cached replay. Only new
   apply-stage execution results are cacheable. The codec rejects unsupported
   versions, tags, truncation, trailing bytes and inconsistent combinations.
   The status codec encodes stable reason codes, not diagnostic strings; no
   implicit conversion from the existing detailed internal `Outcome` is added.
   Fills, matching and session-table mutation remain successor work.

Added seven contract fixtures (22 total), including schema-authored KeyConflict
and Accepted outcome vectors, full-width exhaustion-key preservation, every
rejection reason's roundtrip/cacheability, malformed outcome framing, wide
digest metadata, component ordering/duplicate rejection, and strict empty-state
validation. Existing command golden vectors and economic/dedupe fixtures remain
unchanged. No dependency, lockfile, market or controller edits were needed.

Observed implementer commands on the remediated bytes:

| Command | Result |
|---|---|
| `cargo fmt --check` | exit 0 |
| `cargo check` | exit 0, no warnings |
| `cargo clippy --all-targets` | exit 0; 28 existing market/plots warnings, no task-file warnings |
| `cargo test --test contracts` | exit 0; 22 passed |
| `cargo doc --no-deps` | exit 0, no broken-link warnings |
| `cargo test --test raft_contracts` | exit 0; 21 passed |
| `cargo test --lib` | restricted run: 27 passed, two unchanged market HTTP fixtures blocked by loopback `PermissionDenied` |
| required purity grep in `src/raft src/execution` | exit 1, no matches |
| `git diff --check` | exit 0 |

These are implementer observations, not an independent verification verdict.
The verifier owns durable raw logs and any permitted library-suite retry.

## Acceptance record — 2026-11-23

**Accepted** under the project user's instruction to complete independent review,
resolve required findings, independently verify and record acceptance. Reviewed
revision: `4371783834106db033824f09bc1df047757b6cee` plus the five-file source/test
remediation diff. Exact final source fingerprints are retained in
[evidence/independent-source-sha256.txt](evidence/independent-source-sha256.txt).
The earlier command results above are historical; the following independent run
is the acceptance evidence for the final implementation.

- Independent `raft-reviewer`: **READY**, with all three initial findings resolved
  and no remaining actionable findings. The attributed original and final review
  are retained in [evidence/independent-review.md](evidence/independent-review.md).
- Independent `raft-verifier`: **PASS**; see
  [evidence/independent-verification.md](evidence/independent-verification.md).
- All **5/5** PLAN items are complete. Required commands ran in order on the
  reviewed source; no skipped gates or zero-test filters are counted as passes.

| Command / check | Final independent result | Raw output |
|---|---|---|
| `cargo fmt --check` | PASS, exit 0 | [fmt](evidence/independent-fmt.txt) |
| `cargo check` | PASS, exit 0, no warnings | [check](evidence/independent-check.txt) |
| `cargo clippy --all-targets` | PASS, exit 0; 28 existing market/plots warnings, zero new task warnings | [clippy](evidence/independent-clippy.txt) |
| `cargo test --test contracts -- --list` | 22 named cases, exceeding the >=6 gate | [listing](evidence/independent-list.txt) |
| `cargo test --test contracts` | PASS, 22 passed | [contracts](evidence/independent-contracts.txt) |
| `cargo test --lib` | PASS on permitted retry, 29 passed; original restricted run retained (27 passed, two loopback PermissionDenied failures) | [restricted](evidence/independent-lib.txt), [retry](evidence/independent-lib-unsandboxed.txt) |
| Purity grep in `src/raft src/execution` | PASS, exit 1 means no forbidden matches | [purity](evidence/independent-purity.txt) |
| `cargo test --test raft_contracts` | PASS, 21 passed | [Raft regression](evidence/independent-raft-contracts.txt) |
| `cargo doc --no-deps --lib` | PASS, no broken-link warnings | [docs](evidence/independent-doc.txt) |

This acceptance closes the missing m00-t02 review/verification gate. m00-t01's
existing documentation READY/PASS and m00-t03's existing READY/PASS remain valid;
the current Raft regression run confirms the shared-contract changes do not break
its tests. The milestone acceptance record in [README](../../README.md) now
unblocks m01-t01. No G1–G5 runtime guarantee, matching engine, replicated session
mutation or physical durability is accepted by these contract-only results.
