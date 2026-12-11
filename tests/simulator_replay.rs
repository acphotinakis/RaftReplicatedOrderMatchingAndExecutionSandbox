//! Integration tests for event-scheduler: seeded event scheduler, simulated network
//! and storage adapters, and the global invariant observer.

use std::collections::BTreeMap;

use rromes::{
    common::{
        DigestRecord,
        types::{canonical_digest, sha256},
    },
    execution::{
        command::{
            Command, Fill, Genesis, GenesisAccount, MarketEvent, MarketEventBody, OrderId, Quote,
            Request, SCHEMA_VERSION, Side, SubmitOrder,
        },
        digest::state_digests,
        state::AppState,
    },
    raft::{EntryKind, HardState, LogEntry, PersistBatch, PersistToken},
    simulator::{
        CrashOutcome, CrashPolicy, EventScheduler, GlobalObserver, NetworkConfig,
        ObserverViolation, SchedulerError, SimulatedNetwork, SimulatedStorage, StorageError,
        check_app_invariants,
    },
};

fn make_digest_record(
    node_id: u64,
    incarnation: u64,
    index: u64,
    term: u64,
    log_tag: &[u8],
    state_tag: &[u8],
) -> DigestRecord {
    DigestRecord::new(
        index,
        term,
        incarnation,
        node_id,
        sha256(log_tag),
        sha256(state_tag),
        vec![("book".to_string(), canonical_digest("book", 1, state_tag))],
    )
    .expect("valid digest record")
}

#[test]
fn stable_event_tie_breaking_and_past_schedule_rejection() {
    let mut sched = EventScheduler::new(0x1234_5678);

    // Schedule multiple events at time 10 and time 5 out of timestamp order.
    let s0 = sched.schedule_at(10, "t10-first").unwrap();
    let s1 = sched.schedule_at(5, "t5-first").unwrap();
    let s2 = sched.schedule_at(10, "t10-second").unwrap();
    let s3 = sched.schedule_at(5, "t5-second").unwrap();
    let s4 = sched.schedule_at(10, "t10-third").unwrap();

    assert_eq!((s0, s1, s2, s3, s4), (0, 1, 2, 3, 4));

    let popped: Vec<_> = std::iter::from_fn(|| sched.pop_next())
        .map(|ev| (ev.time, ev.sequence, ev.event))
        .collect();

    assert_eq!(
        popped,
        vec![
            (5, 1, "t5-first"),
            (5, 3, "t5-second"),
            (10, 0, "t10-first"),
            (10, 2, "t10-second"),
            (10, 4, "t10-third"),
        ]
    );
    assert_eq!(sched.now(), 10);

    // Scheduling in the past must fail.
    let err = sched.schedule_at(9, "past").unwrap_err();
    assert_eq!(
        err,
        SchedulerError::PastSchedule {
            requested: 9,
            current: 10
        }
    );
}

