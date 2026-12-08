//! Storage-level failpoint injection (`append` / `sync` / `truncate` / `rename`)
//! for crash-boundary and I/O-error testing (`raft-design.md` §9, `experiments.md` F03/F13/F16).

use std::io;
use std::path::Path;

use super::hard_state::{HARD_STATE_FILE_NAME, HARD_STATE_TMP_NAME};
use super::sync::{DurabilityLabel, OsStorageIo, StorageIo};
use super::wal::WAL_FILE_NAME;

/// Named storage operation boundaries where a failpoint can fire.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailpointTarget {
    /// During `write_at` on the WAL file (append path).
    AppendWrite,
    /// During `sync_file` on the WAL file after an append write.
    SyncAppend,
    /// During `set_len` on the WAL file (conflict truncation path).
    TruncateSetLen,
    /// During `sync_file` on the WAL file after `set_len`.
    SyncTruncate,
    /// During `sync_file` on `hardstate.tmp`.
    SyncHardState,
    /// During `rename` of `hardstate.tmp` -> `hardstate`.
    RenameHardState,
}

/// Action taken when a configured failpoint triggers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailpointAction {
    /// Return an `io::Error` of the given kind to test fail-stop `PersistFailed`.
    ReturnError(io::ErrorKind),
    /// Terminate the current process immediately with `exit_code` (crash simulation).
    ProcessExit(i32),
    /// Allow at most `max_bytes` to be written, then exit the process (torn write).
    PartialWriteAndExit {
        /// Maximum bytes to write before crashing.
        max_bytes: usize,
        /// Process exit code.
        exit_code: i32,
    },
}

/// One armed failpoint rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FailpointRule {
    /// Target storage operation boundary.
    pub target: FailpointTarget,
    /// Action to take when `target` is reached.
    pub action: FailpointAction,
}

/// Observable storage I/O event recorded by [`FailpointIo`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FailpointEvent {
    /// File write completed (`file_name`, `bytes_written`).
    Write {
        /// Target file name.
        file: String,
        /// Number of bytes written.
        bytes: usize,
    },
    /// File truncation completed (`file_name`, `new_len`).
    Truncate {
        /// Target file name.
        file: String,
        /// New byte length.
        new_len: u64,
    },
    /// File synchronization completed (`file_name`).
    SyncFile {
        /// Target file name.
        file: String,
    },
    /// Directory synchronization completed (`dir_name`).
    SyncDir {
        /// Target directory name.
        dir: String,
    },
    /// Atomic rename completed (`from` -> `to`).
    Rename {
        /// Source file/dir name.
        from: String,
        /// Destination file/dir name.
        to: String,
    },
    /// Armed failpoint triggered.
    Triggered {
        /// Failpoint target that fired.
        target: FailpointTarget,
        /// Action executed.
        action: FailpointAction,
    },
}

/// Explicit platform durability report for crash-harness evidence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlatformDurabilityReport {
    /// Operating system identifier (`std::env::consts::OS`).
    pub os: &'static str,
    /// Durability classification from the underlying [`StorageIo`].
    pub durability: DurabilityLabel,
    /// Whether this platform/adapter can certify `G3` durability.
    pub g3_certifiable: bool,
}

/// [`StorageIo`] wrapper that records I/O history and injects named failpoints.
pub struct FailpointIo<S: StorageIo = OsStorageIo> {
    inner: S,
    armed: Option<FailpointRule>,
    events: Vec<FailpointEvent>,
    saw_wal_truncate: bool,
}

impl<S: StorageIo> FailpointIo<S> {
    /// Wraps `inner` with no armed failpoint.
    pub fn new(inner: S) -> Self {
        Self {
            inner,
            armed: None,
            events: Vec::new(),
            saw_wal_truncate: false,
        }
    }

    /// Arms a single failpoint rule, replacing any previously armed rule.
    pub fn arm(&mut self, rule: FailpointRule) {
        self.armed = Some(rule);
    }

    /// Disarms any pending failpoint.
    pub fn disarm(&mut self) {
        self.armed = None;
    }

    /// Returns the recorded [`FailpointEvent`] history.
    pub fn events(&self) -> &[FailpointEvent] {
        &self.events
    }

    /// Clears recorded events and truncation state.
    pub fn clear_events(&mut self) {
        self.events.clear();
        self.saw_wal_truncate = false;
    }

    /// Returns a platform durability report; non-Linux platforms are labeled non-durable.
    pub fn durability_report(&self) -> PlatformDurabilityReport {
        let durability = self.inner.durability();
        PlatformDurabilityReport {
            os: std::env::consts::OS,
            durability,
            g3_certifiable: durability.is_durable(),
        }
    }

    fn base_name(path: &Path) -> String {
        path.file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string())
    }

    fn check_failpoint(&mut self, target: FailpointTarget) -> io::Result<()> {
        if let Some(rule) = self.armed
            && rule.target == target
        {
            self.armed = None;
            self.events.push(FailpointEvent::Triggered {
                target: rule.target,
                action: rule.action,
            });
            match rule.action {
                FailpointAction::ReturnError(kind) => {
                    return Err(io::Error::new(
                        kind,
                        format!("injected failpoint {target:?}"),
                    ));
                }
                FailpointAction::ProcessExit(code) => {
                    std::process::exit(code);
                }
                FailpointAction::PartialWriteAndExit { exit_code, .. } => {
                    std::process::exit(exit_code);
                }
            }
        }
        Ok(())
    }
}

