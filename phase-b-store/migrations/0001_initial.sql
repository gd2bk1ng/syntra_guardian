-- Phase B Slice C schema v1. This migration runs inside one IMMEDIATE transaction.
CREATE TABLE store_metadata (
    singleton INTEGER PRIMARY KEY CHECK (singleton = 1),
    schema_version INTEGER NOT NULL CHECK (schema_version = 1),
    trust_epoch INTEGER NOT NULL CHECK (trust_epoch >= 0),
    last_trusted_time_ms INTEGER CHECK (last_trusted_time_ms IS NULL OR last_trusted_time_ms >= 0),
    last_evidence_sequence INTEGER NOT NULL DEFAULT 0 CHECK (last_evidence_sequence >= 0),
    evidence_head_digest BLOB CHECK (evidence_head_digest IS NULL OR length(evidence_head_digest) = 32),
    key_id TEXT CHECK (key_id IS NULL OR length(key_id) BETWEEN 1 AND 128),
    recovery_state TEXT NOT NULL DEFAULT 'ready' CHECK (recovery_state IN ('ready', 'recovery_required', 'blocked')),
    created_at_ms INTEGER NOT NULL CHECK (created_at_ms >= 0)
) STRICT;

CREATE TABLE principals (
    principal_id TEXT PRIMARY KEY,
    status TEXT NOT NULL CHECK (status IN ('active', 'revoked')),
    revocation_version INTEGER NOT NULL DEFAULT 0 CHECK (revocation_version >= 0),
    created_at_ms INTEGER NOT NULL CHECK (created_at_ms >= 0)
) STRICT;

CREATE TABLE authenticator_credentials (
    credential_id BLOB PRIMARY KEY CHECK (length(credential_id) BETWEEN 1 AND 1024),
    principal_id TEXT NOT NULL REFERENCES principals(principal_id) ON DELETE RESTRICT,
    public_key BLOB NOT NULL CHECK (length(public_key) BETWEEN 1 AND 8192),
    cose_algorithm INTEGER NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('active', 'revoked')),
    revocation_version INTEGER NOT NULL DEFAULT 0 CHECK (revocation_version >= 0),
    registered_at_ms INTEGER NOT NULL CHECK (registered_at_ms >= 0)
) STRICT;

CREATE TABLE approval_challenges (
    challenge_id TEXT PRIMARY KEY,
    nonce_digest BLOB NOT NULL UNIQUE CHECK (length(nonce_digest) = 32),
    request_id TEXT NOT NULL,
    principal_id TEXT NOT NULL REFERENCES principals(principal_id) ON DELETE RESTRICT,
    scope_digest BLOB NOT NULL CHECK (length(scope_digest) = 32),
    purpose TEXT NOT NULL,
    session_id TEXT NOT NULL,
    origin TEXT NOT NULL,
    rp_id TEXT NOT NULL,
    expires_at_ms INTEGER NOT NULL CHECK (expires_at_ms >= 0),
    trust_epoch INTEGER NOT NULL CHECK (trust_epoch >= 0),
    status TEXT NOT NULL CHECK (status IN ('pending', 'consumed', 'revoked', 'expired')),
    consumed_at_ms INTEGER CHECK (consumed_at_ms IS NULL OR consumed_at_ms >= 0),
    CHECK ((status = 'consumed') = (consumed_at_ms IS NOT NULL))
) STRICT;

CREATE TABLE authorization_events (
    event_id TEXT PRIMARY KEY,
    challenge_id TEXT NOT NULL UNIQUE REFERENCES approval_challenges(challenge_id) ON DELETE RESTRICT,
    request_id TEXT NOT NULL,
    principal_id TEXT NOT NULL REFERENCES principals(principal_id) ON DELETE RESTRICT,
    principal_revocation_version INTEGER NOT NULL DEFAULT 0 CHECK (principal_revocation_version >= 0),
    scope_digest BLOB NOT NULL CHECK (length(scope_digest) = 32),
    credential_id BLOB NOT NULL REFERENCES authenticator_credentials(credential_id) ON DELETE RESTRICT,
    credential_revocation_version INTEGER NOT NULL CHECK (credential_revocation_version >= 0),
    assertion_digest BLOB NOT NULL CHECK (length(assertion_digest) = 32),
    policy_digest BLOB NOT NULL CHECK (length(policy_digest) = 32),
    accepted_at_ms INTEGER NOT NULL CHECK (accepted_at_ms >= 0),
    trust_epoch INTEGER NOT NULL CHECK (trust_epoch >= 0)
) STRICT;

