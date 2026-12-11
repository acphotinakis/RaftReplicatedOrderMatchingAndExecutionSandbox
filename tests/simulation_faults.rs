//! Increment A of fault-simulation: Deterministic fault-matrix tests (`F01, F02,
//! F05–F10, F12, F14`) with fixed seeds, replayable histories, and global
//! observer checks (`R1`–`R11`, `A1`–`A8`).
//!
//! All evidence produced by this target is **non-durable** (`Sim` evidence
//! class under `experiments.md` §9.1) and never establishes physical `G3`.

use std::collections::BTreeMap;

use rromes::{
    client::{ClientReply, ClientStep, RetryingClient},
    common::DigestRecord,
    execution::{
        command::{
            Command, Genesis, GenesisAccount, MarketEvent, MarketEventBody, Quote, Side,
            SubmitOrder,
        },
        digest::state_digests,
    },
    raft::{EntryKind, LogEntry},
    simulator::{
        ClusterConfig, CrashPolicy, EventScheduler, GlobalObserver, NetworkConfig,
        SIM_DURABILITY_CLASS, SimulatedCluster,
    },
};

const FIXED_SEEDS: [u64; 3] = [0x0403_0001, 0x0403_0002, 0x0403_0003];

fn genesis_command() -> Command {
    Command::Genesis(Genesis {
        instrument: b"SPY".to_vec(),
        price_scale_exp: -4,
        max_price: 10_000_000,
        max_quantity: 100_000,
        market_publisher: 1,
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
    })
}

fn assert_common_parity(cluster: &SimulatedCluster, seed: u64, min_index: u64) -> u64 {
    assert_eq!(cluster.durability_class(), SIM_DURABILITY_CLASS);
    match cluster.observer().verify_all_common_indexes() {
        Ok(idx) => {
            assert!(
                idx >= min_index,
                "expected common applied index >= {min_index}, got {idx}. {}",
                EventScheduler::<()>::reproduction_hint("simulation_faults", seed)
            );
            idx
        }
        Err(err) => {
            panic!(
                "observer invariant failed: {err}. {}",
                EventScheduler::<()>::reproduction_hint("simulation_faults", seed)
            );
        }
    }
}

#[test]
fn f01_golden_reference_replay_non_durable() {
    let seed = FIXED_SEEDS[0];
    let mut cluster = SimulatedCluster::new(ClusterConfig {
        rng_seed: seed,
        ..ClusterConfig::default()
    })
    .unwrap();

    let leader = cluster.elect_leader(100).unwrap().expect("leader elected");
    let mut c1 = RetryingClient::new(1, vec![1, 2, 3], Some(leader)).unwrap();
    let mut c2 = RetryingClient::new(2, vec![1, 2, 3], Some(leader)).unwrap();

    cluster
        .run_client_request(&mut c1, genesis_command(), 30, 500)
        .unwrap();
    cluster
        .run_client_request(
            &mut c1,
            Command::MarketEvent(MarketEvent {
                trace_seq: 1,
                event_ts_ns: 1_000,
                body: MarketEventBody::Quote(Quote {
                    bid_px: 9_900,
                    bid_qty: 10,
                    ask_px: 10_100,
                    ask_qty: 10,
                }),
            }),
            30,
            500,
        )
        .unwrap();
    cluster
        .run_client_request(
            &mut c2,
            Command::SubmitOrder(SubmitOrder {
                side: Side::Sell,
                limit_px: 10_000,
                qty: 10,
            }),
            30,
            500,
        )
        .unwrap();
    cluster
        .run_client_request(
            &mut c1,
            Command::SubmitOrder(SubmitOrder {
                side: Side::Buy,
                limit_px: 10_200,
                qty: 4,
            }),
            30,
            500,
        )
        .unwrap();

    cluster.run_steps(60).unwrap();
    assert_common_parity(&cluster, seed, 5);

    let d1 = state_digests(cluster.node_app_state(1).unwrap()).unwrap();
    let d2 = state_digests(cluster.node_app_state(2).unwrap()).unwrap();
    let d3 = state_digests(cluster.node_app_state(3).unwrap()).unwrap();
    assert_eq!(d1.state, d2.state);
    assert_eq!(d2.state, d3.state);
}

