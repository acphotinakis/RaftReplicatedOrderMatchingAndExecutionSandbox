//! Length-prefixed TCP wire framing and canonical RPC envelope encoding (`D-05`).
//!
//! No Protobuf, `build.rs`, or codegen is used. Log entry command payloads are
//! transported as opaque canonical byte slices without re-encoding.

use std::convert::TryFrom;

use thiserror::Error;

use crate::raft::{
    EntryKind, LogEntry,
    rpc::{Correlation, Message, Rpc},
};

/// 4-byte big-endian `u32` length prefix preceding every wire frame.
pub const FRAME_HEADER_LEN: usize = 4;

/// Default maximum frame payload size in bytes (1 MiB).
pub const DEFAULT_MAX_FRAME_BYTES: usize = 1024 * 1024;

/// Default maximum number of log entries in a single `AppendEntries` RPC.
pub const DEFAULT_MAX_ENTRIES_PER_APPEND: usize = 4096;

/// Default maximum command payload bytes per log entry.
pub const DEFAULT_MAX_ENTRY_PAYLOAD_BYTES: usize = 512 * 1024;

/// Supported peer wire schema version.
pub const WIRE_SCHEMA_VERSION: u16 = 1;

const FRAME_TAG_HELLO: u8 = 0x01;
const FRAME_TAG_RAFT: u8 = 0x02;

const RPC_TAG_REQUEST_VOTE: u8 = 0x01;
const RPC_TAG_VOTE_RESPONSE: u8 = 0x02;
const RPC_TAG_APPEND_ENTRIES: u8 = 0x03;
const RPC_TAG_APPEND_RESPONSE: u8 = 0x04;

const ENTRY_TAG_NOOP: u8 = 0x00;
const ENTRY_TAG_COMMAND: u8 = 0x01;

/// Bounds enforced by wire framing and RPC decoding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WireLimits {
    /// Maximum encoded frame body size in bytes (excluding the 4-byte length prefix).
    pub max_frame_bytes: usize,
    /// Maximum number of log entries allowed in one `AppendEntries` message.
    pub max_entries_per_append: usize,
    /// Maximum opaque byte length of a single `EntryKind::Command` payload.
    pub max_entry_payload_bytes: usize,
}

impl Default for WireLimits {
    fn default() -> Self {
        Self {
            max_frame_bytes: DEFAULT_MAX_FRAME_BYTES,
            max_entries_per_append: DEFAULT_MAX_ENTRIES_PER_APPEND,
            max_entry_payload_bytes: DEFAULT_MAX_ENTRY_PAYLOAD_BYTES,
        }
    }
}

/// Top-level peer TCP frame payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PeerFrame {
    /// Initial connection handshake identifying the connecting cluster member.
    Hello {
        /// Claimed sender node ID.
        node_id: u64,
    },
    /// Pure Raft RPC message.
    Raft(Message),
}

/// Typed wire framing and canonical envelope codec errors.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum WireError {
    /// Frame length prefix was zero.
    #[error("empty wire frame (length 0)")]
    EmptyFrame,

    /// Frame length or buffered input exceeded `max_frame_bytes`.
    #[error("wire frame size {len} exceeds maximum {max} bytes")]
    FrameTooLarge {
        /// Declared or observed byte length.
        len: usize,
        /// Configured upper bound.
        max: usize,
    },

    /// Unsupported wire schema version.
    #[error("unsupported wire schema version {0}")]
    UnsupportedSchema(u16),

    /// Unknown frame or RPC or entry kind tag.
    #[error("unknown {kind} tag 0x{tag:02x}")]
    UnknownTag {
        /// Tag category.
        kind: &'static str,
        /// Observed tag byte.
        tag: u8,
    },

    /// Buffer ended before the declared field or payload completed.
    #[error("truncated wire payload at offset {offset}: needed {needed}, have {remaining}")]
    Truncated {
        /// Byte offset where the shortage occurred.
        offset: usize,
        /// Required byte count.
        needed: usize,
        /// Remaining bytes in buffer.
        remaining: usize,
    },

    /// Extra trailing bytes remained after decoding a complete frame.
    #[error("trailing {0} bytes after wire frame")]
    TrailingBytes(usize),

    /// Invalid boolean byte (must be 0 or 1).
    #[error("invalid boolean byte 0x{0:02x}")]
    InvalidBool(u8),

    /// `AppendEntries` entry count exceeded `max_entries_per_append`.
    #[error("append entries count {count} exceeds maximum {max}")]
    TooManyEntries {
        /// Declared entry count.
        count: usize,
        /// Configured bound.
        max: usize,
    },

    /// Single log entry payload exceeded `max_entry_payload_bytes`.
    #[error("entry payload length {len} exceeds maximum {max}")]
    EntryPayloadTooLarge {
        /// Declared payload length.
        len: usize,
        /// Configured bound.
        max: usize,
    },
}