CREATE TABLE grants (
    grant_id TEXT PRIMARY KEY,
    request_id TEXT NOT NULL UNIQUE,
    authorization_event_id TEXT NOT NULL UNIQUE REFERENCES authorization_events(event_id) ON DELETE RESTRICT,
    principal_id TEXT NOT NULL REFERENCES principals(principal_id) ON DELETE RESTRICT,
    canonical_scope BLOB NOT NULL CHECK (length(canonical_scope) BETWEEN 1 AND 1048576),
    scope_digest BLOB NOT NULL CHECK (length(scope_digest) = 32),
    policy_digest BLOB NOT NULL CHECK (length(policy_digest) = 32),
    state TEXT NOT NULL CHECK (state IN ('active', 'revoked', 'expired')),
    generation INTEGER NOT NULL CHECK (generation > 0),
    expires_at_ms INTEGER NOT NULL CHECK (expires_at_ms >= 0),
    total_operations INTEGER NOT NULL CHECK (total_operations >= 0),
    spent_operations INTEGER NOT NULL DEFAULT 0 CHECK (spent_operations >= 0),
    reserved_operations INTEGER NOT NULL DEFAULT 0 CHECK (reserved_operations >= 0),
    CHECK (spent_operations + reserved_operations <= total_operations)
) STRICT;

CREATE TABLE reservations (
    reservation_id TEXT PRIMARY KEY,
    grant_id TEXT NOT NULL REFERENCES grants(grant_id) ON DELETE RESTRICT,
    operation_id TEXT NOT NULL,
    idempotency_key TEXT NOT NULL,
    request_digest BLOB NOT NULL CHECK (length(request_digest) = 32),
    state TEXT NOT NULL CHECK (state IN ('Prepared', 'DispatchStarted', 'Completed', 'ProvenNotStarted', 'OutcomeUnknown', 'Cancelled')),
    dispatch_attempt_id TEXT UNIQUE,
    dispatch_started_at_ms INTEGER CHECK (dispatch_started_at_ms IS NULL OR dispatch_started_at_ms >= 0),
    created_at_ms INTEGER NOT NULL CHECK (created_at_ms >= 0),
    settled_at_ms INTEGER CHECK (settled_at_ms IS NULL OR settled_at_ms >= 0),
    UNIQUE (grant_id, operation_id),
    UNIQUE (grant_id, idempotency_key),
    CHECK ((state = 'DispatchStarted' OR state IN ('Completed', 'ProvenNotStarted', 'OutcomeUnknown')) = (dispatch_attempt_id IS NOT NULL)),
    CHECK ((dispatch_attempt_id IS NULL) = (dispatch_started_at_ms IS NULL))
) STRICT;

CREATE TABLE evidence_events (
    sequence INTEGER PRIMARY KEY CHECK (sequence > 0),
    event_type TEXT NOT NULL CHECK (length(event_type) BETWEEN 1 AND 64),
    principal_id TEXT REFERENCES principals(principal_id) ON DELETE RESTRICT,
    authorization_event_id TEXT REFERENCES authorization_events(event_id) ON DELETE RESTRICT,
    grant_id TEXT REFERENCES grants(grant_id) ON DELETE RESTRICT,
    reservation_id TEXT REFERENCES reservations(reservation_id) ON DELETE RESTRICT,
    subject_digest BLOB CHECK (subject_digest IS NULL OR length(subject_digest) = 32),
    previous_digest BLOB CHECK (previous_digest IS NULL OR length(previous_digest) = 32),
    event_digest BLOB NOT NULL UNIQUE CHECK (length(event_digest) = 32),
    created_at_ms INTEGER NOT NULL CHECK (created_at_ms >= 0)
) STRICT;

