//! Offline common-index digest history checker (`fault-campaign`, `experiments.md` §7.2).
//!
//! Consumes `simulation`/`runtime` `DigestRecord` histories (JSONL from `DigestSink` or JSON arrays),
//! verifies contiguous per-incarnation index ranges, term monotonicity, and canonical
//! term/log/state/component digest equality at every common applied index.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::Parser;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// CLI arguments for `check-digest-history`.
#[derive(Debug, Parser)]
#[command(
    name = "check-digest-history",
    about = "Offline common-index Raft digest history verifier (experiments.md §7.2)"
)]
struct Cli {
    /// Input digest history file(s) or directory(ies) containing .jsonl/.log/.json files.
    #[arg(long, required = true, num_args = 1..)]
    input: Vec<PathBuf>,

    /// Output JSON report path.
    #[arg(long, required = true)]
    output: PathBuf,
}

/// 32-byte SHA-256 digest parsed at the serialization boundary.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct DigestBytes([u8; 32]);

impl DigestBytes {
    fn parse_hex(raw: &str) -> Result<Self, CheckError> {
        if raw.len() != 64 {
            return Err(CheckError::InvalidDigestHex {
                value: raw.to_owned(),
                reason: format!("expected 64 hex chars, got {}", raw.len()),
            });
        }
        let mut out = [0u8; 32];
        let (chunks, _) = raw.as_bytes().as_chunks::<2>();
        for (idx, chunk) in chunks.iter().enumerate() {
            let hi = hex_nibble(chunk[0]).ok_or_else(|| CheckError::InvalidDigestHex {
                value: raw.to_owned(),
                reason: format!("invalid hex byte at offset {}", idx * 2),
            })?;
            let lo = hex_nibble(chunk[1]).ok_or_else(|| CheckError::InvalidDigestHex {
                value: raw.to_owned(),
                reason: format!("invalid hex byte at offset {}", idx * 2 + 1),
            })?;
            out[idx] = (hi << 4) | lo;
        }
        Ok(Self(out))
    }

    fn to_hex(self) -> String {
        const HEX: &[u8; 16] = b"0123456789abcdef";
        let mut s = String::with_capacity(64);
        for b in self.0 {
            s.push(HEX[(b >> 4) as usize] as char);
            s.push(HEX[(b & 0x0f) as usize] as char);
        }
        s
    }
}

impl fmt::Debug for DigestBytes {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_hex())
    }
}

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Wire DTO matching `SerializedDigestRecord` from `src/node/digest_history.rs`.
#[derive(Debug, Deserialize)]
struct WireDigestRecord {
    node: u64,
    incarnation: u64,
    index: u64,
    term: u64,
    d_log: String,
    d_state: String,
    component_digests: WireComponentDigests,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum WireComponentDigests {
    Pairs(Vec<(String, String)>),
    Map(BTreeMap<String, String>),
}

/// Validated domain digest record.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ParsedDigestRecord {
    node: u64,
    incarnation: u64,
    index: u64,
    term: u64,
    d_log: DigestBytes,
    d_state: DigestBytes,
    component_digests: BTreeMap<String, DigestBytes>,
}

impl TryFrom<WireDigestRecord> for ParsedDigestRecord {
    type Error = CheckError;

    fn try_from(wire: WireDigestRecord) -> Result<Self, Self::Error> {
        if wire.index == 0 {
            return Err(CheckError::InvalidAppliedIndex {
                node: wire.node,
                incarnation: wire.incarnation,
                index: wire.index,
            });
        }
        let d_log = DigestBytes::parse_hex(&wire.d_log)?;
        let d_state = DigestBytes::parse_hex(&wire.d_state)?;
        let mut component_digests = BTreeMap::new();
        match wire.component_digests {
            WireComponentDigests::Pairs(pairs) => {
                for (name, hex) in pairs {
                    let digest = DigestBytes::parse_hex(&hex)?;
                    if component_digests.insert(name.clone(), digest).is_some() {
                        return Err(CheckError::DuplicateComponent {
                            node: wire.node,
                            incarnation: wire.incarnation,
                            index: wire.index,
                            component: name,
                        });
                    }
                }
            }
            WireComponentDigests::Map(map) => {
                for (name, hex) in map {
                    let digest = DigestBytes::parse_hex(&hex)?;
                    component_digests.insert(name, digest);
                }
            }
        }
        Ok(Self {
            node: wire.node,
            incarnation: wire.incarnation,
            index: wire.index,
            term: wire.term,
            d_log,
            d_state,
            component_digests,
        })
    }
}

