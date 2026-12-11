//! Integration tests for wal-format: bounded CRC32C WAL records, atomic HardState,
//! staged-directory fresh initialization, PersistToken ordering, and memory adapter.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use rromes::raft::{
    CoreStatus, Effect, EffectCoordinator, EntryKind, HardState, Input, LogEntry, PersistBatch,
    PersistToken, ProtocolError, RaftCore, Ready, State,
    rpc::{Message, Rpc},
};
use rromes::storage::hard_state::{
    HARD_STATE_FILE_NAME, HARD_STATE_LEN, HARD_STATE_TMP_NAME, decode_hard_state, encode_hard_state,
};
use rromes::storage::memory::{MemoryPersistStep, MemoryStorage};
use rromes::storage::sync::{DurabilityLabel, OsStorageIo, StorageIo};
use rromes::storage::wal::{
    WAL_FILE_NAME, WAL_HEADER_LEN, WAL_MAGIC, WalConfig, decode_wal_record, encode_wal_record,
};
use rromes::storage::{NodeStorage, PersistencePort, StorageError, drive_persist_batch};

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

#[derive(Debug, Clone, PartialEq, Eq)]
enum IoOp {
    CreateDir(String),
    OpenWriteNew(String),
    Write(String, usize),
    SetLen(String, u64),
    SyncFile(String),
    SyncDir(String),
    Rename(String, String),
}

#[derive(Debug, Clone)]
struct MockFileHandle {
    path: PathBuf,
}

#[derive(Debug, Default)]
struct MockStorageIo {
    dirs: BTreeMap<PathBuf, ()>,
    files: BTreeMap<PathBuf, Vec<u8>>,
    ops: Vec<IoOp>,
    max_write_chunk: Option<usize>,
    eintr_every_n_writes: Option<usize>,
    eintr_every_n_syncs: Option<usize>,
    write_calls: usize,
    sync_calls: usize,
    fail_next_sync: Option<io::ErrorKind>,
    return_zero_write: bool,
}

impl MockStorageIo {
    fn new_with_parent(parent: &Path) -> Self {
        let mut io = Self::default();
        io.dirs.insert(parent.to_path_buf(), ());
        io
    }

    fn file_name_str(path: &Path) -> String {
        path.file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string())
    }
}

impl StorageIo for MockStorageIo {
    type FileHandle = MockFileHandle;

    fn durability(&self) -> DurabilityLabel {
        DurabilityLabel::NonDurable {
            reason: "mock-in-memory-io-for-order-and-fault-tests",
        }
    }

    fn exists(&self, path: &Path) -> bool {
        self.dirs.contains_key(path) || self.files.contains_key(path)
    }

    fn create_dir(&mut self, path: &Path) -> io::Result<()> {
        if self.exists(path) {
            return Err(io::Error::new(io::ErrorKind::AlreadyExists, "dir exists"));
        }
        self.dirs.insert(path.to_path_buf(), ());
        self.ops.push(IoOp::CreateDir(Self::file_name_str(path)));
        Ok(())
    }

    fn remove_dir_all(&mut self, path: &Path) -> io::Result<()> {
        self.dirs.retain(|k, _| !k.starts_with(path));
        self.files.retain(|k, _| !k.starts_with(path));
        Ok(())
    }

    fn open_read(&mut self, path: &Path) -> io::Result<Self::FileHandle> {
        if !self.files.contains_key(path) {
            return Err(io::Error::new(io::ErrorKind::NotFound, "missing file"));
        }
        Ok(MockFileHandle {
            path: path.to_path_buf(),
        })
    }

    fn open_write_new(&mut self, path: &Path) -> io::Result<Self::FileHandle> {
        self.files.insert(path.to_path_buf(), Vec::new());
        self.ops.push(IoOp::OpenWriteNew(Self::file_name_str(path)));
        Ok(MockFileHandle {
            path: path.to_path_buf(),
        })
    }

    fn open_read_write(&mut self, path: &Path) -> io::Result<Self::FileHandle> {
        if !self.files.contains_key(path) {
            return Err(io::Error::new(io::ErrorKind::NotFound, "missing file"));
        }
        Ok(MockFileHandle {
            path: path.to_path_buf(),
        })
    }

