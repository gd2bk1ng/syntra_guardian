//! Isolated, single-host durable state foundation for SyntraKey.
//!
//! This crate owns its SQLite connection and schema. It exposes narrow typed
//! registration/challenge operations and an atomic verified-authentication
//! state commit, but no raw connection, arbitrary SQL, grant issuance, or
//! operation dispatch. The RP service is not wired to browser ingress.

#![forbid(unsafe_code)]
#![cfg(unix)]

// The prototype is compiled and tested in isolation before coordinator integration.
#[cfg(target_os = "linux")]
#[allow(dead_code)]
mod writer_lease;

#[cfg(target_os = "linux")]
#[allow(dead_code)]
mod read_only_inspection;

use std::error::Error;
use std::fmt::{Display, Formatter};
use std::fs::{self, OpenOptions};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use ring::digest::{SHA256, digest};
use rusqlite::{Connection, OpenFlags, OptionalExtension, TransactionBehavior, params};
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
ALTER TABLE principals ADD COLUMN trust_epoch INTEGER NOT NULL DEFAULT 1 CHECK (trust_epoch > 0);
CREATE TRIGGER principals_trust_epoch_monotonic
BEFORE UPDATE OF trust_epoch ON principals
WHEN NEW.trust_epoch <= OLD.trust_epoch
BEGIN SELECT RAISE(ABORT, 'principal trust epoch must increase'); END;
CREATE TRIGGER principals_revocation_monotonic
BEFORE UPDATE OF status ON principals
WHEN OLD.status = 'revoked' AND NEW.status <> OLD.status
BEGIN SELECT RAISE(ABORT, 'principal revocation is monotonic'); END;
CREATE TRIGGER principal_revocation_advances_trust_epoch
AFTER UPDATE OF status ON principals
WHEN OLD.status = 'active' AND NEW.status = 'revoked'
BEGIN
    UPDATE principals SET trust_epoch = trust_epoch + 1
    WHERE principal_id = NEW.principal_id;
END;
CREATE TRIGGER credential_revocation_advances_trust_epoch
AFTER UPDATE OF revoked_at ON credentials
WHEN OLD.revoked_at IS NULL AND NEW.revoked_at IS NOT NULL
BEGIN
    UPDATE principals SET trust_epoch = trust_epoch + 1
    WHERE principal_id = NEW.principal_id;
END;
ALTER TABLE authorization_events
    ADD COLUMN outcome TEXT NOT NULL DEFAULT 'allow' CHECK (outcome IN ('allow', 'deny'));
ALTER TABLE authorization_events
    ADD COLUMN denial_reason TEXT CHECK (
        denial_reason IS NULL OR denial_reason IN (
            'challenge_binding_mismatch', 'challenge_expired', 'principal_revoked',
            'credential_revoked', 'credential_state_stale', 'trust_epoch_changed',
            'scope_mismatch', 'counter_anomaly', 'approval_missing', 'approval_invalid',
            'user_verification_required', 'policy_denied'
        )
    );
CREATE TRIGGER authorization_event_outcome_valid
BEFORE INSERT ON authorization_events
WHEN NOT (
    (NEW.outcome = 'allow' AND NEW.denial_reason IS NULL)
    OR (NEW.outcome = 'deny' AND NEW.denial_reason IS NOT NULL)
)
BEGIN SELECT RAISE(ABORT, 'authorization event outcome and denial reason disagree'); END;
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
BEGIN SELECT RAISE(ABORT, 'grant requires a matching allowed authorization event'); END;
"#;

const MIGRATION_V3: &str = r#"
ALTER TABLE credentials
    ADD COLUMN credential_state BLOB
    CHECK (credential_state IS NULL OR length(credential_state) BETWEEN 1 AND 65536);

ALTER TABLE approval_challenges
    ADD COLUMN request_digest BLOB NOT NULL
    DEFAULT X'0000000000000000000000000000000000000000000000000000000000000000'
    CHECK (length(request_digest) = 32);

ALTER TABLE authorization_events
    ADD COLUMN request_digest BLOB NOT NULL
    DEFAULT X'0000000000000000000000000000000000000000000000000000000000000000'
    CHECK (length(request_digest) = 32);

DROP TRIGGER challenge_consumption_monotonic;
CREATE TRIGGER challenge_consumption_monotonic
BEFORE UPDATE OF consumed_at ON approval_challenges
WHEN (OLD.consumed_at IS NOT NULL AND NEW.consumed_at IS NOT OLD.consumed_at)
    OR (NEW.consumed_at IS NOT NULL AND NEW.consumed_at < OLD.created_at)
BEGIN
    SELECT RAISE(ABORT, 'challenge consumption is monotonic and not backdated');
END;

DROP TRIGGER challenge_binding_immutable;
CREATE TRIGGER challenge_binding_immutable
BEFORE UPDATE OF challenge_digest, principal_id, credential_id_digest, request_id,
                 session_id, purpose, scope_digest, trust_epoch, expires_at,
                 request_digest, created_at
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
    OR NEW.request_digest IS NOT OLD.request_digest
    OR NEW.created_at IS NOT OLD.created_at
BEGIN
    SELECT RAISE(ABORT, 'challenge binding is immutable');
END;

DROP TRIGGER authorization_event_requires_consumed_challenge;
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
      AND challenge.request_digest = NEW.request_digest
)
BEGIN
    SELECT RAISE(ABORT, 'authorization event requires matching consumed challenge');
END;
"#;

const MIGRATION_V4: &str = r#"
CREATE TRIGGER credentials_no_delete
BEFORE DELETE ON credentials
BEGIN
    SELECT RAISE(ABORT, 'credentials are revoked, not deleted');
END;
"#;

