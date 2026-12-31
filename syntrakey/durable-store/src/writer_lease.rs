//! Private Linux writer-lease prototype for the SyntraKey durable store.
//!
//! This module does not integrate with DurableStore or a coordinator yet.
//! Callers must first obtain a trusted directory file descriptor; this module
//! opens the state directory beneath that descriptor, provisions the stable
//! lock entry only through the explicit provisioning function, and acquires
//! only an already-existing lock inode.

use std::error::Error;
use std::fmt::{Display, Formatter};
use std::os::fd::{AsFd, OwnedFd};

use rustix::fs::{
    AtFlags, FileType, FlockOperation, Mode, OFlags, ResolveFlags, flock, fstat, fsync, openat,
    openat2, statat,
};
use rustix::io::Errno;
use rustix::process::geteuid;

const LOCK_FILE_NAME: &str = ".syntrakey.writer.lock";
const STATE_DIRECTORY_MODE: u32 = 0o700;
const LOCK_FILE_MODE: u32 = 0o600;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct FileIdentity {
    device: u64,
    inode: u64,
}

/// An already-open, validated service-owned state directory.
///
/// The root descriptor passed to this constructor must itself be trusted and
/// must refer to a directory. The relative path is resolved beneath it.
pub(crate) struct StateDirectory {
    fd: OwnedFd,
    identity: FileIdentity,
}

impl StateDirectory {
    pub(crate) fn directory_fd(&self) -> &OwnedFd {
        &self.fd
    }

    pub(crate) fn open(
        trusted_root: &impl AsFd,
        relative_path: &str,
    ) -> Result<Self, WriterLeaseError> {
        let components = validate_relative_path(relative_path)?;
        let root_stat = fstat(trusted_root).map_err(WriterLeaseError::Io)?;
        if FileType::from_raw_mode(root_stat.st_mode) != FileType::Directory {
            return Err(WriterLeaseError::UnsafeRootDirectory);
        }
        validate_path_directory(&root_stat)?;

        let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC | OFlags::NOFOLLOW;
        let mut current = None;
        for component in &components {
            let next = match current.as_ref() {
                Some(parent) => open_directory_component(parent, component, flags),
                None => open_directory_component(trusted_root, component, flags),
            }
            .map_err(|error| {
                if error == Errno::NOENT {
                    WriterLeaseError::StateDirectoryNotFound
                } else {
                    WriterLeaseError::Io(error)
                }
            })?;
            let stat = fstat(&next).map_err(WriterLeaseError::Io)?;
            validate_path_directory(&stat)?;
            current = Some(next);
        }

        let fd = current.ok_or(WriterLeaseError::InvalidRelativePath)?;
        let stat = fstat(&fd).map_err(WriterLeaseError::Io)?;
        validate_state_directory(&stat)?;
        Ok(Self {
            fd,
            identity: identity(&stat),
        })
    }
}

/// A non-cloneable guard. Dropping its sole OwnedFd releases the flock.
///
/// Do not fork while a guard is alive. CLOEXEC prevents exec inheritance, but
/// fork duplicates the descriptor and the open-file description.
pub(crate) struct WriterLeaseGuard {
    _lock_file: OwnedFd,
    directory_identity: FileIdentity,
}

impl WriterLeaseGuard {
    pub(crate) fn belongs_to(&self, directory: &StateDirectory) -> bool {
        self.directory_identity == directory.identity
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum WriterLeaseError {
    InvalidRelativePath,
    UnsafeRootDirectory,
    UnsafePathDirectory,
    StateDirectoryNotFound,
    UnsafeStateDirectory,
    ProvisioningRequired,
    LockFileAlreadyExists,
    UnsafeLockFile,
    LockFileReplaced,
    WriterBusy,
    Io(Errno),
}

impl Display for WriterLeaseError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidRelativePath => {
                formatter.write_str("state directory path is not a safe relative path")
            }
            Self::UnsafeRootDirectory => {
                formatter.write_str("trusted root descriptor is not a directory")
            }
            Self::UnsafePathDirectory => formatter.write_str(
                "path directory must be owned by root or the service UID and not group/other writable",
            ),
            Self::StateDirectoryNotFound => formatter.write_str("state directory does not exist"),
            Self::UnsafeStateDirectory => {
                formatter.write_str("state directory owner or permissions are unsafe")
            }
            Self::ProvisioningRequired => formatter
                .write_str("writer lock file must be provisioned by an explicit maintenance step"),
            Self::LockFileAlreadyExists => {
                formatter.write_str("writer lock file already exists; it will not be replaced")
            }
            Self::UnsafeLockFile => formatter.write_str(
                "writer lock file type, owner, mode, link count, size, or device is unsafe",
            ),
            Self::LockFileReplaced => {
                formatter.write_str("writer lock directory entry changed during acquisition")
            }
            Self::WriterBusy => {
                formatter.write_str("another process currently owns the writer lease")
            }
            Self::Io(error) => write!(
                formatter,
                "writer lease system call failed with errno {}",
                error.raw_os_error()
            ),
        }
    }
}