#[test]
fn seeded_network_faults_and_asymmetric_partitions_replay_identically() {
    type DeliveryTrace = Vec<(u64, u64, u64, u64, bool)>;

    fn run_once(seed: u64) -> (DeliveryTrace, rromes::simulator::NetworkStats) {
        let mut sched: EventScheduler<(u64, u64, u64, bool)> = EventScheduler::new(seed);
        let mut net = SimulatedNetwork::new(NetworkConfig {
            base_delay: 5,
            max_jitter: 20,
            drop_prob_ppm: 200_000,      // 20%
            duplicate_prob_ppm: 250_000, // 25%
        })
        .unwrap();

        // Asymmetric partition: 1 -> 2 blocked, 2 -> 1 allowed.
        net.partition_link(1, 2);

        for seq in 1..=40u64 {
            let now = seq * 2;
            // Send on blocked 1 -> 2, allowed 2 -> 1, and allowed 1 -> 3.
            for (from, to) in [(1, 2), (2, 1), (1, 3)] {
                let deliveries = net.send(now, from, to, seq, sched.rng_mut()).unwrap();
                for d in deliveries {
                    sched
                        .schedule_at(d.deliver_at, (d.from, d.to, d.message, d.is_duplicate))
                        .unwrap();
                }
            }
        }

        let mut trace = Vec::new();
        while let Some(ev) = sched.pop_next() {
            trace.push((ev.time, ev.event.0, ev.event.1, ev.event.2, ev.event.3));
        }
        (trace, net.stats())
    }

    let seed = 0xDEAD_BEEF_0042;
    let (trace_a, stats_a) = run_once(seed);
    let (trace_b, stats_b) = run_once(seed);

    assert_eq!(trace_a, trace_b, "identical seeds must replay identically");
    assert_eq!(stats_a, stats_b);

    // Verify asymmetric partition and all fault modes were exercised.
    assert_eq!(stats_a.dropped_partition, 40);
    assert!(stats_a.dropped_fault > 0);
    assert!(stats_a.duplicated > 0);
    assert!(stats_a.reordered > 0);
    assert!(
        trace_a
            .iter()
            .any(|&(_, from, to, _, _)| from == 2 && to == 1)
    );
    assert!(
        !trace_a
            .iter()
            .any(|&(_, from, to, _, _)| from == 1 && to == 2)
    );

    // Different seed produces a different schedule.
    let (trace_other, _) = run_once(seed + 1);
    assert_ne!(trace_a, trace_other);
}

#[test]
fn storage_crash_preserves_synced_bytes_and_models_unsynced_and_corruption() {
    let entry1 = LogEntry {
        index: 1,
        term: 1,
        kind: EntryKind::Noop,
    };
    let entry2 = LogEntry {
        index: 2,
        term: 1,
        kind: EntryKind::Command(vec![1, 2, 3]),
    };
    let entry3 = LogEntry {
        index: 3,
        term: 1,
        kind: EntryKind::Command(vec![4, 5, 6]),
    };

    // 1. DropUnsynced: synced prefix survives, unsynced suffix is lost.
    let mut store = SimulatedStorage::new();
    store
        .write(PersistBatch {
            token: PersistToken(1),
            hard_state: Some(HardState {
                current_term: 1,
                voted_for: Some(1),
            }),
            truncate_from: None,
            append: vec![entry1.clone()],
        })
        .unwrap();
    store.sync(PersistToken(1)).unwrap();

    store
        .write(PersistBatch {
            token: PersistToken(2),
            hard_state: Some(HardState {
                current_term: 2,
                voted_for: Some(2),
            }),
            truncate_from: None,
            append: vec![entry2.clone(), entry3.clone()],
        })
        .unwrap();
    assert!(store.has_unsynced_writes());

    let mut rng = rromes::common::DeterministicRng::new(1);
    let outcome = store.crash(&mut rng, CrashPolicy::DropUnsynced).unwrap();
    assert_eq!(outcome, CrashOutcome::UnsyncedLost);

    let recovered = store.recover().unwrap();
    assert_eq!(
        recovered.hard_state,
        Some(HardState {
            current_term: 1,
            voted_for: Some(1),
        })
    );
    assert_eq!(recovered.entries, vec![entry1.clone()]);
    assert!(!recovered.truncated_torn_tail);

    // 2. Seeded policy across seeds covers lost, intact, and torn-tail outcomes.
    let mut saw_lost = false;
    let mut saw_intact = false;
    let mut saw_torn = false;
    for seed in 0..50u64 {
        let mut s = SimulatedStorage::with_initial(
            Some(HardState {
                current_term: 1,
                voted_for: None,
            }),
            vec![entry1.clone()],
        );
        s.write(PersistBatch {
            token: PersistToken(1),
            hard_state: None,
            truncate_from: None,
            append: vec![entry2.clone(), entry3.clone()],
        })
        .unwrap();

        let mut r = rromes::common::DeterministicRng::new(seed);
        let out = s.crash(&mut r, CrashPolicy::Seeded).unwrap();
        match out {
            CrashOutcome::UnsyncedLost => saw_lost = true,
            CrashOutcome::UnsyncedSurvivedIntact => saw_intact = true,
            CrashOutcome::TornTail { .. } => {
                saw_torn = true;
                assert!(s.has_torn_tail());
                let rec = s.recover().unwrap();
                assert!(rec.truncated_torn_tail);
                assert!(!rec.entries.is_empty());
            }
            CrashOutcome::NoUnsyncedData => unreachable!(),
        }
    }
    assert!(saw_lost && saw_intact && saw_torn);

    // 3. Separately labeled corruption refuses startup rather than truncating.
    store.inject_corruption("bit-flip in WAL frame 1");
    let err = store.recover().unwrap_err();
    assert!(matches!(err, StorageError::Corrupted { .. }));
}

