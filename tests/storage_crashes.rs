//! Subprocess crash-boundary and failpoint integration tests for storage-failpoints
//! (`raft-design.md` §9, `experiments.md` F03/F13/F16).

use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use rromes::raft::{
    CoreStatus, Effect, EffectCoordinator, EntryKind, HardState, Input, LogEntry, PersistBatch,
    PersistToken, ProtocolError, RaftConfig, RaftCore, Ready, State,
    rpc::{Message, Rpc},
};
use rromes::storage::failpoints::{FailpointAction, FailpointIo, FailpointRule, FailpointTarget};
use rromes::storage::recovery::recover_node_os;
use rromes::storage::sync::OsStorageIo;
use rromes::storage::wal::{WAL_FILE_NAME, WalConfig, encode_wal_record};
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

struct CrashTestCore {
    batch: Option<PersistBatch>,
    term: u64,
}

impl CrashTestCore {
    fn new(term: u64, batch: PersistBatch) -> Self {
        Self {
            batch: Some(batch),
            term,
        }
    }
}

impl RaftCore for CrashTestCore {
    fn step(&mut self, input: Input) -> Ready {
        match input {
            Input::Tick => Ready {
                persist: self.batch.take(),
                send: vec![(
                    2,
                    Message {
                        term: self.term,
                        from: 1,
                        request_id: 1,
                        rpc: Rpc::RequestVote {
                            last_log_index: 1,
                            last_log_term: self.term,
                        },
                    },
                )],
                ..Ready::default()
            },
            _ => Ready::default(),
        }
    }

    fn status(&self) -> CoreStatus {
        CoreStatus {
            role: State::Candidate,
            term: self.term,
            commit_index: 0,
            commit_term: None,
        }
    }
}

fn spawn_crash_child(test_name: &str, work_dir: &Path) -> std::process::Output {
    let exe = env::current_exe().expect("current_exe");
    Command::new(exe)
        .arg("--exact")
        .arg(test_name)
        .arg("--nocapture")
        .env("RROMES_CRASH_CHILD", "1")
        .env("RROMES_CRASH_DIR", work_dir)
        .output()
        .expect("spawn crash child")
}

fn record_history(scenario: &str, body: &str) {
    if let Ok(dir) = env::var("RROMES_CRASH_HISTORY_DIR") {
        let out_dir = PathBuf::from(dir);
        fs::create_dir_all(&out_dir).expect("create history dir");
        let report = FailpointIo::new(OsStorageIo::new()).durability_report();
        let content = format!(
            "scenario={scenario}\nos={}\ndurability_label={}\ng3_certifiable={}\n{body}\n",
            report.os,
            report.durability.label(),
            report.g3_certifiable,
        );
        fs::write(out_dir.join(format!("{scenario}.log")), content).expect("write history");
    }
}

fn drive_batch_in_child(
    storage: &mut NodeStorage<FailpointIo<OsStorageIo>>,
    term: u64,
    batch: PersistBatch,
) {
    let mut coord = EffectCoordinator::new(CrashTestCore::new(term, batch));
    coord.submit(Input::Tick).expect("tick");
    let persist_batch = match coord.next_effect().expect("next") {
        Some(Effect::Persist(b)) => b,
        other => panic!("expected Persist, got {other:?}"),
    };
    assert_eq!(coord.next_effect().expect("gated"), None);

    match drive_persist_batch(&mut coord, storage, &persist_batch) {
        Ok(Ok(())) => {
            println!("PERSIST_COMPLETED");
            if let Ok(Some(Effect::Send(..))) = coord.next_effect() {
                println!("SEND_RELEASED");
            }
        }
        Ok(Err(err)) => {
            println!("PERSIST_FAILED:{err}");
            assert_eq!(coord.next_effect(), Err(ProtocolError::Halted));
        }
        Err(proto_err) => {
            println!("PROTOCOL_ERROR:{proto_err}");
        }
    }
}

