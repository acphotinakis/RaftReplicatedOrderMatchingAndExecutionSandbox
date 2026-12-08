//! Per-applied-index digest sink and inspection history (`architecture.md` §8.5, `m06-t01`).

use std::collections::VecDeque;
use std::fs::{File, OpenOptions};
use std::io::{self, BufWriter, Write};
use std::path::PathBuf;

use serde::Serialize;
use thiserror::Error;

use crate::common::DigestRecord;
use crate::raft::State;

/// Summary metadata returned by `DigestHistory()` (`architecture.md` §8.5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DigestHistorySummary {
    /// Lowest applied index currently retained (0 if empty).
    pub first_index: u64,
    /// Highest applied index recorded so far (0 if empty).
    pub last_index: u64,
    /// Current node incarnation counter.
    pub incarnation: u64,
    /// Optional append-only file sink path.
    pub sink_path: Option<PathBuf>,
    /// Number of records currently retained in memory.
    pub len: usize,
    /// Configured maximum retained record capacity.
    pub capacity: usize,
    /// Whether overflow fails stop (`true`) or evicts oldest records (`false`).
    pub evidence_mode: bool,
}

/// Snapshot returned by `Status()` (`architecture.md` §8.5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeStatus {
    /// Local node ID.
    pub node: u64,
    /// Local incarnation counter.
    pub incarnation: u64,
    /// Current Raft role.
    pub role: State,
    /// Current Raft term.
    pub term: u64,
    /// Known leader hint, if any.
    pub leader_hint: Option<u64>,
    /// Highest log index in the node's log.
    pub last_log_index: u64,
    /// Term of the highest log entry (0 if empty).
    pub last_log_term: u64,
    /// Highest committed log index.
    pub commit_index: u64,
    /// Highest applied log index.
    pub last_applied: u64,
    /// Per-peer `match_index` when leader (empty otherwise).
    pub match_index: Vec<(u64, u64)>,
    /// Digest record at `last_applied`, if any entry has been applied.
    pub digests_at_last_applied: Option<DigestRecord>,
}

/// Typed errors for [`DigestSink`] operations and queries.
#[derive(Debug, Error)]
pub enum DigestSinkError {
    /// Sink configuration had zero capacity.
    #[error("digest sink capacity must be > 0")]
    ZeroCapacity,

    /// Record node_id or incarnation did not match the owning node.
    #[error(
        "digest record provenance mismatch: expected node {expected_node} inc {expected_inc}, got node {actual_node} inc {actual_inc}"
    )]
    ProvenanceMismatch {
        /// Expected node ID.
        expected_node: u64,
        /// Expected incarnation.
        expected_inc: u64,
        /// Observed node ID.
        actual_node: u64,
        /// Observed incarnation.
        actual_inc: u64,
    },

    /// Record skipped one or more applied indexes.
    #[error("missing digest index: expected {expected}, got {actual}")]
    MissingIndex {
        /// Expected next contiguous applied index.
        expected: u64,
        /// Observed index.
        actual: u64,
    },

    /// Record repeated or regressed an already-recorded applied index.
    #[error("non-monotonic digest index: last {last}, got {actual}")]
    NonMonotonicIndex {
        /// Previously recorded index.
        last: u64,
        /// Observed index.
        actual: u64,
    },

    /// Evidence mode refuses silent eviction when capacity is exhausted.
    #[error("digest history overflow at capacity {capacity} in evidence mode")]
    HistoryOverflow {
        /// Configured maximum capacity.
        capacity: usize,
    },

    /// Query requested index 0 (indexes are 1-based).
    #[error("invalid digest query index {0} (must be >= 1)")]
    InvalidQueryIndex(u64),

    /// Requested starting index was evicted in non-evidence mode.
    #[error("requested digest index {requested} was evicted (first available: {first_available})")]
    RangeEvicted {
        /// Requested starting index.
        requested: u64,
        /// Lowest retained index.
        first_available: u64,
    },

    /// Append-only file sink I/O failure.
    #[error("digest sink I/O error: {0}")]
    SinkIo(#[from] io::Error),
}

#[derive(Serialize)]
struct SerializedDigestRecord<'a> {
    node: u64,
    incarnation: u64,
    index: u64,
    term: u64,
    d_log: String,
    d_state: String,
    component_digests: Vec<(&'a str, String)>,
}

/// Bounded per-applied-index digest sink with strict contiguity and evidence-mode overflow checks.
pub struct DigestSink {
    node_id: u64,
    incarnation: u64,
    capacity: usize,
    evidence_mode: bool,
    first_index: u64,
    last_index: u64,
    records: VecDeque<DigestRecord>,
    sink_path: Option<PathBuf>,
    writer: Option<BufWriter<File>>,
}

