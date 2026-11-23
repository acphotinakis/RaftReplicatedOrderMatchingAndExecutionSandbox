//! Deterministic boundary fixtures; these do not implement or prove Raft consensus.
use std::{cell::RefCell, collections::VecDeque};

use rromes::raft::{
    rpc::{Correlation, Message, Rpc},
    *,
};
use rromes::{DeterministicRng, Outcome, common::rng::InvalidRange};

struct ScriptCore {
    status: CoreStatus,
    steps: RefCell<VecDeque<(Input, Ready, Option<CoreStatus>)>>,
    seen: Vec<Input>,
}
impl ScriptCore {
    fn new(steps: Vec<(Input, Ready, Option<CoreStatus>)>) -> Self {
        Self {
            status: leader(),
            steps: RefCell::new(steps.into()),
            seen: vec![],
        }
    }
}
impl RaftCore for ScriptCore {
    fn step(&mut self, input: Input) -> Ready {
        let (expected, ready, status) = self
            .steps
            .get_mut()
            .pop_front()
            .expect("unexpected core call");
        assert_eq!(input, expected);
        self.seen.push(input);
        if let Some(status) = status {
            self.status = status;
        }
        ready
    }
    fn status(&self) -> CoreStatus {
        self.status
    }
}
fn leader() -> CoreStatus {
    CoreStatus {
        role: State::Leader,
        term: 3,
        commit_index: 10,
        commit_term: Some(3),
    }
}
fn message(rpc: Rpc) -> Message {
    Message {
        term: 3,
        from: 1,
        request_id: 7,
        rpc,
    }
}
fn vote() -> Message {
    message(Rpc::RequestVote {
        last_log_index: 0,
        last_log_term: 0,
    })
}
fn batch(id: u64) -> PersistBatch {
    PersistBatch {
        token: PersistToken(id),
        hard_state: Some(HardState {
            current_term: 3,
            voted_for: Some(1),
        }),
        truncate_from: None,
        append: vec![],
    }
}
fn apply(index: u64) -> Apply {
    Apply {
        entry: LogEntry {
            index,
            term: 3,
            kind: EntryKind::Command(vec![1, 2]),
        },
        proposal: None,
    }
}
fn ack(index: u64) -> Input {
    Input::Applied {
        index,
        outcome: Outcome::Success,
    }
}
fn coordinator(ready: Ready, callback: Ready) -> EffectCoordinator<ScriptCore> {
    let core = ScriptCore::new(vec![
        (Input::Tick, ready, None),
        (Input::PersistCompleted(PersistToken(1)), callback, None),
    ]);
    let mut owner = EffectCoordinator::new(core);
    owner.submit(Input::Tick).unwrap();
    owner
}
fn poll(owner: &mut EffectCoordinator<ScriptCore>) -> Option<Effect> {
    owner.next_effect().unwrap()
}

#[test]
fn vote_and_append_sends_wait_for_matching_sync() {
    let correlation = Correlation {
        request_id: 7,
        prev_log_index: 0,
        last_log_index: 1,
    };
    let append = message(Rpc::AppendEntries {
        correlation,
        prev_log_term: 0,
        entries: vec![apply(1).entry],
        leader_commit: 0,
    });
    for msg in [vote(), append] {
        let ready = Ready {
            persist: Some(batch(1)),
            send: vec![(2, msg.clone())],
            ..Ready::default()
        };
        let mut owner = coordinator(ready, Ready::default());
        assert_eq!(poll(&mut owner), Some(Effect::Persist(batch(1))));
        assert_eq!(poll(&mut owner), None);
        owner
            .submit(Input::PersistCompleted(PersistToken(1)))
            .unwrap();
        assert_eq!(poll(&mut owner), Some(Effect::Send(2, msg)));
        assert_eq!(poll(&mut owner), None);
    }
}