impl Error for WriterLeaseError {}

/// Create the stable lock inode during installation or an explicit
/// stopped-service maintenance/upgrade step.
///
/// This function never modifies an existing entry. If validation or fsync
/// fails after creation, the entry is left in place and the caller must stop
/// and use explicit maintenance; there is no automatic delete/repair path.
pub(crate) fn provision_lock_file(directory: &StateDirectory) -> Result<(), WriterLeaseError> {
    let flags = OFlags::RDWR | OFlags::CREATE | OFlags::EXCL | OFlags::CLOEXEC | OFlags::NOFOLLOW;
    let mode = Mode::RUSR | Mode::WUSR;
    let fd = match openat2(
        &directory.fd,
        LOCK_FILE_NAME,
        flags,
        mode,
        ResolveFlags::BENEATH | ResolveFlags::NO_SYMLINKS | ResolveFlags::NO_MAGICLINKS,
    ) {
        Ok(fd) => fd,
        Err(Errno::NOSYS) => {
            openat(&directory.fd, LOCK_FILE_NAME, flags, mode).map_err(map_provision_error)?
        }
        Err(error) => return Err(map_provision_error(error)),
    };

    let stat = fstat(&fd).map_err(WriterLeaseError::Io)?;
    let file_identity = validate_lock_file(&stat, directory.identity)?;
    let entry_stat = statat(&directory.fd, LOCK_FILE_NAME, AtFlags::SYMLINK_NOFOLLOW)
        .map_err(WriterLeaseError::Io)?;
    if identity(&entry_stat) != file_identity
        || FileType::from_raw_mode(entry_stat.st_mode) != FileType::RegularFile
    {
        return Err(WriterLeaseError::LockFileReplaced);
    }

    fsync(&fd).map_err(WriterLeaseError::Io)?;
    fsync(&directory.fd).map_err(WriterLeaseError::Io)?;
    Ok(())
}

/// Acquire the whole-lifecycle exclusive writer lease.
///
/// Runtime acquisition does not create, truncate, chmod, repair, unlink, or
/// replace the lock entry. O_NOATIME avoids updating the lock file's atime;
/// failure to obtain that behavior is fail-closed.
pub(crate) fn acquire_writer_lease(
    directory: &StateDirectory,
) -> Result<WriterLeaseGuard, WriterLeaseError> {
    let before =
        statat(&directory.fd, LOCK_FILE_NAME, AtFlags::SYMLINK_NOFOLLOW).map_err(|error| {
            if error == Errno::NOENT {
                WriterLeaseError::ProvisioningRequired
            } else {
                WriterLeaseError::Io(error)
            }
        })?;
    let expected_identity = validate_lock_file(&before, directory.identity)?;

    let flags = OFlags::RDWR | OFlags::CLOEXEC | OFlags::NOFOLLOW | OFlags::NOATIME;
    let fd = open_existing_lock_file(&directory.fd, flags).map_err(|error| {
        if error == Errno::NOENT {
            WriterLeaseError::ProvisioningRequired
        } else {
            WriterLeaseError::Io(error)
        }
    })?;
    let opened = fstat(&fd).map_err(WriterLeaseError::Io)?;
    let opened_identity = validate_lock_file(&opened, directory.identity)?;
    if opened_identity != expected_identity {
        return Err(WriterLeaseError::LockFileReplaced);
    }

    match flock(&fd, FlockOperation::NonBlockingLockExclusive) {
        Ok(()) => {}
        Err(error) if error == Errno::WOULDBLOCK => {
            return Err(WriterLeaseError::WriterBusy);
        }
        Err(error) => return Err(WriterLeaseError::Io(error)),
    }

    // Re-check the name after acquiring the lock. If the entry was replaced
    // during open/lock, dropping this fd releases the old inode's lock.
    let after = statat(&directory.fd, LOCK_FILE_NAME, AtFlags::SYMLINK_NOFOLLOW)
        .map_err(|_| WriterLeaseError::LockFileReplaced)?;
    let after_identity = validate_lock_file(&after, directory.identity)
        .map_err(|_| WriterLeaseError::LockFileReplaced)?;
    if after_identity != opened_identity {
        return Err(WriterLeaseError::LockFileReplaced);
    }

    Ok(WriterLeaseGuard {
        _lock_file: fd,
        directory_identity: directory.identity,
    })
}

