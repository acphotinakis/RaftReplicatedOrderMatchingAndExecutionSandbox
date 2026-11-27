//! Deterministic simulated network adapter with seeded faults and asymmetric partitions.

use std::collections::{BTreeMap, BTreeSet};

use crate::common::{DeterministicRng, InvalidRange};

/// Denominator for parts-per-million fault probabilities (`1_000_000` = 100%).
pub const PPM_SCALE: u32 = 1_000_000;

/// Configuration for simulated network delay and fault rates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NetworkConfig {
    /// Minimum one-way delivery latency in logical time units.
    pub base_delay: u64,
    /// Maximum additional seeded jitter in logical time units (`0..=max_jitter`).
    pub max_jitter: u64,
    /// Probability of dropping a non-partitioned packet, in parts per million (`0..=1_000_000`).
    pub drop_prob_ppm: u32,
    /// Probability of emitting an extra duplicate copy of a delivered packet, in ppm (`0..=1_000_000`).
    pub duplicate_prob_ppm: u32,
}

impl Default for NetworkConfig {
    fn default() -> Self {
        Self {
            base_delay: 1,
            max_jitter: 0,
            drop_prob_ppm: 0,
            duplicate_prob_ppm: 0,
        }
    }
}

impl NetworkConfig {
    /// Validates that configured fault probabilities do not exceed `PPM_SCALE`.
    pub fn validate(&self) -> Result<(), NetworkError> {
        if self.drop_prob_ppm > PPM_SCALE {
            return Err(NetworkError::InvalidProbability {
                field: "drop_prob_ppm",
                value: self.drop_prob_ppm,
            });
        }
        if self.duplicate_prob_ppm > PPM_SCALE {
            return Err(NetworkError::InvalidProbability {
                field: "duplicate_prob_ppm",
                value: self.duplicate_prob_ppm,
            });
        }
        Ok(())
    }
}

/// Errors returned by the simulated network adapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum NetworkError {
    /// A configured probability exceeded `1_000_000` ppm.
    #[error("invalid network probability for {field}: {value} > {PPM_SCALE}")]
    InvalidProbability {
        /// Configuration field name.
        field: &'static str,
        /// Invalid parts-per-million value.
        value: u32,
    },
    /// Underlying seeded PRNG interval error.
    #[error("invalid PRNG interval: {0}")]
    InvalidRngRange(#[from] InvalidRange),
}

/// Aggregate packet counters for observability and fault-matrix evidence.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NetworkStats {
    /// Total `send` calls submitted.
    pub sent: u64,
    /// Total scheduled deliveries (including duplicates).
    pub delivered: u64,
    /// Packets dropped due to an active directional partition.
    pub dropped_partition: u64,
    /// Packets dropped due to seeded random packet loss.
    pub dropped_fault: u64,
    /// Extra duplicate copies scheduled.
    pub duplicated: u64,
    /// Deliveries scheduled earlier than a prior packet on the same `(from, to)` link.
    pub reordered: u64,
}

/// One scheduled network delivery produced by `SimulatedNetwork::send`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduledDelivery<M> {
    /// Virtual timestamp at which the receiver should process this message.
    pub deliver_at: u64,
    /// Sender node identifier.
    pub from: u64,
    /// Receiver node identifier.
    pub to: u64,
    /// Payload delivered to the receiver.
    pub message: M,
    /// Whether this delivery is an injected duplicate copy.
    pub is_duplicate: bool,
}

/// Seeded, deterministic network model supporting asymmetric partitions,
/// packet drops, duplicates, and jitter-induced reordering.
#[derive(Debug, Clone)]
pub struct SimulatedNetwork {
    config: NetworkConfig,
    partitions: BTreeSet<(u64, u64)>,
    last_arrival: BTreeMap<(u64, u64), u64>,
    stats: NetworkStats,
}

impl SimulatedNetwork {
    /// Creates a new simulated network with validated fault/delay settings.
    pub fn new(config: NetworkConfig) -> Result<Self, NetworkError> {
        config.validate()?;
        Ok(Self {
            config,
            partitions: BTreeSet::new(),
            last_arrival: BTreeMap::new(),
            stats: NetworkStats::default(),
        })
    }

    /// Returns the active network configuration.
    pub fn config(&self) -> NetworkConfig {
        self.config
    }

