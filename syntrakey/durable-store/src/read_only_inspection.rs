//! Linux-only, no-write SQLite inspection prototype.
//!
//! This path is separate from DurableStore::open_internal. It requires an
//! already-held writer lease, copies the database and WAL into a private tmpfs
//! snapshot using O_NOATIME, and opens only that snapshot with SQLite READ_ONLY.
//! The original database, WAL, SHM, lock, and directory must remain unchanged.

use std::error::Error;
use std::fmt::{Display, Formatter};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use ring::digest::{Context, SHA256};
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use rustix::fs::{AtFlags, FileType, Mode, OFlags, fstat, openat, statat};
use rustix::io::Errno;

use crate::writer_lease::{StateDirectory, WriterLeaseGuard};

const DATABASE_FILE: &str = "syntrakey.sqlite3";
const LOCK_FILE_NAME: &str = ".syntrakey.writer.lock";
const WAL_SUFFIX: &str = "-wal";
const SHM_SUFFIX: &str = "-shm";
const JOURNAL_SUFFIX: &str = "-journal";
const SCRATCH_ROOT: &str = "/dev/shm";
const MAX_INSPECTION_SNAPSHOT_BYTES: u64 = 256 * 1024 * 1024;

static NEXT_SCRATCH_DIRECTORY: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ReadOnlyInspectionError {
    WriterLeaseRequired,
    AtimePolicyUnavailable,
    ProcfsUnavailable,
    DirectoryPathMismatch,
    DatabaseNotFound,
    UnsafeStoreFile,
    RollbackJournalPresent,
    InvalidWalFile,
    NonWalDatabase,
    ScratchUnavailable,
    ScratchCleanupFailed,
    SnapshotTooLarge,
    NotReadOnly,
    MigrationTableMissing,
    IntegrityFailure,
    MetadataChanged,
    Io(Errno),
    Sqlite(String),
}

impl Display for ReadOnlyInspectionError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::WriterLeaseRequired => formatter
                .write_str("read-only inspection requires the matching exclusive writer lease"),
            Self::AtimePolicyUnavailable => {
                formatter.write_str("state directory is not on a verified noatime mount")
            }
            Self::ProcfsUnavailable => {
                formatter.write_str("procfs directory-descriptor resolution is unavailable")
            }
            Self::DirectoryPathMismatch => formatter.write_str(
                "resolved directory path no longer identifies the retained directory descriptor",
            ),
            Self::DatabaseNotFound => formatter.write_str("durable database does not exist"),
            Self::UnsafeStoreFile => formatter.write_str(
                "database or sidecar type, owner, mode, link count, or device is unsafe",
            ),
            Self::RollbackJournalPresent => formatter
                .write_str("rollback journal is present; inspection requires recovery handling"),
            Self::InvalidWalFile => {
                formatter.write_str("WAL header, frame layout, salts, or checksums are invalid")
            }
            Self::NonWalDatabase => {
                formatter.write_str("durable database is not in WAL journal mode")
            }
            Self::ScratchUnavailable => {
                formatter.write_str("private tmpfs inspection workspace is unavailable")
            }
            Self::ScratchCleanupFailed => {
                formatter.write_str("private tmpfs inspection workspace cleanup failed")
            }
            Self::SnapshotTooLarge => formatter
                .write_str("database and WAL exceed the bounded tmpfs inspection snapshot limit"),
            Self::NotReadOnly => {
                formatter.write_str("SQLite did not open the main database read-only")
            }
            Self::MigrationTableMissing => {
                formatter.write_str("durable schema migration metadata is unavailable")
            }
            Self::IntegrityFailure => {
                formatter.write_str("SQLite integrity or foreign-key verification failed")
            }
            Self::MetadataChanged => formatter
                .write_str("read-only inspection changed protected file or directory state"),
            Self::Io(error) => write!(
                formatter,
                "read-only inspection system call failed with errno {}",
                error.raw_os_error()
            ),
            Self::Sqlite(detail) => {
                write!(formatter, "read-only SQLite inspection failed: {detail}")
            }
        }
    }
}

impl Error for ReadOnlyInspectionError {}

fn sqlite_failure(operation: &'static str, error: rusqlite::Error) -> ReadOnlyInspectionError {
    ReadOnlyInspectionError::Sqlite(format!("{operation}: {error:?}"))
}

/// Immutable local observations. This is not a rollback or freshness proof.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ObservedStoreState {
    pub(crate) sqlite_version: String,
    pub(crate) journal_mode: String,
    pub(crate) schema_version: i64,
    pub(crate) migration_version: i64,
    pub(crate) user_version: i64,
    pub(crate) application_id: i64,
    pub(crate) integrity_verified: bool,
    pub(crate) foreign_keys_verified: bool,
}

/// Production entry point. Fail closed unless the state directory's active
/// mount explicitly reports noatime in /proc/self/mountinfo.
#[allow(dead_code)]
pub(crate) fn inspect_read_only(
    directory: &StateDirectory,
    lease: &WriterLeaseGuard,
) -> Result<ObservedStoreState, ReadOnlyInspectionError> {
    if !lease.belongs_to(directory) {
        return Err(ReadOnlyInspectionError::WriterLeaseRequired);
    }
    require_noatime_mount(directory)?;
    inspect_inner(directory, lease, true)
}

fn require_noatime_mount(directory: &StateDirectory) -> Result<(), ReadOnlyInspectionError> {
    let path = proc_fd_path(directory)?;
    let mountinfo = std::fs::read_to_string("/proc/self/mountinfo")
        .map_err(|_| ReadOnlyInspectionError::AtimePolicyUnavailable)?;
    if mount_has_noatime(&path, &mountinfo) == Some(true) {
        Ok(())
    } else {
        Err(ReadOnlyInspectionError::AtimePolicyUnavailable)
    }
}

