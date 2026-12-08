//! Cluster TOML configuration and durability-mode contracts (`m06-t01`).

use std::collections::BTreeSet;
use std::fs;
use std::net::SocketAddr;
use std::path::Path;

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Fixed cluster size for the 3-node Raft sandbox.
pub const CLUSTER_NODE_COUNT: usize = 3;

/// Persistence durability mode selected by cluster configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DurabilityMode {
    /// Disk-backed WAL and hard-state with platform sync (`B4` / production).
    #[serde(rename = "durable")]
    Durable,
    /// Non-durable in-memory storage (`B3` baseline; cannot claim physical G3).
    #[serde(rename = "memory-only")]
    MemoryOnly,
}

impl DurabilityMode {
    /// Returns `true` when physical disk synchronization is required.
    pub fn is_durable(self) -> bool {
        matches!(self, Self::Durable)
    }

    /// Evidence durability label (`"durable"` or `"non-durable"`).
    pub fn durability_class(self) -> &'static str {
        match self {
            Self::Durable => "durable",
            Self::MemoryOnly => "non-durable",
        }
    }
}

/// Per-node network and storage configuration entry in `cluster.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClusterNodeConfig {
    /// Fixed cluster member identifier (non-zero).
    pub id: u64,
    /// TCP socket address for peer-to-peer Raft frames.
    pub peer_addr: String,
    /// TCP socket address for client requests and inspection queries.
    pub client_addr: String,
    /// Node storage directory (WAL, hard-state, digest sink).
    pub data_dir: String,
}

impl ClusterNodeConfig {
    /// Parses `peer_addr` as a [`SocketAddr`].
    pub fn parsed_peer_addr(&self) -> Result<SocketAddr, ConfigError> {
        self.peer_addr
            .parse::<SocketAddr>()
            .map_err(|err| ConfigError::InvalidAddress {
                node_id: self.id,
                field: "peer_addr",
                value: self.peer_addr.clone(),
                reason: err.to_string(),
            })
    }

    /// Parses `client_addr` as a [`SocketAddr`].
    pub fn parsed_client_addr(&self) -> Result<SocketAddr, ConfigError> {
        self.client_addr
            .parse::<SocketAddr>()
            .map_err(|err| ConfigError::InvalidAddress {
                node_id: self.id,
                field: "client_addr",
                value: self.client_addr.clone(),
                reason: err.to_string(),
            })
    }
}

/// Validated 3-node cluster runtime configuration parsed from `cluster.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClusterConfig {
    /// Required storage durability mode (`durable` vs `memory-only`).
    pub durability_mode: DurabilityMode,
    /// Minimum randomized election timeout in logical ticks.
    pub election_timeout_min_ticks: u64,
    /// Maximum randomized election timeout in logical ticks.
    pub election_timeout_max_ticks: u64,
    /// Wall-clock interval per logical tick in milliseconds.
    pub tick_interval_ms: u64,
    /// Maximum wire frame payload size in bytes.
    pub max_frame_bytes: usize,
    /// Bounded inbound peer message queue depth.
    pub max_inbound_queue: usize,
    /// Bounded per-peer outbound message queue depth.
    pub max_outbound_queue: usize,
    /// Maximum retained in-memory digest records.
    pub max_digest_history: usize,
    /// When `true`, digest history overflow fails stop instead of evicting.
    pub evidence_mode: bool,
    /// Fixed 3-node membership list.
    pub nodes: Vec<ClusterNodeConfig>,
}

/// Typed errors returned while loading or validating [`ClusterConfig`].
#[derive(Debug, Error)]
pub enum ConfigError {
    /// Failed to read configuration file from disk.
    #[error("failed to read cluster config {path}: {source}")]
    Io {
        /// Path that failed to read.
        path: String,
        /// Underlying I/O error.
        source: std::io::Error,
    },

