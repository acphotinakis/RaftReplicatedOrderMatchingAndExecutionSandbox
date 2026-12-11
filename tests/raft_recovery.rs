//! Integration tests for storage-recovery: conservative EOF-short crash recovery,
//! staged initialization handling, corruption refusal, and zero-commit restart.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use rromes::raft::{
    EntryKind, HardState, LogEntry, PersistBatch, PersistToken, RaftConfig, RaftCore, State,
};
use rromes::storage::hard_state::HARD_STATE_FILE_NAME;
use rromes::storage::recovery::recover_node;
use rromes::storage::recovery::recover_node_os;
use rromes::storage::sync::{DurabilityLabel, StorageIo};
use rromes::storage::wal::{WAL_FILE_NAME, WalConfig, encode_wal_record};
use rromes::storage::{NodeStorage, PersistencePort, StorageError};

static NEXT_TMP_ID: AtomicU64 = AtomicU64::new(1);

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(prefix: &str) -> Self {
        let id = NEXT_TMP_ID.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("rromes_{prefix}_{}_{}", std::process::id(), id));
        if path.exists() {
            let _ = fs::remove_dir_all(&path);
        }
        fs::create_dir_all(&path).expect("create temp dir");
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

#[derive(Debug, Clone)]
struct MockFile {
    path: PathBuf,
}

#[derive(Debug, Default)]
struct RecordingStorageIo {
    dirs: BTreeMap<PathBuf, ()>,
    files: BTreeMap<PathBuf, Vec<u8>>,
    truncations: Vec<(String, u64)>,
    syncs: Vec<String>,
}

impl RecordingStorageIo {
    fn from_os_dir(node_dir: &Path) -> Self {
        let mut io = Self::default();
        io.dirs.insert(node_dir.to_path_buf(), ());
        for name in [HARD_STATE_FILE_NAME, WAL_FILE_NAME] {
            let p = node_dir.join(name);
            if p.exists() {
                io.files.insert(p.clone(), fs::read(&p).expect("read file"));
            }
        }
        io
    }
}

impl StorageIo for RecordingStorageIo {
    type FileHandle = MockFile;

    fn durability(&self) -> DurabilityLabel {
        DurabilityLabel::NonDurable {
            reason: "recording-mock-io",
        }
    }

    fn exists(&self, path: &Path) -> bool {
        self.dirs.contains_key(path) || self.files.contains_key(path)
    }

    fn create_dir(&mut self, path: &Path) -> io::Result<()> {
        self.dirs.insert(path.to_path_buf(), ());
        Ok(())
    }

    fn remove_dir_all(&mut self, path: &Path) -> io::Result<()> {
        self.dirs.retain(|k, _| !k.starts_with(path));
        self.files.retain(|k, _| !k.starts_with(path));
        Ok(())
    }

    fn open_read(&mut self, path: &Path) -> io::Result<Self::FileHandle> {
        if !self.files.contains_key(path) {
            return Err(io::Error::new(io::ErrorKind::NotFound, "missing"));
        }
        Ok(MockFile {
            path: path.to_path_buf(),
        })
    }

    fn open_write_new(&mut self, path: &Path) -> io::Result<Self::FileHandle> {
        self.files.insert(path.to_path_buf(), Vec::new());
        Ok(MockFile {
            path: path.to_path_buf(),
        })
    }

    fn open_read_write(&mut self, path: &Path) -> io::Result<Self::FileHandle> {
        if !self.files.contains_key(path) {
            return Err(io::Error::new(io::ErrorKind::NotFound, "missing"));
        }
        Ok(MockFile {
            path: path.to_path_buf(),
        })
    }

