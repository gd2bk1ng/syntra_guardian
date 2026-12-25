//! Isolated, single-host durable state foundation for SyntraKey.
//!
//! This crate owns its SQLite connection and schema. It deliberately exposes
//! no raw connection, arbitrary SQL, grant issuance, or authorization API.
//! This checkpoint establishes safe startup checks, deterministic migrations,
//! schema constraints, and integrity inspection. It is not wired to RP ingress.

#![forbid(unsafe_code)]
#![cfg(unix)]

use std::error::Error;
use std::fmt::{Display, Formatter};
use std::fs::{self, OpenOptions};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use ring::digest::{SHA256, digest};
use rusqlite::{Connection, OpenFlags, TransactionBehavior, params};
use rustix::process::geteuid;

const DATABASE_FILE: &str = "syntrakey.sqlite3";
const MIN_SQLITE_VERSION: (u32, u32, u32) = (3, 55, 0);
const BUSY_TIMEOUT: Duration = Duration::from_millis(250);

const MIGRATION_V1: &str = r#"
CREATE TABLE store_metadata (
    key TEXT PRIMARY KEY NOT NULL,
    value BLOB NOT NULL
) STRICT;

CREATE TABLE principals (
    principal_id TEXT PRIMARY KEY NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('active', 'revoked')),
    created_at INTEGER NOT NULL CHECK (created_at >= 0)
) STRICT;

CREATE TABLE credentials (
    credential_id TEXT PRIMARY KEY NOT NULL,
    principal_id TEXT NOT NULL REFERENCES principals(principal_id),
    credential_id_digest BLOB NOT NULL UNIQUE CHECK (length(credential_id_digest) = 32),
    public_key BLOB NOT NULL CHECK (length(public_key) > 0),
    sign_count INTEGER NOT NULL CHECK (sign_count BETWEEN 0 AND 4294967295),
    backup_eligible INTEGER NOT NULL CHECK (backup_eligible IN (0, 1)),
    backup_state INTEGER NOT NULL CHECK (backup_state IN (0, 1)),
    state_version INTEGER NOT NULL CHECK (state_version > 0),
    revoked_at INTEGER CHECK (revoked_at IS NULL OR revoked_at >= 0),
    created_at INTEGER NOT NULL CHECK (created_at >= 0),
    CHECK (backup_eligible = 1 OR backup_state = 0)
) STRICT;

CREATE TRIGGER credentials_identity_immutable
BEFORE UPDATE OF credential_id, principal_id, credential_id_digest, public_key, created_at ON credentials
WHEN NEW.credential_id IS NOT OLD.credential_id
    OR NEW.principal_id IS NOT OLD.principal_id
    OR NEW.credential_id_digest IS NOT OLD.credential_id_digest
    OR NEW.public_key IS NOT OLD.public_key
    OR NEW.created_at IS NOT OLD.created_at
BEGIN
    SELECT RAISE(ABORT, 'credential identity is immutable');
END;

CREATE TRIGGER credentials_backup_eligibility_immutable
BEFORE UPDATE OF backup_eligible ON credentials
WHEN NEW.backup_eligible IS NOT OLD.backup_eligible
BEGIN
    SELECT RAISE(ABORT, 'backup eligibility is immutable');
END;

CREATE TRIGGER credentials_revocation_monotonic
BEFORE UPDATE OF revoked_at ON credentials
WHEN OLD.revoked_at IS NOT NULL AND NEW.revoked_at IS NOT OLD.revoked_at
BEGIN
    SELECT RAISE(ABORT, 'credential revocation is monotonic');
END;

