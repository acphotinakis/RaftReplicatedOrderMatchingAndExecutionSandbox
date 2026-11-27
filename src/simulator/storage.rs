//! Deterministic in-memory storage adapter modeling written vs. synchronized
//! images, crash recovery, torn tails, and separately labeled corruption.
//!
//! Follows `architecture.md` §8.3 and §8.6: synchronized bytes survive a modeled
//! crash, unsynchronized bytes may be lost, survive intact, or leave a torn
//! trailing suffix, and corruption is an explicit fault that refuses startup.

use std::collections::BTreeMap;

use crate::{
    common::{DeterministicRng, InvalidRange},
    raft::{HardState, LogEntry, PersistBatch, PersistToken},
};

/// In-memory snapshot of hard state and WAL entries.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StorageImage {
    /// Persisted term and vote, if any.
    pub hard_state: Option<HardState>,
    /// Contiguous 1-based WAL entries.
    pub entries: Vec<LogEntry>,
}

impl StorageImage {
    fn apply_batch(&mut self, batch: &PersistBatch) {
        if let Some(hs) = batch.hard_state {
            self.hard_state = Some(hs);
        }
        if let Some(from) = batch.truncate_from {
            self.entries.retain(|entry| entry.index < from);
        }
        for entry in &batch.append {
            if let Some(pos) = self.entries.iter().position(|e| e.index == entry.index) {
                self.entries[pos] = entry.clone();
            } else {
                self.entries.push(entry.clone());
            }
        }
    }
}

/// Policy controlling how unsynchronized writes behave during a modeled crash.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrashPolicy {
    /// Unsynchronized writes are always discarded (`Lifecycle.crash` baseline).
    DropUnsynced,
    /// Seeded PRNG selects among loss, intact survival, or torn trailing suffix.
    Seeded,
}

/// Explicit outcome reported by `SimulatedStorage::crash`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrashOutcome {
    /// No unsynchronized writes existed at the moment of the crash.
    NoUnsyncedData,
    /// All unsynchronized writes were lost; only synchronized state remains.
    UnsyncedLost,
    /// Unsynchronized writes survived the crash intact.
    UnsyncedSurvivedIntact,
    /// Unsynchronized writes left an incomplete torn trailing suffix.
    TornTail {
        /// Number of complete entries retained before the torn suffix.
        surviving_entries: usize,
        /// Number of trailing entries lost in the torn suffix.
        dropped_entries: usize,
    },
}

/// Result of recovering storage state after startup or crash.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryState {
    /// Recovered hard state, if any.
    pub hard_state: Option<HardState>,
    /// Recovered valid log entries.
    pub entries: Vec<LogEntry>,
    /// Whether recovery truncated an incomplete torn tail.
    pub truncated_torn_tail: bool,
}

/// Errors returned by `SimulatedStorage`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum StorageError {
    /// A persistence token was reused or not strictly increasing.
    #[error("non-monotonic or duplicate persist token {0:?}")]
    InvalidToken(PersistToken),
    /// A requested synchronization failed due to an injected I/O fault.
    #[error("storage sync failed for token {0:?}")]
    SyncFailed(PersistToken),
    /// Synchronization was requested for an unknown or already-dropped token.
    #[error("unknown persist token {0:?}")]
    UnknownToken(PersistToken),
    /// Separately labeled corruption fault detected; node must refuse startup.
    #[error("storage corruption detected: {reason}")]
    Corrupted {
        /// Description of the injected corruption fault.
        reason: String,
    },
    /// Underlying seeded PRNG interval error.
    #[error("invalid PRNG interval: {0}")]
    InvalidRngRange(#[from] InvalidRange),
}

/// Pure in-memory storage adapter separating `written` and `synchronized` images.
#[derive(Debug, Clone)]
pub struct SimulatedStorage {
    written: StorageImage,
    synced: StorageImage,
    pending: BTreeMap<PersistToken, StorageImage>,
    last_token: Option<PersistToken>,
    torn_tail: bool,
    corrupted: Option<String>,
    fail_next_sync: bool,
}

impl Default for SimulatedStorage {
    fn default() -> Self {
        Self::new()
    }
}

impl SimulatedStorage {
    /// Creates an empty, uncorrupted simulated storage instance.
    pub fn new() -> Self {
        Self {
            written: StorageImage::default(),
            synced: StorageImage::default(),
            pending: BTreeMap::new(),
            last_token: None,
            torn_tail: false,
            corrupted: None,
            fail_next_sync: false,
        }
    }

    /// Initializes both written and synchronized images (e.g. pre-seeded test fixture).
    pub fn with_initial(hard_state: Option<HardState>, entries: Vec<LogEntry>) -> Self {
        let image = StorageImage {
            hard_state,
            entries,
        };
        Self {
            written: image.clone(),
            synced: image,
            pending: BTreeMap::new(),
            last_token: None,
            torn_tail: false,
            corrupted: None,
            fail_next_sync: false,
        }
    }

