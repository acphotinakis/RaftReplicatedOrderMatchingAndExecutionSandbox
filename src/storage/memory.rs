//! Explicit non-durable in-memory persistence-port adapter (memory-only baseline).
//!
//! Supports the logical `PersistToken` completion contract without disk
//! synchronization. Explicitly labeled [`DurabilityLabel::NonDurable`] and can
//! never certify physical crash durability.

use crate::raft::{HardState, LogEntry, PersistBatch, PersistToken};

use super::sync::DurabilityLabel;
use super::{PersistencePort, StorageError};

/// Recorded logical step executed by [`MemoryStorage`] during `persist`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoryPersistStep {
    /// Applied `hard_state` update in memory.
    HardState,
    /// Truncated entries from the given 1-based index in memory.
    Truncate(u64),
    /// Appended `count` entries in memory.
    Append(usize),
    /// Emitted logical completion for `PersistToken` (no physical sync).
    LogicalComplete(PersistToken),
}

/// Non-durable in-memory persistence adapter implementing [`PersistencePort`].
///
/// Emits the same logical completion contract (`PersistToken`) as disk storage
/// without performing physical `fsync`/`F_FULLFSYNC` synchronization.
#[derive(Debug, Default, Clone)]
pub struct MemoryStorage {
    hard_state: Option<HardState>,
    entries: Vec<LogEntry>,
    last_token: Option<PersistToken>,
    trace: Vec<MemoryPersistStep>,
    fail_next: Option<String>,
}

impl MemoryStorage {
    /// Creates an empty in-memory persistence adapter.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the currently stored `HardState`, if any.
    pub fn hard_state(&self) -> Option<HardState> {
        self.hard_state
    }

    /// Returns the currently stored log entries.
    pub fn entries(&self) -> &[LogEntry] {
        &self.entries
    }

    /// Returns the recorded logical persistence steps for test inspection.
    pub fn trace(&self) -> &[MemoryPersistStep] {
        &self.trace
    }

    /// Injects a fault so the next `persist` call fails without completing.
    pub fn inject_next_error(&mut self, reason: impl Into<String>) {
        self.fail_next = Some(reason.into());
    }
}

impl PersistencePort for MemoryStorage {
    fn durability(&self) -> DurabilityLabel {
        DurabilityLabel::NonDurable {
            reason: "in-memory-adapter-no-disk-sync",
        }
    }

    fn persist(&mut self, batch: &PersistBatch) -> Result<PersistToken, StorageError> {
        if let Some(reason) = self.fail_next.take() {
            return Err(StorageError::InjectedFault(reason));
        }

        if let Some(prev) = self.last_token
            && batch.token <= prev
        {
            return Err(StorageError::NonMonotonicToken {
                previous: prev,
                actual: batch.token,
            });
        }
        if batch.token.0 == 0 {
            return Err(StorageError::NonMonotonicToken {
                previous: PersistToken(0),
                actual: batch.token,
            });
        }

        // Follow logical persistence order: hard_state -> truncate_from -> append.
        if let Some(hs) = batch.hard_state {
            self.hard_state = Some(hs);
            self.trace.push(MemoryPersistStep::HardState);
        }
        if let Some(from) = batch.truncate_from {
            if from == 0 {
                return Err(StorageError::InvalidTruncateIndex {
                    from: 0,
                    max_valid: self.entries.len() as u64,
                });
            }
            self.entries.retain(|e| e.index < from);
            self.trace.push(MemoryPersistStep::Truncate(from));
        }
        if !batch.append.is_empty() {
            let base_index = self.entries.last().map_or(1, |e| e.index + 1);
            for (offset, entry) in batch.append.iter().enumerate() {
                let expected_index = base_index + (offset as u64);
                if entry.index != expected_index {
                    return Err(StorageError::InvalidEntryPosition {
                        expected_index,
                        actual_index: entry.index,
                    });
                }
                if entry.term == 0 {
                    return Err(StorageError::InvalidEntryTerm {
                        term: 0,
                        index: entry.index,
                    });
                }
                self.entries.push(entry.clone());
            }
            self.trace
                .push(MemoryPersistStep::Append(batch.append.len()));
        }

        self.last_token = Some(batch.token);
        self.trace
            .push(MemoryPersistStep::LogicalComplete(batch.token));
        Ok(batch.token)
    }
}
