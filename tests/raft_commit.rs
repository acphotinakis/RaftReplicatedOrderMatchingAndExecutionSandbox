//! Deterministic commit, leader Noop, ordered apply, and step-down fixtures.
use rromes::Outcome;
use rromes::raft::{
    Effect, EffectCoordinator, EntryKind, HardState, Input, LogEntry, PersistToken, ProtocolError,
    RaftConfig, RaftCore, ReplicationCore, Reply, State,
    rpc::{Correlation, Message, Rpc},
};

type Owner = EffectCoordinator<ReplicationCore>;

fn entry(index: u64, term: u64) -> LogEntry {
    LogEntry {
        index,
        term,
        kind: EntryKind::Command(vec![index as u8]),
    }
}

fn owner(entries: Vec<LogEntry>, term: u64, committed: u64) -> Owner {
    ReplicationCore::new(
        RaftConfig {
            node_id: 1,
            rng_seed: 7,
        },
        [1, 2, 3],
        HardState {
            current_term: term,
            voted_for: None,
        },
        entries,
        committed,
        1,
        1,
    )
    .unwrap()
    .into_coordinator()
}

fn drain_non_apply(o: &mut Owner) -> Vec<Effect> {
    let mut out = Vec::new();
    while let Some(effect) = o.next_effect().unwrap() {
        out.push(effect);
    }
    out
}

fn sync_next(o: &mut Owner) -> PersistToken {
    let Some(Effect::Persist(batch)) = o.next_effect().unwrap() else {
        panic!("expected Effect::Persist");
    };
    assert_eq!(o.next_effect().unwrap(), None);
    let token = batch.token;
    o.submit(Input::PersistCompleted(token)).unwrap();
    token
}

fn elect_leader(entries: Vec<LogEntry>, initial_term: u64) -> Owner {
    let mut o = owner(entries, initial_term, 0);
    o.submit(Input::Tick).unwrap();
    sync_next(&mut o);
    drain_non_apply(&mut o);
    let term = o.core().status().term;
    o.submit(Input::Receive {
        from: 2,
        message: Message {
            from: 2,
            term,
            request_id: term,
            rpc: Rpc::VoteResponse {
                request_id: term,
                granted: true,
            },
        },
    })
    .unwrap();
    assert_eq!(o.core().status().role, State::Leader);
    o
}

fn append_reply(o: &mut Owner, peer: u64, c: Correlation, success: bool, match_index: u64) {
    let term = o.core().status().term;
    o.submit(Input::Receive {
        from: peer,
        message: Message {
            from: peer,
            term,
            request_id: c.request_id,
            rpc: Rpc::AppendResponse {
                correlation: c,
                success,
                match_index,
                last_log_index: match_index,
            },
        },
    })
    .unwrap();
}

#[test]
fn no_dependent_send_or_self_quorum_credit_before_persistence_completion() {
    let mut o = elect_leader(vec![], 3);
    // Leader appended Noop at index 1, but persistence has not completed yet.
    assert_eq!(o.core().log().last_index(), 1);
    assert_eq!(o.core().self_synchronized_index(), 0);
    assert_eq!(o.core().status().commit_index, 0);

    let Some(Effect::Persist(noop_batch)) = o.next_effect().unwrap() else {
        panic!("expected Persist for leader Noop");
    };
    assert_eq!(noop_batch.append.len(), 1);
    assert_eq!(noop_batch.append[0].kind, EntryKind::Noop);
    // Dependent AppendEntries cannot be released before PersistCompleted.
    assert_eq!(o.next_effect().unwrap(), None);

    o.submit(Input::PersistCompleted(noop_batch.token)).unwrap();
    assert_eq!(o.core().self_synchronized_index(), 1);
    let effects = drain_non_apply(&mut o);
    assert!(effects.iter().any(|e| matches!(
        e,
        Effect::Send(
            2,
            Message {
                rpc: Rpc::AppendEntries { .. },
                ..
            }
        )
    )));

    let c = o.core().progress(2).unwrap().inflight.unwrap();
    append_reply(&mut o, 2, c, true, c.last_log_index);
    assert_eq!(o.core().status().commit_index, 1);
    assert_eq!(
        o.next_effect().unwrap(),
        Some(Effect::Apply(rromes::raft::Apply {
            entry: LogEntry {
                index: 1,
                term: 4,
                kind: EntryKind::Noop,
            },
            proposal: None,
        }))
    );
    o.submit(Input::Applied {
        index: 1,
        outcome: Outcome::Success,
    })
    .unwrap();

    // Propose a command and verify PersistFailed halts without sends or commit advancement.
    o.submit(Input::Propose {
        bytes: vec![42],
        reply_to: 100,
    })
    .unwrap();
    assert_eq!(o.core().log().last_index(), 2);
    assert_eq!(o.core().self_synchronized_index(), 1);
    let Some(Effect::Persist(cmd_batch)) = o.next_effect().unwrap() else {
        panic!("expected Persist for proposed command");
    };
    assert_eq!(o.next_effect().unwrap(), None);
    assert_eq!(
        o.submit(Input::PersistFailed(cmd_batch.token)),
        Err(ProtocolError::PersistenceFailed)
    );
    assert_eq!(o.next_effect(), Err(ProtocolError::Halted));
    assert_eq!(o.core().status().commit_index, 1);
}