    /// Returns the currently written (possibly unsynchronized) image.
    pub fn written_image(&self) -> &StorageImage {
        &self.written
    }

    /// Returns the last synchronized (durable) image.
    pub fn synced_image(&self) -> &StorageImage {
        &self.synced
    }

    /// Returns `true` if there are unsynchronized writes in the buffer.
    pub fn has_unsynced_writes(&self) -> bool {
        self.written != self.synced
    }

    /// Returns `true` if a modeled crash left a torn trailing suffix.
    pub fn has_torn_tail(&self) -> bool {
        self.torn_tail
    }

    /// Arms a one-shot synchronization failure for the next `sync` call.
    pub fn fail_next_sync(&mut self) {
        self.fail_next_sync = true;
    }

    /// Injects a separately labeled corruption fault into synchronized storage.
    pub fn inject_corruption(&mut self, reason: impl Into<String>) {
        self.corrupted = Some(reason.into());
    }

    /// Writes a `PersistBatch` to the volatile `written` buffer without syncing.
    pub fn write(&mut self, batch: PersistBatch) -> Result<(), StorageError> {
        if let Some(reason) = &self.corrupted {
            return Err(StorageError::Corrupted {
                reason: reason.clone(),
            });
        }
        if let Some(prev) = self.last_token
            && batch.token <= prev
        {
            return Err(StorageError::InvalidToken(batch.token));
        }
        self.last_token = Some(batch.token);
        self.written.apply_batch(&batch);
        self.pending.insert(batch.token, self.written.clone());
        Ok(())
    }

    /// Synchronizes all writes up through `token` into the durable `synced` image.
    pub fn sync(&mut self, token: PersistToken) -> Result<(), StorageError> {
        if let Some(reason) = &self.corrupted {
            return Err(StorageError::Corrupted {
                reason: reason.clone(),
            });
        }
        if self.fail_next_sync {
            self.fail_next_sync = false;
            return Err(StorageError::SyncFailed(token));
        }
        let snapshot = self
            .pending
            .remove(&token)
            .ok_or(StorageError::UnknownToken(token))?;
        self.pending.retain(|&pending_tok, _| pending_tok > token);
        self.synced = snapshot;
        self.torn_tail = false;
        Ok(())
    }

    /// Models a node crash: synchronized bytes always survive; unsynchronized
    /// bytes behave according to `policy`.
    pub fn crash(
        &mut self,
        rng: &mut DeterministicRng,
        policy: CrashPolicy,
    ) -> Result<CrashOutcome, StorageError> {
        self.pending.clear();
        self.fail_next_sync = false;

        if self.written == self.synced {
            return Ok(CrashOutcome::NoUnsyncedData);
        }

        let outcome = match policy {
            CrashPolicy::DropUnsynced => {
                self.written = self.synced.clone();
                self.torn_tail = false;
                CrashOutcome::UnsyncedLost
            }
            CrashPolicy::Seeded => {
                // 0: unsynced lost, 1: intact survival, 2: torn tail
                let mode = rng.next_u64_range(3)?;
                match mode {
                    0 => {
                        self.written = self.synced.clone();
                        self.torn_tail = false;
                        CrashOutcome::UnsyncedLost
                    }
                    1 => {
                        self.torn_tail = false;
                        CrashOutcome::UnsyncedSurvivedIntact
                    }
                    _ => {
                        let synced_len = self.synced.entries.len();
                        let written_len = self.written.entries.len();
                        if written_len > synced_len {
                            let extra = written_len - synced_len;
                            let kept_extra = rng.next_u64_range(extra as u64)? as usize;
                            let surviving = synced_len + kept_extra;
                            let dropped = written_len - surviving;
                            self.written.entries.truncate(surviving);
                            self.torn_tail = true;
                            CrashOutcome::TornTail {
                                surviving_entries: surviving,
                                dropped_entries: dropped,
                            }
                        } else {
                            // Only hard_state was unsynced; model torn write by reverting to synced.
                            self.written = self.synced.clone();
                            self.torn_tail = true;
                            CrashOutcome::TornTail {
                                surviving_entries: synced_len,
                                dropped_entries: 0,
                            }
                        }
                    }
                }
            }
        };

        Ok(outcome)
    }

    /// Recovers storage state on node restart, refusing startup on corruption
    /// and truncating any torn trailing suffix to the last valid prefix.
    pub fn recover(&mut self) -> Result<RecoveryState, StorageError> {
        if let Some(reason) = &self.corrupted {
            return Err(StorageError::Corrupted {
                reason: reason.clone(),
            });
        }
        let truncated_torn_tail = self.torn_tail;
        self.torn_tail = false;
        self.synced = self.written.clone();
        self.pending.clear();
        Ok(RecoveryState {
            hard_state: self.synced.hard_state,
            entries: self.synced.entries.clone(),
            truncated_torn_tail,
        })
    }
}
