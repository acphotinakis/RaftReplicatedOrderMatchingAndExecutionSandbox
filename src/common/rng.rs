//! Seedable PRNG for deterministic Raft behavior.
//!
//! This module provides a deterministic PRNG implementation that can be used
//! for deterministic behavior in Raft consensus implementation.
//!
//! The PRNG is seeded with a u64 seed and provides deterministic sequences
//! that can be used for randomized election timeouts, etc.

/// Seedable PRNG for deterministic behavior in Raft consensus.
pub struct DeterministicRng {
    /// The seed used to seed the PRNG.
    seed: u64,
    /// Current state of the PRNG.
    state: u64,
}

impl DeterministicRng {
    /// Creates a new deterministic PRNG with the given seed.
    pub fn new(seed: u64) -> Self {
        DeterministicRng { seed, state: seed }
    }

    /// Generates the next random number in the sequence.
    pub fn next_u64(&mut self) -> u64 {
        self.state = self
            .state
            .wrapping_mul(11817837905749603475u64)
            .wrapping_add(1);
        self.state
    }

    /// Generates a random number between 0 and max (exclusive).
    pub fn next_u64_range(&mut self, max: u64) -> u64 {
        self.next_u64() % max
    }

    /// Generates a random number between min and max (inclusive).
    pub fn next_u64_range_inclusive(&mut self, min: u64, max: u64) -> u64 {
        min + (self.next_u64() % (max - min + 1))
    }

    /// Returns the seed used to initialize this PRNG.
    pub fn seed(&self) -> u64 {
        self.seed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rng_reproducibility() {
        let mut rng1 = DeterministicRng::new(42);
        let mut rng2 = DeterministicRng::new(42);

        // Generate same sequence from same seed
        for _ in 0..10 {
            assert_eq!(rng1.next_u64(), rng2.next_u64());
        }
    }

    #[test]
    fn test_rng_different_seeds() {
        let mut rng1 = DeterministicRng::new(42);
        let mut rng2 = DeterministicRng::new(43);

        // Different seeds should produce different sequences
        let mut vals1 = Vec::new();
        let mut vals2 = Vec::new();

        for _ in 0..10 {
            vals1.push(rng1.next_u64());
            vals2.push(rng2.next_u64());
        }

        // Sequences should be different
        assert!(!vals1.iter().zip(vals2.iter()).all(|(a, b)| a == b));
    }

    #[test]
    fn test_rng_range() {
        let mut rng = DeterministicRng::new(42);
        for _ in 0..100 {
            let val = rng.next_u64_range(100);
            assert!(val < 100);
        }
    }

    #[test]
    fn test_rng_range_inclusive() {
        let mut rng = DeterministicRng::new(42);
        for _ in 0..100 {
            let val = rng.next_u64_range_inclusive(1, 100);
            assert!((1..=100).contains(&val));
        }
    }
}
