//! Election fixtures exercise the actual coordinator and core together.
use rromes::raft::{
    Effect, EffectCoordinator, ElectionCore, ElectionError, HardState, Input, PersistToken,
    RaftConfig, RaftCore, RecoveredElection, State,
    rpc::{Correlation, Message, Rpc},
};

type Owner = EffectCoordinator<ElectionCore>;
fn owner(seed: u64, term: u64, index: u64, log_term: u64, min: u64, max: u64) -> Owner {
    ElectionCore::new(
        RaftConfig {
            node_id: 1,
            rng_seed: seed,
        },
        [1, 2, 3],
        RecoveredElection {
            hard_state: HardState {
                current_term: term,
                voted_for: None,
            },
            last_log_index: index,
            last_log_term: log_term,
        },
        min,
        max,
    )
    .unwrap()
    .into_coordinator()
}
fn receive(from: u64, term: u64, request_id: u64, rpc: Rpc) -> Input {
    Input::Receive {
        from,
        message: Message {
            term,
            from,
            request_id,
            rpc,
        },
    }
}
fn vote(term: u64, index: u64, log_term: u64) -> Input {
    receive(
        2,
        term,
        77,
        Rpc::RequestVote {
            last_log_index: index,
            last_log_term: log_term,
        },
    )
}
fn drain(owner: &mut Owner) -> Vec<Effect> {
    let mut effects = Vec::new();
    while let Some(effect) = owner.next_effect().unwrap() {
        effects.push(effect)
    }
    effects
}
fn complete(owner: &mut Owner, id: u64) {
    owner
        .submit(Input::PersistCompleted(PersistToken(id)))
        .unwrap();
}
fn start(owner: &mut Owner) {
    owner.submit(Input::Tick).unwrap();
    assert!(matches!(
        owner.next_effect().unwrap(),
        Some(Effect::Persist(_))
    ));
}
fn response(from: u64, term: u64, request_id: u64, granted: bool) -> Input {
    receive(
        from,
        term,
        request_id,
        Rpc::VoteResponse {
            request_id,
            granted,
        },
    )
}
#[test]
fn election_persists_before_votes_and_counts_distinct_eligible_peers() {
    let mut o = owner(1, 0, 0, 0, 1, 1);
    start(&mut o);
    assert_eq!(o.core().durable_hard_state().current_term, 0);
    o.submit(response(2, 1, 1, true)).unwrap();
    assert_eq!(o.core().status().role, State::Candidate);
    assert!(o.next_effect().unwrap().is_none());
    complete(&mut o, 1);
    assert_eq!(o.core().durable_hard_state().current_term, 1);
    assert_eq!(o.core().status().role, State::Leader);
    let effects = drain(&mut o);
    assert_eq!(
        effects
            .iter()
            .filter(|e| matches!(e, Effect::Send(_, _)))
            .count(),
        2
    );
    o.submit(response(2, 1, 1, true)).unwrap();
    o.submit(response(3, 1, 1, true)).unwrap();
    assert_eq!(o.core().vote_count(), 2);
}
#[test]
fn f09_stale_candidate_rejected_without_timer_reset() {
    let mut o = owner(4, 3, 8, 3, 5, 5);
    let before = o.core().election_remaining();
    o.submit(vote(3, 7, 3)).unwrap();
    assert_eq!(o.core().election_remaining(), before);
    assert!(matches!(
        &drain(&mut o)[..],
        [Effect::Send(
            2,
            Message {
                rpc: Rpc::VoteResponse { granted: false, .. },
                ..
            }
        )]
    ));
    o.submit(vote(3, 100, 2)).unwrap();
    assert!(matches!(
        &drain(&mut o)[..],
        [Effect::Send(
            2,
            Message {
                rpc: Rpc::VoteResponse { granted: false, .. },
                ..
            }
        )]
    ));
    o.submit(vote(3, 8, 3)).unwrap();
    assert!(matches!(o.next_effect().unwrap(), Some(Effect::Persist(_))));
    assert!(o.next_effect().unwrap().is_none());
    complete(&mut o, 1);
    assert!(matches!(
        drain(&mut o).first(),
        Some(Effect::Send(
            2,
            Message {
                rpc: Rpc::VoteResponse { granted: true, .. },
                ..
            }
        ))
    ));
}
#[test]
fn high_term_disruption_persists_even_when_vote_denied() {
    let mut o = owner(1, 3, 8, 3, 1, 1);
    start(&mut o);
    complete(&mut o, 1);
    drain(&mut o);
    o.submit(response(2, 4, 4, true)).unwrap();
    assert_eq!(o.core().status().role, State::Leader);
    o.submit(vote(9, 1, 1)).unwrap();
    assert_eq!(o.core().status().role, State::Follower);
    assert!(matches!(o.next_effect().unwrap(), Some(Effect::Persist(_))));
    assert_eq!(o.core().durable_hard_state().current_term, 4);
    assert!(o.next_effect().unwrap().is_none());
    complete(&mut o, 2);
    assert_eq!(o.core().durable_hard_state().current_term, 9);
    assert!(matches!(
        drain(&mut o).first(),
        Some(Effect::Send(
            2,
            Message {
                rpc: Rpc::VoteResponse { granted: false, .. },
                ..
            }
        ))
    ));
}
#[test]
fn stale_denied_and_malformed_traffic_does_not_reset_timer() {
    let mut o = owner(1, 3, 8, 3, 5, 5);
    o.submit(Input::Tick).unwrap();
    let before = o.core().election_remaining();
    o.submit(vote(2, 99, 3)).unwrap();
    drain(&mut o);
    assert_eq!(o.core().election_remaining(), before);
    o.submit(vote(3, 1, 1)).unwrap();
    drain(&mut o);
    assert_eq!(o.core().election_remaining(), before);
    o.submit(response(2, 3, 3, false)).unwrap();
    o.submit(response(99, 100, 100, true)).unwrap();
    assert_eq!(o.core().election_remaining(), before);
}
#[test]
fn repeated_votes_and_wrong_correlation_cannot_elect() {
    let mut o = owner(2, 0, 0, 0, 1, 1);
    start(&mut o);
    complete(&mut o, 1);
    drain(&mut o);
    o.submit(response(2, 1, 9, true)).unwrap();
    o.submit(response(2, 1, 9, true)).unwrap();
    assert_eq!(o.core().vote_count(), 1);
    o.submit(response(2, 1, 1, true)).unwrap();
    assert_eq!(o.core().status().role, State::Leader);
    o.submit(response(2, 1, 1, true)).unwrap();
    assert_eq!(o.core().vote_count(), 2);
}
#[test]
fn deterministic_seed_replay_reproduces_timeout_draws() {
    let mut a = owner(42, 0, 0, 0, 2, 20);
    let mut b = owner(42, 0, 0, 0, 2, 20);
    let mut c = owner(43, 0, 0, 0, 2, 20);
    let mut distinct = false;
    for _ in 0..100 {
        assert_eq!(a.core().election_remaining(), b.core().election_remaining());
        distinct |= a.core().election_remaining() != c.core().election_remaining();
        for o in [&mut a, &mut b, &mut c] {
            o.submit(Input::Tick).unwrap();
            if let Some(Effect::Persist(batch)) = o.next_effect().unwrap() {
                complete(o, batch.token.0);
            }
            drain(o);
        }
    }
    assert!(distinct);
}
#[test]
fn append_same_term_resets_timer_stale_append_does_not() {
    let mut o = owner(1, 3, 0, 0, 5, 5);
    o.submit(Input::Tick).unwrap();
    let append = |term| {
        receive(
            2,
            term,
            5,
            Rpc::AppendEntries {
                correlation: Correlation {
                    request_id: 5,
                    prev_log_index: 0,
                    last_log_index: 0,
                },
                prev_log_term: 0,
                entries: vec![],
                leader_commit: 0,
            },
        )
    };
    o.submit(append(2)).unwrap();
    assert_eq!(o.core().election_remaining(), Some(4));
    o.submit(append(3)).unwrap();
    assert_eq!(o.core().election_remaining(), Some(5));
    assert_eq!(o.core().leader_hint(), Some(2));
}
#[test]
fn invalid_configuration_and_term_exhaustion_fail_closed() {
    let recovered = RecoveredElection {
        hard_state: HardState {
            current_term: 0,
            voted_for: None,
        },
        last_log_index: 0,
        last_log_term: 0,
    };
    assert!(matches!(
        ElectionCore::new(
            RaftConfig {
                node_id: 1,
                rng_seed: 0
            },
            [1, 1, 2],
            recovered,
            1,
            1
        ),
        Err(ElectionError::InvalidConfiguration)
    ));
    let mut o = owner(1, u64::MAX, 0, 0, 1, 1);
    o.submit(Input::Tick).unwrap();
    assert_eq!(o.core().failure(), Some(ElectionError::CounterExhausted));
    assert!(drain(&mut o).is_empty());
}