CREATE TABLE approval_challenges (
    challenge_id TEXT PRIMARY KEY NOT NULL,
    challenge_digest BLOB NOT NULL UNIQUE CHECK (length(challenge_digest) = 32),
    principal_id TEXT NOT NULL REFERENCES principals(principal_id),
    credential_id_digest BLOB REFERENCES credentials(credential_id_digest),
    request_id TEXT NOT NULL,
    session_id TEXT NOT NULL,
    purpose TEXT NOT NULL CHECK (purpose IN ('registration', 'authentication')),
    scope_digest BLOB NOT NULL CHECK (length(scope_digest) = 32),
    trust_epoch INTEGER NOT NULL CHECK (trust_epoch > 0),
    expires_at INTEGER NOT NULL CHECK (expires_at >= 0),
    consumed_at INTEGER CHECK (consumed_at IS NULL OR consumed_at >= 0),
    created_at INTEGER NOT NULL CHECK (created_at >= 0),
    CHECK (
        (purpose = 'registration' AND credential_id_digest IS NULL)
        OR (purpose = 'authentication' AND credential_id_digest IS NOT NULL)
    )
) STRICT;

CREATE TRIGGER challenge_binding_immutable
BEFORE UPDATE OF challenge_digest, principal_id, credential_id_digest, request_id,
                 session_id, purpose, scope_digest, trust_epoch, expires_at, created_at
ON approval_challenges
WHEN NEW.challenge_digest IS NOT OLD.challenge_digest
    OR NEW.principal_id IS NOT OLD.principal_id
    OR NEW.credential_id_digest IS NOT OLD.credential_id_digest
    OR NEW.request_id IS NOT OLD.request_id
    OR NEW.session_id IS NOT OLD.session_id
    OR NEW.purpose IS NOT OLD.purpose
    OR NEW.scope_digest IS NOT OLD.scope_digest
    OR NEW.trust_epoch IS NOT OLD.trust_epoch
    OR NEW.expires_at IS NOT OLD.expires_at
    OR NEW.created_at IS NOT OLD.created_at
BEGIN
    SELECT RAISE(ABORT, 'challenge binding is immutable');
END;

CREATE TRIGGER challenge_consumption_monotonic
BEFORE UPDATE OF consumed_at ON approval_challenges
WHEN OLD.consumed_at IS NOT NULL AND NEW.consumed_at IS NOT OLD.consumed_at
BEGIN
    SELECT RAISE(ABORT, 'challenge consumption is monotonic');
END;

CREATE TABLE authorization_events (
    event_id TEXT PRIMARY KEY NOT NULL,
    challenge_id TEXT NOT NULL UNIQUE REFERENCES approval_challenges(challenge_id),
    request_id TEXT NOT NULL UNIQUE,
    principal_id TEXT NOT NULL REFERENCES principals(principal_id),
    credential_id_digest BLOB NOT NULL REFERENCES credentials(credential_id_digest),
    scope_digest BLOB NOT NULL CHECK (length(scope_digest) = 32),
    trust_epoch INTEGER NOT NULL CHECK (trust_epoch > 0),
    created_at INTEGER NOT NULL CHECK (created_at >= 0)
) STRICT;

CREATE TABLE grants (
    grant_id TEXT PRIMARY KEY NOT NULL,
    authorization_event_id TEXT NOT NULL UNIQUE REFERENCES authorization_events(event_id),
    request_id TEXT NOT NULL UNIQUE,
    scope_digest BLOB NOT NULL CHECK (length(scope_digest) = 32),
    generation INTEGER NOT NULL CHECK (generation > 0),
    expires_at INTEGER NOT NULL CHECK (expires_at >= 0),
    revoked_at INTEGER CHECK (revoked_at IS NULL OR revoked_at >= 0),
    created_at INTEGER NOT NULL CHECK (created_at >= 0)
) STRICT;

CREATE TRIGGER authorization_event_requires_consumed_challenge
BEFORE INSERT ON authorization_events
WHEN NOT EXISTS (
    SELECT 1 FROM approval_challenges AS challenge
    WHERE challenge.challenge_id = NEW.challenge_id
      AND challenge.consumed_at IS NOT NULL
      AND challenge.request_id = NEW.request_id
      AND challenge.principal_id = NEW.principal_id
      AND challenge.credential_id_digest = NEW.credential_id_digest
      AND challenge.scope_digest = NEW.scope_digest
      AND challenge.trust_epoch = NEW.trust_epoch
)
BEGIN
    SELECT RAISE(ABORT, 'authorization event requires matching consumed challenge');
