//! shared-contract contract tests: shared command/outcome contracts.
//!
//! The golden byte vectors in this file are **authored directly from the
//! frozen v1 schema** documented in `src/execution/command.rs` (u16 schema
//! version, u64 ids/sequences, one-byte tags, big-endian fixed-width
//! integers, u32 length prefixes) — they were NOT produced by `encode()`.
//! They pin cross-system wire compatibility: any encoder change that alters
//! the byte layout fails here without touching the encoder itself.

use rromes::common::error::CommandError;
use rromes::common::{DeterministicRng, Price, Quantity};
use rromes::execution::command::{
    Genesis, GenesisAccount, MAX_REQUEST_SEQUENCE, MarketEvent, MarketEventBody, Quote, Request,
    SCHEMA_VERSION, SessionState, Side, SubmitOrder, Trade, dedupe_decision,
    rejection_for_decision,
};
use rromes::execution::{Command, DedupeDecision};
use rromes::execution::{OutcomeRecord, OutcomeResult, OutcomeStage, RejectionReason};

fn hex(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("valid hex"))
        .collect()
}

// --- golden vectors (schema-authored, not encoder-generated) ----------------

/// Schema: v1 envelope, client 1, seq 1, SubmitOrder(Buy, 100_000 ticks,
/// 100 lots) = `0001 | 0000000000000001 | 0000000000000001 | 03 01 |
/// 00000000000186A0 | 0000000000000064`.
const GOLDEN_SUBMIT_ORDER: &str =
    "000100000000000000010000000000000001030100000000000186a00000000000000064";

/// Schema: v1, client 100, seq 1, MarketEvent/Quote(trace 1, ts
/// 1_700_000_000_000_000_000, bid 100_000x50, ask 101_000x60).
const GOLDEN_QUOTE: &str = "00010000000000000064000000000000000102000000000000000117979cfe362a00000100000000000186a000000000000000320000000000018a88000000000000003c";

/// Schema: v1, client 100, seq 2, MarketEvent/Trade(trace 2, ts
/// 1_700_000_000_001_000_000, px 100_500, qty 25).
const GOLDEN_TRADE: &str = "00010000000000000064000000000000000202000000000000000217979cfe363942400200000000000188940000000000000019";

/// Schema: v1, client 0, seq 0, Genesis(SPY, scale -4, 2 accounts,
/// publisher 99, external 98, max_price/max_quantity 1e12).
const GOLDEN_GENESIS: &str = "0001000000000000000000000000000000000100000003535059fc000000020000000000000001000000003b9aca0000000000000001f400000000000000020000000077359400000000000000000000000000000000630000000000000062000000e8d4a51000000000e8d4a51000";

/// Schema-authored: v1, client 7, offered seq 3, Apply=02, duplicate=00,
/// Rejected=02, KeyConflict=0e. No expected bytes come from the codec.
const GOLDEN_KEY_CONFLICT: &str = "0001000000000000000700000000000000030200020e";

#[test]
fn golden_key_conflict_outcome_is_exact_and_not_cacheable() {
    let bytes = hex(GOLDEN_KEY_CONFLICT);
    let outcome = OutcomeRecord::new(
        7,
        3,
        OutcomeStage::Apply,
        false,
        OutcomeResult::Rejected(RejectionReason::KeyConflict),
    )
    .unwrap();
    assert_eq!(OutcomeRecord::decode(&bytes).unwrap(), outcome);
    assert_eq!(outcome.encode().unwrap(), bytes);
    assert!(!outcome.is_cacheable());
}

