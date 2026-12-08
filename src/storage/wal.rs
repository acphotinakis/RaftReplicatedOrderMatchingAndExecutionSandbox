//! Bounded, CRC32C-checksummed Write-Ahead Log (WAL) records (`raft-design.md` §10.2–10.3).
//!
//! Record layout (big-endian):
//! `magic:u32 | schema_version:u16 | record_type:u8 (=1) | entry_kind:u8 |`
//! `payload_len:u32 | term:u64 | index:u64 | payload[payload_len] | crc32c:u32`
//!
//! The CRC32C (Castagnoli) covers every field from `schema_version` through `payload`.

use std::path::Path;

use crate::raft::{EntryKind, LogEntry};

use super::StorageError;
use super::sync::{StorageIo, read_exact_at, sync_file_retry, write_all_at};

/// File name for the primary WAL segment inside a node directory.
pub const WAL_FILE_NAME: &str = "wal-000001.log";

/// 4-byte magic prefix (`"RWAL"`).
pub const WAL_MAGIC: u32 = 0x5257_414C;

/// Current binary schema version for WAL records.
pub const WAL_SCHEMA_VERSION: u16 = 1;

/// Record type tag for a Raft log entry.
pub const RECORD_TYPE_ENTRY: u8 = 1;

/// Entry kind tag for `EntryKind::Noop`.
pub const ENTRY_KIND_NOOP: u8 = 0;

/// Entry kind tag for `EntryKind::Command`.
pub const ENTRY_KIND_COMMAND: u8 = 1;

/// Fixed header length before `payload`: `4 + 2 + 1 + 1 + 4 + 8 + 8 = 28` bytes.
pub const WAL_HEADER_LEN: usize = 28;

/// Trailing CRC32C length: `4` bytes.
pub const WAL_CRC_LEN: usize = 4;

/// Total framing overhead per record (`WAL_HEADER_LEN + WAL_CRC_LEN = 32` bytes).
pub const WAL_OVERHEAD_LEN: usize = WAL_HEADER_LEN + WAL_CRC_LEN;

/// Default maximum payload length (1 MiB) when constructing [`WalConfig::default()`].
pub const DEFAULT_MAX_PAYLOAD_LEN: u32 = 1024 * 1024;

/// Configuration bounds for WAL encoding and decoding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WalConfig {
    /// Maximum allowed `payload_len` in bytes for a single WAL record.
    pub max_payload_len: u32,
}

impl Default for WalConfig {
    fn default() -> Self {
        Self {
            max_payload_len: DEFAULT_MAX_PAYLOAD_LEN,
        }
    }
}

/// Encodes one [`LogEntry`] into its canonical big-endian CRC32C-framed WAL record.
pub fn encode_wal_record(entry: &LogEntry, max_payload_len: u32) -> Result<Vec<u8>, StorageError> {
    if entry.index == 0 {
        return Err(StorageError::InvalidEntryPosition {
            expected_index: 1,
            actual_index: 0,
        });
    }
    if entry.term == 0 {
        return Err(StorageError::InvalidEntryTerm {
            term: 0,
            index: entry.index,
        });
    }

    let (entry_kind, payload): (u8, &[u8]) = match &entry.kind {
        EntryKind::Noop => (ENTRY_KIND_NOOP, &[]),
        EntryKind::Command(bytes) => {
            if bytes.len() > max_payload_len as usize {
                return Err(StorageError::PayloadTooLarge {
                    len: bytes.len(),
                    max: max_payload_len,
                });
            }
            (ENTRY_KIND_COMMAND, bytes.as_slice())
        }
    };

    let payload_len_u32 =
        u32::try_from(payload.len()).map_err(|_| StorageError::PayloadTooLarge {
            len: payload.len(),
            max: max_payload_len,
        })?;

    let total_len = WAL_OVERHEAD_LEN + payload.len();
    let mut buf = Vec::with_capacity(total_len);
    buf.extend_from_slice(&WAL_MAGIC.to_be_bytes());
    buf.extend_from_slice(&WAL_SCHEMA_VERSION.to_be_bytes());
    buf.push(RECORD_TYPE_ENTRY);
    buf.push(entry_kind);
    buf.extend_from_slice(&payload_len_u32.to_be_bytes());
    buf.extend_from_slice(&entry.term.to_be_bytes());
    buf.extend_from_slice(&entry.index.to_be_bytes());
    buf.extend_from_slice(payload);

    // CRC covers schema_version through payload (bytes 4..28 + payload_len).
    let crc = crc32c::crc32c(&buf[4..]);
    buf.extend_from_slice(&crc.to_be_bytes());
    Ok(buf)
}