fn validate_directory_path(
    directory: &StateDirectory,
    path: &Path,
) -> Result<(), ReadOnlyInspectionError> {
    let descriptor = fstat(directory.directory_fd()).map_err(ReadOnlyInspectionError::Io)?;
    let metadata =
        std::fs::metadata(path).map_err(|_| ReadOnlyInspectionError::DirectoryPathMismatch)?;
    if !metadata.is_dir()
        || metadata.dev() != descriptor.st_dev
        || metadata.ino() != descriptor.st_ino
        || metadata.uid() != descriptor.st_uid
        || metadata.mode() != descriptor.st_mode
    {
        return Err(ReadOnlyInspectionError::DirectoryPathMismatch);
    }
    Ok(())
}

/// Resolve the retained directory descriptor to a canonical filesystem path.
/// SQLite's SQLITE_OPEN_NOFOLLOW rejects the /proc/self/fd magic link itself,
/// so use the resolved path but verify it still identifies the held directory
/// descriptor before and after inspection. Ancestors were validated as
/// root/service-owned and not group/other-writable when StateDirectory opened.
fn proc_fd_path(directory: &StateDirectory) -> Result<PathBuf, ReadOnlyInspectionError> {
    let link = format!("/proc/self/fd/{}", directory.directory_fd().as_raw_fd());
    let path = std::fs::read_link(&link).map_err(|_| ReadOnlyInspectionError::ProcfsUnavailable)?;
    if !path.is_absolute() || path.to_string_lossy().ends_with(" (deleted)") {
        return Err(ReadOnlyInspectionError::ProcfsUnavailable);
    }
    validate_directory_path(directory, &path)?;
    Ok(path)
}

/// Select the most-specific mountpoint containing path. Ambiguous stacked
/// mountpoint records fail closed instead of guessing which policy is active.
fn mount_has_noatime(path: &Path, mountinfo: &str) -> Option<bool> {
    let mut best_depth = 0usize;
    let mut best_value: Option<bool> = None;
    let mut ambiguous = false;

    for line in mountinfo.lines() {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() < 6 {
            continue;
        }
        let mountpoint = PathBuf::from(decode_mountinfo_path(fields[4])?);
        if !path.starts_with(&mountpoint) {
            continue;
        }
        let depth = mountpoint.components().count();
        let noatime = fields[5].split(',').any(|option| option == "noatime");
        if depth > best_depth {
            best_depth = depth;
            best_value = Some(noatime);
            ambiguous = false;
        } else if depth == best_depth {
            ambiguous = true;
        }
    }

    if ambiguous { None } else { best_value }
}

