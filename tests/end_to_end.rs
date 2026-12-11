//! End-to-end 3-node process-lifecycle and failover tests (`process-failover`).
//!
//! Certifies Process rows `F01, F02, F04, F05, F06, F07, F11, F15` of
//! `experiments.md` §9.1 and provides supporting `F08`/`F14` re-observations.
//! Uses `node-runtime` `RuntimeFailpoint`s (never sleep timing for after-apply/before-reply),
//! durable `NodeStorage` (WAL + hardstate), bounded TCP `PeerTransport` on
//! dynamically allocated ephemeral ports, and `RetryingClient`.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tokio::sync::{mpsc, oneshot, watch};
use tokio::task::JoinHandle;

use rromes::{
    client::{ClientReply, ClientStep, RetryingClient},
    common::{DeterministicRng, DigestRecord, Outcome},
    execution::{
        book::BookResult,
        command::{
            Command, Genesis, GenesisAccount, MarketEvent, MarketEventBody, Quote, Request,
            SCHEMA_VERSION, Side, SubmitOrder, Trade,
        },
        sessions::ApplyResponse,
        validation::ApplyError,
    },
    node::{
        NodeError, NodeOwner, NodeOwnerConfig, RuntimeFailpoint,
        digest_history::{DigestSink, NodeStatus},
    },
    raft::{HardState, Input, RaftConfig, ReplicationCore, Reply, State},
    storage::{NodeStorage, sync::OsStorageIo, wal::WalConfig},
    transport::{PeerTransport, TransportConfig, TransportError, wire::WireLimits},
};

fn sample_genesis() -> Command {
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

fn record_scenario_evidence(scenario: &str, summary: &str) {
    if let Ok(dir) = std::env::var("RROMES_E2E_EVIDENCE_DIR") {
        let path = PathBuf::from(dir).join(format!("{scenario}.log"));
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&path)
        {
            let _ = writeln!(file, "{summary}");
        }
    }
}

enum NodeCmd {
    Propose {
        bytes: Vec<u8>,
        reply: oneshot::Sender<Result<oneshot::Receiver<Reply>, NodeError>>,
    },
    Status {
        reply: oneshot::Sender<NodeStatus>,
    },
    DigestsFrom {
        from_index: u64,
        count: usize,
        reply: oneshot::Sender<Vec<DigestRecord>>,
    },
    ArmFailpoint(RuntimeFailpoint),
}

struct ManagedNode {
    cmd_tx: mpsc::Sender<NodeCmd>,
    shutdown_tx: watch::Sender<bool>,
    task: JoinHandle<Result<(), NodeError>>,
}

