//! Isolated durable storage primitives for Guardian Phase B Slice C.
//!
//! This crate is a host-service component, not a dependency of Guardian's
//! existing read-only reviewer. It contains no WebAuthn, grant issuance,
//! adapter, GitHub, filesystem, process, or model-provider side effects.

#![forbid(unsafe_code)]

use std::ffi::OsString;
use std::fmt;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use nix::unistd::Uid;
use ring::digest::{Context, SHA256, digest};
use rusqlite::backup::{Backup, StepResult};
use rusqlite::{Connection, OpenFlags, Transaction, TransactionBehavior, params};

const APPLICATION_ID: i64 = 0x5347_4153; // "SGAS"
const SCHEMA_VERSION: i64 = 1;
const DATABASE_FILE: &str = "guardian-auth.sqlite3";
const MAX_IDENTIFIER_BYTES: usize = 256;
const MAX_EVIDENCE_EVENTS: u64 = 100_000;
const MAX_BUSY_TIMEOUT: Duration = Duration::from_secs(2);
const DEFAULT_BUSY_TIMEOUT: Duration = Duration::from_secs(2);
const MAX_SNAPSHOT_BYTES: u64 = 256 * 1024 * 1024;
const BACKUP_PAGES_PER_STEP: i32 = 64;
const MIN_SQLITE_PAGE_SIZE_BYTES: u64 = 512;
// 64 pages per step at SQLite's 512-byte minimum page size. This is the
// maximum number of steps needed to cover the full advertised byte ceiling.
const MAX_BACKUP_STEPS: usize =
    MAX_SNAPSHOT_BYTES.div_ceil(MIN_SQLITE_PAGE_SIZE_BYTES * BACKUP_PAGES_PER_STEP as u64) as usize;
const BACKUP_BUSY_PAUSE: Duration = Duration::from_millis(5);
const MAX_BACKUP_DURATION: Duration = Duration::from_secs(30);
const EVIDENCE_DOMAIN: &[u8] = b"syntra-guardian/phase-b/evidence/v1\0";
static NEXT_SNAPSHOT_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Debug)]
pub enum StoreError {
    Sqlite(rusqlite::Error),
    Io(io::Error),
    UnsafeStateDirectory,
    UnsafeDatabaseFile,
    UnsupportedSchemaVersion(i64),
    WrongApplicationId(i64),
    UnsupportedSqliteVersion(String),
    EvidenceCapacityExhausted,
    UnexpectedExistingSchema,
    IntegrityCheckFailed,
    EvidenceChainInvalid,
    EvidenceSequenceExhausted,
    InvalidEvidenceInput,
    InvalidStoreConfig,
    ClockOutOfRange,
    LockPoisoned,
    SnapshotDestinationInvalid,
    SnapshotTooLarge,
    SnapshotProgressLimitExceeded,
    SnapshotPublicationUncertain,
    SnapshotCleanupUncertain,
}

impl fmt::Display for StoreError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Sqlite(error) => write!(formatter, "SQLite operation failed: {error}"),
            Self::Io(error) => write!(formatter, "state storage I/O failed: {error}"),
            Self::UnsafeStateDirectory => write!(
                formatter,
                "state directory is not a canonical, service-owned private directory"
            ),
            Self::UnsafeDatabaseFile => write!(
                formatter,
                "database or SQLite sidecar is not a service-owned private regular file"
            ),
            Self::UnsupportedSchemaVersion(version) => {
                write!(formatter, "unsupported database schema version {version}")
            }
            Self::WrongApplicationId(value) => {
                write!(formatter, "database application ID mismatch: {value:#x}")
            }
            Self::UnsupportedSqliteVersion(version) => {
                write!(
                    formatter,
                    "bundled SQLite version {version} is older than the required 3.54.0 security floor"
                )
            }
            Self::EvidenceCapacityExhausted => {
                write!(
                    formatter,
                    "evidence history reached the configured finite capacity"
                )
            }
            Self::UnexpectedExistingSchema => write!(
                formatter,
                "unversioned database contains pre-existing application tables"
            ),
            Self::IntegrityCheckFailed => {
                write!(formatter, "database integrity or foreign-key check failed")
            }
            Self::EvidenceChainInvalid => {
                write!(formatter, "evidence sequence or hash chain is invalid")
            }
            Self::EvidenceSequenceExhausted => write!(formatter, "evidence sequence exhausted"),
            Self::InvalidEvidenceInput => {
                write!(formatter, "evidence input is malformed or exceeds a bound")
            }
            Self::InvalidStoreConfig => {
                write!(formatter, "store configuration is outside the safe bounds")
            }
            Self::ClockOutOfRange => {
                write!(formatter, "system time is outside the supported range")
            }
            Self::LockPoisoned => write!(formatter, "store connection lock was poisoned"),
            Self::SnapshotDestinationInvalid => write!(
                formatter,
                "snapshot destination must be a new file in a canonical service-owned private directory"
            ),
            Self::SnapshotTooLarge => write!(
                formatter,
                "database exceeds the configured SQLite snapshot size bound"
            ),
            Self::SnapshotProgressLimitExceeded => write!(
                formatter,
                "SQLite online backup did not complete within its bounded progress budget"
            ),
            Self::SnapshotPublicationUncertain => write!(
                formatter,
                "snapshot publication state is uncertain; inspect the destination before retrying"
            ),
            Self::SnapshotCleanupUncertain => write!(
                formatter,
                "snapshot cleanup state is uncertain; inspect the destination and staging files before retrying"
            ),
        }
    }
}

impl std::error::Error for StoreError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Sqlite(error) => Some(error),
            Self::Io(error) => Some(error),
            _ => None,
        }
    }
}

impl From<rusqlite::Error> for StoreError {
    fn from(value: rusqlite::Error) -> Self {
        Self::Sqlite(value)
    }
}

impl From<io::Error> for StoreError {
    fn from(value: io::Error) -> Self {
        Self::Io(value)
    }
}