#[derive(Debug)]
pub enum StoreError {
    Io(std::io::Error),
    Sqlite(rusqlite::Error),
    UnsafeStateDirectory,
    UnsafeDatabaseFile,
    DatabaseNotFound,
    DatabaseAlreadyExists,
    UnexpectedStateDirectoryContents,
    UnsupportedSqliteVersion(String),
    InvalidRuntimeSetting(&'static str),
    MigrationChecksumMismatch,
    UnsupportedSchemaVersion(i64),
    IntegrityCheckFailed(String),
    ClockBeforeEpoch,
    InvalidInput(&'static str),
    PrincipalNotActive,
    CredentialNotFound,
    ChallengeNotFound,
    ChallengeAlreadyConsumed,
    WrongChallengePurpose,
    CredentialStateConflict,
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
            Self::DatabaseNotFound => {
                formatter.write_str("durable database is missing; explicit bootstrap is required")
            }
            Self::DatabaseAlreadyExists => formatter
                .write_str("durable database already exists; initialization is not permitted"),
            Self::UnexpectedStateDirectoryContents => {
                formatter.write_str("new store initialization requires an empty state directory")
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
            Self::InvalidInput(field) => {
                write!(formatter, "durable-store input is invalid: {field}")
            }
            Self::PrincipalNotActive => formatter.write_str("principal is not active"),
            Self::CredentialNotFound => formatter.write_str("credential is not available"),
            Self::ChallengeNotFound => {
                formatter.write_str("authentication challenge was not found")
            }
            Self::ChallengeAlreadyConsumed => {
                formatter.write_str("authentication challenge is already consumed")
            }
            Self::WrongChallengePurpose => {
                formatter.write_str("challenge purpose does not permit authentication")
            }
            Self::CredentialStateConflict => {
                formatter.write_str("credential state changed during authentication commit")
            }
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

/// Denial categories persisted for a cryptographically verified assertion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthenticationDenialReason {
    ChallengeBindingMismatch,
    ChallengeExpired,
    PrincipalRevoked,
    CredentialRevoked,
    CredentialStateStale,
    TrustEpochChanged,
    ScopeMismatch,
    CounterAnomaly,
    ApprovalMissing,
    ApprovalInvalid,
    UserVerificationRequired,
    PolicyDenied,
}

impl AuthenticationDenialReason {
    fn as_str(self) -> &'static str {
        match self {
            Self::ChallengeBindingMismatch => "challenge_binding_mismatch",
            Self::ChallengeExpired => "challenge_expired",
            Self::PrincipalRevoked => "principal_revoked",
            Self::CredentialRevoked => "credential_revoked",
            Self::CredentialStateStale => "credential_state_stale",
            Self::TrustEpochChanged => "trust_epoch_changed",
            Self::ScopeMismatch => "scope_mismatch",
            Self::CounterAnomaly => "counter_anomaly",
            Self::ApprovalMissing => "approval_missing",
            Self::ApprovalInvalid => "approval_invalid",
            Self::UserVerificationRequired => "user_verification_required",
            Self::PolicyDenied => "policy_denied",
        }
    }
}

/// Server-created principal identity.
pub struct PrincipalRegistration {
    pub principal_id: String,
    pub created_at: i64,
}

/// A verified credential ready to be persisted after registration.
pub struct CredentialRegistration {
    pub credential_id: String,
    pub principal_id: String,
    pub credential_id_digest: [u8; 32],
    pub public_key: Vec<u8>,
    pub credential_state: Vec<u8>,
    pub sign_count: u32,
    pub backup_eligible: bool,
    pub backup_state: bool,
    pub created_at: i64,
}

/// Current trusted credential material loaded from the durable store.
/// The snapshot is a point-in-time view; callers must pass its state version
/// back to the atomic commit API, which rechecks it under a write transaction.
pub struct CredentialSnapshot {
    pub credential_id: String,
    pub principal_id: String,
    pub credential_id_digest: [u8; 32],
    pub public_key: Vec<u8>,
    pub credential_state: Vec<u8>,
    pub sign_count: u32,
    pub backup_eligible: bool,
    pub backup_state: bool,
    pub state_version: i64,
    pub principal_trust_epoch: i64,
}

/// Exact server-owned binding for an authentication ceremony.
pub struct AuthenticationChallenge {
    pub challenge_id: String,
    pub challenge_digest: [u8; 32],
    pub principal_id: String,
    pub credential_id_digest: [u8; 32],
    pub request_id: String,
    pub session_id: String,
    pub request_digest: [u8; 32],
    pub scope_digest: [u8; 32],
    pub trust_epoch: i64,
    pub expires_at: i64,
    pub created_at: i64,
}

/// Values copied only from the selected adapter's opaque verification result.
pub struct VerifiedCredentialUpdate {
    /// Digest of the credential ID returned by the cryptographic verifier.
    pub verified_credential_id_digest: [u8; 32],
    pub credential_state: Vec<u8>,
    pub sign_count: u32,
    pub backup_eligible: bool,
    pub backup_state: bool,
    pub user_verified: bool,
}

/// Coordinator-owned expected binding and one verified WebAuthn result.
pub struct AuthenticationCommit {
    pub challenge_id: String,
    pub challenge_digest: [u8; 32],
    pub principal_id: String,
    pub credential_id_digest: [u8; 32],
    pub request_id: String,
    pub session_id: String,
    pub request_digest: [u8; 32],
    pub scope_digest: [u8; 32],
    pub trust_epoch: i64,
    pub expected_credential_state_version: i64,
    pub event_id: String,
    /// One trusted clock sample used for expiry and all committed timestamps.
    pub created_at: i64,
    pub verified: VerifiedCredentialUpdate,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthenticationCommitOutcome {
    Authenticated {
        event_id: String,
    },
    Denied {
        event_id: String,
        reason: AuthenticationDenialReason,
    },
}

/// Verified head of the append-only evidence chain.
///
/// An empty chain is represented by sequence zero and the all-zero digest.
/// This value can be compared with an independently stored anchor, but is not
/// itself an anti-rollback anchor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EvidenceChainHead {
    pub sequence: u64,
    pub digest: [u8; 32],
}

/// A single-connection, single-host durable store.
///
/// The connection is private and serialized. Authentication allow/deny events
/// are recorded only by the atomic authentication commit; this crate does not
/// issue grants or dispatch operations.
pub struct DurableStore {
    connection: Mutex<Connection>,
    sqlite_version: String,
}

impl DurableStore {
    /// Explicitly initialize a brand-new store in an empty, pre-provisioned directory.
    /// The directory must be owned by the effective service UID and inaccessible
    /// to group/other users.
    ///
    /// This must be called only by a separately authorized first-time bootstrap path
    /// after its external trust/anti-rollback anchor is established. Normal service
    /// startup must use `open_existing` and must never create a missing database.
    pub fn initialize_new(state_directory: &Path) -> Result<Self, StoreError> {
        Self::open_internal(state_directory, true)
    }

    /// Open an existing store. Missing state is a hard failure, never a request
    /// to initialize a replacement database.
    pub fn open_existing(state_directory: &Path) -> Result<Self, StoreError> {
        Self::open_internal(state_directory, false)
    }

    fn open_internal(state_directory: &Path, initialize_new: bool) -> Result<Self, StoreError> {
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
                    || metadata.nlink() != 1
                    || metadata.permissions().mode() & 0o077 != 0
                    || metadata.permissions().mode() & 0o600 != 0o600
                {
                    return Err(StoreError::UnsafeDatabaseFile);
                }
                if initialize_new {
                    return Err(StoreError::DatabaseAlreadyExists);
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                if !initialize_new {
                    return Err(StoreError::DatabaseNotFound);
                }
                let mut entries = fs::read_dir(&state_directory)?;
                if entries.next().transpose()?.is_some() {
                    return Err(StoreError::UnexpectedStateDirectoryContents);
                }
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

        let store = Self {
            connection: Mutex::new(connection),
            sqlite_version,
        };
        // Never hand a caller a writable store until SQLite structure,
        // the evidence chain, and complete credential-record snapshots have been checked.
        // This does not establish freshness or protect against rollback without an anchor.
        store.integrity_check()?;
        store.verify_evidence_chain()?;
        store.verify_credential_record_snapshots()?;
        Ok(store)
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

    /// Insert a new active principal with trust epoch 1.
    pub fn create_principal(&self, registration: PrincipalRegistration) -> Result<(), StoreError> {
        if !valid_identifier(&registration.principal_id, 128) || registration.created_at < 0 {
            return Err(StoreError::InvalidInput("principal registration"));
        }
        let mut connection = self
            .connection
            .lock()
            .map_err(|_| StoreError::Unavailable)?;
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        transaction.execute(
            "INSERT INTO principals(principal_id, status, created_at)
             VALUES (?1, 'active', ?2)",
            params![registration.principal_id, registration.created_at],
        )?;
        let created_at = registration.created_at.to_be_bytes();
        let payload_digest = state_mutation_payload_digest(
            "principal_created",
            &[registration.principal_id.as_bytes(), &created_at],
        );
        let event_id = format!("principal:{}", registration.principal_id);
        append_evidence_event(
            &transaction,
            &event_id,
            "principal_created",
            &registration.principal_id,
            payload_digest.as_ref(),
            registration.created_at,
        )?;
        transaction.commit()?;
        Ok(())
    }

    /// Persist a credential only after its registration ceremony was verified.
    pub fn register_credential(
        &self,
        registration: CredentialRegistration,
    ) -> Result<(), StoreError> {
        if !valid_identifier(&registration.credential_id, 256)
            || !valid_identifier(&registration.principal_id, 128)
            || !valid_digest(&registration.credential_id_digest)
            || registration.public_key.is_empty()
            || registration.public_key.len() > 8_192
            || registration.credential_state.is_empty()
            || registration.credential_state.len() > 65_536
            || (registration.backup_state && !registration.backup_eligible)
            || registration.created_at < 0
        {
            return Err(StoreError::InvalidInput("credential registration"));
        }

        let mut connection = self
            .connection
            .lock()
            .map_err(|_| StoreError::Unavailable)?;
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let principal: Option<(String, i64)> = transaction
            .query_row(
                "SELECT status, created_at FROM principals WHERE principal_id = ?1",
                params![registration.principal_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        match principal {
            Some((status, principal_created_at)) if status == "active" => {
                if registration.created_at < principal_created_at {
                    return Err(StoreError::InvalidInput(
                        "credential registration timestamp",
                    ));
                }
            }
            _ => return Err(StoreError::PrincipalNotActive),
        }

        let public_key_digest = digest(&SHA256, &registration.public_key);
        let credential_state_digest = digest(&SHA256, &registration.credential_state);
        let created_at = registration.created_at.to_be_bytes();
        let sign_count = registration.sign_count.to_be_bytes();
        let payload_digest = state_mutation_payload_digest(
            "credential_registered",
            &[
                registration.credential_id.as_bytes(),
                registration.principal_id.as_bytes(),
                registration.credential_id_digest.as_slice(),
                public_key_digest.as_ref(),
                credential_state_digest.as_ref(),
                &sign_count,
                &[u8::from(registration.backup_eligible)],
                &[u8::from(registration.backup_state)],
                &created_at,
            ],
        );
        transaction.execute(
            "INSERT INTO credentials(
                credential_id, principal_id, credential_id_digest, public_key,
                sign_count, backup_eligible, backup_state, state_version,
                revoked_at, created_at, credential_state
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 1, NULL, ?8, ?9)",
            params![
                registration.credential_id,
                registration.principal_id,
                registration.credential_id_digest.as_slice(),
                registration.public_key,
                i64::from(registration.sign_count),
                if registration.backup_eligible {
                    1_i64
                } else {
                    0_i64
                },
                if registration.backup_state {
                    1_i64
                } else {
                    0_i64
                },
                registration.created_at,
                registration.credential_state,
            ],
        )?;
        let event_id = format!("credential:{}", registration.credential_id);
        append_evidence_event(
            &transaction,
            &event_id,
            "credential_registered",
            &registration.credential_id,
            payload_digest.as_ref(),
            registration.created_at,
        )?;
        append_credential_record_snapshot(
            &transaction,
            registration.credential_id_digest.as_slice(),
            &event_id,
            registration.created_at,
        )?;
        transaction.commit()?;
        Ok(())
    }

    /// Revoke one credential and append its evidence event in the same transaction.
    /// The trust-epoch trigger and evidence append commit or roll back together.
    ///
    /// `revoked_at` must be sampled by the trusted host coordinator, never supplied
    /// by a browser or other untrusted client.
    pub fn revoke_credential(
        &self,
        credential_id_digest: [u8; 32],
        revoked_at: i64,
    ) -> Result<(), StoreError> {
        if !valid_digest(&credential_id_digest) || revoked_at < 0 {
            return Err(StoreError::InvalidInput("credential revocation"));
        }

        let mut connection = self
            .connection
            .lock()
            .map_err(|_| StoreError::Unavailable)?;
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let credential: Option<(String, String, Option<i64>, i64)> = transaction
            .query_row(
                "SELECT credential_id, principal_id, revoked_at, created_at
                 FROM credentials WHERE credential_id_digest = ?1",
                params![credential_id_digest.as_slice()],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .optional()?;
        let (credential_id, principal_id, existing_revocation, credential_created_at) =
            credential.ok_or(StoreError::CredentialNotFound)?;
        if revoked_at < credential_created_at {
            return Err(StoreError::InvalidInput("credential revocation timestamp"));
        }
        if existing_revocation.is_some() {
            return Err(StoreError::CredentialStateConflict);
        }

        let changed = transaction.execute(
            "UPDATE credentials SET revoked_at = ?1
             WHERE credential_id_digest = ?2 AND revoked_at IS NULL",
            params![revoked_at, credential_id_digest.as_slice()],
        )?;
        if changed != 1 {
            return Err(StoreError::CredentialStateConflict);
        }
        let trust_epoch: i64 = transaction.query_row(
            "SELECT trust_epoch FROM principals WHERE principal_id = ?1",
            params![principal_id],
            |row| row.get(0),
        )?;
        let revoked_at_bytes = revoked_at.to_be_bytes();
        let trust_epoch_bytes = trust_epoch.to_be_bytes();
        let payload_digest = state_mutation_payload_digest(
            "credential_revoked",
            &[
                credential_id.as_bytes(),
                principal_id.as_bytes(),
                credential_id_digest.as_slice(),
                &revoked_at_bytes,
                &trust_epoch_bytes,
            ],
        );
        let event_key = digest(&SHA256, credential_id_digest.as_slice());
        let event_suffix: String = event_key
            .as_ref()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        let event_id = format!("credential-revoked:{event_suffix}");
        append_evidence_event(
            &transaction,
            &event_id,
            "credential_revoked",
            &credential_id,
            payload_digest.as_ref(),
            revoked_at,
        )?;
        append_credential_record_snapshot(
            &transaction,
            credential_id_digest.as_slice(),
            &event_id,
            revoked_at,
        )?;
        transaction.commit()?;
        Ok(())
    }

    /// Revoke a principal and append its evidence event in the same transaction.
    ///
    /// `revoked_at` must be sampled by the trusted host coordinator, never supplied
    /// by a browser or other untrusted client.
    pub fn revoke_principal(&self, principal_id: &str, revoked_at: i64) -> Result<(), StoreError> {
        if !valid_identifier(principal_id, 128) || revoked_at < 0 {
            return Err(StoreError::InvalidInput("principal revocation"));
        }

        let mut connection = self
            .connection
            .lock()
            .map_err(|_| StoreError::Unavailable)?;
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let status: Option<(String, i64, i64)> = transaction
            .query_row(
                "SELECT status, trust_epoch, created_at FROM principals WHERE principal_id = ?1",
                params![principal_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?;
        match status {
            Some((_, _, created_at)) if revoked_at < created_at => {
                return Err(StoreError::InvalidInput("principal revocation timestamp"));
            }
            Some((state, _, _)) if state == "active" => {}
            _ => return Err(StoreError::PrincipalNotActive),
        }
        let changed = transaction.execute(
            "UPDATE principals SET status = 'revoked' WHERE principal_id = ?1 AND status = 'active'",
            params![principal_id],
        )?;
        if changed != 1 {
            return Err(StoreError::PrincipalNotActive);
        }
        let trust_epoch: i64 = transaction.query_row(
            "SELECT trust_epoch FROM principals WHERE principal_id = ?1",
            params![principal_id],
            |row| row.get(0),
        )?;
        let revoked_at_bytes = revoked_at.to_be_bytes();
        let trust_epoch_bytes = trust_epoch.to_be_bytes();
        let payload_digest = state_mutation_payload_digest(
            "principal_revoked",
            &[
                principal_id.as_bytes(),
                &revoked_at_bytes,
                &trust_epoch_bytes,
            ],
        );
        let event_key = digest(&SHA256, principal_id.as_bytes());
        let event_suffix: String = event_key
            .as_ref()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        let event_id = format!("principal-revoked:{event_suffix}");
        append_evidence_event(
            &transaction,
            &event_id,
            "principal_revoked",
            principal_id,
            payload_digest.as_ref(),
            revoked_at,
        )?;
        transaction.commit()?;
        Ok(())
    }

    /// Load a non-revoked credential belonging to an active principal.
    ///
    /// The returned state version is advisory until checked again by
    /// commit_authentication; it prevents stale coordinator snapshots from
    /// silently overwriting a newer credential state.
    pub fn load_active_credential(
        &self,
        credential_id_digest: [u8; 32],
    ) -> Result<CredentialSnapshot, StoreError> {
        if !valid_digest(&credential_id_digest) {
            return Err(StoreError::InvalidInput("credential identifier digest"));
        }
        let connection = self
            .connection
            .lock()
            .map_err(|_| StoreError::Unavailable)?;
        let snapshot: Option<CredentialSnapshot> = connection
            .query_row(
                "SELECT c.credential_id, c.principal_id, c.credential_id_digest,
                        c.public_key, c.credential_state, c.sign_count,
                        c.backup_eligible, c.backup_state, c.state_version,
                        p.trust_epoch
                 FROM credentials AS c
                 JOIN principals AS p ON p.principal_id = c.principal_id
                 WHERE c.credential_id_digest = ?1
                   AND c.revoked_at IS NULL
                   AND p.status = 'active'
                   AND c.credential_state IS NOT NULL",
                params![credential_id_digest.as_slice()],
                |row| {
                    let digest: Vec<u8> = row.get(2)?;
                    let digest: [u8; 32] = digest.try_into().map_err(|_| {
                        rusqlite::Error::FromSqlConversionFailure(
                            2,
                            rusqlite::types::Type::Blob,
                            Box::new(std::io::Error::new(
                                std::io::ErrorKind::InvalidData,
                                "credential identifier digest length",
                            )),
                        )
                    })?;
                    let sign_count: u32 = row.get(5)?;
                    let backup_eligible: i64 = row.get(6)?;
                    let backup_state: i64 = row.get(7)?;
                    Ok(CredentialSnapshot {
                        credential_id: row.get(0)?,
                        principal_id: row.get(1)?,
                        credential_id_digest: digest,
                        public_key: row.get(3)?,
                        credential_state: row.get(4)?,
                        sign_count,
                        backup_eligible: backup_eligible == 1,
                        backup_state: backup_state == 1,
                        state_version: row.get(8)?,
                        principal_trust_epoch: row.get(9)?,
                    })
                },
            )
            .optional()?;
        snapshot.ok_or(StoreError::CredentialNotFound)
    }

    /// Persist the exact server-owned binding for one authentication ceremony.
    pub fn create_authentication_challenge(
        &self,
        challenge: AuthenticationChallenge,
    ) -> Result<(), StoreError> {
        if !valid_identifier(&challenge.challenge_id, 128)
            || !valid_digest(&challenge.challenge_digest)
            || !valid_identifier(&challenge.principal_id, 128)
            || !valid_digest(&challenge.credential_id_digest)
            || !valid_identifier(&challenge.request_id, 128)
            || !valid_identifier(&challenge.session_id, 128)
            || !valid_digest(&challenge.request_digest)
            || !valid_digest(&challenge.scope_digest)
            || challenge.trust_epoch <= 0
            || challenge.created_at < 0
            || challenge.expires_at <= challenge.created_at
        {
            return Err(StoreError::InvalidInput("authentication challenge"));
        }

        let mut connection = self
            .connection
            .lock()
            .map_err(|_| StoreError::Unavailable)?;
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let principal: Option<(String, i64, i64)> = transaction
            .query_row(
                "SELECT status, trust_epoch, created_at FROM principals WHERE principal_id = ?1",
                params![challenge.principal_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?;
        match principal {
            Some((status, epoch, principal_created_at))
                if status == "active" && epoch == challenge.trust_epoch =>
            {
                if challenge.created_at < principal_created_at {
                    return Err(StoreError::InvalidInput(
                        "authentication challenge timestamp",
                    ));
                }
            }
            _ => return Err(StoreError::PrincipalNotActive),
        }

        let credential_owner: Option<(String, Option<i64>, bool, i64)> = transaction
            .query_row(
                "SELECT principal_id, revoked_at, credential_state IS NOT NULL, created_at
                 FROM credentials WHERE credential_id_digest = ?1",
                params![challenge.credential_id_digest.as_slice()],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
            )
            .optional()?;
        match credential_owner {
            Some((owner, None, true, credential_created_at)) if owner == challenge.principal_id => {
                if challenge.created_at < credential_created_at {
                    return Err(StoreError::InvalidInput(
                        "authentication challenge timestamp",
                    ));
                }
            }
            Some((owner, None, false, _)) if owner == challenge.principal_id => {
                return Err(StoreError::CredentialStateConflict);
            }
            _ => return Err(StoreError::CredentialNotFound),
        }

        let expires_at = challenge.expires_at.to_be_bytes();
        let created_at = challenge.created_at.to_be_bytes();
        let trust_epoch = challenge.trust_epoch.to_be_bytes();
        let payload_digest = state_mutation_payload_digest(
            "authentication_challenge_created",
            &[
                challenge.challenge_id.as_bytes(),
                challenge.challenge_digest.as_slice(),
                challenge.principal_id.as_bytes(),
                challenge.credential_id_digest.as_slice(),
                challenge.request_id.as_bytes(),
                challenge.session_id.as_bytes(),
                challenge.request_digest.as_slice(),
                challenge.scope_digest.as_slice(),
                &trust_epoch,
                &expires_at,
                &created_at,
            ],
        );
        transaction.execute(
            "INSERT INTO approval_challenges(
                challenge_id, challenge_digest, principal_id, credential_id_digest,
                request_id, session_id, purpose, scope_digest, trust_epoch,
                expires_at, consumed_at, created_at, request_digest
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'authentication', ?7, ?8, ?9, NULL, ?10, ?11)",
            params![
                challenge.challenge_id,
                challenge.challenge_digest.as_slice(),
                challenge.principal_id,
                challenge.credential_id_digest.as_slice(),
                challenge.request_id,
                challenge.session_id,
                challenge.scope_digest.as_slice(),
                challenge.trust_epoch,
                challenge.expires_at,
                challenge.created_at,
                challenge.request_digest.as_slice(),
            ],
        )?;
        let event_id = format!("challenge:{}", challenge.challenge_id);
        append_evidence_event(
            &transaction,
            &event_id,
            "authentication_challenge_created",
            &challenge.challenge_id,
            payload_digest.as_ref(),
            challenge.created_at,
        )?;
        transaction.commit()?;
        Ok(())
    }

    /// Atomically consume a verified authentication challenge, update credential
    /// state on success, record an allow/deny event, and append its evidence row.
    ///
    /// This operation does not issue a grant. It must be called only by the
    /// private RP-service coordinator after the selected adapter returned its
    /// opaque verification result. Invalid cryptographic assertions must never
    /// be passed here; verified assertions that fail policy are durably denied.
    pub fn commit_authentication(
        &self,
        commit: AuthenticationCommit,
    ) -> Result<AuthenticationCommitOutcome, StoreError> {
        if !valid_identifier(&commit.challenge_id, 128)
            || !valid_digest(&commit.challenge_digest)
            || !valid_identifier(&commit.principal_id, 128)
            || !valid_digest(&commit.credential_id_digest)
            || !valid_identifier(&commit.request_id, 128)
            || !valid_identifier(&commit.session_id, 128)
            || !valid_digest(&commit.request_digest)
            || !valid_digest(&commit.scope_digest)
            || commit.trust_epoch <= 0
            || commit.expected_credential_state_version <= 0
            || !valid_identifier(&commit.event_id, 128)
            || commit.created_at < 0
            || !valid_digest(&commit.verified.verified_credential_id_digest)
            || commit.verified.credential_state.len() > 65_536
            || (commit.verified.user_verified && commit.verified.credential_state.is_empty())
        {
            return Err(StoreError::InvalidInput("authentication commit"));
        }

        let mut connection = self
            .connection
            .lock()
            .map_err(|_| StoreError::Unavailable)?;
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let challenge = transaction
            .query_row(
                "SELECT challenge_digest, principal_id, credential_id_digest,
                        request_id, session_id, purpose, scope_digest, trust_epoch,
                        expires_at, consumed_at, created_at, request_digest
                 FROM approval_challenges WHERE challenge_id = ?1",
                params![commit.challenge_id],
                |row| {
                    Ok(StoredChallenge {
                        challenge_id: commit.challenge_id.clone(),
                        challenge_digest: row.get(0)?,
                        principal_id: row.get(1)?,
                        credential_id_digest: row.get(2)?,
                        request_id: row.get(3)?,
                        session_id: row.get(4)?,
                        purpose: row.get(5)?,
                        scope_digest: row.get(6)?,
                        trust_epoch: row.get(7)?,
                        expires_at: row.get(8)?,
                        consumed_at: row.get(9)?,
                        created_at: row.get(10)?,
                        request_digest: row.get(11)?,
                    })
                },
            )
            .optional()?
            .ok_or(StoreError::ChallengeNotFound)?;

        if challenge.consumed_at.is_some() {
            return Err(StoreError::ChallengeAlreadyConsumed);
        }
        if challenge.purpose != "authentication" {
            return Err(StoreError::WrongChallengePurpose);
        }
        if commit.created_at < challenge.created_at {
            return Err(StoreError::InvalidInput("authentication timestamp"));
        }

        let mut denial = None;
        if challenge.challenge_digest.as_slice() != commit.challenge_digest.as_slice()
            || challenge.principal_id != commit.principal_id
            || challenge.credential_id_digest.as_deref()
                != Some(commit.credential_id_digest.as_slice())
            || challenge.request_id != commit.request_id
            || challenge.session_id != commit.session_id
            || challenge.request_digest.as_slice() != commit.request_digest.as_slice()
        {
            denial = Some(AuthenticationDenialReason::ChallengeBindingMismatch);
        } else if challenge.scope_digest.as_slice() != commit.scope_digest.as_slice() {
            denial = Some(AuthenticationDenialReason::ScopeMismatch);
        } else if challenge.trust_epoch != commit.trust_epoch {
            denial = Some(AuthenticationDenialReason::TrustEpochChanged);
        } else if challenge.expires_at <= commit.created_at {
            denial = Some(AuthenticationDenialReason::ChallengeExpired);
        }

        let principal: Option<(String, i64)> = transaction
            .query_row(
                "SELECT status, trust_epoch FROM principals WHERE principal_id = ?1",
                params![challenge.principal_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        if denial.is_none() {
            match principal {
                Some((status, _)) if status == "revoked" => {
                    denial = Some(AuthenticationDenialReason::PrincipalRevoked);
                }
                Some((status, epoch)) if status == "active" && epoch != challenge.trust_epoch => {
                    denial = Some(AuthenticationDenialReason::TrustEpochChanged);
                }
                Some((status, _)) if status == "active" => {}
                _ => denial = Some(AuthenticationDenialReason::PrincipalRevoked),
            }
        }

        let credential_digest = challenge
            .credential_id_digest
            .as_deref()
            .ok_or(StoreError::WrongChallengePurpose)?;
        let credential: Option<StoredCredential> = transaction
            .query_row(
                "SELECT principal_id, sign_count, backup_eligible, backup_state,
                        revoked_at, credential_state
                 FROM credentials WHERE credential_id_digest = ?1",
                params![credential_digest],
                |row| {
                    Ok(StoredCredential {
                        principal_id: row.get(0)?,
                        sign_count: row.get(1)?,
                        backup_eligible: row.get(2)?,
                        backup_state: row.get(3)?,
                        revoked_at: row.get(4)?,
                        credential_state: row.get(5)?,
                    })
                },
            )
            .optional()?;
        if denial.is_none() {
            match credential.as_ref() {
                Some(stored) if stored.revoked_at.is_some() => {
                    denial = Some(AuthenticationDenialReason::CredentialRevoked);
                }
                Some(stored) if stored.principal_id != challenge.principal_id => {
                    denial = Some(AuthenticationDenialReason::CredentialRevoked);
                }
                None => denial = Some(AuthenticationDenialReason::CredentialRevoked),
                _ => {}
            }
        }

        if denial.is_none()
            && commit.verified.verified_credential_id_digest.as_slice() != credential_digest
        {
            denial = Some(AuthenticationDenialReason::ChallengeBindingMismatch);
        }

        if denial.is_none() {
            let stored = credential.as_ref().ok_or(StoreError::CredentialNotFound)?;
            if stored.credential_state.is_none() || commit.expected_credential_state_version <= 0 {
                denial = Some(AuthenticationDenialReason::CredentialStateStale);
            } else if (if commit.verified.backup_eligible {
                1_i64
            } else {
                0_i64
            }) != stored.backup_eligible
                || (commit.verified.backup_state && !commit.verified.backup_eligible)
                || (stored.backup_state != 0 && stored.backup_eligible == 0)
            {
                denial = Some(AuthenticationDenialReason::PolicyDenied);
            } else if !commit.verified.user_verified {
                denial = Some(AuthenticationDenialReason::UserVerificationRequired);
            } else if stored.sign_count > 0
                && u64::from(commit.verified.sign_count) <= stored.sign_count as u64
            {
                denial = Some(AuthenticationDenialReason::CounterAnomaly);
            }
        }

        // State version is read under BEGIN IMMEDIATE, so no other SQLite
        // writer can change it before the conditional update below.
        if denial.is_none() {
            let state_version: i64 = transaction.query_row(
                "SELECT state_version FROM credentials WHERE credential_id_digest = ?1",
                params![credential_digest],
                |row| row.get(0),
            )?;
            if state_version != commit.expected_credential_state_version {
                denial = Some(AuthenticationDenialReason::CredentialStateStale);
            }
        }

        let consumed = transaction.execute(
            "UPDATE approval_challenges SET consumed_at = ?1
             WHERE challenge_id = ?2 AND consumed_at IS NULL",
            params![commit.created_at, commit.challenge_id],
        )?;
        if consumed != 1 {
            return Err(StoreError::ChallengeAlreadyConsumed);
        }

        let outcome = if let Some(reason) = denial {
            ("deny", Some(reason))
        } else {
            let updated = transaction.execute(
                "UPDATE credentials
                 SET credential_state = ?1, sign_count = ?2, backup_state = ?3,
                     state_version = state_version + 1
                 WHERE credential_id_digest = ?4
                   AND principal_id = ?5
                   AND state_version = ?6
                   AND revoked_at IS NULL
                   AND backup_eligible = ?7",
                params![
                    commit.verified.credential_state,
                    i64::from(commit.verified.sign_count),
                    if commit.verified.backup_state {
                        1_i64
                    } else {
                        0_i64
                    },
                    credential_digest,
                    challenge.principal_id,
                    commit.expected_credential_state_version,
                    if commit.verified.backup_eligible {
                        1_i64
                    } else {
                        0_i64
                    },
                ],
            )?;
            if updated != 1 {
                return Err(StoreError::CredentialStateConflict);
            }
            ("allow", None)
        };

        let denial_reason = outcome.1.map(AuthenticationDenialReason::as_str);
        transaction.execute(
            "INSERT INTO authorization_events(
                event_id, challenge_id, request_id, principal_id, credential_id_digest,
                scope_digest, trust_epoch, created_at, outcome, denial_reason, request_digest
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                commit.event_id,
                commit.challenge_id,
                challenge.request_id,
                challenge.principal_id,
                credential_digest,
                challenge.scope_digest,
                challenge.trust_epoch,
                commit.created_at,
                outcome.0,
                denial_reason,
                challenge.request_digest,
            ],
        )?;

        let payload_digest = authentication_payload_digest(
            &challenge,
            outcome.0,
            denial_reason,
            &commit.verified,
            commit.expected_credential_state_version,
            commit.created_at,
        );
        append_evidence_event(
            &transaction,
            &commit.event_id,
            if outcome.0 == "allow" {
                "authentication_allowed"
            } else {
                "authentication_denied"
            },
            &commit.challenge_id,
            payload_digest.as_ref(),
            commit.created_at,
        )?;
        if outcome.0 == "allow" {
            append_credential_record_snapshot(
                &transaction,
                credential_digest,
                &commit.event_id,
                commit.created_at,
            )?;
        }

        transaction.commit()?;
        match outcome.1 {
            Some(reason) => Ok(AuthenticationCommitOutcome::Denied {
                event_id: commit.event_id,
                reason,
            }),
            None => Ok(AuthenticationCommitOutcome::Authenticated {
                event_id: commit.event_id,
            }),
        }
    }

    /// Verify the complete evidence chain from sequence one through its head.
    /// This detects internal edits and gaps, but cannot detect a valid suffix
    /// deletion or replacement of the entire database without an external anchor.
    pub fn verify_evidence_chain(&self) -> Result<EvidenceChainHead, StoreError> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| StoreError::Unavailable)?;
        let mut statement = connection.prepare(
            r#"SELECT sequence, event_id, event_type, entity_id, payload_digest,
                      previous_digest, event_digest, created_at
               FROM evidence_events ORDER BY sequence ASC"#,
        )?;
        let mut rows = statement.query([])?;
        let mut expected_sequence = 1_i64;
        let mut previous_digest = vec![0_u8; 32];
        let mut head = EvidenceChainHead {
            sequence: 0,
            digest: [0_u8; 32],
        };

        while let Some(row) = rows.next()? {
            let sequence: i64 = row.get(0)?;
            let event_id: String = row.get(1)?;
            let event_type: String = row.get(2)?;
            let entity_id: String = row.get(3)?;
            let payload_digest: Vec<u8> = row.get(4)?;
            let stored_previous_digest: Vec<u8> = row.get(5)?;
            let stored_event_digest: Vec<u8> = row.get(6)?;
            let created_at: i64 = row.get(7)?;

            if sequence != expected_sequence {
                return Err(StoreError::IntegrityCheckFailed(
                    "evidence sequence is missing, duplicated, or reordered".to_owned(),
                ));
            }
            if created_at < 0
                || event_id.is_empty()
                || event_type.is_empty()
                || entity_id.is_empty()
                || payload_digest.len() != 32
                || stored_previous_digest.len() != 32
                || stored_event_digest.len() != 32
            {
                return Err(StoreError::IntegrityCheckFailed(
                    "evidence row contains invalid fields".to_owned(),
                ));
            }
            if stored_previous_digest != previous_digest {
                return Err(StoreError::IntegrityCheckFailed(
                    "evidence previous-digest link does not match".to_owned(),
                ));
            }
            let computed = evidence_event_digest(
                sequence,
                &event_id,
                &stored_previous_digest,
                &payload_digest,
                &event_type,
                &entity_id,
                created_at,
            )?;
            if computed.as_ref() != stored_event_digest.as_slice() {
                return Err(StoreError::IntegrityCheckFailed(
                    "evidence event digest does not match its contents".to_owned(),
                ));
            }
            previous_digest = stored_event_digest;
            head = EvidenceChainHead {
                sequence: u64::try_from(sequence).map_err(|_| {
                    StoreError::IntegrityCheckFailed("evidence sequence is invalid".to_owned())
                })?,
                digest: previous_digest.as_slice().try_into().map_err(|_| {
                    StoreError::IntegrityCheckFailed("evidence digest length is invalid".to_owned())
                })?,
            };
            expected_sequence = expected_sequence.checked_add(1).ok_or_else(|| {
                StoreError::IntegrityCheckFailed("evidence sequence overflow".to_owned())
            })?;
        }
        Ok(head)
    }

    fn verify_credential_record_snapshots(&self) -> Result<(), StoreError> {
        let connection = self
            .connection
            .lock()
            .map_err(|_| StoreError::Unavailable)?;
        verify_credential_record_snapshots(&connection)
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

struct StoredCredential {
    principal_id: String,
    sign_count: i64,
    backup_eligible: i64,
    backup_state: i64,
    revoked_at: Option<i64>,
    credential_state: Option<Vec<u8>>,
}

struct StoredChallenge {
    challenge_id: String,
    challenge_digest: Vec<u8>,
    principal_id: String,
    credential_id_digest: Option<Vec<u8>>,
    request_id: String,
    session_id: String,
    purpose: String,
    scope_digest: Vec<u8>,
    trust_epoch: i64,
    expires_at: i64,
    consumed_at: Option<i64>,
    created_at: i64,
    request_digest: Vec<u8>,
}

fn valid_identifier(value: &str, maximum: usize) -> bool {
    !value.is_empty() && value.len() <= maximum && value.bytes().all(|byte| byte.is_ascii_graphic())
}

fn valid_digest(value: &[u8; 32]) -> bool {
    value.iter().any(|byte| *byte != 0)
}

fn append_field(target: &mut Vec<u8>, field: &[u8]) {
    target.extend_from_slice(&(field.len() as u64).to_be_bytes());
    target.extend_from_slice(field);
}

fn state_mutation_payload_digest(event_type: &str, fields: &[&[u8]]) -> ring::digest::Digest {
    let mut payload = Vec::new();
    payload.extend_from_slice(b"syntrakey-state-mutation-v1\0");
    append_field(&mut payload, event_type.as_bytes());
    for field in fields {
        append_field(&mut payload, field);
    }
    digest(&SHA256, &payload)
}

fn authentication_payload_digest(
    challenge: &StoredChallenge,
    outcome: &str,
    denial_reason: Option<&str>,
    update: &VerifiedCredentialUpdate,
    expected_credential_state_version: i64,
    created_at: i64,
) -> ring::digest::Digest {
    let mut payload = Vec::new();
    payload.extend_from_slice(b"syntrakey-auth-decision-v1\0");
    append_field(&mut payload, challenge.challenge_id.as_bytes());
    append_field(&mut payload, challenge.challenge_digest.as_slice());
    append_field(&mut payload, challenge.principal_id.as_bytes());
    append_field(
        &mut payload,
        challenge
            .credential_id_digest
            .as_deref()
            .unwrap_or_default(),
    );
    append_field(&mut payload, challenge.request_id.as_bytes());
    append_field(&mut payload, challenge.session_id.as_bytes());
    append_field(
        &mut payload,
        update.verified_credential_id_digest.as_slice(),
    );
    append_field(&mut payload, challenge.request_digest.as_slice());
    append_field(&mut payload, challenge.scope_digest.as_slice());
    payload.extend_from_slice(&challenge.trust_epoch.to_be_bytes());
    payload.extend_from_slice(&challenge.expires_at.to_be_bytes());
    payload.extend_from_slice(&challenge.created_at.to_be_bytes());
    payload.extend_from_slice(&expected_credential_state_version.to_be_bytes());
    append_field(&mut payload, outcome.as_bytes());
    append_field(&mut payload, denial_reason.unwrap_or_default().as_bytes());
    payload.extend_from_slice(&update.sign_count.to_be_bytes());
    payload.push(u8::from(update.backup_eligible));
    payload.push(u8::from(update.backup_state));
    payload.push(u8::from(update.user_verified));
    let state_digest = digest(&SHA256, update.credential_state.as_slice());
    append_field(&mut payload, state_digest.as_ref());
    payload.extend_from_slice(&created_at.to_be_bytes());
    digest(&SHA256, &payload)
}

fn append_evidence_event(
    transaction: &rusqlite::Transaction<'_>,
    event_id: &str,
    event_type: &str,
    entity_id: &str,
    payload_digest: &[u8],
    created_at: i64,
) -> Result<(), StoreError> {
    let latest: Option<(i64, Vec<u8>)> = transaction
        .query_row(
            "SELECT sequence, event_digest FROM evidence_events
             ORDER BY sequence DESC LIMIT 1",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?;
    let (sequence, previous_digest) = match latest {
        Some((sequence, digest_bytes)) => (
            sequence
                .checked_add(1)
                .ok_or(StoreError::InvalidInput("evidence sequence"))?,
            digest_bytes,
        ),
        None => (1, vec![0_u8; 32]),
    };
    if previous_digest.len() != 32 || payload_digest.len() != 32 {
        return Err(StoreError::IntegrityCheckFailed(
            "evidence digest length is invalid".to_owned(),
        ));
    }

    let event_digest = evidence_event_digest(
        sequence,
        event_id,
        &previous_digest,
        payload_digest,
        event_type,
        entity_id,
        created_at,
    )?;

    transaction.execute(
        "INSERT INTO evidence_events(
            sequence, event_id, event_type, entity_id, payload_digest,
            previous_digest, event_digest, created_at
        ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            sequence,
            event_id,
            event_type,
            entity_id,
            payload_digest,
            previous_digest,
            event_digest.as_ref(),
            created_at,
        ],
    )?;
    Ok(())
}

#[derive(Debug)]
struct CredentialRecordSnapshot {
    credential_id: String,
    principal_id: String,
    credential_id_digest: Vec<u8>,
    public_key: Vec<u8>,
    sign_count: i64,
    backup_eligible: i64,
    backup_state: i64,
    state_version: i64,
    revoked_at: Option<i64>,
    created_at: i64,
    credential_state: Option<Vec<u8>>,
}

fn credential_record_entity_key(credential_id_digest: &[u8]) -> Result<String, StoreError> {
    if credential_id_digest.len() != 32 {
        return Err(StoreError::IntegrityCheckFailed(
            "credential record snapshot identifier is invalid".to_owned(),
        ));
    }
    Ok(credential_id_digest
        .iter()
        .map(|byte| format!("{byte:02X}"))
        .collect())
}

fn load_credential_record_snapshot(
    connection: &Connection,
    credential_id_digest: &[u8],
) -> Result<CredentialRecordSnapshot, StoreError> {
    connection
        .query_row(
            r#"SELECT credential_id, principal_id, credential_id_digest, public_key,
                      sign_count, backup_eligible, backup_state, state_version,
                      revoked_at, created_at, credential_state
               FROM credentials WHERE credential_id_digest = ?1"#,
            params![credential_id_digest],
            |row| {
                Ok(CredentialRecordSnapshot {
                    credential_id: row.get(0)?,
                    principal_id: row.get(1)?,
                    credential_id_digest: row.get(2)?,
                    public_key: row.get(3)?,
                    sign_count: row.get(4)?,
                    backup_eligible: row.get(5)?,
                    backup_state: row.get(6)?,
                    state_version: row.get(7)?,
                    revoked_at: row.get(8)?,
                    created_at: row.get(9)?,
                    credential_state: row.get(10)?,
                })
            },
        )
        .optional()?
        .ok_or(StoreError::IntegrityCheckFailed(
            "credential record snapshot refers to a missing credential".to_owned(),
        ))
}

fn credential_record_snapshot_digest(
    record: &CredentialRecordSnapshot,
) -> Result<ring::digest::Digest, StoreError> {
    if !valid_identifier(&record.credential_id, 256)
        || !valid_identifier(&record.principal_id, 128)
        || record.credential_id_digest.len() != 32
        || record.public_key.is_empty()
        || !(0..=i64::from(u32::MAX)).contains(&record.sign_count)
        || !matches!(record.backup_eligible, 0 | 1)
        || !matches!(record.backup_state, 0 | 1)
        || (record.backup_state == 1 && record.backup_eligible == 0)
        || record.state_version <= 0
        || record.revoked_at.is_some_and(|value| value < 0)
        || record.created_at < 0
        || record.credential_state.as_ref().is_some_and(Vec::is_empty)
    {
        return Err(StoreError::InvalidInput("credential record snapshot"));
    }

    let mut payload = Vec::new();
    payload.extend_from_slice(b"syntrakey-credential-record-snapshot-v1\0");
    append_field(&mut payload, record.credential_id.as_bytes());
    append_field(&mut payload, record.principal_id.as_bytes());
    append_field(&mut payload, &record.credential_id_digest);
    append_field(&mut payload, &record.public_key);
    append_field(&mut payload, &record.sign_count.to_be_bytes());
    append_field(&mut payload, &record.backup_eligible.to_be_bytes());
    append_field(&mut payload, &record.backup_state.to_be_bytes());
    append_field(&mut payload, &record.state_version.to_be_bytes());

    match record.revoked_at {
        Some(value) => {
            append_field(&mut payload, &[1]);
            append_field(&mut payload, &value.to_be_bytes());
        }
        None => append_field(&mut payload, &[0]),
    }
    append_field(&mut payload, &record.created_at.to_be_bytes());
    match record.credential_state.as_deref() {
        Some(state) => {
            append_field(&mut payload, &[1]);
            append_field(&mut payload, state);
        }
        None => append_field(&mut payload, &[0]),
    }
    Ok(digest(&SHA256, &payload))
}

fn append_credential_record_snapshot(
    transaction: &rusqlite::Transaction<'_>,
    credential_id_digest: &[u8],
    source_event_id: &str,
    created_at: i64,
) -> Result<(), StoreError> {
    let record = load_credential_record_snapshot(transaction, credential_id_digest)?;
    let entity_key = credential_record_entity_key(credential_id_digest)?;
    let payload_digest = credential_record_snapshot_digest(&record)?;
    let source_digest = digest(&SHA256, source_event_id.as_bytes());
    let source_key: String = source_digest
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let event_id = format!("credential-record-snapshot:{entity_key}:{source_key}");
    append_evidence_event(
        transaction,
        &event_id,
        "credential_record_snapshot",
        &entity_key,
        payload_digest.as_ref(),
        created_at,
    )
}

fn verify_credential_record_snapshots(connection: &Connection) -> Result<(), StoreError> {
    let mut statement = connection.prepare(
        r#"SELECT credential_id, principal_id, credential_id_digest, public_key,
                  sign_count, backup_eligible, backup_state, state_version,
                  revoked_at, created_at, credential_state,
                  (SELECT payload_digest FROM evidence_events AS event
                   WHERE event.event_type = 'credential_record_snapshot'
                     AND event.entity_id = upper(hex(credentials.credential_id_digest))
                   ORDER BY event.sequence DESC LIMIT 1)
           FROM credentials ORDER BY credential_id"#,
    )?;
    let rows = statement.query_map([], |row| {
        Ok((
            CredentialRecordSnapshot {
                credential_id: row.get(0)?,
                principal_id: row.get(1)?,
                credential_id_digest: row.get(2)?,
                public_key: row.get(3)?,
                sign_count: row.get(4)?,
                backup_eligible: row.get(5)?,
                backup_state: row.get(6)?,
                state_version: row.get(7)?,
                revoked_at: row.get(8)?,
                created_at: row.get(9)?,
                credential_state: row.get(10)?,
            },
            row.get::<_, Option<Vec<u8>>>(11)?,
        ))
    })?;

    for row in rows {
        let (record, expected_digest) = row?;
        let expected = expected_digest.ok_or_else(|| {
            StoreError::IntegrityCheckFailed(
                "credential record evidence snapshot is missing".to_owned(),
            )
        })?;
        let computed = credential_record_snapshot_digest(&record).map_err(|_| {
            StoreError::IntegrityCheckFailed(
                "credential record snapshot inputs are invalid".to_owned(),
            )
        })?;
        if expected.as_slice() != computed.as_ref() {
            return Err(StoreError::IntegrityCheckFailed(
                "credential record does not match its latest evidence snapshot".to_owned(),
            ));
        }
    }
    drop(statement);

    let has_orphan_snapshot: bool = connection.query_row(
        r#"SELECT EXISTS(
               SELECT 1 FROM evidence_events AS event
               LEFT JOIN credentials AS credential
                 ON event.entity_id = upper(hex(credential.credential_id_digest))
               WHERE event.event_type = 'credential_record_snapshot'
                 AND credential.credential_id IS NULL
           )"#,
        [],
        |row| row.get(0),
    )?;
    if has_orphan_snapshot {
        return Err(StoreError::IntegrityCheckFailed(
            "credential record evidence refers to a missing credential".to_owned(),
        ));
    }
    Ok(())
}

fn evidence_event_digest(
    sequence: i64,
    event_id: &str,
    previous_digest: &[u8],
    payload_digest: &[u8],
    event_type: &str,
    entity_id: &str,
    created_at: i64,
) -> Result<ring::digest::Digest, StoreError> {
    if sequence <= 0 || created_at < 0 || previous_digest.len() != 32 || payload_digest.len() != 32
    {
        return Err(StoreError::IntegrityCheckFailed(
            "evidence digest inputs are invalid".to_owned(),
        ));
    }
    let mut envelope = Vec::new();
    envelope.extend_from_slice(b"syntrakey-evidence-chain-v1\0");
    envelope.extend_from_slice(&sequence.to_be_bytes());
    append_field(&mut envelope, event_id.as_bytes());
    append_field(&mut envelope, previous_digest);
    append_field(&mut envelope, payload_digest);
    append_field(&mut envelope, event_type.as_bytes());
    append_field(&mut envelope, entity_id.as_bytes());
    envelope.extend_from_slice(&created_at.to_be_bytes());
    Ok(digest(&SHA256, &envelope))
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
    let expected_v3 = digest(&SHA256, MIGRATION_V3.as_bytes());
    let expected_v4 = digest(&SHA256, MIGRATION_V4.as_bytes());
    if let Some((version, _)) = applied.last()
        && *version > 4
    {
        return Err(StoreError::UnsupportedSchemaVersion(*version));
    }
    match applied.as_slice() {
        [] => {
            transaction.execute_batch(MIGRATION_V1)?;
            record_migration(&transaction, 1, expected_v1.as_ref())?;
            apply_migration_v2(&transaction)?;
            apply_migration_v3(&transaction)?;
            apply_migration_v4(&transaction)?;
        }
        [(1, checksum_v1)] if checksum_v1.as_slice() == expected_v1.as_ref() => {
            apply_migration_v2(&transaction)?;
            apply_migration_v3(&transaction)?;
            apply_migration_v4(&transaction)?;
        }
        [(1, checksum_v1), (2, checksum_v2)]
            if checksum_v1.as_slice() == expected_v1.as_ref()
                && checksum_v2.as_slice() == expected_v2.as_ref() =>
        {
            apply_migration_v3(&transaction)?;
            apply_migration_v4(&transaction)?;
        }
        [(1, checksum_v1), (2, checksum_v2), (3, checksum_v3)]
            if checksum_v1.as_slice() == expected_v1.as_ref()
                && checksum_v2.as_slice() == expected_v2.as_ref()
                && checksum_v3.as_slice() == expected_v3.as_ref() =>
        {
            apply_migration_v4(&transaction)?;
        }
        [
            (1, checksum_v1),
            (2, checksum_v2),
            (3, checksum_v3),
            (4, checksum_v4),
        ] if checksum_v1.as_slice() == expected_v1.as_ref()
            && checksum_v2.as_slice() == expected_v2.as_ref()
            && checksum_v3.as_slice() == expected_v3.as_ref()
            && checksum_v4.as_slice() == expected_v4.as_ref() => {}
        _ => return Err(StoreError::MigrationChecksumMismatch),
    }
    transaction.commit()?;
    Ok(())
}

fn record_migration(
    transaction: &rusqlite::Transaction<'_>,
    version: i64,
    checksum: &[u8],
) -> Result<(), StoreError> {
    let now = current_unix_seconds()?;
    transaction.execute(
        "INSERT INTO schema_migrations(version, checksum, applied_at) VALUES (?1, ?2, ?3)",
        params![version, checksum, now],
    )?;
    Ok(())
}

fn apply_migration_v2(transaction: &rusqlite::Transaction<'_>) -> Result<(), StoreError> {
    transaction.execute_batch(MIGRATION_V2)?;
    let checksum = digest(&SHA256, MIGRATION_V2.as_bytes());
    record_migration(transaction, 2, checksum.as_ref())
}

fn apply_migration_v3(transaction: &rusqlite::Transaction<'_>) -> Result<(), StoreError> {
    transaction.execute_batch(MIGRATION_V3)?;
    let checksum = digest(&SHA256, MIGRATION_V3.as_bytes());
    record_migration(transaction, 3, checksum.as_ref())
}

fn apply_migration_v4(transaction: &rusqlite::Transaction<'_>) -> Result<(), StoreError> {
    transaction.execute_batch(MIGRATION_V4)?;

    let credentials = {
        let mut statement = transaction
            .prepare("SELECT credential_id_digest FROM credentials ORDER BY credential_id")?;
        let rows = statement.query_map([], |row| row.get::<_, Vec<u8>>(0))?;
        rows.collect::<Result<Vec<_>, _>>()?
    };
    let latest_evidence_time: i64 = transaction.query_row(
        "SELECT COALESCE(MAX(created_at), 0) FROM evidence_events",
        [],
        |row| row.get(0),
    )?;
    let snapshot_time = current_unix_seconds()?.max(latest_evidence_time);
    for credential_id_digest in credentials {
        let record = load_credential_record_snapshot(transaction, &credential_id_digest)?;
        append_credential_record_snapshot(
            transaction,
            &credential_id_digest,
            "schema-v4-baseline",
            snapshot_time.max(record.created_at),
        )?;
    }

    let checksum = digest(&SHA256, MIGRATION_V4.as_bytes());
    record_migration(transaction, 4, checksum.as_ref())
}

fn current_unix_seconds() -> Result<i64, StoreError> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| StoreError::ClockBeforeEpoch)?
        .as_secs();
    i64::try_from(now).map_err(|_| StoreError::ClockBeforeEpoch)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_DIRECTORY: AtomicU64 = AtomicU64::new(0);

    struct TestDirectory(std::path::PathBuf);

    impl TestDirectory {
        fn new() -> Self {
            let sequence = NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "syntrakey-durable-store-{}-{sequence}",
                std::process::id()
            ));
            fs::create_dir(&path).expect("create test directory");
            fs::set_permissions(&path, fs::Permissions::from_mode(0o700))
                .expect("restrict test directory");
            Self(path)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TestDirectory {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn insert_principal(connection: &Connection) {
        connection
            .execute(
                "INSERT INTO principals(principal_id, status, created_at) VALUES ('p1', 'active', 1)",
                [],
            )
            .expect("insert principal");
    }

    fn insert_credential(
        connection: &Connection,
        backup_eligible: i64,
        backup_state: i64,
        sign_count: i64,
    ) -> rusqlite::Result<()> {
        insert_credential_named(connection, "c1", backup_eligible, backup_state, sign_count)
    }

    fn insert_credential_named(
        connection: &Connection,
        credential_id: &str,
        backup_eligible: i64,
        backup_state: i64,
        sign_count: i64,
    ) -> rusqlite::Result<()> {
        connection.execute(
            "INSERT INTO credentials(
                credential_id, principal_id, credential_id_digest, public_key,
                sign_count, backup_eligible, backup_state, state_version, created_at
            ) VALUES (?1, 'p1', ?2, X'0102', ?3, ?4, ?5, 1, 1)",
            params![
                credential_id,
                [0x11_u8; 32].as_slice(),
                sign_count,
                backup_eligible,
                backup_state
            ],
        )?;
        Ok(())
    }

    fn setup_authentication_store(initial_counter: u32) -> (TestDirectory, DurableStore) {
        let directory = TestDirectory::new();
        let store = DurableStore::initialize_new(directory.path()).expect("open");
        store
            .create_principal(PrincipalRegistration {
                principal_id: "p-auth".to_owned(),
                created_at: 1,
            })
            .expect("create principal");
        store
            .register_credential(CredentialRegistration {
                credential_id: "credential-auth".to_owned(),
                principal_id: "p-auth".to_owned(),
                credential_id_digest: [0x11; 32],
                public_key: vec![0x22; 32],
                credential_state: b"passkey-state-v1".to_vec(),
                sign_count: initial_counter,
                backup_eligible: true,
                backup_state: false,
                created_at: 1,
            })
            .expect("register credential");
        store
            .create_authentication_challenge(AuthenticationChallenge {
                challenge_id: "challenge-auth".to_owned(),
                challenge_digest: [0x33; 32],
                principal_id: "p-auth".to_owned(),
                credential_id_digest: [0x11; 32],
                request_id: "request-auth".to_owned(),
                session_id: "session-auth".to_owned(),
                request_digest: [0x55; 32],
                scope_digest: [0x44; 32],
                trust_epoch: 1,
                expires_at: 100,
                created_at: 1,
            })
            .expect("create authentication challenge");
        (directory, store)
    }

    #[test]
    fn principal_credential_and_challenge_mutations_are_evidenced_in_order() {
        let (_directory, store) = setup_authentication_store(0);
        let connection = store.connection.lock().expect("connection lock");
        let event_types: Vec<String> = {
            let mut statement = connection
                .prepare("SELECT event_type FROM evidence_events ORDER BY sequence")
                .expect("prepare evidence query");
            let mapped = statement
                .query_map([], |row| row.get(0))
                .expect("query evidence types");
            mapped
                .map(|row| row.expect("evidence event type"))
                .collect()
        };
        assert_eq!(
            event_types,
            vec![
                "principal_created",
                "credential_registered",
                "credential_record_snapshot",
                "authentication_challenge_created",
            ]
        );
        drop(connection);
        let head = store
            .verify_evidence_chain()
            .expect("verify evidence chain");
        assert_eq!(head.sequence, 4);
    }

    fn authentication_commit(
        event_id: &str,
        created_at: i64,
        expected_version: i64,
        user_verified: bool,
        sign_count: u32,
    ) -> AuthenticationCommit {
        AuthenticationCommit {
            challenge_id: "challenge-auth".to_owned(),
            challenge_digest: [0x33; 32],
            principal_id: "p-auth".to_owned(),
            credential_id_digest: [0x11; 32],
            request_id: "request-auth".to_owned(),
            session_id: "session-auth".to_owned(),
            request_digest: [0x55; 32],
            scope_digest: [0x44; 32],
            trust_epoch: 1,
            expected_credential_state_version: expected_version,
            event_id: event_id.to_owned(),
            created_at,
            verified: VerifiedCredentialUpdate {
                verified_credential_id_digest: [0x11; 32],
                credential_state: b"passkey-state-v2".to_vec(),
                sign_count,
                backup_eligible: true,
                backup_state: false,
                user_verified,
            },
        }
    }

    #[test]
    fn open_existing_refuses_to_create_a_missing_database() {
        let directory = TestDirectory::new();
        let database = directory.path().join(DATABASE_FILE);
        assert!(matches!(
            DurableStore::open_existing(directory.path()),
            Err(StoreError::DatabaseNotFound)
        ));
        assert!(!database.exists());
    }

    #[test]
    fn initialize_new_is_explicit_and_cannot_replace_existing_state() {
        let directory = TestDirectory::new();
        let store = DurableStore::initialize_new(directory.path()).expect("initialize new store");
        assert_eq!(store.schema_version().expect("schema version"), 4);
        drop(store);
        let database = directory.path().join(DATABASE_FILE);
        let original_bytes = fs::read(&database).expect("read initialized database");

        assert!(matches!(
            DurableStore::initialize_new(directory.path()),
            Err(StoreError::DatabaseAlreadyExists)
        ));
        assert_eq!(
            fs::read(&database).expect("read database after refused reinitialization"),
            original_bytes
        );
        let reopened = DurableStore::open_existing(directory.path()).expect("open existing store");
        assert_eq!(reopened.schema_version().expect("schema version"), 4);
    }

    #[test]
    fn initialize_new_rejects_nonempty_state_directory_without_database() {
        let directory = TestDirectory::new();
        fs::write(directory.path().join("unexpected-marker"), b"preserve").expect("fixture marker");
        let database = directory.path().join(DATABASE_FILE);
        assert!(matches!(
            DurableStore::initialize_new(directory.path()),
            Err(StoreError::UnexpectedStateDirectoryContents)
        ));
        assert!(!database.exists());
        assert_eq!(
            fs::read(directory.path().join("unexpected-marker")).expect("read marker"),
            b"preserve"
        );
    }

    #[test]
    fn opens_with_required_sqlite_runtime_settings_and_schema() {
        let directory = TestDirectory::new();
        let store = DurableStore::initialize_new(directory.path()).expect("open durable store");
        assert_eq!(store.schema_version().expect("schema version"), 4);
        assert!(
            parse_sqlite_version(store.sqlite_version()).expect("version") >= MIN_SQLITE_VERSION
        );
        store.integrity_check().expect("integrity check");
        let connection = store.connection.lock().expect("connection lock");
        let journal_mode: String = connection
            .query_row("PRAGMA journal_mode", [], |row| row.get(0))
            .expect("journal mode");
        let synchronous: i64 = connection
            .query_row("PRAGMA synchronous", [], |row| row.get(0))
            .expect("synchronous");
        assert_eq!(journal_mode.to_ascii_lowercase(), "wal");
        assert_eq!(synchronous, 2);
    }

    #[test]
    fn migration_checksum_is_verified_on_reopen() {
        let directory = TestDirectory::new();
        {
            let store = DurableStore::initialize_new(directory.path()).expect("open");
            let connection = store.connection.lock().expect("connection lock");
            connection
                .execute(
                    "UPDATE schema_migrations SET checksum = zeroblob(32) WHERE version = 1",
                    [],
                )
                .expect("tamper migration checksum");
        }
        assert!(matches!(
            DurableStore::open_existing(directory.path()),
            Err(StoreError::MigrationChecksumMismatch)
        ));
    }

    #[test]
    fn migration_v4_checksum_is_verified_on_reopen() {
        let directory = TestDirectory::new();
        {
            let store = DurableStore::initialize_new(directory.path()).expect("open");
            let connection = store.connection.lock().expect("connection lock");
            connection
                .execute(
                    "UPDATE schema_migrations SET checksum = zeroblob(32) WHERE version = 4",
                    [],
                )
                .expect("tamper v4 migration checksum");
        }
        assert!(matches!(
            DurableStore::open_existing(directory.path()),
            Err(StoreError::MigrationChecksumMismatch)
        ));
    }

    #[test]
    fn existing_v1_database_is_upgraded_atomically_to_v2() {
        let directory = TestDirectory::new();
        let database_path = directory.path().join(DATABASE_FILE);
        {
            let connection = Connection::open(&database_path).expect("create v1 database");
            connection
                .execute_batch(MIGRATION_V1)
                .expect("apply v1 schema");
            connection.execute(
                "INSERT INTO principals(principal_id, status, created_at) VALUES ('legacy-p1', 'active', 1)",
                [],
            ).expect("insert legacy principal");
            connection
                .execute_batch(
                    "CREATE TABLE schema_migrations (
                    version INTEGER PRIMARY KEY CHECK (version > 0),
                    checksum BLOB NOT NULL CHECK (length(checksum) = 32),
                    applied_at INTEGER NOT NULL CHECK (applied_at >= 0)
                ) STRICT;",
                )
                .expect("create migration history");
            let checksum = digest(&SHA256, MIGRATION_V1.as_bytes());
            connection.execute(
                "INSERT INTO schema_migrations(version, checksum, applied_at) VALUES (1, ?1, 1)",
                params![checksum.as_ref()],
            ).expect("record v1 migration");
        }
        fs::set_permissions(&database_path, fs::Permissions::from_mode(0o600))
            .expect("restrict v1 database permissions");

        let store = DurableStore::open_existing(directory.path()).expect("upgrade v1 database");
        assert_eq!(store.schema_version().expect("schema version"), 4);
        let connection = store.connection.lock().expect("connection lock");
        let trust_epoch: i64 = connection
            .query_row(
                "SELECT trust_epoch FROM principals WHERE principal_id = 'legacy-p1'",
                [],
                |row| row.get(0),
            )
            .expect("read migrated trust epoch");
        assert_eq!(trust_epoch, 1);
    }

    #[test]
    fn migration_v2_checksum_is_verified_on_reopen() {
        let directory = TestDirectory::new();
        {
            let store = DurableStore::initialize_new(directory.path()).expect("open");
            let connection = store.connection.lock().expect("connection lock");
            connection
                .execute(
                    "UPDATE schema_migrations SET checksum = zeroblob(32) WHERE version = 2",
                    [],
                )
                .expect("tamper v2 migration checksum");
        }
        assert!(matches!(
            DurableStore::open_existing(directory.path()),
            Err(StoreError::MigrationChecksumMismatch)
        ));
    }

    #[test]
    fn schema_v2_tracks_trust_epoch_and_denial_events_cannot_issue_grants() {
        let directory = TestDirectory::new();
        let store = DurableStore::initialize_new(directory.path()).expect("open");
        assert_eq!(store.schema_version().expect("schema version"), 4);
        let connection = store.connection.lock().expect("connection lock");
        insert_principal(&connection);
        let epoch: i64 = connection
            .query_row(
                "SELECT trust_epoch FROM principals WHERE principal_id = 'p1'",
                [],
                |row| row.get(0),
            )
            .expect("read initial trust epoch");
        assert_eq!(epoch, 1);
        connection
            .execute(
                "UPDATE principals SET trust_epoch = 2 WHERE principal_id = 'p1'",
                [],
            )
            .expect("advance trust epoch");
        assert!(
            connection
                .execute(
                    "UPDATE principals SET trust_epoch = 1 WHERE principal_id = 'p1'",
                    [],
                )
                .is_err()
        );
        assert!(
            connection
                .execute(
                    "UPDATE principals SET trust_epoch = 2 WHERE principal_id = 'p1'",
                    [],
                )
                .is_err()
        );

        insert_credential(&connection, 1, 0, 0).expect("insert credential");
        connection
            .execute(
                "INSERT INTO approval_challenges(
                challenge_id, challenge_digest, principal_id, credential_id_digest,
                request_id, session_id, purpose, scope_digest, trust_epoch,
                expires_at, consumed_at, created_at
            ) VALUES ('ch-deny', zeroblob(32), 'p1', ?1, 'req-deny', 'session-deny',
                      'authentication', zeroblob(32), 2, 100, 2, 1)",
                params![[0x11_u8; 32].as_slice()],
            )
            .expect("insert consumed denial challenge");
        connection
            .execute(
                "INSERT INTO authorization_events(
                event_id, challenge_id, request_id, principal_id, credential_id_digest,
                scope_digest, trust_epoch, created_at, outcome, denial_reason
            ) VALUES ('event-deny', 'ch-deny', 'req-deny', 'p1', ?1, zeroblob(32),
                      2, 3, 'deny', 'policy_denied')",
                params![[0x11_u8; 32].as_slice()],
            )
            .expect("insert denial event");
        assert!(
            connection
                .execute(
                    "INSERT INTO grants(
                grant_id, authorization_event_id, request_id, scope_digest,
                generation, expires_at, created_at
            ) VALUES ('grant-deny', 'event-deny', 'req-deny', zeroblob(32), 1, 100, 3)",
                    [],
                )
                .is_err()
        );
    }

    #[test]
    fn principal_and_credential_revocation_advance_trust_epoch() {
        let directory = TestDirectory::new();
        let store = DurableStore::initialize_new(directory.path()).expect("open");
        let connection = store.connection.lock().expect("connection lock");
        insert_principal(&connection);
        insert_credential(&connection, 1, 0, 0).expect("insert credential");

        connection
            .execute(
                "UPDATE credentials SET revoked_at = 5 WHERE credential_id = 'c1'",
                [],
            )
            .expect("revoke credential");
        let after_credential_revoke: i64 = connection
            .query_row(
                "SELECT trust_epoch FROM principals WHERE principal_id = 'p1'",
                [],
                |row| row.get(0),
            )
            .expect("read credential-revocation epoch");
        assert_eq!(after_credential_revoke, 2);

        connection
            .execute(
                "UPDATE principals SET status = 'revoked' WHERE principal_id = 'p1'",
                [],
            )
            .expect("revoke principal");
        let after_principal_revoke: i64 = connection
            .query_row(
                "SELECT trust_epoch FROM principals WHERE principal_id = 'p1'",
                [],
                |row| row.get(0),
            )
            .expect("read principal-revocation epoch");
        assert_eq!(after_principal_revoke, 3);
        assert!(
            connection
                .execute(
                    "UPDATE principals SET status = 'active' WHERE principal_id = 'p1'",
                    [],
                )
                .is_err()
        );
    }

    #[test]
    fn revocation_mutations_append_evidence_atomically() {
        let directory = TestDirectory::new();
        let store = DurableStore::initialize_new(directory.path()).expect("open");
        {
            let connection = store.connection.lock().expect("connection lock");
            insert_principal(&connection);
            insert_credential(&connection, 1, 0, 0).expect("insert credential");
        }

        store
            .revoke_credential([0x11_u8; 32], 5)
            .expect("revoke credential");
        store.revoke_principal("p1", 6).expect("revoke principal");
        assert!(matches!(
            store.revoke_credential([0x11_u8; 32], 7),
            Err(StoreError::CredentialStateConflict)
        ));
        assert!(matches!(
            store.revoke_principal("p1", 7),
            Err(StoreError::PrincipalNotActive)
        ));

        let connection = store.connection.lock().expect("connection lock");
        let event_types: Vec<String> = {
            let mut statement = connection
                .prepare("SELECT event_type FROM evidence_events ORDER BY sequence")
                .expect("prepare evidence query");
            let mapped = statement
                .query_map([], |row| row.get(0))
                .expect("query evidence types");
            mapped
                .map(|row| row.expect("evidence event type"))
                .collect()
        };
        assert_eq!(
            event_types,
            [
                "credential_revoked",
                "credential_record_snapshot",
                "principal_revoked"
            ]
        );
        let trust_epoch: i64 = connection
            .query_row(
                "SELECT trust_epoch FROM principals WHERE principal_id = 'p1'",
                [],
                |row| row.get(0),
            )
            .expect("read final trust epoch");
        assert_eq!(trust_epoch, 3);
        drop(connection);

        let head = store
            .verify_evidence_chain()
            .expect("verify revocation evidence");
        assert_eq!(head.sequence, 3);
        drop(store);

        DurableStore::open_existing(directory.path())
            .expect("reopen verifies the revoked credential record snapshot");
    }

    #[test]
    fn credential_rows_cannot_be_physically_deleted() {
        let directory = TestDirectory::new();
        let store = DurableStore::initialize_new(directory.path()).expect("open");
        store
            .create_principal(PrincipalRegistration {
                principal_id: "p-no-delete".to_owned(),
                created_at: 1,
            })
            .expect("create principal");
        store
            .register_credential(CredentialRegistration {
                credential_id: "credential-no-delete".to_owned(),
                principal_id: "p-no-delete".to_owned(),
                credential_id_digest: [0x79; 32],
                public_key: vec![0x7a; 32],
                credential_state: b"provider-state".to_vec(),
                sign_count: 0,
                backup_eligible: false,
                backup_state: false,
                created_at: 2,
            })
            .expect("register credential");

        let connection = store.connection.lock().expect("connection lock");
        assert!(
            connection
                .execute(
                    "DELETE FROM credentials WHERE credential_id = 'credential-no-delete'",
                    [],
                )
                .is_err()
        );
    }

    #[test]
    fn credential_and_challenge_timestamps_cannot_precede_parent_entities() {
        let directory = TestDirectory::new();
        let store = DurableStore::initialize_new(directory.path()).expect("open");
        store
            .create_principal(PrincipalRegistration {
                principal_id: "p-chronology".to_owned(),
                created_at: 10,
            })
            .expect("create principal");

        let registration = |created_at| CredentialRegistration {
            credential_id: "credential-chronology".to_owned(),
            principal_id: "p-chronology".to_owned(),
            credential_id_digest: [0x73; 32],
            public_key: vec![0x74; 32],
            credential_state: b"passkey-state-v1".to_vec(),
            sign_count: 0,
            backup_eligible: false,
            backup_state: false,
            created_at,
        };
        assert!(matches!(
            store.register_credential(registration(9)),
            Err(StoreError::InvalidInput(
                "credential registration timestamp"
            ))
        ));
        store
            .register_credential(registration(11))
            .expect("register credential after principal");

        let challenge = |created_at| AuthenticationChallenge {
            challenge_id: "challenge-chronology".to_owned(),
            challenge_digest: [0x75; 32],
            principal_id: "p-chronology".to_owned(),
            credential_id_digest: [0x73; 32],
            request_id: "request-chronology".to_owned(),
            session_id: "session-chronology".to_owned(),
            request_digest: [0x76; 32],
            scope_digest: [0x77; 32],
            trust_epoch: 1,
            expires_at: 30,
            created_at,
        };
        assert!(matches!(
            store.create_authentication_challenge(challenge(10)),
            Err(StoreError::InvalidInput(
                "authentication challenge timestamp"
            ))
        ));
        store
            .create_authentication_challenge(challenge(11))
            .expect("create challenge after credential");

        let head = store
            .verify_evidence_chain()
            .expect("verify evidence chronology chain");
        assert_eq!(head.sequence, 4);
    }

    #[test]
    fn revocation_timestamps_cannot_precede_entity_creation() {
        let directory = TestDirectory::new();
        let store = DurableStore::initialize_new(directory.path()).expect("open");
        store
            .create_principal(PrincipalRegistration {
                principal_id: "p-time".to_owned(),
                created_at: 10,
            })
            .expect("create principal");
        store
            .register_credential(CredentialRegistration {
                credential_id: "credential-time".to_owned(),
                principal_id: "p-time".to_owned(),
                credential_id_digest: [0x71; 32],
                public_key: vec![0x72; 32],
                credential_state: b"passkey-state-v1".to_vec(),
                sign_count: 0,
                backup_eligible: false,
                backup_state: false,
                created_at: 11,
            })
            .expect("register credential");

        assert!(matches!(
            store.revoke_credential([0x71; 32], 10),
            Err(StoreError::InvalidInput("credential revocation timestamp"))
        ));
        assert!(matches!(
            store.revoke_principal("p-time", 9),
            Err(StoreError::InvalidInput("principal revocation timestamp"))
        ));

        let snapshot = store
            .load_active_credential([0x71; 32])
            .expect("credential remains active");
        assert_eq!(snapshot.principal_id, "p-time");
        let head = store
            .verify_evidence_chain()
            .expect("verify unchanged evidence chain");
        assert_eq!(head.sequence, 3);
    }

    #[test]
    fn revocation_evidence_failure_rolls_back_state_and_trust_epoch() {
        let directory = TestDirectory::new();
        let store = DurableStore::initialize_new(directory.path()).expect("open");
        {
            let connection = store.connection.lock().expect("connection lock");
            insert_principal(&connection);
            insert_credential(&connection, 1, 0, 0).expect("insert credential");
            connection
                .execute_batch(
                    "CREATE TRIGGER reject_revocation_evidence
                     BEFORE INSERT ON evidence_events
                     WHEN NEW.event_type IN ('credential_revoked', 'principal_revoked')
                     BEGIN SELECT RAISE(ABORT, 'injected evidence failure'); END;",
                )
                .expect("install evidence failure trigger");
        }

        assert!(store.revoke_credential([0x11_u8; 32], 5).is_err());
        {
            let connection = store.connection.lock().expect("connection lock");
            let revoked_at: Option<i64> = connection
                .query_row(
                    "SELECT revoked_at FROM credentials WHERE credential_id = 'c1'",
                    [],
                    |row| row.get(0),
                )
                .expect("read credential revocation");
            let trust_epoch: i64 = connection
                .query_row(
                    "SELECT trust_epoch FROM principals WHERE principal_id = 'p1'",
                    [],
                    |row| row.get(0),
                )
                .expect("read trust epoch");
            let evidence_count: i64 = connection
                .query_row("SELECT COUNT(*) FROM evidence_events", [], |row| row.get(0))
                .expect("count evidence events");
            assert_eq!(revoked_at, None);
            assert_eq!(trust_epoch, 1);
            assert_eq!(evidence_count, 0);
            connection
                .execute_batch("DROP TRIGGER reject_revocation_evidence;")
                .expect("remove evidence failure trigger");
        }

        store
            .revoke_credential([0x11_u8; 32], 6)
            .expect("retry revocation after removing injected failure");
        let head = store
            .verify_evidence_chain()
            .expect("verify retried revocation evidence");
        assert_eq!(head.sequence, 2);
    }

    #[test]
    fn authorization_event_outcome_requires_a_bounded_denial_reason() {
        let directory = TestDirectory::new();
        let store = DurableStore::initialize_new(directory.path()).expect("open");
        let connection = store.connection.lock().expect("connection lock");
        insert_principal(&connection);
        insert_credential(&connection, 1, 0, 0).expect("insert credential");
        connection
            .execute(
                "INSERT INTO approval_challenges(
                challenge_id, challenge_digest, principal_id, credential_id_digest,
                request_id, session_id, purpose, scope_digest, trust_epoch,
                expires_at, consumed_at, created_at
            ) VALUES ('ch1', zeroblob(32), 'p1', ?1, 'req1', 'session1',
                      'authentication', zeroblob(32), 1, 100, 2, 1)",
                params![[0x11_u8; 32].as_slice()],
            )
            .expect("insert consumed challenge");
        assert!(
            connection
                .execute(
                    "INSERT INTO authorization_events(
                event_id, challenge_id, request_id, principal_id, credential_id_digest,
                scope_digest, trust_epoch, created_at, outcome
            ) VALUES ('event-invalid', 'ch1', 'req1', 'p1', ?1, zeroblob(32),
                      1, 3, 'deny')",
                    params![[0x11_u8; 32].as_slice()],
                )
                .is_err()
        );
        assert!(
            connection
                .execute(
                    "INSERT INTO authorization_events(
                event_id, challenge_id, request_id, principal_id, credential_id_digest,
                scope_digest, trust_epoch, created_at, outcome, denial_reason
            ) VALUES ('event-invalid-reason', 'ch1', 'req1', 'p1', ?1, zeroblob(32),
                      1, 3, 'deny', 'unbounded-client-text')",
                    params![[0x11_u8; 32].as_slice()],
                )
                .is_err()
        );
    }

