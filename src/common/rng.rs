//! Pinned SplitMix64 generator shared by Raft and simulation.
//!
//! State starts at the exact supplied seed (including zero). Each draw adds
//! 0x9e3779b97f4a7c15 modulo 2^64, then applies the Stafford mix13 permutation.
//! Reference: <https://prng.di.unimi.it/splitmix.c> (Vigna, 2015, public domain).
//! This algorithm and range sampling are experiment contracts, not cryptography.

/// An invalid empty or reversed sampling interval.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidRange;

impl std::fmt::Display for InvalidRange {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("empty or reversed random interval")
    }
}

impl std::error::Error for InvalidRange {}

/// Deterministic, std-only SplitMix64; never reseeded implicitly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeterministicRng {
    seed: u64,
    state: u64,
}

impl DeterministicRng {
    /// Initialize state with the exact seed.
    pub fn new(seed: u64) -> Self {
        Self { seed, state: seed }
    }

    /// Draw one pinned SplitMix64 output.
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^ (z >> 31)
    }

    /// Sample uniformly from [0, max), rejecting biased residues.
    /// Invalid intervals consume no draws.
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

    /// Sample uniformly from [min, max], including the full u64 interval.
    pub fn next_u64_range_inclusive(&mut self, min: u64, max: u64) -> Result<u64, InvalidRange> {
        if min > max {
            return Err(InvalidRange);
        }
        match (max - min).checked_add(1) {
            Some(width) => Ok(min + self.next_u64_range(width)?),
            None => Ok(self.next_u64()),
        }
    }

    /// Original seed, suitable for experiment manifests.
    pub fn seed(&self) -> u64 {
        self.seed
    }
}