fn decode_mountinfo_path(raw: &str) -> Option<String> {
    let input = raw.as_bytes();
    let mut output = Vec::with_capacity(input.len());
    let mut index = 0usize;
    while index < input.len() {
        if input[index] == b'\\' {
            let digits = input.get(index + 1..index + 4)?;
            if digits.len() != 3 || digits.iter().any(|digit| !(b'0'..=b'7').contains(digit)) {
                return None;
            }
            let value = (digits[0] - b'0') * 64 + (digits[1] - b'0') * 8 + (digits[2] - b'0');
            output.push(value);
            index += 4;
        } else {
            output.push(input[index]);
            index += 1;
        }
    }
    String::from_utf8(output).ok()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct MetadataSnapshot {
    device: u64,
    inode: u64,
    mode: u32,
    owner: u32,
    links: u64,
    size: i64,
    atime: i64,
    atime_nsec: u64,
    mtime: i64,
    mtime_nsec: u64,
    ctime: i64,
    ctime_nsec: u64,
}

impl MetadataSnapshot {
    fn from_stat(stat: &rustix::fs::Stat) -> Self {
        Self {
            device: stat.st_dev,
            inode: stat.st_ino,
            mode: stat.st_mode,
            owner: stat.st_uid,
            links: stat.st_nlink,
            size: stat.st_size,
            atime: stat.st_atime,
            atime_nsec: stat.st_atime_nsec,
            mtime: stat.st_mtime,
            mtime_nsec: stat.st_mtime_nsec,
            ctime: stat.st_ctime,
            ctime_nsec: stat.st_ctime_nsec,
        }
    }

    fn same_except_atime(self, other: Self) -> bool {
        self.device == other.device
            && self.inode == other.inode
            && self.mode == other.mode
            && self.owner == other.owner
            && self.links == other.links
            && self.size == other.size
            && self.mtime == other.mtime
            && self.mtime_nsec == other.mtime_nsec
            && self.ctime == other.ctime
            && self.ctime_nsec == other.ctime_nsec
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct FileSnapshot {
    metadata: MetadataSnapshot,
    sha256: [u8; 32],
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct StoreSnapshot {
    directory: MetadataSnapshot,
    database: FileSnapshot,
    wal: Option<FileSnapshot>,
    shm: Option<FileSnapshot>,
    journal: Option<FileSnapshot>,
    lock: FileSnapshot,
}

fn hash_child(
    directory: &StateDirectory,
    name: &str,
    directory_device: u64,
    expected_owner: u32,
    required: bool,
) -> Result<Option<FileSnapshot>, ReadOnlyInspectionError> {
    let before = match statat(directory.directory_fd(), name, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(stat) => MetadataSnapshot::from_stat(&stat),
        Err(error) if error == Errno::NOENT && !required => return Ok(None),
        Err(error) if error == Errno::NOENT => {
            return Err(ReadOnlyInspectionError::DatabaseNotFound);
        }
        Err(error) => return Err(ReadOnlyInspectionError::Io(error)),
    };

    let mode = Mode::from_raw_mode(before.mode);
    if FileType::from_raw_mode(before.mode) != FileType::RegularFile
        || before.owner != expected_owner
        || before.links != 1
        || before.device != directory_device
        || mode.as_raw_mode() & 0o077 != 0
        || mode.as_raw_mode() & 0o600 != 0o600
    {
        return Err(ReadOnlyInspectionError::UnsafeStoreFile);
    }

    let fd = openat(
        directory.directory_fd(),
        name,
        OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::NOATIME | OFlags::NONBLOCK,
        Mode::empty(),
    )
    .map_err(ReadOnlyInspectionError::Io)?;
    let opened = MetadataSnapshot::from_stat(&fstat(&fd).map_err(ReadOnlyInspectionError::Io)?);
    if opened != before {
        return Err(ReadOnlyInspectionError::MetadataChanged);
    }

    let mut file = File::from(fd);
    let mut context = Context::new(&SHA256);
    let mut buffer = [0u8; 8192];
    loop {
        let count = file
            .read(&mut buffer)
            .map_err(|_| ReadOnlyInspectionError::Io(Errno::IO))?;
        if count == 0 {
            break;
        }
        context.update(&buffer[..count]);
    }
    let digest = context.finish();
    let mut sha256 = [0u8; 32];
    sha256.copy_from_slice(digest.as_ref());

    // Verify the object actually read, not only the pathname. A hostile
    // replacement between open/read/stat must not be accepted.
    let fd_after = MetadataSnapshot::from_stat(&fstat(&file).map_err(ReadOnlyInspectionError::Io)?);
    if fd_after != before {
        return Err(ReadOnlyInspectionError::MetadataChanged);
    }

    let after = statat(directory.directory_fd(), name, AtFlags::SYMLINK_NOFOLLOW)
        .map_err(ReadOnlyInspectionError::Io)?;
    let after = MetadataSnapshot::from_stat(&after);
    if after != before {
        return Err(ReadOnlyInspectionError::MetadataChanged);
    }

    Ok(Some(FileSnapshot {
        metadata: before,
        sha256,
    }))
}

fn capture_snapshot(directory: &StateDirectory) -> Result<StoreSnapshot, ReadOnlyInspectionError> {
    let directory_stat = fstat(directory.directory_fd()).map_err(ReadOnlyInspectionError::Io)?;
    let directory_snapshot = MetadataSnapshot::from_stat(&directory_stat);
    let expected_owner = rustix::process::geteuid().as_raw();

    let database = hash_child(
        directory,
        DATABASE_FILE,
        directory_snapshot.device,
        expected_owner,
        true,
    )?
    .ok_or(ReadOnlyInspectionError::DatabaseNotFound)?;
    let wal = hash_child(
        directory,
        &format!("{DATABASE_FILE}{WAL_SUFFIX}"),
        directory_snapshot.device,
        expected_owner,
        false,
    )?;
    let shm = hash_child(
        directory,
        &format!("{DATABASE_FILE}{SHM_SUFFIX}"),
        directory_snapshot.device,
        expected_owner,
        false,
    )?;
    let journal = hash_child(
        directory,
        &format!("{DATABASE_FILE}{JOURNAL_SUFFIX}"),
        directory_snapshot.device,
        expected_owner,
        false,
    )?;
    let lock = hash_child(
        directory,
        LOCK_FILE_NAME,
        directory_snapshot.device,
        expected_owner,
        true,
    )?
    .ok_or(ReadOnlyInspectionError::WriterLeaseRequired)?;

    if journal.is_some() {
        return Err(ReadOnlyInspectionError::RollbackJournalPresent);
    }

    Ok(StoreSnapshot {
        directory: directory_snapshot,
        database,
        wal,
        shm,
        journal,
        lock,
    })
}

fn same_file_except_atime(left: &FileSnapshot, right: &FileSnapshot) -> bool {
    left.sha256 == right.sha256 && left.metadata.same_except_atime(right.metadata)
}

fn snapshots_equal(before: &StoreSnapshot, after: &StoreSnapshot, require_atime: bool) -> bool {
    let metadata_equal = |left: MetadataSnapshot, right: MetadataSnapshot| {
        if require_atime {
            left == right
        } else {
            left.same_except_atime(right)
        }
    };
    let file_equal = |left: &FileSnapshot, right: &FileSnapshot| {
        if require_atime {
            left == right
        } else {
            same_file_except_atime(left, right)
        }
    };
    let option_equal =
        |left: &Option<FileSnapshot>, right: &Option<FileSnapshot>| match (left, right) {
            (None, None) => true,
            (Some(left), Some(right)) => file_equal(left, right),
            _ => false,
        };

    metadata_equal(before.directory, after.directory)
        && file_equal(&before.database, &after.database)
        && option_equal(&before.wal, &after.wal)
        && option_equal(&before.shm, &after.shm)
        && option_equal(&before.journal, &after.journal)
        && file_equal(&before.lock, &after.lock)
}

fn mount_fstype(path: &Path, mountinfo: &str) -> Option<String> {
    let mut best_depth = 0usize;
    let mut best_value: Option<String> = None;
    let mut ambiguous = false;

    for line in mountinfo.lines() {
        let Some((mount_fields, filesystem_fields)) = line.split_once(" - ") else {
            continue;
        };
        let mount_fields: Vec<&str> = mount_fields.split_whitespace().collect();
        let filesystem_fields: Vec<&str> = filesystem_fields.split_whitespace().collect();
        if mount_fields.len() < 6 || filesystem_fields.is_empty() {
            continue;
        }
        let Some(mountpoint) = decode_mountinfo_path(mount_fields[4]) else {
            continue;
        };
        let mountpoint = PathBuf::from(mountpoint);
        if !path.starts_with(&mountpoint) {
            continue;
        }
        let depth = mountpoint.components().count();
        let filesystem = filesystem_fields[0].to_owned();
        if depth > best_depth {
            best_depth = depth;
            best_value = Some(filesystem);
            ambiguous = false;
        } else if depth == best_depth && best_value.as_deref() != Some(filesystem.as_str()) {
            ambiguous = true;
        }
    }

    if ambiguous { None } else { best_value }
}

struct InspectionScratchDirectory {
    path: PathBuf,
    cleanup_complete: bool,
}

impl InspectionScratchDirectory {
    fn create() -> Result<Self, ReadOnlyInspectionError> {
        let root = fs::canonicalize(SCRATCH_ROOT)
            .map_err(|_| ReadOnlyInspectionError::ScratchUnavailable)?;
        let root_metadata =
            fs::metadata(&root).map_err(|_| ReadOnlyInspectionError::ScratchUnavailable)?;
        let mountinfo = fs::read_to_string("/proc/self/mountinfo")
            .map_err(|_| ReadOnlyInspectionError::ScratchUnavailable)?;
        if !root_metadata.is_dir() || mount_fstype(&root, &mountinfo).as_deref() != Some("tmpfs") {
            return Err(ReadOnlyInspectionError::ScratchUnavailable);
        }

        for _ in 0..16 {
            let serial = NEXT_SCRATCH_DIRECTORY.fetch_add(1, Ordering::Relaxed);
            let path = root.join(format!(
                "syntrakey-inspection-{}-{serial}",
                std::process::id()
            ));
            match fs::create_dir(&path) {
                Ok(()) => {
                    if fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).is_err() {
                        let _ = fs::remove_dir(&path);
                        return Err(ReadOnlyInspectionError::ScratchUnavailable);
                    }
                    let metadata = fs::symlink_metadata(&path)
                        .map_err(|_| ReadOnlyInspectionError::ScratchUnavailable)?;
                    if !metadata.is_dir()
                        || metadata.file_type().is_symlink()
                        || metadata.uid() != rustix::process::geteuid().as_raw()
                        || metadata.mode() & 0o7777 != 0o700
                    {
                        let _ = fs::remove_dir_all(&path);
                        return Err(ReadOnlyInspectionError::ScratchUnavailable);
                    }
                    return Ok(Self {
                        path,
                        cleanup_complete: false,
                    });
                }
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(_) => return Err(ReadOnlyInspectionError::ScratchUnavailable),
            }
        }

        Err(ReadOnlyInspectionError::ScratchUnavailable)
    }
}

impl InspectionScratchDirectory {
    fn cleanup(&mut self) -> Result<(), ReadOnlyInspectionError> {
        if self.cleanup_complete {
            return Ok(());
        }
        match fs::remove_dir_all(&self.path) {
            Ok(()) => {
                self.cleanup_complete = true;
                Ok(())
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                self.cleanup_complete = true;
                Ok(())
            }
            Err(_) => Err(ReadOnlyInspectionError::ScratchCleanupFailed),
        }
    }
}

impl Drop for InspectionScratchDirectory {
    fn drop(&mut self) {
        if !self.cleanup_complete {
            let _ = fs::remove_dir_all(&self.path);
        }
    }
}

fn copy_snapshot_file_to_scratch(
    directory: &StateDirectory,
    name: &str,
    expected: &FileSnapshot,
    destination: &Path,
) -> Result<(), ReadOnlyInspectionError> {
    let expected_size = u64::try_from(expected.metadata.size)
        .map_err(|_| ReadOnlyInspectionError::UnsafeStoreFile)?;
    if expected_size > MAX_INSPECTION_SNAPSHOT_BYTES {
        return Err(ReadOnlyInspectionError::SnapshotTooLarge);
    }

    let entry_before = statat(directory.directory_fd(), name, AtFlags::SYMLINK_NOFOLLOW)
        .map_err(ReadOnlyInspectionError::Io)?;
    if MetadataSnapshot::from_stat(&entry_before) != expected.metadata {
        return Err(ReadOnlyInspectionError::MetadataChanged);
    }

    let fd = openat(
        directory.directory_fd(),
        name,
        OFlags::RDONLY | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::NOATIME | OFlags::NONBLOCK,
        Mode::empty(),
    )
    .map_err(ReadOnlyInspectionError::Io)?;
    if MetadataSnapshot::from_stat(&fstat(&fd).map_err(ReadOnlyInspectionError::Io)?)
        != expected.metadata
    {
        return Err(ReadOnlyInspectionError::MetadataChanged);
    }

    let mut source = File::from(fd);
    let mut target = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(destination)
        .map_err(|_| ReadOnlyInspectionError::ScratchUnavailable)?;
    let mut context = Context::new(&SHA256);
    let mut copied = 0u64;
    let mut buffer = [0u8; 8192];
    loop {
        let count = source
            .read(&mut buffer)
            .map_err(|_| ReadOnlyInspectionError::Io(Errno::IO))?;
        if count == 0 {
            break;
        }
        copied = copied
            .checked_add(count as u64)
            .ok_or(ReadOnlyInspectionError::SnapshotTooLarge)?;
        if copied > expected_size || copied > MAX_INSPECTION_SNAPSHOT_BYTES {
            return Err(ReadOnlyInspectionError::MetadataChanged);
        }
        context.update(&buffer[..count]);
        target
            .write_all(&buffer[..count])
            .map_err(|_| ReadOnlyInspectionError::ScratchUnavailable)?;
    }
    drop(target);

    let digest = context.finish();
    let mut sha256 = [0u8; 32];
    sha256.copy_from_slice(digest.as_ref());
    if copied != expected_size || sha256 != expected.sha256 {
        return Err(ReadOnlyInspectionError::MetadataChanged);
    }

    let fd_after =
        MetadataSnapshot::from_stat(&fstat(&source).map_err(ReadOnlyInspectionError::Io)?);
    if fd_after != expected.metadata {
        return Err(ReadOnlyInspectionError::MetadataChanged);
    }
    let entry_after = statat(directory.directory_fd(), name, AtFlags::SYMLINK_NOFOLLOW)
        .map_err(ReadOnlyInspectionError::Io)?;
    if MetadataSnapshot::from_stat(&entry_after) != expected.metadata {
        return Err(ReadOnlyInspectionError::MetadataChanged);
    }

    fs::set_permissions(destination, fs::Permissions::from_mode(0o400))
        .map_err(|_| ReadOnlyInspectionError::ScratchUnavailable)?;
    Ok(())
}

fn read_be_u32(bytes: &[u8]) -> u32 {
    u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
}

fn checksum_words(bytes: &[u8], little_endian: bool, mut sum0: u32, mut sum1: u32) -> (u32, u32) {
    let (pairs, remainder) = bytes.as_chunks::<8>();
    debug_assert!(remainder.is_empty());
    for pair in pairs {
        let a = [pair[0], pair[1], pair[2], pair[3]];
        let b = [pair[4], pair[5], pair[6], pair[7]];
        let word0 = if little_endian {
            u32::from_le_bytes(a)
        } else {
            u32::from_be_bytes(a)
        };
        let word1 = if little_endian {
            u32::from_le_bytes(b)
        } else {
            u32::from_be_bytes(b)
        };
        sum0 = sum0.wrapping_add(word0).wrapping_add(sum1);
        sum1 = sum1.wrapping_add(word1).wrapping_add(sum0);
    }
    (sum0, sum1)
}

/// Validate enough of the SQLite WAL structure to prevent SQLite from silently
/// ignoring a malformed WAL header/tail and returning a database-only view.
/// SQLite remains responsible for parsing/querying the validated snapshot.
fn validate_wal_snapshot(
    database_path: &Path,
    wal_path: &Path,
) -> Result<(), ReadOnlyInspectionError> {
    let mut wal = File::open(wal_path).map_err(|_| ReadOnlyInspectionError::ScratchUnavailable)?;
    let wal_length = wal
        .metadata()
        .map_err(|_| ReadOnlyInspectionError::ScratchUnavailable)?
        .len();
    if wal_length == 0 {
        return Ok(());
    }
    if wal_length < 32 {
        return Err(ReadOnlyInspectionError::InvalidWalFile);
    }

    let mut database_header = [0u8; 18];
    File::open(database_path)
        .and_then(|mut file| file.read_exact(&mut database_header))
        .map_err(|_| ReadOnlyInspectionError::InvalidWalFile)?;
    if &database_header[..16] != b"SQLite format 3\0" {
        return Err(ReadOnlyInspectionError::InvalidWalFile);
    }
    let database_page_size_raw =
        u16::from_be_bytes([database_header[16], database_header[17]]) as u32;
    let database_page_size = if database_page_size_raw == 1 {
        65_536
    } else {
        database_page_size_raw
    };

    let mut header = [0u8; 32];
    wal.read_exact(&mut header)
        .map_err(|_| ReadOnlyInspectionError::InvalidWalFile)?;
    let magic = read_be_u32(&header[0..4]);
    let little_endian = match magic {
        0x377f_0682 => true,
        0x377f_0683 => false,
        _ => return Err(ReadOnlyInspectionError::InvalidWalFile),
    };
    if read_be_u32(&header[4..8]) != 3_007_000 {
        return Err(ReadOnlyInspectionError::InvalidWalFile);
    }

    let wal_page_size = read_be_u32(&header[8..12]);
    if !(512..=65_536).contains(&wal_page_size)
        || !wal_page_size.is_power_of_two()
        || wal_page_size != database_page_size
        || wal_page_size % 8 != 0
    {
        return Err(ReadOnlyInspectionError::InvalidWalFile);
    }

    let (mut sum0, mut sum1) = checksum_words(&header[..24], little_endian, 0, 0);
    if read_be_u32(&header[24..28]) != sum0 || read_be_u32(&header[28..32]) != sum1 {
        return Err(ReadOnlyInspectionError::InvalidWalFile);
    }

    let salt1 = read_be_u32(&header[16..20]);
    let salt2 = read_be_u32(&header[20..24]);
    let frame_size = 24u64 + u64::from(wal_page_size);
    let remaining = wal_length - 32;
    if remaining % frame_size != 0 {
        // A partial trailing frame is ambiguous after a crash. Do not ask
        // SQLite to quietly discard it during a read-only observation.
        return Err(ReadOnlyInspectionError::InvalidWalFile);
    }

    let mut frame_header = [0u8; 24];
    let mut page = vec![0u8; wal_page_size as usize];
    let frame_count = remaining / frame_size;
    for _ in 0..frame_count {
        wal.read_exact(&mut frame_header)
            .map_err(|_| ReadOnlyInspectionError::InvalidWalFile)?;

        if read_be_u32(&frame_header[8..12]) != salt1 || read_be_u32(&frame_header[12..16]) != salt2
        {
            // Frames from an earlier WAL cycle may remain after a checkpoint.
            // SQLite stops at the first frame whose salts do not match.
            break;
        }
        if read_be_u32(&frame_header[0..4]) == 0 {
            return Err(ReadOnlyInspectionError::InvalidWalFile);
        }

        wal.read_exact(&mut page)
            .map_err(|_| ReadOnlyInspectionError::InvalidWalFile)?;
        (sum0, sum1) = checksum_words(&frame_header[..8], little_endian, sum0, sum1);
        (sum0, sum1) = checksum_words(&page, little_endian, sum0, sum1);
        if read_be_u32(&frame_header[16..20]) != sum0 || read_be_u32(&frame_header[20..24]) != sum1
        {
            return Err(ReadOnlyInspectionError::InvalidWalFile);
        }
    }
    Ok(())
}

fn inspect_inner(
    directory: &StateDirectory,
    lease: &WriterLeaseGuard,
    require_atime: bool,
) -> Result<ObservedStoreState, ReadOnlyInspectionError> {
    if !lease.belongs_to(directory) {
        return Err(ReadOnlyInspectionError::WriterLeaseRequired);
    }

    let directory_path = proc_fd_path(directory)?;
    let before = capture_snapshot(directory)?;
    let result = (|| {
        let mut scratch = InspectionScratchDirectory::create()?;
        let inspection_result = (|| {
            let database_path = scratch.path.join(DATABASE_FILE);
            let mut remaining = MAX_INSPECTION_SNAPSHOT_BYTES;
            let database_size = u64::try_from(before.database.metadata.size)
                .map_err(|_| ReadOnlyInspectionError::UnsafeStoreFile)?;
            if database_size > remaining {
                return Err(ReadOnlyInspectionError::SnapshotTooLarge);
            }
            remaining -= database_size;
            copy_snapshot_file_to_scratch(
                directory,
                DATABASE_FILE,
                &before.database,
                &database_path,
            )?;

            if let Some(wal) = &before.wal {
                let wal_size = u64::try_from(wal.metadata.size)
                    .map_err(|_| ReadOnlyInspectionError::UnsafeStoreFile)?;
                if wal_size > remaining {
                    return Err(ReadOnlyInspectionError::SnapshotTooLarge);
                }
                let wal_path = scratch.path.join(format!("{DATABASE_FILE}{WAL_SUFFIX}"));
                copy_snapshot_file_to_scratch(
                    directory,
                    &format!("{DATABASE_FILE}{WAL_SUFFIX}"),
                    wal,
                    &wal_path,
                )?;
                validate_wal_snapshot(&database_path, &wal_path)?;
            }

            let opened = Connection::open_with_flags(
                database_path,
                OpenFlags::SQLITE_OPEN_READ_ONLY
                    | OpenFlags::SQLITE_OPEN_NO_MUTEX
                    | OpenFlags::SQLITE_OPEN_NOFOLLOW,
            );
            match opened {
                Err(error) => Err(sqlite_failure("open read-only SQLite snapshot", error)),
                Ok(connection) => {
                    let observed = inspect_connection(&connection);
                    drop(connection);
                    observed
                }
            }
        })();

        // Do not report a successful observation (or a normal failure) while
        // the private snapshot may still contain credential-bearing state.
        scratch.cleanup()?;
        inspection_result
    })();

    let current_directory_path = proc_fd_path(directory)?;
    if current_directory_path != directory_path {
        return Err(ReadOnlyInspectionError::DirectoryPathMismatch);
    }
    let after = capture_snapshot(directory)?;
    if !snapshots_equal(&before, &after, require_atime) {
        return Err(ReadOnlyInspectionError::MetadataChanged);
    }
    result
}

fn inspect_connection(
    connection: &Connection,
) -> Result<ObservedStoreState, ReadOnlyInspectionError> {
    if !connection
        .is_readonly("main")
        .map_err(|error| sqlite_failure("sqlite3_db_readonly", error))?
    {
        return Err(ReadOnlyInspectionError::NotReadOnly);
    }

    // SQLite operates on a private tmpfs snapshot, so normal read-only WAL
    // locking is safe and any transient WAL-index writes stay out of the store.
    connection
        .pragma_update(None, "query_only", true)
        .map_err(|error| sqlite_failure("set PRAGMA query_only", error))?;
    let query_only: i64 = connection
        .query_row("PRAGMA query_only", [], |row| row.get(0))
        .map_err(|error| sqlite_failure("read PRAGMA query_only", error))?;
    if query_only != 1 {
        return Err(ReadOnlyInspectionError::NotReadOnly);
    }

    let journal_mode: String = connection
        .query_row("PRAGMA journal_mode", [], |row| row.get(0))
        .map_err(|error| sqlite_failure("read PRAGMA journal_mode", error))?;
    if !journal_mode.eq_ignore_ascii_case("wal") {
        return Err(ReadOnlyInspectionError::NonWalDatabase);
    }

    let sqlite_version: String = connection
        .query_row("SELECT sqlite_version()", [], |row| row.get(0))
        .map_err(|error| sqlite_failure("read sqlite_version", error))?;
    let schema_version: i64 = connection
        .query_row("PRAGMA schema_version", [], |row| row.get(0))
        .map_err(|error| sqlite_failure("read PRAGMA schema_version", error))?;
    let user_version: i64 = connection
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(|error| sqlite_failure("read PRAGMA user_version", error))?;
    let application_id: i64 = connection
        .query_row("PRAGMA application_id", [], |row| row.get(0))
        .map_err(|error| sqlite_failure("read PRAGMA application_id", error))?;

    let migration_table: Option<i64> = connection
        .query_row(
            "SELECT 1 FROM sqlite_master WHERE type='table' AND name='schema_migrations'",
            [],
            |row| row.get(0),
        )
        .optional()
        .map_err(|error| sqlite_failure("read schema_migrations table", error))?;
    if migration_table.is_none() {
        return Err(ReadOnlyInspectionError::MigrationTableMissing);
    }
    let migration_version: i64 = connection
        .query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
            [],
            |row| row.get(0),
        )
        .map_err(|error| sqlite_failure("read schema migration version", error))?;

    let mut integrity_statement = connection
        .prepare("PRAGMA integrity_check")
        .map_err(|error| sqlite_failure("prepare PRAGMA integrity_check", error))?;
    let integrity_rows = integrity_statement
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(|error| sqlite_failure("query PRAGMA integrity_check", error))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| sqlite_failure("read PRAGMA integrity_check rows", error))?;
    drop(integrity_statement);
    if integrity_rows.as_slice() != ["ok"] {
        return Err(ReadOnlyInspectionError::IntegrityFailure);
    }

    let mut foreign_key_statement = connection
        .prepare("PRAGMA foreign_key_check")
        .map_err(|error| sqlite_failure("prepare PRAGMA foreign_key_check", error))?;
    let mut foreign_key_rows = foreign_key_statement
        .query([])
        .map_err(|error| sqlite_failure("query PRAGMA foreign_key_check", error))?;
    let has_foreign_key_violation = foreign_key_rows
        .next()
        .map_err(|error| sqlite_failure("read PRAGMA foreign_key_check row", error))?
        .is_some();
    drop(foreign_key_rows);
    drop(foreign_key_statement);
    if has_foreign_key_violation {
        return Err(ReadOnlyInspectionError::IntegrityFailure);
    }

    Ok(ObservedStoreState {
        sqlite_version,
        journal_mode,
        schema_version,
        migration_version,
        user_version,
        application_id,
        integrity_verified: true,
        foreign_keys_verified: true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::writer_lease::{
        StateDirectory, WriterLeaseGuard, acquire_writer_lease, provision_lock_file,
    };
    use rusqlite::{Connection, OpenFlags};
    use std::fs::{self, File, OpenOptions};
    use std::io::{Seek, SeekFrom};
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    use std::path::PathBuf;
    use std::process::Command;
    use std::sync::atomic::{AtomicU64, Ordering};

    const CHILD_MODE: &str = "SYNTRAKEY_READONLY_INSPECTION_CHILD_MODE";
    const CHILD_DATABASE: &str = "SYNTRAKEY_READONLY_INSPECTION_CHILD_DATABASE";

    static NEXT_DIRECTORY: AtomicU64 = AtomicU64::new(1);

    struct TestStore {
        root: PathBuf,
        directory: StateDirectory,
    }

    impl TestStore {
        fn new() -> Self {
            let root = std::env::temp_dir().join(format!(
                "syntrakey-read-only-inspection-{}-{}",
                std::process::id(),
                NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&root).expect("create root");
            fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).expect("restrict root");
            let state_path = root.join("state");
            fs::create_dir(&state_path).expect("create state directory");
            fs::set_permissions(&state_path, fs::Permissions::from_mode(0o700))
                .expect("restrict state directory");
            let root_file = File::open(&root).expect("open root descriptor");
            let directory =
                StateDirectory::open(&root_file, "state").expect("open validated state directory");

            let database_path = state_path.join(DATABASE_FILE);
            OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(&database_path)
                .expect("create private database");
            let connection = Connection::open_with_flags(
                &database_path,
                OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
            )
            .expect("open fixture database");
            connection
                .execute_batch(
                    "PRAGMA journal_mode=WAL;
                     CREATE TABLE schema_migrations (
                         version INTEGER PRIMARY KEY NOT NULL
                     );
                     INSERT INTO schema_migrations(version) VALUES (4);
                     CREATE TABLE inspection_fixture (
                         value TEXT NOT NULL
                     );
                     INSERT INTO inspection_fixture(value) VALUES ('read-only');",
                )
                .expect("initialize fixture");
            connection.close().expect("close fixture database");
            provision_lock_file(&directory).expect("provision writer lock");

            Self { root, directory }
        }

        fn lease(&self) -> WriterLeaseGuard {
            acquire_writer_lease(&self.directory).expect("acquire writer lease")
        }

        fn database_path(&self) -> PathBuf {
            self.state_path().join(DATABASE_FILE)
        }

        fn state_path(&self) -> PathBuf {
            self.root.join("state")
        }
    }

    impl Drop for TestStore {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    #[test]
    fn child_process_probe() {
        let Ok(mode) = std::env::var(CHILD_MODE) else {
            return;
        };
        assert_eq!(mode, "crash-after-wal-commit");
        let database = std::env::var(CHILD_DATABASE).expect("database path");
        let connection = Connection::open_with_flags(
            database,
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )
        .expect("open existing database in child");
        connection
            .pragma_update(None, "user_version", 7i64)
            .expect("write committed WAL user_version");
        connection
            .execute(
                "INSERT INTO inspection_fixture(value) VALUES (?1)",
                ["committed-in-wal"],
            )
            .expect("commit fixture row into WAL");
        // Deliberately bypass Rust destructors and SQLite close/checkpoint so
        // the parent observes crash-left WAL and SHM files.
        std::process::exit(0);
    }

    fn crash_after_wal_commit(database: &Path) {
        let output = Command::new(std::env::current_exe().expect("test executable"))
            .arg("--exact")
            .arg("read_only_inspection::tests::child_process_probe")
            .arg("--nocapture")
            .env(CHILD_MODE, "crash-after-wal-commit")
            .env(CHILD_DATABASE, database)
            .output()
            .expect("run crash-writer child");
        assert!(
            output.status.success(),
            "child stdout: {}\nchild stderr: {}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }

    #[test]
    fn scratch_workspace_is_removed_by_explicit_cleanup() {
        let mut scratch = InspectionScratchDirectory::create().expect("create scratch workspace");
        let scratch_path = scratch.path.clone();
        let secret_path = scratch_path.join("fixture");
        fs::write(&secret_path, b"private fixture bytes").expect("write scratch fixture");

        scratch.cleanup().expect("remove scratch workspace");
        assert!(!scratch_path.exists(), "scratch workspace must be removed");
        scratch.cleanup().expect("cleanup must be idempotent");
    }

    #[test]
    fn scratch_workspace_drop_is_a_cleanup_fallback() {
        let scratch = InspectionScratchDirectory::create().expect("create scratch workspace");
        let scratch_path = scratch.path.clone();
        fs::write(scratch_path.join("fixture"), b"private fixture bytes")
            .expect("write scratch fixture");
        drop(scratch);

        assert!(!scratch_path.exists(), "drop must attempt scratch cleanup");
    }

    #[test]
    fn resolved_database_directory_path_matches_retained_descriptor() {
        let store = TestStore::new();
        let resolved = proc_fd_path(&store.directory).expect("resolve retained directory");
        let expected = fs::canonicalize(store.state_path()).expect("canonicalize state directory");
        assert_eq!(resolved, expected);
        validate_directory_path(&store.directory, &resolved)
            .expect("resolved path must identify retained directory");
        assert_eq!(
            validate_directory_path(&store.directory, &store.root),
            Err(ReadOnlyInspectionError::DirectoryPathMismatch)
        );
    }

    #[test]
    fn mountinfo_parser_selects_the_most_specific_noatime_mount() {
        let mountinfo = concat!(
            "36 25 0:32 / / rw,relatime - ext4 /dev/root rw\n",
            "41 36 0:45 / /var/lib/syntra\\040state rw,noatime - ext4 /dev/data rw\n",
        );
        assert_eq!(
            mount_has_noatime(Path::new("/var/lib/syntra state/rp"), mountinfo),
            Some(true)
        );
        assert_eq!(
            mount_has_noatime(Path::new("/var/lib/other"), mountinfo),
            Some(false)
        );
    }

    #[test]
    fn mountinfo_parser_rejects_ambiguous_stacked_mounts() {
        let mountinfo = concat!(
            "36 25 0:32 / /var/lib/data rw,noatime - ext4 /dev/a rw\n",
            "41 36 0:33 / /var/lib/data rw,relatime - ext4 /dev/b rw\n",
        );
        assert_eq!(
            mount_has_noatime(Path::new("/var/lib/data/store"), mountinfo),
            None
        );
    }

    #[test]
    fn inspection_requires_the_matching_lease_and_noatime_mount() {
        let store = TestStore::new();
        let lease = store.lease();
        let other = TestStore::new();
        assert_eq!(
            inspect_read_only(&other.directory, &lease),
            Err(ReadOnlyInspectionError::WriterLeaseRequired)
        );

        // The actual runner mount decides whether production inspection is available.
        let result = inspect_read_only(&store.directory, &lease);
        if let Err(error) = result {
            assert_eq!(error, ReadOnlyInspectionError::AtimePolicyUnavailable);
        }
    }

    #[test]
    fn read_only_inspection_preserves_database_and_sidecar_metadata() {
        let store = TestStore::new();
        let lease = store.lease();
        let before = capture_snapshot(&store.directory).expect("capture before");
        let observed = inspect_inner(&store.directory, &lease, true)
            .expect("inspect through the private read-only SQLite snapshot");
        let after = capture_snapshot(&store.directory).expect("capture after");

        assert_eq!(observed.journal_mode.to_ascii_lowercase(), "wal");
        assert_eq!(observed.migration_version, 4);
        assert!(observed.integrity_verified);
        assert!(observed.foreign_keys_verified);
        assert!(snapshots_equal(&before, &after, true));
        assert_eq!(
            before.shm, None,
            "inspection must not create a source -shm file"
        );
    }

    #[test]
    fn crash_left_committed_wal_is_visible_without_mutating_sidecars() {
        let store = TestStore::new();
        crash_after_wal_commit(&store.database_path());
        for suffix in [WAL_SUFFIX, SHM_SUFFIX] {
            let sidecar = store.state_path().join(format!("{DATABASE_FILE}{suffix}"));
            fs::set_permissions(&sidecar, fs::Permissions::from_mode(0o600))
                .expect("restrict crash-left sidecar");
        }

        let lease = store.lease();
        let before = capture_snapshot(&store.directory).expect("capture crash-left WAL");
        assert!(before.wal.is_some(), "crash must leave the committed WAL");
        assert!(before.shm.is_some(), "crash must leave the WAL index file");

        let observed = inspect_inner(&store.directory, &lease, true)
            .expect("read committed WAL through private read-only SQLite snapshot");
        let after = capture_snapshot(&store.directory).expect("capture WAL after inspection");

        assert_eq!(observed.journal_mode.to_ascii_lowercase(), "wal");
        assert_eq!(observed.user_version, 7);
        assert_eq!(before.wal, after.wal, "WAL contents and metadata unchanged");
        assert_eq!(before.shm, after.shm, "SHM contents and metadata unchanged");
        assert!(snapshots_equal(&before, &after, true));
    }

    #[test]
    fn corrupted_wal_frame_checksum_fails_closed_without_mutating_source() {
        let store = TestStore::new();
        crash_after_wal_commit(&store.database_path());

        for suffix in [WAL_SUFFIX, SHM_SUFFIX] {
            let sidecar = store.state_path().join(format!("{DATABASE_FILE}{suffix}"));
            fs::set_permissions(&sidecar, fs::Permissions::from_mode(0o600))
                .expect("restrict crash-left sidecar");
        }
        let wal_path = store
            .state_path()
            .join(format!("{DATABASE_FILE}{WAL_SUFFIX}"));
        let mut wal = OpenOptions::new()
            .write(true)
            .open(&wal_path)
            .expect("open crash-left WAL for corruption fixture");
        wal.seek(SeekFrom::Start(32 + 24 + 32))
            .expect("seek into first WAL frame page data");
        wal.write_all(&[0xa5]).expect("corrupt WAL frame payload");
        wal.sync_all().expect("sync corrupted WAL fixture");
        drop(wal);

        let lease = store.lease();
        let before = capture_snapshot(&store.directory).expect("capture corrupted WAL");
        assert!(before.wal.is_some(), "fixture must retain a WAL");
        assert_eq!(
            inspect_inner(&store.directory, &lease, true),
            Err(ReadOnlyInspectionError::InvalidWalFile)
        );
        let after =
            capture_snapshot(&store.directory).expect("capture WAL after failed inspection");
        assert!(snapshots_equal(&before, &after, true));
    }

    #[test]
    fn existing_shm_and_wal_sidecars_are_preserved() {
        let store = TestStore::new();
        let state_path = store.state_path();
        fs::write(
            state_path.join(format!("{DATABASE_FILE}{WAL_SUFFIX}")),
            b"invalid fixture",
        )
        .expect("create WAL sidecar fixture");
        fs::set_permissions(
            state_path.join(format!("{DATABASE_FILE}{WAL_SUFFIX}")),
            fs::Permissions::from_mode(0o600),
        )
        .expect("restrict WAL sidecar");
        fs::write(
            state_path.join(format!("{DATABASE_FILE}{SHM_SUFFIX}")),
            b"existing shared memory fixture",
        )
        .expect("create SHM sidecar fixture");
        fs::set_permissions(
            state_path.join(format!("{DATABASE_FILE}{SHM_SUFFIX}")),
            fs::Permissions::from_mode(0o600),
        )
        .expect("restrict SHM sidecar");
        let lease = store.lease();
        let before =
            capture_snapshot(&store.directory).expect("capture sidecars before inspection");
        let result = inspect_inner(&store.directory, &lease, true);
        assert_eq!(
            result,
            Err(ReadOnlyInspectionError::InvalidWalFile),
            "a malformed WAL must fail closed before SQLite can ignore it"
        );
        let after = capture_snapshot(&store.directory).expect("capture sidecars after inspection");
        assert!(
            snapshots_equal(&before, &after, true),
            "inspection must not alter sidecar content or metadata"
        );
    }

    #[test]
    fn rollback_journal_fails_closed_without_opening_sqlite() {
        let store = TestStore::new();
        let state_path = store.state_path();
        let journal_path = state_path.join(format!("{DATABASE_FILE}{JOURNAL_SUFFIX}"));
        fs::write(&journal_path, b"journal").expect("create rollback journal");
        fs::set_permissions(&journal_path, fs::Permissions::from_mode(0o600))
            .expect("restrict rollback journal");
        let lease = store.lease();
        let journal_name = format!("{DATABASE_FILE}{JOURNAL_SUFFIX}");
        let before = MetadataSnapshot::from_stat(
            &statat(
                store.directory.directory_fd(),
                &journal_name,
                AtFlags::SYMLINK_NOFOLLOW,
            )
            .expect("stat journal"),
        );
        assert_eq!(
            inspect_inner(&store.directory, &lease, false),
            Err(ReadOnlyInspectionError::RollbackJournalPresent)
        );
        let after = MetadataSnapshot::from_stat(
            &statat(
                store.directory.directory_fd(),
                &journal_name,
                AtFlags::SYMLINK_NOFOLLOW,
            )
            .expect("stat journal after"),
        );
        assert_eq!(before, after);
    }
}
