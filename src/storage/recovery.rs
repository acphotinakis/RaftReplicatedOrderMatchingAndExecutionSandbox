//! Conservative crash recovery for Raft `hardstate` and WAL (`raft-design.md` §10.4–10.5).
//!
//! Enforces the accepted EOF-short-only tail policy:
//! - Missing node directory, missing `hardstate`, or missing WAL refuses startup
//!   (no implicit fresh initialization).
//! - Complete invalid records (bad magic, unsupported schema, oversized payload,
//!   bad CRC32C, non-contiguous index, decreasing term, or term > `current_term`)
//!   refuse startup even at EOF.
//! - Only a demonstrably EOF-short trailing header/payload/checksum is truncated
//!   to the validated prefix and synchronized.
//! - Restores `current_term`, `voted_for`, and the validated log as a `Follower`
//!   with `commit_index = 0` and `last_applied = 0`.

use std::path::Path;

use crate::raft::{HardState, LogEntry, RaftConfig, ReplicationCore, ReplicationError};

use super::hard_state::{HARD_STATE_FILE_NAME, read_hard_state};
use super::sync::{OsStorageIo, StorageIo, read_exact_at, sync_file_retry};
use super::wal::{WAL_FILE_NAME, WalConfig, WalFile, decode_wal_record};
use super::{NodeStorage, StorageError};

/// Result of crash-recovery validation on an initialized node directory.
pub struct RecoveryOutcome<S: StorageIo = OsStorageIo> {
    /// Open, validated storage handle (with any EOF-short tail truncated and synced).
    pub storage: NodeStorage<S>,
    /// Recovered durable hard state (`current_term`, `voted_for`).
    pub hard_state: HardState,
    /// Validated contiguous 1-based log entries.
    pub entries: Vec<LogEntry>,
    /// Whether an EOF-short trailing record was truncated and synchronized.
    pub truncated_torn_tail: bool,
    /// Number of trailing bytes removed by EOF-short tail truncation (`0` if none).
    pub truncated_bytes: u64,
}

impl<S: StorageIo> RecoveryOutcome<S> {
    /// Constructs a follower [`ReplicationCore`] from the recovered state with
    /// `commit_index = 0` and `last_applied = 0` (`raft-design.md` §10.4 step 4).
    ///
    /// Never invents commitment from surviving log entries; commitment must be
    /// relearned via Raft protocol messages.
    pub fn into_replication_core(
        self,
        config: RaftConfig,
        members: [u64; 3],
        min_timeout: u64,
        max_timeout: u64,
    ) -> Result<(NodeStorage<S>, ReplicationCore), ReplicationError> {
        let core = ReplicationCore::new(
            config,
            members,
            self.hard_state,
            self.entries,
            0,
            min_timeout,
            max_timeout,
        )?;
        Ok((self.storage, core))
    }
}

/// Recovers an initialized node directory on the OS filesystem.
pub fn recover_node_os(
    node_dir: &Path,
    config: WalConfig,
) -> Result<RecoveryOutcome<OsStorageIo>, StorageError> {
    recover_node(OsStorageIo::new(), node_dir, config)
}

/// Recovers an initialized node directory using the provided [`StorageIo`] backend.
pub fn recover_node<S: StorageIo>(
    mut io: S,
    node_dir: &Path,
    config: WalConfig,
) -> Result<RecoveryOutcome<S>, StorageError> {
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
    let mut file = io.open_read_write(&wal_path)?;
    let file_len = io.file_len(&file)?;

    if file_len == 0 {
        let wal = WalFile::from_parts(file, 0, Vec::new(), config);
        let storage =
            NodeStorage::from_recovered(io, node_dir.to_path_buf(), hard_state, wal, Vec::new());
        return Ok(RecoveryOutcome {
            storage,
            hard_state,
            entries: Vec::new(),
            truncated_torn_tail: false,
            truncated_bytes: 0,
        });
    }

    let len_usize = usize::try_from(file_len).map_err(|_| StorageError::PayloadTooLarge {
        len: usize::MAX,
        max: config.max_payload_len,
    })?;
    let mut buf = vec![0u8; len_usize];
    read_exact_at(&io, &file, &mut buf, 0)?;

    let mut entries = Vec::new();
    let mut record_offsets = Vec::new();
    let mut cursor = 0usize;
    let mut prev_term = 0u64;
    let mut truncated_torn_tail = false;
    let mut truncated_bytes = 0u64;
    let mut final_len = file_len;

    while cursor < buf.len() {
        let file_offset = cursor as u64;
        match decode_wal_record(&buf[cursor..], file_offset, config.max_payload_len) {
            Ok((entry, consumed)) => {
                let expected_index = (entries.len() as u64) + 1;
                if entry.index != expected_index {
                    return Err(StorageError::InvalidEntryPosition {
                        expected_index,
                        actual_index: entry.index,
                    });
                }
                if entry.term < prev_term {
                    return Err(StorageError::NonMonotonicEntryTerm {
                        index: entry.index,
                        prev_term,
                        actual_term: entry.term,
                    });
                }
                if entry.term > hard_state.current_term {
                    return Err(StorageError::TermExceedsHardState {
                        index: entry.index,
                        entry_term: entry.term,
                        hard_state_term: hard_state.current_term,
                    });
                }
                prev_term = entry.term;
                record_offsets.push(file_offset);
                entries.push(entry);
                cursor += consumed;
            }
            Err(StorageError::TruncatedWalRecord { .. }) => {
                // Only demonstrably EOF-short trailing header/payload/checksum is truncated.
                io.set_len(&mut file, file_offset)?;
                sync_file_retry(&mut io, &file)?;
                truncated_torn_tail = true;
                truncated_bytes = file_len - file_offset;
                final_len = file_offset;
                break;
            }
            Err(err) => return Err(err),
        }
    }

    let wal = WalFile::from_parts(file, final_len, record_offsets, config);
    let storage =
        NodeStorage::from_recovered(io, node_dir.to_path_buf(), hard_state, wal, entries.clone());

    Ok(RecoveryOutcome {
        storage,
        hard_state,
        entries,
        truncated_torn_tail,
        truncated_bytes,
    })
}