#[test]
fn f03_append_before_sync_crash_and_recovery() {
    if env::var("RROMES_CRASH_CHILD").is_ok() {
        let dir = PathBuf::from(env::var("RROMES_CRASH_DIR").expect("crash dir"));
        let mut storage = NodeStorage::open(
            FailpointIo::new(OsStorageIo::new()),
            &dir.join("node-1"),
            WalConfig::default(),
        )
        .expect("open");
        storage.io_mut().arm(FailpointRule {
            target: FailpointTarget::SyncAppend,
            action: FailpointAction::ProcessExit(42),
        });
        drive_batch_in_child(
            &mut storage,
            1,
            PersistBatch {
                token: PersistToken(2),
                hard_state: None,
                truncate_from: None,
                append: vec![LogEntry {
                    index: 2,
                    term: 1,
                    kind: EntryKind::Command(vec![0xAA, 0xBB, 0xCC]),
                }],
            },
        );
        return;
    }

    let tmp = TempDir::new("f03_append_before_sync");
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
        .expect("seed e1");
    drop(storage);

    let out = spawn_crash_child("f03_append_before_sync_crash_and_recovery", tmp.path());
    assert_eq!(out.status.code(), Some(42));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(!stdout.contains("PERSIST_COMPLETED"));
    assert!(!stdout.contains("SEND_RELEASED"));

    // Restart must retain at least the synchronized prefix e1, and commit_index = 0.
    let outcome =
        recover_node_os(&tmp.path().join("node-1"), WalConfig::default()).expect("recover");
    assert!(outcome.entries.starts_with(&[e1]));
    let recovered_len = outcome.entries.len();
    let (_s, core) = outcome
        .into_replication_core(
            RaftConfig {
                node_id: 1,
                rng_seed: 1,
            },
            [1, 2, 3],
            5,
            10,
        )
        .expect("core");
    assert_eq!(core.status().commit_index, 0);

    record_history(
        "F03_append_before_sync",
        &format!(
            "child_exit=42\ndependent_sends_released=false\nrecovered_entries={recovered_len}\ncommit_index=0"
        ),
    );
}

#[test]
fn f03_f13_append_partial_write_torn_tail_and_recovery() {
    if env::var("RROMES_CRASH_CHILD").is_ok() {
        let dir = PathBuf::from(env::var("RROMES_CRASH_DIR").expect("crash dir"));
        let mut storage = NodeStorage::open(
            FailpointIo::new(OsStorageIo::new()),
            &dir.join("node-1"),
            WalConfig::default(),
        )
        .expect("open");
        storage.io_mut().arm(FailpointRule {
            target: FailpointTarget::AppendWrite,
            action: FailpointAction::PartialWriteAndExit {
                max_bytes: 15,
                exit_code: 43,
            },
        });
        drive_batch_in_child(
            &mut storage,
            1,
            PersistBatch {
                token: PersistToken(2),
                hard_state: None,
                truncate_from: None,
                append: vec![LogEntry {
                    index: 2,
                    term: 1,
                    kind: EntryKind::Command(vec![0x11; 8]),
                }],
            },
        );
        return;
    }

    let tmp = TempDir::new("f03_torn_tail");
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
        .expect("seed");
    drop(storage);

    let out = spawn_crash_child(
        "f03_f13_append_partial_write_torn_tail_and_recovery",
        tmp.path(),
    );
    assert_eq!(out.status.code(), Some(43));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(!stdout.contains("PERSIST_COMPLETED"));
    assert!(!stdout.contains("SEND_RELEASED"));

    let outcome =
        recover_node_os(&tmp.path().join("node-1"), WalConfig::default()).expect("recover");
    assert!(outcome.truncated_torn_tail);
    assert_eq!(outcome.truncated_bytes, 15);
    assert_eq!(outcome.entries, vec![e1]);

    record_history(
        "F03_F13_torn_tail",
        "child_exit=43\ndependent_sends_released=false\ntruncated_torn_tail=true\ntruncated_bytes=15\nrecovered_entries=1",
    );
}

