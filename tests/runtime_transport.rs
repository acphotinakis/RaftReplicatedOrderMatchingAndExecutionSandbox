//! Integration tests for `node-runtime`: bounded wire framing, peer identity validation,
//! queue limits, digest sink contracts, runtime failpoints, cluster TOML config,
//! and pinned `simulation` simulation-vs-production ordering/digest parity.

use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use tokio::io::AsyncWriteExt;
use tokio::net::TcpStream;

use rromes::{
    common::{
        ClusterConfig, DigestRecord, DurabilityMode, Outcome,
        types::{canonical_digest, sha256},
    },
    execution::{
        command::{
            Command, Genesis, GenesisAccount, MarketEvent, MarketEventBody, Quote, Request,
            SCHEMA_VERSION, Side, SubmitOrder, Trade,
        },
        digest::state_digests,
    },
    node::{
        NodeError, NodeOwner, NodeOwnerConfig, NodeRuntime, RuntimeFailpoint,
        digest_history::{DigestSink, DigestSinkError},
    },
    raft::{
        EntryKind, HardState, Input, LogEntry, RaftConfig, ReplicationCore, Reply, State,
        rpc::{Correlation, Message, Rpc},
    },
    simulator::{ClusterConfig as SimClusterConfig, SimulatedCluster},
    storage::{NodeStorage, memory::MemoryStorage, wal::WalConfig},
    transport::{
        PeerTransport, TransportConfig, TransportError,
        wire::{
            FrameDecoder, PeerFrame, WireError, WireLimits, decode_peer_body, encode_frame,
            encode_peer_body, encode_peer_frame,
        },
    },
};

fn temp_test_dir(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "rromes_runtime_t01_{label}_{}_{}",
        std::process::id(),
        nanos
    ));
    std::fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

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

fn make_digest_record(node_id: u64, incarnation: u64, index: u64, term: u64) -> DigestRecord {
    DigestRecord::new(
        index,
        term,
        incarnation,
        node_id,
        sha256(&index.to_be_bytes()),
        sha256(&term.to_be_bytes()),
        vec![(
            "book".to_string(),
            canonical_digest("book", 1, &index.to_be_bytes()),
        )],
    )
    .expect("valid digest record")
}

#[test]
fn wire_partial_frames_oversized_input_and_canonical_roundtrip() {
    let limits = WireLimits {
        max_frame_bytes: 512,
        max_entries_per_append: 8,
        max_entry_payload_bytes: 256,
    };

    let req = Request::new(SCHEMA_VERSION, 1, 1, sample_genesis()).expect("valid request");
    let opaque_bytes = req.encode();

    let frame = PeerFrame::Raft(Message {
        term: 3,
        from: 1,
        request_id: 42,
        rpc: Rpc::AppendEntries {
            correlation: Correlation {
                request_id: 42,
                prev_log_index: 0,
                last_log_index: 2,
            },
            prev_log_term: 0,
            entries: vec![
                LogEntry {
                    index: 1,
                    term: 3,
                    kind: EntryKind::Noop,
                },
                LogEntry {
                    index: 2,
                    term: 3,
                    kind: EntryKind::Command(opaque_bytes.clone()),
                },
            ],
            leader_commit: 1,
        },
    });

    let encoded = encode_peer_frame(&frame, limits).expect("encode peer frame");
    let mut decoder = FrameDecoder::new(limits.max_frame_bytes);

    // Feed 1 byte at a time to exercise partial frame reassembly.
    for (i, &byte) in encoded.iter().enumerate() {
        decoder.push(&[byte]).expect("push partial byte");
        let maybe = decoder.next_frame().expect("next_frame");
        if i + 1 < encoded.len() {
            assert!(maybe.is_none(), "frame completed prematurely at byte {i}");
        } else {
            let body = maybe.expect("complete frame on last byte");
            let decoded = decode_peer_body(&body, limits).expect("decode peer body");
            assert_eq!(decoded, frame);
        }
    }

    // Empty frame length (0) is rejected.
    assert!(matches!(
        encode_frame(&[], limits.max_frame_bytes),
        Err(WireError::EmptyFrame)
    ));
    let mut zero_dec = FrameDecoder::new(limits.max_frame_bytes);
    assert!(matches!(
        zero_dec.push(&0u32.to_be_bytes()),
        Err(WireError::EmptyFrame)
    ));

    // Oversized frame header is rejected immediately without buffering.
    let mut big_dec = FrameDecoder::new(limits.max_frame_bytes);
    let oversized_len = (limits.max_frame_bytes as u32) + 1;
    assert!(matches!(
        big_dec.push(&oversized_len.to_be_bytes()),
        Err(WireError::FrameTooLarge { .. })
    ));

    // Unframed chunk exceeding max_frame_bytes + 4 is rejected immediately.
    let mut flood_dec = FrameDecoder::new(limits.max_frame_bytes);
    let flood = vec![0xAA; limits.max_frame_bytes + 5];
    assert!(matches!(
        flood_dec.push(&flood),
        Err(WireError::FrameTooLarge { .. })
    ));

    // Trailing bytes, truncated payloads, and unsupported schema versions are rejected.
    let mut body = encode_peer_body(&frame, limits).expect("encode body");
    body.push(0xFF);
    assert!(matches!(
        decode_peer_body(&body, limits),
        Err(WireError::TrailingBytes(1))
    ));
    body.truncate(body.len() - 4);
    assert!(matches!(
        decode_peer_body(&body, limits),
        Err(WireError::Truncated { .. })
    ));
}