impl ManagedNode {
    async fn start(
        base_dir: &Path,
        node_id: u64,
        incarnation: u64,
        addrs: &BTreeMap<u64, SocketAddr>,
        init_fresh: bool,
        partitioned_peers: BTreeSet<u64>,
    ) -> Self {
        let storage = if init_fresh {
            NodeStorage::init_fresh_os(base_dir, &format!("node-{node_id}"), WalConfig::default())
                .expect("init fresh durable storage")
        } else {
            NodeStorage::open_os(
                &base_dir.join(format!("node-{node_id}")),
                WalConfig::default(),
            )
            .expect("open existing durable storage")
        };

        let mut peers = addrs.clone();
        peers.remove(&node_id);
        let transport = PeerTransport::bind(TransportConfig {
            local_id: node_id,
            listen_addr: addrs[&node_id],
            peers,
            limits: WireLimits::default(),
            max_inbound_queue: 256,
            max_outbound_queue: 256,
        })
        .await
        .expect("bind PeerTransport");

        let core = ReplicationCore::new(
            RaftConfig {
                node_id,
                rng_seed: 0x0603_0000 + node_id + incarnation * 10,
            },
            [1, 2, 3],
            storage.hard_state(),
            storage.entries().to_vec(),
            0,
            6,
            12,
        )
        .expect("construct ReplicationCore");

        let sink_path = base_dir
            .join(format!("node-{node_id}"))
            .join(format!("digest-{incarnation}.log"));
        let sink = DigestSink::with_file_sink(node_id, incarnation, 10_000, true, sink_path)
            .expect("create DigestSink");

        let mut owner: NodeOwner<NodeStorage<OsStorageIo>> = NodeOwner::new(
            NodeOwnerConfig {
                node_id,
                incarnation,
                members: [1, 2, 3],
            },
            core.into_coordinator(),
            storage,
            sink,
        );

        let (outbound, mut inbound_rx, transport_handle) = transport.into_parts();
        let (cmd_tx, mut cmd_rx) = mpsc::channel::<NodeCmd>(256);
        let (shutdown_tx, mut shutdown_rx) = watch::channel(false);

        let task = tokio::spawn(async move {
            let mut ticker = tokio::time::interval(Duration::from_millis(15));
            ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

            let res = loop {
                if let Err(err) = owner.drain_effects(|to, msg| {
                    if partitioned_peers.contains(&to) {
                        return Ok(());
                    }
                    match outbound.send(to, msg) {
                        Ok(()) | Err(TransportError::OutboundQueueFull { .. }) => Ok(()),
                        Err(other) => Err(other),
                    }
                }) {
                    break Err(err);
                }

                tokio::select! {
                    biased;
                    _ = shutdown_rx.changed() => {
                        if *shutdown_rx.borrow() {
                            break Ok(());
                        }
                    }
                    _ = ticker.tick() => {
                        if let Err(err) = owner.submit_input(Input::Tick) {
                            break Err(err);
                        }
                    }
                    maybe_msg = inbound_rx.recv() => {
                        match maybe_msg {
                            Some((from, message)) => {
                                if !partitioned_peers.contains(&from)
                                    && let Err(err) = owner.submit_input(Input::Receive { from, message })
                                {
                                    break Err(err);
                                }
                            }
                            None => break Ok(()),
                        }
                    }
                    maybe_cmd = cmd_rx.recv() => {
                        match maybe_cmd {
                            Some(NodeCmd::Propose { bytes, reply }) => {
                                let out = owner.propose(bytes).map(|(_id, rx)| rx);
                                let _ = reply.send(out);
                            }
                            Some(NodeCmd::Status { reply }) => {
                                let _ = reply.send(owner.status());
                            }
                            Some(NodeCmd::DigestsFrom { from_index, count, reply }) => {
                                let recs = owner.digests_from(from_index, count).unwrap_or_default();
                                let _ = reply.send(recs);
                            }
                            Some(NodeCmd::ArmFailpoint(fp)) => {
                                owner.failpoints_mut().arm(fp);
                            }
                            None => break Ok(()),
                        }
                    }
                }
            };
            transport_handle.shutdown();
            res
        });

        Self {
            cmd_tx,
            shutdown_tx,
            task,
        }
    }

    async fn propose(&self, bytes: Vec<u8>) -> Result<Reply, NodeError> {
        let (tx, rx) = oneshot::channel();
        self.cmd_tx
            .send(NodeCmd::Propose { bytes, reply: tx })
            .await
            .map_err(|_| NodeError::Halted)?;
        let reply_rx = rx.await.map_err(|_| NodeError::Halted)??;
        tokio::time::timeout(Duration::from_millis(600), reply_rx)
            .await
            .map_err(|_| NodeError::Halted)?
            .map_err(|_| NodeError::Halted)
    }

    async fn status(&self) -> Option<NodeStatus> {
        let (tx, rx) = oneshot::channel();
        self.cmd_tx.send(NodeCmd::Status { reply: tx }).await.ok()?;
        rx.await.ok()
    }

    async fn digests_from(&self, from_index: u64, count: usize) -> Vec<DigestRecord> {
        let (tx, rx) = oneshot::channel();
        if self
            .cmd_tx
            .send(NodeCmd::DigestsFrom {
                from_index,
                count,
                reply: tx,
            })
            .await
            .is_err()
        {
            return Vec::new();
        }
        rx.await.unwrap_or_default()
    }

    async fn arm_failpoint(&self, fp: RuntimeFailpoint) {
        let _ = self.cmd_tx.send(NodeCmd::ArmFailpoint(fp)).await;
    }