CREATE TRIGGER authorization_events_no_update
BEFORE UPDATE ON authorization_events BEGIN
    SELECT RAISE(ABORT, 'authorization events are immutable');
END;
CREATE TRIGGER authorization_events_no_delete
BEFORE DELETE ON authorization_events BEGIN
    SELECT RAISE(ABORT, 'authorization events cannot be deleted');
END;
CREATE TRIGGER evidence_events_no_update
BEFORE UPDATE ON evidence_events BEGIN
    SELECT RAISE(ABORT, 'evidence events are immutable');
END;
CREATE TRIGGER evidence_events_no_delete
BEFORE DELETE ON evidence_events BEGIN
    SELECT RAISE(ABORT, 'evidence events cannot be deleted');
END;
CREATE TRIGGER reservations_state_transition
BEFORE UPDATE OF state ON reservations
WHEN OLD.state <> NEW.state AND NOT (
    (OLD.state = 'Prepared' AND NEW.state IN ('DispatchStarted', 'Cancelled')) OR
    (OLD.state = 'DispatchStarted' AND NEW.state IN ('Completed', 'ProvenNotStarted', 'OutcomeUnknown'))
) BEGIN
    SELECT RAISE(ABORT, 'illegal reservation state transition');
END;
CREATE TRIGGER reservations_dispatch_start_requires_permit_id
BEFORE UPDATE OF state ON reservations
WHEN NEW.state = 'DispatchStarted' AND (
    OLD.state <> 'Prepared' OR NEW.dispatch_attempt_id IS NULL OR NEW.dispatch_started_at_ms IS NULL
) BEGIN
    SELECT RAISE(ABORT, 'dispatch start requires one prepared reservation and a unique attempt');
END;

CREATE TRIGGER authorization_event_requires_matching_pending_challenge
BEFORE INSERT ON authorization_events
WHEN NOT EXISTS (
    SELECT 1 FROM approval_challenges AS challenge
    WHERE challenge.challenge_id = NEW.challenge_id
      AND challenge.status = 'pending'
      AND challenge.request_id = NEW.request_id
      AND challenge.principal_id = NEW.principal_id
      AND challenge.scope_digest = NEW.scope_digest
      AND challenge.trust_epoch = NEW.trust_epoch
      AND challenge.trust_epoch = (SELECT trust_epoch FROM store_metadata WHERE singleton = 1)
      AND EXISTS (
          SELECT 1 FROM principals AS principal
          WHERE principal.principal_id = NEW.principal_id
            AND principal.status = 'active'
            AND principal.revocation_version = NEW.principal_revocation_version
      )
      AND EXISTS (
          SELECT 1 FROM authenticator_credentials AS credential
          WHERE credential.credential_id = NEW.credential_id
            AND credential.principal_id = NEW.principal_id
            AND credential.status = 'active'
            AND credential.revocation_version = NEW.credential_revocation_version
      )
) BEGIN
    SELECT RAISE(ABORT, 'authorization event does not match a pending challenge');
END;

CREATE TRIGGER consumed_challenge_requires_authorization_event
BEFORE UPDATE OF status ON approval_challenges
WHEN NEW.status = 'consumed' AND NOT EXISTS (
    SELECT 1 FROM authorization_events AS event
    WHERE event.challenge_id = NEW.challenge_id
      AND event.request_id = NEW.request_id
      AND event.principal_id = NEW.principal_id
      AND event.scope_digest = NEW.scope_digest
      AND event.trust_epoch = NEW.trust_epoch
) BEGIN
    SELECT RAISE(ABORT, 'challenge cannot be consumed without a matching authorization event');
END;

CREATE TRIGGER grants_must_match_authorization_event
BEFORE INSERT ON grants
WHEN NOT EXISTS (
    SELECT 1 FROM authorization_events AS event
    WHERE event.event_id = NEW.authorization_event_id
) BEGIN
    SELECT RAISE(ABORT, 'grant must reference an authorization event');
END;