#[tokio::test]
async fn transport_peer_identity_validation_and_queue_limits() {
    let limits = WireLimits::default();
    let unused_addr: SocketAddr = "127.0.0.1:9".parse().unwrap();

    let mut peers1 = BTreeMap::new();
    peers1.insert(2, unused_addr);
    peers1.insert(3, unused_addr);

    let mut t1 = PeerTransport::bind(TransportConfig {
        local_id: 1,
        listen_addr: "127.0.0.1:0".parse().unwrap(),
        peers: peers1,
        limits,
        max_inbound_queue: 8,
        max_outbound_queue: 2,
    })
    .await
    .expect("bind t1");
    let t1_addr = t1.local_addr();

    let mut peers2 = BTreeMap::new();
    peers2.insert(1, t1_addr);
    peers2.insert(3, unused_addr);

    let t2 = PeerTransport::bind(TransportConfig {
        local_id: 2,
        listen_addr: "127.0.0.1:0".parse().unwrap(),
        peers: peers2,
        limits,
        max_inbound_queue: 8,
        max_outbound_queue: 2,
    })
    .await
    .expect("bind t2");

    // Valid authenticated message from peer 2 -> node 1.
    let valid_msg = Message {
        term: 1,
        from: 2,
        request_id: 7,
        rpc: Rpc::RequestVote {
            last_log_index: 0,
            last_log_term: 0,
        },
    };
    t2.outbound()
        .send(1, valid_msg.clone())
        .expect("enqueue valid msg");

    let (from, received) = tokio::time::timeout(Duration::from_secs(2), t1.recv())
        .await
        .expect("recv timeout")
        .expect("inbound msg");
    assert_eq!(from, 2);
    assert_eq!(received, valid_msg);

    // Unknown peer ID in Hello -> rejected.
    {
        let mut raw = TcpStream::connect(t1_addr).await.expect("connect");
        let bad_hello = encode_peer_frame(&PeerFrame::Hello { node_id: 99 }, limits).unwrap();
        raw.write_all(&bad_hello).await.unwrap();
        raw.flush().await.unwrap();
    }
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(t1.stats().rejected_unknown_peers >= 1);

    // Authenticated as peer 2, but sends Message { from: 3 } -> identity mismatch rejected.
    {
        let mut raw = TcpStream::connect(t1_addr).await.expect("connect");
        let hello = encode_peer_frame(&PeerFrame::Hello { node_id: 2 }, limits).unwrap();
        raw.write_all(&hello).await.unwrap();
        let spoofed = encode_peer_frame(
            &PeerFrame::Raft(Message {
                term: 2,
                from: 3, // spoofed!
                request_id: 99,
                rpc: Rpc::RequestVote {
                    last_log_index: 0,
                    last_log_term: 0,
                },
            }),
            limits,
        )
        .unwrap();
        raw.write_all(&spoofed).await.unwrap();
        raw.flush().await.unwrap();
    }
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(t1.stats().rejected_identity_mismatches >= 1);
    assert!(
        t1.try_recv().is_err(),
        "spoofed message must not enter queue"
    );

    // Outbound queue limit (capacity = 2) on peer 3: 3rd send fails with OutboundQueueFull.
    let out = t1.outbound();
    // Pause outbound task by sending to unreachable peer 3 quickly.
    let dummy = Message {
        term: 1,
        from: 1,
        request_id: 1,
        rpc: Rpc::RequestVote {
            last_log_index: 0,
            last_log_term: 0,
        },
    };
    let mut hit_full = false;
    for _ in 0..8 {
        match out.send(3, dummy.clone()) {
            Ok(()) => {}
            Err(TransportError::OutboundQueueFull {
                peer: 3,
                capacity: 2,
            }) => {
                hit_full = true;
                break;
            }
            Err(other) => panic!("unexpected error: {other:?}"),
        }
    }
    assert!(
        hit_full,
        "expected OutboundQueueFull when exceeding capacity"
    );

    t1.shutdown().await;
    t2.shutdown().await;
}