#[test]
fn wrong_duplicate_and_unissued_tokens_release_nothing() {
    let ready = Ready {
        persist: Some(batch(1)),
        send: vec![(2, vote())],
        ..Ready::default()
    };
    let mut owner = coordinator(ready, Ready::default());
    assert_eq!(
        owner.submit(Input::PersistCompleted(PersistToken(1))),
        Err(ProtocolError::UnexpectedToken)
    );
    poll(&mut owner);
    assert_eq!(
        owner.submit(Input::PersistCompleted(PersistToken(2))),
        Err(ProtocolError::UnexpectedToken)
    );
    assert_eq!(owner.pending_token(), Some(PersistToken(1)));
    assert_eq!(owner.core().seen.len(), 1);
    assert_eq!(poll(&mut owner), None);
    owner
        .submit(Input::PersistCompleted(PersistToken(1)))
        .unwrap();
    assert_eq!(
        owner.submit(Input::PersistCompleted(PersistToken(1))),
        Err(ProtocolError::UnexpectedToken)
    );
    assert_eq!(poll(&mut owner), Some(Effect::Send(2, vote())));
    assert_eq!(poll(&mut owner), None);
}

#[test]
fn reentrant_completion_ready_stays_behind_older_actions() {
    let old = Ready {
        persist: Some(batch(1)),
        send: vec![(2, vote()), (3, vote())],
        apply: vec![apply(1)],
        respond: vec![(44, Reply::Retryable)],
        timers: vec![Timer::Election(5)],
    };
    let callback = Ready {
        persist: Some(batch(2)),
        send: vec![(9, vote())],
        ..Ready::default()
    };
    let mut owner = coordinator(old, callback);
    assert!(matches!(poll(&mut owner), Some(Effect::Persist(_))));
    owner
        .submit(Input::PersistCompleted(PersistToken(1)))
        .unwrap();
    assert_eq!(poll(&mut owner), Some(Effect::Send(2, vote())));
    assert_eq!(poll(&mut owner), Some(Effect::Send(3, vote())));
    assert_eq!(poll(&mut owner), Some(Effect::Apply(apply(1))));
    assert_eq!(
        poll(&mut owner),
        Some(Effect::Respond(44, Reply::Retryable))
    );
    assert_eq!(poll(&mut owner), Some(Effect::Timer(Timer::Election(5))));
    assert_eq!(poll(&mut owner), Some(Effect::Persist(batch(2))));
    assert_eq!(poll(&mut owner), None);
}

#[test]
fn ordinary_inputs_queue_fifo_during_persistence() {
    let ready = Ready {
        persist: Some(batch(1)),
        ..Ready::default()
    };
    let mut owner = coordinator(ready, Ready::default());
    owner.core().steps.borrow_mut().extend([
        (Input::Tick, Ready::default(), None),
        (
            Input::Propose {
                bytes: vec![9],
                reply_to: 2,
            },
            Ready::default(),
            None,
        ),
    ]);
    poll(&mut owner);
    owner.submit(Input::Tick).unwrap();
    owner
        .submit(Input::Propose {
            bytes: vec![9],
            reply_to: 2,
        })
        .unwrap();
    assert_eq!(owner.core().seen, vec![Input::Tick]);
    owner
        .submit(Input::PersistCompleted(PersistToken(1)))
        .unwrap();
    assert_eq!(owner.core().seen.len(), 4);
    assert!(owner.core().steps.borrow().is_empty());
}

#[test]
fn contiguous_delivery_waits_for_each_matching_completion() {
    let ready = Ready {
        apply: vec![apply(1), apply(2), apply(3)],
        ..Ready::default()
    };
    let mut core = ScriptCore::new(vec![(Input::Tick, ready, None)]);
    core.steps
        .get_mut()
        .extend((1..=3).map(|i| (ack(i), Ready::default(), None)));
    let mut owner = EffectCoordinator::new(core);
    owner.submit(Input::Tick).unwrap();
    for index in 1..=3 {
        assert_eq!(poll(&mut owner), Some(Effect::Apply(apply(index))));
        assert_eq!(owner.delivered(), index);
        assert_eq!(owner.last_applied(), index - 1);
        for _ in 0..3 {
            assert_eq!(poll(&mut owner), None);
        }
        assert_eq!(
            owner.submit(ack(index + 1)),
            Err(ProtocolError::UnexpectedApplied)
        );
        owner.submit(ack(index)).unwrap();
        assert_eq!(owner.last_applied(), index);
        assert_eq!(
            owner.submit(ack(index)),
            Err(ProtocolError::UnexpectedApplied)
        );
    }
    assert_eq!(poll(&mut owner), None);
}

#[test]
fn unsolicited_apply_cannot_advance_progress() {
    let mut owner = EffectCoordinator::new(ScriptCore::new(vec![]));
    assert_eq!(owner.submit(ack(1)), Err(ProtocolError::UnexpectedApplied));
    assert_eq!((owner.delivered(), owner.last_applied()), (0, 0));
    assert!(owner.core().seen.is_empty());
}