CREATE TRIGGER grants_scope_and_policy_match_authorization_event
BEFORE INSERT ON grants
WHEN NOT EXISTS (
    SELECT 1 FROM authorization_events AS event
    WHERE event.event_id = NEW.authorization_event_id
      AND event.request_id = NEW.request_id
      AND event.principal_id = NEW.principal_id
      AND event.scope_digest = NEW.scope_digest
      AND event.policy_digest = NEW.policy_digest
      AND event.trust_epoch = (SELECT trust_epoch FROM store_metadata WHERE singleton = 1)
      AND event.principal_revocation_version = (SELECT revocation_version FROM principals WHERE principal_id = event.principal_id AND status = 'active')
      AND event.credential_revocation_version = (SELECT revocation_version FROM authenticator_credentials WHERE credential_id = event.credential_id AND principal_id = event.principal_id AND status = 'active')
      AND EXISTS (
          SELECT 1 FROM approval_challenges AS challenge
          WHERE challenge.challenge_id = event.challenge_id
            AND challenge.status = 'consumed'
      )
) BEGIN
    SELECT RAISE(ABORT, 'grant identity/scope/policy must match its authorization event');
END;

CREATE TRIGGER grant_generation_and_scope_are_immutable
BEFORE UPDATE OF request_id, authorization_event_id, principal_id, canonical_scope, scope_digest, policy_digest, generation, expires_at_ms, total_operations ON grants
WHEN OLD.request_id IS NOT NEW.request_id
  OR OLD.authorization_event_id IS NOT NEW.authorization_event_id
  OR OLD.principal_id IS NOT NEW.principal_id
  OR OLD.canonical_scope IS NOT NEW.canonical_scope
  OR OLD.scope_digest IS NOT NEW.scope_digest
  OR OLD.policy_digest IS NOT NEW.policy_digest
  OR OLD.generation IS NOT NEW.generation
  OR OLD.expires_at_ms IS NOT NEW.expires_at_ms
  OR OLD.total_operations IS NOT NEW.total_operations BEGIN
    SELECT RAISE(ABORT, 'grant authorization identity is immutable');
END;

CREATE TRIGGER grant_state_transition
BEFORE UPDATE OF state ON grants
WHEN OLD.state <> NEW.state AND NOT (OLD.state = 'active' AND NEW.state IN ('revoked', 'expired')) BEGIN
    SELECT RAISE(ABORT, 'illegal grant state transition');
END;

CREATE TRIGGER principal_revocation_is_monotonic
BEFORE UPDATE OF status, revocation_version ON principals
WHEN NOT (
    (OLD.status = 'active' AND NEW.status = 'active' AND NEW.revocation_version = OLD.revocation_version)
    OR (OLD.status = 'active' AND NEW.status = 'revoked' AND NEW.revocation_version = OLD.revocation_version + 1)
) BEGIN
    SELECT RAISE(ABORT, 'principal revocation must be monotonic');
END;

CREATE TRIGGER credential_revocation_is_monotonic
BEFORE UPDATE OF status, revocation_version ON authenticator_credentials
WHEN NOT (
    (OLD.status = 'active' AND NEW.status = 'active' AND NEW.revocation_version = OLD.revocation_version)
    OR (OLD.status = 'active' AND NEW.status = 'revoked' AND NEW.revocation_version = OLD.revocation_version + 1)
) BEGIN
    SELECT RAISE(ABORT, 'credential revocation must be monotonic');
END;

CREATE TRIGGER challenge_state_transition
BEFORE UPDATE OF status ON approval_challenges
WHEN OLD.status <> NEW.status AND NOT (
    OLD.status = 'pending' AND NEW.status IN ('consumed', 'revoked', 'expired')
) BEGIN
    SELECT RAISE(ABORT, 'illegal challenge state transition');
END;