    fn file_len(&self, file: &Self::FileHandle) -> io::Result<u64> {
        self.files
            .get(&file.path)
            .map(|v| v.len() as u64)
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "missing"))
    }

    fn read_at(&self, file: &Self::FileHandle, buf: &mut [u8], offset: u64) -> io::Result<usize> {
        let data = self
            .files
            .get(&file.path)
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "missing"))?;
        let off = offset as usize;
        if off >= data.len() {
            return Ok(0);
        }
        let n = buf.len().min(data.len() - off);
        buf[..n].copy_from_slice(&data[off..off + n]);
        Ok(n)
    }

    fn write_at(
        &mut self,
        file: &mut Self::FileHandle,
        buf: &[u8],
        offset: u64,
    ) -> io::Result<usize> {
        let data = self
            .files
            .get_mut(&file.path)
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "missing"))?;
        let off = offset as usize;
        if off + buf.len() > data.len() {
            data.resize(off + buf.len(), 0);
        }
        data[off..off + buf.len()].copy_from_slice(buf);
        Ok(buf.len())
    }

    fn set_len(&mut self, file: &mut Self::FileHandle, len: u64) -> io::Result<()> {
        let data = self
            .files
            .get_mut(&file.path)
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "missing"))?;
        data.resize(len as usize, 0);
        let name = file
            .path
            .file_name()
            .expect("filename")
            .to_string_lossy()
            .into_owned();
        self.truncations.push((name, len));
        Ok(())
    }

    fn sync_file(&mut self, file: &Self::FileHandle) -> io::Result<()> {
        let name = file
            .path
            .file_name()
            .expect("filename")
            .to_string_lossy()
            .into_owned();
        self.syncs.push(name);
        Ok(())
    }

    fn sync_dir(&mut self, _path: &Path) -> io::Result<()> {
        Ok(())
    }

    fn rename(&mut self, from: &Path, to: &Path) -> io::Result<()> {
        if let Some(data) = self.files.remove(from) {
            self.files.insert(to.to_path_buf(), data);
        }
        Ok(())
    }
}

#[test]
fn valid_empty_wal_and_hardstate_restores_follower_at_zero() {
    let tmp = TempDir::new("rec_empty");
    let _storage =
        NodeStorage::init_fresh_os(tmp.path(), "node-1", WalConfig::default()).expect("init");
    drop(_storage);

    let outcome =
        recover_node_os(&tmp.path().join("node-1"), WalConfig::default()).expect("recover empty");
    assert_eq!(
        outcome.hard_state,
        HardState {
            current_term: 0,
            voted_for: None
        }
    );
    assert!(outcome.entries.is_empty());
    assert!(!outcome.truncated_torn_tail);
    assert_eq!(outcome.truncated_bytes, 0);

    let (_storage, core) = outcome
        .into_replication_core(
            RaftConfig {
                node_id: 1,
                rng_seed: 7,
            },
            [1, 2, 3],
            5,
            10,
        )
        .expect("into_replication_core");
    let status = core.status();
    assert_eq!(status.role, State::Follower);
    assert_eq!(status.term, 0);
    assert_eq!(status.commit_index, 0);
    assert_eq!(core.log().last_index(), 0);
}

#[test]
fn partial_or_empty_directory_fixtures_refuse_startup() {
    // 1. WAL-only (missing hardstate).
    let tmp_wal_only = TempDir::new("rec_wal_only");
    let dir_wal_only = tmp_wal_only.path().join("node-1");
    fs::create_dir_all(&dir_wal_only).expect("mkdir");
    fs::write(dir_wal_only.join(WAL_FILE_NAME), b"").expect("write wal");
    assert!(matches!(
        recover_node_os(&dir_wal_only, WalConfig::default()),
        Err(StorageError::NotInitialized(_))
    ));

    // 2. Hardstate-only (missing WAL).
    let tmp_hs_only = TempDir::new("rec_hs_only");
    NodeStorage::init_fresh_os(tmp_hs_only.path(), "node-1", WalConfig::default()).expect("init");
    let dir_hs_only = tmp_hs_only.path().join("node-1");
    fs::remove_file(dir_hs_only.join(WAL_FILE_NAME)).expect("remove wal");
    assert!(matches!(
        recover_node_os(&dir_hs_only, WalConfig::default()),
        Err(StorageError::NotInitialized(_))
    ));

    // 3. Staging-only initialization: recover refuses final path, explicit init_fresh retries.
    let tmp_staging = TempDir::new("rec_staging_only");
    let staging_dir = tmp_staging.path().join(".node-1.init.tmp");
    fs::create_dir_all(&staging_dir).expect("mkdir staging");
    fs::write(staging_dir.join("partial"), b"abc").expect("write partial");
    let final_dir = tmp_staging.path().join("node-1");
    assert!(matches!(
        recover_node_os(&final_dir, WalConfig::default()),
        Err(StorageError::NotInitialized(_))
    ));
    NodeStorage::init_fresh_os(tmp_staging.path(), "node-1", WalConfig::default())
        .expect("retry fresh init");
    assert!(!staging_dir.exists());

    // 4. Empty final directory requires explicit init (recover refuses; init_fresh refuses overwrite).
    let tmp_empty_final = TempDir::new("rec_empty_final");
    let empty_final = tmp_empty_final.path().join("node-1");
    fs::create_dir_all(&empty_final).expect("mkdir empty final");
    assert!(matches!(
        recover_node_os(&empty_final, WalConfig::default()),
        Err(StorageError::NotInitialized(_))
    ));
    assert!(matches!(
        NodeStorage::init_fresh_os(tmp_empty_final.path(), "node-1", WalConfig::default()),
        Err(StorageError::AlreadyInitialized(_))
    ));
}