    /// TOML syntax or schema deserialization failure.
    #[error("invalid cluster TOML: {0}")]
    Toml(#[from] toml::de::Error),

    /// Cluster does not declare exactly 3 nodes.
    #[error("cluster must declare exactly {expected} nodes, got {actual}")]
    InvalidNodeCount {
        /// Expected fixed cluster size.
        expected: usize,
        /// Actual declared node count.
        actual: usize,
    },

    /// Duplicate or zero node id in `[[nodes]]`.
    #[error("invalid or duplicate node id {0}")]
    InvalidNodeId(u64),

    /// Invalid timeout or queue/frame bound parameter.
    #[error("invalid config field `{field}`: {reason}")]
    InvalidParameter {
        /// Field name.
        field: &'static str,
        /// Validation failure reason.
        reason: String,
    },

    /// Invalid socket address string for a node.
    #[error("invalid {field} for node {node_id} (`{value}`): {reason}")]
    InvalidAddress {
        /// Owning node id.
        node_id: u64,
        /// Field name.
        field: &'static str,
        /// Raw address string.
        value: String,
        /// Parse failure reason.
        reason: String,
    },
}

impl ClusterConfig {
    /// Parses and validates a [`ClusterConfig`] from a TOML string.
    pub fn from_toml_str(raw: &str) -> Result<Self, ConfigError> {
        let cfg: Self = toml::from_str(raw)?;
        cfg.validate()?;
        Ok(cfg)
    }

    /// Reads, parses, and validates a [`ClusterConfig`] from a TOML file.
    pub fn from_toml_file(path: &Path) -> Result<Self, ConfigError> {
        let raw = fs::read_to_string(path).map_err(|source| ConfigError::Io {
            path: path.display().to_string(),
            source,
        })?;
        Self::from_toml_str(&raw)
    }

    /// Validates all cluster invariants, bounds, addresses, and node identities.
    pub fn validate(&self) -> Result<(), ConfigError> {
        if self.nodes.len() != CLUSTER_NODE_COUNT {
            return Err(ConfigError::InvalidNodeCount {
                expected: CLUSTER_NODE_COUNT,
                actual: self.nodes.len(),
            });
        }
        if self.election_timeout_min_ticks == 0
            || self.election_timeout_min_ticks > self.election_timeout_max_ticks
        {
            return Err(ConfigError::InvalidParameter {
                field: "election_timeout_min_ticks",
                reason: format!(
                    "must satisfy 1 <= min ({}) <= max ({})",
                    self.election_timeout_min_ticks, self.election_timeout_max_ticks
                ),
            });
        }
        if self.tick_interval_ms == 0 {
            return Err(ConfigError::InvalidParameter {
                field: "tick_interval_ms",
                reason: "must be > 0".to_string(),
            });
        }
        if self.max_frame_bytes == 0 {
            return Err(ConfigError::InvalidParameter {
                field: "max_frame_bytes",
                reason: "must be > 0".to_string(),
            });
        }
        if self.max_inbound_queue == 0 {
            return Err(ConfigError::InvalidParameter {
                field: "max_inbound_queue",
                reason: "must be > 0".to_string(),
            });
        }
        if self.max_outbound_queue == 0 {
            return Err(ConfigError::InvalidParameter {
                field: "max_outbound_queue",
                reason: "must be > 0".to_string(),
            });
        }
        if self.max_digest_history == 0 {
            return Err(ConfigError::InvalidParameter {
                field: "max_digest_history",
                reason: "must be > 0".to_string(),
            });
        }

        let mut seen_ids = BTreeSet::new();
        for node in &self.nodes {
            if node.id == 0 || !seen_ids.insert(node.id) {
                return Err(ConfigError::InvalidNodeId(node.id));
            }
            node.parsed_peer_addr()?;
            node.parsed_client_addr()?;
            if node.data_dir.trim().is_empty() {
                return Err(ConfigError::InvalidParameter {
                    field: "data_dir",
                    reason: format!("node {} data_dir must not be empty", node.id),
                });
            }
        }
        Ok(())
    }

    /// Returns the fixed 3-node member IDs in config order.
    pub fn member_ids(&self) -> Result<[u64; CLUSTER_NODE_COUNT], ConfigError> {
        self.validate()?;
        Ok([self.nodes[0].id, self.nodes[1].id, self.nodes[2].id])
    }

    /// Looks up a node configuration by ID.
    pub fn node(&self, node_id: u64) -> Option<&ClusterNodeConfig> {
        self.nodes.iter().find(|n| n.id == node_id)
    }
}