impl<T> From<PoisonError<T>> for StoreError {
    fn from(_: PoisonError<T>) -> Self {
        Self::LockPoisoned
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StoreConfig {
    pub busy_timeout: Duration,
}

impl Default for StoreConfig {
    fn default() -> Self {
        Self {
            busy_timeout: DEFAULT_BUSY_TIMEOUT,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvidenceKind {
    StoreIntegrityChecked,
    ChallengeIssued,
    ChallengeConsumed,
    AuthorizationAccepted,
    GrantIssued,
    GrantRevoked,
    ReservationPrepared,
    DispatchStarted,
    DispatchCompleted,
    DispatchProvenNotStarted,
    DispatchOutcomeUnknown,
}

impl EvidenceKind {
    fn as_str(self) -> &'static str {
        match self {
            Self::StoreIntegrityChecked => "store_integrity_checked",
            Self::ChallengeIssued => "challenge_issued",
            Self::ChallengeConsumed => "challenge_consumed",
            Self::AuthorizationAccepted => "authorization_accepted",
            Self::GrantIssued => "grant_issued",
            Self::GrantRevoked => "grant_revoked",
            Self::ReservationPrepared => "reservation_prepared",
            Self::DispatchStarted => "dispatch_started",
            Self::DispatchCompleted => "dispatch_completed",
            Self::DispatchProvenNotStarted => "dispatch_proven_not_started",
            Self::DispatchOutcomeUnknown => "dispatch_outcome_unknown",
        }
    }

    fn from_str(value: &str) -> Option<Self> {
        Some(match value {
            "store_integrity_checked" => Self::StoreIntegrityChecked,
            "challenge_issued" => Self::ChallengeIssued,
            "challenge_consumed" => Self::ChallengeConsumed,
            "authorization_accepted" => Self::AuthorizationAccepted,
            "grant_issued" => Self::GrantIssued,
            "grant_revoked" => Self::GrantRevoked,
            "reservation_prepared" => Self::ReservationPrepared,
            "dispatch_started" => Self::DispatchStarted,
            "dispatch_completed" => Self::DispatchCompleted,
            "dispatch_proven_not_started" => Self::DispatchProvenNotStarted,
            "dispatch_outcome_unknown" => Self::DispatchOutcomeUnknown,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvidenceInput<'a> {
    pub kind: EvidenceKind,
    pub principal_id: Option<&'a str>,
    pub authorization_event_id: Option<&'a str>,
    pub grant_id: Option<&'a str>,
    pub reservation_id: Option<&'a str>,
    /// Digest of the referenced canonical subject; raw assertions, tokens,
    /// credentials, and secret material must never be supplied here.
    pub subject_digest: Option<[u8; 32]>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvidenceRecord {
    pub sequence: u64,
    pub kind: EvidenceKind,
    pub principal_id: Option<String>,
    pub authorization_event_id: Option<String>,
    pub grant_id: Option<String>,
    pub reservation_id: Option<String>,
    pub subject_digest: Option<[u8; 32]>,
    pub previous_digest: Option<[u8; 32]>,
    pub event_digest: [u8; 32],
    pub created_at_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoreMetadata {
    pub schema_version: u32,
    pub trust_epoch: u64,
    pub last_trusted_time_ms: Option<u64>,
    pub last_evidence_sequence: u64,
    pub evidence_head_digest: Option<[u8; 32]>,
}

/// Integrity metadata for one standalone SQLite Online Backup API snapshot.
///
/// This is not a signed manifest or an external rollback anchor. The file
/// digest and copied store metadata establish only the identity and internal
/// consistency of this snapshot; they do not authenticate freshness or origin.
/// Whether the staging entry removal was confirmed after publication.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapshotCleanupStatus {
    /// The staging file/sidecars were removed and the parent directory synced.
    Confirmed,
    /// The snapshot is published and verified, but staging cleanup was not confirmed.
    ///
    /// Callers must treat the destination as successfully published and must not
    /// retry the backup solely because cleanup is unconfirmed.
    Unconfirmed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotInfo {
    pub store: StoreMetadata,
    pub file_size_bytes: u64,
    pub file_digest: [u8; 32],
    pub staging_cleanup: SnapshotCleanupStatus,
}

pub struct Store {
    state_dir: PathBuf,
    database_path: PathBuf,
    connection: Mutex<Connection>,
}

impl Store {
    /// Open an existing service-owned state directory. Directory provisioning
    /// is deliberately left to the service manager/package, not the agent.
    pub fn open(state_dir: &Path) -> Result<Self, StoreError> {
        Self::open_with_config(state_dir, StoreConfig::default())
    }

    pub fn open_with_config(state_dir: &Path, config: StoreConfig) -> Result<Self, StoreError> {
        if config.busy_timeout.is_zero() || config.busy_timeout > MAX_BUSY_TIMEOUT {
            return Err(StoreError::InvalidStoreConfig);
        }
        let canonical_dir = validate_state_directory(state_dir)?;
        let database_path = canonical_dir.join(DATABASE_FILE);
        prepare_database_file(&database_path)?;
        validate_existing_sidecars(&database_path)?;

        let mut connection = Connection::open_with_flags(
            &database_path,
            OpenFlags::SQLITE_OPEN_READ_WRITE
                | OpenFlags::SQLITE_OPEN_CREATE
                | OpenFlags::SQLITE_OPEN_NOFOLLOW,
        )?;
        connection.busy_timeout(config.busy_timeout)?;
        connection.execute_batch("PRAGMA trusted_schema = OFF; PRAGMA foreign_keys = ON; PRAGMA recursive_triggers = ON;")?;
        let sqlite_version: String =
            connection.query_row("SELECT sqlite_version()", [], |row| row.get(0))?;
        if !sqlite_version_at_least(&sqlite_version, (3, 54, 0)) {
            return Err(StoreError::UnsupportedSqliteVersion(sqlite_version));
        }

        let journal_mode: String =
            connection.query_row("PRAGMA journal_mode = WAL", [], |row| row.get(0))?;
        if !journal_mode.eq_ignore_ascii_case("wal") {
            return Err(StoreError::IntegrityCheckFailed);
        }
        connection.execute_batch("PRAGMA synchronous = FULL;")?;
        let synchronous: i64 = connection.query_row("PRAGMA synchronous", [], |row| row.get(0))?;
        let foreign_keys: i64 =
            connection.query_row("PRAGMA foreign_keys", [], |row| row.get(0))?;
        let recursive_triggers: i64 =
            connection.query_row("PRAGMA recursive_triggers", [], |row| row.get(0))?;
        if synchronous != 2 || foreign_keys != 1 || recursive_triggers != 1 {
            return Err(StoreError::IntegrityCheckFailed);
        }

        migrate(&mut connection)?;
        let store = Self {
            state_dir: canonical_dir,
            database_path,
            connection: Mutex::new(connection),
        };
        store.verify_integrity()?;
        store.verify_private_files()?;
        Ok(store)
    }

    pub fn metadata(&self) -> Result<StoreMetadata, StoreError> {
        let connection = self.connection.lock()?;
        read_store_metadata(&connection)
    }

    /// Create a consistent, integrity-checked snapshot through SQLite's
    /// Online Backup API. The destination must be a new file in a canonical
    /// service-owned private directory. The operation is deliberately limited
    /// to a standalone SQLite copy: no manifest, encryption, signature,
    /// external anchor, publication protocol, or anti-rollback guarantee is
    /// provided by this API.
    pub fn create_verified_snapshot(
        &self,
        destination_path: &Path,
    ) -> Result<SnapshotInfo, StoreError> {
        let (destination, parent_dir) =
            validate_snapshot_destination(destination_path, &self.database_path)?;
        ensure_snapshot_path_absent(&destination)?;
        ensure_snapshot_sidecars_absent(&destination)?;
        let snapshot_path = snapshot_staging_path(&destination)?;
        ensure_snapshot_sidecars_absent(&snapshot_path)?;
        let mut options = OpenOptions::new();
        options.write(true).create_new(true).mode(0o600);
        let placeholder = options.open(&snapshot_path)?;
        let mut cleanup = SnapshotCleanup {
            path: snapshot_path.clone(),
            parent_dir: parent_dir.clone(),
            armed: true,
        };

        let result = (|| {
            placeholder.sync_all()?;
            drop(placeholder);
            let source = self.connection.lock()?;
            let source_bytes = sqlite_database_size(&source)?;
            if source_bytes > MAX_SNAPSHOT_BYTES {
                return Err(StoreError::SnapshotTooLarge);
            }

            let mut target = Connection::open_with_flags(
                &snapshot_path,
                OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NOFOLLOW,
            )?;
            {
                let backup = Backup::new(&source, &mut target)?;
                let started = Instant::now();
                let mut completed = false;
                let mut progress_steps = 0_usize;
                loop {
                    match backup.step(BACKUP_PAGES_PER_STEP)? {
                        StepResult::Done => {
                            completed = true;
                            break;
                        }
                        StepResult::More => {
                            progress_steps = progress_steps.saturating_add(1);
                            if progress_steps >= MAX_BACKUP_STEPS {
                                break;
                            }
                        }
                        // Busy retries consume the independent wall-clock budget,
                        // not the page-copy budget derived from the byte ceiling.
                        StepResult::Busy => std::thread::sleep(BACKUP_BUSY_PAUSE),
                        // rusqlite deliberately marks StepResult non-exhaustive.
                        // Unknown future states must never be treated as success.
                        _ => return Err(StoreError::SnapshotProgressLimitExceeded),
                    }
                    if started.elapsed() > MAX_BACKUP_DURATION {
                        break;
                    }
                }
                if !completed {
                    return Err(StoreError::SnapshotProgressLimitExceeded);
                }
            }

            let journal_mode: String =
                target.query_row("PRAGMA journal_mode = DELETE", [], |row| row.get(0))?;
            if !journal_mode.eq_ignore_ascii_case("delete") {
                return Err(StoreError::IntegrityCheckFailed);
            }
            // Close the writable copy before reopening it through a separate
            // read-only connection. Header/schema/integrity checks must reflect
            // the staged bytes that will actually be published.
            drop(target);
            verify_private_regular_file(&snapshot_path)?;
            ensure_snapshot_sidecars_absent(&snapshot_path)?;
            let snapshot_store = verify_snapshot_read_only(&snapshot_path)?;
            let file = OpenOptions::new()
                .read(true)
                .write(true)
                .open(&snapshot_path)?;
            file.sync_all()?;
            let file_size_bytes = file.metadata()?.len();
            if file_size_bytes == 0 || file_size_bytes > MAX_SNAPSHOT_BYTES {
                return Err(StoreError::SnapshotTooLarge);
            }
            let file_digest = sha256_file(file)?;
            // A same-directory hard link makes the verified snapshot visible
            // at its requested name atomically and without replacing anything.
            // Sync the directory before reporting success. If that durability
            // step fails, attempt to roll back the published name; report an
            // explicit uncertain state if rollback cannot itself be confirmed.
            fs::hard_link(&snapshot_path, &destination)?;
            if let Err(publication_error) =
                File::open(&parent_dir).and_then(|directory| directory.sync_all())
            {
                let rollback = remove_destination_and_sync(&destination, &parent_dir);
                return if rollback.is_ok() {
                    Err(StoreError::Io(publication_error))
                } else {
                    Err(StoreError::SnapshotPublicationUncertain)
                };
            }
            Ok(SnapshotInfo {
                store: snapshot_store,
                file_size_bytes,
                file_digest,
                // Finalized below after the staging entry and directory are checked.
                staging_cleanup: SnapshotCleanupStatus::Unconfirmed,
            })
        })();

        finalize_snapshot_cleanup(result, cleanup.cleanup())
    }

    /// Append one bounded, digest-linked metadata event. The event and head
    /// update commit atomically in one IMMEDIATE write transaction.
    pub fn append_evidence(&self, input: EvidenceInput<'_>) -> Result<EvidenceRecord, StoreError> {
        validate_evidence_input(&input)?;
        let created_at_ms = now_ms()?;
        let result = self.with_immediate_transaction(|transaction| {
            let (sequence, previous): (i64, Option<Vec<u8>>) = transaction.query_row(
                "SELECT last_evidence_sequence, evidence_head_digest FROM store_metadata WHERE singleton = 1",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )?;
            let current_sequence =
                u64::try_from(sequence).map_err(|_| StoreError::EvidenceChainInvalid)?;
            if current_sequence >= MAX_EVIDENCE_EVENTS {
                return Err(StoreError::EvidenceCapacityExhausted);
            }
            let next_sequence = sequence.checked_add(1).ok_or(StoreError::EvidenceSequenceExhausted)?;
            let previous_digest = decode_digest(previous)?;
            let event_digest = evidence_digest(
                next_sequence as u64,
                input.kind,
                EvidenceReferences {
                    principal_id: input.principal_id,
                    authorization_event_id: input.authorization_event_id,
                    grant_id: input.grant_id,
                    reservation_id: input.reservation_id,
                    subject_digest: input.subject_digest,
                    previous_digest,
                    created_at_ms,
                },
            );
            transaction.execute(
                "INSERT INTO evidence_events (sequence, event_type, principal_id, authorization_event_id, grant_id, reservation_id, subject_digest, previous_digest, event_digest, created_at_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                params![
                    next_sequence,
                    input.kind.as_str(),
                    input.principal_id,
                    input.authorization_event_id,
                    input.grant_id,
                    input.reservation_id,
                    input.subject_digest.as_ref().map(|value| value.as_slice()),
                    previous_digest.as_ref().map(|value| value.as_slice()),
                    event_digest.as_slice(),
                    i64::try_from(created_at_ms).map_err(|_| StoreError::ClockOutOfRange)?,
                ],
            )?;
            let changed = transaction.execute(
                "UPDATE store_metadata SET last_evidence_sequence = ?1, evidence_head_digest = ?2 WHERE singleton = 1 AND last_evidence_sequence = ?3",
                params![next_sequence, event_digest.as_slice(), sequence],
            )?;
            if changed != 1 {
                return Err(StoreError::IntegrityCheckFailed);
            }
            Ok(EvidenceRecord {
                sequence: next_sequence as u64,
                kind: input.kind,
                principal_id: input.principal_id.map(str::to_owned),
                authorization_event_id: input.authorization_event_id.map(str::to_owned),
                grant_id: input.grant_id.map(str::to_owned),
                reservation_id: input.reservation_id.map(str::to_owned),
                subject_digest: input.subject_digest,
                previous_digest,
                event_digest,
                created_at_ms,
            })
        })?;
        Ok(result)
    }

    pub fn evidence_events(&self) -> Result<Vec<EvidenceRecord>, StoreError> {
        let connection = self.connection.lock()?;
        read_evidence_events(&connection)
    }

    /// Run SQLite page/foreign-key checks and validate the append-only chain.
    pub fn verify_integrity(&self) -> Result<(), StoreError> {
        let mut connection = self.connection.lock()?;
        verify_connection_integrity(&mut connection)
    }

    pub fn database_path(&self) -> &Path {
        &self.database_path
    }

    pub fn state_directory(&self) -> &Path {
        &self.state_dir
    }

    fn with_immediate_transaction<T>(
        &self,
        operation: impl FnOnce(&Transaction<'_>) -> Result<T, StoreError>,
    ) -> Result<T, StoreError> {
        let mut connection = self.connection.lock()?;
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let result = operation(&transaction)?;
        // Validate any WAL/SHM sidecars while rollback is still possible.
        // A post-commit filesystem error must never be reported as though
        // the database mutation itself had failed.
        self.verify_private_files()?;
        transaction.commit()?;
        Ok(result)
    }

    fn verify_private_files(&self) -> Result<(), StoreError> {
        verify_private_regular_file(&self.database_path)?;
        for suffix in ["-wal", "-shm", "-journal"] {
            let mut path = self.database_path.as_os_str().to_owned();
            path.push(suffix);
            let path = PathBuf::from(path);
            match fs::symlink_metadata(&path) {
                Ok(_) => enforce_private_sidecar(&path)?,
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(StoreError::Io(error)),
            }
        }
        Ok(())
    }
}

struct SnapshotCleanup {
    path: PathBuf,
    parent_dir: PathBuf,
    armed: bool,
}

impl SnapshotCleanup {
    fn cleanup(&mut self) -> Result<(), StoreError> {
        let mut removal_failed = false;
        for suffix in ["", "-wal", "-shm", "-journal"] {
            let mut path = self.path.as_os_str().to_owned();
            path.push(suffix);
            match fs::remove_file(PathBuf::from(path)) {
                Ok(()) => {}
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(_) => removal_failed = true,
            }
        }

        let directory_sync = sync_snapshot_directory(&self.parent_dir);
        if removal_failed || directory_sync.is_err() {
            return Err(StoreError::SnapshotCleanupUncertain);
        }

        self.armed = false;
        Ok(())
    }
}

impl Drop for SnapshotCleanup {
    fn drop(&mut self) {
        // Explicit cleanup is required on every normal return so failures can
        // be surfaced. Drop is a last-resort retry for unwinding/panic paths.
        if self.armed {
            let _ = self.cleanup();
        }
    }
}

fn sync_snapshot_directory(parent_dir: &Path) -> io::Result<()> {
    File::open(parent_dir)?.sync_all()
}

fn remove_destination_and_sync(destination: &Path, parent_dir: &Path) -> io::Result<()> {
    match fs::remove_file(destination) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    // Also sync when the destination was already removed by another process:
    // NotFound alone does not prove that unlink is durable across a crash.
    sync_snapshot_directory(parent_dir)
}

fn validate_snapshot_destination(
    path: &Path,
    database_path: &Path,
) -> Result<(PathBuf, PathBuf), StoreError> {
    if !path.is_absolute() {
        return Err(StoreError::SnapshotDestinationInvalid);
    }
    let file_name = path
        .file_name()
        .filter(|name| !name.is_empty())
        .ok_or(StoreError::SnapshotDestinationInvalid)?;
    let parent = path
        .parent()
        .ok_or(StoreError::SnapshotDestinationInvalid)?;
    let canonical_parent = validate_state_directory(parent)?;
    let snapshot_path = canonical_parent.join(file_name);
    if snapshot_path == database_path {
        return Err(StoreError::SnapshotDestinationInvalid);
    }
    Ok((snapshot_path, canonical_parent))
}

fn ensure_snapshot_path_absent(path: &Path) -> Result<(), StoreError> {
    match fs::symlink_metadata(path) {
        Ok(_) => Err(StoreError::Io(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "snapshot destination already exists",
        ))),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(StoreError::Io(error)),
    }
}

fn snapshot_staging_path(destination: &Path) -> Result<PathBuf, StoreError> {
    let file_name = destination
        .file_name()
        .ok_or(StoreError::SnapshotDestinationInvalid)?;
    let parent = destination
        .parent()
        .ok_or(StoreError::SnapshotDestinationInvalid)?;
    let mut staging_name = OsString::from(".");
    staging_name.push(file_name);
    staging_name.push(format!(
        ".{}.{}.partial",
        std::process::id(),
        NEXT_SNAPSHOT_ID.fetch_add(1, Ordering::Relaxed)
    ));
    Ok(parent.join(staging_name))
}

fn ensure_snapshot_sidecars_absent(path: &Path) -> Result<(), StoreError> {
    for suffix in ["-wal", "-shm", "-journal"] {
        let mut name = path.as_os_str().to_owned();
        name.push(suffix);
        match fs::symlink_metadata(PathBuf::from(name)) {
            Ok(_) => return Err(StoreError::SnapshotDestinationInvalid),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(StoreError::Io(error)),
        }
    }
    Ok(())
}

fn sqlite_database_size(connection: &Connection) -> Result<u64, StoreError> {
    let page_count: i64 = connection.query_row("PRAGMA page_count", [], |row| row.get(0))?;
    let page_size: i64 = connection.query_row("PRAGMA page_size", [], |row| row.get(0))?;
    let pages = u64::try_from(page_count).map_err(|_| StoreError::IntegrityCheckFailed)?;
    let bytes = u64::try_from(page_size).map_err(|_| StoreError::IntegrityCheckFailed)?;
    pages.checked_mul(bytes).ok_or(StoreError::SnapshotTooLarge)
}

fn sha256_file(mut file: File) -> Result<[u8; 32], StoreError> {
    let mut context = Context::new(&SHA256);
    let mut buffer = [0_u8; 16 * 1024];
    loop {
        let count = file.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        context.update(&buffer[..count]);
    }
    let digest = context.finish();
    let mut output = [0_u8; 32];
    output.copy_from_slice(digest.as_ref());
    Ok(output)
}

fn read_store_metadata(connection: &Connection) -> Result<StoreMetadata, StoreError> {
    let (schema_version, trust_epoch, trusted_time, sequence, head):
        (i64, i64, Option<i64>, i64, Option<Vec<u8>>) = connection.query_row(
            "SELECT schema_version, trust_epoch, last_trusted_time_ms, last_evidence_sequence, evidence_head_digest FROM store_metadata WHERE singleton = 1",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?)),
        )?;
    Ok(StoreMetadata {
        schema_version: u32::try_from(schema_version)
            .map_err(|_| StoreError::IntegrityCheckFailed)?,
        trust_epoch: u64::try_from(trust_epoch).map_err(|_| StoreError::IntegrityCheckFailed)?,
        last_trusted_time_ms: trusted_time
            .map(u64::try_from)
            .transpose()
            .map_err(|_| StoreError::IntegrityCheckFailed)?,
        last_evidence_sequence: u64::try_from(sequence)
            .map_err(|_| StoreError::IntegrityCheckFailed)?,
        evidence_head_digest: decode_digest(head)?,
    })
}

fn finalize_snapshot_cleanup(
    result: Result<SnapshotInfo, StoreError>,
    cleanup_result: Result<(), StoreError>,
) -> Result<SnapshotInfo, StoreError> {
    match (result, cleanup_result) {
        (Ok(mut info), Ok(())) => {
            info.staging_cleanup = SnapshotCleanupStatus::Confirmed;
            Ok(info)
        }
        // Publication already succeeded and was fsynced. Preserve its metadata
        // and report cleanup uncertainty separately; callers must not retry it
        // as though the destination had not been published.
        (Ok(mut info), Err(_cleanup_error)) => {
            info.staging_cleanup = SnapshotCleanupStatus::Unconfirmed;
            Ok(info)
        }
        (Err(original_error), Ok(())) => Err(original_error),
        (Err(_original_error), Err(cleanup_error)) => Err(cleanup_error),
    }
}

fn verify_snapshot_read_only(path: &Path) -> Result<StoreMetadata, StoreError> {
    let mut connection = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NOFOLLOW,
    )?;
    let application_id: i64 =
        connection.query_row("PRAGMA application_id", [], |row| row.get(0))?;
    let user_version: i64 = connection.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    if application_id != APPLICATION_ID || user_version != SCHEMA_VERSION {
        return Err(StoreError::IntegrityCheckFailed);
    }

    verify_connection_integrity(&mut connection)?;
    let metadata = read_store_metadata(&connection)?;
    if metadata.schema_version != SCHEMA_VERSION as u32 {
        return Err(StoreError::IntegrityCheckFailed);
    }
    Ok(metadata)
}

fn verify_connection_integrity(connection: &mut Connection) -> Result<(), StoreError> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Deferred)?;
    let quick_check: String = transaction.query_row("PRAGMA quick_check", [], |row| row.get(0))?;
    if quick_check != "ok" {
        return Err(StoreError::IntegrityCheckFailed);
    }
    let foreign_key_violation: bool = transaction.query_row(
        "SELECT EXISTS(SELECT 1 FROM pragma_foreign_key_check)",
        [],
        |row| row.get(0),
    )?;
    if foreign_key_violation {
        return Err(StoreError::IntegrityCheckFailed);
    }
    verify_evidence_chain(&transaction)?;
    transaction.commit()?;
    Ok(())
}

fn validate_state_directory(path: &Path) -> Result<PathBuf, StoreError> {
    if !path.is_absolute() {
        return Err(StoreError::UnsafeStateDirectory);
    }
    let metadata = fs::symlink_metadata(path).map_err(|_| StoreError::UnsafeStateDirectory)?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(StoreError::UnsafeStateDirectory);
    }
    let canonical = fs::canonicalize(path).map_err(|_| StoreError::UnsafeStateDirectory)?;
    if canonical != path {
        return Err(StoreError::UnsafeStateDirectory);
    }
    let uid = Uid::effective().as_raw();
    if metadata.uid() != uid || metadata.permissions().mode() & 0o077 != 0 {
        return Err(StoreError::UnsafeStateDirectory);
    }
    Ok(canonical)
}

fn prepare_database_file(path: &Path) -> Result<(), StoreError> {
    prepare_database_file_with_hook(path, || {})
}

fn prepare_database_file_with_hook<F>(path: &Path, after_not_found: F) -> Result<(), StoreError>
where
    F: FnOnce(),
{
    match fs::symlink_metadata(path) {
        Ok(_) => verify_private_regular_file(path),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            // The private hook makes the NotFound/create_new race deterministic
            // in tests; production always supplies an empty closure.
            after_not_found();
            let mut options = OpenOptions::new();
            options.write(true).create_new(true).mode(0o600);
            match options.open(path) {
                Ok(created) => {
                    created.sync_all()?;
                    if let Some(parent) = path.parent() {
                        File::open(parent)?.sync_all()?;
                    }
                    verify_private_regular_file(path)
                }
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                    verify_private_regular_file(path)?;
                    OpenOptions::new()
                        .read(true)
                        .write(true)
                        .open(path)?
                        .sync_all()?;
                    if let Some(parent) = path.parent() {
                        File::open(parent)?.sync_all()?;
                    }
                    verify_private_regular_file(path)
                }
                Err(error) => Err(StoreError::Io(error)),
            }
        }
        Err(error) => Err(StoreError::Io(error)),
    }
}