CREATE TRIGGER reservation_operation_identity_is_immutable
BEFORE UPDATE OF grant_id, operation_id, idempotency_key, request_digest, created_at_ms ON reservations
WHEN OLD.grant_id IS NOT NEW.grant_id
  OR OLD.operation_id IS NOT NEW.operation_id
  OR OLD.idempotency_key IS NOT NEW.idempotency_key
  OR OLD.request_digest IS NOT NEW.request_digest
  OR OLD.created_at_ms IS NOT NEW.created_at_ms BEGIN
    SELECT RAISE(ABORT, 'reservation operation identity is immutable');
END;

CREATE TRIGGER grant_spent_operations_never_decrease
BEFORE UPDATE OF spent_operations ON grants
WHEN NEW.spent_operations < OLD.spent_operations BEGIN
    SELECT RAISE(ABORT, 'spent operation accounting cannot decrease');
END;

CREATE TRIGGER reservation_must_start_prepared
BEFORE INSERT ON reservations
WHEN NEW.state <> 'Prepared' BEGIN
    SELECT RAISE(ABORT, 'reservation must start Prepared');
END;

CREATE TRIGGER reservation_requires_active_grant_and_budget
BEFORE INSERT ON reservations
WHEN NOT EXISTS (
    SELECT 1 FROM grants AS grant_record
    WHERE grant_record.grant_id = NEW.grant_id
      AND grant_record.state = 'active'
      AND grant_record.expires_at_ms > NEW.created_at_ms
      AND grant_record.spent_operations + grant_record.reserved_operations < grant_record.total_operations
) BEGIN
    SELECT RAISE(ABORT, 'reservation requires active unexpired grant with available budget');
END;

CREATE TRIGGER reservation_prepared_increments_budget_hold
AFTER INSERT ON reservations
BEGIN
    UPDATE grants
    SET reserved_operations = reserved_operations + 1
    WHERE grant_id = NEW.grant_id;
END;

CREATE TRIGGER reservation_terminal_state_requires_settlement_time
BEFORE UPDATE OF state ON reservations
WHEN NEW.state IN ('Cancelled', 'Completed', 'ProvenNotStarted', 'OutcomeUnknown')
 AND NEW.settled_at_ms IS NULL BEGIN
    SELECT RAISE(ABORT, 'terminal reservation state requires settlement timestamp');
END;

CREATE TRIGGER reservation_cancel_releases_budget_hold
AFTER UPDATE OF state ON reservations
WHEN OLD.state = 'Prepared' AND NEW.state = 'Cancelled'
BEGIN
    UPDATE grants
    SET reserved_operations = reserved_operations - 1
    WHERE grant_id = NEW.grant_id;
END;

CREATE TRIGGER reservation_completed_consumes_budget
AFTER UPDATE OF state ON reservations
WHEN OLD.state = 'DispatchStarted' AND NEW.state = 'Completed'
BEGIN
    UPDATE grants
    SET reserved_operations = reserved_operations - 1,
        spent_operations = spent_operations + 1
    WHERE grant_id = NEW.grant_id;
END;

CREATE TRIGGER reservation_unknown_consumes_budget
AFTER UPDATE OF state ON reservations
WHEN OLD.state = 'DispatchStarted' AND NEW.state = 'OutcomeUnknown'
BEGIN
    UPDATE grants
    SET reserved_operations = reserved_operations - 1,
        spent_operations = spent_operations + 1
    WHERE grant_id = NEW.grant_id;
END;

CREATE TRIGGER reservation_proven_not_started_releases_budget
AFTER UPDATE OF state ON reservations
WHEN OLD.state = 'DispatchStarted' AND NEW.state = 'ProvenNotStarted'
BEGIN
    UPDATE grants
    SET reserved_operations = reserved_operations - 1
    WHERE grant_id = NEW.grant_id;
END;

CREATE TRIGGER grant_revocation_cancels_prepared_reservations
AFTER UPDATE OF state ON grants
WHEN OLD.state = 'active' AND NEW.state IN ('revoked', 'expired')
BEGIN
    UPDATE reservations
    SET state = 'Cancelled',
        settled_at_ms = CAST(unixepoch('subsec') * 1000 AS INTEGER)
    WHERE grant_id = NEW.grant_id AND state = 'Prepared';
END;