/// Encodes `payload` as a 4-byte big-endian length prefix followed by `payload`.
pub fn encode_frame(payload: &[u8], max_frame_bytes: usize) -> Result<Vec<u8>, WireError> {
    if payload.is_empty() {
        return Err(WireError::EmptyFrame);
    }
    if payload.len() > max_frame_bytes {
        return Err(WireError::FrameTooLarge {
            len: payload.len(),
            max: max_frame_bytes,
        });
    }
    let len_u32 = u32::try_from(payload.len()).map_err(|_| WireError::FrameTooLarge {
        len: payload.len(),
        max: max_frame_bytes,
    })?;
    let mut out = Vec::with_capacity(FRAME_HEADER_LEN + payload.len());
    out.extend_from_slice(&len_u32.to_be_bytes());
    out.extend_from_slice(payload);
    Ok(out)
}

/// Incremental bounded decoder for length-prefixed frames arriving in arbitrary chunks.
#[derive(Debug, Clone)]
pub struct FrameDecoder {
    max_frame_bytes: usize,
    buf: Vec<u8>,
}

impl FrameDecoder {
    /// Creates a new decoder enforcing `max_frame_bytes` per frame.
    pub fn new(max_frame_bytes: usize) -> Self {
        Self {
            max_frame_bytes,
            buf: Vec::new(),
        }
    }

    /// Returns the configured maximum frame size in bytes.
    pub fn max_frame_bytes(&self) -> usize {
        self.max_frame_bytes
    }

    /// Appends incoming bytes and validates length bounds immediately.
    pub fn push(&mut self, chunk: &[u8]) -> Result<(), WireError> {
        if self.buf.len().saturating_add(chunk.len())
            > self.max_frame_bytes.saturating_add(FRAME_HEADER_LEN)
        {
            return Err(WireError::FrameTooLarge {
                len: self.buf.len().saturating_add(chunk.len()),
                max: self.max_frame_bytes,
            });
        }
        self.buf.extend_from_slice(chunk);
        if self.buf.len() >= FRAME_HEADER_LEN {
            let len =
                u32::from_be_bytes([self.buf[0], self.buf[1], self.buf[2], self.buf[3]]) as usize;
            if len == 0 {
                return Err(WireError::EmptyFrame);
            }
            if len > self.max_frame_bytes {
                return Err(WireError::FrameTooLarge {
                    len,
                    max: self.max_frame_bytes,
                });
            }
        }
        Ok(())
    }

    /// Extracts the next complete frame payload if available, or `Ok(None)` if partial.
    pub fn next_frame(&mut self) -> Result<Option<Vec<u8>>, WireError> {
        if self.buf.len() < FRAME_HEADER_LEN {
            return Ok(None);
        }
        let len = u32::from_be_bytes([self.buf[0], self.buf[1], self.buf[2], self.buf[3]]) as usize;
        if len == 0 {
            return Err(WireError::EmptyFrame);
        }
        if len > self.max_frame_bytes {
            return Err(WireError::FrameTooLarge {
                len,
                max: self.max_frame_bytes,
            });
        }
        let total = FRAME_HEADER_LEN + len;
        if self.buf.len() < total {
            return Ok(None);
        }
        let payload = self.buf[FRAME_HEADER_LEN..total].to_vec();
        self.buf.drain(..total);
        Ok(Some(payload))
    }
}

/// Encodes a [`PeerFrame`] into a length-prefixed wire frame.
pub fn encode_peer_frame(frame: &PeerFrame, limits: WireLimits) -> Result<Vec<u8>, WireError> {
    let body = encode_peer_body(frame, limits)?;
    encode_frame(&body, limits.max_frame_bytes)
}

/// Encodes a [`PeerFrame`] body without the outer 4-byte length prefix.
pub fn encode_peer_body(frame: &PeerFrame, limits: WireLimits) -> Result<Vec<u8>, WireError> {
    let mut out = Vec::new();
    out.extend_from_slice(&WIRE_SCHEMA_VERSION.to_be_bytes());
    match frame {
        PeerFrame::Hello { node_id } => {
            out.push(FRAME_TAG_HELLO);
            out.extend_from_slice(&node_id.to_be_bytes());
        }
        PeerFrame::Raft(msg) => {
            out.push(FRAME_TAG_RAFT);
            encode_message(&mut out, msg, limits)?;
        }
    }
    if out.len() > limits.max_frame_bytes {
        return Err(WireError::FrameTooLarge {
            len: out.len(),
            max: limits.max_frame_bytes,
        });
    }
    Ok(out)
}