#[test]
fn current_term_commitment_rule_blocks_direct_prior_term_commit() {
    // 64 prior-term entries (term 2), so the first replication batch (max 64)
    // contains only term-2 entries, while Noop is at index 65 (term 4).
    let prior: Vec<LogEntry> = (1..=64).map(|i| entry(i, 2)).collect();
    let mut o = elect_leader(prior, 3);
    sync_next(&mut o);
    drain_non_apply(&mut o);

    // Peer 2 rejects prev_log_index=64 with hint=0, causing leader to backtrack to next_index=1.
    let initial = o.core().progress(2).unwrap().inflight.unwrap();
    assert_eq!(initial.prev_log_index, 64);
    append_reply(&mut o, 2, initial, false, 0);
    drain_non_apply(&mut o);

    let batch1 = o.core().progress(2).unwrap().inflight.unwrap();
    assert_eq!(batch1.prev_log_index, 0);
    assert_eq!(batch1.last_log_index, 64);
    append_reply(&mut o, 2, batch1, true, 64);

    // Majority (self + peer 2) has indexes 1..=64, but all are from term 2 != current_term (4).
    assert_eq!(o.core().progress(2).unwrap().match_index, 64);
    assert_eq!(o.core().status().commit_index, 0);
    assert_eq!(o.core().status().commit_term, None);
    drain_non_apply(&mut o);
    assert_eq!(o.next_effect().unwrap(), None);

    // Next batch sends index 65 (Noop in term 4). Acking it commits 65 and all prior entries.
    let batch2 = o.core().progress(2).unwrap().inflight.unwrap();
    assert_eq!(batch2.prev_log_index, 64);
    assert_eq!(batch2.last_log_index, 65);
    append_reply(&mut o, 2, batch2, true, 65);

    assert_eq!(o.core().status().commit_index, 65);
    assert_eq!(o.core().status().commit_term, Some(4));
}

#[test]
fn leader_noop_advances_prior_term_prefix_and_delivers_in_order() {
    let mut o = elect_leader(vec![entry(1, 1), entry(2, 2)], 3);
    sync_next(&mut o);
    drain_non_apply(&mut o);

    assert_eq!(o.core().log().entries().len(), 3);
    assert_eq!(o.core().log().entries()[2].kind, EntryKind::Noop);
    assert_eq!(o.core().log().entries()[2].term, 4);

    let c = o.core().progress(2).unwrap().inflight.unwrap();
    append_reply(&mut o, 2, c, true, c.last_log_index);
    assert_eq!(o.core().status().commit_index, 3);
    assert_eq!(o.core().status().commit_term, Some(4));

    for idx in 1..=3 {
        let Some(Effect::Apply(delivery)) = o.next_effect().unwrap() else {
            panic!("expected Apply({idx})");
        };
        assert_eq!(delivery.entry.index, idx);
        assert_eq!(o.next_effect().unwrap(), None);
        o.submit(Input::Applied {
            index: idx,
            outcome: Outcome::Success,
        })
        .unwrap();
        assert_eq!(o.core().last_applied(), idx);
    }
    assert_eq!(o.next_effect().unwrap(), None);
}