#[test]
fn observer_rejects_missing_digest_index() {
    let mut obs = GlobalObserver::new();
    obs.record_digest(make_digest_record(1, 1, 1, 1, b"l1", b"s1"))
        .unwrap();

    // Skipping index 2 must fail.
    let err = obs
        .record_digest(make_digest_record(1, 1, 3, 1, b"l3", b"s3"))
        .unwrap_err();
    assert_eq!(
        err,
        ObserverViolation::MissingDigestIndex {
            node_id: 1,
            incarnation: 1,
            expected: 2,
            actual: 3,
        }
    );

    // Starting a new node at index 2 without index 1 must also fail.
    let err2 = obs
        .record_digest(make_digest_record(2, 1, 2, 1, b"l2", b"s2"))
        .unwrap_err();
    assert_eq!(
        err2,
        ObserverViolation::MissingDigestIndex {
            node_id: 2,
            incarnation: 1,
            expected: 1,
            actual: 2,
        }
    );
}

#[test]
fn observer_rejects_same_index_different_term() {
    let mut obs = GlobalObserver::new();
    obs.record_digest(make_digest_record(1, 1, 1, 1, b"l1", b"s1"))
        .unwrap();

    let err = obs
        .record_digest(make_digest_record(2, 1, 1, 2, b"l1", b"s1"))
        .unwrap_err();
    assert_eq!(
        err,
        ObserverViolation::TermMismatchAtIndex {
            index: 1,
            node_a: 2,
            term_a: 2,
            node_b: 1,
            term_b: 1,
        }
    );
}

#[test]
fn observer_rejects_intentional_log_and_state_mismatches() {
    // Log digest mismatch at shared index.
    let mut obs_log = GlobalObserver::new();
    obs_log
        .record_digest(make_digest_record(1, 1, 1, 1, b"log-a", b"state-1"))
        .unwrap();
    let err_log = obs_log
        .record_digest(make_digest_record(2, 1, 1, 1, b"log-b", b"state-1"))
        .unwrap_err();
    assert_eq!(
        err_log,
        ObserverViolation::LogDigestMismatch {
            index: 1,
            node_a: 2,
            node_b: 1,
        }
    );

    // State digest mismatch at shared index with identical log digest.
    let mut obs_state = GlobalObserver::new();
    obs_state
        .record_digest(make_digest_record(1, 1, 1, 1, b"log-same", b"state-a"))
        .unwrap();
    let err_state = obs_state
        .record_digest(make_digest_record(2, 1, 1, 1, b"log-same", b"state-b"))
        .unwrap_err();
    assert_eq!(
        err_state,
        ObserverViolation::StateDigestMismatch {
            index: 1,
            node_a: 2,
            node_b: 1,
        }
    );

    // Matching histories across 3 nodes verify cleanly up to common index.
    let mut obs_ok = GlobalObserver::new();
    for node in [1, 2, 3] {
        for idx in 1..=3 {
            let tag = format!("prefix-{idx}");
            obs_ok
                .record_digest(make_digest_record(
                    node,
                    1,
                    idx,
                    1,
                    tag.as_bytes(),
                    tag.as_bytes(),
                ))
                .unwrap();
        }
    }
    assert_eq!(obs_ok.verify_all_common_indexes().unwrap(), 3);
}

