//! Integration tests for cluster-simulation: 3-node simulated cluster wiring, retrying
//! client idempotency, deliberate observer mismatch failure, F10 transport
//! faults, and F14 quorum-loss progress prohibition (all non-durable).

use rromes::{
    client::{ClientReply, ClientStep, RetryingClient},
    common::{DigestRecord, types::sha256},
    execution::{
        command::{
            Command, Genesis, GenesisAccount, MarketEvent, MarketEventBody, Quote, Side,
            SubmitOrder,
        },
        digest::state_digests,
    },
    simulator::{
        ClusterConfig, CrashPolicy, NetworkConfig, ObserverViolation, SIM_DURABILITY_CLASS,
        SimulatedCluster,
    },
};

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

#[test]
fn genesis_and_market_events_replicate_with_per_index_digest_parity() {
    let mut cluster = SimulatedCluster::new(ClusterConfig {
        rng_seed: 0x0402_0001,
        ..ClusterConfig::default()
    })
    .unwrap();
    assert_eq!(cluster.durability_class(), SIM_DURABILITY_CLASS);

    let leader = cluster.elect_leader(100).unwrap().expect("leader elected");
    // Start client pointing at a follower to exercise NotLeader redirect.
    let follower = [1, 2, 3].into_iter().find(|&id| id != leader).unwrap();
    let mut publisher = RetryingClient::new(1, vec![1, 2, 3], Some(follower)).unwrap();

    let resp_gen = cluster
        .run_client_request(&mut publisher, genesis_command(), 30, 500)
        .unwrap();
    assert!(!resp_gen.duplicate);
    assert!(resp_gen.outcome.is_ok());

    let quote_cmd = Command::MarketEvent(MarketEvent {
        trace_seq: 1,
        event_ts_ns: 1_000,
        body: MarketEventBody::Quote(Quote {
            bid_px: 9_900,
            bid_qty: 10,
            ask_px: 10_100,
            ask_qty: 10,
        }),
    });
    let resp_quote = cluster
        .run_client_request(&mut publisher, quote_cmd, 30, 500)
        .unwrap();
    assert!(!resp_quote.duplicate);
    assert!(resp_quote.outcome.is_ok());

    // Let followers catch up and apply all committed entries.
    cluster.run_steps(60).unwrap();

    let common_idx = cluster.observer().verify_all_common_indexes().unwrap();
    assert!(common_idx >= 3, "expected >= 3 common applied indexes");

    let d1 = state_digests(cluster.node_app_state(1).unwrap()).unwrap();
    let d2 = state_digests(cluster.node_app_state(2).unwrap()).unwrap();
    let d3 = state_digests(cluster.node_app_state(3).unwrap()).unwrap();
    assert_eq!(d1.state, d2.state);
    assert_eq!(d2.state, d3.state);
}

#[test]
fn retry_after_lost_response_and_leader_failover_executes_once() {
    let mut cluster = SimulatedCluster::new(ClusterConfig {
        rng_seed: 0x0402_0002,
        ..ClusterConfig::default()
    })
    .unwrap();

    let leader = cluster.elect_leader(100).unwrap().expect("leader elected");
    let mut c1 = RetryingClient::new(1, vec![1, 2, 3], Some(leader)).unwrap();
    let mut c2 = RetryingClient::new(2, vec![1, 2, 3], Some(leader)).unwrap();

    cluster
        .run_client_request(&mut c1, genesis_command(), 30, 500)
        .unwrap();

    // Client 2 places a resting sell at 10_000 ticks for 10 shares.
    let sell = Command::SubmitOrder(SubmitOrder {
        side: Side::Sell,
        limit_px: 10_000,
        qty: 10,
    });
    cluster.run_client_request(&mut c2, sell, 30, 500).unwrap();

    // Client 1 submits a crossing buy, but its response from the leader is lost,
    // and then the old leader crashes before the client retries at the successor.
    let buy = Command::SubmitOrder(SubmitOrder {
        side: Side::Buy,
        limit_px: 10_500,
        qty: 4,
    });
    let (target, bytes) = c1.prepare_request(buy).unwrap();
    cluster.drop_next_client_responses(1);
    let _handle = cluster.submit_proposal(target, bytes.clone()).unwrap();
    cluster.run_steps(40).unwrap();

    // Crash old leader and elect a successor from the remaining 2 nodes.
    let old_leader = cluster.leader_id().expect("active leader");
    cluster
        .crash_node(old_leader, CrashPolicy::DropUnsynced)
        .unwrap();
    let new_leader = cluster
        .elect_leader(200)
        .unwrap()
        .expect("successor leader elected");
    assert_ne!(new_leader, old_leader);

    // Client 1 times out and retries the identical canonical bytes at the new leader.
    let step = c1.on_reply(ClientReply::Timeout, cluster.rng_mut());
    let retry_bytes = match step {
        ClientStep::Retry { bytes: b, .. } => b,
        ClientStep::Completed(_) => panic!("expected retry after timeout"),
    };
    assert_eq!(retry_bytes, bytes);

    let reply_handle = cluster.submit_proposal(new_leader, retry_bytes).unwrap();
    cluster.run_steps(80).unwrap();

    // Verify successor returned the cached original outcome with duplicate=true.
    let retry_reply = cluster
        .take_client_reply(reply_handle)
        .expect("successor reply received");
    match retry_reply {
        ClientReply::Outcome(resp) => {
            assert!(resp.duplicate, "retry must be marked duplicate=true");
            let book_res = resp.outcome.expect("original apply succeeded");
            assert_eq!(book_res.fills.len(), 1);
            assert_eq!(book_res.fills[0].px, 10_000);
            assert_eq!(book_res.fills[0].qty, 4);
        }
        other => panic!("expected ClientReply::Outcome, got {other:?}"),
    }

    let app = cluster.node_app_state(new_leader).unwrap();
    let acct1 = app.portfolio().account(1).unwrap();
    let acct2 = app.portfolio().account(2).unwrap();
    // Exactly 4 shares traded at 10_000 = 40_000 cash transferred once.
    assert_eq!(acct1.position, 104);
    assert_eq!(acct1.cash, 960_000);
    assert_eq!(acct2.position, 96);
    assert_eq!(acct2.cash, 1_040_000);
    assert_eq!(app.sessions().get(&1).unwrap().sequence, 2);

    // Verify surviving nodes agree on all common applied indexes.
    cluster.observer().verify_all_common_indexes().unwrap();
}