fn verify_private_regular_file(path: &Path) -> Result<(), StoreError> {
    let metadata = fs::symlink_metadata(path).map_err(|_| StoreError::UnsafeDatabaseFile)?;
    if metadata.file_type().is_symlink()
        || !metadata.is_file()
        || metadata.uid() != Uid::effective().as_raw()
        || metadata.permissions().mode() & 0o077 != 0
    {
        return Err(StoreError::UnsafeDatabaseFile);
    }
    Ok(())
}

fn validate_existing_sidecars(database_path: &Path) -> Result<(), StoreError> {
    for suffix in ["-wal", "-shm", "-journal"] {
        let mut name = database_path.as_os_str().to_owned();
        name.push(suffix);
        let path = PathBuf::from(name);
        match fs::symlink_metadata(&path) {
            Ok(metadata) => {
                if metadata.file_type().is_symlink()
                    || !metadata.is_file()
                    || metadata.uid() != Uid::effective().as_raw()
                    || metadata.permissions().mode() & 0o077 != 0
                {
                    return Err(StoreError::UnsafeDatabaseFile);
                }
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(StoreError::Io(error)),
        }
    }
    Ok(())
}

fn sqlite_version_at_least(version: &str, minimum: (u32, u32, u32)) -> bool {
    let mut components = version.split('.').map(str::parse::<u32>);
    let parsed = (|| {
        Some((
            components.next()?.ok()?,
            components.next()?.ok()?,
            components.next()?.ok()?,
        ))
    })();
    parsed.is_some_and(|value| value >= minimum)
}

fn enforce_private_sidecar(path: &Path) -> Result<(), StoreError> {
    let metadata = fs::symlink_metadata(path).map_err(|_| StoreError::UnsafeDatabaseFile)?;
    if metadata.file_type().is_symlink()
        || !metadata.is_file()
        || metadata.uid() != Uid::effective().as_raw()
    {
        return Err(StoreError::UnsafeDatabaseFile);
    }
    // SQLite creates WAL/SHM siblings using the process umask. The parent
    // directory is already service-only; tighten any newly-created sidecar
    // before returning control to a caller.
    if metadata.permissions().mode() & 0o077 != 0 {
        fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
    }
    verify_private_regular_file(path)
}

fn migrate(connection: &mut Connection) -> Result<(), StoreError> {
    migrate_with_lock_hook(connection, || {})
}

fn migrate_with_lock_hook<F>(connection: &mut Connection, after_lock: F) -> Result<(), StoreError>
where
    F: FnOnce(),
{
    // Serialize first-open migrations. The version and application ID must be
    // re-read after this IMMEDIATE lock is acquired because another opener may
    // have completed schema creation while this connection was waiting.
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    after_lock();
    let application_id: i64 =
        transaction.query_row("PRAGMA application_id", [], |row| row.get(0))?;
    if application_id != 0 && application_id != APPLICATION_ID {
        return Err(StoreError::WrongApplicationId(application_id));
    }
    let version: i64 = transaction.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    match version {
        0 => {
            let table_count: i64 = transaction.query_row(
                "SELECT COUNT(*) FROM sqlite_schema WHERE type = 'table' AND name NOT LIKE 'sqlite_%'",
                [],
                |row| row.get(0),
            )?;
            if table_count != 0 {
                return Err(StoreError::UnexpectedExistingSchema);
            }
            transaction.execute_batch(include_str!("../migrations/0001_initial.sql"))?;
            transaction.execute(
                "INSERT INTO store_metadata (singleton, schema_version, trust_epoch, last_trusted_time_ms, last_evidence_sequence, evidence_head_digest, created_at_ms) VALUES (1, ?1, 0, NULL, 0, NULL, ?2)",
                params![SCHEMA_VERSION, i64::try_from(now_ms()?).map_err(|_| StoreError::ClockOutOfRange)?],
            )?;
            transaction.pragma_update(None, "application_id", APPLICATION_ID)?;
            transaction.pragma_update(None, "user_version", SCHEMA_VERSION)?;
        }
        SCHEMA_VERSION => {}
        other => return Err(StoreError::UnsupportedSchemaVersion(other)),
    }
    let stored_version: i64 = transaction.query_row(
        "SELECT schema_version FROM store_metadata WHERE singleton = 1",
        [],
        |row| row.get(0),
    )?;
    if stored_version != SCHEMA_VERSION {
        return Err(StoreError::UnsupportedSchemaVersion(stored_version));
    }
    transaction.commit()?;
    Ok(())
}

fn validate_evidence_input(input: &EvidenceInput<'_>) -> Result<(), StoreError> {
    for value in [
        input.principal_id,
        input.authorization_event_id,
        input.grant_id,
        input.reservation_id,
    ]
    .into_iter()
    .flatten()
    {
        if value.is_empty()
            || value.len() > MAX_IDENTIFIER_BYTES
            || !value.bytes().all(|byte| byte.is_ascii_graphic())
        {
            return Err(StoreError::InvalidEvidenceInput);
        }
    }
    Ok(())
}

struct EvidenceReferences<'a> {
    principal_id: Option<&'a str>,
    authorization_event_id: Option<&'a str>,
    grant_id: Option<&'a str>,
    reservation_id: Option<&'a str>,
    subject_digest: Option<[u8; 32]>,
    previous_digest: Option<[u8; 32]>,
    created_at_ms: u64,
}

fn evidence_digest(
    sequence: u64,
    kind: EvidenceKind,
    references: EvidenceReferences<'_>,
) -> [u8; 32] {
    let mut canonical = Vec::with_capacity(1024);
    canonical.extend_from_slice(EVIDENCE_DOMAIN);
    canonical.extend_from_slice(&sequence.to_be_bytes());
    append_field(&mut canonical, Some(kind.as_str().as_bytes()));
    append_field(&mut canonical, references.principal_id.map(str::as_bytes));
    append_field(
        &mut canonical,
        references.authorization_event_id.map(str::as_bytes),
    );
    append_field(&mut canonical, references.grant_id.map(str::as_bytes));
    append_field(&mut canonical, references.reservation_id.map(str::as_bytes));
    append_field(
        &mut canonical,
        references
            .subject_digest
            .as_ref()
            .map(|value| value.as_slice()),
    );
    append_field(
        &mut canonical,
        references
            .previous_digest
            .as_ref()
            .map(|value| value.as_slice()),
    );
    append_field(
        &mut canonical,
        Some(&references.created_at_ms.to_be_bytes()),
    );
    let hash = digest(&SHA256, &canonical);
    let mut output = [0_u8; 32];
    output.copy_from_slice(hash.as_ref());
    output
}

fn append_field(target: &mut Vec<u8>, value: Option<&[u8]>) {
    match value {
        Some(bytes) => {
            target.push(1);
            target.extend_from_slice(&(bytes.len() as u32).to_be_bytes());
            target.extend_from_slice(bytes);
        }
        None => target.push(0),
    }
}

fn decode_digest(value: Option<Vec<u8>>) -> Result<Option<[u8; 32]>, StoreError> {
    value
        .map(|bytes| {
            let array: [u8; 32] = bytes
                .try_into()
                .map_err(|_| StoreError::EvidenceChainInvalid)?;
            Ok(array)
        })
        .transpose()
}

fn now_ms() -> Result<u64, StoreError> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| StoreError::ClockOutOfRange)?
        .as_millis()
        .try_into()
        .map_err(|_| StoreError::ClockOutOfRange)
}