/// Decodes and validates one WAL record from the start of `bytes`.
///
/// Returns `(LogEntry, total_bytes_consumed)` on success.
pub fn decode_wal_record(
    bytes: &[u8],
    offset_in_file: u64,
    max_payload_len: u32,
) -> Result<(LogEntry, usize), StorageError> {
    if bytes.len() >= 4 {
        let magic = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        if magic != WAL_MAGIC {
            return Err(StorageError::InvalidWalMagic {
                expected: WAL_MAGIC,
                actual: magic,
            });
        }
    }
    if bytes.len() >= 6 {
        let schema_version = u16::from_be_bytes([bytes[4], bytes[5]]);
        if schema_version != WAL_SCHEMA_VERSION {
            return Err(StorageError::UnsupportedWalSchema(schema_version));
        }
    }
    if bytes.len() >= 7 {
        let record_type = bytes[6];
        if record_type != RECORD_TYPE_ENTRY {
            return Err(StorageError::InvalidRecordType(record_type));
        }
    }
    if bytes.len() >= 8 {
        let entry_kind = bytes[7];
        if entry_kind != ENTRY_KIND_NOOP && entry_kind != ENTRY_KIND_COMMAND {
            return Err(StorageError::InvalidEntryKind(entry_kind));
        }
    }
    if bytes.len() >= 12 {
        let payload_len = u32::from_be_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
        if payload_len > max_payload_len {
            return Err(StorageError::PayloadTooLarge {
                len: payload_len as usize,
                max: max_payload_len,
            });
        }
    }
    if bytes.len() < WAL_HEADER_LEN {
        return Err(StorageError::TruncatedWalRecord {
            offset: offset_in_file,
            needed: WAL_HEADER_LEN,
            remaining: bytes.len(),
        });
    }

    let entry_kind = bytes[7];
    let payload_len = u32::from_be_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);

    let payload_len_usize = payload_len as usize;
    let total_len = WAL_OVERHEAD_LEN + payload_len_usize;
    if bytes.len() < total_len {
        return Err(StorageError::TruncatedWalRecord {
            offset: offset_in_file,
            needed: total_len,
            remaining: bytes.len(),
        });
    }

    let payload_end = WAL_HEADER_LEN + payload_len_usize;
    let computed_crc = crc32c::crc32c(&bytes[4..payload_end]);
    let stored_crc = u32::from_be_bytes([
        bytes[payload_end],
        bytes[payload_end + 1],
        bytes[payload_end + 2],
        bytes[payload_end + 3],
    ]);
    if computed_crc != stored_crc {
        return Err(StorageError::WalChecksumMismatch {
            offset: offset_in_file,
            expected: computed_crc,
            actual: stored_crc,
        });
    }

    let term = u64::from_be_bytes([
        bytes[12], bytes[13], bytes[14], bytes[15], bytes[16], bytes[17], bytes[18], bytes[19],
    ]);
    let index = u64::from_be_bytes([
        bytes[20], bytes[21], bytes[22], bytes[23], bytes[24], bytes[25], bytes[26], bytes[27],
    ]);

    if index == 0 {
        return Err(StorageError::InvalidEntryPosition {
            expected_index: 1,
            actual_index: 0,
        });
    }
    if term == 0 {
        return Err(StorageError::InvalidEntryTerm { term: 0, index });
    }

    let kind = match entry_kind {
        ENTRY_KIND_NOOP => {
            if payload_len != 0 {
                return Err(StorageError::InvalidNoopPayload(payload_len));
            }
            EntryKind::Noop
        }
        ENTRY_KIND_COMMAND => EntryKind::Command(bytes[WAL_HEADER_LEN..payload_end].to_vec()),
        other => return Err(StorageError::InvalidEntryKind(other)),
    };

    Ok((LogEntry { index, term, kind }, total_len))
}

/// Open WAL file handle tracking record byte offsets for O(1) conflict truncation.
pub struct WalFile<S: StorageIo> {
    file: S::FileHandle,
    file_len: u64,
    record_offsets: Vec<u64>,
    config: WalConfig,
}