END;

CREATE TRIGGER authorization_events_no_update
BEFORE UPDATE ON authorization_events
BEGIN
    SELECT RAISE(ABORT, 'authorization events are immutable');
END;

CREATE TRIGGER authorization_events_no_delete
BEFORE DELETE ON authorization_events
BEGIN
    SELECT RAISE(ABORT, 'authorization events are immutable');
END;

CREATE TRIGGER grant_matches_authorization_event
BEFORE INSERT ON grants
WHEN NOT EXISTS (
    SELECT 1 FROM authorization_events AS event
    WHERE event.event_id = NEW.authorization_event_id
      AND event.request_id = NEW.request_id
      AND event.scope_digest = NEW.scope_digest
)
BEGIN
    SELECT RAISE(ABORT, 'grant must match its authorization event');
END;

CREATE TRIGGER grant_authority_immutable
BEFORE UPDATE OF authorization_event_id, request_id, scope_digest, generation, expires_at ON grants
WHEN NEW.authorization_event_id IS NOT OLD.authorization_event_id
    OR NEW.request_id IS NOT OLD.request_id
    OR NEW.scope_digest IS NOT OLD.scope_digest
    OR NEW.generation IS NOT OLD.generation
    OR NEW.expires_at IS NOT OLD.expires_at
BEGIN
    SELECT RAISE(ABORT, 'grant authority is immutable');
END;

CREATE TRIGGER grant_revocation_monotonic
BEFORE UPDATE OF revoked_at ON grants
WHEN OLD.revoked_at IS NOT NULL AND NEW.revoked_at IS NOT OLD.revoked_at
BEGIN
    SELECT RAISE(ABORT, 'grant revocation is monotonic');
END;

CREATE TABLE operation_reservations (
    reservation_id TEXT PRIMARY KEY NOT NULL,
    grant_id TEXT NOT NULL REFERENCES grants(grant_id),
    operation_id TEXT NOT NULL UNIQUE,
    parameters_digest BLOB NOT NULL CHECK (length(parameters_digest) = 32),
    state TEXT NOT NULL CHECK (
        state IN ('prepared', 'dispatched', 'completed', 'unknown', 'failed')
    ),
    created_at INTEGER NOT NULL CHECK (created_at >= 0),
    updated_at INTEGER NOT NULL CHECK (updated_at >= created_at)
) STRICT;

CREATE TABLE evidence_events (
    sequence INTEGER PRIMARY KEY AUTOINCREMENT,
    event_id TEXT NOT NULL UNIQUE,
    event_type TEXT NOT NULL,
    entity_id TEXT NOT NULL,
    payload_digest BLOB NOT NULL CHECK (length(payload_digest) = 32),
    previous_digest BLOB NOT NULL CHECK (length(previous_digest) = 32),
    event_digest BLOB NOT NULL CHECK (length(event_digest) = 32),
    created_at INTEGER NOT NULL CHECK (created_at >= 0)
) STRICT;

CREATE TRIGGER evidence_events_no_update
BEFORE UPDATE ON evidence_events
BEGIN
    SELECT RAISE(ABORT, 'evidence events are append-only');
END;

CREATE TRIGGER evidence_events_no_delete
BEFORE DELETE ON evidence_events
BEGIN
    SELECT RAISE(ABORT, 'evidence events are append-only');
END;

CREATE INDEX approval_challenges_request_idx
    ON approval_challenges(request_id, expires_at);
CREATE INDEX credentials_principal_idx
    ON credentials(principal_id, revoked_at);
CREATE INDEX grants_expiry_idx
    ON grants(expires_at, revoked_at);
CREATE INDEX reservations_grant_idx
    ON operation_reservations(grant_id, state);
"#;

const MIGRATION_V2: &str = r#"
ALTER TABLE principals
    ADD COLUMN trust_epoch INTEGER NOT NULL DEFAULT 1 CHECK (trust_epoch > 0);