fn client_owner(status: Option<CoreStatus>) -> EffectCoordinator<ScriptCore> {
    let mut delivery = apply(1);
    delivery.proposal = Some(Proposal {
        reply_to: 55,
        term: 3,
    });
    let ready = Ready {
        apply: vec![delivery],
        ..Ready::default()
    };
    let callback = Ready {
        respond: vec![(
            55,
            Reply::Applied {
                index: 1,
                proposal_term: 3,
                outcome: Outcome::Success,
            },
        )],
        ..Ready::default()
    };
    let core = ScriptCore::new(vec![(Input::Tick, ready, None), (ack(1), callback, status)]);
    let mut owner = EffectCoordinator::new(core);
    owner.submit(Input::Tick).unwrap();
    owner
}

#[test]
fn client_success_requires_exact_apply_outcome() {
    let mut owner = client_owner(None);
    assert!(matches!(poll(&mut owner), Some(Effect::Apply(_))));
    assert_eq!(poll(&mut owner), None);
    owner.submit(ack(1)).unwrap();
    assert_eq!(
        poll(&mut owner),
        Some(Effect::Respond(
            55,
            Reply::Applied {
                index: 1,
                proposal_term: 3,
                outcome: Outcome::Success
            }
        ))
    );
}

#[test]
fn step_down_or_missing_current_term_commit_invalidates_success() {
    for status in [
        CoreStatus {
            role: State::Follower,
            ..leader()
        },
        CoreStatus {
            term: 4,
            ..leader()
        },
        CoreStatus {
            commit_term: Some(2),
            ..leader()
        },
    ] {
        let mut owner = client_owner(Some(status));
        poll(&mut owner);
        owner.submit(ack(1)).unwrap();
        assert_eq!(
            poll(&mut owner),
            Some(Effect::Respond(55, Reply::Retryable))
        );
    }
}

#[test]
fn leadership_can_change_while_application_is_delayed() {
    let mut owner = client_owner(None);
    owner.core().steps.borrow_mut().insert(
        0,
        (
            Input::Tick,
            Ready::default(),
            Some(CoreStatus {
                role: State::Follower,
                term: 4,
                ..leader()
            }),
        ),
    );
    poll(&mut owner);
    owner.submit(Input::Tick).unwrap();
    owner.submit(ack(1)).unwrap();
    assert_eq!(
        poll(&mut owner),
        Some(Effect::Respond(55, Reply::Retryable))
    );
}

#[test]
fn mismatched_outcome_handle_or_term_cannot_produce_success() {
    for (to, term, outcome) in [
        (56, 3, Outcome::Success),
        (55, 4, Outcome::Success),
        (
            55,
            3,
            Outcome::Rejected(rromes::common::CommandError::SequenceExhausted(1)),
        ),
    ] {
        let mut owner = client_owner(None);
        owner.core().steps.borrow_mut()[0].1.respond = vec![(
            to,
            Reply::Applied {
                index: 1,
                proposal_term: term,
                outcome,
            },
        )];
        poll(&mut owner);
        owner.submit(ack(1)).unwrap();
        assert_eq!(owner.next_effect(), Err(ProtocolError::InvalidReady));
        assert_eq!(owner.next_effect(), Err(ProtocolError::Halted));
    }
}

#[test]
fn persistence_failure_halts_without_sends_or_success() {
    let ready = Ready {
        persist: Some(batch(1)),
        send: vec![(2, vote())],
        respond: vec![(55, Reply::Retryable)],
        ..Ready::default()
    };
    let mut owner = coordinator(ready, Ready::default());
    poll(&mut owner);
    assert_eq!(
        owner.submit(Input::PersistFailed(PersistToken(2))),
        Err(ProtocolError::UnexpectedToken)
    );
    assert_eq!(
        owner.submit(Input::PersistFailed(PersistToken(1))),
        Err(ProtocolError::PersistenceFailed)
    );
    assert_eq!(owner.next_effect(), Err(ProtocolError::Halted));
    assert_eq!(
        owner.submit(Input::PersistCompleted(PersistToken(1))),
        Err(ProtocolError::Halted)
    );
}