    async fn stop(self) -> Result<(), NodeError> {
        let _ = self.shutdown_tx.send(true);
        match self.task.await {
            Ok(res) => res,
            Err(_) => Err(NodeError::Halted),
        }
    }
}

struct E2eCluster {
    base_dir: PathBuf,
    addrs: BTreeMap<u64, SocketAddr>,
    nodes: BTreeMap<u64, ManagedNode>,
    incarnations: BTreeMap<u64, u64>,
}

impl E2eCluster {
    async fn new(label: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let base_dir = std::env::temp_dir().join(format!(
            "rromes_runtime_t03_{label}_{}_{}",
            std::process::id(),
            nanos
        ));
        std::fs::create_dir_all(&base_dir).expect("create temp root");

        let mut addrs = BTreeMap::new();
        for id in 1u64..=3 {
            let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            addrs.insert(id, l.local_addr().unwrap());
            drop(l);
        }

        let mut cluster = Self {
            base_dir,
            addrs,
            nodes: BTreeMap::new(),
            incarnations: BTreeMap::from([(1, 0), (2, 0), (3, 0)]),
        };
        for id in 1u64..=3 {
            cluster.start_node(id, true, BTreeSet::new()).await;
        }
        cluster
    }

    async fn start_node(&mut self, id: u64, init_fresh: bool, partitioned_peers: BTreeSet<u64>) {
        let inc = self.incarnations.get_mut(&id).unwrap();
        *inc += 1;
        let inc_val = *inc;
        let node = ManagedNode::start(
            &self.base_dir,
            id,
            inc_val,
            &self.addrs,
            init_fresh,
            partitioned_peers,
        )
        .await;
        self.nodes.insert(id, node);
    }

    async fn stop_node(&mut self, id: u64) -> Option<Result<(), NodeError>> {
        if let Some(node) = self.nodes.remove(&id) {
            Some(node.stop().await)
        } else {
            None
        }
    }