#[test]
fn delayed_apply_remains_contiguous_without_duplicate_inflight_delivery() {
    let mut o = elect_leader(vec![], 3);
    sync_next(&mut o);
    drain_non_apply(&mut o);
    let c1 = o.core().progress(2).unwrap().inflight.unwrap();
    append_reply(&mut o, 2, c1, true, 1);

    // Apply(1) (Noop) is now in-flight; leave it uncompleted while committing commands 2 and 3.
    let Some(Effect::Apply(a1)) = o.next_effect().unwrap() else {
        panic!("expected Apply(1)");
    };
    assert_eq!(a1.entry.index, 1);
    assert_eq!(o.next_effect().unwrap(), None);

    // Propose 2 and 3 while Apply(1) is still in-flight (persist batches complete before Apply(2) is queued).
    o.submit(Input::Propose {
        bytes: vec![10],
        reply_to: 501,
    })
    .unwrap();
    sync_next(&mut o);
    drain_non_apply(&mut o);

    o.submit(Input::Propose {
        bytes: vec![20],
        reply_to: 502,
    })
    .unwrap();
    sync_next(&mut o);
    drain_non_apply(&mut o);

    // Peer 2 acks 2, then acks 3 -> commit_index advances to 3, but Apply(2) cannot be delivered yet.
    let c2 = o.core().progress(2).unwrap().inflight.unwrap();
    append_reply(&mut o, 2, c2, true, c2.last_log_index);
    drain_non_apply(&mut o);
    let c3 = o.core().progress(2).unwrap().inflight.unwrap();
    append_reply(&mut o, 2, c3, true, c3.last_log_index);

    assert_eq!(o.core().status().commit_index, 3);
    // Apply(2) must not be delivered while Apply(1) is still in flight.
    assert_eq!(o.next_effect().unwrap(), None);
    assert_eq!(
        o.submit(Input::Applied {
            index: 2,
            outcome: Outcome::Success,
        }),
        Err(ProtocolError::UnexpectedApplied)
    );

    // Complete 1 -> unlocks 2.
    o.submit(Input::Applied {
        index: 1,
        outcome: Outcome::Success,
    })
    .unwrap();
    let Some(Effect::Apply(a2)) = o.next_effect().unwrap() else {
        panic!("expected Apply(2)");
    };
    assert_eq!(a2.entry.index, 2);
    assert_eq!(o.next_effect().unwrap(), None);

    // Complete 2 -> unlocks Reply::Applied(2) and Apply(3).
    o.submit(Input::Applied {
        index: 2,
        outcome: Outcome::Success,
    })
    .unwrap();
    assert_eq!(
        o.next_effect().unwrap(),
        Some(Effect::Apply(rromes::raft::Apply {
            entry: LogEntry {
                index: 3,
                term: 4,
                kind: EntryKind::Command(vec![20]),
            },
            proposal: Some(rromes::raft::Proposal {
                reply_to: 502,
                term: 4,
            }),
        }))
    );
    assert_eq!(
        o.next_effect().unwrap(),
        Some(Effect::Respond(
            501,
            Reply::Applied {
                index: 2,
                proposal_term: 4,
                outcome: Outcome::Success,
            }
        ))
    );
    assert_eq!(o.next_effect().unwrap(), None);

    // Complete 3 -> unlocks Reply::Applied(3).
    o.submit(Input::Applied {
        index: 3,
        outcome: Outcome::Success,
    })
    .unwrap();
    assert_eq!(
        o.next_effect().unwrap(),
        Some(Effect::Respond(
            502,
            Reply::Applied {
                index: 3,
                proposal_term: 4,
                outcome: Outcome::Success,
            }
        ))
    );
    assert_eq!(o.core().last_applied(), 3);
    assert_eq!(o.core().pending_proposals(), 0);
}