/// Handle wrapper carrying the file name for failpoint matching.
pub struct FailpointFile<H> {
    inner: H,
    name: String,
}

impl<S: StorageIo> StorageIo for FailpointIo<S> {
    type FileHandle = FailpointFile<S::FileHandle>;

    fn durability(&self) -> DurabilityLabel {
        self.inner.durability()
    }

    fn exists(&self, path: &Path) -> bool {
        self.inner.exists(path)
    }

    fn create_dir(&mut self, path: &Path) -> io::Result<()> {
        self.inner.create_dir(path)
    }

    fn remove_dir_all(&mut self, path: &Path) -> io::Result<()> {
        self.inner.remove_dir_all(path)
    }

    fn open_read(&mut self, path: &Path) -> io::Result<Self::FileHandle> {
        let inner = self.inner.open_read(path)?;
        Ok(FailpointFile {
            inner,
            name: Self::base_name(path),
        })
    }

    fn open_write_new(&mut self, path: &Path) -> io::Result<Self::FileHandle> {
        let inner = self.inner.open_write_new(path)?;
        Ok(FailpointFile {
            inner,
            name: Self::base_name(path),
        })
    }

    fn open_read_write(&mut self, path: &Path) -> io::Result<Self::FileHandle> {
        let inner = self.inner.open_read_write(path)?;
        Ok(FailpointFile {
            inner,
            name: Self::base_name(path),
        })
    }

    fn file_len(&self, file: &Self::FileHandle) -> io::Result<u64> {
        self.inner.file_len(&file.inner)
    }

    fn read_at(&self, file: &Self::FileHandle, buf: &mut [u8], offset: u64) -> io::Result<usize> {
        self.inner.read_at(&file.inner, buf, offset)
    }

    fn write_at(
        &mut self,
        file: &mut Self::FileHandle,
        buf: &[u8],
        offset: u64,
    ) -> io::Result<usize> {
        if file.name == WAL_FILE_NAME
            && let Some(rule) = self.armed
            && rule.target == FailpointTarget::AppendWrite
        {
            self.armed = None;
            self.events.push(FailpointEvent::Triggered {
                target: rule.target,
                action: rule.action,
            });
            match rule.action {
                FailpointAction::ReturnError(kind) => {
                    return Err(io::Error::new(
                        kind,
                        "injected failpoint AppendWrite".to_string(),
                    ));
                }
                FailpointAction::ProcessExit(code) => {
                    std::process::exit(code);
                }
                FailpointAction::PartialWriteAndExit {
                    max_bytes,
                    exit_code,
                } => {
                    let slice = &buf[..buf.len().min(max_bytes)];
                    let _ = self.inner.write_at(&mut file.inner, slice, offset);
                    std::process::exit(exit_code);
                }
            }
        }

        let written = self.inner.write_at(&mut file.inner, buf, offset)?;
        self.events.push(FailpointEvent::Write {
            file: file.name.clone(),
            bytes: written,
        });
        Ok(written)
    }

    fn set_len(&mut self, file: &mut Self::FileHandle, len: u64) -> io::Result<()> {
        if file.name == WAL_FILE_NAME {
            self.check_failpoint(FailpointTarget::TruncateSetLen)?;
            self.saw_wal_truncate = true;
        }
        self.inner.set_len(&mut file.inner, len)?;
        self.events.push(FailpointEvent::Truncate {
            file: file.name.clone(),
            new_len: len,
        });
        Ok(())
    }

    fn sync_file(&mut self, file: &Self::FileHandle) -> io::Result<()> {
        if file.name == HARD_STATE_TMP_NAME {
            self.check_failpoint(FailpointTarget::SyncHardState)?;
        } else if file.name == WAL_FILE_NAME {
            if self.saw_wal_truncate {
                self.check_failpoint(FailpointTarget::SyncTruncate)?;
                self.saw_wal_truncate = false;
            } else {
                self.check_failpoint(FailpointTarget::SyncAppend)?;
            }
        }
        self.inner.sync_file(&file.inner)?;
        self.events.push(FailpointEvent::SyncFile {
            file: file.name.clone(),
        });
        Ok(())
    }

    fn sync_dir(&mut self, path: &Path) -> io::Result<()> {
        self.inner.sync_dir(path)?;
        self.events.push(FailpointEvent::SyncDir {
            dir: Self::base_name(path),
        });
        Ok(())
    }

    fn rename(&mut self, from: &Path, to: &Path) -> io::Result<()> {
        let from_name = Self::base_name(from);
        let to_name = Self::base_name(to);
        if from_name == HARD_STATE_TMP_NAME && to_name == HARD_STATE_FILE_NAME {
            self.check_failpoint(FailpointTarget::RenameHardState)?;
        }
        self.inner.rename(from, to)?;
        self.events.push(FailpointEvent::Rename {
            from: from_name,
            to: to_name,
        });
        Ok(())
    }
}
