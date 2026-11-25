//! Independent canonical byte/hash fixtures and composed application sessions.
use rromes::common::CommandError;
use rromes::execution::{
    command::{Command, Genesis, GenesisAccount, Request, SCHEMA_VERSION, Side, SubmitOrder},
    digest::state_digests,
    state::AppState,
    validation::ApplyError,
};
fn hex(s: &str) -> Vec<u8> {
    s.as_bytes()
        .as_chunks::<2>()
        .0
        .iter()
        .map(|v| u8::from_str_radix(std::str::from_utf8(v).unwrap(), 16).unwrap())
        .collect()
}
fn request(client: u64, seq: u64, command: Command) -> Request {
    Request::new(SCHEMA_VERSION, client, seq, command).unwrap()
}
fn genesis() -> Request {
    request(
        0,
        1,
        Command::Genesis(Genesis {
            instrument: b"X".to_vec(),
            price_scale_exp: -4,
            accounts: vec![GenesisAccount {
                client_id: 1,
                cash: 1000,
                position: 10,
            }],
            market_publisher: 99,
            external_account: 98,
            max_price: 1000,
            max_quantity: 1000,
        }),
    )
}
fn order(seq: u64, qty: i64) -> Request {
    request(
        1,
        seq,
        Command::SubmitOrder(SubmitOrder {
            side: Side::Buy,
            limit_px: 10,
            qty,
        }),
    )
}
#[test]
fn empty_prefix_bytes_and_independent_sha256_vectors() {
    let actual = state_digests(&AppState::new()).unwrap();
    assert_eq!(
        actual.encodings,
        [
            vec![0; 4],
            vec![0; 4],
            vec![0; 4],
            vec![0; 4],
            vec![0; 4],
            vec![0; 11]
        ]
    );
    let expected = [
        "ff819beedba49e9e64b461cbe728e03ddf3eab22c6b7b1b8e13e061da5229e93",
        "3875804a3689ff6096f5864ddd9e294d5e462c5a376fe0e9c89a13d75af96f48",
        "db9793c27ba3c373a361bc8540a732bde258c04867bf192e7d910db091e80ceb",
        "09260e30a2a64a66512179c053d82399ee744ac2b618b1c4f8ebaae83379f47c",
        "fd1daa997ced813f6919367747f7c5a183d5a820d3e666acd1a7981fe20623be",
        "d08727ea8513ecc952723750e5c8dc3bdc47ccb65fa036c18dc38081541d5e5c",
    ];
    for (hash, expected) in actual.components.iter().zip(expected) {
        assert_eq!(hash.as_slice(), hex(expected));
    }
}
#[test]
fn duplicate_conflict_stale_gap_and_rejected_outcome_cache() {
    let mut s = AppState::new();
    s.apply(1, &genesis()).unwrap();
    let a = order(1, 5);
    let first = s.apply(2, &a).unwrap();
    assert!(first.outcome.is_ok());
    assert!(!first.duplicate);
    let before = s.book().cloned();
    let duplicate = s.apply(3, &a).unwrap();
    assert!(duplicate.duplicate);
    assert_eq!(first.outcome, duplicate.outcome);
    assert_eq!(s.book(), before.as_ref());
    let conflict = s.apply(4, &order(1, 6)).unwrap();
    assert!(matches!(
        conflict.outcome,
        Err(ApplyError::Invalid(CommandError::KeyConflict { .. }))
    ));
    assert!(s.apply(5, &a).unwrap().duplicate);
    let gap = s.apply(6, &order(3, 2)).unwrap();
    assert!(matches!(
        gap.outcome,
        Err(ApplyError::Invalid(CommandError::SequenceGap { .. }))
    ));
    let fail = order(2, 1000);
    let original = s.apply(7, &fail).unwrap();
    assert_eq!(original.outcome, Err(ApplyError::InsufficientCash));
    let replay = s.apply(8, &fail).unwrap();
    assert!(replay.duplicate);
    assert_eq!(replay.outcome, original.outcome);
    assert!(matches!(
        s.apply(9, &a).unwrap().outcome,
        Err(ApplyError::Invalid(CommandError::StaleSequence { .. }))
    ));
}
#[test]
fn identical_prefixes_produce_identical_every_component() {
    let mut a = AppState::new();
    let mut b = AppState::new();
    for (i, r) in [genesis(), order(1, 5), order(2, 2)].iter().enumerate() {
        assert_eq!(a.apply(i as u64 + 1, r), b.apply(i as u64 + 1, r));
        assert_eq!(state_digests(&a), state_digests(&b));
    }
}

#[test]
fn genesis_nonempty_canonical_bytes_and_independent_hashes() {
    // Independently packed with Python struct using the documented v1 schema.
    let mut state = AppState::new();
    assert!(state.apply(1, &genesis()).unwrap().outcome.is_ok());
    let d = state_digests(&state).unwrap();
    let vectors = [
        (
            3,
            "00000002000000000000000100000000000003e8000000000000000a0000000000000000000000000000000000000000000000620000000000000000000000000000000000000000000000000000000000000000",
            "f1b99b5be30eb1452983602090dea943ffacdb48a4dc209c2b3d450736a1e4db",
        ),
        (
            4,
            "00000001000000000000000000000000000000019f0ae65854153834f6edea56fc2f9e176b0e480515ec84c67b3398f49324f6830100000000",
            "829fd98baa245f78ac1fb27c7fc6918e2b22287d2f8d5ba6ef437b88eedc60ae",
        ),
        (
            5,
            "0100000055000100000000000000000000000000000000010000000158fc00000001000000000000000100000000000003e8000000000000000a0000000000000063000000000000006200000000000003e800000000000003e800000000000000000000",
            "1cb8cc36c3b6bed584184ab9e1822bd233370184ea1874a599cb1c98f23a5238",
        ),
    ];
    for (i, bytes, hash) in vectors {
        assert_eq!(d.encodings[i], hex(bytes));
        assert_eq!(d.components[i].as_slice(), hex(hash));
    }
}