/// Decodes a [`PeerFrame`] from a single complete frame body (excluding length prefix).
pub fn decode_peer_body(bytes: &[u8], limits: WireLimits) -> Result<PeerFrame, WireError> {
    if bytes.len() > limits.max_frame_bytes {
        return Err(WireError::FrameTooLarge {
            len: bytes.len(),
            max: limits.max_frame_bytes,
        });
    }
    let mut r = Reader::new(bytes);
    let version = r.read_u16()?;
    if version != WIRE_SCHEMA_VERSION {
        return Err(WireError::UnsupportedSchema(version));
    }
    let frame = match r.read_u8()? {
        FRAME_TAG_HELLO => {
            let node_id = r.read_u64()?;
            PeerFrame::Hello { node_id }
        }
        FRAME_TAG_RAFT => {
            let msg = decode_message(&mut r, limits)?;
            PeerFrame::Raft(msg)
        }
        tag => {
            return Err(WireError::UnknownTag {
                kind: "peer_frame",
                tag,
            });
        }
    };
    if !r.is_empty() {
        return Err(WireError::TrailingBytes(r.remaining()));
    }
    Ok(frame)
}

fn encode_message(out: &mut Vec<u8>, msg: &Message, limits: WireLimits) -> Result<(), WireError> {
    out.extend_from_slice(&msg.term.to_be_bytes());
    out.extend_from_slice(&msg.from.to_be_bytes());
    out.extend_from_slice(&msg.request_id.to_be_bytes());
    match &msg.rpc {
        Rpc::RequestVote {
            last_log_index,
            last_log_term,
        } => {
            out.push(RPC_TAG_REQUEST_VOTE);
            out.extend_from_slice(&last_log_index.to_be_bytes());
            out.extend_from_slice(&last_log_term.to_be_bytes());
        }
        Rpc::VoteResponse {
            request_id,
            granted,
        } => {
            out.push(RPC_TAG_VOTE_RESPONSE);
            out.extend_from_slice(&request_id.to_be_bytes());
            out.push(u8::from(*granted));
        }
        Rpc::AppendEntries {
            correlation,
            prev_log_term,
            entries,
            leader_commit,
        } => {
            if entries.len() > limits.max_entries_per_append {
                return Err(WireError::TooManyEntries {
                    count: entries.len(),
                    max: limits.max_entries_per_append,
                });
            }
            out.push(RPC_TAG_APPEND_ENTRIES);
            encode_correlation(out, *correlation);
            out.extend_from_slice(&prev_log_term.to_be_bytes());
            out.extend_from_slice(&leader_commit.to_be_bytes());
            let count = u32::try_from(entries.len()).map_err(|_| WireError::TooManyEntries {
                count: entries.len(),
                max: limits.max_entries_per_append,
            })?;
            out.extend_from_slice(&count.to_be_bytes());
            for entry in entries {
                encode_entry(out, entry, limits)?;
            }
        }
        Rpc::AppendResponse {
            correlation,
            success,
            match_index,
            last_log_index,
        } => {
            out.push(RPC_TAG_APPEND_RESPONSE);
            encode_correlation(out, *correlation);
            out.push(u8::from(*success));
            out.extend_from_slice(&match_index.to_be_bytes());
            out.extend_from_slice(&last_log_index.to_be_bytes());
        }
    }
    Ok(())
}

fn encode_correlation(out: &mut Vec<u8>, c: Correlation) {
    out.extend_from_slice(&c.request_id.to_be_bytes());
    out.extend_from_slice(&c.prev_log_index.to_be_bytes());
    out.extend_from_slice(&c.last_log_index.to_be_bytes());
}

fn encode_entry(out: &mut Vec<u8>, entry: &LogEntry, limits: WireLimits) -> Result<(), WireError> {
    out.extend_from_slice(&entry.index.to_be_bytes());
    out.extend_from_slice(&entry.term.to_be_bytes());
    match &entry.kind {
        EntryKind::Noop => {
            out.push(ENTRY_TAG_NOOP);
        }
        EntryKind::Command(bytes) => {
            if bytes.len() > limits.max_entry_payload_bytes {
                return Err(WireError::EntryPayloadTooLarge {
                    len: bytes.len(),
                    max: limits.max_entry_payload_bytes,
                });
            }
            out.push(ENTRY_TAG_COMMAND);
            let len = u32::try_from(bytes.len()).map_err(|_| WireError::EntryPayloadTooLarge {
                len: bytes.len(),
                max: limits.max_entry_payload_bytes,
            })?;
            out.extend_from_slice(&len.to_be_bytes());
            out.extend_from_slice(bytes);
        }
    }
    Ok(())
}

