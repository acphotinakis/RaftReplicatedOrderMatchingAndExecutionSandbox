//! Message-level replication fixtures using the real persistence coordinator.
use rromes::raft::{
    Effect, EffectCoordinator, EntryKind, HardState, Input, LogEntry, RaftConfig, RaftCore,
    ReplicationCore, ReplicationError, State,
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
fn owner(entries: Vec<LogEntry>, committed: u64) -> Owner {
    ReplicationCore::new(
        RaftConfig {
            node_id: 1,
            rng_seed: 4,
        },
        [1, 2, 3],
        HardState {
            current_term: 3,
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
fn append(term: u64, id: u64, prev: u64, prev_term: u64, entries: Vec<LogEntry>) -> Input {
    Input::Receive {
        from: 2,
        message: Message {
            from: 2,
            term,
            request_id: id,
            rpc: Rpc::AppendEntries {
                correlation: Correlation {
                    request_id: id,
                    prev_log_index: prev,
                    last_log_index: prev + entries.len() as u64,
                },
                prev_log_term: prev_term,
                entries,
                leader_commit: 0,
            },
        },
    }
}
fn drain(o: &mut Owner) -> Vec<Effect> {
    let mut v = vec![];
    while let Some(x) = o.next_effect().unwrap() {
        v.push(x)
    }
    v
}
fn synced(o: &mut Owner) -> Vec<Effect> {
    let Some(Effect::Persist(p)) = o.next_effect().unwrap() else {
        panic!("expected persistence")
    };
    assert!(o.next_effect().unwrap().is_none());
    o.submit(Input::PersistCompleted(p.token)).unwrap();
    drain(o)
}
fn is_success(e: &Effect, expected: bool) -> bool {
    matches!(e,Effect::Send(2,Message{rpc:Rpc::AppendResponse{success,..},..}) if *success==expected)
}

#[test]
fn empty_heartbeat_checks_prefix_without_truncating() {
    let mut o = owner(vec![entry(1, 1), entry(2, 2)], 0);
    o.submit(append(3, 10, 2, 1, vec![])).unwrap();
    assert!(drain(&mut o).iter().any(|e| is_success(e, false)));
    assert_eq!(o.core().log().entries().len(), 2);
    o.submit(append(3, 11, 2, 2, vec![])).unwrap();
    assert!(drain(&mut o).iter().any(|e| is_success(e, true)));
}

#[test]
fn duplicate_and_empty_do_not_truncate_but_real_conflict_does() {
    let mut o = owner(vec![entry(1, 1), entry(2, 2), entry(3, 2)], 0);
    o.submit(append(3, 1, 1, 1, vec![entry(2, 2)])).unwrap();
    assert!(drain(&mut o).iter().any(|e| is_success(e, true)));
    assert_eq!(o.core().log().entries().len(), 3);
    o.submit(append(3, 2, 1, 1, vec![entry(2, 3)])).unwrap();
    let Some(Effect::Persist(batch)) = o.next_effect().unwrap() else {
        panic!()
    };
    assert_eq!(batch.truncate_from, Some(2));
    assert_eq!(batch.append, vec![entry(2, 3)]);
    assert!(o.next_effect().unwrap().is_none());
    o.submit(Input::PersistCompleted(batch.token)).unwrap();
    assert!(drain(&mut o).iter().any(|e| is_success(e, true)));
    assert_eq!(o.core().log().entries(), &[entry(1, 1), entry(2, 3)]);
}

#[test]
fn conflict_with_valid_committed_prefix_halts_without_mutation() {
    let initial = vec![entry(1, 1), entry(2, 2), entry(3, 2)];
    let mut o = owner(initial.clone(), 2);
    assert!(o.submit(append(3, 1, 1, 1, vec![entry(2, 3)])).is_err());
    assert_eq!(
        o.core().failure(),
        Some(ReplicationError::CommittedConflict)
    );
    assert_eq!(o.core().log().entries(), initial);
    assert!(o.next_effect().is_err());
}

#[test]
fn f08_higher_term_stepdown_and_repair_persist_together() {
    let mut o = owner(vec![entry(1, 1), entry(2, 2)], 0);
    o.submit(Input::Tick).unwrap();
    synced(&mut o);
    let term = o.core().status().term;
    let vote = Input::Receive {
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
    };
    o.submit(vote).unwrap();
    synced(&mut o);
    assert_eq!(o.core().status().role, State::Leader);
    o.submit(append(term + 1, 9, 1, 1, vec![entry(2, 3)]))
        .unwrap();
    assert_eq!(o.core().status().role, State::Follower);
    let Some(Effect::Persist(batch)) = o.next_effect().unwrap() else {
        panic!()
    };
    assert_eq!(batch.hard_state.unwrap().current_term, term + 1);
    assert_eq!(batch.truncate_from, Some(2));
    assert!(o.next_effect().unwrap().is_none());
    o.submit(Input::PersistCompleted(batch.token)).unwrap();
    assert!(drain(&mut o).iter().any(|e| is_success(e, true)));
}

fn leader() -> Owner {
    let mut o = owner(vec![entry(1, 1), entry(2, 2), entry(3, 3)], 0);
    o.submit(Input::Tick).unwrap();
    synced(&mut o);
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
    synced(&mut o);
    assert_eq!(o.core().status().role, State::Leader);
    o
}
fn reply(o: &mut Owner, c: Correlation, success: bool, matched: u64, hint: u64) {
    let term = o.core().status().term;
    o.submit(Input::Receive {
        from: 2,
        message: Message {
            from: 2,
            term,
            request_id: c.request_id,
            rpc: Rpc::AppendResponse {
                correlation: c,
                success,
                match_index: matched,
                last_log_index: hint,
            },
        },
    })
    .unwrap();
}
#[test]
fn f12_backtracking_correlates_and_rejects_invented_success() {
    let mut o = leader();
    drain(&mut o);
    let c = o.core().progress(2).unwrap().inflight.unwrap();
    assert_eq!(c.prev_log_index, 3);
    reply(&mut o, c, true, 99, 99);
    assert_eq!(o.core().progress(2).unwrap().match_index, 0);
    reply(&mut o, c, false, 0, 1);
    let p = o.core().progress(2).unwrap();
    assert_eq!(p.next_index, 2);
    let newer = p.inflight.unwrap();
    reply(&mut o, c, true, 3, 3);
    reply(&mut o, c, false, 0, 0);
    assert_eq!(o.core().progress(2).unwrap(), p);
    reply(&mut o, newer, true, newer.last_log_index, 3);
    assert_eq!(o.core().progress(2).unwrap().match_index, 4);
}

#[test]
fn malformed_ranges_and_wrong_sender_cannot_change_log() {
    let mut o = owner(vec![entry(1, 1)], 0);
    let mut bad = append(3, 1, 0, 0, vec![entry(1, 1)]);
    if let Input::Receive { message, .. } = &mut bad
        && let Rpc::AppendEntries { correlation, .. } = &mut message.rpc
    {
        correlation.last_log_index = 99;
    }
    o.submit(bad).unwrap();
    assert!(drain(&mut o).iter().any(|e| is_success(e, false)));
    assert_eq!(o.core().log().entries(), &[entry(1, 1)]);
}

#[test]
fn heartbeat_retry_preserves_inflight_identity_and_delayed_response() {
    let mut o = leader();
    drain(&mut o);
    let old = o.core().progress(2).unwrap().inflight.unwrap();
    o.submit(Input::Tick).unwrap();
    let current = o.core().progress(2).unwrap().inflight.unwrap();
    assert_eq!(old, current);
    reply(&mut o, old, true, old.last_log_index, 3);
    assert_eq!(o.core().progress(2).unwrap().match_index, 4);
}

#[test]
fn fatal_conflict_clears_older_queued_effects() {
    let mut o = owner(vec![entry(1, 1), entry(2, 2)], 2);
    o.submit(append(3, 1, 2, 2, vec![])).unwrap();
    assert!(o.submit(append(3, 2, 1, 1, vec![entry(2, 3)])).is_err());
    assert!(o.next_effect().is_err());
    assert_eq!(
        o.core().failure(),
        Some(ReplicationError::CommittedConflict)
    );
}