#[test]
fn every_header_payload_trailer_byte_cut_truncates_and_syncs_prefix() {
    let tmp = TempDir::new("rec_byte_cuts");
    let mut storage =
        NodeStorage::init_fresh_os(tmp.path(), "node-1", WalConfig::default()).expect("init");
    let e1 = LogEntry {
        index: 1,
        term: 1,
        kind: EntryKind::Noop,
    };
    storage
        .persist(&PersistBatch {
            token: PersistToken(1),
            hard_state: Some(HardState {
                current_term: 1,
                voted_for: Some(1),
            }),
            truncate_from: None,
            append: vec![e1.clone()],
        })
        .expect("persist prefix");
    drop(storage);

    let node_dir = tmp.path().join("node-1");
    let wal_path = node_dir.join(WAL_FILE_NAME);
    let prefix_bytes = fs::read(&wal_path).expect("read prefix");
    let e2 = LogEntry {
        index: 2,
        term: 1,
        kind: EntryKind::Command(vec![0x10, 0x20, 0x30, 0x40, 0x50, 0x60, 0x70, 0x80]),
    };
    let e2_bytes = encode_wal_record(&e2, 1024).expect("encode e2");
    assert_eq!(e2_bytes.len(), 40); // 28 header + 8 payload + 4 CRC

    // Every cut in 1..40 covers every header byte (1..28), payload byte (28..36), and trailer byte (36..40).
    for cut in 1..e2_bytes.len() {
        let mut combined = prefix_bytes.clone();
        combined.extend_from_slice(&e2_bytes[..cut]);
        fs::write(&wal_path, &combined).expect("write cut wal");

        let io = RecordingStorageIo::from_os_dir(&node_dir);
        let outcome = recover_node(io, &node_dir, WalConfig::default()).expect("recover cut");
        assert!(outcome.truncated_torn_tail, "cut={cut}");
        assert_eq!(outcome.truncated_bytes, cut as u64, "cut={cut}");
        assert_eq!(outcome.entries, vec![e1.clone()], "cut={cut}");
        assert_eq!(
            outcome.storage.io().truncations,
            vec![(WAL_FILE_NAME.to_string(), prefix_bytes.len() as u64)]
        );
        assert_eq!(
            outcome.storage.io().syncs,
            vec![WAL_FILE_NAME.to_string()],
            "cut={cut} must sync after truncate"
        );
    }

    // Spot-check real OS truncation + clean second recovery.
    let mut combined = prefix_bytes.clone();
    combined.extend_from_slice(&e2_bytes[..15]);
    fs::write(&wal_path, &combined).expect("write cut wal on disk");
    let first = recover_node_os(&node_dir, WalConfig::default()).expect("os recover cut");
    assert!(first.truncated_torn_tail);
    assert_eq!(first.truncated_bytes, 15);
    assert_eq!(first.entries, vec![e1.clone()]);
    drop(first);

    let second = recover_node_os(&node_dir, WalConfig::default()).expect("os re-recover");
    assert!(!second.truncated_torn_tail);
    assert_eq!(second.entries, vec![e1]);
}