/// Typed input/parsing errors (exit code 2).
#[derive(Debug, Error)]
enum CheckError {
    #[error("failed to read input path {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("no digest history files found in input")]
    NoInputFiles,

    #[error("no digest records found in input files")]
    EmptyInput,

    #[error("malformed JSON in {path} (record {record_num}): {source}")]
    JsonParse {
        path: PathBuf,
        record_num: usize,
        #[source]
        source: serde_json::Error,
    },

    #[error("invalid digest hex '{value}': {reason}")]
    InvalidDigestHex { value: String, reason: String },

    #[error("invalid applied index {index} for node {node} inc {incarnation} (must be >= 1)")]
    InvalidAppliedIndex {
        node: u64,
        incarnation: u64,
        index: u64,
    },

    #[error("duplicate component '{component}' at node {node} inc {incarnation} index {index}")]
    DuplicateComponent {
        node: u64,
        incarnation: u64,
        index: u64,
        component: String,
    },

    #[error("failed to serialize or write output report {path}: {message}")]
    OutputWrite { path: PathBuf, message: String },
}

/// Stream identifier `(node_id, incarnation)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
struct StreamId {
    node: u64,
    incarnation: u64,
}

/// Specific invariant violation detected in the digest history.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Violation {
    InsufficientStreams {
        observed_streams: usize,
        detail: String,
    },
    MissingIndex {
        node: u64,
        incarnation: u64,
        expected_index: u64,
        actual_index: u64,
    },
    NonMonotonicIndex {
        node: u64,
        incarnation: u64,
        previous_index: u64,
        actual_index: u64,
    },
    TermRegression {
        node: u64,
        incarnation: u64,
        index: u64,
        previous_term: u64,
        actual_term: u64,
    },
    NoCommonIndexes {
        detail: String,
    },
    TermMismatch {
        index: u64,
        node_a: u64,
        incarnation_a: u64,
        term_a: u64,
        node_b: u64,
        incarnation_b: u64,
        term_b: u64,
    },
    LogDigestMismatch {
        index: u64,
        node_a: u64,
        incarnation_a: u64,
        d_log_a: String,
        node_b: u64,
        incarnation_b: u64,
        d_log_b: String,
    },
    StateDigestMismatch {
        index: u64,
        node_a: u64,
        incarnation_a: u64,
        d_state_a: String,
        node_b: u64,
        incarnation_b: u64,
        d_state_b: String,
    },
    ComponentDigestMismatch {
        index: u64,
        node_a: u64,
        incarnation_a: u64,
        node_b: u64,
        incarnation_b: u64,
        detail: String,
    },
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "UPPERCASE")]
enum Verdict {
    Pass,
    Fail,
}

#[derive(Debug, Serialize)]
struct StreamSummary {
    node: u64,
    incarnation: u64,
    first_index: u64,
    last_index: u64,
    record_count: usize,
}

#[derive(Debug, Serialize)]
struct VerificationReport {
    verdict: Verdict,
    files_read: Vec<String>,
    total_records: usize,
    streams: Vec<StreamSummary>,
    max_common_index: u64,
    common_indexes_checked: usize,
    violations: Vec<Violation>,
}

fn collect_input_files(inputs: &[PathBuf]) -> Result<Vec<PathBuf>, CheckError> {
    let mut files = Vec::new();
    for path in inputs {
        let meta = fs::metadata(path).map_err(|source| CheckError::Io {
            path: path.clone(),
            source,
        })?;
        if meta.is_file() {
            files.push(path.clone());
        } else if meta.is_dir() {
            let mut dir_entries = Vec::new();
            let rd = fs::read_dir(path).map_err(|source| CheckError::Io {
                path: path.clone(),
                source,
            })?;
            for entry_res in rd {
                let entry = entry_res.map_err(|source| CheckError::Io {
                    path: path.clone(),
                    source,
                })?;
                let p = entry.path();
                if p.is_file() {
                    let is_hidden = p
                        .file_name()
                        .and_then(|n| n.to_str())
                        .is_some_and(|n| n.starts_with('.'));
                    let has_digest_ext = p
                        .extension()
                        .and_then(|e| e.to_str())
                        .is_some_and(|e| matches!(e, "jsonl" | "log" | "json"));
                    if !is_hidden && has_digest_ext {
                        dir_entries.push(p);
                    }
                }
            }
            dir_entries.sort();
            files.extend(dir_entries);
        }
    }
    if files.is_empty() {
        return Err(CheckError::NoInputFiles);
    }
    Ok(files)
}