#[test]
fn outcome_codec_rejects_tags_truncation_trailing_and_version() {
    let bytes = hex(GOLDEN_KEY_CONFLICT);
    for length in 0..bytes.len() {
        assert!(matches!(
            OutcomeRecord::decode(&bytes[..length]),
            Err(CommandError::Truncated { .. })
        ));
    }
    for (offset, tag) in [(18, 3), (19, 2), (20, 0), (21, 0xff)] {
        let mut bad = bytes.clone();
        bad[offset] = tag;
        assert_eq!(
            OutcomeRecord::decode(&bad),
            Err(CommandError::UnknownOutcomeTag { tag, offset })
        );
    }
    let mut trailing = bytes.clone();
    trailing.push(0);
    assert_eq!(
        OutcomeRecord::decode(&trailing),
        Err(CommandError::TrailingBytes(1))
    );
    let mut unsupported = bytes;
    unsupported[1] = 2;
    assert_eq!(
        OutcomeRecord::decode(&unsupported),
        Err(CommandError::UnsupportedSchema(2))
    );
}

#[test]
fn outcome_cacheability_matches_execution_and_sequence_rejection_rules() {
    for reason in [
        RejectionReason::KeyConflict,
        RejectionReason::StaleSequence,
        RejectionReason::SequenceGap,
        RejectionReason::SequenceExhausted,
    ] {
        let outcome = OutcomeRecord::new(
            7,
            3,
            OutcomeStage::Apply,
            false,
            OutcomeResult::Rejected(reason),
        )
        .unwrap();
        assert!(!outcome.is_cacheable());
        assert_eq!(
            OutcomeRecord::decode(&outcome.encode().unwrap()).unwrap(),
            outcome
        );
        assert!(
            OutcomeRecord::new(
                7,
                3,
                OutcomeStage::Apply,
                true,
                OutcomeResult::Rejected(reason)
            )
            .is_err()
        );
    }
    for reason in [
        RejectionReason::Malformed,
        RejectionReason::UnsupportedSchema,
        RejectionReason::InvalidQuantity,
        RejectionReason::InvalidPrice,
        RejectionReason::CrossedQuote,
        RejectionReason::NotInitialized,
        RejectionReason::AlreadyInitialized,
        RejectionReason::UnknownAccount,
        RejectionReason::Unauthorized,
        RejectionReason::InsufficientCash,
        RejectionReason::InsufficientPosition,
        RejectionReason::MarketSequenceRegression,
        RejectionReason::ArithmeticOverflow,
    ] {
        for (stage, duplicate, cacheable) in [
            (OutcomeStage::Admission, false, false),
            (OutcomeStage::Apply, false, true),
            (OutcomeStage::Apply, true, false),
        ] {
            let outcome =
                OutcomeRecord::new(7, 3, stage, duplicate, OutcomeResult::Rejected(reason))
                    .unwrap();
            assert_eq!(outcome.is_cacheable(), cacheable);
            assert_eq!(
                OutcomeRecord::decode(&outcome.encode().unwrap()).unwrap(),
                outcome
            );
        }
    }
    let accepted =
        OutcomeRecord::new(7, 3, OutcomeStage::Apply, false, OutcomeResult::Accepted).unwrap();
    assert!(accepted.is_cacheable());
    assert_eq!(
        accepted.encode().unwrap(),
        hex("000100000000000000070000000000000003020001")
    );
    let replay = OutcomeRecord {
        duplicate: true,
        ..accepted
    };
    assert!(!replay.is_cacheable());
    assert_eq!(
        OutcomeRecord::decode(&replay.encode().unwrap()).unwrap(),
        replay
    );
}

#[test]
fn outcome_inconsistent_stages_and_mutated_records_fail_validation() {
    for (stage, duplicate, result) in [
        (OutcomeStage::Admission, false, OutcomeResult::Accepted),
        (
            OutcomeStage::Admission,
            true,
            OutcomeResult::Rejected(RejectionReason::Malformed),
        ),
        (
            OutcomeStage::Apply,
            true,
            OutcomeResult::Rejected(RejectionReason::KeyConflict),
        ),
    ] {
        let record = OutcomeRecord {
            client_id: 7,
            request_sequence: 3,
            stage,
            duplicate,
            result,
        };
        assert_eq!(record.encode(), Err(CommandError::InvalidOutcomeRecord));
        assert!(!record.is_cacheable());
    }
    let mut admission_success = hex("000100000000000000070000000000000003020001");
    admission_success[18] = 1;
    assert_eq!(
        OutcomeRecord::decode(&admission_success),
        Err(CommandError::InvalidOutcomeRecord)
    );
}

