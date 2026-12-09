# Reproducible Demo Guide (`rromes`)

This guide reproduces the verified `m07-t01` correctness campaign (`F01–F16`), offline common-index digest verification, and `m07-t02` controlled baseline benchmarks (`B1–B4`).

> **Scope & Platform Note:** On macOS (`Darwin`), `F_FULLFSYNC` is labelled `durability_class = non-durable` (`g3_eligible = false`). Physical `G3` durability claims require a Linux reference host (`fdatasync` + verified drive write-cache). `F17` (snapshots) is deferred.

---

## 1. Prerequisites

Ensure `cargo` and `rustc` are on `PATH`:

```bash
export PATH="/opt/homebrew/bin:$HOME/.cargo/bin:$PATH"
cargo check
```

---

## 2. Run the Offline Common-Index Digest Checker (`m07-t01`)

Verify a valid 3-node digest history:

```bash
cargo run --bin check-digest-history -- \
  --input tests/fixtures/digest_history/valid_3node.jsonl \
  --output ./output/rromes_digest_valid.json
```

Verify that an equal final `Status` hash cannot hide an earlier divergence (exits nonzero with `verdict: "FAIL"` at index 2):

```bash
cargo run --bin check-digest-history -- \
  --input tests/fixtures/digest_history/equal_final_earlier_mismatch.jsonl \
  --output ./output/rromes_digest_fail.json || true
cat ./output/rromes_digest_fail.json
```

---

## 3. Run the Full Correctness Fault Campaign (`F01–F16`)

Execute all four evidence groups (`core`, `simulation`, `file`, `process`) and generate a SHA-256-indexed campaign manifest:

```bash
bash scripts/run_fault_campaign.sh --output ./output/rromes_demo_correctness
```

Expected output: `Fault campaign PASSED` with `campaign_manifest.json` recording `F01–F16` `PASS` and `F17` `DEFERRED`.

---

## 4. Run the Controlled Performance Baselines (`B1–B4`)

Execute all four baselines sharing the identical deterministic workload and account semantics:

```bash
bash scripts/run_benchmarks.sh --output ./output/rromes_demo_performance
cat ./output/rromes_demo_performance/benchmark_summary.json
```

---

## 5. Verify Artifact Manifest Integrity (`m07-t03`)

Validate the checked-in `m07-t03` evidence manifest and all referenced artifact SHA-256 checksums:

```bash
bash scripts/verify_artifacts.sh \
  --manifest docs/milestones/m07-evaluation/tasks/m07-t03-report/evidence/manifest.json
```