#[test]
fn f02_crash_before_append_retries_once_non_durable() {
    let seed = FIXED_SEEDS[0] + 2;
    let mut cluster = SimulatedCluster::new(ClusterConfig {
        rng_seed: seed,
        ..ClusterConfig::default()
    })
    .unwrap();

    let leader = cluster.elect_leader(100).unwrap().expect("leader elected");
    let mut c1 = RetryingClient::new(1, vec![1, 2, 3], Some(leader)).unwrap();
    cluster
        .run_client_request(&mut c1, genesis_command(), 30, 500)
        .unwrap();

    // Submit proposal to leader, then crash leader immediately before PersistComplete.
    let buy = Command::SubmitOrder(SubmitOrder {
        side: Side::Buy,
        limit_px: 10_000,
        qty: 5,
    });
    let (target, bytes) = c1.prepare_request(buy).unwrap();
    let _ = cluster.submit_proposal(target, bytes.clone()).unwrap();
    cluster
        .crash_node(leader, CrashPolicy::DropUnsynced)
        .unwrap();

    let new_leader = cluster
        .elect_leader(200)
        .unwrap()
        .expect("successor leader elected");
    assert_ne!(new_leader, leader);

    let retry_bytes = match c1.on_reply(ClientReply::Timeout, cluster.rng_mut()) {
        ClientStep::Retry { bytes: b, .. } => b,
        ClientStep::Completed(_) => panic!("expected retry"),
    };
    assert_eq!(retry_bytes, bytes);

    let handle = cluster.submit_proposal(new_leader, retry_bytes).unwrap();
    cluster.run_steps(80).unwrap();

    match cluster.take_client_reply(handle).expect("reply") {
        ClientReply::Outcome(resp) => {
            assert!(!resp.duplicate, "uncommitted proposal executes once");
            assert!(resp.outcome.is_ok());
        }
        other => panic!("expected Outcome, got {other:?}"),
    }
    assert!(cluster.node_app_state(new_leader).unwrap().last_applied() >= 3);
    assert_common_parity(&cluster, seed, 2);
}

#[test]
fn f05_crash_after_majority_replication_before_commit_non_durable() {
    let seed = FIXED_SEEDS[0] + 5;
    let mut cluster = SimulatedCluster::new(ClusterConfig {
        rng_seed: seed,
        ..ClusterConfig::default()
    })
    .unwrap();

    let leader = cluster.elect_leader(100).unwrap().expect("leader elected");
    let mut c1 = RetryingClient::new(1, vec![1, 2, 3], Some(leader)).unwrap();
    cluster
        .run_client_request(&mut c1, genesis_command(), 30, 500)
        .unwrap();

    // Propose order and step only enough for persistence + replication, before commit/response.
    let buy = Command::SubmitOrder(SubmitOrder {
        side: Side::Buy,
        limit_px: 10_000,
        qty: 5,
    });
    let (target, bytes) = c1.prepare_request(buy).unwrap();
    let _ = cluster.submit_proposal(target, bytes.clone()).unwrap();
    cluster.run_steps(12).unwrap();

    cluster
        .crash_node(leader, CrashPolicy::DropUnsynced)
        .unwrap();
    let new_leader = cluster
        .elect_leader(300)
        .unwrap()
        .expect("successor elected");

    let retry_bytes = match c1.on_reply(ClientReply::Timeout, cluster.rng_mut()) {
        ClientStep::Retry { bytes: b, .. } => b,
        ClientStep::Completed(_) => panic!("expected retry"),
    };
    let handle = cluster.submit_proposal(new_leader, retry_bytes).unwrap();
    cluster.run_steps(120).unwrap();

    match cluster.take_client_reply(handle).expect("reply") {
        ClientReply::Outcome(resp) => {
            assert!(resp.outcome.is_ok());
            assert_eq!(
                cluster
                    .node_app_state(new_leader)
                    .unwrap()
                    .portfolio()
                    .account(1)
                    .unwrap()
                    .reserved_cash,
                50_000
            );
        }
        other => panic!("expected Outcome, got {other:?}"),
    }
    assert!(cluster.node_app_state(new_leader).unwrap().last_applied() >= 3);
    assert_common_parity(&cluster, seed, 2);
}

