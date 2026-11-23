# m00-t03 execution report

Date: 2026-11-23. Base revision: `fb3f4d06138f195d62c8e1db3d27837c321a09dc` plus the task working-tree diff. Changes are uncommitted. Environment and file fingerprints: [revision.txt](evidence/revision.txt).

## Implementation

- Replaced unrestricted scaffold mutation and callback draining with the pure `RaftCore::step(Input) -> Ready` contract and `EffectCoordinator<C>`. The coordinator owns its core and exposes immutable inspection only. Election and replication algorithms remain m03 work; this task freezes their boundary rather than implementing a partial consensus engine.
- Froze log kinds (`Noop` or opaque canonical command bytes), hard state, logical Tick/Receive/Propose inputs, seed-bearing configuration, typed RPC messages, request identity and append-range correlation. No wire representation is selected; D-05 remains deferred to m06-t01.
- Persistence batches describe hard-state, truncation and append synchronization in that order. A nonzero token must increase strictly within an incarnation; only the currently issued token completes. Invalid, duplicate, premature and wrapped identities release nothing. Persistence failure permanently halts the coordinator.
- Effects drain in FIFO Ready order: persistence, sends, apply deliveries, responses, then logical timers. Completion-generated Ready batches append behind older actions. Ordinary inputs queue while persistence is pending or not yet issued. Polling one action at a time allows immediate synchronous completions without callback reentrancy overtaking older effects.
- Apply delivery validates a contiguous committed prefix, keeps separate queued/delivered/acknowledged cursors, permits one outstanding delivery, and accepts only its matching completion. Outcomes are application-produced. Client results require exact index, reply handle, proposal term and outcome evidence, current leadership and a current-term majority-synchronized commitment barrier. Step-down converts stale outcome replies to Retryable and reclaims abandoned evidence.
- Pinned `common::rng::DeterministicRng` to std-only SplitMix64 with exact seed initialization, wrapping arithmetic and rejection-sampled uniform integer ranges. Invalid intervals return `InvalidRange` without consuming state; inclusive full-width u64 sampling cannot overflow. The previous unpinned LCG sequence intentionally changes at this API freeze. Both core and future simulator use this exported implementation.
- `raft/{node,storage,transport}.rs` remain unexported. No dependencies or lockfile changes. The existing staged edits in `scripts/raft_controller/` were left untouched.

## Contract and prerequisite inspection

Read milestone README/TASK-MAP, this TASK/PLAN, m00-t02 REPORT, raft-design sections 4–7 and 9, and ADR 0001. The accepted policies specify a single persistence token, FIFO callback ordering, one in-flight application, current-term commitment and client success after matching outcome. The current implementation request authorizes completing this contract against the predecessor's implemented domain API. The predecessor report's historical independent-review/verification checkbox remains pending in that report; this task does not silently amend or accept m00-t02 or the milestone.

The PRNG constants and state transition were checked against [Vigna's public-domain reference](https://prng.di.unimi.it/splitmix.c). An independent Python integer reference and output are retained in [rng-reference.py](evidence/rng-reference.py) and [rng-reference.txt](evidence/rng-reference.txt). Golden fixtures pin four draws each for seeds 0, 1 and u64::MAX, plus rejection-sampling draw consumption.

## Verification

Exact commands, output and exits are in `evidence/`; [verify.py](evidence/verify.py) reruns the local sequence from the repository root. Each required gate ran in order.

| Command / inspection | Result | Evidence |
|---|---|---|
| `cargo fmt --check` | PASS, exit 0 | [fmt.txt](evidence/fmt.txt) |
| `cargo check` | PASS, no warnings, exit 0 | [check.txt](evidence/check.txt) |
| `cargo clippy --all-targets` | PASS, exit 0; 28 existing warnings in unchanged market/plotting files, none in task files | [clippy.txt](evidence/clippy.txt) |
| `cargo test --test raft_contracts -- --list` | 21 cases, exceeding the >=6 gate | [test-list.txt](evidence/test-list.txt), [test-count.txt](evidence/test-count.txt) |
| `cargo test --test raft_contracts` | PASS, 21 passed | [raft-contracts.txt](evidence/raft-contracts.txt) |
| Purity scan and reserved module inspection | PASS, no forbidden imports, async, clocks, entropy or floats | [purity.txt](evidence/purity.txt) |
| `cargo test --test contracts` | PASS, 15 passed | [contracts.txt](evidence/contracts.txt) |
| `cargo test --lib` | PASS on permitted retry, 29 passed; initial restricted run: 27 passed, two loopback permission failures | [lib.txt](evidence/lib.txt), [retry](evidence/independent-lib-unsandboxed.txt) |
| `git diff --check` | PASS | [diff-check.txt](evidence/diff-check.txt) |

The 21 contract cases cover withheld vote/append sends; wrong, duplicate and unissued tokens; persistence failure; monotonic token exhaustion; ordinary input FIFO; persistence and apply callback ordering; contiguous delayed delivery; wrong and duplicate Applied; no redelivery; premature/duplicate client success; exact outcome/handle/term correlation; step-down; committed-prefix validation; RPC correlation metadata; and PRNG vectors, invalid ranges, full-width and rejection sampling. A separate library lifecycle regression covers abandoned outcome reclamation before and after application completion.

Independent reviewer: **READY** after fixing outcome retention; see [review.txt](evidence/review.txt). Independent verifier: **PASS**, including final 21-test integration target and full library retry; see [independent-verification.md](evidence/independent-verification.md). Its restricted and retry outputs are retained separately under `evidence/independent-*`.

## Checklist and limits

All **5/5** PLAN checklist items are complete for this implementation. Required format, compile, lint, test-count, contract and purity gates pass. Independent review is **READY** and independent verification is **PASS**.

The coordinator trusts the core's commitment metadata and the adapter's truthful synchronization/application completions. These fixtures establish protocol ordering, not physical durability, correct majority calculation or G1–G5. Production backpressure, storage, transport, consensus algorithms and restart replay are owned by successor tasks. Queues remain in-memory and must be bounded by the outer owner's ingress policy.

## Dependency acceptance addendum — 2026-11-23

The historical m00-t02 acceptance gap recorded above is now closed by independent
READY after remediation and independent PASS; see the
[m00-t02 acceptance record](../m00-t02-domain/REPORT.md#acceptance-record--2026-11-23).
The current verification also reran all 21 Raft contract tests successfully.
The [milestone acceptance record](../../README.md#acceptance-record--2026-11-23)
accepts all three m00 tasks and satisfies m01-t01's prerequisite. Historical raw
review/verification artifacts are preserved; the limits on runtime claims remain.