CREATE TRIGGER principal_identity_is_immutable
BEFORE UPDATE OF principal_id, created_at_ms ON principals
WHEN OLD.principal_id IS NOT NEW.principal_id
  OR OLD.created_at_ms IS NOT NEW.created_at_ms BEGIN
    SELECT RAISE(ABORT, 'principal identity is immutable');
END;

CREATE TRIGGER credential_identity_is_immutable
BEFORE UPDATE OF credential_id, principal_id, public_key, cose_algorithm, registered_at_ms ON authenticator_credentials
WHEN OLD.credential_id IS NOT NEW.credential_id
  OR OLD.principal_id IS NOT NEW.principal_id
  OR OLD.public_key IS NOT NEW.public_key
  OR OLD.cose_algorithm IS NOT NEW.cose_algorithm
  OR OLD.registered_at_ms IS NOT NEW.registered_at_ms BEGIN
    SELECT RAISE(ABORT, 'credential identity/key material is immutable');
END;

CREATE TRIGGER credential_revocation_cascades_authority
AFTER UPDATE OF status ON authenticator_credentials
WHEN OLD.status = 'active' AND NEW.status = 'revoked'
BEGIN
    UPDATE grants
    SET state = 'revoked'
    WHERE state = 'active'
      AND grant_id IN (
          SELECT grant_record.grant_id
          FROM grants AS grant_record
          JOIN authorization_events AS event
            ON event.event_id = grant_record.authorization_event_id
          WHERE event.credential_id = NEW.credential_id
      );
    UPDATE approval_challenges
    SET status = 'revoked'
    WHERE principal_id = NEW.principal_id AND status = 'pending';
END;

CREATE TRIGGER principal_revocation_cascades_authority
AFTER UPDATE OF status ON principals
WHEN OLD.status = 'active' AND NEW.status = 'revoked'
BEGIN
    UPDATE authenticator_credentials
    SET status = 'revoked', revocation_version = revocation_version + 1
    WHERE principal_id = NEW.principal_id AND status = 'active';
    UPDATE grants
    SET state = 'revoked'
    WHERE principal_id = NEW.principal_id AND state = 'active';
    UPDATE approval_challenges
    SET status = 'revoked'
    WHERE principal_id = NEW.principal_id AND status = 'pending';
END;

CREATE TRIGGER store_metadata_monotonic
BEFORE UPDATE ON store_metadata
WHEN NEW.schema_version <> OLD.schema_version
  OR NEW.created_at_ms <> OLD.created_at_ms
  OR NEW.trust_epoch < OLD.trust_epoch
  OR NEW.trust_epoch > OLD.trust_epoch + 1
  OR (OLD.last_trusted_time_ms IS NOT NULL AND
      (NEW.last_trusted_time_ms IS NULL OR NEW.last_trusted_time_ms < OLD.last_trusted_time_ms))
  OR NEW.last_evidence_sequence < OLD.last_evidence_sequence BEGIN
    SELECT RAISE(ABORT, 'store metadata must remain versioned and monotonic');
END;

CREATE TRIGGER trust_epoch_change_invalidates_authority
AFTER UPDATE OF trust_epoch ON store_metadata
WHEN NEW.trust_epoch <> OLD.trust_epoch
BEGIN
    UPDATE approval_challenges
    SET status = 'revoked'
    WHERE status = 'pending' AND trust_epoch <> NEW.trust_epoch;
    UPDATE grants
    SET state = 'revoked'
    WHERE state = 'active'
      AND authorization_event_id IN (
          SELECT event_id FROM authorization_events WHERE trust_epoch <> NEW.trust_epoch
      );
END;

CREATE TRIGGER reservation_dispatch_identity_is_immutable
BEFORE UPDATE OF dispatch_attempt_id, dispatch_started_at_ms ON reservations
WHEN OLD.dispatch_attempt_id IS NOT NULL
 AND (NEW.dispatch_attempt_id IS NOT OLD.dispatch_attempt_id
      OR NEW.dispatch_started_at_ms IS NOT OLD.dispatch_started_at_ms) BEGIN
    SELECT RAISE(ABORT, 'dispatch attempt identity is immutable');
END;
