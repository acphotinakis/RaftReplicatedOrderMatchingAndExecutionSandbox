//! Durable and in-memory Raft storage adapters (`raft-design.md` §9–§10).
//!
//! Effectful filesystem and synchronization code lives here, outside `src/raft/`
//! and `src/execution/` to preserve pure-core isolation.

pub mod failpoints;
pub mod hard_state;
pub mod memory;
pub mod recovery;
pub mod sync;
pub mod wal;

use std::io;
use std::path::{Path, PathBuf};

use crate::raft::{
    EffectCoordinator, HardState, Input, LogEntry, PersistBatch, PersistToken, ProtocolError,
    RaftCore,
};

use hard_state::{
    HARD_STATE_FILE_NAME, encode_hard_state, read_hard_state, write_hard_state_atomic,
};
use sync::{
    DurabilityLabel, OsStorageIo, StorageIo, sync_dir_retry, sync_file_retry, write_all_at,
};
use wal::{WAL_FILE_NAME, WalConfig, WalFile};

/// Typed domain errors for WAL, hard-state, and storage adapter operations.
#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    /// Underlying filesystem or synchronization I/O error.
    #[error("storage I/O error: {0}")]
    Io(#[from] io::Error),

    /// `hardstate` buffer or file has invalid length or invalid field values.
    #[error("invalid hardstate: {reason}")]
    InvalidHardState {
        /// Reason the hard-state record was rejected.
        reason: String,
    },

    /// `hardstate` carries an unsupported schema version.
    #[error("unsupported hardstate schema version {0}")]
    UnsupportedHardStateSchema(u16),

    /// `hardstate` CRC32C checksum verification failed.
    #[error("hardstate CRC32C mismatch: expected 0x{expected:08x}, actual 0x{actual:08x}")]
    HardStateChecksumMismatch {
        /// Expected CRC32C computed over the record body.
        expected: u32,
        /// Stored CRC32C read from the file/buffer.
        actual: u32,
    },

    /// WAL record magic prefix did not match [`wal::WAL_MAGIC`].
    #[error("invalid WAL magic: expected 0x{expected:08x}, actual 0x{actual:08x}")]
    InvalidWalMagic {
        /// Expected magic constant.
        expected: u32,
        /// Actual magic read from the record.
        actual: u32,
    },

    /// WAL record carries an unsupported schema version.
    #[error("unsupported WAL schema version {0}")]
    UnsupportedWalSchema(u16),

    /// WAL record carries an unknown record type tag.
    #[error("invalid WAL record type 0x{0:02x}")]
    InvalidRecordType(u8),

    /// WAL record carries an unknown entry kind tag.
    #[error("invalid WAL entry kind 0x{0:02x}")]
    InvalidEntryKind(u8),

    /// A `Noop` WAL record carried a non-zero payload length.
    #[error("WAL Noop record must have payload_len 0, got {0}")]
    InvalidNoopPayload(u32),

    /// WAL payload exceeded the configured `max_payload_len` bound.
    #[error("WAL payload length {len} exceeds configured max {max}")]
    PayloadTooLarge {
        /// Actual payload length in bytes.
        len: usize,
        /// Configured upper bound in bytes.
        max: u32,
    },

    /// WAL record CRC32C checksum verification failed.
    #[error(
        "WAL CRC32C mismatch at byte offset {offset}: expected 0x{expected:08x}, actual 0x{actual:08x}"
    )]
    WalChecksumMismatch {
        /// Byte offset of the corrupt record in the WAL file.
        offset: u64,
        /// Expected CRC32C computed over `schema_version..payload`.
        expected: u32,
        /// Stored CRC32C read from the record trailer.
        actual: u32,
    },

    /// WAL record ended before its declared header or payload/CRC length.
    #[error(
        "truncated WAL record at byte offset {offset}: needed {needed} bytes, have {remaining}"
    )]
    TruncatedWalRecord {
        /// Byte offset where the truncated record started.
        offset: u64,
        /// Total bytes required by the header or full record.
        needed: usize,
        /// Bytes remaining in the buffer/file.
        remaining: usize,
    },

    /// Log entry index was zero or non-contiguous with the preceding entry.
    #[error("invalid WAL entry index: expected {expected_index}, got {actual_index}")]
    InvalidEntryPosition {
        /// Expected 1-based contiguous index.
        expected_index: u64,
        /// Actual index found in the entry.
        actual_index: u64,
    },

    /// Log entry carried term 0 (reserved for the empty prefix).
    #[error("invalid WAL entry term {term} at index {index}")]
    InvalidEntryTerm {
        /// Invalid term value.
        term: u64,
        /// Entry index.
        index: u64,
    },

    /// Log entry term decreased relative to the preceding entry.
    #[error(
        "non-monotonic WAL entry term at index {index}: term {actual_term} < previous {prev_term}"
    )]
    NonMonotonicEntryTerm {
        /// Entry index.
        index: u64,
        /// Preceding entry's term.
        prev_term: u64,
        /// Current entry's term.
        actual_term: u64,
    },

    /// Log entry term exceeded the synchronized `HardState::current_term`.
    #[error(
        "WAL entry term {entry_term} at index {index} exceeds hardstate current_term {hard_state_term}"
    )]
    TermExceedsHardState {
        /// Entry index.
        index: u64,
        /// Entry's term.
        entry_term: u64,
        /// Synchronized `HardState::current_term`.
        hard_state_term: u64,
    },

    /// Truncation index was 0 or beyond `last_index + 1`.
    #[error("invalid truncate index {from} (last_index is {max_valid})")]
    InvalidTruncateIndex {
        /// Requested `truncate_from` index.
        from: u64,
        /// Current highest index in the WAL.
        max_valid: u64,
    },

    /// Persistence token was zero or not strictly greater than the previous token.
    #[error("non-monotonic persist token {actual:?} after {previous:?}")]
    NonMonotonicToken {
        /// Previously accepted token (or 0).
        previous: PersistToken,
        /// Newly offered token.
        actual: PersistToken,
    },

    /// Fresh initialization refused because the target node directory already exists.
    #[error("node directory already exists: {0}")]
    AlreadyInitialized(String),

    /// Opening an existing node directory failed because required files/dir are missing.
    #[error("node storage not initialized: {0}")]
    NotInitialized(String),

    /// Explicitly injected fault for adverse testing.
    #[error("injected storage fault: {0}")]
    InjectedFault(String),
}