#[test]
fn complete_bad_final_crc_refuses_startup_without_truncation() {
    let tmp = TempDir::new("rec_bad_final_crc");
    let mut storage =
        NodeStorage::init_fresh_os(tmp.path(), "node-1", WalConfig::default()).expect("init");
    let e1 = LogEntry {
        index: 1,
        term: 1,
        kind: EntryKind::Noop,
    };
    let e2 = LogEntry {
        index: 2,
        term: 1,
        kind: EntryKind::Command(vec![1, 2, 3, 4]),
    };
    storage
        .persist(&PersistBatch {
            token: PersistToken(1),
            hard_state: Some(HardState {
                current_term: 1,
                voted_for: None,
            }),
            truncate_from: None,
            append: vec![e1, e2],
        })
        .expect("persist");
    drop(storage);

    let node_dir = tmp.path().join("node-1");
    let wal_path = node_dir.join(WAL_FILE_NAME);
    let mut bytes = fs::read(&wal_path).expect("read wal");
    let orig_len = bytes.len() as u64;
    // Flip a bit in the final record's CRC trailer.
    let last = bytes.len() - 1;
    bytes[last] ^= 0x01;
    fs::write(&wal_path, &bytes).expect("write corrupt final crc");

    assert!(matches!(
        recover_node_os(&node_dir, WalConfig::default()),
        Err(StorageError::WalChecksumMismatch { .. })
    ));
    // File must remain untouched (no automatic truncation of complete invalid record).
    assert_eq!(fs::metadata(&wal_path).expect("meta").len(), orig_len);
}

#[test]
fn mid_log_corruption_refuses_startup_without_scanning_ahead() {
    let tmp = TempDir::new("rec_mid_corrupt");
    let mut storage =
        NodeStorage::init_fresh_os(tmp.path(), "node-1", WalConfig::default()).expect("init");
    let e1 = LogEntry {
        index: 1,
        term: 1,
        kind: EntryKind::Noop,
    };
    let e2 = LogEntry {
        index: 2,
        term: 1,
        kind: EntryKind::Command(vec![0xAA, 0xBB]),
    };
    let e3 = LogEntry {
        index: 3,
        term: 1,
        kind: EntryKind::Noop,
    };
    storage
        .persist(&PersistBatch {
            token: PersistToken(1),
            hard_state: Some(HardState {
                current_term: 1,
                voted_for: Some(1),
            }),
            truncate_from: None,
            append: vec![e1.clone(), e2, e3],
        })
        .expect("persist");
    drop(storage);

    let node_dir = tmp.path().join("node-1");
    let wal_path = node_dir.join(WAL_FILE_NAME);
    let mut bytes = fs::read(&wal_path).expect("read wal");
    // Corrupt payload byte of record 2 (located right after record 1).
    let r1_len = encode_wal_record(&e1, 1024).expect("enc").len();
    bytes[r1_len + 28] ^= 0x80;
    fs::write(&wal_path, &bytes).expect("write mid corrupt");

    assert!(matches!(
        recover_node_os(&node_dir, WalConfig::default()),
        Err(StorageError::WalChecksumMismatch { offset, .. }) if offset == r1_len as u64
    ));
}