fn read_evidence_events(connection: &Connection) -> Result<Vec<EvidenceRecord>, StoreError> {
    let event_count: i64 =
        connection.query_row("SELECT COUNT(*) FROM evidence_events", [], |row| row.get(0))?;
    if u64::try_from(event_count).map_err(|_| StoreError::EvidenceChainInvalid)?
        > MAX_EVIDENCE_EVENTS
    {
        return Err(StoreError::EvidenceChainInvalid);
    }
    let mut statement = connection.prepare(
        "SELECT sequence, event_type, principal_id, authorization_event_id, grant_id, reservation_id, subject_digest, previous_digest, event_digest, created_at_ms FROM evidence_events ORDER BY sequence",
    )?;
    let rows = statement.query_map([], |row| {
        Ok((
            row.get::<_, i64>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, Option<String>>(2)?,
            row.get::<_, Option<String>>(3)?,
            row.get::<_, Option<String>>(4)?,
            row.get::<_, Option<String>>(5)?,
            row.get::<_, Option<Vec<u8>>>(6)?,
            row.get::<_, Option<Vec<u8>>>(7)?,
            row.get::<_, Vec<u8>>(8)?,
            row.get::<_, i64>(9)?,
        ))
    })?;
    let mut events = Vec::new();
    for row in rows {
        let (
            sequence,
            kind,
            principal_id,
            authorization_event_id,
            grant_id,
            reservation_id,
            subject,
            previous,
            digest,
            created_at,
        ) = row?;
        let kind = EvidenceKind::from_str(&kind).ok_or(StoreError::EvidenceChainInvalid)?;
        let event_digest: [u8; 32] = digest
            .try_into()
            .map_err(|_| StoreError::EvidenceChainInvalid)?;
        events.push(EvidenceRecord {
            sequence: u64::try_from(sequence).map_err(|_| StoreError::EvidenceChainInvalid)?,
            kind,
            principal_id,
            authorization_event_id,
            grant_id,
            reservation_id,
            subject_digest: decode_digest(subject)?,
            previous_digest: decode_digest(previous)?,
            event_digest,
            created_at_ms: u64::try_from(created_at)
                .map_err(|_| StoreError::EvidenceChainInvalid)?,
        });
    }
    Ok(events)
}