fn parse_file_records(path: &Path) -> Result<Vec<ParsedDigestRecord>, CheckError> {
    let raw = fs::read_to_string(path).map_err(|source| CheckError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }

    if trimmed.starts_with('[') {
        let wire_list: Vec<WireDigestRecord> =
            serde_json::from_str(trimmed).map_err(|source| CheckError::JsonParse {
                path: path.to_path_buf(),
                record_num: 1,
                source,
            })?;
        return wire_list
            .into_iter()
            .map(ParsedDigestRecord::try_from)
            .collect();
    }

    let mut out = Vec::new();
    for (line_idx, line) in raw.lines().enumerate() {
        let line_trimmed = line.trim();
        if line_trimmed.is_empty() {
            continue;
        }
        let wire: WireDigestRecord =
            serde_json::from_str(line_trimmed).map_err(|source| CheckError::JsonParse {
                path: path.to_path_buf(),
                record_num: line_idx + 1,
                source,
            })?;
        out.push(ParsedDigestRecord::try_from(wire)?);
    }
    Ok(out)
}

fn verify_records(files_read: Vec<String>, records: Vec<ParsedDigestRecord>) -> VerificationReport {
    let total_records = records.len();
    let mut by_stream: BTreeMap<StreamId, Vec<ParsedDigestRecord>> = BTreeMap::new();
    for rec in records {
        let sid = StreamId {
            node: rec.node,
            incarnation: rec.incarnation,
        };
        by_stream.entry(sid).or_default().push(rec);
    }

    let mut violations = Vec::new();
    let mut indexed_streams: BTreeMap<StreamId, BTreeMap<u64, ParsedDigestRecord>> =
        BTreeMap::new();
    let mut stream_summaries = Vec::with_capacity(by_stream.len());

    // 1. Check per-incarnation contiguity (must start at 1 and increment by 1) and term monotonicity.
    for (sid, recs) in by_stream {
        let mut expected_index: u64 = 1;
        let mut prev_index: u64 = 0;
        let mut prev_term: u64 = 0;
        let mut map = BTreeMap::new();
        let mut first_index = 0;
        let mut last_index = 0;

        for rec in &recs {
            if first_index == 0 {
                first_index = rec.index;
            }
            last_index = rec.index;

            if rec.index <= prev_index {
                violations.push(Violation::NonMonotonicIndex {
                    node: sid.node,
                    incarnation: sid.incarnation,
                    previous_index: prev_index,
                    actual_index: rec.index,
                });
            } else if rec.index != expected_index {
                violations.push(Violation::MissingIndex {
                    node: sid.node,
                    incarnation: sid.incarnation,
                    expected_index,
                    actual_index: rec.index,
                });
            }

            if rec.term < prev_term {
                violations.push(Violation::TermRegression {
                    node: sid.node,
                    incarnation: sid.incarnation,
                    index: rec.index,
                    previous_term: prev_term,
                    actual_term: rec.term,
                });
            }

            prev_index = rec.index;
            prev_term = rec.term;
            expected_index = rec.index.saturating_add(1);
            map.insert(rec.index, rec.clone());
        }

        stream_summaries.push(StreamSummary {
            node: sid.node,
            incarnation: sid.incarnation,
            first_index,
            last_index,
            record_count: recs.len(),
        });
        indexed_streams.insert(sid, map);
    }

    if indexed_streams.len() < 2 {
        violations.push(Violation::InsufficientStreams {
            observed_streams: indexed_streams.len(),
            detail:
                "common-index verification requires at least 2 distinct (node, incarnation) streams"
                    .to_owned(),
        });
        return VerificationReport {
            verdict: Verdict::Fail,
            files_read,
            total_records,
            streams: stream_summaries,
            max_common_index: 0,
            common_indexes_checked: 0,
            violations,
        };
    }

    // Compute max_common_index across all streams (1..=min(last_index)), and collect all indexes
    // present in >= 2 streams so partial-progress pairs are also verified.
    let max_common_index = stream_summaries
        .iter()
        .map(|s| s.last_index)
        .min()
        .unwrap_or(0);

    let mut all_indexes = BTreeSet::new();
    for map in indexed_streams.values() {
        for &idx in map.keys() {
            all_indexes.insert(idx);
        }
    }

    let mut common_indexes_checked = 0usize;
    for idx in all_indexes {
        let mut present: Vec<(&StreamId, &ParsedDigestRecord)> = Vec::new();
        for (sid, map) in &indexed_streams {
            if let Some(rec) = map.get(&idx) {
                present.push((sid, rec));
            }
        }
        if present.len() < 2 {
            continue;
        }
        common_indexes_checked += 1;

        let (base_sid, base_rec) = present[0];
        for &(other_sid, other_rec) in &present[1..] {
            if base_rec.term != other_rec.term {
                violations.push(Violation::TermMismatch {
                    index: idx,
                    node_a: base_sid.node,
                    incarnation_a: base_sid.incarnation,
                    term_a: base_rec.term,
                    node_b: other_sid.node,
                    incarnation_b: other_sid.incarnation,
                    term_b: other_rec.term,
                });
            }
            if base_rec.d_log != other_rec.d_log {
                violations.push(Violation::LogDigestMismatch {
                    index: idx,
                    node_a: base_sid.node,
                    incarnation_a: base_sid.incarnation,
                    d_log_a: base_rec.d_log.to_hex(),
                    node_b: other_sid.node,
                    incarnation_b: other_sid.incarnation,
                    d_log_b: other_rec.d_log.to_hex(),
                });
            }
            if base_rec.d_state != other_rec.d_state {
                violations.push(Violation::StateDigestMismatch {
                    index: idx,
                    node_a: base_sid.node,
                    incarnation_a: base_sid.incarnation,
                    d_state_a: base_rec.d_state.to_hex(),
                    node_b: other_sid.node,
                    incarnation_b: other_sid.incarnation,
                    d_state_b: other_rec.d_state.to_hex(),
                });
            }
            if base_rec.component_digests != other_rec.component_digests {
                let detail = describe_component_diff(
                    &base_rec.component_digests,
                    &other_rec.component_digests,
                );
                violations.push(Violation::ComponentDigestMismatch {
                    index: idx,
                    node_a: base_sid.node,
                    incarnation_a: base_sid.incarnation,
                    node_b: other_sid.node,
                    incarnation_b: other_sid.incarnation,
                    detail,
                });
            }
        }
    }

    if common_indexes_checked == 0 {
        violations.push(Violation::NoCommonIndexes {
            detail: "no applied index is shared by at least two streams".to_owned(),
        });
    }

    let verdict = if violations.is_empty() {
        Verdict::Pass
    } else {
        Verdict::Fail
    };

    VerificationReport {
        verdict,
        files_read,
        total_records,
        streams: stream_summaries,
        max_common_index,
        common_indexes_checked,
        violations,
    }
}