#[test]
fn gaps_duplicates_and_uncommitted_delivery_fail_closed() {
    for entries in [
        vec![apply(2)],
        vec![apply(1), apply(1)],
        (1..=11).map(apply).collect(),
    ] {
        let core = ScriptCore::new(vec![(
            Input::Tick,
            Ready {
                apply: entries,
                send: vec![(2, vote())],
                ..Ready::default()
            },
            None,
        )]);
        let mut owner = EffectCoordinator::new(core);
        assert_eq!(owner.submit(Input::Tick), Err(ProtocolError::InvalidReady));
        assert_eq!(owner.next_effect(), Err(ProtocolError::Halted));
    }
}

#[test]
fn persistence_tokens_cannot_be_reused_or_wrap() {
    for token in [0, 1] {
        let mut owner = coordinator(
            Ready {
                persist: Some(batch(1)),
                ..Ready::default()
            },
            Ready {
                persist: Some(batch(token)),
                ..Ready::default()
            },
        );
        poll(&mut owner);
        assert_eq!(
            owner.submit(Input::PersistCompleted(PersistToken(1))),
            Err(ProtocolError::InvalidReady)
        );
        assert_eq!(owner.next_effect(), Err(ProtocolError::Halted));
    }
}

#[test]
fn apply_completion_during_sync_is_forwarded_only_after_sync() {
    let first = Ready {
        apply: vec![apply(1)],
        ..Ready::default()
    };
    let second = Ready {
        persist: Some(batch(1)),
        ..Ready::default()
    };
    let core = ScriptCore::new(vec![
        (Input::Tick, first, None),
        (Input::Tick, second, None),
        (
            Input::PersistCompleted(PersistToken(1)),
            Ready::default(),
            None,
        ),
        (ack(1), Ready::default(), None),
    ]);
    let mut owner = EffectCoordinator::new(core);
    owner.submit(Input::Tick).unwrap();
    poll(&mut owner);
    owner.submit(Input::Tick).unwrap();
    poll(&mut owner);
    owner.submit(ack(1)).unwrap();
    assert_eq!(owner.core().seen.len(), 2);
    owner
        .submit(Input::PersistCompleted(PersistToken(1)))
        .unwrap();
    assert_eq!(owner.core().seen.len(), 4);
}

#[test]
fn rpc_response_preserves_request_and_log_range_identity() {
    let range = Correlation {
        request_id: 42,
        prev_log_index: 9,
        last_log_index: 12,
    };
    let response = Rpc::AppendResponse {
        correlation: range,
        success: true,
        match_index: 12,
        last_log_index: 12,
    };
    let Rpc::AppendResponse { correlation, .. } = response else {
        panic!()
    };
    assert_eq!(correlation, range);
    assert_ne!(
        correlation,
        Correlation {
            request_id: 41,
            ..range
        }
    );
    assert_ne!(
        correlation,
        Correlation {
            last_log_index: 11,
            ..range
        }
    );
}

#[test]
fn splitmix64_seed_output_golden_vectors() {
    // Independently pinned SplitMix64/mix13 outputs, hexadecimal u64 values.
    for (seed, expected) in [
        (
            0,
            [
                0xe220a8397b1dcdaf,
                0x6e789e6aa1b965f4,
                0x06c45d188009454f,
                0xf88bb8a8724c81ec,
            ],
        ),
        (
            1,
            [
                0x910a2dec89025cc1,
                0xbeeb8da1658eec67,
                0xf893a2eefb32555e,
                0x71c18690ee42c90b,
            ],
        ),
        (
            u64::MAX,
            [
                0xe4d971771b652c20,
                0xe99ff867dbf682c9,
                0x382ff84cb27281e9,
                0x6d1db36ccba982d2,
            ],
        ),
    ] {
        let mut rng = DeterministicRng::new(seed);
        assert_eq!(rng.seed(), seed);
        assert_eq!(expected.map(|_| rng.next_u64()), expected);
    }
}

#[test]
fn rng_ranges_reject_invalid_without_consuming_and_handle_full_width() {
    let mut rng = DeterministicRng::new(0);
    assert_eq!(rng.next_u64_range(0), Err(InvalidRange));
    assert_eq!(rng.next_u64_range_inclusive(2, 1), Err(InvalidRange));
    assert_eq!(
        rng.next_u64_range_inclusive(0, u64::MAX),
        Ok(0xe220a8397b1dcdaf)
    );
    assert_eq!(
        rng.next_u64_range_inclusive(u64::MAX, u64::MAX),
        Ok(u64::MAX)
    );
    for _ in 0..100 {
        assert!((5..=10).contains(&rng.next_u64_range_inclusive(5, 10).unwrap()));
    }
}