#[test]
fn invalid_length_index_and_term_refuse_startup() {
    let tmp = TempDir::new("rec_invalid_fields");
    let mut storage =
        NodeStorage::init_fresh_os(tmp.path(), "node-1", WalConfig::default()).expect("init");
    storage
        .persist(&PersistBatch {
            token: PersistToken(1),
            hard_state: Some(HardState {
                current_term: 3,
                voted_for: Some(1),
            }),
            truncate_from: None,
            append: vec![],
        })
        .expect("persist hs");
    drop(storage);

    let node_dir = tmp.path().join("node-1");
    let wal_path = node_dir.join(WAL_FILE_NAME);

    // 1. Payload length exceeds configured bound.
    let big = encode_wal_record(
        &LogEntry {
            index: 1,
            term: 1,
            kind: EntryKind::Command(vec![0x11; 32]),
        },
        64,
    )
    .expect("encode");
    fs::write(&wal_path, &big).expect("write");
    assert!(matches!(
        recover_node_os(
            &node_dir,
            WalConfig {
                max_payload_len: 16
            }
        ),
        Err(StorageError::PayloadTooLarge { len: 32, max: 16 })
    ));

    // 2. Index gap (starts at 2 instead of 1).
    let gap = encode_wal_record(
        &LogEntry {
            index: 2,
            term: 1,
            kind: EntryKind::Noop,
        },
        64,
    )
    .expect("encode");
    fs::write(&wal_path, &gap).expect("write");
    assert!(matches!(
        recover_node_os(&node_dir, WalConfig::default()),
        Err(StorageError::InvalidEntryPosition {
            expected_index: 1,
            actual_index: 2
        })
    ));

    // 3. Decreasing term (term 2 then term 1).
    let mut dec = encode_wal_record(
        &LogEntry {
            index: 1,
            term: 2,
            kind: EntryKind::Noop,
        },
        64,
    )
    .expect("encode 1");
    dec.extend_from_slice(
        &encode_wal_record(
            &LogEntry {
                index: 2,
                term: 1,
                kind: EntryKind::Noop,
            },
            64,
        )
        .expect("encode 2"),
    );
    fs::write(&wal_path, &dec).expect("write");
    assert!(matches!(
        recover_node_os(&node_dir, WalConfig::default()),
        Err(StorageError::NonMonotonicEntryTerm {
            index: 2,
            prev_term: 2,
            actual_term: 1
        })
    ));

    // 4. Entry term exceeds HardState::current_term (term 5 > 3).
    let future_term = encode_wal_record(
        &LogEntry {
            index: 1,
            term: 5,
            kind: EntryKind::Noop,
        },
        64,
    )
    .expect("encode");
    fs::write(&wal_path, &future_term).expect("write");
    assert!(matches!(
        recover_node_os(&node_dir, WalConfig::default()),
        Err(StorageError::TermExceedsHardState {
            index: 1,
            entry_term: 5,
            hard_state_term: 3
        })
    ));
}

#[test]
fn recovery_restores_term_vote_log_without_inventing_commitment() {
    let tmp = TempDir::new("rec_zero_commit");
    let mut storage =
        NodeStorage::init_fresh_os(tmp.path(), "node-1", WalConfig::default()).expect("init");
    let hs = HardState {
        current_term: 4,
        voted_for: Some(2),
    };
    let entries = vec![
        LogEntry {
            index: 1,
            term: 1,
            kind: EntryKind::Noop,
        },
        LogEntry {
            index: 2,
            term: 2,
            kind: EntryKind::Command(vec![1, 2, 3]),
        },
        LogEntry {
            index: 3,
            term: 4,
            kind: EntryKind::Command(vec![4, 5, 6]),
        },
    ];
    storage
        .persist(&PersistBatch {
            token: PersistToken(1),
            hard_state: Some(hs),
            truncate_from: None,
            append: entries.clone(),
        })
        .expect("persist");
    drop(storage);

    let outcome =
        recover_node_os(&tmp.path().join("node-1"), WalConfig::default()).expect("recover");
    assert_eq!(outcome.hard_state, hs);
    assert_eq!(outcome.entries, entries);
    assert!(!outcome.truncated_torn_tail);

    let (_storage, core) = outcome
        .into_replication_core(
            RaftConfig {
                node_id: 1,
                rng_seed: 99,
            },
            [1, 2, 3],
            5,
            10,
        )
        .expect("into_replication_core");

    let status = core.status();
    assert_eq!(status.role, State::Follower);
    assert_eq!(status.term, 4);
    assert_eq!(status.commit_index, 0);
    assert_eq!(core.log().last_index(), 3);

    let coord = core.into_coordinator();
    assert_eq!(coord.delivered(), 0);
    assert_eq!(coord.last_applied(), 0);
}