fn describe_component_diff(
    a: &BTreeMap<String, DigestBytes>,
    b: &BTreeMap<String, DigestBytes>,
) -> String {
    let mut keys = BTreeSet::new();
    keys.extend(a.keys().cloned());
    keys.extend(b.keys().cloned());
    let mut diffs = Vec::new();
    for k in keys {
        match (a.get(&k), b.get(&k)) {
            (Some(va), Some(vb)) if va != vb => {
                diffs.push(format!("{k}: {} != {}", va.to_hex(), vb.to_hex()));
            }
            (Some(_), None) => diffs.push(format!("{k}: missing in B")),
            (None, Some(_)) => diffs.push(format!("{k}: missing in A")),
            _ => {}
        }
    }
    diffs.join("; ")
}

fn write_report(path: &Path, report: &VerificationReport) -> Result<(), CheckError> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|e| CheckError::OutputWrite {
            path: path.to_path_buf(),
            message: e.to_string(),
        })?;
    }
    let json = serde_json::to_string_pretty(report).map_err(|e| CheckError::OutputWrite {
        path: path.to_path_buf(),
        message: e.to_string(),
    })?;
    fs::write(path, format!("{json}\n")).map_err(|e| CheckError::OutputWrite {
        path: path.to_path_buf(),
        message: e.to_string(),
    })?;
    Ok(())
}

fn run(cli: Cli) -> Result<Verdict, CheckError> {
    let files = collect_input_files(&cli.input)?;
    let mut all_records = Vec::new();
    let mut files_read = Vec::with_capacity(files.len());
    for file in &files {
        files_read.push(file.display().to_string());
        all_records.extend(parse_file_records(file)?);
    }
    if all_records.is_empty() {
        return Err(CheckError::EmptyInput);
    }
    let report = verify_records(files_read, all_records);
    write_report(&cli.output, &report)?;
    Ok(report.verdict)
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(Verdict::Pass) => ExitCode::SUCCESS,
        Ok(Verdict::Fail) => {
            eprintln!("check-digest-history: FAIL (violations recorded in output report)");
            ExitCode::from(1)
        }
        Err(err) => {
            eprintln!("check-digest-history: ERROR: {err}");
            ExitCode::from(2)
        }
    }
}