#[test]
fn sync_failpoint_error_halts_coordinator_without_dependent_sends() {
    let tmp = TempDir::new("sync_error");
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
        .expect("seed");
    drop(storage);

    let mut fp_storage = NodeStorage::open(
        FailpointIo::new(OsStorageIo::new()),
        &tmp.path().join("node-1"),
        WalConfig::default(),
    )
    .expect("open");
    fp_storage.io_mut().arm(FailpointRule {
        target: FailpointTarget::SyncAppend,
        action: FailpointAction::ReturnError(io::ErrorKind::Other),
    });

    let mut coord = EffectCoordinator::new(CrashTestCore::new(
        1,
        PersistBatch {
            token: PersistToken(2),
            hard_state: None,
            truncate_from: None,
            append: vec![LogEntry {
                index: 2,
                term: 1,
                kind: EntryKind::Command(vec![0x99]),
            }],
        },
    ));
    coord.submit(Input::Tick).expect("tick");
    let batch = match coord.next_effect().expect("next") {
        Some(Effect::Persist(b)) => b,
        other => panic!("expected Persist, got {other:?}"),
    };
    let err = drive_persist_batch(&mut coord, &mut fp_storage, &batch)
        .expect("protocol ok")
        .expect_err("sync error");
    assert!(matches!(err, StorageError::Io(_)));
    assert_eq!(coord.next_effect(), Err(ProtocolError::Halted));

    record_history(
        "sync_failpoint_error",
        "sync_error=InjectedEIO\ncoordinator_halted=true\ndependent_sends_released=false",
    );
}

#[test]
fn truncate_failpoint_crash_before_sync_and_recovery() {
    if env::var("RROMES_CRASH_CHILD").is_ok() {
        let dir = PathBuf::from(env::var("RROMES_CRASH_DIR").expect("crash dir"));
        let mut storage = NodeStorage::open(
            FailpointIo::new(OsStorageIo::new()),
            &dir.join("node-1"),
            WalConfig::default(),
        )
        .expect("open");
        storage.io_mut().arm(FailpointRule {
            target: FailpointTarget::SyncTruncate,
            action: FailpointAction::ProcessExit(44),
        });
        drive_batch_in_child(
            &mut storage,
            2,
            PersistBatch {
                token: PersistToken(2),
                hard_state: None,
                truncate_from: Some(2),
                append: vec![LogEntry {
                    index: 2,
                    term: 2,
                    kind: EntryKind::Noop,
                }],
            },
        );
        return;
    }

    let tmp = TempDir::new("truncate_crash");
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
        kind: EntryKind::Command(vec![1, 2, 3]),
    };
    storage
        .persist(&PersistBatch {
            token: PersistToken(1),
            hard_state: Some(HardState {
                current_term: 2,
                voted_for: Some(1),
            }),
            truncate_from: None,
            append: vec![e1.clone(), e2],
        })
        .expect("seed");
    drop(storage);

    let out = spawn_crash_child(
        "truncate_failpoint_crash_before_sync_and_recovery",
        tmp.path(),
    );
    assert_eq!(out.status.code(), Some(44));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(!stdout.contains("PERSIST_COMPLETED"));
    assert!(!stdout.contains("SEND_RELEASED"));

    // Entry 1 remains intact on restart; replacement entry 2 (term 2) was never written.
    let outcome =
        recover_node_os(&tmp.path().join("node-1"), WalConfig::default()).expect("recover");
    assert_eq!(outcome.entries, vec![e1]);

    record_history(
        "truncate_failpoint_crash",
        "child_exit=44\ndependent_sends_released=false\nrecovered_entries=1",
    );
}