#[test]
fn outcome_exhaustion_preserves_full_width_offered_sequence() {
    let exhausted = OutcomeRecord::new(
        u64::MAX,
        u64::MAX,
        OutcomeStage::Apply,
        false,
        OutcomeResult::Rejected(RejectionReason::SequenceExhausted),
    )
    .unwrap();
    assert_eq!(
        exhausted.encode().unwrap(),
        hex("0001ffffffffffffffffffffffffffffffff02000211")
    );
    assert_eq!(
        OutcomeRecord::decode(&exhausted.encode().unwrap()).unwrap(),
        exhausted
    );
    assert!(!exhausted.is_cacheable());
    assert_eq!(
        OutcomeRecord::new(
            7,
            MAX_REQUEST_SEQUENCE + 1,
            OutcomeStage::Apply,
            false,
            OutcomeResult::Accepted
        ),
        Err(CommandError::InvalidOutcomeRecord)
    );
}

#[test]
fn digest_record_preserves_wide_metadata_and_orders_components() {
    use rromes::common::DigestRecord;
    let make = |components| {
        DigestRecord::new(1, u64::MAX, 4, u64::MAX, [1; 32], [2; 32], components).unwrap()
    };
    let first = make(vec![("orders".into(), [3; 32]), ("book".into(), [4; 32])]);
    let second = make(vec![("book".into(), [4; 32]), ("orders".into(), [3; 32])]);
    assert_eq!(first, second);
    assert_eq!(first.term, u64::MAX);
    assert_eq!(first.node_id, u64::MAX);
    assert_eq!(
        first
            .component_digests
            .keys()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        vec!["book", "orders"]
    );
    assert_eq!(
        DigestRecord::new(
            1,
            1,
            1,
            1,
            [1; 32],
            [2; 32],
            vec![("book".into(), [1; 32]), ("book".into(), [2; 32])]
        ),
        Err(CommandError::DuplicateDigestComponent)
    );
}