    fn file_len(&self, file: &Self::FileHandle) -> io::Result<u64> {
        self.files
            .get(&file.path)
            .map(|b| b.len() as u64)
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "missing file"))
    }

    fn read_at(&self, file: &Self::FileHandle, buf: &mut [u8], offset: u64) -> io::Result<usize> {
        let data = self
            .files
            .get(&file.path)
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "missing file"))?;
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
        self.write_calls += 1;
        if let Some(every) = self.eintr_every_n_writes
            && self.write_calls.is_multiple_of(every)
        {
            return Err(io::Error::new(io::ErrorKind::Interrupted, "injected EINTR"));
        }
        if self.return_zero_write {
            return Ok(0);
        }
        let data = self
            .files
            .get_mut(&file.path)
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "missing file"))?;
        let n = self
            .max_write_chunk
            .map_or(buf.len(), |cap| buf.len().min(cap));
        let off = offset as usize;
        if off + n > data.len() {
            data.resize(off + n, 0);
        }
        data[off..off + n].copy_from_slice(&buf[..n]);
        self.ops
            .push(IoOp::Write(Self::file_name_str(&file.path), n));
        Ok(n)
    }

    fn set_len(&mut self, file: &mut Self::FileHandle, len: u64) -> io::Result<()> {
        let data = self
            .files
            .get_mut(&file.path)
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "missing file"))?;
        data.resize(len as usize, 0);
        self.ops
            .push(IoOp::SetLen(Self::file_name_str(&file.path), len));
        Ok(())
    }

    fn sync_file(&mut self, file: &Self::FileHandle) -> io::Result<()> {
        self.sync_calls += 1;
        if let Some(every) = self.eintr_every_n_syncs
            && self.sync_calls.is_multiple_of(every)
        {
            return Err(io::Error::new(io::ErrorKind::Interrupted, "injected EINTR"));
        }
        if let Some(kind) = self.fail_next_sync.take() {
            return Err(io::Error::new(kind, "injected sync failure"));
        }
        self.ops
            .push(IoOp::SyncFile(Self::file_name_str(&file.path)));
        Ok(())
    }

    fn sync_dir(&mut self, path: &Path) -> io::Result<()> {
        if !self.dirs.contains_key(path) {
            return Err(io::Error::new(io::ErrorKind::NotFound, "missing dir"));
        }
        self.ops.push(IoOp::SyncDir(Self::file_name_str(path)));
        Ok(())
    }

    fn rename(&mut self, from: &Path, to: &Path) -> io::Result<()> {
        if let Some(data) = self.files.remove(from) {
            self.files.insert(to.to_path_buf(), data);
        } else if self.dirs.contains_key(from) {
            let moved_dirs: Vec<PathBuf> = self
                .dirs
                .keys()
                .filter(|k| k.starts_with(from))
                .cloned()
                .collect();
            for old in moved_dirs {
                self.dirs.remove(&old);
                let suffix = old.strip_prefix(from).expect("prefix");
                let new_path = if suffix.as_os_str().is_empty() {
                    to.to_path_buf()
                } else {
                    to.join(suffix)
                };
                self.dirs.insert(new_path, ());
            }
            let moved_files: Vec<(PathBuf, Vec<u8>)> = self
                .files
                .iter()
                .filter(|(k, _)| k.starts_with(from))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
            for (old, v) in moved_files {
                self.files.remove(&old);
                let suffix = old.strip_prefix(from).expect("prefix");
                self.files.insert(to.join(suffix), v);
            }
        } else {
            return Err(io::Error::new(io::ErrorKind::NotFound, "missing source"));
        }
        self.ops.push(IoOp::Rename(
            Self::file_name_str(from),
            Self::file_name_str(to),
        ));
        Ok(())
    }
}

struct GatingTestCore {
    status: CoreStatus,
    sent_after_persist: bool,
}

impl GatingTestCore {
    fn new() -> Self {
        Self {
            status: CoreStatus {
                role: State::Candidate,
                term: 1,
                commit_index: 0,
                commit_term: None,
            },
            sent_after_persist: false,
        }
    }
}

impl RaftCore for GatingTestCore {
    fn step(&mut self, input: Input) -> Ready {
        match input {
            Input::Tick => Ready {
                persist: Some(PersistBatch {
                    token: PersistToken(1),
                    hard_state: Some(HardState {
                        current_term: 1,
                        voted_for: Some(1),
                    }),
                    truncate_from: None,
                    append: vec![LogEntry {
                        index: 1,
                        term: 1,
                        kind: EntryKind::Noop,
                    }],
                }),
                send: vec![(
                    2,
                    Message {
                        term: 1,
                        from: 1,
                        request_id: 1,
                        rpc: Rpc::RequestVote {
                            last_log_index: 1,
                            last_log_term: 1,
                        },
                    },
                )],
                ..Ready::default()
            },
            Input::PersistCompleted(PersistToken(1)) => {
                self.sent_after_persist = true;
                Ready::default()
            }
            _ => Ready::default(),
        }
    }