    #[test]
    fn migration_v4_backfills_snapshots_for_existing_v3_credentials() {
        let directory = TestDirectory::new();
        {
            let store = DurableStore::initialize_new(directory.path()).expect("open");
            store
                .create_principal(PrincipalRegistration {
                    principal_id: "legacy-v3-principal".to_owned(),
                    created_at: 1,
                })
                .expect("create principal");
            store
                .register_credential(CredentialRegistration {
                    credential_id: "legacy-v3-credential".to_owned(),
                    principal_id: "legacy-v3-principal".to_owned(),
                    credential_id_digest: [0x31; 32],
                    public_key: vec![0x32; 32],
                    credential_state: b"legacy-v3-state".to_vec(),
                    sign_count: 0,
                    backup_eligible: false,
                    backup_state: false,
                    created_at: 2,
                })
                .expect("register credential");
        }

        // A v3 credential may have no opaque provider state yet; migration
        // must still snapshot its complete durable row.
        {
            let connection =
                Connection::open(directory.path().join(DATABASE_FILE)).expect("open fixture db");
            connection
                .execute(
                    "INSERT INTO credentials(
                        credential_id, principal_id, credential_id_digest, public_key,
                        sign_count, backup_eligible, backup_state, state_version, created_at,
                        credential_state
                    ) VALUES ('legacy-v3-null-state', 'legacy-v3-principal', ?1, X'3434',
                              0, 0, 0, 1, 3, NULL)",
                    params![[0x34_u8; 32].as_slice()],
                )
                .expect("insert legacy credential without provider state");
            connection
                .execute_batch(
                    "DROP TRIGGER credentials_no_delete;
                     DROP TRIGGER evidence_events_no_delete;
                     DELETE FROM evidence_events
                       WHERE event_type = 'credential_record_snapshot';
                     UPDATE sqlite_sequence SET seq = 2 WHERE name = 'evidence_events';
                     DELETE FROM schema_migrations WHERE version = 4;",
                )
                .expect("reconstruct v3 schema checkpoint");
        }