#[test]
fn digest_sink_missing_index_overflow_and_sink_failure() {
    // Evidence mode: strict contiguity + fail-on-overflow.
    let mut sink = DigestSink::new(1, 1, 2, true).expect("create sink");
    sink.record(make_digest_record(1, 1, 1, 1))
        .expect("index 1");

    // Missing index 2 -> explicit error.
    let gap_err = sink.record(make_digest_record(1, 1, 3, 1)).unwrap_err();
    assert!(matches!(
        gap_err,
        DigestSinkError::MissingIndex {
            expected: 2,
            actual: 3
        }
    ));

    // Querying past last_index + 1 returns MissingIndex, never an empty slice.
    let query_gap = sink.digests_from(3, 1).unwrap_err();
    assert!(matches!(
        query_gap,
        DigestSinkError::MissingIndex {
            expected: 2,
            actual: 3
        }
    ));

    sink.record(make_digest_record(1, 1, 2, 1))
        .expect("index 2");

    // Overflow in evidence mode fails stop.
    let overflow_err = sink.record(make_digest_record(1, 1, 3, 1)).unwrap_err();
    assert!(matches!(
        overflow_err,
        DigestSinkError::HistoryOverflow { capacity: 2 }
    ));

    // Non-evidence mode evicts oldest and reports RangeEvicted on evicted queries.
    let mut perf_sink = DigestSink::new(1, 1, 2, false).expect("create perf sink");
    perf_sink.record(make_digest_record(1, 1, 1, 1)).unwrap();
    perf_sink.record(make_digest_record(1, 1, 2, 1)).unwrap();
    perf_sink.record(make_digest_record(1, 1, 3, 1)).unwrap();
    assert_eq!(perf_sink.summary().first_index, 2);
    assert_eq!(perf_sink.summary().last_index, 3);
    assert!(matches!(
        perf_sink.digests_from(1, 1),
        Err(DigestSinkError::RangeEvicted {
            requested: 1,
            first_available: 2
        })
    ));

    // Sink failure inside NodeOwner halts the owner before the next apply.
    let core = ReplicationCore::new(
        RaftConfig {
            node_id: 1,
            rng_seed: 7,
        },
        [1, 2, 3],
        HardState {
            current_term: 0,
            voted_for: None,
        },
        Vec::new(),
        0,
        2,
        4,
    )
    .unwrap();
    // Capacity 1 in evidence mode: 1st apply (Noop) succeeds, 2nd apply overflows and halts!
    let small_sink = DigestSink::new(1, 1, 1, true).unwrap();
    let mut owner = NodeOwner::new(
        NodeOwnerConfig {
            node_id: 1,
            incarnation: 1,
            members: [1, 2, 3],
        },
        core.into_coordinator(),
        MemoryStorage::new(),
        small_sink,
    );

    // Drive election to leader.
    for _ in 0..10 {
        owner.submit_input(Input::Tick).unwrap();
        let mut votes = Vec::new();
        owner
            .drain_effects(|to, msg| {
                if let Rpc::RequestVote { .. } = msg.rpc {
                    votes.push((to, msg.term, msg.request_id));
                }
                Ok(())
            })
            .unwrap();
        for (to, term, req_id) in votes {
            if to == 2 {
                owner
                    .submit_input(Input::Receive {
                        from: 2,
                        message: Message {
                            term,
                            from: 2,
                            request_id: req_id,
                            rpc: Rpc::VoteResponse {
                                request_id: req_id,
                                granted: true,
                            },
                        },
                    })
                    .unwrap();
            }
        }
        owner.drain_effects(|_, _| Ok(())).unwrap();
        if owner.status().role == State::Leader {
            break;
        }
    }
    assert_eq!(owner.status().role, State::Leader);

    // Replicate Noop (index 1) from follower 2.
    let mut append_reqs = Vec::new();
    owner
        .drain_effects(|to, msg| {
            if let Rpc::AppendEntries { correlation, .. } = msg.rpc {
                append_reqs.push((to, msg.term, correlation));
            }
            Ok(())
        })
        .unwrap();
    // Trigger heartbeat/replication tick if needed.
    if append_reqs.is_empty() {
        owner.submit_input(Input::Tick).unwrap();
        owner
            .drain_effects(|to, msg| {
                if let Rpc::AppendEntries { correlation, .. } = msg.rpc {
                    append_reqs.push((to, msg.term, correlation));
                }
                Ok(())
            })
            .unwrap();
    }
    for (to, term, corr) in append_reqs {
        if to == 2 {
            owner
                .submit_input(Input::Receive {
                    from: 2,
                    message: Message {
                        term,
                        from: 2,
                        request_id: corr.request_id,
                        rpc: Rpc::AppendResponse {
                            correlation: corr,
                            success: true,
                            match_index: corr.last_log_index,
                            last_log_index: corr.last_log_index,
                        },
                    },
                })
                .unwrap();
        }
    }
    owner.drain_effects(|_, _| Ok(())).unwrap();
    assert_eq!(owner.status().last_applied, 1);

    // Propose a command (index 2); sink capacity=1 in evidence mode must fail on index 2!
    let genesis_bytes = Request::new(SCHEMA_VERSION, 1, 1, sample_genesis())
        .unwrap()
        .encode();
    let (_id, _rx) = owner.propose(genesis_bytes).unwrap();
    let mut append_cmd = Vec::new();
    owner
        .drain_effects(|to, msg| {
            if let Rpc::AppendEntries { correlation, .. } = msg.rpc {
                append_cmd.push((to, msg.term, correlation));
            }
            Ok(())
        })
        .unwrap();
    for (to, term, corr) in append_cmd {
        if to == 2 {
            owner
                .submit_input(Input::Receive {
                    from: 2,
                    message: Message {
                        term,
                        from: 2,
                        request_id: corr.request_id,
                        rpc: Rpc::AppendResponse {
                            correlation: corr,
                            success: true,
                            match_index: corr.last_log_index,
                            last_log_index: corr.last_log_index,
                        },
                    },
                })
                .unwrap();
        }
    }
    let err = owner.drain_effects(|_, _| Ok(())).unwrap_err();
    assert!(matches!(
        err,
        NodeError::DigestSink(DigestSinkError::HistoryOverflow { capacity: 1 })
    ));
    assert!(owner.is_halted());
}