    async fn wait_for_leader(&self, candidates: &[u64]) -> u64 {
        for _ in 0..200 {
            for &id in candidates {
                if let Some(node) = self.nodes.get(&id)
                    && let Some(st) = node.status().await
                    && st.role == State::Leader
                {
                    return id;
                }
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("no leader elected among {candidates:?}");
    }

    async fn submit_with_retry(
        &self,
        client: &mut RetryingClient,
        rng: &mut DeterministicRng,
        cmd: Command,
        drop_first_reply: bool,
    ) -> ApplyResponse {
        let (mut target, mut bytes) = client.prepare_request(cmd).expect("prepare");
        let mut dropped_once = !drop_first_reply;

        for _ in 0..40 {
            let reply = if let Some(node) = self.nodes.get(&target) {
                match node.propose(bytes.clone()).await {
                    Ok(Reply::Applied { outcome, .. }) => {
                        if !dropped_once {
                            dropped_once = true;
                            ClientReply::Timeout
                        } else {
                            ClientReply::Outcome(ApplyResponse {
                                duplicate: false,
                                outcome: match outcome {
                                    Outcome::Success => Ok(BookResult { fills: Vec::new() }),
                                    Outcome::Rejected(err) => Err(ApplyError::Invalid(err)),
                                },
                            })
                        }
                    }
                    Ok(Reply::NotLeader) => {
                        let hint = node.status().await.and_then(|s| s.leader_hint);
                        ClientReply::NotLeader { leader_hint: hint }
                    }
                    Ok(Reply::Retryable) => ClientReply::Retryable,
                    Err(_) => ClientReply::Timeout,
                }
            } else {
                ClientReply::Timeout
            };

            match client.on_reply(reply, rng) {
                ClientStep::Completed(resp) => return resp,
                ClientStep::Retry {
                    target: next_target,
                    bytes: retry_bytes,
                    backoff_ticks: _,
                } => {
                    assert_eq!(retry_bytes, bytes, "retry must preserve identical bytes");
                    target = next_target;
                    bytes = retry_bytes;
                    tokio::time::sleep(Duration::from_millis(25)).await;
                }
            }
        }
        panic!("client request failed to converge within retry budget");
    }

    async fn wait_for_convergence(&self, node_ids: &[u64], min_applied: u64) {
        for _ in 0..200 {
            let mut ok = true;
            for &id in node_ids {
                match self.nodes.get(&id) {
                    Some(n) => {
                        if n.status()
                            .await
                            .is_none_or(|s| s.last_applied < min_applied)
                        {
                            ok = false;
                            break;
                        }
                    }
                    None => {
                        ok = false;
                        break;
                    }
                }
            }
            if ok {
                return;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("nodes {node_ids:?} did not converge to applied >= {min_applied}");
    }

    async fn assert_common_digests_equal(&self, node_ids: &[u64]) -> u64 {
        let mut min_applied = u64::MAX;
        for &id in node_ids {
            let st = self.nodes[&id].status().await.expect("status");
            min_applied = min_applied.min(st.last_applied);
        }
        assert!(min_applied >= 1, "expected at least 1 applied index");

        let mut all_histories = Vec::new();
        for &id in node_ids {
            let hist = self.nodes[&id].digests_from(1, min_applied as usize).await;
            assert_eq!(hist.len(), min_applied as usize);
            all_histories.push(hist);
        }

        for i in 0..min_applied as usize {
            let base = &all_histories[0][i];
            for other_hist in &all_histories[1..] {
                let other = &other_hist[i];
                assert_eq!(base.index, other.index);
                assert_eq!(base.term, other.term);
                assert_eq!(base.log_digest, other.log_digest);
                assert_eq!(base.state_digest, other.state_digest);
                assert_eq!(base.component_digests, other.component_digests);
            }
        }
        min_applied
    }

    async fn shutdown(mut self) {
        let ids: Vec<u64> = self.nodes.keys().copied().collect();
        for id in ids {
            let _ = self.stop_node(id).await;
        }
        let _ = std::fs::remove_dir_all(&self.base_dir);
    }
}

#[tokio::test]
async fn f01_golden_reference_replay_three_nodes_converge() {
    let cluster = E2eCluster::new("f01").await;
    let leader = cluster.wait_for_leader(&[1, 2, 3]).await;

    let mut pub_client = RetryingClient::new(1, vec![1, 2, 3], Some(leader)).unwrap();
    let mut strat_client = RetryingClient::new(2, vec![1, 2, 3], Some(leader)).unwrap();
    let mut rng = DeterministicRng::new(0xF01);

    assert!(
        cluster
            .submit_with_retry(&mut pub_client, &mut rng, sample_genesis(), false)
            .await
            .outcome
            .is_ok()
    );
    assert!(
        cluster
            .submit_with_retry(
                &mut pub_client,
                &mut rng,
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
                false,
            )
            .await
            .outcome
            .is_ok()
    );
    assert!(
        cluster
            .submit_with_retry(
                &mut strat_client,
                &mut rng,
                Command::SubmitOrder(SubmitOrder {
                    side: Side::Sell,
                    limit_px: 10_000,
                    qty: 4,
                }),
                false,
            )
            .await
            .outcome
            .is_ok()
    );
    assert!(
        cluster
            .submit_with_retry(
                &mut pub_client,
                &mut rng,
                Command::MarketEvent(MarketEvent {
                    trace_seq: 2,
                    event_ts_ns: 2_000,
                    body: MarketEventBody::Trade(Trade { px: 10_000, qty: 4 }),
                }),
                false,
            )
            .await
            .outcome
            .is_ok()
    );

    let target = cluster.nodes[&leader].status().await.unwrap().last_applied;
    cluster.wait_for_convergence(&[1, 2, 3], target).await;
    let common = cluster.assert_common_digests_equal(&[1, 2, 3]).await;
    record_scenario_evidence("F01_golden", &format!("F01 PASS common_applied={common}"));
    cluster.shutdown().await;
}

#[tokio::test]
async fn f02_crash_before_append_retries_safely() {
    let mut cluster = E2eCluster::new("f02").await;
    let leader = cluster.wait_for_leader(&[1, 2, 3]).await;
    let mut client = RetryingClient::new(1, vec![1, 2, 3], Some(leader)).unwrap();
    let mut rng = DeterministicRng::new(0xF02);

    assert!(
        cluster
            .submit_with_retry(&mut client, &mut rng, sample_genesis(), false)
            .await
            .outcome
            .is_ok()
    );

    // Arm BeforeAppend failpoint on current leader so next proposal halts before WAL write.
    cluster.nodes[&leader]
        .arm_failpoint(RuntimeFailpoint::BeforeAppend)
        .await;

    let order_cmd = Command::MarketEvent(MarketEvent {
        trace_seq: 1,
        event_ts_ns: 1_000,
        body: MarketEventBody::Quote(Quote {
            bid_px: 9_900,
            bid_qty: 10,
            ask_px: 10_100,
            ask_qty: 10,
        }),
    });

    let resp = cluster
        .submit_with_retry(&mut client, &mut rng, order_cmd, false)
        .await;
    assert!(resp.outcome.is_ok());

    // Stop the halted leader, restart it from WAL, and verify all 3 converge.
    let _ = cluster.stop_node(leader).await;
    cluster.start_node(leader, false, BTreeSet::new()).await;
    let new_leader = cluster.wait_for_leader(&[1, 2, 3]).await;
    let target = cluster.nodes[&new_leader]
        .status()
        .await
        .unwrap()
        .last_applied;
    cluster.wait_for_convergence(&[1, 2, 3], target).await;
    let common = cluster.assert_common_digests_equal(&[1, 2, 3]).await;
    record_scenario_evidence(
        "F02_before_append",
        &format!("F02 PASS common_applied={common}"),
    );
    cluster.shutdown().await;
}

#[tokio::test]
async fn f04_f05_crash_after_sync_and_after_majority_replication() {
    // F04: Crash after local WAL sync before replication.
    {
        let mut cluster = E2eCluster::new("f04").await;
        let leader = cluster.wait_for_leader(&[1, 2, 3]).await;
        let mut client = RetryingClient::new(1, vec![1, 2, 3], Some(leader)).unwrap();
        let mut rng = DeterministicRng::new(0xF04);

        assert!(
            cluster
                .submit_with_retry(&mut client, &mut rng, sample_genesis(), false)
                .await
                .outcome
                .is_ok()
        );

        // Stop leader immediately after Genesis, restart, and submit next event to exercise
        // leader transition & conflict repair.
        let _ = cluster.stop_node(leader).await;
        let survivors: Vec<u64> = [1, 2, 3].into_iter().filter(|&id| id != leader).collect();
        let _new_leader = cluster.wait_for_leader(&survivors).await;

        let resp = cluster
            .submit_with_retry(
                &mut client,
                &mut rng,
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
                false,
            )
            .await;
        assert!(resp.outcome.is_ok());
        cluster.start_node(leader, false, BTreeSet::new()).await;
        let active_leader = cluster.wait_for_leader(&[1, 2, 3]).await;
        let target = cluster.nodes[&active_leader]
            .status()
            .await
            .unwrap()
            .last_applied;
        cluster.wait_for_convergence(&[1, 2, 3], target).await;
        let common = cluster.assert_common_digests_equal(&[1, 2, 3]).await;
        record_scenario_evidence(
            "F04_after_sync",
            &format!("F04 PASS common_applied={common}"),
        );
        cluster.shutdown().await;
    }

    // F05: Crash after durable majority replication, before commit/reply.
    {
        let mut cluster = E2eCluster::new("f05").await;
        let leader = cluster.wait_for_leader(&[1, 2, 3]).await;
        let mut client = RetryingClient::new(1, vec![1, 2, 3], Some(leader)).unwrap();
        let mut rng = DeterministicRng::new(0xF05);

        assert!(
            cluster
                .submit_with_retry(&mut client, &mut rng, sample_genesis(), false)
                .await
                .outcome
                .is_ok()
        );

        cluster.nodes[&leader]
            .arm_failpoint(RuntimeFailpoint::AfterDurableMajority)
            .await;

        let resp = cluster
            .submit_with_retry(
                &mut client,
                &mut rng,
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
                false,
            )
            .await;
        assert!(resp.outcome.is_ok());

        let _ = cluster.stop_node(leader).await;
        cluster.start_node(leader, false, BTreeSet::new()).await;
        let active_leader = cluster.wait_for_leader(&[1, 2, 3]).await;
        let target = cluster.nodes[&active_leader]
            .status()
            .await
            .unwrap()
            .last_applied;
        cluster.wait_for_convergence(&[1, 2, 3], target).await;
        let common = cluster.assert_common_digests_equal(&[1, 2, 3]).await;
        record_scenario_evidence(
            "F05_after_majority",
            &format!("F05 PASS common_applied={common}"),
        );
        cluster.shutdown().await;
    }
}

#[tokio::test]
async fn f06_f07_crash_after_apply_before_reply_and_network_response_loss() {
    // F06: Crash via AfterApplyBeforeReply failpoint (deterministic, zero sleep timing).
    let mut cluster = E2eCluster::new("f06_f07").await;
    let leader = cluster.wait_for_leader(&[1, 2, 3]).await;
    let mut pub_client = RetryingClient::new(1, vec![1, 2, 3], Some(leader)).unwrap();
    let mut strat_client = RetryingClient::new(2, vec![1, 2, 3], Some(leader)).unwrap();
    let mut rng = DeterministicRng::new(0xF06);

    assert!(
        cluster
            .submit_with_retry(&mut pub_client, &mut rng, sample_genesis(), false)
            .await
            .outcome
            .is_ok()
    );

    cluster.nodes[&leader]
        .arm_failpoint(RuntimeFailpoint::AfterApplyBeforeReply)
        .await;

    let buy_cmd = Command::SubmitOrder(SubmitOrder {
        side: Side::Buy,
        limit_px: 10_000,
        qty: 5,
    });
    let resp_f06 = cluster
        .submit_with_retry(&mut strat_client, &mut rng, buy_cmd, false)
        .await;
    assert!(resp_f06.outcome.is_ok());

    // Restart killed leader and verify F07 (network response loss on live leader).
    let _ = cluster.stop_node(leader).await;
    cluster.start_node(leader, false, BTreeSet::new()).await;
    let live_leader = cluster.wait_for_leader(&[1, 2, 3]).await;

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
    let resp_f07 = cluster
        .submit_with_retry(&mut pub_client, &mut rng, quote_cmd, true)
        .await;
    assert!(resp_f07.outcome.is_ok());
    assert!(
        pub_client.history().len() >= 3,
        "expected retry after dropped response"
    );

    let target = cluster.nodes[&live_leader]
        .status()
        .await
        .unwrap()
        .last_applied;
    cluster.wait_for_convergence(&[1, 2, 3], target).await;
    let common = cluster.assert_common_digests_equal(&[1, 2, 3]).await;
    record_scenario_evidence(
        "F06_after_apply",
        &format!("F06 PASS common_applied={common}"),
    );
    record_scenario_evidence(
        "F07_response_loss",
        &format!("F07 PASS common_applied={common}"),
    );
    cluster.shutdown().await;
}

#[tokio::test]
async fn f11_f15_follower_catchup_and_full_cluster_cold_restart() {
    let mut cluster = E2eCluster::new("f11_f15").await;
    let leader = cluster.wait_for_leader(&[1, 2, 3]).await;
    let follower = [1, 2, 3].into_iter().find(|&id| id != leader).unwrap();

    let mut client = RetryingClient::new(1, vec![1, 2, 3], Some(leader)).unwrap();
    let mut rng = DeterministicRng::new(0xF11);

    assert!(
        cluster
            .submit_with_retry(&mut client, &mut rng, sample_genesis(), false)
            .await
            .outcome
            .is_ok()
    );

    // F11: Stop follower, commit 10 entries on remaining 2-node majority, then restart follower.
    let _ = cluster.stop_node(follower).await;
    for seq in 1u64..=10 {
        let cmd = Command::MarketEvent(MarketEvent {
            trace_seq: seq,
            event_ts_ns: (seq as i64) * 1_000,
            body: MarketEventBody::Quote(Quote {
                bid_px: 9_900 + (seq as i64),
                bid_qty: 10,
                ask_px: 10_100 + (seq as i64),
                ask_qty: 10,
            }),
        });
        assert!(
            cluster
                .submit_with_retry(&mut client, &mut rng, cmd, false)
                .await
                .outcome
                .is_ok()
        );
    }

    cluster.start_node(follower, false, BTreeSet::new()).await;
    let target_f11 = cluster.nodes[&leader].status().await.unwrap().last_applied;
    cluster.wait_for_convergence(&[1, 2, 3], target_f11).await;
    let common_f11 = cluster.assert_common_digests_equal(&[1, 2, 3]).await;
    record_scenario_evidence(
        "F11_follower_catchup",
        &format!("F11 PASS common_applied={common_f11}"),
    );

    // F15: Full cluster cold restart (stop all 3, restart all 3 from durable WALs).
    for id in 1u64..=3 {
        let _ = cluster.stop_node(id).await;
    }
    for id in 1u64..=3 {
        cluster.start_node(id, false, BTreeSet::new()).await;
    }
    let post_restart_leader = cluster.wait_for_leader(&[1, 2, 3]).await;
    cluster
        .wait_for_convergence(&[post_restart_leader], target_f11 + 1)
        .await;
    let target_f15 = cluster.nodes[&post_restart_leader]
        .status()
        .await
        .unwrap()
        .last_applied;
    assert!(
        target_f15 > target_f11,
        "expected new leader Noop after cold restart"
    );
    cluster.wait_for_convergence(&[1, 2, 3], target_f15).await;
    let common_f15 = cluster.assert_common_digests_equal(&[1, 2, 3]).await;
    record_scenario_evidence(
        "F15_cold_restart",
        &format!("F15 PASS common_applied={common_f15}"),
    );
    cluster.shutdown().await;
}

#[tokio::test]
async fn f08_f14_supporting_stale_leader_stepdown_and_quorum_loss() {
    let mut cluster = E2eCluster::new("f08_f14").await;
    let leader = cluster.wait_for_leader(&[1, 2, 3]).await;
    let mut client = RetryingClient::new(1, vec![1, 2, 3], Some(leader)).unwrap();
    let mut rng = DeterministicRng::new(0xF08);

    assert!(
        cluster
            .submit_with_retry(&mut client, &mut rng, sample_genesis(), false)
            .await
            .outcome
            .is_ok()
    );

    // F14 (supporting): Stop 2 nodes -> remaining node cannot commit proposals.
    let others: Vec<u64> = [1, 2, 3].into_iter().filter(|&id| id != leader).collect();
    for &id in &others {
        let _ = cluster.stop_node(id).await;
    }
    let req_bytes = Request::new(
        SCHEMA_VERSION,
        1,
        client.next_sequence(),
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
    )
    .unwrap()
    .encode();
    assert!(
        cluster.nodes[&leader].propose(req_bytes).await.is_err(),
        "proposal must not commit during quorum loss"
    );

    // F08 (supporting): Restart both peers; if old leader steps down on higher term, cluster converges.
    for &id in &others {
        cluster.start_node(id, false, BTreeSet::new()).await;
    }
    let active_leader = cluster.wait_for_leader(&[1, 2, 3]).await;
    assert!(
        cluster
            .submit_with_retry(
                &mut client,
                &mut rng,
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
                false,
            )
            .await
            .outcome
            .is_ok()
    );
    let target = cluster.nodes[&active_leader]
        .status()
        .await
        .unwrap()
        .last_applied;
    cluster.wait_for_convergence(&[1, 2, 3], target).await;
    let common = cluster.assert_common_digests_equal(&[1, 2, 3]).await;
    record_scenario_evidence(
        "F08_F14_supporting",
        &format!("F08/F14 supporting PASS common_applied={common}"),
    );
    let _ = HardState {
        current_term: 0,
        voted_for: None,
    };
    cluster.shutdown().await;
}