CREATE TRIGGER principals_trust_epoch_monotonic
BEFORE UPDATE OF trust_epoch ON principals
WHEN NEW.trust_epoch <= OLD.trust_epoch
BEGIN
    SELECT RAISE(ABORT, 'principal trust epoch must increase');
END;

CREATE TRIGGER principals_revocation_monotonic
BEFORE UPDATE OF status ON principals
WHEN OLD.status = 'revoked' AND NEW.status <> OLD.status
BEGIN
    SELECT RAISE(ABORT, 'principal revocation is monotonic');
END;

ALTER TABLE authorization_events
    ADD COLUMN outcome TEXT NOT NULL DEFAULT 'allow'
    CHECK (outcome IN ('allow', 'deny'));

ALTER TABLE authorization_events
    ADD COLUMN denial_reason TEXT
    CHECK (
        denial_reason IS NULL OR denial_reason IN (
            'challenge_binding_mismatch',
            'challenge_expired',
            'principal_revoked',
            'credential_revoked',
            'credential_state_stale',
            'trust_epoch_changed',
            'scope_mismatch',
            'counter_anomaly',
            'approval_missing',
            'approval_invalid',
            'user_verification_required',
            'policy_denied'
        )
    );

CREATE TRIGGER authorization_event_outcome_valid
BEFORE INSERT ON authorization_events
WHEN NOT (
    (NEW.outcome = 'allow' AND NEW.denial_reason IS NULL)
    OR (NEW.outcome = 'deny' AND NEW.denial_reason IS NOT NULL)
)
BEGIN
    SELECT RAISE(ABORT, 'authorization event outcome and denial reason disagree');
END;

DROP TRIGGER grant_matches_authorization_event;

CREATE TRIGGER grant_matches_authorization_event
BEFORE INSERT ON grants
WHEN NOT EXISTS (
    SELECT 1 FROM authorization_events AS event
    WHERE event.event_id = NEW.authorization_event_id
      AND event.request_id = NEW.request_id
      AND event.scope_digest = NEW.scope_digest
      AND event.outcome = 'allow'
      AND event.denial_reason IS NULL
)
BEGIN
    SELECT RAISE(ABORT, 'grant requires a matching allowed authorization event');
END;
"#;


#[derive(Debug)]
pub enum StoreError {
    Io(std::io::Error),
    Sqlite(rusqlite::Error),
    UnsafeStateDirectory,
    UnsafeDatabaseFile,
    UnsupportedSqliteVersion(String),
    InvalidRuntimeSetting(&'static str),
    MigrationChecksumMismatch,
    UnsupportedSchemaVersion(i64),
    IntegrityCheckFailed(String),
    ClockBeforeEpoch,
    Unavailable,
}

impl Display for StoreError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(_) => formatter.write_str("durable-store filesystem operation failed"),
            Self::Sqlite(_) => formatter.write_str("durable-store SQLite operation failed"),
            Self::UnsafeStateDirectory => {
                formatter.write_str("state directory ownership or permissions are unsafe")
            }
            Self::UnsafeDatabaseFile => {
                formatter.write_str("database file type, ownership, or permissions are unsafe")
            }
            Self::UnsupportedSqliteVersion(version) => {
                write!(formatter, "unsupported SQLite version: {version}")
            }
            Self::InvalidRuntimeSetting(setting) => write!(
                formatter,
                "SQLite runtime setting did not meet policy: {setting}"
            ),
            Self::MigrationChecksumMismatch => formatter
                .write_str("stored migration checksum does not match the embedded migration"),
            Self::UnsupportedSchemaVersion(version) => write!(
                formatter,
                "unsupported durable-store schema version: {version}"
            ),
            Self::IntegrityCheckFailed(result) => {
                write!(formatter, "SQLite integrity check failed: {result}")
            }
            Self::ClockBeforeEpoch => formatter.write_str("system clock is before the Unix epoch"),
            Self::Unavailable => formatter.write_str("durable-store connection is unavailable"),
        }
    }
}