    fn status(&self) -> CoreStatus {
        self.status
    }
}

#[test]
fn canonical_record_and_hard_state_roundtrip() {
    let hs_none = HardState {
        current_term: 0,
        voted_for: None,
    };
    let hs_voted = HardState {
        current_term: 42,
        voted_for: Some(3),
    };
    let enc_none = encode_hard_state(hs_none).expect("encode hs_none");
    let enc_voted = encode_hard_state(hs_voted).expect("encode hs_voted");
    assert_eq!(enc_none.len(), HARD_STATE_LEN);
    assert_eq!(decode_hard_state(&enc_none).expect("decode"), hs_none);
    assert_eq!(decode_hard_state(&enc_voted).expect("decode"), hs_voted);

    let noop = LogEntry {
        index: 1,
        term: 2,
        kind: EntryKind::Noop,
    };
    let cmd = LogEntry {
        index: 2,
        term: 2,
        kind: EntryKind::Command(vec![0xDE, 0xAD, 0xBE, 0xEF, 0x01]),
    };

    let raw_noop = encode_wal_record(&noop, 1024).expect("encode noop");
    assert_eq!(&raw_noop[0..4], &WAL_MAGIC.to_be_bytes());
    let (dec_noop, len_noop) = decode_wal_record(&raw_noop, 0, 1024).expect("decode noop");
    assert_eq!(dec_noop, noop);
    assert_eq!(len_noop, raw_noop.len());

    let raw_cmd = encode_wal_record(&cmd, 1024).expect("encode cmd");
    let (dec_cmd, len_cmd) = decode_wal_record(&raw_cmd, 0, 1024).expect("decode cmd");
    assert_eq!(dec_cmd, cmd);
    assert_eq!(len_cmd, raw_cmd.len());

    // Full OS filesystem roundtrip.
    let tmp = TempDir::new("wal_roundtrip");
    let mut storage =
        NodeStorage::init_fresh_os(tmp.path(), "node-1", WalConfig::default()).expect("init_fresh");
    storage
        .persist(&PersistBatch {
            token: PersistToken(1),
            hard_state: Some(hs_voted),
            truncate_from: None,
            append: vec![noop.clone(), cmd.clone()],
        })
        .expect("persist");
    drop(storage);

    let reopened =
        NodeStorage::open_os(&tmp.path().join("node-1"), WalConfig::default()).expect("reopen");
    assert_eq!(reopened.hard_state(), hs_voted);
    assert_eq!(reopened.entries(), &[noop, cmd]);
}

#[test]
fn length_bounds_and_corruption_rejected() {
    let over_bound = LogEntry {
        index: 1,
        term: 1,
        kind: EntryKind::Command(vec![0xAA; 17]),
    };
    assert!(matches!(
        encode_wal_record(&over_bound, 16),
        Err(StorageError::PayloadTooLarge { len: 17, max: 16 })
    ));

    let valid = encode_wal_record(&over_bound, 32).expect("encode within bound");
    assert!(matches!(
        decode_wal_record(&valid, 0, 16),
        Err(StorageError::PayloadTooLarge { len: 17, max: 16 })
    ));

    // Truncated header and truncated payload.
    assert!(matches!(
        decode_wal_record(&valid[..WAL_HEADER_LEN - 1], 0, 32),
        Err(StorageError::TruncatedWalRecord { .. })
    ));
    assert!(matches!(
        decode_wal_record(&valid[..valid.len() - 1], 0, 32),
        Err(StorageError::TruncatedWalRecord { .. })
    ));

    // Bad magic.
    let mut bad_magic = valid.clone();
    bad_magic[0] ^= 0xFF;
    assert!(matches!(
        decode_wal_record(&bad_magic, 0, 32),
        Err(StorageError::InvalidWalMagic { .. })
    ));

    // Unsupported schema version.
    let mut bad_schema = valid.clone();
    bad_schema[4..6].copy_from_slice(&99u16.to_be_bytes());
    assert!(matches!(
        decode_wal_record(&bad_schema, 0, 32),
        Err(StorageError::UnsupportedWalSchema(99))
    ));

    // Corrupt payload triggers CRC32C mismatch.
    let mut bad_crc = valid.clone();
    bad_crc[WAL_HEADER_LEN] ^= 0x01;
    assert!(matches!(
        decode_wal_record(&bad_crc, 0, 32),
        Err(StorageError::WalChecksumMismatch { offset: 0, .. })
    ));

    // Noop with non-zero payload length is rejected even with valid CRC.
    let mut bad_noop = encode_wal_record(
        &LogEntry {
            index: 1,
            term: 1,
            kind: EntryKind::Command(vec![1, 2, 3]),
        },
        32,
    )
    .expect("encode");
    bad_noop[7] = 0; // ENTRY_KIND_NOOP
    let crc_end = bad_noop.len() - 4;
    let new_crc = crc32c::crc32c(&bad_noop[4..crc_end]);
    bad_noop[crc_end..].copy_from_slice(&new_crc.to_be_bytes());
    assert!(matches!(
        decode_wal_record(&bad_noop, 0, 32),
        Err(StorageError::InvalidNoopPayload(3))
    ));
}