#[test]
fn resting_order_golden_component_bytes_and_hashes() {
    // Independently packed from the documented v1 schema using Python struct.
    let mut state = AppState::new();
    state.apply(1, &genesis()).unwrap();
    state.apply(2, &order(1, 5)).unwrap();
    let d = state_digests(&state).unwrap();
    let cases = [
        (
            0,
            "00000001000000000000000200000000000000000000000101000000000000000a0000000000000005000000000000000501",
            "9837a53f63adc98f363ecf53e20bf7994f640fac2dbb7ef7c7776ea4534a0b36",
        ),
        (
            1,
            "00000001000000000000000200000000000000000000000101000000000000000a0000000000000005000000000000000501",
            "7ae076168e4f6ac2bd298a0f89c5016352b30479462192cff6abc7d7d55fb6d4",
        ),
        (
            3,
            "00000002000000000000000100000000000003e8000000000000000a0000000000000032000000000000000000000000000000620000000000000000000000000000000000000000000000000000000000000000",
            "8f8e72dacf96efc06eca308424a81d9ec4148bf286700b3b4738abae4ec3c61b",
        ),
    ];
    for (i, bytes, hash) in cases {
        assert_eq!(d.encodings[i], hex(bytes));
        assert_eq!(d.components[i].as_slice(), hex(hash));
    }
}

#[test]
fn fill_history_has_independent_bytes_and_gtc_remainder() {
    use rromes::execution::command::{MarketEvent, MarketEventBody, Quote};
    let mut state = AppState::new();
    state.apply(1, &genesis()).unwrap();
    state.apply(2, &order(1, 5)).unwrap();
    let quote = request(
        99,
        1,
        Command::MarketEvent(MarketEvent {
            trace_seq: 1,
            event_ts_ns: 0,
            body: MarketEventBody::Quote(Quote {
                bid_px: 0,
                bid_qty: 0,
                ask_px: 10,
                ask_qty: 2,
            }),
        }),
    );
    assert_eq!(
        state.apply(3, &quote).unwrap().outcome.unwrap().fills.len(),
        1
    );
    let d = state_digests(&state).unwrap();
    assert_eq!(
        d.encodings[2],
        hex(
            "00000001000000000000000300000000000000000000000200000000000000000000000300000001000000000000000a0000000000000002"
        )
    );
    assert_eq!(
        d.components[2].as_slice(),
        hex("0da0ed416901a753760ff5c7556c9809995db367d933fcbea994ed36caddc5df")
    );
    assert_eq!(state.portfolio().account(1).unwrap().reserved_cash, 30);
    assert_eq!(state.book().unwrap().resting(Side::Buy)[0].remaining, 3);
}

#[test]
fn economic_projection_ignores_log_indices_and_tracks_later_fills() {
    use rromes::execution::command::{MarketEvent, MarketEventBody, Quote};
    let quote = request(
        99,
        1,
        Command::MarketEvent(MarketEvent {
            trace_seq: 1,
            event_ts_ns: 0,
            body: MarketEventBody::Quote(Quote {
                bid_px: 0,
                bid_qty: 0,
                ask_px: 10,
                ask_qty: 2,
            }),
        }),
    );
    let mut a = AppState::new();
    let mut b = AppState::new();
    for (i, r) in [(1, genesis()), (2, order(1, 5)), (3, quote.clone())] {
        a.apply(i, &r).unwrap();
    }
    for (i, r) in [(10, genesis()), (20, order(1, 5)), (30, quote)] {
        b.apply(i, &r).unwrap();
    }
    let da = state_digests(&a).unwrap();
    let db = state_digests(&b).unwrap();
    assert_eq!(da.econ_encoding, db.econ_encoding);
    assert_eq!(da.econ, db.econ);
    assert_ne!(da.state, db.state);
    assert_eq!(a.book().unwrap().resting(Side::Buy)[0].remaining, 3);
}

#[test]
fn log_prefix_noop_and_command_independent_hash_vectors() {
    use rromes::execution::digest::{LogKind, log_prefix_digest};
    // Python hashlib over explicitly packed label, prefix, u64 index/term,
    // u8 kind and payload; hashes do not derive from the implementation.
    let first = log_prefix_digest([0; 32], 1, 2, LogKind::Noop, &[]).unwrap();
    assert_eq!(
        first.as_slice(),
        hex("a803b69ead96c5e6edbca3ad63e603c16ca3f66ca7c6659e4455bef5296a36a7")
    );
    let second = log_prefix_digest(first, 2, 2, LogKind::Command, &[0xab, 0xcd]).unwrap();
    assert_eq!(
        second.as_slice(),
        hex("92ea88182aae1c91a3935bfb651d83698d94506a3f3ccdd784cece53ea6df37a")
    );
    assert!(log_prefix_digest(first, 0, 2, LogKind::Noop, &[]).is_err());
    assert!(log_prefix_digest(first, 2, 2, LogKind::Noop, &[1]).is_err());
}