#[test]
fn rename_failpoint_hardstate_preserves_prior_atomic_state() {
    if env::var("RROMES_CRASH_CHILD").is_ok() {
        let dir = PathBuf::from(env::var("RROMES_CRASH_DIR").expect("crash dir"));
        let mut storage = NodeStorage::open(
            FailpointIo::new(OsStorageIo::new()),
            &dir.join("node-1"),
            WalConfig::default(),
        )
        .expect("open");
        storage.io_mut().arm(FailpointRule {
            target: FailpointTarget::RenameHardState,
            action: FailpointAction::ProcessExit(45),
        });
        drive_batch_in_child(
            &mut storage,
            2,
            PersistBatch {
                token: PersistToken(2),
                hard_state: Some(HardState {
                    current_term: 2,
                    voted_for: Some(2),
                }),
                truncate_from: None,
                append: vec![],
            },
        );
        return;
    }

    let tmp = TempDir::new("rename_crash");
    let mut storage =
        NodeStorage::init_fresh_os(tmp.path(), "node-1", WalConfig::default()).expect("init");
    let hs1 = HardState {
        current_term: 1,
        voted_for: Some(1),
    };
    storage
        .persist(&PersistBatch {
            token: PersistToken(1),
            hard_state: Some(hs1),
            truncate_from: None,
            append: vec![],
        })
        .expect("seed hs1");
    drop(storage);

    let out = spawn_crash_child(
        "rename_failpoint_hardstate_preserves_prior_atomic_state",
        tmp.path(),
    );
    assert_eq!(out.status.code(), Some(45));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(!stdout.contains("PERSIST_COMPLETED"));
    assert!(!stdout.contains("SEND_RELEASED"));

    let outcome =
        recover_node_os(&tmp.path().join("node-1"), WalConfig::default()).expect("recover");
    assert_eq!(outcome.hard_state, hs1);

    record_history(
        "rename_failpoint_hardstate",
        "child_exit=45\ndependent_sends_released=false\nretained_term=1",
    );
}

#[test]
fn f16_mid_log_corruption_subprocess_refuses_startup() {
    if env::var("RROMES_CRASH_CHILD").is_ok() {
        let dir = PathBuf::from(env::var("RROMES_CRASH_DIR").expect("crash dir"));
        match recover_node_os(&dir.join("node-1"), WalConfig::default()) {
            Ok(_) => std::process::exit(0),
            Err(err) => {
                eprintln!("RECOVERY_REFUSED:{err}");
                std::process::exit(46);
            }
        }
    }

    let tmp = TempDir::new("f16_mid_corrupt");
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
        .expect("seed");
    drop(storage);

    let wal_path = tmp.path().join("node-1").join(WAL_FILE_NAME);
    let mut bytes = fs::read(&wal_path).expect("read wal");
    let r1_len = encode_wal_record(&e1, 1024).expect("enc").len();
    bytes[r1_len + 28] ^= 0x80;
    fs::write(&wal_path, &bytes).expect("corrupt mid-log");

    let out = spawn_crash_child(
        "f16_mid_log_corruption_subprocess_refuses_startup",
        tmp.path(),
    );
    assert_eq!(out.status.code(), Some(46));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("RECOVERY_REFUSED:WAL CRC32C mismatch"));

    record_history(
        "F16_mid_log_corruption",
        "child_exit=46\nrefused_startup=true\nerror=WalChecksumMismatch",
    );
}

#[test]
fn platform_durability_label_never_claims_g3_on_non_linux() {
    let report = FailpointIo::new(OsStorageIo::new()).durability_report();
    #[cfg(target_os = "linux")]
    {
        assert!(report.durability.is_durable());
        assert!(report.g3_certifiable);
    }
    #[cfg(not(target_os = "linux"))]
    {
        assert!(!report.durability.is_durable());
        assert!(!report.g3_certifiable);
        assert_eq!(report.durability.label(), "non-durable");
    }

    record_history(
        "platform_durability_label",
        &format!("verified_g3_certifiable={}", report.g3_certifiable),
    );
}