fn validate_relative_path(path: &str) -> Result<Vec<&str>, WriterLeaseError> {
    if path.is_empty() || path.starts_with('/') || path.contains('\0') {
        return Err(WriterLeaseError::InvalidRelativePath);
    }
    let components: Vec<&str> = path.split('/').collect();
    if components
        .iter()
        .any(|component| component.is_empty() || *component == "." || *component == "..")
    {
        return Err(WriterLeaseError::InvalidRelativePath);
    }
    Ok(components)
}

fn open_directory_component(
    parent: &impl AsFd,
    component: &str,
    flags: OFlags,
) -> Result<OwnedFd, Errno> {
    match openat2(
        parent,
        component,
        flags,
        Mode::empty(),
        ResolveFlags::BENEATH | ResolveFlags::NO_SYMLINKS | ResolveFlags::NO_MAGICLINKS,
    ) {
        Ok(fd) => Ok(fd),
        // The component is a single validated name and O_NOFOLLOW is also
        // set on openat, so the fallback cannot traverse a symlink.
        Err(Errno::NOSYS) => openat(parent, component, flags, Mode::empty()),
        Err(error) => Err(error),
    }
}

fn open_existing_lock_file(directory: &impl AsFd, flags: OFlags) -> Result<OwnedFd, Errno> {
    match openat2(
        directory,
        LOCK_FILE_NAME,
        flags,
        Mode::empty(),
        ResolveFlags::BENEATH | ResolveFlags::NO_SYMLINKS | ResolveFlags::NO_MAGICLINKS,
    ) {
        Ok(fd) => Ok(fd),
        Err(Errno::NOSYS) => openat(directory, LOCK_FILE_NAME, flags, Mode::empty()),
        Err(error) => Err(error),
    }
}

fn map_provision_error(error: Errno) -> WriterLeaseError {
    if error == Errno::EXIST {
        WriterLeaseError::LockFileAlreadyExists
    } else {
        WriterLeaseError::Io(error)
    }
}

fn validate_path_directory(stat: &rustix::fs::Stat) -> Result<(), WriterLeaseError> {
    let mode = Mode::from_raw_mode(stat.st_mode);
    let owner = stat.st_uid;
    if FileType::from_raw_mode(stat.st_mode) != FileType::Directory
        || (owner != 0 && owner != geteuid().as_raw())
        || mode.as_raw_mode() & 0o022 != 0
    {
        return Err(WriterLeaseError::UnsafePathDirectory);
    }
    Ok(())
}

fn validate_state_directory(stat: &rustix::fs::Stat) -> Result<(), WriterLeaseError> {
    let mode = Mode::from_raw_mode(stat.st_mode);
    if FileType::from_raw_mode(stat.st_mode) != FileType::Directory
        || stat.st_uid != geteuid().as_raw()
        || mode.as_raw_mode() != STATE_DIRECTORY_MODE
    {
        return Err(WriterLeaseError::UnsafeStateDirectory);
    }
    Ok(())
}