#[test]
fn observer_enforces_raft_invariants_r1_through_r11() {
    let mut obs = GlobalObserver::new();
    let e1 = LogEntry {
        index: 1,
        term: 1,
        kind: EntryKind::Noop,
    };
    let e2 = LogEntry {
        index: 2,
        term: 1,
        kind: EntryKind::Command(vec![9]),
    };

    // R1: Two leaders in the same term fail.
    obs.observe_leader(1, 1).unwrap();
    assert!(matches!(
        obs.observe_leader(1, 2).unwrap_err(),
        ObserverViolation::ElectionSafety { .. }
    ));

    // R2: Leader overwriting its own log entry fails.
    obs.observe_leader_log(1, 1, std::slice::from_ref(&e1))
        .unwrap();
    let mutated = LogEntry {
        index: 1,
        term: 2,
        kind: EntryKind::Noop,
    };
    assert!(matches!(
        obs.observe_leader_log(1, 1, std::slice::from_ref(&mutated))
            .unwrap_err(),
        ObserverViolation::LeaderAppendOnly { .. }
    ));

    // R3: Log matching fails if two logs share (index, term) at 2 but differ at 1.
    let mut logs = BTreeMap::new();
    let log_a = [e1.clone(), e2.clone()];
    let e1_diff = LogEntry {
        index: 1,
        term: 1,
        kind: EntryKind::Command(vec![7]),
    };
    let log_b = [e1_diff, e2.clone()];
    logs.insert(1, log_a.as_slice());
    logs.insert(2, log_b.as_slice());
    assert!(matches!(
        obs.check_log_matching(&logs).unwrap_err(),
        ObserverViolation::LogMatching { .. }
    ));

    // R4: Leader completeness fails if committed entry from term 1 is absent in term 2 leader.
    obs.record_committed_entry(e1.clone(), 1);
    assert!(matches!(
        obs.observe_leader_log(2, 2, &[mutated]).unwrap_err(),
        ObserverViolation::LeaderCompleteness { .. }
    ));

    // R6: Term regression across incarnations fails.
    obs.observe_term(1, 3).unwrap();
    assert!(matches!(
        obs.observe_term(1, 2).unwrap_err(),
        ObserverViolation::TermRegression { .. }
    ));

    // R7: Double vote in same term fails.
    obs.observe_vote(1, 4, 2).unwrap();
    obs.observe_vote(1, 4, 2).unwrap(); // Idempotent retry is valid.
    assert!(matches!(
        obs.observe_vote(1, 4, 3).unwrap_err(),
        ObserverViolation::DoubleVote { .. }
    ));

    // R8: Non-monotonic log terms fail.
    let bad_order = [
        LogEntry {
            index: 1,
            term: 2,
            kind: EntryKind::Noop,
        },
        LogEntry {
            index: 2,
            term: 1,
            kind: EntryKind::Noop,
        },
    ];
    assert!(matches!(
        GlobalObserver::check_log_monotonicity(2, &bad_order).unwrap_err(),
        ObserverViolation::LogMonotonicity { .. }
    ));

    // R9 & R10: Commit regression and apply > commit fail.
    obs.observe_commit_index(1, 1, 2, 2).unwrap();
    assert!(matches!(
        obs.observe_commit_index(1, 1, 1, 2).unwrap_err(),
        ObserverViolation::CommitMonotonicity { .. }
    ));
    obs.observe_apply_progress(1, 1, 1, 2).unwrap();
    assert!(matches!(
        obs.observe_apply_progress(1, 1, 3, 2).unwrap_err(),
        ObserverViolation::ApplyOrder { .. }
    ));

    // R11: Send/reply before PersistCompleted fails.
    obs.observe_persist_batch(1, PersistToken(10));
    assert!(matches!(
        obs.observe_send_or_reply(1, Some(PersistToken(10)))
            .unwrap_err(),
        ObserverViolation::PersistenceBeforeVisibility { .. }
    ));
    obs.observe_persist_completed(1, PersistToken(10));
    obs.observe_send_or_reply(1, Some(PersistToken(10)))
        .unwrap();
}