    /// Updates the network configuration after validating probabilities.
    pub fn set_config(&mut self, config: NetworkConfig) -> Result<(), NetworkError> {
        config.validate()?;
        self.config = config;
        Ok(())
    }

    /// Returns cumulative network statistics.
    pub fn stats(&self) -> NetworkStats {
        self.stats
    }

    /// Blocks directional traffic from `from` to `to` without affecting `to -> from`.
    pub fn partition_link(&mut self, from: u64, to: u64) {
        self.partitions.insert((from, to));
    }

    /// Restores directional traffic from `from` to `to`.
    pub fn heal_link(&mut self, from: u64, to: u64) {
        self.partitions.remove(&(from, to));
    }

    /// Returns `true` if directional traffic `from -> to` is currently blocked.
    pub fn is_partitioned(&self, from: u64, to: u64) -> bool {
        self.partitions.contains(&(from, to))
    }

    /// Symmetrically isolates `node` from every node in `peers`.
    pub fn isolate_node(&mut self, node: u64, peers: &[u64]) {
        for &peer in peers {
            if peer != node {
                self.partitions.insert((node, peer));
                self.partitions.insert((peer, node));
            }
        }
    }

    /// Symmetrically partitions `group_a` from `group_b`.
    pub fn partition_groups(&mut self, group_a: &[u64], group_b: &[u64]) {
        for &a in group_a {
            for &b in group_b {
                if a != b {
                    self.partitions.insert((a, b));
                    self.partitions.insert((b, a));
                }
            }
        }
    }

    /// Clears all directional partitions.
    pub fn heal_all(&mut self) {
        self.partitions.clear();
    }

    /// Enqueues zero, one, or two deliveries for a message sent at `now`.
    ///
    /// All fault rolls and jitter draws consume `rng` in a fixed order so
    /// identical seeds and send sequences yield identical delivery schedules.
    pub fn send<M: Clone>(
        &mut self,
        now: u64,
        from: u64,
        to: u64,
        message: M,
        rng: &mut DeterministicRng,
    ) -> Result<Vec<ScheduledDelivery<M>>, NetworkError> {
        self.stats.sent = self.stats.sent.saturating_add(1);

        if self.is_partitioned(from, to) {
            self.stats.dropped_partition = self.stats.dropped_partition.saturating_add(1);
            return Ok(Vec::new());
        }

        if self.config.drop_prob_ppm > 0 {
            let roll = rng.next_u64_range(u64::from(PPM_SCALE))? as u32;
            if roll < self.config.drop_prob_ppm {
                self.stats.dropped_fault = self.stats.dropped_fault.saturating_add(1);
                return Ok(Vec::new());
            }
        }

        let mut deliveries = Vec::with_capacity(2);
        let primary_at = self.compute_arrival(now, from, to, rng)?;
        deliveries.push(ScheduledDelivery {
            deliver_at: primary_at,
            from,
            to,
            message: message.clone(),
            is_duplicate: false,
        });
        self.stats.delivered = self.stats.delivered.saturating_add(1);

        if self.config.duplicate_prob_ppm > 0 {
            let dup_roll = rng.next_u64_range(u64::from(PPM_SCALE))? as u32;
            if dup_roll < self.config.duplicate_prob_ppm {
                let dup_at = self.compute_arrival(now, from, to, rng)?;
                deliveries.push(ScheduledDelivery {
                    deliver_at: dup_at,
                    from,
                    to,
                    message,
                    is_duplicate: true,
                });
                self.stats.delivered = self.stats.delivered.saturating_add(1);
                self.stats.duplicated = self.stats.duplicated.saturating_add(1);
            }
        }

        Ok(deliveries)
    }

    fn compute_arrival(
        &mut self,
        now: u64,
        from: u64,
        to: u64,
        rng: &mut DeterministicRng,
    ) -> Result<u64, NetworkError> {
        let jitter = if self.config.max_jitter > 0 {
            rng.next_u64_range_inclusive(0, self.config.max_jitter)?
        } else {
            0
        };
        let deliver_at = now
            .saturating_add(self.config.base_delay)
            .saturating_add(jitter);

        if let Some(&prev) = self.last_arrival.get(&(from, to)) {
            if deliver_at < prev {
                self.stats.reordered = self.stats.reordered.saturating_add(1);
            } else {
                self.last_arrival.insert((from, to), deliver_at);
            }
        } else {
            self.last_arrival.insert((from, to), deliver_at);
        }

        Ok(deliver_at)
    }
}
