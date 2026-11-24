//! Deterministic JSON Lines traces with verification before replay.
use crate::execution::command::{
    Command, MAX_REQUEST_SEQUENCE, MarketEvent, Request, SCHEMA_VERSION,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;

/// Trace errors; verification fails closed before exposing replay bytes.
#[derive(Debug, Error)]
pub enum TraceError {
    /// Invalid canonical request or event.
    #[error("invalid command: {0}")]
    Command(#[from] crate::common::CommandError),
    /// Publication or read failure.
    #[error("trace I/O: {0}")]
    Io(#[from] std::io::Error),
    /// Invalid JSON framing.
    #[error("invalid trace JSON: {0}")]
    Json(#[from] serde_json::Error),
    /// Trace or metadata failed integrity validation.
    #[error("trace integrity or metadata mismatch")]
    Integrity,
}

/// Trace metadata. All fields, including generation time, are supplied by caller.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TraceManifest {
    /// Schema version.
    pub manifest_version: String,
    /// Stable trace identifier.
    pub trace_id: String,
    /// Source description.
    pub source: String,
    /// Instrument symbol.
    pub symbol: String,
    /// Price scale exponent.
    pub scale_exponent: i8,
    /// Inclusive start time in RFC3339 form.
    pub start_time: String,
    /// Inclusive end time in RFC3339 form.
    pub end_time: String,
    /// Event count.
    pub event_count: usize,
    /// SHA-256 of exact JSON Lines bytes, lower-case hexadecimal.
    pub sha256: String,
    /// Caller-supplied generation time.
    pub generated_at: String,
    /// Optional versioned bar conversion and observation metadata.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bar: Option<super::bar_adapter::BarTraceMetadata>,
    /// Market publisher id used in every canonical request.
    pub publisher_id: u64,
}

/// One JSON Lines record containing a canonical request payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TraceRecord {
    /// Exact canonical request bytes for Raft proposal.
    pub request_bytes: Vec<u8>,
}

/// A verified, owned snapshot; subsequent source mutations cannot affect replay.
#[derive(Debug, Clone)]
pub struct VerifiedTrace {
    payloads: Vec<Vec<u8>>,
}
impl VerifiedTrace {
    /// Canonical payloads to propose to Raft, in trace order.
    pub fn payloads(&self) -> &[Vec<u8>] {
        &self.payloads
    }
}

impl TraceManifest {
    /// Encode normalized events using the frozen request codec, returning JSONL bytes.
    /// Trace and publisher request sequences start at one and are contiguous.
    /// The caller supplies metadata and publisher identity; count and hash are replaced.
    pub fn build(mut self, events: &[MarketEvent]) -> Result<(Self, Vec<u8>), TraceError> {
        let mut bytes = Vec::new();
        let mut previous = 0u64;
        for event in events {
            if event.trace_seq > MAX_REQUEST_SEQUENCE
                || previous.checked_add(1) != Some(event.trace_seq)
            {
                return Err(TraceError::Integrity);
            }
            previous = event.trace_seq;
            let request = Request::new(
                SCHEMA_VERSION,
                self.publisher_id,
                event.trace_seq,
                Command::MarketEvent(event.clone()),
            )?;
            serde_json::to_writer(
                &mut bytes,
                &TraceRecord {
                    request_bytes: request.encode(),
                },
            )?;
            bytes.push(b'\n');
        }
        self.event_count = events.len();
        self.sha256 = hex(&Sha256::digest(&bytes));
        self.validate_metadata()?;
        Ok((self, bytes))
    }

    fn validate_metadata(&self) -> Result<(), TraceError> {
        if let Some(bar) = &self.bar {
            bar.validate().map_err(|_| TraceError::Integrity)?;
        }
        if self.manifest_version != "1.0.0"
            || self.scale_exponent != -4
            || self.trace_id.is_empty()
            || self.source.is_empty()
            || self.symbol.is_empty()
        {
            return Err(TraceError::Integrity);
        }
        let start = crate::market::normalize::parse_timestamp_ns(&self.start_time)
            .map_err(|_| TraceError::Integrity)?;
        let end = crate::market::normalize::parse_timestamp_ns(&self.end_time)
            .map_err(|_| TraceError::Integrity)?;
        crate::market::normalize::parse_timestamp_ns(&self.generated_at)
            .map_err(|_| TraceError::Integrity)?;
        if start > end {
            return Err(TraceError::Integrity);
        }
        Ok(())
    }

    /// Verify the complete exact byte stream and decode every record before replay.
    pub fn verify(&self, bytes: &[u8]) -> Result<VerifiedTrace, TraceError> {
        self.validate_metadata()?;
        if self.sha256 != hex(&Sha256::digest(bytes))
            || (!bytes.is_empty() && !bytes.ends_with(b"\n"))
        {
            return Err(TraceError::Integrity);
        }
        let mut payloads = Vec::new();
        let mut previous = 0u64;
        for line in bytes
            .strip_suffix(b"\n")
            .unwrap_or(bytes)
            .split(|&b| b == b'\n')
            .filter(|line| !bytes.is_empty() || !line.is_empty())
        {
            let record: TraceRecord = serde_json::from_slice(line)?;
            let request = Request::decode(&record.request_bytes)?;
            if request.client_id != self.publisher_id || request.encode() != record.request_bytes {
                return Err(TraceError::Integrity);
            }
            let Command::MarketEvent(event) = request.command else {
                return Err(TraceError::Integrity);
            };
            if event.trace_seq > MAX_REQUEST_SEQUENCE
                || previous.checked_add(1) != Some(event.trace_seq)
                || request.request_sequence != event.trace_seq
            {
                return Err(TraceError::Integrity);
            }
            previous = event.trace_seq;
            payloads.push(record.request_bytes);
        }
        if payloads.len() != self.event_count {
            return Err(TraceError::Integrity);
        }
        Ok(VerifiedTrace { payloads })
    }
}
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Publish an immutable trace pair in a newly created directory.
///
/// The directory name must not exist. A reader must use [`load_published`],
/// which verifies the complete pair before providing any replay bytes. An
/// interrupted publication can leave an incomplete directory which fails closed.
pub fn publish(
    directory: &std::path::Path,
    manifest: &TraceManifest,
    bytes: &[u8],
) -> Result<(), TraceError> {
    use std::io::Write;
    manifest.verify(bytes)?;
    std::fs::create_dir(directory)?;
    (|| {
        let mut trace = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(directory.join("trace.jsonl"))?;
        trace.write_all(bytes)?;
        trace.sync_all()?;
        let mut metadata = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(directory.join("trace_manifest.json"))?;
        serde_json::to_writer(&mut metadata, manifest)?;
        metadata.write_all(b"\n")?;
        metadata.sync_all()?;
        Ok::<(), TraceError>(())
    })()
}

/// Load a complete published pair and verify it before exposing payloads.
pub fn load_published(
    directory: &std::path::Path,
) -> Result<(TraceManifest, VerifiedTrace), TraceError> {
    let manifest: TraceManifest =
        serde_json::from_slice(&std::fs::read(directory.join("trace_manifest.json"))?)?;
    let bytes = std::fs::read(directory.join("trace.jsonl"))?;
    let verified = manifest.verify(&bytes)?;
    Ok((manifest, verified))
}