impl Error for StoreError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            Self::Sqlite(error) => Some(error),
            _ => None,
        }
    }
}

impl From<std::io::Error> for StoreError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

impl From<rusqlite::Error> for StoreError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Sqlite(error)
    }
}

/// A single-connection, single-host durable store.
///
/// The connection is private and serialized. No public method currently
/// creates authorization events or grants; those operations require a later,
/// separately reviewed transaction API.
pub struct DurableStore {
    connection: Mutex<Connection>,
    sqlite_version: String,
}

impl DurableStore {
    /// Open the fixed database file inside a pre-provisioned service-owned
    /// directory. The directory must be owned by the effective service UID
    /// and inaccessible to group/other users.
    pub fn open(state_directory: &Path) -> Result<Self, StoreError> {
        // Inspect the caller-supplied path before canonicalization: canonicalizing
        // first would resolve a final-component symlink and hide that it was supplied.
        let supplied_metadata = fs::symlink_metadata(state_directory)?;
        if !supplied_metadata.file_type().is_dir() {
            return Err(StoreError::UnsafeStateDirectory);
        }
        let canonical_directory = fs::canonicalize(state_directory)?;
        if canonical_directory != state_directory {
            // Reject symlinked parents and non-normalized paths as well.
            return Err(StoreError::UnsafeStateDirectory);
        }
        let directory_metadata = fs::symlink_metadata(&canonical_directory)?;
        let effective_uid = geteuid().as_raw();

        if !directory_metadata.file_type().is_dir()
            || directory_metadata.uid() != effective_uid
            || directory_metadata.permissions().mode() & 0o077 != 0
            || directory_metadata.permissions().mode() & 0o700 != 0o700
        {
            return Err(StoreError::UnsafeStateDirectory);
        }
        let state_directory = canonical_directory;

        let database_path = state_directory.join(DATABASE_FILE);
        match fs::symlink_metadata(&database_path) {
            Ok(metadata) => {
                if !metadata.file_type().is_file()
                    || metadata.uid() != effective_uid
                    || metadata.permissions().mode() & 0o077 != 0
                    || metadata.permissions().mode() & 0o600 != 0o600
                {
                    return Err(StoreError::UnsafeDatabaseFile);
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .mode(0o600)
                    .open(&database_path)?;
            }
            Err(error) => return Err(StoreError::Io(error)),
        }

        let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let mut connection = Connection::open_with_flags(&database_path, flags)?;
        connection.busy_timeout(BUSY_TIMEOUT)?;

        let sqlite_version: String =
            connection.query_row("SELECT sqlite_version()", [], |row| row.get(0))?;
        if parse_sqlite_version(&sqlite_version).is_none_or(|version| version < MIN_SQLITE_VERSION)
        {
            return Err(StoreError::UnsupportedSqliteVersion(sqlite_version));
        }

        let journal_mode: String =
            connection.query_row("PRAGMA journal_mode = WAL", [], |row| row.get(0))?;
        if !journal_mode.eq_ignore_ascii_case("wal") {
            return Err(StoreError::InvalidRuntimeSetting("journal_mode=WAL"));
        }

        connection.execute_batch(
            "PRAGMA synchronous = FULL;
             PRAGMA foreign_keys = ON;
             PRAGMA trusted_schema = OFF;
             PRAGMA temp_store = MEMORY;
             PRAGMA wal_autocheckpoint = 1000;
             PRAGMA mmap_size = 0;",
        )?;

        let synchronous: i64 = connection.query_row("PRAGMA synchronous", [], |row| row.get(0))?;
        let foreign_keys: i64 =
            connection.query_row("PRAGMA foreign_keys", [], |row| row.get(0))?;
        let trusted_schema: i64 =
            connection.query_row("PRAGMA trusted_schema", [], |row| row.get(0))?;

        if synchronous != 2 {
            return Err(StoreError::InvalidRuntimeSetting("synchronous=FULL"));
        }
        if foreign_keys != 1 {
            return Err(StoreError::InvalidRuntimeSetting("foreign_keys=ON"));
        }
        if trusted_schema != 0 {
            return Err(StoreError::InvalidRuntimeSetting("trusted_schema=OFF"));
        }

        apply_migrations(&mut connection)?;

        Ok(Self {
            connection: Mutex::new(connection),
            sqlite_version,
        })
    }

    /// Return the SQLite library version used by this connection.
    pub fn sqlite_version(&self) -> &str {
        &self.sqlite_version
    }

    /// Return the highest successfully applied schema migration.
    pub fn schema_version(&self) -> Result<i64, StoreError> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| StoreError::Unavailable)?;
        Ok(connection.query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
            [],
            |row| row.get(0),
        )?)
    }

    /// Run SQLite's structural integrity check. This does not prove freshness
    /// or anti-rollback; those require a separate trusted anchor.
    pub fn integrity_check(&self) -> Result<(), StoreError> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| StoreError::Unavailable)?;
        let result: String =
            connection.query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
        if result == "ok" {
            Ok(())
        } else {
            Err(StoreError::IntegrityCheckFailed(result))
        }
    }
}