/// Port implemented by both disk-backed (`NodeStorage`) and memory-only
/// (`MemoryStorage`) persistence adapters.
pub trait PersistencePort {
    /// Reports whether this adapter uses the reference durable primitive.
    fn durability(&self) -> DurabilityLabel;

    /// Executes `batch` in strict §9.2 order:
    /// `hard_state` atomic write+sync -> `truncate_from` + sync -> `append` + sync.
    ///
    /// Returns `Ok(batch.token)` only after all required steps succeed.
    fn persist(&mut self, batch: &PersistBatch) -> Result<PersistToken, StorageError>;
}

/// Disk-backed Raft node storage managing `hardstate` and `wal-000001.log`.
pub struct NodeStorage<S: StorageIo = OsStorageIo> {
    io: S,
    node_dir: PathBuf,
    hard_state: HardState,
    wal: WalFile<S>,
    entries: Vec<LogEntry>,
    last_token: Option<PersistToken>,
}

impl NodeStorage<OsStorageIo> {
    /// Explicitly initializes a fresh node directory on the OS filesystem.
    pub fn init_fresh_os(
        parent_dir: &Path,
        node_dir_name: &str,
        config: WalConfig,
    ) -> Result<Self, StorageError> {
        Self::init_fresh(OsStorageIo::new(), parent_dir, node_dir_name, config)
    }

    /// Opens an already-initialized node directory on the OS filesystem.
    pub fn open_os(node_dir: &Path, config: WalConfig) -> Result<Self, StorageError> {
        Self::open(OsStorageIo::new(), node_dir, config)
    }
}

impl<S: StorageIo> NodeStorage<S> {
    /// Explicit staged-directory fresh initialization (`raft-design.md` §10.4, ADR 0001).
    ///
    /// 1. Refuses if `parent_dir/node_dir_name` already exists (no implicit reset).
    /// 2. Cleans up any leftover sibling staging directory if the final dir does not exist.
    /// 3. Creates staging dir, writes and syncs term-0/no-vote `hardstate` and empty WAL.
    /// 4. Syncs staging dir, atomically renames to final dir, and syncs `parent_dir`.
    pub fn init_fresh(
        mut io: S,
        parent_dir: &Path,
        node_dir_name: &str,
        config: WalConfig,
    ) -> Result<Self, StorageError> {
        let final_dir = parent_dir.join(node_dir_name);
        if io.exists(&final_dir) {
            return Err(StorageError::AlreadyInitialized(
                final_dir.display().to_string(),
            ));
        }

        let staging_dir = parent_dir.join(format!(".{node_dir_name}.init.tmp"));
        if io.exists(&staging_dir) {
            io.remove_dir_all(&staging_dir)?;
        }

        io.create_dir(&staging_dir)?;

        let initial_hs = HardState {
            current_term: 0,
            voted_for: None,
        };
        let encoded_hs = encode_hard_state(initial_hs)?;
        let hs_path = staging_dir.join(HARD_STATE_FILE_NAME);
        let mut hs_file = io.open_write_new(&hs_path)?;
        write_all_at(&mut io, &mut hs_file, &encoded_hs, 0)?;
        sync_file_retry(&mut io, &hs_file)?;
        drop(hs_file);

        let wal_path = staging_dir.join(WAL_FILE_NAME);
        let wal_file = io.open_write_new(&wal_path)?;
        sync_file_retry(&mut io, &wal_file)?;
        drop(wal_file);

        sync_dir_retry(&mut io, &staging_dir)?;
        io.rename(&staging_dir, &final_dir)?;
        sync_dir_retry(&mut io, parent_dir)?;

        Self::open(io, &final_dir, config)
    }

