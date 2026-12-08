//! Atomic, checksummed `HardState` persistence (`raft-design.md` §10.1).
//!
//! Layout (22 bytes, big-endian):
//! `schema_version:u16 | current_term:u64 | voted_for:u64 (0 = none) | crc32c:u32`
//!
//! Replaced atomically: write `hardstate.tmp`, synchronize it, rename over
//! `hardstate`, and synchronize the containing directory.

use std::path::Path;

use crate::raft::HardState;

use super::StorageError;
use super::sync::{StorageIo, read_exact_at, sync_dir_retry, sync_file_retry, write_all_at};

/// File name for the committed hard-state record inside a node directory.
pub const HARD_STATE_FILE_NAME: &str = "hardstate";

/// Temporary file name used for atomic replacement of `hardstate`.
pub const HARD_STATE_TMP_NAME: &str = "hardstate.tmp";

/// Current binary schema version for `hardstate`.
pub const HARD_STATE_SCHEMA_VERSION: u16 = 1;

/// Exact byte length of a serialized `hardstate` record (`2 + 8 + 8 + 4`).
pub const HARD_STATE_LEN: usize = 22;

/// Encodes `HardState` into its canonical 22-byte big-endian CRC32C-protected frame.
///
/// Rejects `voted_for == Some(0)` because `0` is reserved as the wire sentinel for `None`.
pub fn encode_hard_state(hs: HardState) -> Result<[u8; HARD_STATE_LEN], StorageError> {
    let voted_for_raw = match hs.voted_for {
        None => 0u64,
        Some(0) => {
            return Err(StorageError::InvalidHardState {
                reason: "voted_for node id 0 is reserved for None".to_string(),
            });
        }
        Some(id) => id,
    };

    let mut buf = [0u8; HARD_STATE_LEN];
    buf[0..2].copy_from_slice(&HARD_STATE_SCHEMA_VERSION.to_be_bytes());
    buf[2..10].copy_from_slice(&hs.current_term.to_be_bytes());
    buf[10..18].copy_from_slice(&voted_for_raw.to_be_bytes());
    let crc = crc32c::crc32c(&buf[0..18]);
    buf[18..22].copy_from_slice(&crc.to_be_bytes());
    Ok(buf)
}

/// Decodes and validates a 22-byte `hardstate` buffer.
///
/// Empty, truncated, oversized, unsupported-schema, or CRC-mismatched buffers
/// are rejected; an invalid `hardstate` is never treated as fresh initialization.
pub fn decode_hard_state(bytes: &[u8]) -> Result<HardState, StorageError> {
    if bytes.len() != HARD_STATE_LEN {
        return Err(StorageError::InvalidHardState {
            reason: format!(
                "expected exact length {HARD_STATE_LEN} bytes, got {}",
                bytes.len()
            ),
        });
    }

    let version = u16::from_be_bytes([bytes[0], bytes[1]]);
    if version != HARD_STATE_SCHEMA_VERSION {
        return Err(StorageError::UnsupportedHardStateSchema(version));
    }

    let stored_crc = u32::from_be_bytes([bytes[18], bytes[19], bytes[20], bytes[21]]);
    let computed_crc = crc32c::crc32c(&bytes[0..18]);
    if stored_crc != computed_crc {
        return Err(StorageError::HardStateChecksumMismatch {
            expected: computed_crc,
            actual: stored_crc,
        });
    }

    let current_term = u64::from_be_bytes([
        bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7], bytes[8], bytes[9],
    ]);
    let voted_for_raw = u64::from_be_bytes([
        bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15], bytes[16], bytes[17],
    ]);
    let voted_for = if voted_for_raw == 0 {
        None
    } else {
        Some(voted_for_raw)
    };

    Ok(HardState {
        current_term,
        voted_for,
    })
}

/// Atomically writes and synchronizes `hardstate` inside `dir`:
/// write `hardstate.tmp` -> sync `hardstate.tmp` -> rename to `hardstate` -> sync `dir`.
pub fn write_hard_state_atomic<S: StorageIo>(
    io: &mut S,
    dir: &Path,
    hs: HardState,
) -> Result<(), StorageError> {
    let encoded = encode_hard_state(hs)?;
    let tmp_path = dir.join(HARD_STATE_TMP_NAME);
    let final_path = dir.join(HARD_STATE_FILE_NAME);

    let mut file = io.open_write_new(&tmp_path)?;
    write_all_at(io, &mut file, &encoded, 0)?;
    sync_file_retry(io, &file)?;
    drop(file);

    io.rename(&tmp_path, &final_path)?;
    sync_dir_retry(io, dir)?;
    Ok(())
}

/// Reads and validates `hardstate` from `dir`.
pub fn read_hard_state<S: StorageIo>(io: &mut S, dir: &Path) -> Result<HardState, StorageError> {
    let path = dir.join(HARD_STATE_FILE_NAME);
    let file = io.open_read(&path)?;
    let len = io.file_len(&file)?;
    if len != HARD_STATE_LEN as u64 {
        return Err(StorageError::InvalidHardState {
            reason: format!("expected exact length {HARD_STATE_LEN} bytes, got {len}"),
        });
    }
    let mut buf = [0u8; HARD_STATE_LEN];
    read_exact_at(io, &file, &mut buf, 0)?;
    decode_hard_state(&buf)
}
