//! Deterministic seeded event scheduler, network/storage simulation
//! adapters, and global invariant observer.

use std::collections::BTreeMap;

use crate::common::DeterministicRng;

pub mod cluster;
pub mod network;
pub mod observer;
pub mod storage;

pub use cluster::{
    ClusterConfig, ClusterError, ClusterEvent, SIM_DURABILITY_CLASS, SimulatedCluster,
};
pub use network::{
    NetworkConfig, NetworkError, NetworkStats, PPM_SCALE, ScheduledDelivery, SimulatedNetwork,
};
pub use observer::{GlobalObserver, ObserverViolation, check_app_invariants};
pub use storage::{
    CrashOutcome, CrashPolicy, RecoveryState, SimulatedStorage, StorageError, StorageImage,
};

/// Errors returned by [`EventScheduler`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SchedulerError {
    /// Attempted to schedule an event earlier than the current virtual clock.
    #[error("cannot schedule event in the past: requested {requested}, current {current}")]
    PastSchedule {
        /// Requested target timestamp.
        requested: u64,
        /// Current virtual clock timestamp.
        current: u64,
    },
    /// Virtual clock addition overflowed `u64::MAX`.
    #[error("virtual clock overflow")]
    TimeOverflow,
}

/// One scheduled simulation event with its virtual timestamp and stable tie-break sequence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduledEvent<E> {
    /// Virtual execution timestamp.
    pub time: u64,
    /// Monotonic insertion sequence used for stable tie-breaking at equal `time`.
    pub sequence: u64,
    /// Event payload.
    pub event: E,
}

/// Deterministic priority queue ordered by `(time, sequence)` and paired with
/// the shared [`DeterministicRng`].
#[derive(Debug, Clone)]
pub struct EventScheduler<E> {
    now: u64,
    next_sequence: u64,
    queue: BTreeMap<(u64, u64), E>,
    rng: DeterministicRng,
}

impl<E> EventScheduler<E> {
    /// Creates a new scheduler at virtual time `0` seeded with `rng_seed`.
    pub fn new(rng_seed: u64) -> Self {
        Self {
            now: 0,
            next_sequence: 0,
            queue: BTreeMap::new(),
            rng: DeterministicRng::new(rng_seed),
        }
    }

    /// Returns the original 64-bit simulation seed.
    pub fn seed(&self) -> u64 {
        self.rng.seed()
    }

    /// Returns the current virtual clock timestamp.
    pub fn now(&self) -> u64 {
        self.now
    }

    /// Returns the number of pending events in the queue.
    pub fn len(&self) -> usize {
        self.queue.len()
    }

    /// Returns `true` when no pending events remain.
    pub fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }

    /// Returns mutable access to the simulation's seeded PRNG.
    pub fn rng_mut(&mut self) -> &mut DeterministicRng {
        &mut self.rng
    }

    /// Returns the timestamp of the next scheduled event without popping it.
    pub fn peek_time(&self) -> Option<u64> {
        self.queue.keys().next().map(|&(time, _)| time)
    }

    /// Schedules `event` at absolute virtual timestamp `time`, assigning a
    /// strictly increasing tie-breaker sequence.
    pub fn schedule_at(&mut self, time: u64, event: E) -> Result<u64, SchedulerError> {
        if time < self.now {
            return Err(SchedulerError::PastSchedule {
                requested: time,
                current: self.now,
            });
        }
        let seq = self.next_sequence;
        self.next_sequence = self
            .next_sequence
            .checked_add(1)
            .ok_or(SchedulerError::TimeOverflow)?;
        self.queue.insert((time, seq), event);
        Ok(seq)
    }

    /// Schedules `event` at `self.now + delay`.
    pub fn schedule_after(&mut self, delay: u64, event: E) -> Result<u64, SchedulerError> {
        let target = self
            .now
            .checked_add(delay)
            .ok_or(SchedulerError::TimeOverflow)?;
        self.schedule_at(target, event)
    }

    /// Pops the earliest `(time, sequence)` event and advances `self.now`.
    pub fn pop_next(&mut self) -> Option<ScheduledEvent<E>> {
        let ((time, sequence), event) = self.queue.pop_first()?;
        self.now = time;
        Some(ScheduledEvent {
            time,
            sequence,
            event,
        })
    }

    /// Formats a standard seed-replay reproduction hint (`experiments.md` §7.1).
    pub fn reproduction_hint(test_target: &str, seed: u64) -> String {
        format!("Reproduce with: cargo test --test {test_target} -- --seed 0x{seed:016X}")
    }
}