    /// Opens an already-initialized node directory. Refuses startup if the
    /// directory, `hardstate`, or WAL file is missing (no implicit creation).
    pub fn open(mut io: S, node_dir: &Path, config: WalConfig) -> Result<Self, StorageError> {
        if !io.exists(node_dir) {
            return Err(StorageError::NotInitialized(format!(
                "missing node directory {}",
                node_dir.display()
            )));
        }

        let hs_path = node_dir.join(HARD_STATE_FILE_NAME);
        if !io.exists(&hs_path) {
            return Err(StorageError::NotInitialized(format!(
                "missing hardstate file {}",
                hs_path.display()
            )));
        }

        let wal_path = node_dir.join(WAL_FILE_NAME);
        if !io.exists(&wal_path) {
            return Err(StorageError::NotInitialized(format!(
                "missing WAL file {}",
                wal_path.display()
            )));
        }

        let hard_state = read_hard_state(&mut io, node_dir)?;
        let (wal, entries) = WalFile::open(&mut io, &wal_path, config)?;

        Ok(Self {
            io,
            node_dir: node_dir.to_path_buf(),
            hard_state,
            wal,
            entries,
            last_token: None,
        })
    }

    /// Returns the recovered or most recently persisted `HardState`.
    pub fn hard_state(&self) -> HardState {
        self.hard_state
    }

    /// Returns the validated log entries currently stored in the WAL.
    pub fn entries(&self) -> &[LogEntry] {
        &self.entries
    }

    /// Returns a reference to the underlying I/O backend.
    pub fn io(&self) -> &S {
        &self.io
    }

    /// Returns a mutable reference to the underlying I/O backend (e.g. for fault injection).
    pub fn io_mut(&mut self) -> &mut S {
        &mut self.io
    }

    pub(crate) fn from_recovered(
        io: S,
        node_dir: PathBuf,
        hard_state: HardState,
        wal: WalFile<S>,
        entries: Vec<LogEntry>,
    ) -> Self {
        Self {
            io,
            node_dir,
            hard_state,
            wal,
            entries,
            last_token: None,
        }
    }
}

impl<S: StorageIo> PersistencePort for NodeStorage<S> {
    fn durability(&self) -> DurabilityLabel {
        self.io.durability()
    }

    fn persist(&mut self, batch: &PersistBatch) -> Result<PersistToken, StorageError> {
        if batch.token.0 == 0 {
            return Err(StorageError::NonMonotonicToken {
                previous: PersistToken(0),
                actual: batch.token,
            });
        }
        if let Some(prev) = self.last_token
            && batch.token <= prev
        {
            return Err(StorageError::NonMonotonicToken {
                previous: prev,
                actual: batch.token,
            });
        }

        // Strict §9.2 order:
        // 1a. hard_state atomic write + sync
        if let Some(hs) = batch.hard_state {
            write_hard_state_atomic(&mut self.io, &self.node_dir, hs)?;
            self.hard_state = hs;
        }

        // 1b. truncate WAL + sync
        if let Some(from) = batch.truncate_from {
            self.wal.truncate_from(&mut self.io, from)?;
            self.entries.retain(|e| e.index < from);
        }

        // 1c. append WAL records + sync
        if !batch.append.is_empty() {
            self.wal.append(&mut self.io, &batch.append)?;
            self.entries.extend(batch.append.iter().cloned());
        }

        self.last_token = Some(batch.token);
        Ok(batch.token)
    }
}

/// Executes `Effect::Persist(batch)` against `port` and delivers
/// `Input::PersistCompleted` or `Input::PersistFailed` to `coord`.
///
/// Any storage error is fail-stop: `Input::PersistFailed(batch.token)` halts
/// `coord` so dependent sends or replies can never be released.
pub fn drive_persist_batch<C: RaftCore, P: PersistencePort>(
    coord: &mut EffectCoordinator<C>,
    port: &mut P,
    batch: &PersistBatch,
) -> Result<Result<(), StorageError>, ProtocolError> {
    match port.persist(batch) {
        Ok(token) => {
            coord.submit(Input::PersistCompleted(token))?;
            Ok(Ok(()))
        }
        Err(err) => match coord.submit(Input::PersistFailed(batch.token)) {
            Err(ProtocolError::PersistenceFailed) | Ok(()) => Ok(Err(err)),
            Err(other) => Err(other),
        },
    }
}