fn decode_message(r: &mut Reader<'_>, limits: WireLimits) -> Result<Message, WireError> {
    let term = r.read_u64()?;
    let from = r.read_u64()?;
    let request_id = r.read_u64()?;
    let rpc = match r.read_u8()? {
        RPC_TAG_REQUEST_VOTE => {
            let last_log_index = r.read_u64()?;
            let last_log_term = r.read_u64()?;
            Rpc::RequestVote {
                last_log_index,
                last_log_term,
            }
        }
        RPC_TAG_VOTE_RESPONSE => {
            let request_id = r.read_u64()?;
            let granted = r.read_bool()?;
            Rpc::VoteResponse {
                request_id,
                granted,
            }
        }
        RPC_TAG_APPEND_ENTRIES => {
            let correlation = decode_correlation(r)?;
            let prev_log_term = r.read_u64()?;
            let leader_commit = r.read_u64()?;
            let count = r.read_u32()? as usize;
            if count > limits.max_entries_per_append {
                return Err(WireError::TooManyEntries {
                    count,
                    max: limits.max_entries_per_append,
                });
            }
            let mut entries = Vec::with_capacity(count);
            for _ in 0..count {
                entries.push(decode_entry(r, limits)?);
            }
            Rpc::AppendEntries {
                correlation,
                prev_log_term,
                entries,
                leader_commit,
            }
        }
        RPC_TAG_APPEND_RESPONSE => {
            let correlation = decode_correlation(r)?;
            let success = r.read_bool()?;
            let match_index = r.read_u64()?;
            let last_log_index = r.read_u64()?;
            Rpc::AppendResponse {
                correlation,
                success,
                match_index,
                last_log_index,
            }
        }
        tag => return Err(WireError::UnknownTag { kind: "rpc", tag }),
    };
    Ok(Message {
        term,
        from,
        request_id,
        rpc,
    })
}

fn decode_correlation(r: &mut Reader<'_>) -> Result<Correlation, WireError> {
    let request_id = r.read_u64()?;
    let prev_log_index = r.read_u64()?;
    let last_log_index = r.read_u64()?;
    Ok(Correlation {
        request_id,
        prev_log_index,
        last_log_index,
    })
}

fn decode_entry(r: &mut Reader<'_>, limits: WireLimits) -> Result<LogEntry, WireError> {
    let index = r.read_u64()?;
    let term = r.read_u64()?;
    let kind = match r.read_u8()? {
        ENTRY_TAG_NOOP => EntryKind::Noop,
        ENTRY_TAG_COMMAND => {
            let len = r.read_u32()? as usize;
            if len > limits.max_entry_payload_bytes {
                return Err(WireError::EntryPayloadTooLarge {
                    len,
                    max: limits.max_entry_payload_bytes,
                });
            }
            let bytes = r.read_bytes(len)?.to_vec();
            EntryKind::Command(bytes)
        }
        tag => {
            return Err(WireError::UnknownTag {
                kind: "entry_kind",
                tag,
            });
        }
    };
    Ok(LogEntry { index, term, kind })
}

struct Reader<'a> {
    buf: &'a [u8],
    offset: usize,
}

impl<'a> Reader<'a> {
    fn new(buf: &'a [u8]) -> Self {
        Self { buf, offset: 0 }
    }

    fn remaining(&self) -> usize {
        self.buf.len().saturating_sub(self.offset)
    }

    fn is_empty(&self) -> bool {
        self.remaining() == 0
    }

    fn read_bytes(&mut self, len: usize) -> Result<&'a [u8], WireError> {
        if self.remaining() < len {
            return Err(WireError::Truncated {
                offset: self.offset,
                needed: len,
                remaining: self.remaining(),
            });
        }
        let slice = &self.buf[self.offset..self.offset + len];
        self.offset += len;
        Ok(slice)
    }

    fn read_u8(&mut self) -> Result<u8, WireError> {
        Ok(self.read_bytes(1)?[0])
    }

    fn read_bool(&mut self) -> Result<bool, WireError> {
        match self.read_u8()? {
            0 => Ok(false),
            1 => Ok(true),
            other => Err(WireError::InvalidBool(other)),
        }
    }

    fn read_u16(&mut self) -> Result<u16, WireError> {
        let s = self.read_bytes(2)?;
        Ok(u16::from_be_bytes([s[0], s[1]]))
    }

    fn read_u32(&mut self) -> Result<u32, WireError> {
        let s = self.read_bytes(4)?;
        Ok(u32::from_be_bytes([s[0], s[1], s[2], s[3]]))
    }

    fn read_u64(&mut self) -> Result<u64, WireError> {
        let s = self.read_bytes(8)?;
        Ok(u64::from_be_bytes([
            s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7],
        ]))
    }
}