#[test]
fn step_down_suppresses_client_success_even_with_inflight_apply() {
    let mut o = elect_leader(vec![], 3);
    sync_next(&mut o);
    drain_non_apply(&mut o);
    let c1 = o.core().progress(2).unwrap().inflight.unwrap();
    append_reply(&mut o, 2, c1, true, 1);
    assert!(matches!(o.next_effect().unwrap(), Some(Effect::Apply(_))));
    o.submit(Input::Applied {
        index: 1,
        outcome: Outcome::Success,
    })
    .unwrap();

    o.submit(Input::Propose {
        bytes: vec![77],
        reply_to: 88,
    })
    .unwrap();
    sync_next(&mut o);
    drain_non_apply(&mut o);
    let c2 = o.core().progress(2).unwrap().inflight.unwrap();
    append_reply(&mut o, 2, c2, true, 2);

    // Apply(2) is delivered, but before Applied(2) completes, leader steps down on term 5.
    let Some(Effect::Apply(a2)) = o.next_effect().unwrap() else {
        panic!("expected Apply(2)");
    };
    assert_eq!(a2.entry.index, 2);

    o.submit(Input::Receive {
        from: 3,
        message: Message {
            from: 3,
            term: 5,
            request_id: 99,
            rpc: Rpc::AppendEntries {
                correlation: Correlation {
                    request_id: 99,
                    prev_log_index: 0,
                    last_log_index: 0,
                },
                prev_log_term: 0,
                entries: vec![],
                leader_commit: 0,
            },
        },
    })
    .unwrap();
    assert_eq!(o.core().status().role, State::Follower);
    sync_next(&mut o);

    let effects = drain_non_apply(&mut o);
    assert!(effects.contains(&Effect::Respond(88, Reply::Retryable)));
    assert!(
        !effects
            .iter()
            .any(|e| matches!(e, Effect::Respond(_, Reply::Applied { .. })))
    );

    // Late Applied(2) completes cleanly without emitting Reply::Applied or a duplicate Retryable.
    o.submit(Input::Applied {
        index: 2,
        outcome: Outcome::Success,
    })
    .unwrap();
    assert_eq!(o.next_effect().unwrap(), None);
    assert_eq!(o.core().last_applied(), 2);
}

#[test]
fn follower_commit_bounded_by_verified_request_end() {
    let mut o = owner(vec![entry(1, 1), entry(2, 2)], 3, 0);
    o.submit(Input::Receive {
        from: 2,
        message: Message {
            from: 2,
            term: 3,
            request_id: 1,
            rpc: Rpc::AppendEntries {
                correlation: Correlation {
                    request_id: 1,
                    prev_log_index: 1,
                    last_log_index: 1,
                },
                prev_log_term: 1,
                entries: vec![],
                leader_commit: 99,
            },
        },
    })
    .unwrap();
    assert_eq!(o.core().status().commit_index, 1);

    let effects = drain_non_apply(&mut o);
    assert!(effects.iter().any(|e| matches!(
        e,
        Effect::Apply(rromes::raft::Apply {
            entry: LogEntry { index: 1, .. },
            ..
        })
    )));
    o.submit(Input::Applied {
        index: 1,
        outcome: Outcome::Success,
    })
    .unwrap();

    o.submit(Input::Receive {
        from: 2,
        message: Message {
            from: 2,
            term: 3,
            request_id: 2,
            rpc: Rpc::AppendEntries {
                correlation: Correlation {
                    request_id: 2,
                    prev_log_index: 2,
                    last_log_index: 2,
                },
                prev_log_term: 2,
                entries: vec![],
                leader_commit: 99,
            },
        },
    })
    .unwrap();
    assert_eq!(o.core().status().commit_index, 2);
    let effects = drain_non_apply(&mut o);
    assert!(effects.iter().any(|e| matches!(
        e,
        Effect::Apply(rromes::raft::Apply {
            entry: LogEntry { index: 2, .. },
            ..
        })
    )));
}

#[test]
fn non_leader_propose_returns_not_leader_without_mutating_log() {
    let mut o = owner(vec![entry(1, 1)], 3, 0);
    o.submit(Input::Propose {
        bytes: vec![1, 2, 3],
        reply_to: 77,
    })
    .unwrap();
    assert_eq!(
        drain_non_apply(&mut o),
        vec![Effect::Respond(77, Reply::NotLeader)]
    );
    assert_eq!(o.core().log().last_index(), 1);
}