impl DigestSink {
    /// Creates an in-memory bounded [`DigestSink`].
    pub fn new(
        node_id: u64,
        incarnation: u64,
        capacity: usize,
        evidence_mode: bool,
    ) -> Result<Self, DigestSinkError> {
        if capacity == 0 {
            return Err(DigestSinkError::ZeroCapacity);
        }
        Ok(Self {
            node_id,
            incarnation,
            capacity,
            evidence_mode,
            first_index: 0,
            last_index: 0,
            records: VecDeque::with_capacity(capacity.min(1024)),
            sink_path: None,
            writer: None,
        })
    }

    /// Creates a [`DigestSink`] backed by an append-only flushed file at `sink_path`.
    pub fn with_file_sink(
        node_id: u64,
        incarnation: u64,
        capacity: usize,
        evidence_mode: bool,
        sink_path: PathBuf,
    ) -> Result<Self, DigestSinkError> {
        let mut sink = Self::new(node_id, incarnation, capacity, evidence_mode)?;
        if let Some(parent) = sink_path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)?;
        }
        let file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&sink_path)?;
        sink.sink_path = Some(sink_path);
        sink.writer = Some(BufWriter::new(file));
        Ok(sink)
    }

    /// Appends one [`DigestRecord`] for the next contiguous applied index.
    ///
    /// Must be called after applying `index` and before the next index is applied.
    pub fn record(&mut self, record: DigestRecord) -> Result<(), DigestSinkError> {
        if record.node_id != self.node_id || record.incarnation != self.incarnation {
            return Err(DigestSinkError::ProvenanceMismatch {
                expected_node: self.node_id,
                expected_inc: self.incarnation,
                actual_node: record.node_id,
                actual_inc: record.incarnation,
            });
        }

        let expected = self.last_index.saturating_add(1);
        if record.index < expected {
            return Err(DigestSinkError::NonMonotonicIndex {
                last: self.last_index,
                actual: record.index,
            });
        }
        if record.index > expected {
            return Err(DigestSinkError::MissingIndex {
                expected,
                actual: record.index,
            });
        }

        if self.records.len() >= self.capacity {
            if self.evidence_mode {
                return Err(DigestSinkError::HistoryOverflow {
                    capacity: self.capacity,
                });
            }
            self.records.pop_front();
            self.first_index = self.records.front().map_or(record.index, |r| r.index);
        }

        if let Some(writer) = self.writer.as_mut() {
            let serialized = SerializedDigestRecord {
                node: record.node_id,
                incarnation: record.incarnation,
                index: record.index,
                term: record.term,
                d_log: encode_hex(&record.log_digest),
                d_state: encode_hex(&record.state_digest),
                component_digests: record
                    .component_digests
                    .iter()
                    .map(|(k, v)| (k.as_str(), encode_hex(v)))
                    .collect(),
            };
            let line = serde_json::to_string(&serialized)
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
            writeln!(writer, "{line}")?;
            writer.flush()?;
        }

        if self.first_index == 0 {
            self.first_index = record.index;
        }
        self.last_index = record.index;
        self.records.push_back(record);
        Ok(())
    }

    /// Returns the most recent [`DigestRecord`] at `last_applied`, if any.
    pub fn latest(&self) -> Option<&DigestRecord> {
        self.records.back()
    }

    /// Returns retained records starting at `from_index` up to `count` records.
    ///
    /// Missing or evicted indexes return an explicit error rather than an empty slice.
    pub fn digests_from(
        &self,
        from_index: u64,
        count: usize,
    ) -> Result<Vec<DigestRecord>, DigestSinkError> {
        if from_index == 0 {
            return Err(DigestSinkError::InvalidQueryIndex(0));
        }
        if self.last_index == 0 {
            if from_index == 1 {
                return Ok(Vec::new());
            }
            return Err(DigestSinkError::MissingIndex {
                expected: 1,
                actual: from_index,
            });
        }
        if from_index > self.last_index.saturating_add(1) {
            return Err(DigestSinkError::MissingIndex {
                expected: self.last_index.saturating_add(1),
                actual: from_index,
            });
        }
        if from_index == self.last_index.saturating_add(1) {
            return Ok(Vec::new());
        }
        if from_index < self.first_index {
            return Err(DigestSinkError::RangeEvicted {
                requested: from_index,
                first_available: self.first_index,
            });
        }

        let offset = (from_index - self.first_index) as usize;
        let out: Vec<DigestRecord> = self
            .records
            .iter()
            .skip(offset)
            .take(count)
            .cloned()
            .collect();
        Ok(out)
    }

    /// Returns summary metadata for `DigestHistory()`.
    pub fn summary(&self) -> DigestHistorySummary {
        DigestHistorySummary {
            first_index: self.first_index,
            last_index: self.last_index,
            incarnation: self.incarnation,
            sink_path: self.sink_path.clone(),
            len: self.records.len(),
            capacity: self.capacity,
            evidence_mode: self.evidence_mode,
        }
    }
}

fn encode_hex(bytes: &[u8; 32]) -> String {
    let mut out = String::with_capacity(64);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(&mut out, "{b:02x}");
    }
    out
}