#[test]
fn digest_empty_prefix_rejects_contradictory_state_but_allows_provenance() {
    use rromes::common::DigestRecord;
    assert!(DigestRecord::EMPTY_PREFIX.is_empty_prefix());
    let empty = DigestRecord::new(0, 0, 123, u64::MAX, [0; 32], [0; 32], vec![]).unwrap();
    assert!(empty.is_empty_prefix());
    for (term, log, state, components) in [
        (1, [0; 32], [0; 32], vec![]),
        (0, [1; 32], [0; 32], vec![]),
        (0, [0; 32], [1; 32], vec![]),
        (0, [0; 32], [0; 32], vec![("book".into(), [0; 32])]),
    ] {
        assert_eq!(
            DigestRecord::new(0, term, 0, 0, log, state, components),
            Err(CommandError::InvalidEmptyPrefix)
        );
    }
    assert!(
        !DigestRecord {
            state_digest: [1; 32],
            ..empty
        }
        .is_empty_prefix()
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use rromes::common::types::sha256;

    // --- golden vector decode (cross-system wire compatibility) ------------

    #[test]
    fn golden_submit_order_vector_matches_schema() {
        let bytes = hex(GOLDEN_SUBMIT_ORDER);
        let decoded = Request::decode(&bytes).expect("golden vector must decode");
        assert_eq!(decoded.schema_version, SCHEMA_VERSION);
        assert_eq!(decoded.client_id, 1);
        assert_eq!(decoded.request_sequence, 1);
        assert_eq!(
            decoded.command,
            Command::SubmitOrder(SubmitOrder {
                side: Side::Buy,
                limit_px: 100_000,
                qty: 100,
            })
        );
        // The encoder must reproduce the exact schema-authored bytes.
        assert_eq!(decoded.encode(), bytes);
    }

    #[test]
    fn golden_quote_vector_matches_schema() {
        let bytes = hex(GOLDEN_QUOTE);
        let decoded = Request::decode(&bytes).expect("golden vector must decode");
        assert_eq!(
            decoded.command,
            Command::MarketEvent(MarketEvent {
                trace_seq: 1,
                event_ts_ns: 1_700_000_000_000_000_000,
                body: MarketEventBody::Quote(Quote {
                    bid_px: 100_000,
                    bid_qty: 50,
                    ask_px: 101_000,
                    ask_qty: 60,
                }),
            })
        );
        assert_eq!(decoded.encode(), bytes);
    }

    #[test]
    fn golden_trade_vector_matches_schema() {
        let bytes = hex(GOLDEN_TRADE);
        let decoded = Request::decode(&bytes).expect("golden vector must decode");
        assert_eq!(
            decoded.command,
            Command::MarketEvent(MarketEvent {
                trace_seq: 2,
                event_ts_ns: 1_700_000_000_001_000_000,
                body: MarketEventBody::Trade(Trade {
                    px: 100_500,
                    qty: 25,
                }),
            })
        );
        assert_eq!(decoded.encode(), bytes);
    }

    #[test]
    fn golden_genesis_vector_matches_schema() {
        let bytes = hex(GOLDEN_GENESIS);
        let decoded = Request::decode(&bytes).expect("golden vector must decode");
        assert_eq!(
            decoded.command,
            Command::Genesis(Genesis {
                instrument: b"SPY".to_vec(),
                price_scale_exp: -4,
                accounts: vec![
                    GenesisAccount {
                        client_id: 1,
                        cash: 1_000_000_000,
                        position: 500,
                    },
                    GenesisAccount {
                        client_id: 2,
                        cash: 2_000_000_000,
                        position: 0,
                    },
                ],
                market_publisher: 99,
                external_account: 98,
                max_price: 1_000_000_000_000,
                max_quantity: 1_000_000_000_000,
            })
        );
        assert_eq!(decoded.encode(), bytes);
    }

    // --- newtype bounds ------------------------------------------------------

    #[test]
    fn price_rejects_out_of_window_values() {
        assert_eq!(Price::new(1).unwrap().get(), 1);
        assert_eq!(
            Price::new(1_000_000_000_000).unwrap().get(),
            1_000_000_000_000
        );
        assert!(matches!(
            Price::new(0),
            Err(CommandError::OutOfBounds { .. })
        ));
        assert!(matches!(
            Price::new(-1),
            Err(CommandError::OutOfBounds { .. })
        ));
        assert!(matches!(
            Price::new(1_000_000_000_001),
            Err(CommandError::OutOfBounds { .. })
        ));
    }

    #[test]
    fn quantity_rejects_out_of_window_values() {
        assert_eq!(Quantity::new(1).unwrap().get(), 1);
        assert_eq!(
            Quantity::new(1_000_000_000_000).unwrap().get(),
            1_000_000_000_000
        );
        assert!(matches!(
            Quantity::new(0),
            Err(CommandError::OutOfBounds { .. })
        ));
        assert!(matches!(
            Quantity::new(-1),
            Err(CommandError::OutOfBounds { .. })
        ));
        assert!(matches!(
            Quantity::new(1_000_000_000_001),
            Err(CommandError::OutOfBounds { .. })
        ));
    }

    // --- deterministic PRNG ----------------------------------------------------

    #[test]
    fn deterministic_rng_is_reproducible_and_seed_sensitive() {
        let mut a = DeterministicRng::new(42);
        let mut b = DeterministicRng::new(42);
        let mut c = DeterministicRng::new(43);
        for _ in 0..10 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
        let (a1, b1) = (a.next_u64(), c.next_u64());
        assert_ne!(a1, b1);
    }

    // --- canonical roundtrip ---------------------------------------------------

    #[test]
    fn submit_order_roundtrip_is_canonical() {
        let request = Request::new(
            SCHEMA_VERSION,
            1,
            1,
            Command::SubmitOrder(SubmitOrder {
                side: Side::Sell,
                limit_px: 471_0012,
                qty: 3,
            }),
        )
        .unwrap();
        let encoded = request.encode();
        let decoded = Request::decode(&encoded).unwrap();
        assert_eq!(decoded, request);
        assert_eq!(decoded.encode(), encoded);
    }

    // --- envelope failure modes ------------------------------------------------

    #[test]
    fn decoder_rejects_unsupported_version_unknown_tag_and_truncated() {
        // Unsupported schema version.
        let mut v2 = hex("0002");
        v2.extend_from_slice(&[0u8; 17]);
        assert!(matches!(
            Request::decode(&v2),
            Err(CommandError::UnsupportedSchema(2))
        ));

        // Unknown command tag at a known offset.
        let mut tag = hex("0001");
        tag.extend_from_slice(&1u64.to_be_bytes());
        tag.extend_from_slice(&1u64.to_be_bytes());
        tag.push(0xFF);
        assert!(matches!(
            Request::decode(&tag),
            Err(CommandError::UnknownCommandTag(0xFF, 18))
        ));

        // Truncated mid-client_id.
        assert!(matches!(
            Request::decode(&hex("000100")),
            Err(CommandError::Truncated { .. })
        ));
    }

    #[test]
    fn decoder_rejects_trailing_bytes() {
        let mut bytes = hex(GOLDEN_SUBMIT_ORDER);
        bytes.push(0x00);
        assert!(matches!(
            Request::decode(&bytes),
            Err(CommandError::TrailingBytes(1))
        ));
        bytes.extend_from_slice(&[0xDE, 0xAD]);
        assert!(matches!(
            Request::decode(&bytes),
            Err(CommandError::TrailingBytes(3))
        ));
    }

    #[test]
    fn decoder_rejects_oversized_genesis_account_count_and_instrument() {
        // Schema-authored: Genesis with accounts_count = 65 (> bound 64),
        // terminated before any account bytes so the count is the first
        // violation the decoder reaches.
        let oversized_count = hex("0001000000000000000000000000000000000100000003535059fc00000041");
        assert!(matches!(
            Request::decode(&oversized_count),
            Err(CommandError::GenesisAccountsLengthExceeded(65, 64))
        ));

        // Schema-authored: Genesis with a u32 instrument length of 33
        // (> bound 32) and 33 payload bytes present, so the rejection is a
        // length violation, not truncation.
        let oversized_instrument = hex(
            "0001000000000000000100000000000000010100000021535059000000000000000000000000000000000000000000000000000000000000",
        );
        assert!(matches!(
            Request::decode(&oversized_instrument),
            Err(CommandError::InstrumentTooLong(33, 32))
        ));
    }

    // --- §4 deduplication: KeyConflict / sequences / exhaustion ---------------

    #[test]
    fn equal_key_different_payload_is_key_conflict_not_cached() {
        let first = Request::new(
            SCHEMA_VERSION,
            7,
            3,
            Command::SubmitOrder(SubmitOrder {
                side: Side::Buy,
                limit_px: 1_000,
                qty: 5,
            }),
        )
        .unwrap();
        // A byte-different payload under the same (client_id, request_sequence).
        let impostor = Request::new(
            SCHEMA_VERSION,
            7,
            3,
            Command::SubmitOrder(SubmitOrder {
                side: Side::Buy,
                limit_px: 1_001,
                qty: 5,
            }),
        )
        .unwrap();
        assert_ne!(first.payload_digest(), impostor.payload_digest());

        // Session row as left by the first (executed) submission.
        let session = SessionState {
            last_seq: 3,
            payload_digest: first.payload_digest(),
        };

        let decision = dedupe_decision(&session, 3, &impostor.payload_digest());
        assert_eq!(decision, DedupeDecision::RejectedKeyConflict);
        let err = rejection_for_decision(decision, 7, 3, &session).unwrap();
        assert!(matches!(
            err,
            CommandError::KeyConflict {
                client_id: 7,
                request_sequence: 3
            }
        ));

        // Not cached: the stored digest is unchanged, so the *original*
        // retry still matches its cached outcome.
        assert_eq!(session.payload_digest, first.payload_digest());
        assert_eq!(
            dedupe_decision(&session, 3, &first.payload_digest()),
            DedupeDecision::DuplicateCached
        );
    }

    #[test]
    fn sequence_gap_stale_and_duplicate_last_decisions() {
        let session = SessionState {
            last_seq: 5,
            payload_digest: [9u8; 32],
        };
        assert_eq!(
            dedupe_decision(&session, 6, &[0u8; 32]),
            DedupeDecision::Execute
        );
        assert_eq!(
            dedupe_decision(&session, 7, &[0u8; 32]),
            DedupeDecision::RejectedSequenceGap
        );
        let err =
            rejection_for_decision(DedupeDecision::RejectedSequenceGap, 1, 7, &session).unwrap();
        assert!(matches!(
            err,
            CommandError::SequenceGap {
                offered: 7,
                expected: 6
            }
        ));
        assert_eq!(
            dedupe_decision(&session, 4, &[9u8; 32]),
            DedupeDecision::RejectedStaleSequence
        );
        assert!(matches!(
            rejection_for_decision(DedupeDecision::RejectedStaleSequence, 1, 4, &session).unwrap(),
            CommandError::StaleSequence {
                offered: 4,
                committed: 5
            }
        ));
        // Duplicate-last with equal digest is the cached replay, not a
        // re-execution and not a KeyConflict.
        assert_eq!(
            dedupe_decision(&session, 5, &[9u8; 32]),
            DedupeDecision::DuplicateCached
        );
    }

    #[test]
    fn sequence_arithmetic_exhaustion_rejects_without_wrap() {
        // next_sequence at i64::MAX must not wrap or overflow.
        let exhausted = SessionState {
            last_seq: MAX_REQUEST_SEQUENCE,
            payload_digest: [0u8; 32],
        };
        assert!(matches!(
            exhausted.next_sequence(),
            Err(CommandError::SequenceExhausted(MAX_REQUEST_SEQUENCE))
        ));

        // The initial session advances normally.
        assert_eq!(SessionState::INITIAL.next_sequence(), Ok(1));

        // At the bound there is no legal next sequence: any offered
        // sequence is rejected, and the mapped error is exhaustion, not a
        // bogus SequenceGap expecting a wrapped value.
        assert_eq!(
            dedupe_decision(&exhausted, u64::MAX, &[0u8; 32]),
            DedupeDecision::RejectedSequenceGap
        );
        assert!(matches!(
            rejection_for_decision(DedupeDecision::RejectedSequenceGap, 1, u64::MAX, &exhausted)
                .unwrap(),
            CommandError::SequenceExhausted(MAX_REQUEST_SEQUENCE)
        ));
    }

    #[test]
    fn payload_digest_is_sha256_of_canonical_bytes() {
        let bytes = hex(GOLDEN_SUBMIT_ORDER);
        let decoded = Request::decode(&bytes).unwrap();
        assert_eq!(decoded.payload_digest(), sha256(&bytes));
        // Independent reference: SHA-256 of the golden vector bytes.
        let reference: [u8; 32] = [
            0xcc, 0x40, 0xba, 0x4b, 0x1f, 0x9d, 0x83, 0x2c, 0x6e, 0xd0, 0x59, 0x3a, 0xfb, 0xfe,
            0x21, 0x64, 0xf7, 0xe1, 0xbb, 0x28, 0x15, 0xd1, 0x78, 0x85, 0x28, 0x36, 0x78, 0x9b,
            0x63, 0xb8, 0xfb, 0xc7,
        ];
        assert_eq!(decoded.payload_digest(), reference);
    }
}