impl<S: StorageIo> WalFile<S> {
    /// Opens an existing WAL file, validates all records from byte 0, and
    /// returns the open handle plus the decoded entries.
    ///
    /// A zero-length WAL file is valid and yields zero entries.
    pub fn open(
        io: &mut S,
        path: &Path,
        config: WalConfig,
    ) -> Result<(Self, Vec<LogEntry>), StorageError> {
        let file = io.open_read_write(path)?;
        let file_len = io.file_len(&file)?;
        if file_len == 0 {
            return Ok((
                Self {
                    file,
                    file_len: 0,
                    record_offsets: Vec::new(),
                    config,
                },
                Vec::new(),
            ));
        }

        let len_usize = usize::try_from(file_len).map_err(|_| StorageError::PayloadTooLarge {
            len: usize::MAX,
            max: config.max_payload_len,
        })?;
        let mut buf = vec![0u8; len_usize];
        read_exact_at(io, &file, &mut buf, 0)?;

        let mut entries = Vec::new();
        let mut record_offsets = Vec::new();
        let mut cursor = 0usize;
        while cursor < buf.len() {
            let file_offset = cursor as u64;
            let (entry, consumed) =
                decode_wal_record(&buf[cursor..], file_offset, config.max_payload_len)?;
            let expected_index = (entries.len() as u64) + 1;
            if entry.index != expected_index {
                return Err(StorageError::InvalidEntryPosition {
                    expected_index,
                    actual_index: entry.index,
                });
            }
            record_offsets.push(file_offset);
            entries.push(entry);
            cursor += consumed;
        }

        Ok((
            Self {
                file,
                file_len,
                record_offsets,
                config,
            },
            entries,
        ))
    }

    /// Returns the highest 1-based log index currently in the WAL (0 if empty).
    pub fn last_index(&self) -> u64 {
        self.record_offsets.len() as u64
    }

    /// Returns the current byte length of the WAL file.
    pub fn file_len(&self) -> u64 {
        self.file_len
    }

    pub(crate) fn from_parts(
        file: S::FileHandle,
        file_len: u64,
        record_offsets: Vec<u64>,
        config: WalConfig,
    ) -> Self {
        Self {
            file,
            file_len,
            record_offsets,
            config,
        }
    }

    /// Physically truncates the WAL at the byte offset of `from_index` and
    /// synchronizes the file (`raft-design.md` §10.3).
    pub fn truncate_from(&mut self, io: &mut S, from_index: u64) -> Result<(), StorageError> {
        if from_index == 0 {
            return Err(StorageError::InvalidTruncateIndex {
                from: 0,
                max_valid: self.last_index(),
            });
        }
        let target_idx = (from_index - 1) as usize;
        if target_idx < self.record_offsets.len() {
            let new_len = self.record_offsets[target_idx];
            io.set_len(&mut self.file, new_len)?;
            sync_file_retry(io, &self.file)?;
            self.record_offsets.truncate(target_idx);
            self.file_len = new_len;
            Ok(())
        } else if target_idx == self.record_offsets.len() {
            Ok(())
        } else {
            Err(StorageError::InvalidTruncateIndex {
                from: from_index,
                max_valid: self.last_index(),
            })
        }
    }

    /// Appends contiguous `entries` via positioned writes and synchronizes the WAL.
    pub fn append(&mut self, io: &mut S, entries: &[LogEntry]) -> Result<(), StorageError> {
        if entries.is_empty() {
            return Ok(());
        }

        let mut encoded_records = Vec::with_capacity(entries.len());
        let base_index = self.last_index() + 1;
        for (i, entry) in entries.iter().enumerate() {
            let expected_index = base_index + (i as u64);
            if entry.index != expected_index {
                return Err(StorageError::InvalidEntryPosition {
                    expected_index,
                    actual_index: entry.index,
                });
            }
            let encoded = encode_wal_record(entry, self.config.max_payload_len)?;
            encoded_records.push(encoded);
        }

        for encoded in encoded_records {
            let offset = self.file_len;
            write_all_at(io, &mut self.file, &encoded, offset)?;
            self.record_offsets.push(offset);
            self.file_len =
                offset
                    .checked_add(encoded.len() as u64)
                    .ok_or(StorageError::PayloadTooLarge {
                        len: encoded.len(),
                        max: self.config.max_payload_len,
                    })?;
        }
        sync_file_retry(io, &self.file)?;
        Ok(())
    }
}