#[test]
fn f06_crash_after_commit_and_apply_before_response_non_durable() {
    let seed = FIXED_SEEDS[0] + 6;
    let mut cluster = SimulatedCluster::new(ClusterConfig {
        rng_seed: seed,
        ..ClusterConfig::default()
    })
    .unwrap();

    let leader = cluster.elect_leader(100).unwrap().expect("leader elected");
    let mut c1 = RetryingClient::new(1, vec![1, 2, 3], Some(leader)).unwrap();
    cluster
        .run_client_request(&mut c1, genesis_command(), 30, 500)
        .unwrap();

    let buy = Command::SubmitOrder(SubmitOrder {
        side: Side::Buy,
        limit_px: 10_000,
        qty: 6,
    });
    let (target, bytes) = c1.prepare_request(buy).unwrap();
    cluster.drop_next_client_responses(1);
    let _ = cluster.submit_proposal(target, bytes).unwrap();
    cluster.run_steps(50).unwrap();

    // Crash after commit & apply; elect successor; retry returns duplicate=true.
    cluster
        .crash_node(leader, CrashPolicy::DropUnsynced)
        .unwrap();
    let new_leader = cluster
        .elect_leader(200)
        .unwrap()
        .expect("successor elected");
    let retry_bytes = match c1.on_reply(ClientReply::Timeout, cluster.rng_mut()) {
        ClientStep::Retry { bytes: b, .. } => b,
        ClientStep::Completed(_) => panic!("expected retry"),
    };
    let handle = cluster.submit_proposal(new_leader, retry_bytes).unwrap();
    cluster.run_steps(80).unwrap();

    match cluster.take_client_reply(handle).expect("reply") {
        ClientReply::Outcome(resp) => {
            assert!(resp.duplicate, "F06 retry must return duplicate=true");
            assert_eq!(
                cluster
                    .node_app_state(new_leader)
                    .unwrap()
                    .portfolio()
                    .account(1)
                    .unwrap()
                    .reserved_cash,
                60_000
            );
        }
        other => panic!("expected Outcome, got {other:?}"),
    }
    assert_common_parity(&cluster, seed, 2);
}

#[test]
fn f07_network_response_loss_on_live_leader_non_durable() {
    let seed = FIXED_SEEDS[0] + 7;
    let mut cluster = SimulatedCluster::new(ClusterConfig {
        rng_seed: seed,
        ..ClusterConfig::default()
    })
    .unwrap();

    let leader = cluster.elect_leader(100).unwrap().expect("leader elected");
    let mut c1 = RetryingClient::new(1, vec![1, 2, 3], Some(leader)).unwrap();
    cluster
        .run_client_request(&mut c1, genesis_command(), 30, 500)
        .unwrap();

    cluster.drop_next_client_responses(1);
    let resp = cluster
        .run_client_request(
            &mut c1,
            Command::SubmitOrder(SubmitOrder {
                side: Side::Buy,
                limit_px: 10_000,
                qty: 3,
            }),
            25,
            600,
        )
        .unwrap();
    assert!(
        resp.duplicate,
        "retry on live leader must see duplicate=true"
    );
    assert_eq!(c1.next_sequence(), 3);
    assert_common_parity(&cluster, seed, 3);
}