fn apply_migration_v2(transaction: &rusqlite::Transaction<'_>) -> Result<(), StoreError> {
    transaction.execute_batch(MIGRATION_V2)?;
    let now = current_unix_seconds()?;
    let checksum = digest(&SHA256, MIGRATION_V2.as_bytes());
    transaction.execute(
        "INSERT INTO schema_migrations(version, checksum, applied_at) VALUES (?1, ?2, ?3)",
        params![2_i64, checksum.as_ref(), now],
    )?;
    Ok(())
}

fn parse_sqlite_version(value: &str) -> Option<(u32, u32, u32)> {
    let mut components = value.split('.');
    let major = components.next()?.parse().ok()?;
    let minor = components.next()?.parse().ok()?;
    let patch = components.next()?.parse().ok()?;
    if components.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

fn apply_migrations(connection: &mut Connection) -> Result<(), StoreError> {
    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    transaction.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            version INTEGER PRIMARY KEY CHECK (version > 0),
            checksum BLOB NOT NULL CHECK (length(checksum) = 32),
            applied_at INTEGER NOT NULL CHECK (applied_at >= 0)
        ) STRICT;",
    )?;

    let mut statement =
        transaction.prepare("SELECT version, checksum FROM schema_migrations ORDER BY version")?;
    let rows = statement.query_map([], |row| {
        Ok((row.get::<_, i64>(0)?, row.get::<_, Vec<u8>>(1)?))
    })?;
    let mut applied = Vec::new();
    for row in rows {
        applied.push(row?);
    }
    drop(statement);

    let expected_v1 = digest(&SHA256, MIGRATION_V1.as_bytes());
    let expected_v2 = digest(&SHA256, MIGRATION_V2.as_bytes());

    if let Some((version, _)) = applied.last()
        && *version > 2
    {
        return Err(StoreError::UnsupportedSchemaVersion(*version));
    }

    match applied.as_slice() {
        [] => {
            transaction.execute_batch(MIGRATION_V1)?;
            let now = current_unix_seconds()?;
            transaction.execute(
                "INSERT INTO schema_migrations(version, checksum, applied_at) VALUES (?1, ?2, ?3)",
                params![1_i64, expected_v1.as_ref(), now],
            )?;
            apply_migration_v2(&transaction)?;
        }
        [(1, checksum)] if checksum.as_slice() == expected_v1.as_ref() => {
            apply_migration_v2(&transaction)?;
        }
        [(1, checksum_v1), (2, checksum_v2)]
            if checksum_v1.as_slice() == expected_v1.as_ref()
                && checksum_v2.as_slice() == expected_v2.as_ref() => {}
        _ => return Err(StoreError::MigrationChecksumMismatch),
    }

    transaction.commit()?;
    Ok(())
}

fn current_unix_seconds() -> Result<i64, StoreError> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| StoreError::ClockBeforeEpoch)?
        .as_secs();
    i64::try_from(now).map_err(|_| StoreError::ClockBeforeEpoch)
}