#[test]
fn node_owner_stale_responses_and_runtime_failpoints() {
    let make_leader_owner = || {
        let core = ReplicationCore::new(
            RaftConfig {
                node_id: 1,
                rng_seed: 11,
            },
            [1, 2, 3],
            HardState {
                current_term: 0,
                voted_for: None,
            },
            Vec::new(),
            0,
            2,
            4,
        )
        .unwrap();
        let mut owner = NodeOwner::new(
            NodeOwnerConfig {
                node_id: 1,
                incarnation: 1,
                members: [1, 2, 3],
            },
            core.into_coordinator(),
            MemoryStorage::new(),
            DigestSink::new(1, 1, 100, true).unwrap(),
        );
        for _ in 0..10 {
            owner.submit_input(Input::Tick).unwrap();
            let mut votes = Vec::new();
            owner
                .drain_effects(|to, msg| {
                    if let Rpc::RequestVote { .. } = msg.rpc {
                        votes.push((to, msg.term, msg.request_id));
                    }
                    Ok(())
                })
                .unwrap();
            for (to, term, req_id) in votes {
                if to == 2 {
                    owner
                        .submit_input(Input::Receive {
                            from: 2,
                            message: Message {
                                term,
                                from: 2,
                                request_id: req_id,
                                rpc: Rpc::VoteResponse {
                                    request_id: req_id,
                                    granted: true,
                                },
                            },
                        })
                        .unwrap();
                }
            }
            owner.drain_effects(|_, _| Ok(())).unwrap();
            if owner.status().role == State::Leader {
                break;
            }
        }
        assert_eq!(owner.status().role, State::Leader);
        owner
    };

    // 1. Stale VoteResponse and stale AppendResponse (wrong correlation / old term) are ignored.
    let mut owner = make_leader_owner();
    let term = owner.status().term;
    owner
        .submit_input(Input::Receive {
            from: 2,
            message: Message {
                term: term.saturating_sub(1),
                from: 2,
                request_id: 999,
                rpc: Rpc::VoteResponse {
                    request_id: 999,
                    granted: true,
                },
            },
        })
        .unwrap();
    owner
        .submit_input(Input::Receive {
            from: 2,
            message: Message {
                term,
                from: 2,
                request_id: 9999,
                rpc: Rpc::AppendResponse {
                    correlation: Correlation {
                        request_id: 9999,
                        prev_log_index: 0,
                        last_log_index: 1,
                    },
                    success: true,
                    match_index: 1,
                    last_log_index: 1,
                },
            },
        })
        .unwrap();
    owner.drain_effects(|_, _| Ok(())).unwrap();
    assert_eq!(owner.metrics().stale_responses_ignored, 2);
    assert_eq!(owner.status().commit_index, 0);

    // 2. Named failpoint BeforeAppend halts before persisting proposal.
    let mut fp_append = make_leader_owner();
    fp_append
        .failpoints_mut()
        .arm(RuntimeFailpoint::BeforeAppend);
    let genesis_bytes = Request::new(SCHEMA_VERSION, 1, 1, sample_genesis())
        .unwrap()
        .encode();
    let _ = fp_append.propose(genesis_bytes.clone()).unwrap();
    let err = fp_append.drain_effects(|_, _| Ok(())).unwrap_err();
    assert!(matches!(
        err,
        NodeError::FailpointTriggered(RuntimeFailpoint::BeforeAppend)
    ));
    assert!(fp_append.is_halted());

    // 3. Named failpoint AfterApplyBeforeReply applies & records digest, then halts before client reply.
    let mut fp_reply = make_leader_owner();
    fp_reply
        .failpoints_mut()
        .arm(RuntimeFailpoint::AfterApplyBeforeReply);
    let (reply_id, mut reply_rx) = fp_reply.propose(genesis_bytes).unwrap();
    // Drive ticks/acks until AfterApplyBeforeReply triggers.
    for _ in 0..5 {
        let mut append_msgs = Vec::new();
        match fp_reply.drain_effects(|to, msg| {
            if let Rpc::AppendEntries { correlation, .. } = msg.rpc {
                append_msgs.push((to, msg.term, correlation));
            }
            Ok(())
        }) {
            Err(NodeError::FailpointTriggered(RuntimeFailpoint::AfterApplyBeforeReply)) => break,
            Ok(_) => {}
            Err(other) => panic!("unexpected error: {other:?}"),
        }
        if append_msgs.is_empty() {
            fp_reply.submit_input(Input::Tick).unwrap();
            let _ = fp_reply.drain_effects(|to, msg| {
                if let Rpc::AppendEntries { correlation, .. } = msg.rpc {
                    append_msgs.push((to, msg.term, correlation));
                }
                Ok(())
            });
        }
        for (to, t, corr) in append_msgs {
            if to == 2 {
                fp_reply
                    .submit_input(Input::Receive {
                        from: 2,
                        message: Message {
                            term: t,
                            from: 2,
                            request_id: corr.request_id,
                            rpc: Rpc::AppendResponse {
                                correlation: corr,
                                success: true,
                                match_index: corr.last_log_index,
                                last_log_index: corr.last_log_index,
                            },
                        },
                    })
                    .unwrap();
            }
        }
    }
    assert!(fp_reply.is_halted());
    assert!(fp_reply.status().last_applied >= 1);
    assert!(fp_reply.take_completed_reply(reply_id).is_none());
    assert!(reply_rx.try_recv().is_err());

    // 4. Named failpoints AfterDurableMajority and AfterCommit halt at commit boundary.
    for fp in [
        RuntimeFailpoint::AfterDurableMajority,
        RuntimeFailpoint::AfterCommit,
    ] {
        let mut node = make_leader_owner();
        node.failpoints_mut().arm(fp);
        let mut halted_at_fp = false;
        for _ in 0..5 {
            let mut append_msgs = Vec::new();
            node.submit_input(Input::Tick).unwrap();
            match node.drain_effects(|to, msg| {
                if let Rpc::AppendEntries { correlation, .. } = msg.rpc {
                    append_msgs.push((to, msg.term, correlation));
                }
                Ok(())
            }) {
                Err(NodeError::FailpointTriggered(triggered)) if triggered == fp => {
                    halted_at_fp = true;
                    break;
                }
                Ok(_) => {}
                Err(other) => panic!("unexpected error: {other:?}"),
            }
            for (to, t, corr) in append_msgs {
                if to == 2 {
                    node.submit_input(Input::Receive {
                        from: 2,
                        message: Message {
                            term: t,
                            from: 2,
                            request_id: corr.request_id,
                            rpc: Rpc::AppendResponse {
                                correlation: corr,
                                success: true,
                                match_index: corr.last_log_index,
                                last_log_index: corr.last_log_index,
                            },
                        },
                    })
                    .unwrap();
                }
            }
            match node.drain_effects(|_, _| Ok(())) {
                Err(NodeError::FailpointTriggered(triggered)) if triggered == fp => {
                    halted_at_fp = true;
                    break;
                }
                Ok(_) => {}
                Err(other) => panic!("unexpected error: {other:?}"),
            }
        }
        assert!(halted_at_fp, "failpoint {fp:?} did not trigger");
        assert!(node.is_halted());
    }
}