#[test]
fn deliberate_observer_mismatch_fails() {
    let mut cluster = SimulatedCluster::new(ClusterConfig {
        rng_seed: 0x0402_0003,
        ..ClusterConfig::default()
    })
    .unwrap();
    let leader = cluster.elect_leader(100).unwrap().expect("leader elected");
    let mut c1 = RetryingClient::new(1, vec![1, 2, 3], Some(leader)).unwrap();
    cluster
        .run_client_request(&mut c1, genesis_command(), 30, 500)
        .unwrap();
    cluster.run_steps(40).unwrap();

    // Inject a deliberate conflicting state digest on node 4 at index 1.
    let rec1 = cluster
        .observer()
        .node_history(1)
        .unwrap()
        .get(&1)
        .unwrap()
        .clone();
    let bogus = DigestRecord::new(
        1,
        rec1.term,
        1,
        4,
        rec1.log_digest,
        sha256(b"corrupted-state"),
        vec![("book".to_string(), sha256(b"corrupted-book"))],
    )
    .unwrap();

    let err = cluster.observer_mut().record_digest(bogus).unwrap_err();
    assert!(matches!(err, ObserverViolation::StateDigestMismatch { .. }));
}

#[test]
fn f10_unreliable_transport_converges_with_observer_parity() {
    let mut cluster = SimulatedCluster::new(ClusterConfig {
        rng_seed: 0x0402_0010,
        network: NetworkConfig {
            base_delay: 1,
            max_jitter: 4,
            drop_prob_ppm: 50_000,      // 5% drop
            duplicate_prob_ppm: 50_000, // 5% duplicate
        },
        ..ClusterConfig::default()
    })
    .unwrap();
    assert_eq!(cluster.durability_class(), SIM_DURABILITY_CLASS);

    let leader = cluster.elect_leader(300).unwrap().expect("leader elected");
    let mut c1 = RetryingClient::new(1, vec![1, 2, 3], Some(leader)).unwrap();

    cluster
        .run_client_request(&mut c1, genesis_command(), 40, 2000)
        .unwrap();

    for i in 1..=3 {
        let order = Command::SubmitOrder(SubmitOrder {
            side: Side::Buy,
            limit_px: 10_000 + i * 10,
            qty: 2,
        });
        let resp = cluster
            .run_client_request(&mut c1, order, 40, 2000)
            .unwrap();
        assert!(resp.outcome.is_ok());
    }

    cluster.run_steps(150).unwrap();
    let stats = cluster.network().stats();
    assert!(stats.sent > 0 && stats.delivered > 0);

    let common = cluster.observer().verify_all_common_indexes().unwrap();
    assert!(common >= 5);
}

#[test]
fn f14_quorum_loss_halts_commit_and_apply() {
    let mut cluster = SimulatedCluster::new(ClusterConfig {
        rng_seed: 0x0402_0014,
        ..ClusterConfig::default()
    })
    .unwrap();
    assert_eq!(cluster.durability_class(), SIM_DURABILITY_CLASS);

    let leader = cluster.elect_leader(100).unwrap().expect("leader elected");
    let mut c1 = RetryingClient::new(1, vec![1, 2, 3], Some(leader)).unwrap();
    cluster
        .run_client_request(&mut c1, genesis_command(), 30, 500)
        .unwrap();
    cluster.run_steps(40).unwrap();

    let pre_commit = cluster.node_status(leader).unwrap().commit_index;
    let pre_applied = cluster.node_app_state(leader).unwrap().last_applied();

    // Crash 2 of 3 nodes (quorum loss).
    let followers: Vec<u64> = [1, 2, 3].into_iter().filter(|&id| id != leader).collect();
    for f in followers {
        cluster.crash_node(f, CrashPolicy::DropUnsynced).unwrap();
    }

    // Propose on the sole surviving node; it must not commit or apply without majority.
    let order = Command::SubmitOrder(SubmitOrder {
        side: Side::Buy,
        limit_px: 10_000,
        qty: 5,
    });
    let (_target, bytes) = c1.prepare_request(order).unwrap();
    cluster.submit_proposal(leader, bytes).unwrap();
    cluster.run_steps(100).unwrap();

    let post_commit = cluster.node_status(leader).unwrap().commit_index;
    let post_applied = cluster.node_app_state(leader).unwrap().last_applied();
    assert_eq!(post_commit, pre_commit);
    assert_eq!(post_applied, pre_applied);
}