#[test]
fn range_rejection_sampling_golden_consumption() {
    // Seed 0: first three outputs rejected for bound 2^63+1 except the first;
    // the second call rejects 0x6e78... and 0x06c4..., accepting 0xf88b....
    let mut rng = DeterministicRng::new(0);
    let bound = (1u64 << 63) + 1;
    assert_eq!(rng.next_u64_range(bound), Ok(0x6220a8397b1dcdae));
    assert_eq!(rng.next_u64_range(bound), Ok(0x788bb8a8724c81eb));
}

#[test]
fn apply_callback_effects_cannot_overtake_older_deliveries() {
    let ready = Ready {
        apply: vec![apply(1), apply(2)],
        timers: vec![Timer::Heartbeat(2)],
        ..Ready::default()
    };
    let core = ScriptCore::new(vec![
        (Input::Tick, ready, None),
        (
            ack(1),
            Ready {
                send: vec![(9, vote())],
                ..Ready::default()
            },
            None,
        ),
        (ack(2), Ready::default(), None),
    ]);
    let mut owner = EffectCoordinator::new(core);
    owner.submit(Input::Tick).unwrap();
    assert_eq!(poll(&mut owner), Some(Effect::Apply(apply(1))));
    assert_eq!(poll(&mut owner), None);
    owner.submit(ack(1)).unwrap();
    assert_eq!(poll(&mut owner), Some(Effect::Apply(apply(2))));
    assert_eq!(poll(&mut owner), Some(Effect::Timer(Timer::Heartbeat(2))));
    assert_eq!(poll(&mut owner), Some(Effect::Send(9, vote())));
    owner.submit(ack(2)).unwrap();
    assert_eq!(poll(&mut owner), None);
}

#[test]
fn success_without_completion_and_duplicate_success_fail_closed() {
    let reply = (
        55,
        Reply::Applied {
            index: 1,
            proposal_term: 3,
            outcome: Outcome::Success,
        },
    );
    let core = ScriptCore::new(vec![(
        Input::Tick,
        Ready {
            respond: vec![reply.clone()],
            ..Ready::default()
        },
        None,
    )]);
    let mut owner = EffectCoordinator::new(core);
    owner.submit(Input::Tick).unwrap();
    assert_eq!(owner.next_effect(), Err(ProtocolError::InvalidReady));

    let mut owner = client_owner(None);
    owner.core().steps.borrow_mut()[0].1.respond.push(reply);
    poll(&mut owner);
    owner.submit(ack(1)).unwrap();
    assert!(matches!(
        poll(&mut owner),
        Some(Effect::Respond(55, Reply::Applied { .. }))
    ));
    assert_eq!(owner.next_effect(), Err(ProtocolError::InvalidReady));
}

#[test]
fn redelivery_after_completion_and_token_wrap_fail_closed() {
    let ready = Ready {
        apply: vec![apply(1)],
        ..Ready::default()
    };
    let core = ScriptCore::new(vec![
        (Input::Tick, ready.clone(), None),
        (ack(1), ready, None),
    ]);
    let mut owner = EffectCoordinator::new(core);
    owner.submit(Input::Tick).unwrap();
    poll(&mut owner);
    assert_eq!(owner.submit(ack(1)), Err(ProtocolError::InvalidReady));
    assert_eq!(owner.next_effect(), Err(ProtocolError::Halted));

    let core = ScriptCore::new(vec![
        (
            Input::Tick,
            Ready {
                persist: Some(batch(u64::MAX)),
                ..Ready::default()
            },
            None,
        ),
        (
            Input::PersistCompleted(PersistToken(u64::MAX)),
            Ready {
                persist: Some(batch(1)),
                ..Ready::default()
            },
            None,
        ),
    ]);
    let mut owner = EffectCoordinator::new(core);
    owner.submit(Input::Tick).unwrap();
    assert_eq!(poll(&mut owner), Some(Effect::Persist(batch(u64::MAX))));
    assert_eq!(
        owner.submit(Input::PersistCompleted(PersistToken(u64::MAX))),
        Err(ProtocolError::InvalidReady)
    );
    assert_eq!(owner.next_effect(), Err(ProtocolError::Halted));
}