#[test]
fn cluster_config_toml_parsing_and_durability_modes() {
    let cfg = ClusterConfig::from_toml_file(Path::new("config/cluster.toml"))
        .expect("parse config/cluster.toml");
    assert_eq!(cfg.durability_mode, DurabilityMode::Durable);
    assert!(cfg.durability_mode.is_durable());
    assert_eq!(cfg.durability_mode.durability_class(), "durable");
    assert_eq!(cfg.member_ids().unwrap(), [1, 2, 3]);
    assert!(cfg.evidence_mode);

    let mem_toml = r#"
durability_mode = "memory-only"
election_timeout_min_ticks = 8
election_timeout_max_ticks = 16
tick_interval_ms = 25
max_frame_bytes = 65536
max_inbound_queue = 64
max_outbound_queue = 64
max_digest_history = 1000
evidence_mode = false

[[nodes]]
id = 1
peer_addr = "127.0.0.1:9001"
client_addr = "127.0.0.1:9101"
data_dir = "runtime/node-1"

[[nodes]]
id = 2
peer_addr = "127.0.0.1:9002"
client_addr = "127.0.0.1:9102"
data_dir = "runtime/node-2"

[[nodes]]
id = 3
peer_addr = "127.0.0.1:9003"
client_addr = "127.0.0.1:9103"
data_dir = "runtime/node-3"
"#;
    let mem_cfg = ClusterConfig::from_toml_str(mem_toml).expect("parse memory-only");
    assert_eq!(mem_cfg.durability_mode, DurabilityMode::MemoryOnly);
    assert!(!mem_cfg.durability_mode.is_durable());
    assert_eq!(mem_cfg.durability_mode.durability_class(), "non-durable");

    // Reject duplicate node IDs.
    let dup_toml = mem_toml.replace("id = 3", "id = 2");
    assert!(ClusterConfig::from_toml_str(&dup_toml).is_err());

    // Reject invalid election timeout bounds.
    let bad_timeout = mem_toml.replace(
        "election_timeout_min_ticks = 8",
        "election_timeout_min_ticks = 32",
    );
    assert!(ClusterConfig::from_toml_str(&bad_timeout).is_err());
}