        let upgraded =
            DurableStore::open_existing(directory.path()).expect("upgrade v3 credential state");
        assert_eq!(upgraded.schema_version().expect("schema version"), 4);
        let connection = upgraded.connection.lock().expect("connection lock");
        let (snapshot_count, state_snapshot, null_state_snapshot): (i64, Vec<u8>, Vec<u8>) =
            connection
                .query_row(
                    "SELECT
                         COUNT(*),
                         MAX(CASE WHEN entity_id = ?1 THEN payload_digest END),
                         MAX(CASE WHEN entity_id = ?2 THEN payload_digest END)
                     FROM evidence_events WHERE event_type = 'credential_record_snapshot'",
                    params![
                        credential_record_entity_key(&[0x31; 32]).unwrap(),
                        credential_record_entity_key(&[0x34; 32]).unwrap()
                    ],
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
                )
                .expect("backfilled full-record snapshots");
        assert_eq!(snapshot_count, 2);
        assert_eq!(state_snapshot.len(), 32);
        assert_eq!(null_state_snapshot.len(), 32);
        drop(connection);
        assert_eq!(
            upgraded
                .verify_evidence_chain()
                .expect("verify upgraded chain")
                .sequence,
            4
        );
    }

    #[test]
    fn schema_v3_stores_opaque_credential_state_and_immutable_request_digest() {
        let directory = TestDirectory::new();
        let store = DurableStore::initialize_new(directory.path()).expect("open");
        assert_eq!(store.schema_version().expect("schema version"), 4);
        let connection = store.connection.lock().expect("connection lock");
        insert_principal(&connection);
        insert_credential(&connection, 1, 0, 0).expect("insert credential");
        connection
            .execute(
                "UPDATE credentials SET credential_state = ?1 WHERE credential_id = 'c1'",
                params![b"opaque-passkey-state".as_slice()],
            )
            .expect("store opaque credential state");
        let state: Vec<u8> = connection
            .query_row(
                "SELECT credential_state FROM credentials WHERE credential_id = 'c1'",
                [],
                |row| row.get(0),
            )
            .expect("read opaque credential state");
        assert_eq!(state, b"opaque-passkey-state");

        connection
            .execute(
                "INSERT INTO approval_challenges(
                    challenge_id, challenge_digest, principal_id, credential_id_digest,
                    request_id, session_id, purpose, scope_digest, trust_epoch,
                    expires_at, consumed_at, created_at, request_digest
                ) VALUES ('ch-v3', zeroblob(32), 'p1', ?1, 'req-v3', 'session-v3',
                          'authentication', zeroblob(32), 1, 100, NULL, 1, ?2)",
                params![[0x11_u8; 32].as_slice(), [0x22_u8; 32].as_slice()],
            )
            .expect("insert request-bound challenge");
        assert!(
            connection
                .execute(
                    "UPDATE approval_challenges SET request_digest = zeroblob(32)
                     WHERE challenge_id = 'ch-v3'",
                    [],
                )
                .is_err()
        );
    }

    #[test]
    fn migration_v3_checksum_is_verified_on_reopen() {
        let directory = TestDirectory::new();
        {
            let store = DurableStore::initialize_new(directory.path()).expect("open");
            let connection = store.connection.lock().expect("connection lock");
            connection
                .execute(
                    "UPDATE schema_migrations SET checksum = zeroblob(32) WHERE version = 3",
                    [],
                )
                .expect("tamper v3 migration checksum");
        }
        assert!(matches!(
            DurableStore::open_existing(directory.path()),
            Err(StoreError::MigrationChecksumMismatch)
        ));
    }

    #[test]
    fn authentication_commit_atomically_consumes_challenge_updates_credential_and_appends_evidence()
    {
        let (_directory, store) = setup_authentication_store(0);
        let outcome = store
            .commit_authentication(authentication_commit("event-auth", 2, 1, true, 1))
            .expect("commit verified authentication");
        assert_eq!(
            outcome,
            AuthenticationCommitOutcome::Authenticated {
                event_id: "event-auth".to_owned()
            }
        );

        let connection = store.connection.lock().expect("connection lock");
        let consumed_at: Option<i64> = connection
            .query_row(
                "SELECT consumed_at FROM approval_challenges WHERE challenge_id = 'challenge-auth'",
                [],
                |row| row.get(0),
            )
            .expect("read challenge consumption");
        assert_eq!(consumed_at, Some(2));
        let (state, counter, version): (Vec<u8>, i64, i64) = connection
            .query_row(
                "SELECT credential_state, sign_count, state_version
                 FROM credentials WHERE credential_id = 'credential-auth'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .expect("read updated credential");
        assert_eq!(state, b"passkey-state-v2");
        assert_eq!(counter, 1);
        assert_eq!(version, 2);
        let (outcome, denial): (String, Option<String>) = connection
            .query_row(
                "SELECT outcome, denial_reason FROM authorization_events WHERE event_id = 'event-auth'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .expect("read authorization event");
        assert_eq!(outcome, "allow");
        assert_eq!(denial, None);
        let evidence_count: i64 = connection
            .query_row("SELECT COUNT(*) FROM evidence_events", [], |row| row.get(0))
            .expect("count evidence events");
        assert_eq!(evidence_count, 6);
    }

    #[test]
    fn credential_identifier_at_documented_limit_is_snapshotted() {
        let directory = TestDirectory::new();
        let store = DurableStore::initialize_new(directory.path()).expect("open");
        store
            .create_principal(PrincipalRegistration {
                principal_id: "snapshot-limit-principal".to_owned(),
                created_at: 1,
            })
            .expect("create principal");
        let credential_id = "c".repeat(256);
        store
            .register_credential(CredentialRegistration {
                credential_id: credential_id.clone(),
                principal_id: "snapshot-limit-principal".to_owned(),
                credential_id_digest: [0x42; 32],
                public_key: vec![0x43; 32],
                credential_state: b"opaque-provider-state".to_vec(),
                sign_count: 0,
                backup_eligible: false,
                backup_state: false,
                created_at: 2,
            })
            .expect("register maximum-length credential identifier");

        let connection = store.connection.lock().expect("connection lock");
        let snapshot_count: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM evidence_events
                 WHERE event_type = 'credential_record_snapshot'
                   AND entity_id = upper(hex(?1))",
                params![[0x42_u8; 32].as_slice()],
                |row| row.get(0),
            )
            .expect("count credential record snapshots");
        assert_eq!(snapshot_count, 1);
    }

    #[test]
    fn active_credential_snapshot_returns_versioned_state_and_trust_epoch() {
        let (_directory, store) = setup_authentication_store(7);
        let snapshot = store
            .load_active_credential([0x11; 32])
            .expect("load active credential");
        assert_eq!(snapshot.credential_id, "credential-auth");
        assert_eq!(snapshot.principal_id, "p-auth");
        assert_eq!(snapshot.credential_id_digest, [0x11; 32]);
        assert_eq!(snapshot.public_key, vec![0x22; 32]);
        assert_eq!(snapshot.credential_state, b"passkey-state-v1");
        assert_eq!(snapshot.sign_count, 7);
        assert!(snapshot.backup_eligible);
        assert!(!snapshot.backup_state);
        assert_eq!(snapshot.state_version, 1);
        assert_eq!(snapshot.principal_trust_epoch, 1);
    }

    #[test]
    fn active_credential_snapshot_fails_closed_for_revoked_or_legacy_credential() {
        let (_directory, store) = setup_authentication_store(0);
        {
            let connection = store.connection.lock().expect("connection lock");
            connection
                .execute(
                    "UPDATE credentials SET credential_state = NULL
                     WHERE credential_id = 'credential-auth'",
                    [],
                )
                .expect("mark legacy credential");
        }
        assert!(matches!(
            store.load_active_credential([0x11; 32]),
            Err(StoreError::CredentialNotFound)
        ));
        {
            let connection = store.connection.lock().expect("connection lock");
            connection
                .execute(
                    "UPDATE credentials SET credential_state = X'01'
                     WHERE credential_id = 'credential-auth'",
                    [],
                )
                .expect("restore credential state");
            connection
                .execute(
                    "UPDATE credentials SET revoked_at = 3
                     WHERE credential_id = 'credential-auth'",
                    [],
                )
                .expect("revoke credential");
        }
        assert!(matches!(
            store.load_active_credential([0x11; 32]),
            Err(StoreError::CredentialNotFound)
        ));
    }

    #[test]
    fn independent_connections_cannot_consume_one_challenge_twice() {
        use std::sync::{Arc, Barrier};
        use std::thread;

        let (directory, first_store) = setup_authentication_store(0);
        let second_store =
            DurableStore::open_existing(directory.path()).expect("open second connection");
        let barrier = Arc::new(Barrier::new(2));
        let first_barrier = Arc::clone(&barrier);
        let second_barrier = Arc::clone(&barrier);
        let first = thread::spawn(move || {
            first_barrier.wait();
            first_store.commit_authentication(authentication_commit("event-race-a", 2, 1, true, 1))
        });
        let second = thread::spawn(move || {
            second_barrier.wait();
            second_store.commit_authentication(authentication_commit("event-race-b", 2, 1, true, 1))
        });
        let outcomes = [
            first.join().expect("first thread"),
            second.join().expect("second thread"),
        ];
        assert_eq!(
            outcomes
                .iter()
                .filter(|outcome| matches!(
                    outcome,
                    Ok(AuthenticationCommitOutcome::Authenticated { .. })
                ))
                .count(),
            1
        );
        assert_eq!(
            outcomes
                .iter()
                .filter(|outcome| matches!(outcome, Err(StoreError::ChallengeAlreadyConsumed)))
                .count(),
            1
        );
    }

    #[test]
    fn evidence_chain_links_each_authentication_decision_to_the_previous_digest() {
        let (_directory, store) = setup_authentication_store(0);
        store
            .commit_authentication(authentication_commit("event-chain-a", 2, 1, true, 1))
            .expect("first authentication");
        store
            .create_authentication_challenge(AuthenticationChallenge {
                challenge_id: "challenge-chain-b".to_owned(),
                challenge_digest: [0x66; 32],
                principal_id: "p-auth".to_owned(),
                credential_id_digest: [0x11; 32],
                request_id: "request-chain-b".to_owned(),
                session_id: "session-auth".to_owned(),
                request_digest: [0x77; 32],
                scope_digest: [0x44; 32],
                trust_epoch: 1,
                expires_at: 100,
                created_at: 3,
            })
            .expect("second challenge");
        let mut second = authentication_commit("event-chain-b", 4, 2, true, 2);
        second.challenge_id = "challenge-chain-b".to_owned();
        second.challenge_digest = [0x66; 32];
        second.request_id = "request-chain-b".to_owned();
        second.request_digest = [0x77; 32];
        store
            .commit_authentication(second)
            .expect("second authentication");

        let connection = store.connection.lock().expect("connection lock");
        let rows: Vec<(i64, Vec<u8>, Vec<u8>)> = {
            let mut statement = connection
                .prepare(
                    "SELECT sequence, previous_digest, event_digest
                     FROM evidence_events ORDER BY sequence",
                )
                .expect("prepare evidence query");
            let mapped = statement
                .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
                .expect("query evidence");
            mapped.map(|row| row.expect("evidence row")).collect()
        };
        assert_eq!(rows.len(), 9);
        assert_eq!(rows[0].0, 1);
        assert_eq!(rows[8].0, 9);
        assert_eq!(rows[0].1, vec![0_u8; 32]);
        for pair in rows.windows(2) {
            assert_eq!(pair[1].1, pair[0].2);
        }
        drop(connection);
        let head = store
            .verify_evidence_chain()
            .expect("verify evidence chain");
        assert_eq!(head.sequence, 9);
        assert_eq!(head.digest.as_slice(), rows[8].2.as_slice());
    }

    #[test]
    fn evidence_chain_verification_detects_tampered_event_fields() {
        let (_directory, store) = setup_authentication_store(0);
        store
            .commit_authentication(authentication_commit("event-tamper", 2, 1, true, 1))
            .expect("authentication");
        {
            let connection = store.connection.lock().expect("connection lock");
            connection.execute_batch(
                "DROP TRIGGER evidence_events_no_update;\n                 UPDATE evidence_events SET event_type = 'tampered' WHERE sequence = 1;",
            ).expect("tamper fixture");
        }
        assert!(matches!(
            store.verify_evidence_chain(),
            Err(StoreError::IntegrityCheckFailed(_))
        ));
    }

    #[test]
    fn reopening_refuses_a_store_with_a_tampered_evidence_chain() {
        let (directory, store) = setup_authentication_store(0);
        store
            .commit_authentication(authentication_commit("event-reopen-tamper", 2, 1, true, 1))
            .expect("authentication");
        {
            let connection = store.connection.lock().expect("connection lock");
            connection.execute_batch(
                "DROP TRIGGER evidence_events_no_update;\n                 UPDATE evidence_events SET event_type = 'tampered' WHERE sequence = 1;",
            ).expect("tamper fixture");
        }
        drop(store);

        assert!(matches!(
            DurableStore::open_existing(directory.path()),
            Err(StoreError::IntegrityCheckFailed(_))
        ));
    }

    #[test]
    fn reopening_refuses_credential_state_tampering_without_a_matching_snapshot() {
        let (directory, store) = setup_authentication_store(0);
        drop(store);

        {
            let connection =
                Connection::open(directory.path().join(DATABASE_FILE)).expect("open raw db");
            connection
                .execute(
                    "UPDATE credentials SET credential_state = ?1
                     WHERE credential_id = 'credential-auth'",
                    params![b"tampered-credential-state".as_slice()],
                )
                .expect("tamper credential state without touching evidence");
        }

        assert!(matches!(
            DurableStore::open_existing(directory.path()),
            Err(StoreError::IntegrityCheckFailed(_))
        ));
    }

    #[test]
    fn reopening_refuses_credential_counter_and_backup_state_tampering() {
        let (directory, store) = setup_authentication_store(1);
        drop(store);

        {
            let connection =
                Connection::open(directory.path().join(DATABASE_FILE)).expect("open raw db");
            connection
                .execute(
                    "UPDATE credentials SET sign_count = 0, backup_state = 1
                     WHERE credential_id = 'credential-auth'",
                    [],
                )
                .expect("tamper counter and backup state without changing snapshot");
        }

        assert!(matches!(
            DurableStore::open_existing(directory.path()),
            Err(StoreError::IntegrityCheckFailed(_))
        ));
    }

    #[test]
    fn reopening_refuses_credential_public_key_and_revocation_tampering() {
        let (directory, store) = setup_authentication_store(1);
        drop(store);

        {
            let connection =
                Connection::open(directory.path().join(DATABASE_FILE)).expect("open raw db");
            connection
                .execute_batch(
                    "DROP TRIGGER credentials_identity_immutable;
                     DROP TRIGGER credentials_revocation_monotonic;",
                )
                .expect("drop mutation guards for tamper simulation");
            connection
                .execute(
                    "UPDATE credentials SET public_key = X'9988', revoked_at = 5
                     WHERE credential_id = 'credential-auth'",
                    [],
                )
                .expect("tamper key and revocation without changing snapshot");
        }

        assert!(matches!(
            DurableStore::open_existing(directory.path()),
            Err(StoreError::IntegrityCheckFailed(_))
        ));
    }

    #[test]
    fn evidence_chain_verification_detects_missing_prefix_rows() {
        let (_directory, store) = setup_authentication_store(0);
        store
            .commit_authentication(authentication_commit("event-gap-a", 2, 1, true, 1))
            .expect("first authentication");
        store
            .create_authentication_challenge(AuthenticationChallenge {
                challenge_id: "challenge-gap-b".to_owned(),
                challenge_digest: [0x66; 32],
                principal_id: "p-auth".to_owned(),
                credential_id_digest: [0x11; 32],
                request_id: "request-gap-b".to_owned(),
                session_id: "session-auth".to_owned(),
                request_digest: [0x77; 32],
                scope_digest: [0x44; 32],
                trust_epoch: 1,
                expires_at: 100,
                created_at: 3,
            })
            .expect("second challenge");
        let mut second = authentication_commit("event-gap-b", 4, 2, true, 2);
        second.challenge_id = "challenge-gap-b".to_owned();
        second.challenge_digest = [0x66; 32];
        second.request_id = "request-gap-b".to_owned();
        second.request_digest = [0x77; 32];
        store
            .commit_authentication(second)
            .expect("second authentication");
        {
            let connection = store.connection.lock().expect("connection lock");
            connection.execute_batch(
                "DROP TRIGGER evidence_events_no_delete;\n                 DELETE FROM evidence_events WHERE sequence = 1;",
            ).expect("remove prefix fixture");
        }
        assert!(matches!(
            store.verify_evidence_chain(),
            Err(StoreError::IntegrityCheckFailed(_))
        ));
    }

    #[test]
    fn stale_credential_version_and_scope_mismatch_are_durable_denials() {
        let (_directory, stale_store) = setup_authentication_store(0);
        let stale = stale_store
            .commit_authentication(authentication_commit("event-stale-version", 2, 9, true, 1))
            .expect("record stale version denial");
        assert_eq!(
            stale,
            AuthenticationCommitOutcome::Denied {
                event_id: "event-stale-version".to_owned(),
                reason: AuthenticationDenialReason::CredentialStateStale,
            }
        );

        let (_directory, scope_store) = setup_authentication_store(0);
        let mut scope_mismatch = authentication_commit("event-scope-mismatch", 2, 1, true, 1);
        scope_mismatch.scope_digest = [0x88; 32];
        let scope = scope_store
            .commit_authentication(scope_mismatch)
            .expect("record scope mismatch denial");
        assert_eq!(
            scope,
            AuthenticationCommitOutcome::Denied {
                event_id: "event-scope-mismatch".to_owned(),
                reason: AuthenticationDenialReason::ScopeMismatch,
            }
        );
    }

    #[test]
    fn legacy_credential_cannot_receive_a_new_authentication_challenge() {
        let directory = TestDirectory::new();
        let store = DurableStore::initialize_new(directory.path()).expect("open");
        {
            let connection = store.connection.lock().expect("connection lock");
            insert_principal(&connection);
            insert_credential(&connection, 1, 0, 0).expect("insert legacy credential");
        }
        let result = store.create_authentication_challenge(AuthenticationChallenge {
            challenge_id: "legacy-challenge".to_owned(),
            challenge_digest: [0x33; 32],
            principal_id: "p1".to_owned(),
            credential_id_digest: [0x11; 32],
            request_id: "legacy-request".to_owned(),
            session_id: "legacy-session".to_owned(),
            request_digest: [0x55; 32],
            scope_digest: [0x44; 32],
            trust_epoch: 1,
            expires_at: 100,
            created_at: 1,
        });
        assert!(matches!(result, Err(StoreError::CredentialStateConflict)));
    }

    #[test]
    fn verifier_credential_id_mismatch_is_consumed_as_binding_denial() {
        let (_directory, store) = setup_authentication_store(0);
        let mut commit = authentication_commit("event-credential-mismatch", 2, 1, true, 1);
        commit.verified.verified_credential_id_digest = [0x77; 32];
        let outcome = store
            .commit_authentication(commit)
            .expect("record mismatch denial");
        assert_eq!(
            outcome,
            AuthenticationCommitOutcome::Denied {
                event_id: "event-credential-mismatch".to_owned(),
                reason: AuthenticationDenialReason::ChallengeBindingMismatch,
            }
        );
        let connection = store.connection.lock().expect("connection lock");
        let (state, counter, version): (Vec<u8>, i64, i64) = connection
            .query_row(
                "SELECT credential_state, sign_count, state_version
                 FROM credentials WHERE credential_id = 'credential-auth'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .expect("read unchanged credential");
        assert_eq!(state, b"passkey-state-v1");
        assert_eq!(counter, 0);
        assert_eq!(version, 1);
    }

    #[test]
    fn verified_assertion_without_uv_is_consumed_and_recorded_as_denial_without_credential_update()
    {
        let (_directory, store) = setup_authentication_store(0);
        let outcome = store
            .commit_authentication(authentication_commit("event-uv-deny", 2, 1, false, 1))
            .expect("record UV policy denial");
        assert_eq!(
            outcome,
            AuthenticationCommitOutcome::Denied {
                event_id: "event-uv-deny".to_owned(),
                reason: AuthenticationDenialReason::UserVerificationRequired,
            }
        );

        let connection = store.connection.lock().expect("connection lock");
        let (state, counter, version): (Vec<u8>, i64, i64) = connection
            .query_row(
                "SELECT credential_state, sign_count, state_version
                 FROM credentials WHERE credential_id = 'credential-auth'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .expect("read unchanged credential");
        assert_eq!(state, b"passkey-state-v1");
        assert_eq!(counter, 0);
        assert_eq!(version, 1);
        let (outcome, denial): (String, Option<String>) = connection
            .query_row(
                "SELECT outcome, denial_reason FROM authorization_events WHERE event_id = 'event-uv-deny'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .expect("read denial event");
        assert_eq!(outcome, "deny");
        assert_eq!(denial.as_deref(), Some("user_verification_required"));
    }

    #[test]
    fn counter_anomaly_and_expired_challenge_are_one_shot_denials() {
        let (_directory, store) = setup_authentication_store(5);
        let outcome = store
            .commit_authentication(authentication_commit("event-counter-deny", 2, 1, true, 5))
            .expect("record counter anomaly");
        assert_eq!(
            outcome,
            AuthenticationCommitOutcome::Denied {
                event_id: "event-counter-deny".to_owned(),
                reason: AuthenticationDenialReason::CounterAnomaly,
            }
        );

        let (_expired_directory, expired_store) = setup_authentication_store(0);
        let outcome = expired_store
            .commit_authentication(authentication_commit("event-expired", 100, 1, true, 1))
            .expect("record expired challenge");
        assert_eq!(
            outcome,
            AuthenticationCommitOutcome::Denied {
                event_id: "event-expired".to_owned(),
                reason: AuthenticationDenialReason::ChallengeExpired,
            }
        );
    }

    #[test]
    fn evidence_failure_rolls_back_challenge_consumption_credential_update_and_event() {
        let (_directory, store) = setup_authentication_store(0);
        {
            let connection = store.connection.lock().expect("connection lock");
            connection
                .execute_batch(
                    "CREATE TRIGGER test_fail_evidence
                     BEFORE INSERT ON evidence_events
                     BEGIN SELECT RAISE(ABORT, 'injected evidence failure'); END;",
                )
                .expect("install evidence failure trigger");
        }

        assert!(
            store
                .commit_authentication(authentication_commit("event-rollback", 2, 1, true, 1))
                .is_err()
        );

        let connection = store.connection.lock().expect("connection lock");
        let consumed_at: Option<i64> = connection
            .query_row(
                "SELECT consumed_at FROM approval_challenges WHERE challenge_id = 'challenge-auth'",
                [],
                |row| row.get(0),
            )
            .expect("read rolled-back challenge");
        assert_eq!(consumed_at, None);
        let (state, counter, version): (Vec<u8>, i64, i64) = connection
            .query_row(
                "SELECT credential_state, sign_count, state_version
                 FROM credentials WHERE credential_id = 'credential-auth'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .expect("read rolled-back credential");
        assert_eq!(state, b"passkey-state-v1");
        assert_eq!(counter, 0);
        assert_eq!(version, 1);
        let event_count: i64 = connection
            .query_row("SELECT COUNT(*) FROM authorization_events", [], |row| {
                row.get(0)
            })
            .expect("count rolled-back events");
        assert_eq!(event_count, 0);
    }

    #[test]
    fn database_symlinks_are_rejected() {
        use std::os::unix::fs::symlink;
        let directory = TestDirectory::new();
        let target = directory.path().join("outside.sqlite3");
        fs::write(&target, b"not a database").expect("create target");
        symlink(&target, directory.path().join(DATABASE_FILE)).expect("create symlink");
        assert!(matches!(
            DurableStore::open_existing(directory.path()),
            Err(StoreError::UnsafeDatabaseFile)
        ));
    }

    #[test]
    fn state_directory_symlinks_are_rejected_before_canonicalization() {
        use std::os::unix::fs::symlink;

        let target = TestDirectory::new();
        let link = std::env::temp_dir().join(format!(
            "syntrakey-durable-store-link-{}-{}",
            std::process::id(),
            NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed)
        ));
        symlink(target.path(), &link).expect("create state-directory symlink");

        assert!(matches!(
            DurableStore::initialize_new(&link),
            Err(StoreError::UnsafeStateDirectory)
        ));

        fs::remove_file(&link).expect("remove state-directory symlink");
    }

    #[test]
    fn insecure_state_directory_permissions_are_rejected() {
        let directory = TestDirectory::new();
        fs::set_permissions(directory.path(), fs::Permissions::from_mode(0o750))
            .expect("relax permissions");
        assert!(matches!(
            DurableStore::open_existing(directory.path()),
            Err(StoreError::UnsafeStateDirectory)
        ));
    }

    #[test]
    fn credential_counter_accepts_full_u32_and_rejects_out_of_range() {
        let directory = TestDirectory::new();
        let store = DurableStore::initialize_new(directory.path()).expect("open");
        let connection = store.connection.lock().expect("connection lock");
        insert_principal(&connection);
        insert_credential(&connection, 1, 1, i64::from(u32::MAX)).expect("maximum u32 counter");
        assert!(insert_credential_named(&connection, "c2", 1, 1, i64::from(u32::MAX) + 1).is_err());
        assert!(insert_credential_named(&connection, "c3", 1, 1, -1).is_err());
    }

    #[test]
    fn backup_state_cannot_be_true_when_backup_eligibility_is_false() {
        let directory = TestDirectory::new();
        let store = DurableStore::initialize_new(directory.path()).expect("open");
        let connection = store.connection.lock().expect("connection lock");
        insert_principal(&connection);
        assert!(insert_credential(&connection, 0, 1, 0).is_err());
        insert_credential(&connection, 0, 0, 0).expect("valid non-backup credential");
    }

    #[test]
    fn backup_eligibility_is_immutable_after_registration() {
        let directory = TestDirectory::new();
        let store = DurableStore::initialize_new(directory.path()).expect("open");
        let connection = store.connection.lock().expect("connection lock");
        insert_principal(&connection);
        insert_credential(&connection, 1, 0, 0).expect("insert credential");
        assert!(
            connection
                .execute(
                    "UPDATE credentials SET backup_eligible = 0 WHERE credential_id = 'c1'",
                    []
                )
                .is_err()
        );
    }

    #[test]
    fn evidence_rows_are_append_only() {
        let directory = TestDirectory::new();
        let store = DurableStore::initialize_new(directory.path()).expect("open");
        let connection = store.connection.lock().expect("connection lock");
        connection
            .execute(
                "INSERT INTO evidence_events(
                    event_id, event_type, entity_id, payload_digest,
                    previous_digest, event_digest, created_at
                ) VALUES ('e1', 'test', 'entity-1', zeroblob(32), zeroblob(32), zeroblob(32), 1)",
                [],
            )
            .expect("insert evidence");
        assert!(
            connection
                .execute(
                    "UPDATE evidence_events SET event_type = 'changed' WHERE event_id = 'e1'",
                    []
                )
                .is_err()
        );
        assert!(
            connection
                .execute("DELETE FROM evidence_events WHERE event_id = 'e1'", [])
                .is_err()
        );
    }

    #[test]
    fn authorization_events_and_grants_require_matching_consumed_state() {
        let directory = TestDirectory::new();
        let store = DurableStore::initialize_new(directory.path()).expect("open");
        let connection = store.connection.lock().expect("connection lock");
        insert_principal(&connection);
        insert_credential(&connection, 1, 0, 0).expect("insert credential");
        connection
            .execute(
                "INSERT INTO approval_challenges(
                    challenge_id, challenge_digest, principal_id, credential_id_digest,
                    request_id, session_id, purpose, scope_digest, trust_epoch,
                    expires_at, consumed_at, created_at
                ) VALUES ('ch1', zeroblob(32), 'p1', ?1, 'req1', 'session1',
                          'authentication', zeroblob(32), 1, 100, NULL, 1)",
                params![[0x11_u8; 32].as_slice()],
            )
            .expect("insert challenge");

        let insert_event = "INSERT INTO authorization_events(
            event_id, challenge_id, request_id, principal_id, credential_id_digest,
            scope_digest, trust_epoch, created_at
        ) VALUES ('event1', 'ch1', 'req1', 'p1', ?1, zeroblob(32), 1, 2)";
        assert!(
            connection
                .execute(insert_event, params![[0x11_u8; 32].as_slice()])
                .is_err()
        );

        connection
            .execute(
                "UPDATE approval_challenges SET consumed_at = 2 WHERE challenge_id = 'ch1'",
                [],
            )
            .expect("consume challenge");
        connection
            .execute(insert_event, params![[0x11_u8; 32].as_slice()])
            .expect("insert matching authorization event");

        assert!(
            connection
                .execute(
                    "INSERT INTO grants(
                        grant_id, authorization_event_id, request_id, scope_digest,
                        generation, expires_at, created_at
                    ) VALUES ('grant-bad', 'event1', 'different-request', zeroblob(32), 1, 100, 2)",
                    [],
                )
                .is_err()
        );
        connection
            .execute(
                "INSERT INTO grants(
                    grant_id, authorization_event_id, request_id, scope_digest,
                    generation, expires_at, created_at
                ) VALUES ('grant1', 'event1', 'req1', zeroblob(32), 1, 100, 2)",
                [],
            )
            .expect("insert matching grant");
        assert!(
            connection
                .execute(
                    "UPDATE grants SET scope_digest = randomblob(32) WHERE grant_id = 'grant1'",
                    [],
                )
                .is_err()
        );
        assert!(
            connection
                .execute(
                    "DELETE FROM authorization_events WHERE event_id = 'event1'",
                    []
                )
                .is_err()
        );
    }

    #[test]
    fn challenge_consumption_cannot_be_reverted() {
        let directory = TestDirectory::new();
        let store = DurableStore::initialize_new(directory.path()).expect("open");
        let connection = store.connection.lock().expect("connection lock");
        insert_principal(&connection);
        insert_credential(&connection, 1, 0, 0).expect("insert credential");
        connection
            .execute(
                "INSERT INTO approval_challenges(
                    challenge_id, challenge_digest, principal_id, credential_id_digest,
                    request_id, session_id, purpose, scope_digest, trust_epoch,
                    expires_at, consumed_at, created_at
                ) VALUES ('ch1', zeroblob(32), 'p1', ?1, 'req1', 'session1',
                          'authentication', zeroblob(32), 1, 100, NULL, 1)",
                params![[0x11_u8; 32].as_slice()],
            )
            .expect("insert challenge");
        connection
            .execute(
                "UPDATE approval_challenges SET consumed_at = 2 WHERE challenge_id = 'ch1'",
                [],
            )
            .expect("consume challenge");
        assert!(
            connection
                .execute(
                    "UPDATE approval_challenges SET consumed_at = NULL WHERE challenge_id = 'ch1'",
                    []
                )
                .is_err()
        );
    }
}