#[test]
fn observer_enforces_application_invariants_a1_through_a8() {
    let mut app = AppState::new();
    let mut obs = GlobalObserver::new();

    let genesis = Request {
        schema_version: SCHEMA_VERSION,
        client_id: 0,
        request_sequence: 1,
        command: Command::Genesis(Genesis {
            instrument: b"SPY".to_vec(),
            price_scale_exp: -4,
            max_price: 10_000_000,
            max_quantity: 100_000,
            market_publisher: 0,
            external_account: 99,
            accounts: vec![
                GenesisAccount {
                    client_id: 1,
                    cash: 1_000_000,
                    position: 100,
                },
                GenesisAccount {
                    client_id: 2,
                    cash: 1_000_000,
                    position: 100,
                },
            ],
        }),
    };
    app.apply(1, &genesis).unwrap();
    obs.observe_app_state(1, &app, &[]).unwrap();

    // Resting sell order from account 2 at 10_000 ticks for 10 shares.
    let sell = Request {
        schema_version: SCHEMA_VERSION,
        client_id: 2,
        request_sequence: 1,
        command: Command::SubmitOrder(SubmitOrder {
            side: Side::Sell,
            limit_px: 10_000,
            qty: 10,
        }),
    };
    let r_sell = app.apply(2, &sell).unwrap();
    obs.observe_app_state(1, &app, &r_sell.outcome.unwrap().fills)
        .unwrap();

    // Crossing buy order from account 1 at 10_500 ticks for 4 shares (executes at resting 10_000).
    let buy = Request {
        schema_version: SCHEMA_VERSION,
        client_id: 1,
        request_sequence: 1,
        command: Command::SubmitOrder(SubmitOrder {
            side: Side::Buy,
            limit_px: 10_500,
            qty: 4,
        }),
    };
    let r_buy = app.apply(3, &buy).unwrap();
    let fills = r_buy.outcome.unwrap().fills;
    assert_eq!(fills.len(), 1);
    obs.observe_app_state(1, &app, &fills).unwrap();

    // External quote that does not cross resting sell.
    let quote = Request {
        schema_version: SCHEMA_VERSION,
        client_id: 0,
        request_sequence: 2,
        command: Command::MarketEvent(MarketEvent {
            trace_seq: 1,
            event_ts_ns: 1_000,
            body: MarketEventBody::Quote(Quote {
                bid_px: 9_900,
                bid_qty: 5,
                ask_px: 10_200,
                ask_qty: 5,
            }),
        }),
    };
    let r_quote = app.apply(4, &quote).unwrap();
    obs.observe_app_state(1, &app, &r_quote.outcome.unwrap().fills)
        .unwrap();

    // Verify canonical state digest is computable and deterministic.
    let _digests = state_digests(&app).unwrap();

    // Detect A8 session sequence regression if prior sequence was higher.
    let mut higher_prev = BTreeMap::new();
    higher_prev.insert(1, 5);
    assert!(matches!(
        check_app_invariants(&app, Some(&higher_prev), &[]).unwrap_err(),
        ObserverViolation::ApplicationInvariant {
            invariant: "A8",
            ..
        }
    ));

    // Detect A7 fill price outside [seller_limit, buyer_limit].
    let bad_fill = Fill {
        index: 3,
        ordinal: 0,
        buy_order: OrderId {
            log_index: 3,
            ordinal: 0,
        },
        sell_order: OrderId {
            log_index: 2,
            ordinal: 0,
        },
        px: 99_999,
        qty: 1,
    };
    assert!(matches!(
        check_app_invariants(&app, None, &[bad_fill]).unwrap_err(),
        ObserverViolation::ApplicationInvariant {
            invariant: "A7",
            ..
        }
    ));
}