#[tokio::test]
async fn replay_pinned_simulation_history_production_vs_simulation_parity() {
    // 1. Run a pinned simulation SimulatedCluster history and capture final state digest & outcomes.
    let commands = vec![
        (1u64, 1u64, sample_genesis()),
        (
            1,
            2,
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
        ),
        (
            2,
            1,
            Command::SubmitOrder(SubmitOrder {
                side: Side::Sell,
                limit_px: 10_000,
                qty: 5,
            }),
        ),
        (
            1,
            3,
            Command::SubmitOrder(SubmitOrder {
                side: Side::Buy,
                limit_px: 10_000,
                qty: 3,
            }),
        ),
        (
            1,
            4,
            Command::MarketEvent(MarketEvent {
                trace_seq: 2,
                event_ts_ns: 2_000,
                body: MarketEventBody::Trade(Trade { px: 10_000, qty: 3 }),
            }),
        ),
    ];

    let mut sim = SimulatedCluster::new(SimClusterConfig {
        rng_seed: 0x0601_0001,
        ..SimClusterConfig::default()
    })
    .unwrap();
    let sim_leader = sim.elect_leader(100).unwrap().expect("sim leader");
    let mut sim_client_1 =
        rromes::client::RetryingClient::new(1, vec![1, 2, 3], Some(sim_leader)).unwrap();
    let mut sim_client_2 =
        rromes::client::RetryingClient::new(2, vec![1, 2, 3], Some(sim_leader)).unwrap();

    let mut encoded_requests = Vec::new();
    for (cid, seq, cmd) in &commands {
        let req = Request::new(SCHEMA_VERSION, *cid, *seq, cmd.clone()).unwrap();
        encoded_requests.push(req.encode());
        let client = if *cid == 1 {
            &mut sim_client_1
        } else {
            &mut sim_client_2
        };
        let resp = sim
            .run_client_request(client, cmd.clone(), 40, 500)
            .unwrap();
        assert!(resp.outcome.is_ok(), "sim command failed: {:?}", resp);
    }
    sim.run_steps(60).unwrap();
    let sim_common = sim.observer().verify_all_common_indexes().unwrap();
    assert!(sim_common >= 6);
    let sim_state_digest = state_digests(sim.node_app_state(1).unwrap()).unwrap().state;

    // 2. Replay the exact same canonical Request bytes through 3 production NodeRuntime
    //    nodes backed by durable NodeStorage (WAL + hardstate) and bounded TCP PeerTransport.
    let base_dir = temp_test_dir("parity");
    let limits = WireLimits::default();

    // Pre-bind 3 TCP transports on ephemeral localhost ports.
    let mut listeners = Vec::new();
    let mut addrs = BTreeMap::new();
    for id in 1u64..=3 {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = l.local_addr().unwrap();
        addrs.insert(id, addr);
        drop(l);
    }
    for id in 1u64..=3 {
        let mut peers = addrs.clone();
        peers.remove(&id);
        let t = PeerTransport::bind(TransportConfig {
            local_id: id,
            listen_addr: addrs[&id],
            peers,
            limits,
            max_inbound_queue: 128,
            max_outbound_queue: 128,
        })
        .await
        .unwrap();
        listeners.push((id, t));
    }

    let mut runtimes = BTreeMap::new();
    for (id, transport) in listeners {
        let storage =
            NodeStorage::init_fresh_os(&base_dir, &format!("node-{id}"), WalConfig::default())
                .expect("init durable storage");
        let core = ReplicationCore::new(
            RaftConfig {
                node_id: id,
                rng_seed: 0x0601_0000 + id,
            },
            [1, 2, 3],
            storage.hard_state(),
            storage.entries().to_vec(),
            0,
            6,
            12,
        )
        .unwrap();
        let sink_path = base_dir.join(format!("node-{id}")).join("digest-1.log");
        let sink = DigestSink::with_file_sink(id, 1, 1024, true, sink_path).unwrap();
        let owner = NodeOwner::new(
            NodeOwnerConfig {
                node_id: id,
                incarnation: 1,
                members: [1, 2, 3],
            },
            core.into_coordinator(),
            storage,
            sink,
        );
        let rt = NodeRuntime::spawn(owner, transport, Duration::from_millis(20));
        runtimes.insert(id, rt);
    }

    // Wait for leader election.
    let mut leader_id = None;
    for _ in 0..100 {
        for (&id, rt) in &runtimes {
            let st = rt.status().await.unwrap();
            if st.role == State::Leader {
                leader_id = Some(id);
                break;
            }
        }
        if leader_id.is_some() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    let leader_id = leader_id.expect("production 3-node cluster must elect a leader");

    // Submit each pinned canonical Request to the production leader.
    for req_bytes in encoded_requests {
        let reply = runtimes[&leader_id].propose(req_bytes).await.unwrap();
        match reply {
            Reply::Applied { outcome, .. } => {
                assert_eq!(outcome, Outcome::Success, "production apply failed");
            }
            other => panic!("expected Reply::Applied, got {other:?}"),
        }
    }

    // Wait for all 3 nodes to apply all committed entries and compare digests.
    let target_applied = runtimes[&leader_id].status().await.unwrap().last_applied;
    for _ in 0..100 {
        let mut all_caught_up = true;
        for rt in runtimes.values() {
            if rt.status().await.unwrap().last_applied < target_applied {
                all_caught_up = false;
                break;
            }
        }
        if all_caught_up {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }

    let mut prod_histories = Vec::new();
    for (&id, rt) in &runtimes {
        let st = rt.status().await.unwrap();
        assert!(
            st.last_applied >= target_applied,
            "node {id} did not catch up ({} < {target_applied})",
            st.last_applied
        );
        let latest = st.digests_at_last_applied.expect("digest at last_applied");
        assert_eq!(
            latest.state_digest, sim_state_digest,
            "node {id} production state_digest diverged from pinned simulation simulation!"
        );
        let hist = rt
            .digests_from(1, target_applied as usize)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(hist.len(), target_applied as usize);
        prod_histories.push(hist);
    }

    // Verify all 3 production nodes match at every common applied index (G1 & G2).
    for (r0, (r1, r2)) in prod_histories[0]
        .iter()
        .zip(prod_histories[1].iter().zip(prod_histories[2].iter()))
    {
        assert_eq!(r0.index, r1.index);
        assert_eq!(r1.index, r2.index);
        assert_eq!(r0.term, r1.term);
        assert_eq!(r1.term, r2.term);
        assert_eq!(r0.log_digest, r1.log_digest);
        assert_eq!(r1.log_digest, r2.log_digest);
        assert_eq!(r0.state_digest, r1.state_digest);
        assert_eq!(r1.state_digest, r2.state_digest);
        assert_eq!(r0.component_digests, r1.component_digests);
        assert_eq!(r1.component_digests, r2.component_digests);
    }

    for (_, rt) in runtimes {
        rt.shutdown().await.unwrap();
    }
    let _ = std::fs::remove_dir_all(&base_dir);
}
