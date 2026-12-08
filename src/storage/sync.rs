//! File and directory synchronization adapter (`raft-design.md` §9.3).
//!
//! Linux (`fdatasync`/`fsync` on files plus `fsync` on parent directories after
//! create/rename) is the reference durable platform. On macOS, `fcntl(F_FULLFSYNC)`
//! is invoked to flush drive write caches, and the adapter is explicitly labeled
//! non-durable relative to the Linux reference unless evidenced on Linux.

use std::fs::{self, File, OpenOptions};
use std::io;
use std::os::unix::fs::FileExt;
use std::os::unix::io::AsRawFd;
use std::path::Path;

/// Explicit durability classification for a storage adapter or platform sync primitive.
///
/// Only Linux `fdatasync`/`fsync` + directory `fsync` is the reference durable
/// primitive for G3 claims (`raft-design.md` §9.3). Weaker platforms, macOS
/// non-reference runs, and memory-only adapters (`B3`) are labeled non-durable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DurabilityLabel {
    /// Reference durable synchronization primitive (`fdatasync`/`fsync` + dir `fsync` on Linux).
    Durable {
        /// Name of the platform synchronization primitive.
        primitive: &'static str,
    },
    /// Non-durable synchronization (either non-reference platform or memory-only adapter).
    NonDurable {
        /// Reason this adapter cannot certify G3 durability.
        reason: &'static str,
    },
}

impl DurabilityLabel {
    /// Returns `true` only when backed by the reference durable primitive.
    pub fn is_durable(&self) -> bool {
        matches!(self, Self::Durable { .. })
    }

    /// Returns a concise human-readable label (`"durable"` or `"non-durable"`).
    pub fn label(&self) -> &'static str {
        if self.is_durable() {
            "durable"
        } else {
            "non-durable"
        }
    }
}

/// Abstract filesystem and synchronization backend used by `HardState` and WAL
/// storage so tests can inject short writes, `EINTR`, and I/O errors and
/// observe exact flush call order.
pub trait StorageIo {
    /// Opaque handle to an open file.
    type FileHandle;

    /// Reports the durability classification of this backend.
    fn durability(&self) -> DurabilityLabel;

    /// Returns `true` if `path` currently exists.
    fn exists(&self, path: &Path) -> bool;

    /// Creates a directory at `path`.
    fn create_dir(&mut self, path: &Path) -> io::Result<()>;

    /// Recursively removes a directory at `path`.
    fn remove_dir_all(&mut self, path: &Path) -> io::Result<()>;

    /// Opens an existing file for reading.
    fn open_read(&mut self, path: &Path) -> io::Result<Self::FileHandle>;

    /// Creates or truncates a file for writing (used for `.tmp` atomic replacement).
    fn open_write_new(&mut self, path: &Path) -> io::Result<Self::FileHandle>;

    /// Opens an existing file for reading and positioned writing/truncation.
    fn open_read_write(&mut self, path: &Path) -> io::Result<Self::FileHandle>;

    /// Returns the current byte length of `file`.
    fn file_len(&self, file: &Self::FileHandle) -> io::Result<u64>;

    /// Positioned read at `offset`, returning bytes read.
    fn read_at(&self, file: &Self::FileHandle, buf: &mut [u8], offset: u64) -> io::Result<usize>;

    /// Positioned write at `offset`, returning bytes written.
    fn write_at(
        &mut self,
        file: &mut Self::FileHandle,
        buf: &[u8],
        offset: u64,
    ) -> io::Result<usize>;

    /// Truncates or extends `file` to `len` bytes.
    fn set_len(&mut self, file: &mut Self::FileHandle, len: u64) -> io::Result<()>;

    /// Synchronizes `file` data and metadata to stable media.
    fn sync_file(&mut self, file: &Self::FileHandle) -> io::Result<()>;

    /// Synchronizes directory entries at `path` to stable media.
    fn sync_dir(&mut self, path: &Path) -> io::Result<()>;

    /// Atomically renames `from` to `to` within the same filesystem.
    fn rename(&mut self, from: &Path, to: &Path) -> io::Result<()>;
}

/// Positioned write loop that retries on `EINTR` and handles short writes.
pub fn write_all_at<S: StorageIo + ?Sized>(
    io: &mut S,
    file: &mut S::FileHandle,
    mut buf: &[u8],
    mut offset: u64,
) -> io::Result<()> {
    while !buf.is_empty() {
        match io.write_at(file, buf, offset) {
            Ok(0) => {
                return Err(io::Error::new(
                    io::ErrorKind::WriteZero,
                    "write_at returned 0 bytes",
                ));
            }
            Ok(n) => {
                buf = &buf[n..];
                offset = offset.checked_add(n as u64).ok_or_else(|| {
                    io::Error::new(io::ErrorKind::InvalidInput, "file offset overflow")
                })?;
            }
            Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
            Err(err) => return Err(err),
        }
    }
    Ok(())
}

/// Positioned read loop that retries on `EINTR` and handles short reads.
pub fn read_exact_at<S: StorageIo + ?Sized>(
    io: &S,
    file: &S::FileHandle,
    mut buf: &mut [u8],
    mut offset: u64,
) -> io::Result<()> {
    while !buf.is_empty() {
        match io.read_at(file, buf, offset) {
            Ok(0) => {
                return Err(io::Error::new(
                    io::ErrorKind::UnexpectedEof,
                    "read_at reached unexpected EOF",
                ));
            }
            Ok(n) => {
                buf = &mut buf[n..];
                offset = offset.checked_add(n as u64).ok_or_else(|| {
                    io::Error::new(io::ErrorKind::InvalidInput, "file offset overflow")
                })?;
            }
            Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
            Err(err) => return Err(err),
        }
    }
    Ok(())
}