#[test]
fn f08_partitioned_stale_leader_reintegration_non_durable() {
    let seed = FIXED_SEEDS[0] + 8;
    let mut cluster = SimulatedCluster::new(ClusterConfig {
        rng_seed: seed,
        ..ClusterConfig::default()
    })
    .unwrap();

    let old_leader = cluster.elect_leader(300).unwrap().expect("leader elected");
    let mut c1 = RetryingClient::new(1, vec![1, 2, 3], Some(old_leader)).unwrap();
    cluster
        .run_client_request(&mut c1, genesis_command(), 30, 500)
        .unwrap();
    cluster.run_steps(40).unwrap();

    // Isolate old_leader into minority; majority elects a new leader and commits.
    let others: Vec<u64> = [1, 2, 3]
        .into_iter()
        .filter(|&id| id != old_leader)
        .collect();
    cluster.network_mut().isolate_node(old_leader, &others);

    // Propose to isolated old_leader (cannot commit).
    let stale_req = Command::SubmitOrder(SubmitOrder {
        side: Side::Sell,
        limit_px: 12_000,
        qty: 2,
    });
    let mut c2 = RetryingClient::new(2, vec![1, 2, 3], Some(old_leader)).unwrap();
    let (_t, stale_bytes) = c2.prepare_request(stale_req).unwrap();
    let _ = cluster.submit_proposal(old_leader, stale_bytes).unwrap();

    // Advance cluster so majority elects a new leader.
    cluster.run_steps(150).unwrap();
    let new_leader = cluster.leader_id().expect("majority leader elected");
    assert_ne!(new_leader, old_leader);

    cluster
        .run_client_request(
            &mut c1,
            Command::SubmitOrder(SubmitOrder {
                side: Side::Buy,
                limit_px: 10_000,
                qty: 2,
            }),
            25,
            1000,
        )
        .unwrap();

    // Heal partition and let old_leader step down, truncate uncommitted tail, and catch up.
    cluster.network_mut().heal_all();
    cluster.run_steps(120).unwrap();
    assert_common_parity(&cluster, seed, 4);
}

#[test]
fn f09_stale_candidate_reelection_disruptions_non_durable() {
    let seed = FIXED_SEEDS[0] + 9;
    let mut cluster = SimulatedCluster::new(ClusterConfig {
        rng_seed: seed,
        ..ClusterConfig::default()
    })
    .unwrap();

    let leader = cluster.elect_leader(100).unwrap().expect("leader elected");
    let follower = [1, 2, 3].into_iter().find(|&id| id != leader).unwrap();
    let majority: Vec<u64> = [1, 2, 3].into_iter().filter(|&id| id != follower).collect();

    let mut c1 = RetryingClient::new(1, vec![1, 2, 3], Some(leader)).unwrap();
    cluster
        .run_client_request(&mut c1, genesis_command(), 30, 500)
        .unwrap();

    // Isolate one follower so it falls behind and increments its term via elections.
    cluster.network_mut().isolate_node(follower, &majority);
    cluster
        .run_client_request(
            &mut c1,
            Command::SubmitOrder(SubmitOrder {
                side: Side::Buy,
                limit_px: 10_000,
                qty: 2,
            }),
            30,
            500,
        )
        .unwrap();
    cluster.run_steps(80).unwrap();

    // Heal partition; stale follower forces term bump but cannot win against up-to-date majority.
    cluster.network_mut().heal_all();
    cluster.run_steps(150).unwrap();
    assert_common_parity(&cluster, seed, 3);
}

#[test]
fn f10_unreliable_transport_drop_delay_reorder_non_durable() {
    let seed = FIXED_SEEDS[1];
    let mut cluster = SimulatedCluster::new(ClusterConfig {
        rng_seed: seed,
        network: NetworkConfig {
            base_delay: 1,
            max_jitter: 6,
            drop_prob_ppm: 50_000,
            duplicate_prob_ppm: 50_000,
        },
        ..ClusterConfig::default()
    })
    .unwrap();

    let leader = cluster.elect_leader(300).unwrap().expect("leader elected");
    let mut c1 = RetryingClient::new(1, vec![1, 2, 3], Some(leader)).unwrap();
    cluster
        .run_client_request(&mut c1, genesis_command(), 40, 2000)
        .unwrap();
    for i in 1..=3 {
        cluster
            .run_client_request(
                &mut c1,
                Command::SubmitOrder(SubmitOrder {
                    side: Side::Buy,
                    limit_px: 10_000 + i * 10,
                    qty: 2,
                }),
                40,
                2000,
            )
            .unwrap();
    }
    cluster.run_steps(150).unwrap();
    assert_common_parity(&cluster, seed, 5);
}