fn verify_evidence_chain(connection: &Connection) -> Result<(), StoreError> {
    let events = read_evidence_events(connection)?;
    let mut previous: Option<[u8; 32]> = None;
    for (index, event) in events.iter().enumerate() {
        let expected_sequence =
            u64::try_from(index + 1).map_err(|_| StoreError::EvidenceChainInvalid)?;
        if event.sequence != expected_sequence || event.previous_digest != previous {
            return Err(StoreError::EvidenceChainInvalid);
        }
        let expected = evidence_digest(
            event.sequence,
            event.kind,
            EvidenceReferences {
                principal_id: event.principal_id.as_deref(),
                authorization_event_id: event.authorization_event_id.as_deref(),
                grant_id: event.grant_id.as_deref(),
                reservation_id: event.reservation_id.as_deref(),
                subject_digest: event.subject_digest,
                previous_digest: event.previous_digest,
                created_at_ms: event.created_at_ms,
            },
        );
        if expected != event.event_digest {
            return Err(StoreError::EvidenceChainInvalid);
        }
        previous = Some(expected);
    }
    let (sequence, head): (i64, Option<Vec<u8>>) = connection.query_row(
        "SELECT last_evidence_sequence, evidence_head_digest FROM store_metadata WHERE singleton = 1",
        [],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    if u64::try_from(sequence).ok() != Some(events.len() as u64) || decode_digest(head)? != previous
    {
        return Err(StoreError::EvidenceChainInvalid);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_DIR: AtomicU64 = AtomicU64::new(1);

    struct TestDir(PathBuf);

    impl TestDir {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "syntra-guardian-store-{}-{}",
                std::process::id(),
                NEXT_DIR.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).expect("create test state directory");
            fs::set_permissions(&path, fs::Permissions::from_mode(0o700))
                .expect("chmod test directory");
            Self(path)
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn input(kind: EvidenceKind, id: Option<&str>) -> EvidenceInput<'_> {
        EvidenceInput {
            kind,
            principal_id: id,
            authorization_event_id: None,
            grant_id: None,
            reservation_id: None,
            subject_digest: Some([7; 32]),
        }
    }

    #[test]
    fn creates_private_wal_store_and_applies_schema_once() {
        let directory = TestDir::new();
        let store = Store::open(&directory.0).expect("secure store opens");
        assert_eq!(store.metadata().unwrap().schema_version, 1);
        assert_eq!(store.metadata().unwrap().last_evidence_sequence, 0);
        assert_eq!(
            store
                .connection
                .lock()
                .unwrap()
                .query_row("PRAGMA journal_mode", [], |row| row.get::<_, String>(0))
                .unwrap()
                .to_lowercase(),
            "wal"
        );
        assert_eq!(
            store
                .connection
                .lock()
                .unwrap()
                .query_row("PRAGMA synchronous", [], |row| row.get::<_, i64>(0))
                .unwrap(),
            2
        );
        assert_eq!(
            store
                .connection
                .lock()
                .unwrap()
                .query_row("PRAGMA foreign_keys", [], |row| row.get::<_, i64>(0))
                .unwrap(),
            1
        );
        assert_eq!(
            store
                .connection
                .lock()
                .unwrap()
                .query_row("PRAGMA recursive_triggers", [], |row| row.get::<_, i64>(0))
                .unwrap(),
            1
        );
        let file_mode = fs::metadata(store.database_path())
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(file_mode, 0o600);
        drop(store);
        let reopened = Store::open(&directory.0).expect("schema v1 reopens idempotently");
        assert_eq!(reopened.metadata().unwrap().schema_version, 1);
    }

    #[test]
    fn sqlite_page_limit_failure_rolls_back_and_store_recovers() {
        let directory = TestDir::new();
        let store = Store::open(&directory.0).expect("open isolated store");
        let connection = store.connection.lock().unwrap();
        let page_count: i64 = connection
            .query_row("PRAGMA page_count", [], |row| row.get(0))
            .expect("read current database page count");
        connection
            .pragma_update(None, "max_page_count", page_count)
            .expect("set SQLite's deterministic page-growth limit");
        drop(connection);

        let oversized_principal_id = "p".repeat(512 * 1024);
        let result = store.with_immediate_transaction(|transaction| {
            transaction.execute(
                "INSERT INTO principals (principal_id, status, revocation_version, created_at_ms) VALUES (?1, 'active', 0, 1)",
                params![oversized_principal_id],
            )?;
            Ok(())
        });
        match result {
            Err(StoreError::Sqlite(rusqlite::Error::SqliteFailure(error, _))) => {
                assert_eq!(error.code, rusqlite::ErrorCode::DiskFull);
            }
            other => panic!("expected controlled SQLITE_FULL, received {other:?}"),
        }

        let connection = store.connection.lock().unwrap();
        let principal_count: i64 = connection
            .query_row("SELECT COUNT(*) FROM principals", [], |row| row.get(0))
            .expect("query after failed transaction");
        assert_eq!(principal_count, 0, "failed write must roll back completely");
        drop(connection);
        assert_eq!(store.metadata().unwrap().last_evidence_sequence, 0);
        drop(store);

        // max_page_count is a connection-level test constraint, not persisted
        // store policy. A fresh connection must recover and accept valid writes.
        let reopened = Store::open(&directory.0).expect("reopen after simulated capacity failure");
        reopened.verify_integrity().unwrap();
        reopened
            .append_evidence(input(EvidenceKind::StoreIntegrityChecked, None))
            .expect("store accepts writes again after reopening without the injected page limit");
        reopened.verify_integrity().unwrap();
        assert_eq!(reopened.metadata().unwrap().last_evidence_sequence, 1);
    }

    #[test]
    fn sqlite_query_only_rejection_preserves_state_and_store_recovers() {
        let directory = TestDir::new();
        let store = Store::open(&directory.0).expect("open isolated store");
        let connection = store.connection.lock().unwrap();
        // Query-only is active before append begins. SQLite may reject
        // BEGIN IMMEDIATE before the transaction callback reaches its first
        // DML statement; this tests read-only transaction-entry/write rejection,
        // not rollback after an earlier successful transaction mutation.
        connection
            .pragma_update(None, "query_only", true)
            .expect("enable SQLite query-only mode for deterministic read-only simulation");
        drop(connection);

        let result = store.append_evidence(input(EvidenceKind::StoreIntegrityChecked, None));
        match result {
            Err(StoreError::Sqlite(rusqlite::Error::SqliteFailure(error, _))) => {
                assert_eq!(error.code, rusqlite::ErrorCode::ReadOnly);
            }
            other => panic!("expected controlled SQLITE_READONLY, received {other:?}"),
        }
        assert_eq!(store.metadata().unwrap().last_evidence_sequence, 0);
        assert!(store.evidence_events().unwrap().is_empty());

        store
            .connection
            .lock()
            .unwrap()
            .pragma_update(None, "query_only", false)
            .expect("remove test-only read-only restriction");
        drop(store);

        let reopened =
            Store::open(&directory.0).expect("reopen after simulated read-only rejection");
        reopened.verify_integrity().unwrap();
        reopened
            .append_evidence(input(EvidenceKind::StoreIntegrityChecked, None))
            .expect("store accepts writes after read-only restriction is removed");
        reopened.verify_integrity().unwrap();
        assert_eq!(reopened.metadata().unwrap().last_evidence_sequence, 1);
    }

    #[test]
    fn online_backup_captures_wal_commits_and_verifies_the_standalone_copy() {
        let directory = TestDir::new();
        let store = Store::open(&directory.0).expect("secure store opens");
        store
            .append_evidence(input(EvidenceKind::StoreIntegrityChecked, None))
            .expect("first WAL-backed event commits");
        store
            .append_evidence(input(EvidenceKind::StoreIntegrityChecked, None))
            .expect("second WAL-backed event commits");

        let snapshot_path = directory.0.join("snapshot.sqlite3");
        let snapshot = store
            .create_verified_snapshot(&snapshot_path)
            .expect("SQLite online backup creates a verified snapshot");
        let reopened_metadata = verify_snapshot_read_only(&snapshot_path)
            .expect("published snapshot passes independent read-only verification");
        assert_eq!(reopened_metadata, snapshot.store);

        assert_eq!(snapshot.store.schema_version, 1);
        assert_eq!(snapshot.store.last_evidence_sequence, 2);
        assert!(snapshot.file_size_bytes > 0);
        assert_eq!(
            fs::metadata(&snapshot_path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert!(!directory.0.join("snapshot.sqlite3-wal").exists());
        assert!(!directory.0.join("snapshot.sqlite3-shm").exists());

        let mut copy = Connection::open_with_flags(
            &snapshot_path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NOFOLLOW,
        )
        .expect("snapshot opens read-only without WAL sidecars");
        verify_connection_integrity(&mut copy).expect("snapshot integrity and chain verify");
        let event_count: i64 = copy
            .query_row("SELECT COUNT(*) FROM evidence_events", [], |row| row.get(0))
            .unwrap();
        assert_eq!(event_count, 2);
        assert_eq!(
            read_store_metadata(&copy).unwrap(),
            snapshot.store,
            "reported snapshot metadata must match the copied database"
        );
        drop(copy);

        let digest = sha256_file(File::open(&snapshot_path).unwrap()).unwrap();
        assert_eq!(digest, snapshot.file_digest);
    }

    #[test]
    fn read_only_snapshot_verifier_rejects_wrong_application_or_schema_header() {
        let directory = TestDir::new();
        let path = directory.0.join("unsupported-header.sqlite3");
        let connection = Connection::open(&path).unwrap();
        connection
            .execute_batch(&format!(
                "PRAGMA application_id = {}; PRAGMA user_version = {};",
                APPLICATION_ID + 1,
                SCHEMA_VERSION
            ))
            .unwrap();
        drop(connection);
        assert!(matches!(
            verify_snapshot_read_only(&path),
            Err(StoreError::IntegrityCheckFailed)
        ));

        let connection = Connection::open(&path).unwrap();
        connection
            .execute_batch(&format!(
                "PRAGMA application_id = {}; PRAGMA user_version = {};",
                APPLICATION_ID,
                SCHEMA_VERSION + 1
            ))
            .unwrap();
        drop(connection);
        assert!(matches!(
            verify_snapshot_read_only(&path),
            Err(StoreError::IntegrityCheckFailed)
        ));
    }

    #[test]
    fn snapshot_step_budget_covers_the_advertised_size_at_minimum_page_size() {
        let maximum_pages = MAX_SNAPSHOT_BYTES / MIN_SQLITE_PAGE_SIZE_BYTES;
        let pages_covered = MAX_BACKUP_STEPS as u64 * BACKUP_PAGES_PER_STEP as u64;
        assert!(
            pages_covered >= maximum_pages,
            "bounded steps must cover the full byte ceiling at 512-byte pages"
        );
    }

    #[test]
    fn published_snapshot_metadata_survives_unconfirmed_staging_cleanup() {
        let directory = TestDir::new();
        let store = Store::open(&directory.0).unwrap();
        let metadata = read_store_metadata(&store.connection.lock().unwrap()).unwrap();
        let snapshot = SnapshotInfo {
            store: metadata.clone(),
            file_size_bytes: 123,
            file_digest: [0x5a; 32],
            staging_cleanup: SnapshotCleanupStatus::Unconfirmed,
        };

        let finalized =
            finalize_snapshot_cleanup(Ok(snapshot), Err(StoreError::SnapshotCleanupUncertain))
                .expect("durable publication must remain a successful snapshot result");

        assert_eq!(finalized.store, metadata);
        assert_eq!(finalized.file_size_bytes, 123);
        assert_eq!(finalized.file_digest, [0x5a; 32]);
        assert_eq!(
            finalized.staging_cleanup,
            SnapshotCleanupStatus::Unconfirmed
        );
    }

    #[test]
    fn snapshot_cleanup_removes_staging_file_and_sidecars() {
        let directory = TestDir::new();
        let staging = directory.0.join(".snapshot.partial");
        fs::write(&staging, b"private snapshot bytes").unwrap();
        for suffix in ["-wal", "-shm", "-journal"] {
            let mut sidecar = staging.as_os_str().to_owned();
            sidecar.push(suffix);
            fs::write(PathBuf::from(sidecar), b"private sidecar bytes").unwrap();
        }

        let mut cleanup = SnapshotCleanup {
            path: staging.clone(),
            parent_dir: directory.0.clone(),
            armed: true,
        };
        cleanup
            .cleanup()
            .expect("staging unlink and parent sync succeed");

        for suffix in ["", "-wal", "-shm", "-journal"] {
            let mut path = staging.as_os_str().to_owned();
            path.push(suffix);
            assert!(!PathBuf::from(path).exists());
        }
    }

    #[test]
    fn snapshot_cleanup_reports_unlink_failure() {
        let directory = TestDir::new();
        let staging = directory.0.join(".snapshot-is-directory.partial");
        fs::create_dir(&staging).unwrap();

        let mut cleanup = SnapshotCleanup {
            path: staging.clone(),
            parent_dir: directory.0.clone(),
            armed: true,
        };
        assert!(matches!(
            cleanup.cleanup(),
            Err(StoreError::SnapshotCleanupUncertain)
        ));
        assert!(staging.is_dir(), "failed unlink must remain observable");
        drop(cleanup);
        fs::remove_dir(&staging).unwrap();
    }

    #[test]
    fn rollback_syncs_parent_when_destination_is_already_absent() {
        let directory = TestDir::new();
        let destination = directory.0.join("already-removed.sqlite3");
        assert!(!destination.exists());
        remove_destination_and_sync(&destination, &directory.0)
            .expect("NotFound still syncs the parent directory");
    }

    #[test]
    fn online_backup_rejects_corrupt_source_without_publishing_partial_file() {
        let directory = TestDir::new();
        let store = Store::open(&directory.0).expect("secure store opens");
        store
            .append_evidence(input(EvidenceKind::StoreIntegrityChecked, None))
            .expect("valid evidence event commits");
        store
            .connection
            .lock()
            .unwrap()
            .execute(
                "UPDATE store_metadata SET evidence_head_digest = zeroblob(32) WHERE singleton = 1",
                [],
            )
            .expect("test corrupts only the copied evidence head");

        let destination = directory.0.join("must-not-publish.sqlite3");
        assert!(matches!(
            store.create_verified_snapshot(&destination),
            Err(StoreError::EvidenceChainInvalid)
        ));
        assert!(!destination.exists(), "unverified copy is never published");
        let partial_count = fs::read_dir(&directory.0)
            .unwrap()
            .filter_map(Result::ok)
            .filter(|entry| {
                entry
                    .file_name()
                    .to_string_lossy()
                    .starts_with(".must-not-publish.sqlite3.")
            })
            .count();
        assert_eq!(partial_count, 0, "failed snapshot staging is cleaned up");
    }

    #[test]
    fn online_backup_refuses_existing_destination_without_overwriting_it() {
        let directory = TestDir::new();
        let store = Store::open(&directory.0).expect("secure store opens");
        let snapshot_path = directory.0.join("existing.sqlite3");
        fs::write(&snapshot_path, b"preserve existing file").unwrap();

        let error = store
            .create_verified_snapshot(&snapshot_path)
            .expect_err("snapshot must not overwrite an existing file");
        assert!(matches!(
            error,
            StoreError::Io(ref error) if error.kind() == io::ErrorKind::AlreadyExists
        ));
        assert_eq!(
            fs::read(&snapshot_path).unwrap(),
            b"preserve existing file",
            "existing destination remains byte-for-byte unchanged"
        );
    }

    #[test]
    fn evidence_append_rejects_capacity_boundary_before_insert() {
        let directory = TestDir::new();
        let store = Store::open(&directory.0).unwrap();
        let seeded_head_digest = [0_u8; 32];
        {
            let connection = store.connection.lock().unwrap();
            connection
                .execute(
                    "UPDATE store_metadata SET last_evidence_sequence = ?1, evidence_head_digest = ?2 WHERE singleton = 1",
                    params![MAX_EVIDENCE_EVENTS as i64, seeded_head_digest.as_slice()],
                )
                .unwrap();
        }

        assert!(matches!(
            store.append_evidence(input(EvidenceKind::StoreIntegrityChecked, None)),
            Err(StoreError::EvidenceCapacityExhausted)
        ));

        let connection = store.connection.lock().unwrap();
        let event_count: i64 = connection
            .query_row("SELECT COUNT(*) FROM evidence_events", [], |row| row.get(0))
            .unwrap();
        let last_sequence: i64 = connection
            .query_row(
                "SELECT last_evidence_sequence FROM store_metadata WHERE singleton = 1",
                [],
                |row| row.get(0),
            )
            .unwrap();
        let head_digest: Option<Vec<u8>> = connection
            .query_row(
                "SELECT evidence_head_digest FROM store_metadata WHERE singleton = 1",
                [],
                |row| row.get(0),
            )
            .unwrap();

        assert_eq!(
            event_count, 0,
            "capacity rejection must not insert an event"
        );
        assert_eq!(
            last_sequence, MAX_EVIDENCE_EVENTS as i64,
            "capacity rejection must not advance the sequence"
        );
        assert_eq!(
            head_digest,
            Some(seeded_head_digest.to_vec()),
            "capacity rejection must preserve the evidence-head digest"
        );
    }

    #[test]
    fn concurrent_writers_cannot_exceed_the_evidence_capacity() {
        let directory = TestDir::new();
        // Open both independent connections while the store is still valid.
        let first = Store::open(&directory.0).unwrap();
        let second = Store::open(&directory.0).unwrap();

        // Seed a synthetic near-capacity state after both connections have
        // passed startup integrity checks. This isolates serialization at the
        // last available sequence without inserting 99,999 setup records.
        let seeded_head_digest = [0_u8; 32];
        first
            .connection
            .lock()
            .unwrap()
            .execute(
                "UPDATE store_metadata SET last_evidence_sequence = ?1, evidence_head_digest = ?2 WHERE singleton = 1",
                params![(MAX_EVIDENCE_EVENTS - 1) as i64, seeded_head_digest.as_slice()],
            )
            .unwrap();

        let barrier = std::sync::Arc::new(std::sync::Barrier::new(3));
        let first_barrier = std::sync::Arc::clone(&barrier);
        let first_worker = std::thread::spawn(move || {
            first_barrier.wait();
            let result = first.append_evidence(input(EvidenceKind::StoreIntegrityChecked, None));
            (first, result)
        });
        let second_barrier = std::sync::Arc::clone(&barrier);
        let second_worker = std::thread::spawn(move || {
            second_barrier.wait();
            let result = second.append_evidence(input(EvidenceKind::StoreIntegrityChecked, None));
            (second, result)
        });

        barrier.wait();
        let (first, first_result) = first_worker.join().expect("first writer completes");
        let (_second, second_result) = second_worker.join().expect("second writer completes");

        let first_won = matches!(
            &first_result,
            Ok(record) if record.sequence == MAX_EVIDENCE_EVENTS
        );
        let second_won = matches!(
            &second_result,
            Ok(record) if record.sequence == MAX_EVIDENCE_EVENTS
        );
        assert_ne!(
            first_won, second_won,
            "exactly one writer may consume the final evidence slot"
        );
        assert!(
            matches!(
                &first_result,
                Ok(_) | Err(StoreError::EvidenceCapacityExhausted)
            ) && matches!(
                &second_result,
                Ok(_) | Err(StoreError::EvidenceCapacityExhausted)
            ),
            "the losing writer must observe the capacity limit"
        );

        let winning_digest = match (&first_result, &second_result) {
            (Ok(record), Err(StoreError::EvidenceCapacityExhausted))
            | (Err(StoreError::EvidenceCapacityExhausted), Ok(record)) => record.event_digest,
            _ => panic!("exactly one writer must commit the final evidence sequence"),
        };
        let metadata = first.metadata().unwrap();
        assert_eq!(metadata.last_evidence_sequence, MAX_EVIDENCE_EVENTS);
        assert_eq!(metadata.evidence_head_digest, Some(winning_digest));

        assert!(matches!(
            first.append_evidence(input(EvidenceKind::StoreIntegrityChecked, None)),
            Err(StoreError::EvidenceCapacityExhausted)
        ));
        assert_eq!(first.metadata().unwrap(), metadata);
    }

    #[test]
    fn concurrent_first_openers_share_one_database_creation() {
        let directory = TestDir::new();
        let database = directory.0.join(DATABASE_FILE);
        let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
        let mut workers = Vec::new();

        for _ in 0..2 {
            let path = database.clone();
            let worker_barrier = std::sync::Arc::clone(&barrier);
            workers.push(std::thread::spawn(move || {
                prepare_database_file_with_hook(&path, || {
                    // Both callers must observe NotFound before either attempts
                    // create_new, deterministically exercising AlreadyExists.
                    worker_barrier.wait();
                })
            }));
        }

        for worker in workers {
            worker
                .join()
                .expect("first opener thread completes")
                .expect("both competing database creators succeed");
        }
        verify_private_regular_file(&database)
            .expect("winning database file remains private and regular");

        let reopened = Store::open(&directory.0).expect("concurrently initialized store opens");
        assert_eq!(
            reopened.metadata().unwrap().schema_version,
            SCHEMA_VERSION as u32
        );
        reopened.verify_integrity().unwrap();
    }

    #[test]
    fn concurrent_migrators_recheck_schema_after_acquiring_write_lock() {
        let directory = TestDir::new();
        let database = directory.0.join(DATABASE_FILE);
        let mut options = OpenOptions::new();
        options.write(true).create_new(true).mode(0o600);
        options
            .open(&database)
            .expect("pre-create an empty private database file")
            .sync_all()
            .unwrap();
        File::open(&directory.0).unwrap().sync_all().unwrap();

        let mut first = Connection::open(&database).expect("first migration connection opens");
        let mut second = Connection::open(&database).expect("second migration connection opens");
        let (first_locked_tx, first_locked_rx) = std::sync::mpsc::channel();
        let (resume_first_tx, resume_first_rx) = std::sync::mpsc::channel();
        let first_worker = std::thread::spawn(move || {
            migrate_with_lock_hook(&mut first, || {
                first_locked_tx
                    .send(())
                    .expect("test observes the first migration lock");
                resume_first_rx
                    .recv()
                    .expect("test releases the first migration lock");
            })
        });

        first_locked_rx
            .recv_timeout(Duration::from_secs(5))
            .expect("first migrator holds the IMMEDIATE transaction");

        let (second_blocked_tx, second_blocked_rx) = std::sync::mpsc::channel();
        let release_second =
            std::sync::Arc::new((std::sync::Mutex::new(false), std::sync::Condvar::new()));
        let callback_release = std::sync::Arc::clone(&release_second);
        second
            .busy_handler(Some(move |_| {
                let _ = second_blocked_tx.send(());
                let (ready, wake) = &*callback_release;
                let mut released = ready.lock().expect("busy-handler gate mutex remains valid");
                while !*released {
                    released = wake
                        .wait(released)
                        .expect("busy-handler gate mutex remains valid");
                }
                true
            }))
            .expect("second migrator installs a deterministic busy handler");

        let second_worker = std::thread::spawn(move || migrate(&mut second));
        second_blocked_rx
            .recv_timeout(Duration::from_secs(5))
            .expect("second migrator must attempt the write lock while the first holds it");

        resume_first_tx
            .send(())
            .expect("release first migration after second is blocked");
        first_worker
            .join()
            .expect("first migration thread completes")
            .expect("first migration commits schema v1");

        {
            let (ready, wake) = &*release_second;
            *ready.lock().expect("busy-handler gate mutex remains valid") = true;
            wake.notify_all();
        }
        second_worker
            .join()
            .expect("second migration thread completes")
            .expect("second migration re-reads and accepts committed schema v1");

        let reopened = Store::open(&directory.0).expect("concurrently migrated store reopens");
        assert_eq!(
            reopened.metadata().unwrap().schema_version,
            SCHEMA_VERSION as u32
        );
        reopened.verify_integrity().unwrap();
    }

    #[test]
    fn rejects_unbounded_busy_timeout_configuration() {
        let directory = TestDir::new();
        let config = StoreConfig {
            busy_timeout: Duration::from_secs(3),
        };
        assert!(matches!(
            Store::open_with_config(&directory.0, config),
            Err(StoreError::InvalidStoreConfig)
        ));
    }

    #[test]
    fn rejects_non_private_and_symlinked_state_directories() {
        let directory = TestDir::new();
        fs::set_permissions(&directory.0, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(matches!(
            Store::open(&directory.0),
            Err(StoreError::UnsafeStateDirectory)
        ));

        let target = TestDir::new();
        let link =
            std::env::temp_dir().join(format!("syntra-guardian-store-link-{}", std::process::id()));
        let _ = fs::remove_file(&link);
        std::os::unix::fs::symlink(&target.0, &link).unwrap();
        assert!(matches!(
            Store::open(&link),
            Err(StoreError::UnsafeStateDirectory)
        ));
        fs::remove_file(link).unwrap();
    }

    #[test]
    fn rejects_symlinked_wal_sidecar_before_sqlite_open() {
        let directory = TestDir::new();
        let database = directory.0.join(DATABASE_FILE);
        fs::write(&database, []).unwrap();
        fs::set_permissions(&database, fs::Permissions::from_mode(0o600)).unwrap();
        let outside = directory.0.join("outside-wal");
        fs::write(&outside, b"untrusted sidecar").unwrap();
        let mut sidecar = database.as_os_str().to_owned();
        sidecar.push("-wal");
        std::os::unix::fs::symlink(outside, PathBuf::from(sidecar)).unwrap();
        assert!(matches!(
            Store::open(&directory.0),
            Err(StoreError::UnsafeDatabaseFile)
        ));
    }

    #[test]
    fn sqlite_security_floor_rejects_versions_before_3_54() {
        for version in ["3.13.0", "3.46.1", "3.53.2"] {
            assert!(!sqlite_version_at_least(version, (3, 54, 0)));
        }
        for version in ["3.54.0", "3.54.1", "3.55.0"] {
            assert!(sqlite_version_at_least(version, (3, 54, 0)));
        }
        assert!(!sqlite_version_at_least("not-a-version", (3, 54, 0)));
    }

    #[test]
    fn rejects_symlinked_or_world_accessible_database_files() {
        let directory = TestDir::new();
        let db = directory.0.join(DATABASE_FILE);
        fs::write(&db, b"not a database").unwrap();
        fs::set_permissions(&db, fs::Permissions::from_mode(0o644)).unwrap();
        assert!(matches!(
            Store::open(&directory.0),
            Err(StoreError::UnsafeDatabaseFile)
        ));

        fs::remove_file(&db).unwrap();
        let outside = directory.0.join("outside");
        fs::write(&outside, b"not a database").unwrap();
        std::os::unix::fs::symlink(&outside, &db).unwrap();
        assert!(matches!(
            Store::open(&directory.0),
            Err(StoreError::UnsafeDatabaseFile)
        ));
    }

    #[test]
    fn evidence_append_is_monotonic_persistent_and_verifiable_after_restart() {
        let directory = TestDir::new();
        let store = Store::open(&directory.0).unwrap();
        let first = store
            .append_evidence(input(EvidenceKind::StoreIntegrityChecked, None))
            .unwrap();
        let second = store
            .append_evidence(input(EvidenceKind::ChallengeIssued, None))
            .unwrap();
        assert_eq!(first.sequence, 1);
        assert_eq!(second.sequence, 2);
        assert_eq!(second.previous_digest, Some(first.event_digest));
        assert_eq!(
            store.metadata().unwrap().evidence_head_digest,
            Some(second.event_digest)
        );
        store.verify_integrity().unwrap();
        drop(store);

        let reopened = Store::open(&directory.0).unwrap();
        assert_eq!(reopened.evidence_events().unwrap(), vec![first, second]);
        reopened.verify_integrity().unwrap();
    }

    #[test]
    fn rejects_malformed_evidence_input_before_database_mutation() {
        let directory = TestDir::new();
        let store = Store::open(&directory.0).unwrap();
        let invalid = EvidenceInput {
            principal_id: Some("contains space"),
            ..input(EvidenceKind::GrantIssued, None)
        };
        assert!(matches!(
            store.append_evidence(invalid),
            Err(StoreError::InvalidEvidenceInput)
        ));
        assert_eq!(store.metadata().unwrap().last_evidence_sequence, 0);
    }

    #[test]
    fn evidence_references_must_resolve_to_existing_records() {
        let directory = TestDir::new();
        let store = Store::open(&directory.0).unwrap();
        let missing_principal =
            store.append_evidence(input(EvidenceKind::GrantIssued, Some("missing-principal")));
        assert!(matches!(missing_principal, Err(StoreError::Sqlite(_))));
        assert_eq!(store.metadata().unwrap().last_evidence_sequence, 0);
    }

    #[test]
    fn transaction_error_rolls_back_every_change() {
        let directory = TestDir::new();
        let store = Store::open(&directory.0).unwrap();
        let result: Result<(), StoreError> = store.with_immediate_transaction(|transaction| {
            transaction.execute(
                "INSERT INTO principals (principal_id, status, revocation_version, created_at_ms) VALUES ('temporary', 'active', 0, 1)",
                [],
            )?;
            // A real database constraint failure after the first write must
            // roll back the entire transaction, including that first insert.
            transaction.execute(
                "INSERT INTO principals (principal_id, status, revocation_version, created_at_ms) VALUES ('temporary', 'active', 0, 2)",
                [],
            )?;
            Ok(())
        });
        assert!(matches!(result, Err(StoreError::Sqlite(_))));
        let connection = store.connection.lock().unwrap();
        let count: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM principals WHERE principal_id = 'temporary'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(count, 0);
    }

    #[test]
    fn sql_constraints_enforce_single_use_and_request_uniqueness() {
        let directory = TestDir::new();
        let store = Store::open(&directory.0).unwrap();
        store.with_immediate_transaction(|transaction| {
            transaction.execute("INSERT INTO principals VALUES ('principal-1', 'active', 0, 1)", [])?;
            transaction.execute("INSERT INTO authenticator_credentials VALUES (?1, 'principal-1', X'01', -7, 'active', 0, 1)", params![b"credential-1".as_slice()])?;
            transaction.execute("INSERT INTO approval_challenges VALUES ('challenge-1', ?1, 'request-1', 'principal-1', ?2, 'approval', 'session-1', 'https://localhost', 'localhost', 100, 0, 'pending', NULL)", params![[1_u8; 32].as_slice(), [2_u8; 32].as_slice()])?;
            transaction.execute("INSERT INTO authorization_events (event_id, challenge_id, request_id, principal_id, scope_digest, credential_id, credential_revocation_version, assertion_digest, policy_digest, accepted_at_ms, trust_epoch) VALUES ('event-1', 'challenge-1', 'request-1', 'principal-1', ?1, ?2, 0, ?3, ?4, 50, 0)", params![[2_u8; 32].as_slice(), b"credential-1".as_slice(), [3_u8; 32].as_slice(), [4_u8; 32].as_slice()])?;
            transaction.execute("UPDATE approval_challenges SET status = 'consumed', consumed_at_ms = 50 WHERE challenge_id = 'challenge-1'", [])?;
            transaction.execute("INSERT INTO grants (grant_id, request_id, authorization_event_id, principal_id, canonical_scope, scope_digest, policy_digest, state, generation, expires_at_ms, total_operations, spent_operations, reserved_operations) VALUES ('grant-1', 'request-1', 'event-1', 'principal-1', X'01', ?1, ?2, 'active', 1, 100, 10, 0, 0)", params![[2_u8; 32].as_slice(), [4_u8; 32].as_slice()])?;
            Ok(())
        }).unwrap();

        let mismatched_request = store.with_immediate_transaction(|transaction| {
            transaction.execute(
                "INSERT INTO grants (grant_id, request_id, authorization_event_id, principal_id, canonical_scope, scope_digest, policy_digest, state, generation, expires_at_ms, total_operations, spent_operations, reserved_operations) VALUES ('grant-mismatch', 'other-request', 'event-1', 'principal-1', X'01', ?1, ?2, 'active', 1, 100, 10, 0, 0)",
                params![[2_u8; 32].as_slice(), [4_u8; 32].as_slice()],
            )?;
            Ok(())
        });
        assert!(matches!(mismatched_request, Err(StoreError::Sqlite(_))));

        let duplicate = store.with_immediate_transaction(|transaction| {
            transaction.execute("INSERT INTO grants (grant_id, request_id, authorization_event_id, principal_id, canonical_scope, scope_digest, policy_digest, state, generation, expires_at_ms, total_operations, spent_operations, reserved_operations) VALUES ('grant-2', 'request-1', 'event-1', 'principal-1', X'01', ?1, ?2, 'active', 1, 100, 10, 0, 0)", params![[2_u8; 32].as_slice(), [4_u8; 32].as_slice()])?;
            Ok(())
        });
        assert!(matches!(duplicate, Err(StoreError::Sqlite(_))));
        let connection = store.connection.lock().unwrap();
        let grants: i64 = connection
            .query_row("SELECT COUNT(*) FROM grants", [], |row| row.get(0))
            .unwrap();
        assert_eq!(grants, 1);
    }

    #[test]
    fn reservation_state_machine_and_budget_accounting_are_atomic() {
        let directory = TestDir::new();
        let store = Store::open(&directory.0).unwrap();
        store.with_immediate_transaction(|transaction| {
            transaction.execute("INSERT INTO principals VALUES ('principal-1', 'active', 0, 1)", [])?;
            transaction.execute("INSERT INTO authenticator_credentials VALUES (?1, 'principal-1', X'01', -7, 'active', 0, 1)", params![b"credential-1".as_slice()])?;
            transaction.execute("INSERT INTO approval_challenges VALUES ('challenge-1', ?1, 'request-1', 'principal-1', ?2, 'approval', 'session-1', 'https://localhost', 'localhost', 1000, 0, 'pending', NULL)", params![[1_u8; 32].as_slice(), [2_u8; 32].as_slice()])?;
            transaction.execute("INSERT INTO authorization_events (event_id, challenge_id, request_id, principal_id, scope_digest, credential_id, credential_revocation_version, assertion_digest, policy_digest, accepted_at_ms, trust_epoch) VALUES ('event-1', 'challenge-1', 'request-1', 'principal-1', ?1, ?2, 0, ?3, ?4, 50, 0)", params![[2_u8; 32].as_slice(), b"credential-1".as_slice(), [3_u8; 32].as_slice(), [4_u8; 32].as_slice()])?;
            transaction.execute("UPDATE approval_challenges SET status = 'consumed', consumed_at_ms = 50 WHERE challenge_id = 'challenge-1'", [])?;
            transaction.execute("INSERT INTO grants (grant_id, request_id, authorization_event_id, principal_id, canonical_scope, scope_digest, policy_digest, state, generation, expires_at_ms, total_operations, spent_operations, reserved_operations) VALUES ('grant-1', 'request-1', 'event-1', 'principal-1', X'01', ?1, ?2, 'active', 1, 1000, 3, 0, 0)", params![[2_u8; 32].as_slice(), [4_u8; 32].as_slice()])?;
            Ok(())
        }).unwrap();

        // A reservation cannot be inserted directly in a dispatched state.
        let direct_dispatch = store.with_immediate_transaction(|transaction| {
            transaction.execute(
                "INSERT INTO reservations (reservation_id, grant_id, operation_id, idempotency_key, request_digest, state, dispatch_attempt_id, dispatch_started_at_ms, created_at_ms, settled_at_ms) VALUES ('r-invalid', 'grant-1', 'op-invalid', 'idem-invalid', ?1, 'DispatchStarted', 'attempt-invalid', 60, 60, NULL)",
                params![[5_u8; 32].as_slice()],
            )?;
            Ok(())
        });
        assert!(matches!(direct_dispatch, Err(StoreError::Sqlite(_))));

        store.with_immediate_transaction(|transaction| {
            transaction.execute(
                "INSERT INTO reservations (reservation_id, grant_id, operation_id, idempotency_key, request_digest, state, dispatch_attempt_id, dispatch_started_at_ms, created_at_ms, settled_at_ms) VALUES ('r-cancel', 'grant-1', 'op-cancel', 'idem-cancel', ?1, 'Prepared', NULL, NULL, 60, NULL)",
                params![[6_u8; 32].as_slice()],
            )?;
            Ok(())
        }).unwrap();
        let reserved: i64 = store
            .connection
            .lock()
            .unwrap()
            .query_row(
                "SELECT reserved_operations FROM grants WHERE grant_id = 'grant-1'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(reserved, 1);

        let bad_transition = store.with_immediate_transaction(|transaction| {
            transaction.execute("UPDATE reservations SET state = 'Completed', settled_at_ms = 70 WHERE reservation_id = 'r-cancel'", [])?;
            Ok(())
        });
        assert!(matches!(bad_transition, Err(StoreError::Sqlite(_))));

        store.with_immediate_transaction(|transaction| {
            transaction.execute("UPDATE reservations SET state = 'Cancelled', settled_at_ms = 70 WHERE reservation_id = 'r-cancel'", [])?;
            Ok(())
        }).unwrap();
        let (reserved, spent): (i64, i64) = store.connection.lock().unwrap().query_row(
            "SELECT reserved_operations, spent_operations FROM grants WHERE grant_id = 'grant-1'", [], |row| Ok((row.get(0)?, row.get(1)?))
        ).unwrap();
        assert_eq!((reserved, spent), (0, 0));

        store.with_immediate_transaction(|transaction| {
            transaction.execute(
                "INSERT INTO reservations (reservation_id, grant_id, operation_id, idempotency_key, request_digest, state, dispatch_attempt_id, dispatch_started_at_ms, created_at_ms, settled_at_ms) VALUES ('r-unknown', 'grant-1', 'op-unknown', 'idem-unknown', ?1, 'Prepared', NULL, NULL, 80, NULL)",
                params![[7_u8; 32].as_slice()],
            )?;
            transaction.execute("UPDATE reservations SET state = 'DispatchStarted', dispatch_attempt_id = 'attempt-unknown', dispatch_started_at_ms = 81 WHERE reservation_id = 'r-unknown'", [])?;
            transaction.execute("UPDATE reservations SET state = 'OutcomeUnknown', settled_at_ms = 82 WHERE reservation_id = 'r-unknown'", [])?;
            Ok(())
        }).unwrap();
        let (reserved, spent): (i64, i64) = store.connection.lock().unwrap().query_row(
            "SELECT reserved_operations, spent_operations FROM grants WHERE grant_id = 'grant-1'", [], |row| Ok((row.get(0)?, row.get(1)?))
        ).unwrap();
        assert_eq!((reserved, spent), (0, 1));

        store.with_immediate_transaction(|transaction| {
            transaction.execute(
                "INSERT INTO reservations (reservation_id, grant_id, operation_id, idempotency_key, request_digest, state, dispatch_attempt_id, dispatch_started_at_ms, created_at_ms, settled_at_ms) VALUES ('r-prepared', 'grant-1', 'op-prepared', 'idem-prepared', ?1, 'Prepared', NULL, NULL, 90, NULL)",
                params![[8_u8; 32].as_slice()],
            )?;
            transaction.execute(
                "INSERT INTO reservations (reservation_id, grant_id, operation_id, idempotency_key, request_digest, state, dispatch_attempt_id, dispatch_started_at_ms, created_at_ms, settled_at_ms) VALUES ('r-inflight', 'grant-1', 'op-inflight', 'idem-inflight', ?1, 'Prepared', NULL, NULL, 91, NULL)",
                params![[9_u8; 32].as_slice()],
            )?;
            transaction.execute("UPDATE reservations SET state = 'DispatchStarted', dispatch_attempt_id = 'attempt-inflight', dispatch_started_at_ms = 92 WHERE reservation_id = 'r-inflight'", [])?;
            Ok(())
        }).unwrap();

        store
            .with_immediate_transaction(|transaction| {
                transaction.execute(
                    "UPDATE grants SET state = 'revoked' WHERE grant_id = 'grant-1'",
                    [],
                )?;
                Ok(())
            })
            .unwrap();
        let (prepared_state, inflight_state, reserved): (String, String, i64) = {
            let connection = store.connection.lock().unwrap();
            let prepared = connection
                .query_row(
                    "SELECT state FROM reservations WHERE reservation_id = 'r-prepared'",
                    [],
                    |row| row.get(0),
                )
                .unwrap();
            let inflight = connection
                .query_row(
                    "SELECT state FROM reservations WHERE reservation_id = 'r-inflight'",
                    [],
                    |row| row.get(0),
                )
                .unwrap();
            let held = connection
                .query_row(
                    "SELECT reserved_operations FROM grants WHERE grant_id = 'grant-1'",
                    [],
                    |row| row.get(0),
                )
                .unwrap();
            (prepared, inflight, held)
        };
        assert_eq!(prepared_state, "Cancelled");
        assert_eq!(inflight_state, "DispatchStarted");
        assert_eq!(reserved, 1);

        store.with_immediate_transaction(|transaction| {
            transaction.execute("UPDATE reservations SET state = 'OutcomeUnknown', settled_at_ms = 93 WHERE reservation_id = 'r-inflight'", [])?;
            Ok(())
        }).unwrap();
        let (reserved, spent): (i64, i64) = store.connection.lock().unwrap().query_row(
            "SELECT reserved_operations, spent_operations FROM grants WHERE grant_id = 'grant-1'", [], |row| Ok((row.get(0)?, row.get(1)?))
        ).unwrap();
        assert_eq!((reserved, spent), (0, 2));
    }

    #[test]
    fn credential_and_principal_revocation_cascade_to_grants_and_prepared_work() {
        let directory = TestDir::new();
        let store = Store::open(&directory.0).unwrap();
        store.with_immediate_transaction(|transaction| {
            transaction.execute("INSERT INTO principals VALUES ('principal-1', 'active', 0, 1)", [])?;
            transaction.execute("INSERT INTO authenticator_credentials VALUES (?1, 'principal-1', X'01', -7, 'active', 0, 1)", params![b"credential-1".as_slice()])?;
            transaction.execute("INSERT INTO authenticator_credentials VALUES (?1, 'principal-1', X'02', -7, 'active', 0, 1)", params![b"credential-2".as_slice()])?;
            transaction.execute("INSERT INTO approval_challenges VALUES ('challenge-1', ?1, 'request-1', 'principal-1', ?2, 'approval', 'session-1', 'https://localhost', 'localhost', 1000, 0, 'pending', NULL)", params![[1_u8; 32].as_slice(), [2_u8; 32].as_slice()])?;
            transaction.execute("INSERT INTO approval_challenges VALUES ('challenge-2', ?1, 'request-2', 'principal-1', ?2, 'approval', 'session-2', 'https://localhost', 'localhost', 1000, 0, 'pending', NULL)", params![[3_u8; 32].as_slice(), [4_u8; 32].as_slice()])?;
            transaction.execute("INSERT INTO authorization_events (event_id, challenge_id, request_id, principal_id, scope_digest, credential_id, credential_revocation_version, assertion_digest, policy_digest, accepted_at_ms, trust_epoch) VALUES ('event-1', 'challenge-1', 'request-1', 'principal-1', ?1, ?2, 0, ?3, ?4, 50, 0)", params![[2_u8; 32].as_slice(), b"credential-1".as_slice(), [5_u8; 32].as_slice(), [6_u8; 32].as_slice()])?;
            transaction.execute("UPDATE approval_challenges SET status = 'consumed', consumed_at_ms = 50 WHERE challenge_id = 'challenge-1'", [])?;
            transaction.execute("INSERT INTO authorization_events (event_id, challenge_id, request_id, principal_id, scope_digest, credential_id, credential_revocation_version, assertion_digest, policy_digest, accepted_at_ms, trust_epoch) VALUES ('event-2', 'challenge-2', 'request-2', 'principal-1', ?1, ?2, 0, ?3, ?4, 51, 0)", params![[4_u8; 32].as_slice(), b"credential-2".as_slice(), [7_u8; 32].as_slice(), [8_u8; 32].as_slice()])?;
            transaction.execute("UPDATE approval_challenges SET status = 'consumed', consumed_at_ms = 51 WHERE challenge_id = 'challenge-2'", [])?;
            transaction.execute("INSERT INTO grants (grant_id, request_id, authorization_event_id, principal_id, canonical_scope, scope_digest, policy_digest, state, generation, expires_at_ms, total_operations, spent_operations, reserved_operations) VALUES ('grant-1', 'request-1', 'event-1', 'principal-1', X'01', ?1, ?2, 'active', 1, 1000, 2, 0, 0)", params![[2_u8; 32].as_slice(), [6_u8; 32].as_slice()])?;
            transaction.execute("INSERT INTO grants (grant_id, request_id, authorization_event_id, principal_id, canonical_scope, scope_digest, policy_digest, state, generation, expires_at_ms, total_operations, spent_operations, reserved_operations) VALUES ('grant-2', 'request-2', 'event-2', 'principal-1', X'02', ?1, ?2, 'active', 1, 1000, 1, 0, 0)", params![[4_u8; 32].as_slice(), [8_u8; 32].as_slice()])?;
            transaction.execute("INSERT INTO reservations (reservation_id, grant_id, operation_id, idempotency_key, request_digest, state, created_at_ms) VALUES ('r-prepared', 'grant-1', 'op-1', 'idem-1', ?1, 'Prepared', 60)", params![[9_u8; 32].as_slice()])?;
            transaction.execute("INSERT INTO reservations (reservation_id, grant_id, operation_id, idempotency_key, request_digest, state, created_at_ms) VALUES ('r-inflight', 'grant-1', 'op-2', 'idem-2', ?1, 'Prepared', 61)", params![[10_u8; 32].as_slice()])?;
            transaction.execute("UPDATE reservations SET state = 'DispatchStarted', dispatch_attempt_id = 'attempt-2', dispatch_started_at_ms = 62 WHERE reservation_id = 'r-inflight'", [])?;
            Ok(())
        }).unwrap();

        // Revoking the credential used to issue grant-1 revokes only that
        // grant, cancels Prepared work, and preserves DispatchStarted work.
        store.with_immediate_transaction(|transaction| {
            transaction.execute("UPDATE authenticator_credentials SET status = 'revoked', revocation_version = 1 WHERE credential_id = ?1", params![b"credential-1".as_slice()])?;
            Ok(())
        }).unwrap();
        let (grant_one, prepared, inflight, reserved): (String, String, String, i64) = {
            let connection = store.connection.lock().unwrap();
            let grant = connection
                .query_row(
                    "SELECT state FROM grants WHERE grant_id = 'grant-1'",
                    [],
                    |row| row.get(0),
                )
                .unwrap();
            let prepared = connection
                .query_row(
                    "SELECT state FROM reservations WHERE reservation_id = 'r-prepared'",
                    [],
                    |row| row.get(0),
                )
                .unwrap();
            let inflight = connection
                .query_row(
                    "SELECT state FROM reservations WHERE reservation_id = 'r-inflight'",
                    [],
                    |row| row.get(0),
                )
                .unwrap();
            let reserved = connection
                .query_row(
                    "SELECT reserved_operations FROM grants WHERE grant_id = 'grant-1'",
                    [],
                    |row| row.get(0),
                )
                .unwrap();
            (grant, prepared, inflight, reserved)
        };
        assert_eq!(grant_one, "revoked");
        assert_eq!(prepared, "Cancelled");
        assert_eq!(inflight, "DispatchStarted");
        assert_eq!(reserved, 1);

        // Principal revocation then invalidates the second credential and grant.
        store.with_immediate_transaction(|transaction| {
            transaction.execute("UPDATE principals SET status = 'revoked', revocation_version = 1 WHERE principal_id = 'principal-1'", [])?;
            Ok(())
        }).unwrap();
        let (credential_two, grant_two): (String, String) = {
            let connection = store.connection.lock().unwrap();
            let credential = connection
                .query_row(
                    "SELECT status FROM authenticator_credentials WHERE credential_id = ?1",
                    params![b"credential-2".as_slice()],
                    |row| row.get(0),
                )
                .unwrap();
            let grant = connection
                .query_row(
                    "SELECT state FROM grants WHERE grant_id = 'grant-2'",
                    [],
                    |row| row.get(0),
                )
                .unwrap();
            (credential, grant)
        };
        assert_eq!(credential_two, "revoked");
        assert_eq!(grant_two, "revoked");
    }

    #[test]
    fn trust_epoch_change_revokes_stale_grants_and_pending_challenges() {
        let directory = TestDir::new();
        let store = Store::open(&directory.0).unwrap();
        store.with_immediate_transaction(|transaction| {
            transaction.execute("INSERT INTO principals VALUES ('principal-1', 'active', 0, 1)", [])?;
            transaction.execute("INSERT INTO authenticator_credentials VALUES (?1, 'principal-1', X'01', -7, 'active', 0, 1)", params![b"credential-1".as_slice()])?;
            transaction.execute("INSERT INTO approval_challenges VALUES ('challenge-1', ?1, 'request-1', 'principal-1', ?2, 'approval', 'session-1', 'https://localhost', 'localhost', 1000, 0, 'pending', NULL)", params![[1_u8; 32].as_slice(), [2_u8; 32].as_slice()])?;
            transaction.execute("INSERT INTO approval_challenges VALUES ('challenge-2', ?1, 'request-2', 'principal-1', ?2, 'approval', 'session-2', 'https://localhost', 'localhost', 1000, 0, 'pending', NULL)", params![[3_u8; 32].as_slice(), [4_u8; 32].as_slice()])?;
            transaction.execute("INSERT INTO authorization_events (event_id, challenge_id, request_id, principal_id, scope_digest, credential_id, credential_revocation_version, assertion_digest, policy_digest, accepted_at_ms, trust_epoch) VALUES ('event-1', 'challenge-1', 'request-1', 'principal-1', ?1, ?2, 0, ?3, ?4, 50, 0)", params![[2_u8; 32].as_slice(), b"credential-1".as_slice(), [5_u8; 32].as_slice(), [6_u8; 32].as_slice()])?;
            transaction.execute("UPDATE approval_challenges SET status = 'consumed', consumed_at_ms = 50 WHERE challenge_id = 'challenge-1'", [])?;
            transaction.execute("INSERT INTO grants (grant_id, request_id, authorization_event_id, principal_id, canonical_scope, scope_digest, policy_digest, state, generation, expires_at_ms, total_operations, spent_operations, reserved_operations) VALUES ('grant-1', 'request-1', 'event-1', 'principal-1', X'01', ?1, ?2, 'active', 1, 1000, 1, 0, 0)", params![[2_u8; 32].as_slice(), [6_u8; 32].as_slice()])?;
            transaction.execute("INSERT INTO reservations (reservation_id, grant_id, operation_id, idempotency_key, request_digest, state, created_at_ms) VALUES ('r-prepared', 'grant-1', 'op-1', 'idem-1', ?1, 'Prepared', 60)", params![[7_u8; 32].as_slice()])?;
            Ok(())
        }).unwrap();

        store
            .with_immediate_transaction(|transaction| {
                transaction.execute(
                    "UPDATE store_metadata SET trust_epoch = trust_epoch + 1 WHERE singleton = 1",
                    [],
                )?;
                Ok(())
            })
            .unwrap();

        let connection = store.connection.lock().unwrap();
        let grant_state: String = connection
            .query_row(
                "SELECT state FROM grants WHERE grant_id = 'grant-1'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        let pending_challenge: String = connection
            .query_row(
                "SELECT status FROM approval_challenges WHERE challenge_id = 'challenge-2'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        let reservation_state: String = connection
            .query_row(
                "SELECT state FROM reservations WHERE reservation_id = 'r-prepared'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        let reserved: i64 = connection
            .query_row(
                "SELECT reserved_operations FROM grants WHERE grant_id = 'grant-1'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(grant_state, "revoked");
        assert_eq!(pending_challenge, "revoked");
        assert_eq!(reservation_state, "Cancelled");
        assert_eq!(reserved, 0);
    }

    #[test]
    fn challenge_cannot_be_consumed_without_a_matching_authorization_event() {
        let directory = TestDir::new();
        let store = Store::open(&directory.0).unwrap();
        store.with_immediate_transaction(|transaction| {
            transaction.execute("INSERT INTO principals VALUES ('principal-1', 'active', 0, 1)", [])?;
            transaction.execute("INSERT INTO approval_challenges VALUES ('challenge-1', ?1, 'request-1', 'principal-1', ?2, 'approval', 'session-1', 'https://localhost', 'localhost', 100, 0, 'pending', NULL)", params![[1_u8; 32].as_slice(), [2_u8; 32].as_slice()])?;
            Ok(())
        }).unwrap();

        let rejected = store.with_immediate_transaction(|transaction| {
            transaction.execute("UPDATE approval_challenges SET status = 'consumed', consumed_at_ms = 50 WHERE challenge_id = 'challenge-1'", [])?;
            Ok(())
        });
        assert!(matches!(rejected, Err(StoreError::Sqlite(_))));
        let status: String = store
            .connection
            .lock()
            .unwrap()
            .query_row(
                "SELECT status FROM approval_challenges WHERE challenge_id = 'challenge-1'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(status, "pending");
    }

    #[test]
    fn authorization_event_must_match_pending_challenge_scope_and_request() {
        let directory = TestDir::new();
        let store = Store::open(&directory.0).unwrap();
        store.with_immediate_transaction(|transaction| {
            transaction.execute("INSERT INTO principals VALUES ('principal-1', 'active', 0, 1)", [])?;
            transaction.execute("INSERT INTO principals VALUES ('principal-2', 'active', 0, 1)", [])?;
            transaction.execute("INSERT INTO authenticator_credentials VALUES (?1, 'principal-1', X'01', -7, 'active', 0, 1)", params![b"credential-1".as_slice()])?;
            transaction.execute("INSERT INTO authenticator_credentials VALUES (?1, 'principal-2', X'02', -7, 'active', 0, 1)", params![b"credential-2".as_slice()])?;
            transaction.execute("INSERT INTO approval_challenges VALUES ('challenge-1', ?1, 'request-1', 'principal-1', ?2, 'approval', 'session-1', 'https://localhost', 'localhost', 100, 0, 'pending', NULL)", params![[1_u8; 32].as_slice(), [2_u8; 32].as_slice()])?;
            Ok(())
        }).unwrap();

        let rejected = store.with_immediate_transaction(|transaction| {
            transaction.execute(
                "INSERT INTO authorization_events (event_id, challenge_id, request_id, principal_id, scope_digest, credential_id, credential_revocation_version, assertion_digest, policy_digest, accepted_at_ms, trust_epoch) VALUES ('event-1', 'challenge-1', 'other-request', 'principal-1', ?1, ?2, 0, ?3, ?4, 50, 0)",
                params![[2_u8; 32].as_slice(), b"credential-1".as_slice(), [3_u8; 32].as_slice(), [4_u8; 32].as_slice()],
            )?;
            Ok(())
        });
        assert!(matches!(rejected, Err(StoreError::Sqlite(_))));
        let connection = store.connection.lock().unwrap();
        let count: i64 = connection
            .query_row("SELECT COUNT(*) FROM authorization_events", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(count, 0);
        drop(connection);

        let wrong_credential = store.with_immediate_transaction(|transaction| {
            transaction.execute(
                "INSERT INTO authorization_events (event_id, challenge_id, request_id, principal_id, scope_digest, credential_id, credential_revocation_version, assertion_digest, policy_digest, accepted_at_ms, trust_epoch) VALUES ('event-2', 'challenge-1', 'request-1', 'principal-1', ?1, ?2, 0, ?3, ?4, 50, 0)",
                params![[2_u8; 32].as_slice(), b"credential-2".as_slice(), [3_u8; 32].as_slice(), [4_u8; 32].as_slice()],
            )?;
            Ok(())
        });
        assert!(matches!(wrong_credential, Err(StoreError::Sqlite(_))));
    }

    #[test]
    fn database_corruption_or_evidence_head_tampering_fails_closed() {
        let directory = TestDir::new();
        let store = Store::open(&directory.0).unwrap();
        store
            .append_evidence(input(EvidenceKind::StoreIntegrityChecked, None))
            .unwrap();
        {
            let connection = store.connection.lock().unwrap();
            connection.execute("UPDATE store_metadata SET evidence_head_digest = zeroblob(32) WHERE singleton = 1", []).unwrap();
        }
        assert!(matches!(
            store.verify_integrity(),
            Err(StoreError::EvidenceChainInvalid)
        ));
    }

    #[test]
    fn evidence_event_timestamp_is_bound_into_its_digest() {
        let directory = TestDir::new();
        let store = Store::open(&directory.0).unwrap();
        store
            .append_evidence(input(EvidenceKind::StoreIntegrityChecked, None))
            .unwrap();
        {
            let connection = store.connection.lock().unwrap();
            connection
                .execute("DROP TRIGGER evidence_events_no_update", [])
                .unwrap();
            connection.execute("UPDATE evidence_events SET created_at_ms = created_at_ms + 1 WHERE sequence = 1", []).unwrap();
        }
        assert!(matches!(
            store.verify_integrity(),
            Err(StoreError::EvidenceChainInvalid)
        ));
    }

    #[test]
    fn independently_opened_connections_serialize_evidence_sequences() {
        let directory = TestDir::new();
        let initial = Store::open(&directory.0).unwrap();
        drop(initial);
        let mut workers = Vec::new();
        for worker in 0..4_u8 {
            let path = directory.0.clone();
            workers.push(std::thread::spawn(move || {
                // Four independently opened WAL connections can contend while
                // other tests run in parallel. Give this concurrency test the
                // configured maximum busy wait without changing the production
                // default used by Store::open.
                let store = Store::open_with_config(
                    &path,
                    StoreConfig {
                        busy_timeout: Duration::from_secs(2),
                    },
                )
                .unwrap();
                for index in 0..8_u8 {
                    let mut event = input(EvidenceKind::ChallengeIssued, None);
                    let mut digest = [0_u8; 32];
                    digest[0] = worker;
                    digest[1] = index;
                    event.subject_digest = Some(digest);
                    store.append_evidence(event).unwrap();
                }
            }));
        }
        for worker in workers {
            worker.join().expect("store worker succeeds");
        }
        let reopened = Store::open(&directory.0).unwrap();
        assert_eq!(reopened.metadata().unwrap().last_evidence_sequence, 32);
        assert_eq!(reopened.evidence_events().unwrap().len(), 32);
        reopened.verify_integrity().unwrap();
    }

    // This worker is inert during the normal test run. The parent tests invoke
    // this exact test in a child test process with one of the explicit modes below.
    // process::exit deliberately bypasses Rust destructors to exercise SQLite
    // recovery after abrupt process termination (not power-loss durability).
    #[test]
    fn crash_worker_exits_at_selected_durable_boundary() {
        let Ok(mode) = std::env::var("SYNTRA_GUARDIAN_STORE_CRASH_MODE") else {
            return;
        };
        let directory = std::env::var_os("SYNTRA_GUARDIAN_STORE_CRASH_DIR")
            .expect("crash worker directory is provided by the parent test");
        let store = Store::open_with_config(
            Path::new(&directory),
            StoreConfig {
                busy_timeout: Duration::from_secs(2),
            },
        )
        .expect("child opens isolated test store");

        match mode.as_str() {
            "concurrent_append" => {
                store
                    .append_evidence(input(EvidenceKind::StoreIntegrityChecked, None))
                    .expect("child evidence append serializes with other writer processes");
            }
            "before_commit" => {
                let _: Result<(), StoreError> = store.with_immediate_transaction(|transaction| {
                    transaction.execute(
                        "INSERT INTO principals (principal_id, status, revocation_version, created_at_ms) VALUES ('crash-uncommitted', 'active', 0, 1)",
                        [],
                    )?;
                    std::process::exit(86);
                });
                panic!("the child must exit before the transaction can commit");
            }
            "after_commit_before_ack" => {
                store
                    .append_evidence(input(EvidenceKind::StoreIntegrityChecked, None))
                    .expect("the evidence transaction commits before the simulated lost acknowledgement");
                std::process::exit(87);
            }
            other => panic!("unknown crash worker mode: {other}"),
        }
    }

    fn run_crash_worker(directory: &Path, mode: &str) -> std::process::ExitStatus {
        std::process::Command::new(std::env::current_exe().expect("test executable path"))
            .arg("--exact")
            .arg("tests::crash_worker_exits_at_selected_durable_boundary")
            .arg("--nocapture")
            .env("SYNTRA_GUARDIAN_STORE_CRASH_MODE", mode)
            .env("SYNTRA_GUARDIAN_STORE_CRASH_DIR", directory)
            .status()
            .expect("launch child test process")
    }

    #[test]
    fn abrupt_process_exit_before_commit_rolls_back_uncommitted_write() {
        let directory = TestDir::new();
        let store = Store::open(&directory.0).expect("parent initializes store");
        drop(store);

        let status = run_crash_worker(&directory.0, "before_commit");
        assert_eq!(
            status.code(),
            Some(86),
            "child should terminate inside its open transaction: {status:?}"
        );

        let reopened = Store::open(&directory.0).expect("store recovers after child process exit");
        let connection = reopened.connection.lock().unwrap();
        let count: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM principals WHERE principal_id = 'crash-uncommitted'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(
            count, 0,
            "uncommitted principal must not survive process termination"
        );
        drop(connection);
        assert_eq!(reopened.metadata().unwrap().last_evidence_sequence, 0);
        reopened.verify_integrity().unwrap();
    }

    #[test]
    fn concurrent_process_writers_serialize_evidence_sequences_and_hash_chain() {
        const WORKERS: usize = 4;
        let directory = TestDir::new();
        let store = Store::open(&directory.0).expect("parent initializes isolated store");
        drop(store);

        let executable = std::env::current_exe().expect("test executable path");
        let mut children = Vec::with_capacity(WORKERS);
        for _ in 0..WORKERS {
            let child = std::process::Command::new(&executable)
                .arg("--exact")
                .arg("tests::crash_worker_exits_at_selected_durable_boundary")
                .arg("--nocapture")
                .env("SYNTRA_GUARDIAN_STORE_CRASH_MODE", "concurrent_append")
                .env("SYNTRA_GUARDIAN_STORE_CRASH_DIR", &directory.0)
                .spawn()
                .expect("launch concurrent store writer process");
            children.push(child);
        }

        for mut child in children {
            let status = child.wait().expect("wait for concurrent store writer");
            assert!(status.success(), "writer child failed: {status:?}");
        }

        let reopened = Store::open(&directory.0).expect("reopen store after concurrent processes");
        let events = reopened
            .evidence_events()
            .expect("read all committed events");
        assert_eq!(events.len(), WORKERS);
        for (index, event) in events.iter().enumerate() {
            assert_eq!(event.sequence, index as u64 + 1);
            assert_eq!(event.kind, EvidenceKind::StoreIntegrityChecked);
            let expected_previous = index
                .checked_sub(1)
                .map(|previous| events[previous].event_digest);
            assert_eq!(event.previous_digest, expected_previous);
        }
        assert_eq!(
            reopened.metadata().unwrap().last_evidence_sequence,
            WORKERS as u64
        );
        assert_eq!(
            reopened.metadata().unwrap().evidence_head_digest,
            events.last().map(|event| event.event_digest)
        );
        reopened.verify_integrity().unwrap();
    }

    #[test]
    fn abrupt_process_exit_after_commit_preserves_evidence_before_acknowledgement() {
        let directory = TestDir::new();
        let store = Store::open(&directory.0).expect("parent initializes store");
        drop(store);

        let status = run_crash_worker(&directory.0, "after_commit_before_ack");
        assert_eq!(
            status.code(),
            Some(87),
            "child should terminate after commit and before acknowledgement: {status:?}"
        );

        let reopened = Store::open(&directory.0).expect("SQLite recovers committed WAL state");
        let events = reopened.evidence_events().expect("read recovered evidence");
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].sequence, 1);
        assert_eq!(events[0].kind, EvidenceKind::StoreIntegrityChecked);
        assert_eq!(reopened.metadata().unwrap().last_evidence_sequence, 1);
        reopened.verify_integrity().unwrap();
    }
}
