# m02-t02 implementation report

Implementation on the current working tree, 2026-11-25. Prerequisite m02-t01 report and independent review READY/verification PASS were confirmed. Independent reviewer READY and verifier PASS are recorded below.

Implemented pure `AppState::apply` on a staged cloned state: stateless request validation, Genesis, configured order limits and account/publisher validation, reservation, existing book transition, checked settlement, portfolio invariant checks and market trade reference updates commit as a single state replacement. External account starts at zero, has no reservations, may be negative, and participates in conservation. Buy reservation releases at its limit, preserving price improvement; sells reserve shares. Self-matches release both reservations without changing cash or position. Quote expiration has no external reservations; existing client GTC reservations remain. Rejected or overflowing committed requests return typed errors with unchanged economic state; their applied-index cursor advances. Session/dedup mutation and digest computation belong to m02-t03 and are not claimed here. The caller must enforce session sequencing until then.

Six integration tests cover reservations and price improvement, cash/share conservation, insufficient funds/position, limit rejection, quote/trade and external balances, GTC reservation survival after quote clear, authorization/trace regression, self-trades, and rollback on settlement overflow. The previously unexported faults and metrics remain untouched.

Observed implementation commands: `cargo fmt --check` PASS; `cargo check` PASS; `cargo clippy --all-targets` PASS with 28 existing market/plots warnings; `cargo test --test execution_accounting -- --list` six cases; `cargo test --test execution_accounting` six passed. Independent reviewer and verifier will provide final verdicts and durable logs. Clone-on-plan favors atomicity over throughput; optimizing it is future work.

Reviewer-directed remediation: deterministic committed rejections now advance the separate applied-index cursor while preserving the book, portfolio and market reference; invalid or repeated indexes are rejected before advancing. Added multi-counterparty fills, external bid/ask settlement, conservation and reservation checks. Final implementation gates rerun in order: `cargo fmt --check`, `cargo check`, `cargo clippy --all-targets`, `cargo test --test execution_accounting -- --list`, and `cargo test --test execution_accounting` all exit 0; eight listed and eight passed. Independent re-review returned READY and verification returned PASS.

## Independent review and verification

Reviewer **READY** after fixing committed-rejection cursor handling and expanding conservation coverage; see [review](evidence/review.md). Independent verifier **PASS** on the reviewed source; see [verification and raw logs](evidence/verification.md). Required gates passed, including eight accounting tests, eight matching regressions and the purity scan. Clippy reported 28 existing unrelated warnings and none in task code. Faults and metrics remain unexported empty placeholders.

Session mutation, state digests and actual GTC digest retention remain m02-t03 integration work; no replicated G1–G5 guarantee is claimed here.
