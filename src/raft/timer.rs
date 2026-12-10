//! Logical election timer using the shared pinned deterministic generator.
use crate::common::DeterministicRng;

/// Seeded election countdown; bounds are inclusive logical ticks.
#[derive(Debug, Clone)]
pub struct ElectionTimer {
    rng: DeterministicRng,
    min: u64,
    max: u64,
    remaining: u64,
}
impl ElectionTimer {
    /// Create a timer with the given seed and inclusive tick bounds.
    ///
    /// The initial countdown is drawn immediately from `[min, max]`.
    pub(crate) fn new(seed: u64, min: u64, max: u64) -> Self {
        let mut timer = Self {
            rng: DeterministicRng::new(seed),
            min,
            max,
            remaining: 0,
        };
        timer.reset();
        timer
    }
    /// Redraw the countdown from the inclusive range and return the new value.
    ///
    /// Falls back to `min` if the generator reports an out-of-range request;
    /// callers are expected to have validated `min <= max` beforehand.
    pub(crate) fn reset(&mut self) -> u64 {
        // Bounds are validated by ElectionCore::new.
        self.remaining = self
            .rng
            .next_u64_range_inclusive(self.min, self.max)
            .unwrap_or(self.min);
        self.remaining
    }
    /// Advance the countdown by one tick and report whether it reached zero.
    ///
    /// Saturates at zero rather than underflowing, so a timer that has
    /// already expired reports `true` on every subsequent call until
    /// [`reset`] is invoked.
    ///
    /// [`reset`]: ElectionTimer::reset
    pub(crate) fn tick(&mut self) -> bool {
        self.remaining = self.remaining.saturating_sub(1);
        self.remaining == 0
    }
    /// Ticks remaining before the election timeout.
    pub fn remaining(&self) -> u64 {
        self.remaining
    }
}