#[test]
fn zero_length_initialized_wal_is_valid_and_missing_files_refuse_open() {
    let tmp = TempDir::new("wal_init");
    let node_dir = tmp.path().join("node-1");

    // Opening missing directory must refuse (no implicit creation).
    assert!(matches!(
        NodeStorage::open_os(&node_dir, WalConfig::default()),
        Err(StorageError::NotInitialized(_))
    ));

    // Leftover staging directory from interrupted fresh init can be retried.
    let staging_dir = tmp.path().join(".node-1.init.tmp");
    fs::create_dir_all(&staging_dir).expect("create leftover staging");
    fs::write(staging_dir.join("stale"), b"leftover").expect("write stale");

    let storage =
        NodeStorage::init_fresh_os(tmp.path(), "node-1", WalConfig::default()).expect("init");
    assert_eq!(
        storage.hard_state(),
        HardState {
            current_term: 0,
            voted_for: None
        }
    );
    assert!(storage.entries().is_empty());
    assert!(!staging_dir.exists());
    assert_eq!(
        fs::metadata(node_dir.join(WAL_FILE_NAME))
            .expect("wal metadata")
            .len(),
        0
    );
    drop(storage);

    // Re-running init_fresh_os on existing directory must refuse.
    assert!(matches!(
        NodeStorage::init_fresh_os(tmp.path(), "node-1", WalConfig::default()),
        Err(StorageError::AlreadyInitialized(_))
    ));

    // Missing WAL file refuses open.
    fs::remove_file(node_dir.join(WAL_FILE_NAME)).expect("remove wal");
    assert!(matches!(
        NodeStorage::open_os(&node_dir, WalConfig::default()),
        Err(StorageError::NotInitialized(_))
    ));
}

#[test]
fn invalid_hardstate_rejected_not_fresh_init() {
    let tmp = TempDir::new("wal_bad_hs");
    let _storage =
        NodeStorage::init_fresh_os(tmp.path(), "node-1", WalConfig::default()).expect("init");
    let node_dir = tmp.path().join("node-1");
    let hs_path = node_dir.join(HARD_STATE_FILE_NAME);

    // Zero-byte hardstate is invalid, NOT fresh initialization.
    fs::write(&hs_path, b"").expect("write empty hardstate");
    assert!(matches!(
        NodeStorage::open_os(&node_dir, WalConfig::default()),
        Err(StorageError::InvalidHardState { .. })
    ));

    // Bad CRC hardstate is rejected.
    let mut valid_hs = encode_hard_state(HardState {
        current_term: 3,
        voted_for: Some(2),
    })
    .expect("encode");
    valid_hs[21] ^= 0xFF;
    fs::write(&hs_path, valid_hs).expect("write corrupt hardstate");
    assert!(matches!(
        NodeStorage::open_os(&node_dir, WalConfig::default()),
        Err(StorageError::HardStateChecksumMismatch { .. })
    ));

    // voted_for == Some(0) is rejected on encode.
    assert!(matches!(
        encode_hard_state(HardState {
            current_term: 1,
            voted_for: Some(0),
        }),
        Err(StorageError::InvalidHardState { .. })
    ));
}