/// Synchronizes `file`, retrying on `EINTR`.
pub fn sync_file_retry<S: StorageIo + ?Sized>(io: &mut S, file: &S::FileHandle) -> io::Result<()> {
    loop {
        match io.sync_file(file) {
            Ok(()) => return Ok(()),
            Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
            Err(err) => return Err(err),
        }
    }
}

/// Synchronizes directory `path`, retrying on `EINTR`.
pub fn sync_dir_retry<S: StorageIo + ?Sized>(io: &mut S, path: &Path) -> io::Result<()> {
    loop {
        match io.sync_dir(path) {
            Ok(()) => return Ok(()),
            Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
            Err(err) => return Err(err),
        }
    }
}

/// Real operating-system filesystem and synchronization adapter.
#[derive(Debug, Default, Clone, Copy)]
pub struct OsStorageIo;

impl OsStorageIo {
    /// Creates a new OS storage I/O adapter.
    pub const fn new() -> Self {
        Self
    }
}

fn sync_fd(fd: std::os::unix::io::RawFd) -> io::Result<()> {
    loop {
        // SAFETY: `fd` is a valid open file descriptor borrowed from `File` for the duration of this call.
        #[cfg(target_os = "linux")]
        let rc = unsafe { libc::fdatasync(fd) };
        // SAFETY: `fd` is a valid open file descriptor borrowed from `File` for the duration of this call.
        #[cfg(target_os = "macos")]
        let rc = unsafe { libc::fcntl(fd, libc::F_FULLFSYNC) };
        // SAFETY: `fd` is a valid open file descriptor borrowed from `File` for the duration of this call.
        #[cfg(not(any(target_os = "linux", target_os = "macos")))]
        let rc = unsafe { libc::fsync(fd) };

        if rc == 0 {
            return Ok(());
        }
        let err = io::Error::last_os_error();
        if err.kind() == io::ErrorKind::Interrupted {
            continue;
        }
        return Err(err);
    }
}

fn sync_dir_fd(fd: std::os::unix::io::RawFd) -> io::Result<()> {
    loop {
        // SAFETY: `fd` is a valid open directory file descriptor borrowed from `File` for the duration of this call.
        #[cfg(target_os = "macos")]
        let rc = unsafe { libc::fcntl(fd, libc::F_FULLFSYNC) };
        // SAFETY: `fd` is a valid open directory file descriptor borrowed from `File` for the duration of this call.
        #[cfg(not(target_os = "macos"))]
        let rc = unsafe { libc::fsync(fd) };

        if rc == 0 {
            return Ok(());
        }
        let err = io::Error::last_os_error();
        if err.kind() == io::ErrorKind::Interrupted {
            continue;
        }
        return Err(err);
    }
}

impl StorageIo for OsStorageIo {
    type FileHandle = File;

    fn durability(&self) -> DurabilityLabel {
        #[cfg(target_os = "linux")]
        {
            DurabilityLabel::Durable {
                primitive: "linux-fdatasync-dir-fsync",
            }
        }
        #[cfg(target_os = "macos")]
        {
            DurabilityLabel::NonDurable {
                reason: "macos-f-fullfsync-non-reference-platform",
            }
        }
        #[cfg(not(any(target_os = "linux", target_os = "macos")))]
        {
            DurabilityLabel::NonDurable {
                reason: "non-reference-platform-sync",
            }
        }
    }

    fn exists(&self, path: &Path) -> bool {
        path.exists()
    }

    fn create_dir(&mut self, path: &Path) -> io::Result<()> {
        fs::create_dir(path)
    }

    fn remove_dir_all(&mut self, path: &Path) -> io::Result<()> {
        fs::remove_dir_all(path)
    }

    fn open_read(&mut self, path: &Path) -> io::Result<Self::FileHandle> {
        File::open(path)
    }

    fn open_write_new(&mut self, path: &Path) -> io::Result<Self::FileHandle> {
        OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(path)
    }

    fn open_read_write(&mut self, path: &Path) -> io::Result<Self::FileHandle> {
        OpenOptions::new().read(true).write(true).open(path)
    }

    fn file_len(&self, file: &Self::FileHandle) -> io::Result<u64> {
        Ok(file.metadata()?.len())
    }

    fn read_at(&self, file: &Self::FileHandle, buf: &mut [u8], offset: u64) -> io::Result<usize> {
        file.read_at(buf, offset)
    }

    fn write_at(
        &mut self,
        file: &mut Self::FileHandle,
        buf: &[u8],
        offset: u64,
    ) -> io::Result<usize> {
        file.write_at(buf, offset)
    }

    fn set_len(&mut self, file: &mut Self::FileHandle, len: u64) -> io::Result<()> {
        file.set_len(len)
    }

    fn sync_file(&mut self, file: &Self::FileHandle) -> io::Result<()> {
        sync_fd(file.as_raw_fd())
    }

    fn sync_dir(&mut self, path: &Path) -> io::Result<()> {
        let dir = File::open(path)?;
        sync_dir_fd(dir.as_raw_fd())
    }

    fn rename(&mut self, from: &Path, to: &Path) -> io::Result<()> {
        fs::rename(from, to)
    }
}