fn validate_lock_file(
    stat: &rustix::fs::Stat,
    directory_identity: FileIdentity,
) -> Result<FileIdentity, WriterLeaseError> {
    let mode = Mode::from_raw_mode(stat.st_mode);
    let file_identity = identity(stat);
    if FileType::from_raw_mode(stat.st_mode) != FileType::RegularFile
        || stat.st_uid != geteuid().as_raw()
        || stat.st_nlink != 1
        || stat.st_size != 0
        || stat.st_dev != directory_identity.device
        || mode.as_raw_mode() != LOCK_FILE_MODE
    {
        return Err(WriterLeaseError::UnsafeLockFile);
    }
    Ok(file_identity)
}

fn identity(stat: &rustix::fs::Stat) -> FileIdentity {
    FileIdentity {
        device: stat.st_dev,
        inode: stat.st_ino,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::{self, File};
    use std::os::unix::fs::{PermissionsExt, symlink};
    use std::path::{Path, PathBuf};
    use std::process::{Child, Command};
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::thread;
    use std::time::{Duration, Instant};

    static NEXT_DIRECTORY: AtomicU64 = AtomicU64::new(1);
    const CHILD_MODE: &str = "SYNTRAKEY_WRITER_LEASE_CHILD_MODE";
    const CHILD_ROOT: &str = "SYNTRAKEY_WRITER_LEASE_CHILD_ROOT";
    const CHILD_READY: &str = "SYNTRAKEY_WRITER_LEASE_CHILD_READY";

    struct TestDirectory {
        path: PathBuf,
        state: StateDirectory,
    }

    impl TestDirectory {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "syntrakey-writer-lease-{}-{}",
                std::process::id(),
                NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).expect("create temporary root");
            fs::set_permissions(&path, fs::Permissions::from_mode(0o700))
                .expect("restrict temporary root");
            let state_path = path.join("state");
            fs::create_dir(&state_path).expect("create state directory");
            fs::set_permissions(&state_path, fs::Permissions::from_mode(0o700))
                .expect("restrict state directory");
            let root = File::open(&path).expect("open trusted test root");
            let state = StateDirectory::open(&root, "state").expect("open state directory");
            Self { path, state }
        }

        fn state_path(&self) -> PathBuf {
            self.path.join("state")
        }
    }

    impl Drop for TestDirectory {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    fn provision(directory: &TestDirectory) {
        provision_lock_file(&directory.state).expect("provision writer lock");
    }

    fn child_process(directory: &TestDirectory, mode: &str, ready: Option<&Path>) -> Child {
        let mut command = Command::new(std::env::current_exe().expect("test executable"));
        command
            .arg("--exact")
            .arg("writer_lease::tests::child_process_lock_probe")
            .arg("--nocapture")
            .env(CHILD_MODE, mode)
            .env(CHILD_ROOT, &directory.path);
        if let Some(ready) = ready {
            command.env(CHILD_READY, ready);
        }
        command.spawn().expect("spawn lock-probe child")
    }

    #[test]
    fn child_process_lock_probe() {
        let Ok(mode) = std::env::var(CHILD_MODE) else {
            return;
        };
        let root_path = std::env::var(CHILD_ROOT).expect("child root");
        let root = File::open(root_path).expect("open child root");
        let state = StateDirectory::open(&root, "state").expect("open child state directory");

        match mode.as_str() {
            "busy" => {
                assert!(matches!(
                    acquire_writer_lease(&state),
                    Err(WriterLeaseError::WriterBusy)
                ));
            }
            "hold" => {
                let _guard = acquire_writer_lease(&state).expect("child acquire writer lease");
                let ready = std::env::var(CHILD_READY).expect("child ready file");
                fs::write(ready, b"ready").expect("signal lock acquired");
                loop {
                    thread::sleep(Duration::from_secs(60));
                }
            }
            _ => panic!("unknown child mode"),
        }
    }

    #[test]
    fn missing_lock_file_requires_explicit_provisioning() {
        let directory = TestDirectory::new();
        assert!(matches!(
            acquire_writer_lease(&directory.state),
            Err(WriterLeaseError::ProvisioningRequired)
        ));
        assert!(!directory.state_path().join(LOCK_FILE_NAME).exists());
    }

    #[test]
    fn provisioning_is_exclusive_and_never_replaces_an_existing_file() {
        let directory = TestDirectory::new();
        provision(&directory);
        let lock_path = directory.state_path().join(LOCK_FILE_NAME);
        let original = fs::read(&lock_path).expect("read empty lock file");
        assert!(original.is_empty());
        assert!(matches!(
            provision_lock_file(&directory.state),
            Err(WriterLeaseError::LockFileAlreadyExists)
        ));
        assert_eq!(
            fs::read(&lock_path).expect("read lock after second provision"),
            original
        );
    }

    #[test]
    fn lease_is_exclusive_and_drop_releases_it() {
        let directory = TestDirectory::new();
        provision(&directory);
        let first = acquire_writer_lease(&directory.state).expect("first lease");
        assert!(matches!(
            acquire_writer_lease(&directory.state),
            Err(WriterLeaseError::WriterBusy)
        ));
        drop(first);
        let second = acquire_writer_lease(&directory.state).expect("lease after drop");
        drop(second);
    }

    #[test]
    fn independent_process_cannot_acquire_held_lease() {
        let directory = TestDirectory::new();
        provision(&directory);
        let _guard = acquire_writer_lease(&directory.state).expect("parent lease");
        let child = child_process(&directory, "busy", None);
        let output = child.wait_with_output().expect("wait for child");
        assert!(
            output.status.success(),
            "child output: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    #[test]
    fn process_death_releases_lease_without_stale_pid_cleanup() {
        let directory = TestDirectory::new();
        provision(&directory);
        let ready = directory.path.join("child-ready");
        let mut child = child_process(&directory, "hold", Some(&ready));
        let deadline = Instant::now() + Duration::from_secs(5);
        while !ready.exists() && Instant::now() < deadline {
            if child.try_wait().expect("check child state").is_some() {
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }

        let child_acquired = ready.exists();
        let parent_observed_busy = matches!(
            acquire_writer_lease(&directory.state),
            Err(WriterLeaseError::WriterBusy)
        );
        let _ = child.kill();
        let _ = child.wait();
        assert!(
            child_acquired,
            "child did not signal successful lock acquisition"
        );
        assert!(
            parent_observed_busy,
            "parent did not observe the child's lease"
        );
        let after_death = acquire_writer_lease(&directory.state)
            .expect("kernel releases lease when the last child descriptor closes");
        drop(after_death);
    }

    #[test]
    fn symlinked_lock_entry_is_rejected() {
        let directory = TestDirectory::new();
        provision(&directory);
        let lock_path = directory.state_path().join(LOCK_FILE_NAME);
        fs::remove_file(&lock_path).expect("remove fixture lock");
        let target = directory.path.join("target");
        fs::write(&target, b"").expect("create symlink target");
        fs::set_permissions(&target, fs::Permissions::from_mode(0o600))
            .expect("restrict symlink target");
        symlink(target, &lock_path).expect("create lock symlink");
        assert!(matches!(
            acquire_writer_lease(&directory.state),
            Err(WriterLeaseError::UnsafeLockFile | WriterLeaseError::Io(_))
        ));
    }

    #[test]
    fn hard_linked_lock_entry_is_rejected() {
        let directory = TestDirectory::new();
        let target = directory.path.join("target");
        File::create(&target).expect("create hard-link target");
        fs::set_permissions(&target, fs::Permissions::from_mode(0o600))
            .expect("restrict hard-link target");
        fs::hard_link(&target, directory.state_path().join(LOCK_FILE_NAME))
            .expect("create hard-linked lock entry");
        assert!(matches!(
            acquire_writer_lease(&directory.state),
            Err(WriterLeaseError::UnsafeLockFile)
        ));
    }

    #[test]
    fn permissive_lock_file_mode_is_rejected_without_repair() {
        let directory = TestDirectory::new();
        provision(&directory);
        let lock_path = directory.state_path().join(LOCK_FILE_NAME);
        fs::set_permissions(&lock_path, fs::Permissions::from_mode(0o644))
            .expect("make fixture lock permissive");
        assert!(matches!(
            acquire_writer_lease(&directory.state),
            Err(WriterLeaseError::UnsafeLockFile)
        ));
        assert_eq!(
            fs::metadata(&lock_path)
                .expect("inspect lock metadata")
                .permissions()
                .mode()
                & 0o777,
            0o644
        );
    }

    #[test]
    fn symlinked_state_directory_is_rejected() {
        let root_path = std::env::temp_dir().join(format!(
            "syntrakey-writer-lease-root-{}-{}",
            std::process::id(),
            NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root_path).expect("create root");
        fs::set_permissions(&root_path, fs::Permissions::from_mode(0o700)).expect("restrict root");
        let target_path = root_path.join("target");
        fs::create_dir(&target_path).expect("create target state");
        fs::set_permissions(&target_path, fs::Permissions::from_mode(0o700))
            .expect("restrict target state");
        symlink(&target_path, root_path.join("link")).expect("create state symlink");
        let root = File::open(&root_path).expect("open root descriptor");
        assert!(matches!(
            StateDirectory::open(&root, "link"),
            Err(WriterLeaseError::Io(_) | WriterLeaseError::UnsafeStateDirectory)
        ));
        fs::remove_dir_all(root_path).expect("remove test root");
    }

    #[test]
    fn invalid_relative_state_directory_paths_are_rejected() {
        let directory = TestDirectory::new();
        let root = File::open(&directory.path).expect("open root");
        for path in [
            "",
            "/state",
            "../state",
            "state/../state",
            "./state",
            "state//child",
        ] {
            assert!(matches!(
                StateDirectory::open(&root, path),
                Err(WriterLeaseError::InvalidRelativePath)
            ));
        }
    }

    #[test]
    fn trusted_root_must_not_be_group_or_other_writable() {
        let directory = TestDirectory::new();
        fs::set_permissions(&directory.path, fs::Permissions::from_mode(0o720))
            .expect("make trusted root group-writable");
        let root = File::open(&directory.path).expect("open root");
        assert!(matches!(
            StateDirectory::open(&root, "state"),
            Err(WriterLeaseError::UnsafePathDirectory)
        ));
    }

    #[test]
    fn intermediate_path_components_must_not_be_group_or_other_writable() {
        let directory = TestDirectory::new();
        let parent_path = directory.path.join("parent");
        fs::create_dir(&parent_path).expect("create intermediate directory");
        fs::set_permissions(&parent_path, fs::Permissions::from_mode(0o770))
            .expect("make intermediate directory group-writable");
        let state_path = parent_path.join("state");
        fs::create_dir(&state_path).expect("create state directory");
        fs::set_permissions(&state_path, fs::Permissions::from_mode(0o700))
            .expect("restrict state directory");
        let root = File::open(&directory.path).expect("open trusted root");

        assert!(matches!(
            StateDirectory::open(&root, "parent/state"),
            Err(WriterLeaseError::UnsafePathDirectory)
        ));
    }

    #[test]
    fn state_directory_must_be_private_and_owned_by_the_effective_uid() {
        let directory = TestDirectory::new();
        let state_path = directory.state_path();
        fs::set_permissions(&state_path, fs::Permissions::from_mode(0o750))
            .expect("relax state permissions");
        let root = File::open(&directory.path).expect("open trusted root");
        assert!(matches!(
            StateDirectory::open(&root, "state"),
            Err(WriterLeaseError::UnsafeStateDirectory)
        ));
    }

    #[test]
    fn lock_acquisition_does_not_update_lock_file_timestamps() {
        let directory = TestDirectory::new();
        provision(&directory);
        let before = statat(
            &directory.state.fd,
            LOCK_FILE_NAME,
            AtFlags::SYMLINK_NOFOLLOW,
        )
        .expect("stat lock before acquisition");
        let guard = acquire_writer_lease(&directory.state).expect("acquire writer lease");
        drop(guard);
        let after = statat(
            &directory.state.fd,
            LOCK_FILE_NAME,
            AtFlags::SYMLINK_NOFOLLOW,
        )
        .expect("stat lock after acquisition");

        assert_eq!(before.st_atime, after.st_atime);
        assert_eq!(before.st_atime_nsec, after.st_atime_nsec);
        assert_eq!(before.st_mtime, after.st_mtime);
        assert_eq!(before.st_mtime_nsec, after.st_mtime_nsec);
        assert_eq!(before.st_ctime, after.st_ctime);
        assert_eq!(before.st_ctime_nsec, after.st_ctime_nsec);
    }
}