#[test]
fn short_writes_and_eintr_interruption_handled_and_errors_fail_stop() {
    let parent = PathBuf::from("/mock/runtime");
    let mut io = MockStorageIo::new_with_parent(&parent);
    io.max_write_chunk = Some(3);
    io.eintr_every_n_writes = Some(2);
    io.eintr_every_n_syncs = Some(2);

    let mut storage =
        NodeStorage::init_fresh(io, &parent, "node-1", WalConfig::default()).expect("init");

    let entry = LogEntry {
        index: 1,
        term: 1,
        kind: EntryKind::Command(vec![1, 2, 3, 4, 5, 6, 7, 8, 9]),
    };
    storage
        .persist(&PersistBatch {
            token: PersistToken(1),
            hard_state: Some(HardState {
                current_term: 1,
                voted_for: Some(1),
            }),
            truncate_from: None,
            append: vec![entry.clone()],
        })
        .expect("short writes + EINTR must succeed");
    assert_eq!(storage.entries(), &[entry]);

    // Injected WriteZero error fails cleanly.
    storage.io_mut().return_zero_write = true;
    let err = storage
        .persist(&PersistBatch {
            token: PersistToken(2),
            hard_state: None,
            truncate_from: None,
            append: vec![LogEntry {
                index: 2,
                term: 1,
                kind: EntryKind::Noop,
            }],
        })
        .expect_err("WriteZero must fail");
    assert!(matches!(err, StorageError::Io(_)));
}

#[test]
fn flush_call_order_hardstate_truncate_append_observed() {
    let parent = PathBuf::from("/mock/runtime");
    let io = MockStorageIo::new_with_parent(&parent);
    let mut storage =
        NodeStorage::init_fresh(io, &parent, "node-1", WalConfig::default()).expect("init");

    // Seed two entries first.
    storage
        .persist(&PersistBatch {
            token: PersistToken(1),
            hard_state: Some(HardState {
                current_term: 1,
                voted_for: Some(1),
            }),
            truncate_from: None,
            append: vec![
                LogEntry {
                    index: 1,
                    term: 1,
                    kind: EntryKind::Noop,
                },
                LogEntry {
                    index: 2,
                    term: 1,
                    kind: EntryKind::Command(vec![0x11, 0x22]),
                },
            ],
        })
        .expect("seed entries");

    storage.io_mut().ops.clear();

    // Now persist hard_state + truncate_from(2) + append([entry 2']) in one batch.
    storage
        .persist(&PersistBatch {
            token: PersistToken(2),
            hard_state: Some(HardState {
                current_term: 2,
                voted_for: Some(2),
            }),
            truncate_from: Some(2),
            append: vec![LogEntry {
                index: 2,
                term: 2,
                kind: EntryKind::Command(vec![0x33]),
            }],
        })
        .expect("combined batch");

    let ops = &storage.io().ops;
    let pos_hs_write = ops
        .iter()
        .position(|op| matches!(op, IoOp::Write(f, _) if f == HARD_STATE_TMP_NAME))
        .expect("hs tmp write");
    let pos_hs_sync = ops
        .iter()
        .position(|op| matches!(op, IoOp::SyncFile(f) if f == HARD_STATE_TMP_NAME))
        .expect("hs tmp sync");
    let pos_hs_rename = ops
        .iter()
        .position(|op| matches!(op, IoOp::Rename(a, b) if a == HARD_STATE_TMP_NAME && b == HARD_STATE_FILE_NAME))
        .expect("hs rename");
    let pos_dir_sync = ops
        .iter()
        .position(|op| matches!(op, IoOp::SyncDir(d) if d == "node-1"))
        .expect("dir sync");
    let pos_trunc = ops
        .iter()
        .position(|op| matches!(op, IoOp::SetLen(f, _) if f == WAL_FILE_NAME))
        .expect("wal truncate");
    let pos_trunc_sync = ops
        .iter()
        .enumerate()
        .find_map(|(i, op)| {
            (i > pos_trunc && matches!(op, IoOp::SyncFile(f) if f == WAL_FILE_NAME)).then_some(i)
        })
        .expect("wal truncate sync");
    let pos_append_write = ops
        .iter()
        .position(|op| matches!(op, IoOp::Write(f, _) if f == WAL_FILE_NAME))
        .expect("wal append write");
    let pos_append_sync = ops
        .iter()
        .enumerate()
        .find_map(|(i, op)| {
            (i > pos_append_write && matches!(op, IoOp::SyncFile(f) if f == WAL_FILE_NAME))
                .then_some(i)
        })
        .expect("wal append sync");

    assert!(pos_hs_write < pos_hs_sync);
    assert!(pos_hs_sync < pos_hs_rename);
    assert!(pos_hs_rename < pos_dir_sync);
    assert!(pos_dir_sync < pos_trunc);
    assert!(pos_trunc < pos_trunc_sync);
    assert!(pos_trunc_sync < pos_append_write);
    assert!(pos_append_write < pos_append_sync);
}

