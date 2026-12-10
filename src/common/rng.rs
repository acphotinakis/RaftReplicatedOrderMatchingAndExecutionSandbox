//! Pinned SplitMix64 generator shared by Raft and simulation.
//!
//! State starts at the exact supplied seed (including zero). Each draw adds
//! 0x9e3779b97f4a7c15 modulo 2^64, then applies the Stafford mix13 permutation.
//! Reference: <https://prng.di.unimi.it/splitmix.c> (Vigna, 2015, public domain).
//! This algorithm and range sampling are experiment contracts, not cryptography.
//!
//! # Main Types
//!
//! - [`DeterministicRng`] - The generator; deterministic and std-only
//! - [`InvalidRange`] - Error returned by the range samplers on empty or reversed intervals

/// An invalid empty or reversed sampling interval.
///
/// Returned by [`next_u64_range`] when `max` is zero, and by
/// [`next_u64_range_inclusive`] when `min > max`.
///
/// [`next_u64_range`]: DeterministicRng::next_u64_range
/// [`next_u64_range_inclusive`]: DeterministicRng::next_u64_range_inclusive
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidRange;

impl std::fmt::Display for InvalidRange {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("empty or reversed random interval")
    }
}

impl std::error::Error for InvalidRange {}

/// Deterministic, std-only SplitMix64; never reseeded implicitly.
///
/// State is initialized to the supplied seed by [`new`] and advances only
/// through [`next_u64`] (called directly or via the range samplers). The
/// original seed is retained unchanged across draws and is retrievable via
/// [`seed`].
///
/// [`new`]: DeterministicRng::new
/// [`next_u64`]: DeterministicRng::next_u64
/// [`seed`]: DeterministicRng::seed
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeterministicRng {
    seed: u64,
    state: u64,
}

impl DeterministicRng {
    /// Initializes state with the exact `seed` (including `0`) and records it for [`seed`].
    ///
    /// [`seed`]: DeterministicRng::seed
    pub fn new(seed: u64) -> Self {
        Self { seed, state: seed }
    }

    /// Draws one pinned SplitMix64 output and advances the internal state.
    ///
    /// Adds `0x9e3779b97f4a7c15` to the state (modulo 2^64), then applies the
    /// mix13 finalizer: `z ^= z >> 30; z *= 0xbf58476d1ce4e5b9; z ^= z >> 27;
    /// z *= 0x94d049bb133111eb; z ^ (z >> 31)`. All arithmetic is wrapping.
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^ (z >> 31)
    }

    /// Samples uniformly from `[0, max)`, rejecting biased residues from `next_u64`.
    ///
    /// The rejection threshold is `max.wrapping_neg() % max`; raw draws below
    /// it are discarded until an accepted draw `% max` is returned. Invalid
    /// intervals consume no draws because the guard runs before any
    /// [`next_u64`] call.
    ///
    /// # Errors
    ///
    /// - [`InvalidRange`] if `max == 0`
    ///
    /// [`next_u64`]: DeterministicRng::next_u64
    pub fn next_u64_range(&mut self, max: u64) -> Result<u64, InvalidRange> {
        if max == 0 {
            return Err(InvalidRange);
        }
        let threshold = max.wrapping_neg() % max;
        loop {
            let value = self.next_u64();
            if value >= threshold {
                return Ok(value % max);
            }
        }
    }

    /// Samples uniformly from the inclusive interval `[min, max]`, covering the full [`u64`] range.
    ///
    /// Computes the width as `(max - min).checked_add(1)`. When that fits in a
    /// [`u64`], delegates to [`next_u64_range`] and offsets by `min`; the
    /// offset cannot overflow because the sampled value is strictly less than
    /// the width. When the width would overflow (only possible for the full
    /// `[0, u64::MAX]` interval), returns a single raw [`next_u64`] draw.
    /// Invalid intervals consume no draws because the guard runs before any
    /// draw is made.
    ///
    /// # Errors
    ///
    /// - [`InvalidRange`] if `min > max`
    ///
    /// [`u64`]: u64
    /// [`next_u64`]: DeterministicRng::next_u64
    /// [`next_u64_range`]: DeterministicRng::next_u64_range
    pub fn next_u64_range_inclusive(&mut self, min: u64, max: u64) -> Result<u64, InvalidRange> {
        if min > max {
            return Err(InvalidRange);
        }
        match (max - min).checked_add(1) {
            Some(width) => Ok(min + self.next_u64_range(width)?),
            None => Ok(self.next_u64()),
        }
    }

    /// Returns the original seed supplied to [`new`], suitable for experiment manifests.
    ///
    /// The value is recorded at construction and is not modified by any draw
    /// (only `state` advances), so it stays equal to the `seed` argument passed
    /// to [`new`].
    ///
    /// [`new`]: DeterministicRng::new
    pub fn seed(&self) -> u64 {
        self.seed
    }
}