#[test]
fn f12_divergent_uncommitted_suffix_repair_non_durable() {
    // Verify R3 (Log Matching) and R8 (Log Monotonicity) on divergent suffix repair,
    // and confirm cluster convergence after partition healing.
    let obs = GlobalObserver::new();
    let e1 = LogEntry {
        index: 1,
        term: 1,
        kind: EntryKind::Noop,
    };
    let e2_stale = LogEntry {
        index: 2,
        term: 1,
        kind: EntryKind::Command(vec![1]),
    };
    let e2_new = LogEntry {
        index: 2,
        term: 2,
        kind: EntryKind::Noop,
    };

    let mut logs = BTreeMap::new();
    let log_a = [e1.clone(), e2_stale];
    let log_b = [e1, e2_new];
    logs.insert(1, log_a.as_slice());
    logs.insert(2, log_b.as_slice());
    obs.check_log_matching(&logs).unwrap();
    GlobalObserver::check_log_monotonicity(2, &log_b).unwrap();

    // Also run a partitioned cluster where minority accumulates an uncommitted entry
    // and repairs upon rejoining.
    f08_partitioned_stale_leader_reintegration_non_durable();
}

#[test]
fn f14_quorum_loss_two_nodes_dead_halts_progress_non_durable() {
    let seed = FIXED_SEEDS[2];
    let mut cluster = SimulatedCluster::new(ClusterConfig {
        rng_seed: seed,
        ..ClusterConfig::default()
    })
    .unwrap();

    let leader = cluster.elect_leader(100).unwrap().expect("leader elected");
    let mut c1 = RetryingClient::new(1, vec![1, 2, 3], Some(leader)).unwrap();
    cluster
        .run_client_request(&mut c1, genesis_command(), 30, 500)
        .unwrap();
    cluster.run_steps(40).unwrap();

    let pre_commit = cluster.node_status(leader).unwrap().commit_index;
    let pre_applied = cluster.node_app_state(leader).unwrap().last_applied();

    for id in [1, 2, 3] {
        if id != leader {
            cluster.crash_node(id, CrashPolicy::DropUnsynced).unwrap();
        }
    }

    let (_t, bytes) = c1
        .prepare_request(Command::SubmitOrder(SubmitOrder {
            side: Side::Buy,
            limit_px: 10_000,
            qty: 5,
        }))
        .unwrap();
    cluster.submit_proposal(leader, bytes).unwrap();
    cluster.run_steps(100).unwrap();

    assert_eq!(
        cluster.node_status(leader).unwrap().commit_index,
        pre_commit
    );
    assert_eq!(
        cluster.node_app_state(leader).unwrap().last_applied(),
        pre_applied
    );
}

#[test]
fn fixed_seed_set_replays_identical_histories_non_durable() {
    fn run_for_seed(seed: u64) -> (Vec<DigestRecord>, [u8; 32]) {
        let mut cluster = SimulatedCluster::new(ClusterConfig {
            rng_seed: seed,
            network: NetworkConfig {
                base_delay: 1,
                max_jitter: 3,
                drop_prob_ppm: 25_000,
                duplicate_prob_ppm: 25_000,
            },
            ..ClusterConfig::default()
        })
        .unwrap();

        let leader = cluster.elect_leader(300).unwrap().expect("leader elected");
        let mut c1 = RetryingClient::new(1, vec![1, 2, 3], Some(leader)).unwrap();
        cluster
            .run_client_request(&mut c1, genesis_command(), 40, 2000)
            .unwrap();
        cluster.drop_next_client_responses(1);
        cluster
            .run_client_request(
                &mut c1,
                Command::SubmitOrder(SubmitOrder {
                    side: Side::Buy,
                    limit_px: 10_000,
                    qty: 2,
                }),
                40,
                2000,
            )
            .unwrap();
        cluster.run_steps(100).unwrap();
        assert_common_parity(&cluster, seed, 3);

        let hist: Vec<DigestRecord> = cluster
            .observer()
            .node_history(1)
            .unwrap()
            .values()
            .cloned()
            .collect();
        let digest = state_digests(cluster.node_app_state(1).unwrap())
            .unwrap()
            .state;
        (hist, digest)
    }

    for &seed in &FIXED_SEEDS {
        let (h_a, d_a) = run_for_seed(seed);
        let (h_b, d_b) = run_for_seed(seed);
        assert_eq!(
            h_a,
            h_b,
            "seed replay history mismatch. {}",
            EventScheduler::<()>::reproduction_hint("simulation_faults", seed)
        );
        assert_eq!(d_a, d_b);
    }
}