#[test]
fn persist_token_completion_gating_withholds_dependent_sends() {
    // 1. Success path: Send is withheld until PersistCompleted is delivered.
    let parent = PathBuf::from("/mock/runtime");
    let io = MockStorageIo::new_with_parent(&parent);
    let mut storage =
        NodeStorage::init_fresh(io, &parent, "node-1", WalConfig::default()).expect("init");
    let mut coord = EffectCoordinator::new(GatingTestCore::new());
    coord.submit(Input::Tick).expect("tick");

    let batch = match coord.next_effect().expect("next") {
        Some(Effect::Persist(b)) => b,
        other => panic!("expected Persist, got {other:?}"),
    };
    // Dependent Send must be withheld while persistence is pending.
    assert_eq!(coord.pending_token(), Some(batch.token));
    assert_eq!(coord.next_effect().expect("gated"), None);

    drive_persist_batch(&mut coord, &mut storage, &batch)
        .expect("protocol ok")
        .expect("storage ok");
    assert_eq!(coord.pending_token(), None);
    assert!(matches!(
        coord.next_effect().expect("next"),
        Some(Effect::Send(2, _))
    ));

    // 2. Failure path: sync error halts coordinator and never releases Send.
    let mut io_fail = MockStorageIo::new_with_parent(&parent);
    io_fail.fail_next_sync = None;
    let mut storage_fail =
        NodeStorage::init_fresh(io_fail, &parent, "node-2", WalConfig::default()).expect("init");
    storage_fail.io_mut().fail_next_sync = Some(io::ErrorKind::Other);

    let mut coord_fail = EffectCoordinator::new(GatingTestCore::new());
    coord_fail.submit(Input::Tick).expect("tick");
    let batch_fail = match coord_fail.next_effect().expect("next") {
        Some(Effect::Persist(b)) => b,
        other => panic!("expected Persist, got {other:?}"),
    };
    let storage_res =
        drive_persist_batch(&mut coord_fail, &mut storage_fail, &batch_fail).expect("protocol ok");
    assert!(storage_res.is_err());
    assert_eq!(coord_fail.next_effect(), Err(ProtocolError::Halted));
}

#[test]
fn memory_adapter_non_durable_label_and_logical_completion() {
    let mut mem = MemoryStorage::new();
    assert!(!mem.durability().is_durable());
    assert_eq!(mem.durability().label(), "non-durable");

    // On non-Linux (macOS), OsStorageIo is also explicitly labeled non-durable.
    let os_durability = OsStorageIo::new().durability();
    #[cfg(target_os = "linux")]
    assert!(os_durability.is_durable());
    #[cfg(not(target_os = "linux"))]
    assert!(!os_durability.is_durable());

    let mut coord = EffectCoordinator::new(GatingTestCore::new());
    coord.submit(Input::Tick).expect("tick");
    let batch = match coord.next_effect().expect("next") {
        Some(Effect::Persist(b)) => b,
        other => panic!("expected Persist, got {other:?}"),
    };

    drive_persist_batch(&mut coord, &mut mem, &batch)
        .expect("protocol ok")
        .expect("mem ok");
    assert_eq!(
        mem.trace(),
        &[
            MemoryPersistStep::HardState,
            MemoryPersistStep::Append(1),
            MemoryPersistStep::LogicalComplete(PersistToken(1)),
        ]
    );
    assert!(matches!(
        coord.next_effect().expect("send released"),
        Some(Effect::Send(2, _))
    ));

    // Injected fault in MemoryStorage halts coordinator without releasing dependent sends.
    let mut mem_fail = MemoryStorage::new();
    mem_fail.inject_next_error("simulated memory fault");
    let mut coord_fail = EffectCoordinator::new(GatingTestCore::new());
    coord_fail.submit(Input::Tick).expect("tick");
    let batch_fail = match coord_fail.next_effect().expect("next") {
        Some(Effect::Persist(b)) => b,
        other => panic!("expected Persist, got {other:?}"),
    };
    let err = drive_persist_batch(&mut coord_fail, &mut mem_fail, &batch_fail)
        .expect("protocol ok")
        .expect_err("injected fault");
    assert!(matches!(err, StorageError::InjectedFault(_)));
    assert_eq!(coord_fail.next_effect(), Err(ProtocolError::Halted));
}
