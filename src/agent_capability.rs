//! Crate-internal capability-coordinator prototype.
//!
//! This module is deliberately disconnected from the CLI and all real
//! side-effect adapters. Its operations are authorization test vocabulary only.
//! The host must keep `HostAuthority` inside trusted host code; agent-facing
//! components receive only opaque grant handles and one-shot permits.
//!
//! This in-memory prototype is not durable across process termination and does
//! not defend against a compromised process, same-user code, root, or kernel.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, Mutex, Weak};
use std::time::Instant;

const MAX_ALLOWED_PATHS: usize = 256;
const MAX_ALLOWED_PATH_BYTES: usize = 128 * 1024;
const MAX_PATH_BYTES: usize = 512;
const MAX_PATH_COMPONENTS: usize = 32;
const MAX_PATH_COMPONENT_BYTES: usize = 128;
const MAX_IDENTIFIER_BYTES: usize = 128;
const MAX_REPOSITORY_NAME_BYTES: usize = 256;
const MAX_BRANCH_REF_BYTES: usize = 512;
const MAX_POLICY_DIGEST_BYTES: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum OperationKind {
    InspectSnapshot,
    EvaluatePolicy,
    RunVerificationSimulation,
    PreparePatchSimulation,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GrantScope {
    pub task_id: String,
    pub subject_id: String,
    pub repository_id: u64,
    pub repository_name: String,
    pub base_commit: String,
    pub candidate_commit: String,
    pub branch_ref: String,
    pub operations: BTreeSet<OperationKind>,
    pub allowed_paths: BTreeSet<String>,
    pub policy_digest: String,
    pub policy_version: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct BudgetLimits {
    pub total_operations: u64,
    pub per_operation: BTreeMap<OperationKind, u64>,
    pub input_bytes: u64,
    pub output_bytes: u64,
    pub execution_units: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AuthorizationRecord {
    pub event_id: String,
    pub event_digest: String,
    pub scope: GrantScope,
    pub limits: BudgetLimits,
    pub expires_at_monotonic: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OperationRequest {
    pub operation_id: String,
    pub idempotency_key: String,
    pub task_id: String,
    pub subject_id: String,
    pub repository_id: u64,
    pub repository_name: String,
    pub base_commit: String,
    pub candidate_commit: String,
    pub branch_ref: String,
    pub operation: OperationKind,
    pub path: Option<String>,
    pub policy_digest: String,
    pub input_bytes: u64,
    pub output_bytes: u64,
    pub execution_units: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Settlement {
    ReleasedNotStarted,
    ConsumedCompleted,
    ConsumedOutcomeUnknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Denial {
    InvalidAuthorization,
    UnknownGrant,
    Revoked,
    Expired,
    ScopeMismatch,
    InvalidPath,
    OperationDenied,
    Replay,
    AuthorizationAlreadyConsumed,
    BudgetExhausted,
    EvidenceUnavailable,
    LedgerUnavailable,
    PermitMismatch,
    AlreadySettled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ReservationState {
    Reserved,
    ReleasedNotStarted,
    ConsumedCompleted,
    ConsumedOutcomeUnknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Usage {
    operations: u64,
    input_bytes: u64,
    output_bytes: u64,
    execution_units: u64,
}

impl Usage {
    const ZERO: Self = Self {
        operations: 0,
        input_bytes: 0,
        output_bytes: 0,
        execution_units: 0,
    };
}

#[derive(Debug)]
struct GrantState {
    generation: u64,
    authorization: AuthorizationRecord,
    revoked: bool,
    spent: Usage,
    reserved: Usage,
    spent_per_operation: BTreeMap<OperationKind, u64>,
    reserved_per_operation: BTreeMap<OperationKind, u64>,
}

#[derive(Debug)]
struct Reservation {
    grant_id: u64,
    operation: OperationKind,
    usage: Usage,
    state: ReservationState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct EvidenceEvent {
    sequence: u64,
    kind: &'static str,
    grant_id: u64,
    authorization_event_id: Option<String>,
    authorization_event_digest: Option<String>,
    reservation_id: Option<u64>,
    operation: Option<OperationKind>,
    reason: Option<Denial>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EvidenceAppendError {
    Unavailable,
}

#[derive(Debug, Default)]
struct EvidenceLog {
    events: Vec<EvidenceEvent>,
    fail_next_append: bool,
}

impl EvidenceLog {
    fn append(&mut self, event: EvidenceEvent) -> Result<(), EvidenceAppendError> {
        if self.fail_next_append {
            self.fail_next_append = false;
            return Err(EvidenceAppendError::Unavailable);
        }
        self.events.push(event);
        Ok(())
    }
}

#[derive(Debug)]
struct Ledger {
    next_grant_id: u64,
    next_reservation_id: u64,
    next_sequence: u64,
    grants: HashMap<u64, GrantState>,
    consumed_authorizations: BTreeMap<String, String>,
    reservations: HashMap<u64, Reservation>,
    operation_ids: BTreeSet<(u64, String)>,
    idempotency_keys: BTreeSet<(u64, String)>,
    evidence: EvidenceLog,
    poisoned: bool,
}

impl Default for Ledger {
    fn default() -> Self {
        Self {
            next_grant_id: 1,
            next_reservation_id: 1,
            next_sequence: 1,
            grants: HashMap::new(),
            consumed_authorizations: BTreeMap::new(),
            reservations: HashMap::new(),
            operation_ids: BTreeSet::new(),
            idempotency_keys: BTreeSet::new(),
            evidence: EvidenceLog::default(),
            poisoned: false,
        }
    }
}

trait MonotonicClock: Send + Sync {
    fn now(&self) -> u64;
}

struct ProcessClock {
    start: Instant,
}

impl ProcessClock {
    fn new() -> Self {
        Self {
            start: Instant::now(),
        }
    }
}

impl MonotonicClock for ProcessClock {
    fn now(&self) -> u64 {
        self.start.elapsed().as_nanos().min(u64::MAX as u128) as u64
    }
}

/// Opaque, non-cloneable in-process reference. Its fields are never exposed.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct GrantHandle {
    id: u64,
    generation: u64,
}

/// Trusted host-side entry point. Keep this value inside host-controlled code;
/// do not expose it to models, tools, or untrusted plugins.
pub(crate) struct HostAuthority {
    ledger: Arc<Mutex<Ledger>>,
    clock: Arc<dyn MonotonicClock>,
}

impl HostAuthority {
    pub(crate) fn new() -> Self {
        Self::with_clock(Arc::new(ProcessClock::new()))
    }

    fn with_clock(clock: Arc<dyn MonotonicClock>) -> Self {
        Self {
            ledger: Arc::new(Mutex::new(Ledger::default())),
            clock,
        }
    }

    pub(crate) fn issue(&self, authorization: AuthorizationRecord) -> Result<GrantHandle, Denial> {
        let mut ledger = self.ledger.lock().map_err(|_| Denial::LedgerUnavailable)?;
        if ledger.poisoned {
            return Err(Denial::LedgerUnavailable);
        }
        validate_authorization(&authorization, self.clock.now())?;
        if ledger
            .consumed_authorizations
            .contains_key(&authorization.event_id)
        {
            return Err(Denial::AuthorizationAlreadyConsumed);
        }
        let id = ledger.next_grant_id;
        let generation = 1;
        // Preflight every monotonic identifier before evidence or state mutation.
        let next_sequence = ledger
            .next_sequence
            .checked_add(1)
            .ok_or(Denial::LedgerUnavailable)?;
        let next_grant_id = ledger
            .next_grant_id
            .checked_add(1)
            .ok_or(Denial::LedgerUnavailable)?;
        let event = EvidenceEvent {
            sequence: ledger.next_sequence,
            kind: "grant_issued",
            grant_id: id,
            authorization_event_id: Some(authorization.event_id.clone()),
            authorization_event_digest: Some(authorization.event_digest.clone()),
            reservation_id: None,
            operation: None,
            reason: None,
        };
        if ledger.evidence.append(event).is_err() {
            return Err(Denial::EvidenceUnavailable);
        }
        // The authorization event is consumed only after its grant-issued evidence
        // append succeeds. The ledger lock makes consumption and grant creation one
        // indivisible coordinator transition; a failed preflight/append is retryable.
        ledger.consumed_authorizations.insert(
            authorization.event_id.clone(),
            authorization.event_digest.clone(),
        );
        ledger.next_sequence = next_sequence;
        ledger.next_grant_id = next_grant_id;
        ledger.grants.insert(
            id,
            GrantState {
                generation,
                authorization,
                revoked: false,
                spent: Usage::ZERO,
                reserved: Usage::ZERO,
                spent_per_operation: BTreeMap::new(),
                reserved_per_operation: BTreeMap::new(),
            },
        );
        Ok(GrantHandle { id, generation })
    }

    pub(crate) fn revoke(&self, handle: &GrantHandle) -> Result<(), Denial> {
        let mut ledger = self.ledger.lock().map_err(|_| Denial::LedgerUnavailable)?;
        if ledger.poisoned {
            return Err(Denial::LedgerUnavailable);
        }
        let grant = ledger.grants.get(&handle.id).ok_or(Denial::UnknownGrant)?;
        if grant.generation != handle.generation {
            return Err(Denial::UnknownGrant);
        }
        if grant.revoked {
            return Ok(());
        }
        let next_sequence = ledger
            .next_sequence
            .checked_add(1)
            .ok_or(Denial::LedgerUnavailable)?;
        let event = EvidenceEvent {
            sequence: ledger.next_sequence,
            kind: "grant_revoked",
            grant_id: handle.id,
            authorization_event_id: None,
            authorization_event_digest: None,
            reservation_id: None,
            operation: None,
            reason: None,
        };
        if ledger.evidence.append(event).is_err() {
            return Err(Denial::EvidenceUnavailable);
        }
        ledger.next_sequence = next_sequence;
        ledger
            .grants
            .get_mut(&handle.id)
            .ok_or(Denial::UnknownGrant)?
            .revoked = true;
        Ok(())
    }

    pub(crate) fn reserve(
        &self,
        handle: &GrantHandle,
        request: OperationRequest,
    ) -> Result<OperationPermit, Denial> {
        // Decision, rejection evidence, and sequence allocation share one lock.
        // This gives evidence a linearization order identical to authorization decisions.
        let operation = request.operation;
        let mut ledger = self.ledger.lock().map_err(|_| Denial::LedgerUnavailable)?;
        if ledger.poisoned {
            return Err(Denial::LedgerUnavailable);
        }
        match self.reserve_inner(&mut ledger, handle, request) {
            Err(reason) => {
                if matches!(
                    reason,
                    Denial::EvidenceUnavailable | Denial::LedgerUnavailable
                ) {
                    return Err(reason);
                }
                let next_sequence = match ledger.next_sequence.checked_add(1) {
                    Some(sequence) => sequence,
                    None => {
                        ledger.poisoned = true;
                        return Err(Denial::LedgerUnavailable);
                    }
                };
                let event = EvidenceEvent {
                    sequence: ledger.next_sequence,
                    kind: "operation_rejected",
                    grant_id: handle.id,
                    authorization_event_id: None,
                    authorization_event_digest: None,
                    reservation_id: None,
                    operation: Some(operation),
                    reason: Some(reason),
                };
                if ledger.evidence.append(event).is_err() {
                    ledger.poisoned = true;
                    return Err(Denial::EvidenceUnavailable);
                }
                ledger.next_sequence = next_sequence;
                Err(reason)
            }
            Ok(permit) => Ok(permit),
        }
    }

    fn reserve_inner(
        &self,
        ledger: &mut Ledger,
        handle: &GrantHandle,
        request: OperationRequest,
    ) -> Result<OperationPermit, Denial> {
        if ledger.poisoned {
            return Err(Denial::LedgerUnavailable);
        }
        let now = self.clock.now();
        let grant = ledger.grants.get(&handle.id).ok_or(Denial::UnknownGrant)?;
        if grant.generation != handle.generation {
            return Err(Denial::UnknownGrant);
        }
        if grant.revoked {
            return Err(Denial::Revoked);
        }
        if now >= grant.authorization.expires_at_monotonic {
            return Err(Denial::Expired);
        }
        validate_request(&grant.authorization.scope, &request)?;
        if !grant
            .authorization
            .scope
            .operations
            .contains(&request.operation)
        {
            return Err(Denial::OperationDenied);
        }
        if ledger
            .operation_ids
            .contains(&(handle.id, request.operation_id.clone()))
            || ledger
                .idempotency_keys
                .contains(&(handle.id, request.idempotency_key.clone()))
        {
            return Err(Denial::Replay);
        }

        let usage = Usage {
            operations: 1,
            input_bytes: request.input_bytes,
            output_bytes: request.output_bytes,
            execution_units: request.execution_units,
        };
        ensure_budget(grant, request.operation, usage)?;
        let reservation_id = ledger.next_reservation_id;
        // Exhaustion is detected before an event or any reservation state changes.
        let next_sequence = ledger
            .next_sequence
            .checked_add(1)
            .ok_or(Denial::LedgerUnavailable)?;
        let next_reservation_id = ledger
            .next_reservation_id
            .checked_add(1)
            .ok_or(Denial::LedgerUnavailable)?;
        let event = EvidenceEvent {
            sequence: ledger.next_sequence,
            kind: "operation_reserved",
            grant_id: handle.id,
            authorization_event_id: None,
            authorization_event_digest: None,
            reservation_id: Some(reservation_id),
            operation: Some(request.operation),
            reason: None,
        };
        if ledger.evidence.append(event).is_err() {
            return Err(Denial::EvidenceUnavailable);
        }
        ledger.next_sequence = next_sequence;
        ledger.next_reservation_id = next_reservation_id;
        ledger
            .operation_ids
            .insert((handle.id, request.operation_id.clone()));
        ledger
            .idempotency_keys
            .insert((handle.id, request.idempotency_key.clone()));
        let grant = ledger
            .grants
            .get_mut(&handle.id)
            .ok_or(Denial::UnknownGrant)?;
        add_usage(&mut grant.reserved, usage)?;
        *grant
            .reserved_per_operation
            .entry(request.operation)
            .or_default() += 1;
        ledger.reservations.insert(
            reservation_id,
            Reservation {
                grant_id: handle.id,
                operation: request.operation,
                usage,
                state: ReservationState::Reserved,
            },
        );
        Ok(OperationPermit {
            ledger: Arc::downgrade(&self.ledger),
            reservation_id,
            settled: false,
        })
    }

    #[cfg(test)]
    fn fail_next_evidence_append(&self) {
        if let Ok(mut ledger) = self.ledger.lock() {
            ledger.evidence.fail_next_append = true;
        }
    }

    #[cfg(test)]
    fn evidence(&self) -> Vec<EvidenceEvent> {
        self.ledger
            .lock()
            .expect("test ledger lock")
            .evidence
            .events
            .clone()
    }
}

pub(crate) struct OperationPermit {
    ledger: Weak<Mutex<Ledger>>,
    reservation_id: u64,
    settled: bool,
}

impl OperationPermit {
    /// Settle the simulation exactly once. Unknown outcomes consume budget.
    pub(crate) fn settle(mut self, outcome: Settlement) -> Result<(), Denial> {
        let ledger = self.ledger.upgrade().ok_or(Denial::LedgerUnavailable)?;
        let result = settle_reservation(&ledger, self.reservation_id, outcome);
        if result.is_ok() {
            self.settled = true;
        }
        result
    }
}

impl Drop for OperationPermit {
    fn drop(&mut self) {
        if self.settled {
            return;
        }
        if let Some(ledger) = self.ledger.upgrade() {
            // A dropped permit may have started; consume conservatively.
            let _ = settle_reservation(
                &ledger,
                self.reservation_id,
                Settlement::ConsumedOutcomeUnknown,
            );
        }
    }
}

fn settle_reservation(
    shared: &Arc<Mutex<Ledger>>,
    reservation_id: u64,
    outcome: Settlement,
) -> Result<(), Denial> {
    let mut ledger = shared.lock().map_err(|_| Denial::LedgerUnavailable)?;
    if ledger.poisoned {
        return Err(Denial::LedgerUnavailable);
    }
    let (grant_id, operation, usage) = match ledger.reservations.get(&reservation_id) {
        Some(reservation) if reservation.state == ReservationState::Reserved => (
            reservation.grant_id,
            reservation.operation,
            reservation.usage,
        ),
        Some(_) => return Err(Denial::AlreadySettled),
        None => return Err(Denial::PermitMismatch),
    };
    let next_sequence = match ledger.next_sequence.checked_add(1) {
        Some(sequence) => sequence,
        None => {
            ledger.poisoned = true;
            return Err(Denial::LedgerUnavailable);
        }
    };

    // Reserved-side accounting must be internally consistent before any
    // evidence append or reservation-state transition. Saturating arithmetic
    // would hide a missing or undersized reservation and falsely settle it.
    let (next_reserved, next_reserved_per_operation) = {
        let Some(grant) = ledger.grants.get(&grant_id) else {
            ledger.poisoned = true;
            return Err(Denial::LedgerUnavailable);
        };
        let Some(reserved) = checked_sub_usage(grant.reserved, usage) else {
            ledger.poisoned = true;
            return Err(Denial::LedgerUnavailable);
        };
        let Some(reserved_per_operation) = grant
            .reserved_per_operation
            .get(&operation)
            .copied()
            .and_then(|value| value.checked_sub(1))
        else {
            ledger.poisoned = true;
            return Err(Denial::LedgerUnavailable);
        };
        (reserved, reserved_per_operation)
    };

    // Preflight the requested successful settlement before writing evidence.
    // A consumed outcome must never partially mutate state if a spent counter
    // is exhausted. A release does not need to increment spent counters.
    let next_spent = if outcome != Settlement::ReleasedNotStarted {
        let Some(grant) = ledger.grants.get(&grant_id) else {
            ledger.poisoned = true;
            return Err(Denial::LedgerUnavailable);
        };
        let mut spent = grant.spent;
        if add_usage(&mut spent, usage).is_err() {
            ledger.poisoned = true;
            return Err(Denial::LedgerUnavailable);
        }
        let Some(spent_per_operation) = grant
            .spent_per_operation
            .get(&operation)
            .copied()
            .unwrap_or(0)
            .checked_add(1)
        else {
            ledger.poisoned = true;
            return Err(Denial::LedgerUnavailable);
        };
        Some((spent, spent_per_operation))
    } else {
        None
    };

    let event = EvidenceEvent {
        sequence: ledger.next_sequence,
        kind: "operation_settled",
        grant_id,
        authorization_event_id: None,
        authorization_event_digest: None,
        reservation_id: Some(reservation_id),
        operation: Some(operation),
        reason: None,
    };
    if ledger.evidence.append(event).is_err() {
        // Evidence is unavailable, so the operation outcome is unknown and
        // its reservation must never be refunded. Preflight unknown-outcome
        // spent accounting before changing any reservation or grant state.
        let (next_spent, next_spent_per_operation) = {
            let Some(grant) = ledger.grants.get(&grant_id) else {
                ledger.poisoned = true;
                return Err(Denial::LedgerUnavailable);
            };
            let mut spent = grant.spent;
            if add_usage(&mut spent, usage).is_err() {
                ledger.poisoned = true;
                return Err(Denial::LedgerUnavailable);
            }
            let Some(spent_per_operation) = grant
                .spent_per_operation
                .get(&operation)
                .copied()
                .unwrap_or(0)
                .checked_add(1)
            else {
                ledger.poisoned = true;
                return Err(Denial::LedgerUnavailable);
            };
            (spent, spent_per_operation)
        };

        // No fallible accounting operation remains after this point.
        ledger.poisoned = true;
        let reservation = ledger
            .reservations
            .get_mut(&reservation_id)
            .expect("reservation checked before settlement mutation");
        reservation.state = ReservationState::ConsumedOutcomeUnknown;
        let grant = ledger
            .grants
            .get_mut(&grant_id)
            .expect("grant checked before settlement mutation");
        grant.reserved = next_reserved;
        grant
            .reserved_per_operation
            .insert(operation, next_reserved_per_operation);
        grant.spent = next_spent;
        grant
            .spent_per_operation
            .insert(operation, next_spent_per_operation);
        return Err(Denial::EvidenceUnavailable);
    }

    ledger.next_sequence = next_sequence;
    let reservation = ledger
        .reservations
        .get_mut(&reservation_id)
        .expect("reservation checked before settlement mutation");
    reservation.state = match outcome {
        Settlement::ReleasedNotStarted => ReservationState::ReleasedNotStarted,
        Settlement::ConsumedCompleted => ReservationState::ConsumedCompleted,
        Settlement::ConsumedOutcomeUnknown => ReservationState::ConsumedOutcomeUnknown,
    };
    let grant = ledger
        .grants
        .get_mut(&grant_id)
        .expect("grant checked before settlement mutation");
    grant.reserved = next_reserved;
    grant
        .reserved_per_operation
        .insert(operation, next_reserved_per_operation);
    if let Some((spent, spent_per_operation)) = next_spent {
        grant.spent = spent;
        grant
            .spent_per_operation
            .insert(operation, spent_per_operation);
    }
    Ok(())
}

fn add_usage(target: &mut Usage, amount: Usage) -> Result<(), Denial> {
    // Calculate every dimension before mutating any counter. This preserves
    // all-or-nothing accounting even if an unexpected overflow is encountered.
    let operations = target
        .operations
        .checked_add(amount.operations)
        .ok_or(Denial::BudgetExhausted)?;
    let input_bytes = target
        .input_bytes
        .checked_add(amount.input_bytes)
        .ok_or(Denial::BudgetExhausted)?;
    let output_bytes = target
        .output_bytes
        .checked_add(amount.output_bytes)
        .ok_or(Denial::BudgetExhausted)?;
    let execution_units = target
        .execution_units
        .checked_add(amount.execution_units)
        .ok_or(Denial::BudgetExhausted)?;

    target.operations = operations;
    target.input_bytes = input_bytes;
    target.output_bytes = output_bytes;
    target.execution_units = execution_units;
    Ok(())
}

fn checked_sub_usage(target: Usage, amount: Usage) -> Option<Usage> {
    Some(Usage {
        operations: target.operations.checked_sub(amount.operations)?,
        input_bytes: target.input_bytes.checked_sub(amount.input_bytes)?,
        output_bytes: target.output_bytes.checked_sub(amount.output_bytes)?,
        execution_units: target.execution_units.checked_sub(amount.execution_units)?,
    })
}

fn ensure_budget(
    grant: &GrantState,
    operation: OperationKind,
    amount: Usage,
) -> Result<(), Denial> {
    let limits = &grant.authorization.limits;
    let within = |spent: u64, reserved: u64, requested: u64, limit: u64| {
        spent
            .checked_add(reserved)
            .and_then(|v| v.checked_add(requested))
            .is_some_and(|v| v <= limit)
    };
    if !within(
        grant.spent.operations,
        grant.reserved.operations,
        amount.operations,
        limits.total_operations,
    ) || !within(
        grant.spent.input_bytes,
        grant.reserved.input_bytes,
        amount.input_bytes,
        limits.input_bytes,
    ) || !within(
        grant.spent.output_bytes,
        grant.reserved.output_bytes,
        amount.output_bytes,
        limits.output_bytes,
    ) || !within(
        grant.spent.execution_units,
        grant.reserved.execution_units,
        amount.execution_units,
        limits.execution_units,
    ) {
        return Err(Denial::BudgetExhausted);
    }
    let op_limit = limits.per_operation.get(&operation).copied().unwrap_or(0);
    let op_spent = grant
        .spent_per_operation
        .get(&operation)
        .copied()
        .unwrap_or(0);
    let op_reserved = grant
        .reserved_per_operation
        .get(&operation)
        .copied()
        .unwrap_or(0);
    if !within(op_spent, op_reserved, 1, op_limit) {
        return Err(Denial::BudgetExhausted);
    }
    Ok(())
}

fn validate_authorization(record: &AuthorizationRecord, now: u64) -> Result<(), Denial> {
    let scope = &record.scope;
    if !valid_identifier(&record.event_id, MAX_IDENTIFIER_BYTES)
        || !valid_identifier(&record.event_digest, MAX_IDENTIFIER_BYTES)
        || !valid_identifier(&scope.task_id, MAX_IDENTIFIER_BYTES)
        || !valid_identifier(&scope.subject_id, MAX_IDENTIFIER_BYTES)
        || scope.repository_id == 0
        || !valid_repository_name(&scope.repository_name)
        || !valid_object_id(&scope.base_commit)
        || !valid_object_id(&scope.candidate_commit)
        || !valid_branch_ref(&scope.branch_ref)
        || !valid_identifier(&scope.policy_digest, MAX_POLICY_DIGEST_BYTES)
        || scope.policy_version == 0
        || scope.operations.is_empty()
        || record.expires_at_monotonic <= now
        || record.limits.total_operations == 0
    {
        return Err(Denial::InvalidAuthorization);
    }
    if !valid_allowed_paths(&scope.allowed_paths) {
        return Err(Denial::InvalidAuthorization);
    }
    if scope
        .operations
        .iter()
        .any(|operation| !record.limits.per_operation.contains_key(operation))
    {
        return Err(Denial::InvalidAuthorization);
    }
    Ok(())
}

fn valid_identifier(value: &str, max_len: usize) -> bool {
    !value.is_empty()
        && value.len() <= max_len
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b':'))
}

fn valid_repository_name(value: &str) -> bool {
    if value.len() > MAX_REPOSITORY_NAME_BYTES {
        return false;
    }
    let mut components = value.split('/');
    matches!(
        (components.next(), components.next(), components.next()),
        (Some(owner), Some(repository), None)
            if valid_identifier(owner, MAX_IDENTIFIER_BYTES)
                && valid_identifier(repository, MAX_IDENTIFIER_BYTES)
    )
}

fn valid_branch_ref(value: &str) -> bool {
    const HEADS_PREFIX: &str = "refs/heads/";
    value.len() <= MAX_BRANCH_REF_BYTES
        && value
            .strip_prefix(HEADS_PREFIX)
            .is_some_and(valid_relative_path)
}

fn valid_object_id(value: &str) -> bool {
    matches!(value.len(), 40 | 64) && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn valid_relative_path(path: &str) -> bool {
    if path.is_empty() || path.len() > MAX_PATH_BYTES || !path.is_ascii() || path.starts_with('/') {
        return false;
    }

    let mut component_count = 0usize;
    for component in path.split('/') {
        component_count += 1;
        if component_count > MAX_PATH_COMPONENTS
            || component.is_empty()
            || component.len() > MAX_PATH_COMPONENT_BYTES
            || component == "."
            || component == ".."
            || component.ends_with('.')
            || component.ends_with(' ')
            || component.eq_ignore_ascii_case(".git")
            || is_windows_device_name(component)
            || component.bytes().any(|byte| {
                byte <= 0x1f
                    || byte == 0x7f
                    || matches!(byte, b'<' | b'>' | b':' | b'"' | b'\\' | b'|' | b'?' | b'*')
            })
        {
            return false;
        }
    }
    true
}

fn is_windows_device_name(component: &str) -> bool {
    let stem = component.split('.').next().unwrap_or(component);
    if ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"]
        .iter()
        .any(|reserved| stem.eq_ignore_ascii_case(reserved))
    {
        return true;
    }

    let bytes = stem.as_bytes();
    bytes.len() == 4
        && (stem[..3].eq_ignore_ascii_case("COM") || stem[..3].eq_ignore_ascii_case("LPT"))
        && matches!(bytes[3], b'1'..=b'9')
}

fn valid_allowed_paths(paths: &BTreeSet<String>) -> bool {
    if paths.len() > MAX_ALLOWED_PATHS {
        return false;
    }

    let mut total_bytes = 0usize;
    let mut canonical_prefixes = BTreeMap::<String, String>::new();
    for path in paths {
        total_bytes = match total_bytes.checked_add(path.len()) {
            Some(total) if total <= MAX_ALLOWED_PATH_BYTES => total,
            _ => return false,
        };
        if !valid_relative_path(path) {
            return false;
        }

        let mut prefix = String::new();
        for component in path.split('/') {
            if !prefix.is_empty() {
                prefix.push('/');
            }
            prefix.push_str(component);
            let folded = prefix.to_ascii_lowercase();
            match canonical_prefixes.get(&folded) {
                Some(existing) if existing != &prefix => return false,
                Some(_) => {}
                None => {
                    canonical_prefixes.insert(folded, prefix.clone());
                }
            }
        }
    }
    true
}

fn validate_request(scope: &GrantScope, request: &OperationRequest) -> Result<(), Denial> {
    if !valid_identifier(&request.operation_id, MAX_IDENTIFIER_BYTES)
        || !valid_identifier(&request.idempotency_key, MAX_IDENTIFIER_BYTES)
        || !valid_identifier(&request.task_id, MAX_IDENTIFIER_BYTES)
        || !valid_identifier(&request.subject_id, MAX_IDENTIFIER_BYTES)
        || !valid_repository_name(&request.repository_name)
        || !valid_object_id(&request.base_commit)
        || !valid_object_id(&request.candidate_commit)
        || !valid_branch_ref(&request.branch_ref)
        || !valid_identifier(&request.policy_digest, MAX_POLICY_DIGEST_BYTES)
    {
        return Err(Denial::ScopeMismatch);
    }
    if request.task_id != scope.task_id
        || request.subject_id != scope.subject_id
        || request.repository_id != scope.repository_id
        || request.repository_name != scope.repository_name
        || request.base_commit != scope.base_commit
        || request.candidate_commit != scope.candidate_commit
        || request.branch_ref != scope.branch_ref
        || request.policy_digest != scope.policy_digest
    {
        return Err(Denial::ScopeMismatch);
    }
    match &request.path {
        Some(path) if valid_relative_path(path) && scope.allowed_paths.contains(path) => {}
        Some(_) => return Err(Denial::InvalidPath),
        None if !scope.allowed_paths.is_empty() => return Err(Denial::InvalidPath),
        None => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::thread;

    struct TestClock(AtomicU64);

    impl TestClock {
        fn new(now: u64) -> Self {
            Self(AtomicU64::new(now))
        }
        fn set(&self, now: u64) {
            self.0.store(now, Ordering::SeqCst);
        }
    }

    impl MonotonicClock for TestClock {
        fn now(&self) -> u64 {
            self.0.load(Ordering::SeqCst)
        }
    }

    fn fixture() -> (HostAuthority, Arc<TestClock>, GrantHandle) {
        let clock = Arc::new(TestClock::new(10));
        let host = HostAuthority::with_clock(clock.clone());
        let mut operations = BTreeSet::new();
        operations.insert(OperationKind::InspectSnapshot);
        operations.insert(OperationKind::RunVerificationSimulation);
        let scope = GrantScope {
            task_id: "task-1".into(),
            subject_id: "agent-1".into(),
            repository_id: 42,
            repository_name: "owner/repo".into(),
            base_commit: "a".repeat(40),
            candidate_commit: "b".repeat(40),
            branch_ref: "refs/heads/feature".into(),
            operations,
            allowed_paths: ["src/lib.rs".to_string()].into_iter().collect(),
            policy_digest: "policy-digest".into(),
            policy_version: 1,
        };
        let limits = BudgetLimits {
            total_operations: 4,
            per_operation: [
                (OperationKind::InspectSnapshot, 3),
                (OperationKind::RunVerificationSimulation, 1),
            ]
            .into_iter()
            .collect(),
            input_bytes: 100,
            output_bytes: 100,
            execution_units: 100,
        };
        let handle = host
            .issue(AuthorizationRecord {
                event_id: "auth-1".into(),
                event_digest: "auth-digest".into(),
                scope,
                limits,
                expires_at_monotonic: 100,
            })
            .expect("issue grant");
        (host, clock, handle)
    }

    fn request(id: &str) -> OperationRequest {
        OperationRequest {
            operation_id: id.into(),
            idempotency_key: format!("idem-{id}"),
            task_id: "task-1".into(),
            subject_id: "agent-1".into(),
            repository_id: 42,
            repository_name: "owner/repo".into(),
            base_commit: "a".repeat(40),
            candidate_commit: "b".repeat(40),
            branch_ref: "refs/heads/feature".into(),
            operation: OperationKind::InspectSnapshot,
            path: Some("src/lib.rs".into()),
            policy_digest: "policy-digest".into(),
            input_bytes: 5,
            output_bytes: 7,
            execution_units: 1,
        }
    }

    #[test]
    fn valid_request_reserves_and_consumes_budget() {
        let (host, _, handle) = fixture();
        host.reserve(&handle, request("op-1"))
            .expect("reserve")
            .settle(Settlement::ConsumedCompleted)
            .expect("settle");
        let events = host.evidence();
        assert_eq!(
            events.iter().map(|event| event.kind).collect::<Vec<_>>(),
            ["grant_issued", "operation_reserved", "operation_settled"]
        );
    }

    #[test]
    fn dropped_permit_consumes_as_unknown_and_does_not_refund() {
        let (host, _, handle) = fixture();
        drop(host.reserve(&handle, request("op-1")).expect("reserve"));
        for index in 0..2 {
            let mut next = request(&format!("op-{}", index + 2));
            next.operation = OperationKind::RunVerificationSimulation;
            if index == 0 {
                host.reserve(&handle, next)
                    .expect("remaining op slot")
                    .settle(Settlement::ConsumedCompleted)
                    .expect("settle");
            } else {
                // The per-operation limit for verification is one.
                assert_eq!(
                    host.reserve(&handle, next).err(),
                    Some(Denial::BudgetExhausted)
                );
            }
        }
        let events = host.evidence();
        assert!(
            events.iter().any(|event| {
                event.kind == "operation_settled" && event.reservation_id.is_some()
            })
        );
        assert_eq!(
            events.last().map(|event| (event.kind, event.reason)),
            Some(("operation_rejected", Some(Denial::BudgetExhausted)))
        );
    }

    #[test]
    fn released_not_started_refunds_all_dimensions() {
        let (host, _, handle) = fixture();
        host.reserve(&handle, request("op-1"))
            .expect("reserve")
            .settle(Settlement::ReleasedNotStarted)
            .expect("release");
        host.reserve(&handle, request("op-2"))
            .expect("same budget remains")
            .settle(Settlement::ConsumedCompleted)
            .expect("settle");
    }

    #[test]
    fn expiry_and_revocation_are_checked_before_reservation() {
        let (host, clock, handle) = fixture();
        clock.set(100);
        assert_eq!(
            host.reserve(&handle, request("expired")).err(),
            Some(Denial::Expired)
        );
        let (host, _, handle) = fixture();
        host.revoke(&handle).expect("revoke");
        assert_eq!(
            host.reserve(&handle, request("revoked")).err(),
            Some(Denial::Revoked)
        );
    }

    #[test]
    fn portable_path_grammar_rejects_ambiguous_and_unbounded_paths() {
        assert!(valid_relative_path("README.md"));
        assert!(valid_relative_path("src/project tests/file_name.rs"));

        for invalid in [
            "/etc/passwd",
            "src/../secret",
            "src//file.rs",
            "./Cargo.toml",
            "src/./file.rs",
            "src\\file.rs",
            "C:/secret.txt",
            "src/name:stream",
            "src/file.rs.",
            "src/file.rs ",
            "src/CON",
            "src/con.txt",
            "src/PRN.log",
            "src/COM1.txt",
            "src/LPT9.data",
            "src/.git/config",
            "src/.GIT/config",
            "src/bad<name>.rs",
            "src/bad|name.rs",
            "src/control\u{0001}.rs",
            "src/café.rs",
        ] {
            assert!(
                !valid_relative_path(invalid),
                "unexpectedly accepted {invalid:?}"
            );
        }

        assert!(!valid_relative_path(&"x".repeat(MAX_PATH_BYTES + 1)));
        assert!(!valid_relative_path(&format!(
            "{}/file.rs",
            "x".repeat(MAX_PATH_COMPONENT_BYTES + 1)
        )));
        assert!(!valid_relative_path(
            &vec!["x"; MAX_PATH_COMPONENTS + 1].join("/")
        ));
    }

    #[test]
    fn allowed_path_set_rejects_case_fold_collisions_and_excessive_scope() {
        let directory_collision = ["Src/lib.rs", "src/tests.rs"]
            .into_iter()
            .map(str::to_owned)
            .collect::<BTreeSet<_>>();
        assert!(!valid_allowed_paths(&directory_collision));

        let file_collision = ["src/Lib.rs", "src/lib.rs"]
            .into_iter()
            .map(str::to_owned)
            .collect::<BTreeSet<_>>();
        assert!(!valid_allowed_paths(&file_collision));

        let unambiguous = ["src/lib.rs", "src/tests.rs"]
            .into_iter()
            .map(str::to_owned)
            .collect::<BTreeSet<_>>();
        assert!(valid_allowed_paths(&unambiguous));

        let excessive = (0..=MAX_ALLOWED_PATHS)
            .map(|index| format!("dir{index}/file.rs"))
            .collect::<BTreeSet<_>>();
        assert!(!valid_allowed_paths(&excessive));
    }

    #[test]
    fn grant_issuance_rejects_case_ambiguous_allowed_path_prefixes() {
        let (host, _, handle) = fixture();
        let mut authorization = host
            .ledger
            .lock()
            .expect("ledger")
            .grants
            .get(&handle.id)
            .expect("grant")
            .authorization
            .clone();
        authorization.event_id = "auth-case-fold-collision".into();
        authorization.scope.allowed_paths = ["Src/lib.rs", "src/tests.rs"]
            .into_iter()
            .map(str::to_owned)
            .collect();
        assert_eq!(
            host.issue(authorization).err(),
            Some(Denial::InvalidAuthorization)
        );
    }

    #[test]
    fn request_path_requires_exact_allowlist_spelling() {
        let (host, _, handle) = fixture();
        let mut differently_cased = request("case-mismatch");
        differently_cased.path = Some("SRC/lib.rs".into());
        assert_eq!(
            host.reserve(&handle, differently_cased).err(),
            Some(Denial::InvalidPath)
        );
    }

    #[test]
    fn oversized_authorization_metadata_is_rejected_before_grant_insertion() {
        let (host, _, handle) = fixture();
        let original = {
            let ledger = host.ledger.lock().expect("ledger");
            ledger
                .grants
                .get(&handle.id)
                .expect("existing grant")
                .authorization
                .clone()
        };

        let mut authorization = original.clone();
        authorization.event_id = "x".repeat(MAX_IDENTIFIER_BYTES + 1);
        assert_eq!(host.issue(authorization), Err(Denial::InvalidAuthorization));

        let mut authorization = original.clone();
        authorization.event_digest = "x".repeat(MAX_IDENTIFIER_BYTES + 1);
        assert_eq!(host.issue(authorization), Err(Denial::InvalidAuthorization));

        let mut authorization = original.clone();
        authorization.scope.task_id = "x".repeat(MAX_IDENTIFIER_BYTES + 1);
        assert_eq!(host.issue(authorization), Err(Denial::InvalidAuthorization));

        let mut authorization = original.clone();
        authorization.scope.subject_id = "x".repeat(MAX_IDENTIFIER_BYTES + 1);
        assert_eq!(host.issue(authorization), Err(Denial::InvalidAuthorization));

        let mut authorization = original.clone();
        authorization.scope.repository_name =
            format!("owner/{}", "x".repeat(MAX_REPOSITORY_NAME_BYTES));
        assert_eq!(host.issue(authorization), Err(Denial::InvalidAuthorization));

        let mut authorization = original.clone();
        authorization.scope.branch_ref = format!("refs/heads/{}", "x".repeat(MAX_BRANCH_REF_BYTES));
        assert_eq!(host.issue(authorization), Err(Denial::InvalidAuthorization));

        let mut authorization = original.clone();
        authorization.scope.policy_digest = "x".repeat(MAX_POLICY_DIGEST_BYTES + 1);
        assert_eq!(host.issue(authorization), Err(Denial::InvalidAuthorization));

        assert_eq!(
            host.ledger.lock().expect("ledger").grants.len(),
            1,
            "invalid authorizations must not insert additional grants"
        );
    }

    #[test]
    fn oversized_request_metadata_is_rejected_before_reservation() {
        let (host, _, handle) = fixture();

        let mut oversized_task = request("oversized-task");
        oversized_task.task_id = "x".repeat(MAX_IDENTIFIER_BYTES + 1);
        assert_eq!(
            host.reserve(&handle, oversized_task).err(),
            Some(Denial::ScopeMismatch)
        );

        let mut oversized_repository = request("oversized-repository");
        oversized_repository.repository_name =
            format!("owner/{}", "x".repeat(MAX_REPOSITORY_NAME_BYTES));
        assert_eq!(
            host.reserve(&handle, oversized_repository).err(),
            Some(Denial::ScopeMismatch)
        );

        let mut oversized_branch = request("oversized-branch");
        oversized_branch.branch_ref = format!("refs/heads/{}", "x".repeat(MAX_BRANCH_REF_BYTES));
        assert_eq!(
            host.reserve(&handle, oversized_branch).err(),
            Some(Denial::ScopeMismatch)
        );

        let mut oversized_digest = request("oversized-policy-digest");
        oversized_digest.policy_digest = "x".repeat(MAX_POLICY_DIGEST_BYTES + 1);
        assert_eq!(
            host.reserve(&handle, oversized_digest).err(),
            Some(Denial::ScopeMismatch)
        );

        assert!(
            host.ledger.lock().expect("ledger").reservations.is_empty(),
            "invalid request metadata must not create reservations"
        );
    }

    #[test]
    fn scope_and_path_mismatches_fail_closed() {
        let (host, _, handle) = fixture();
        let mut wrong_repo = request("repo");
        wrong_repo.repository_id = 99;
        assert_eq!(
            host.reserve(&handle, wrong_repo).err(),
            Some(Denial::ScopeMismatch)
        );
        let mut traversal = request("path");
        traversal.path = Some("src/../secret".into());
        assert_eq!(
            host.reserve(&handle, traversal).err(),
            Some(Denial::InvalidPath)
        );
        let mut unlisted = request("unlisted");
        unlisted.path = Some("Cargo.toml".into());
        assert_eq!(
            host.reserve(&handle, unlisted).err(),
            Some(Denial::InvalidPath)
        );
        let mut missing = request("missing-path");
        missing.path = None;
        assert_eq!(
            host.reserve(&handle, missing).err(),
            Some(Denial::InvalidPath)
        );
    }

    #[test]
    fn duplicate_operation_or_idempotency_key_is_rejected() {
        let (host, _, handle) = fixture();
        let first = request("same");
        host.reserve(&handle, first.clone()).expect("first");
        let mut duplicate = first;
        duplicate.idempotency_key = "different".into();
        assert_eq!(host.reserve(&handle, duplicate).err(), Some(Denial::Replay));
        let mut duplicate_key = request("other");
        duplicate_key.idempotency_key = "idem-same".into();
        assert_eq!(
            host.reserve(&handle, duplicate_key).err(),
            Some(Denial::Replay)
        );
    }

    #[test]
    fn evidence_failure_prevents_grant_or_permit_issuance() {
        let (host, _, handle) = fixture();
        host.fail_next_evidence_append();
        assert_eq!(
            host.reserve(&handle, request("no-evidence")).err(),
            Some(Denial::EvidenceUnavailable)
        );
    }

    #[test]
    fn settlement_evidence_failure_consumes_unknown_and_poison_fails_closed() {
        let (host, _, handle) = fixture();
        let permit = host
            .reserve(&handle, request("settlement-failure"))
            .expect("reserve");
        host.fail_next_evidence_append();
        assert_eq!(
            permit.settle(Settlement::ConsumedCompleted),
            Err(Denial::EvidenceUnavailable)
        );

        assert_eq!(
            host.reserve(&handle, request("after-poison")).err(),
            Some(Denial::LedgerUnavailable)
        );
        assert_eq!(host.revoke(&handle), Err(Denial::LedgerUnavailable));

        let mut authorization = {
            let ledger = host.ledger.lock().expect("ledger");
            ledger
                .grants
                .get(&handle.id)
                .expect("existing grant")
                .authorization
                .clone()
        };
        authorization.event_id = "authorization-after-settlement-evidence-failure".into();
        authorization.event_digest = "digest-after-settlement-evidence-failure".into();
        assert_eq!(
            host.issue(authorization).err(),
            Some(Denial::LedgerUnavailable)
        );
    }

    #[test]
    fn settlement_counter_overflow_poisons_before_evidence_or_state_mutation() {
        for overflow_spent_operations in [false, true] {
            let (host, _, handle) = fixture();
            let permit = host
                .reserve(&handle, request("settlement-counter-overflow"))
                .expect("reserve");
            {
                let mut ledger = host.ledger.lock().expect("ledger");
                let grant = ledger.grants.get_mut(&handle.id).expect("grant");
                if overflow_spent_operations {
                    grant
                        .spent_per_operation
                        .insert(OperationKind::InspectSnapshot, u64::MAX);
                } else {
                    grant.spent.input_bytes = u64::MAX;
                }
            }
            let evidence_before = host.evidence();

            assert_eq!(
                permit.settle(Settlement::ConsumedCompleted),
                Err(Denial::LedgerUnavailable)
            );

            let ledger = host.ledger.lock().expect("ledger");
            let grant = ledger.grants.get(&handle.id).expect("grant");
            let reservation = ledger.reservations.values().next().expect("reservation");
            assert!(ledger.poisoned);
            assert_eq!(reservation.state, ReservationState::Reserved);
            assert_eq!(
                grant.reserved,
                Usage {
                    operations: 1,
                    input_bytes: 5,
                    output_bytes: 7,
                    execution_units: 1,
                }
            );
            assert_eq!(
                grant.spent,
                if overflow_spent_operations {
                    Usage::ZERO
                } else {
                    Usage {
                        operations: 0,
                        input_bytes: u64::MAX,
                        output_bytes: 0,
                        execution_units: 0,
                    }
                }
            );
            assert_eq!(
                grant
                    .reserved_per_operation
                    .get(&OperationKind::InspectSnapshot)
                    .copied(),
                Some(1)
            );
            assert_eq!(
                grant
                    .spent_per_operation
                    .get(&OperationKind::InspectSnapshot)
                    .copied()
                    .unwrap_or(0),
                if overflow_spent_operations {
                    u64::MAX
                } else {
                    0
                }
            );
            assert_eq!(ledger.evidence.events, evidence_before);
        }
    }

    #[test]
    fn settlement_evidence_failure_counter_overflow_poisons_without_partial_accounting() {
        for overflow_spent_operations in [false, true] {
            let (host, _, handle) = fixture();
            let permit = host
                .reserve(&handle, request("settlement-evidence-counter-overflow"))
                .expect("reserve");
            {
                let mut ledger = host.ledger.lock().expect("ledger");
                let grant = ledger.grants.get_mut(&handle.id).expect("grant");
                if overflow_spent_operations {
                    grant
                        .spent_per_operation
                        .insert(OperationKind::InspectSnapshot, u64::MAX);
                } else {
                    grant.spent.input_bytes = u64::MAX;
                }
            }
            let evidence_before = host.evidence();
            host.fail_next_evidence_append();

            assert_eq!(
                permit.settle(Settlement::ConsumedCompleted),
                Err(Denial::LedgerUnavailable)
            );

            let ledger = host.ledger.lock().expect("ledger");
            let grant = ledger.grants.get(&handle.id).expect("grant");
            let reservation = ledger.reservations.values().next().expect("reservation");
            assert!(ledger.poisoned);
            assert_eq!(reservation.state, ReservationState::Reserved);
            assert_eq!(
                grant.reserved,
                Usage {
                    operations: 1,
                    input_bytes: 5,
                    output_bytes: 7,
                    execution_units: 1,
                }
            );
            assert_eq!(
                grant.spent,
                if overflow_spent_operations {
                    Usage::ZERO
                } else {
                    Usage {
                        operations: 0,
                        input_bytes: u64::MAX,
                        output_bytes: 0,
                        execution_units: 0,
                    }
                }
            );
            assert_eq!(
                grant
                    .reserved_per_operation
                    .get(&OperationKind::InspectSnapshot)
                    .copied(),
                Some(1)
            );
            assert_eq!(
                grant
                    .spent_per_operation
                    .get(&OperationKind::InspectSnapshot)
                    .copied()
                    .unwrap_or(0),
                if overflow_spent_operations {
                    u64::MAX
                } else {
                    0
                }
            );
            assert_eq!(ledger.evidence.events, evidence_before);
        }
    }

    #[test]
    fn settlement_reserved_dimension_underflow_poisons_before_evidence_or_mutation() {
        for dimension in [
            "operations",
            "input_bytes",
            "output_bytes",
            "execution_units",
        ] {
            let (host, _, handle) = fixture();
            let permit = host
                .reserve(&handle, request(&format!("reserved-underflow-{dimension}")))
                .expect("reserve");
            let expected_reserved = {
                let mut ledger = host.ledger.lock().expect("ledger");
                let grant = ledger.grants.get_mut(&handle.id).expect("grant");
                match dimension {
                    "operations" => grant.reserved.operations = 0,
                    "input_bytes" => grant.reserved.input_bytes -= 1,
                    "output_bytes" => grant.reserved.output_bytes -= 1,
                    "execution_units" => grant.reserved.execution_units = 0,
                    _ => unreachable!(),
                }
                grant.reserved
            };
            let evidence_before = host.evidence();

            assert_eq!(
                permit.settle(Settlement::ConsumedCompleted),
                Err(Denial::LedgerUnavailable),
                "{dimension} underflow must fail closed"
            );

            let ledger = host.ledger.lock().expect("ledger");
            let grant = ledger.grants.get(&handle.id).expect("grant");
            let reservation = ledger.reservations.values().next().expect("reservation");
            assert!(
                ledger.poisoned,
                "{dimension} underflow must poison the ledger"
            );
            assert_eq!(reservation.state, ReservationState::Reserved);
            assert_eq!(grant.reserved, expected_reserved);
            assert_eq!(grant.spent, Usage::ZERO);
            assert_eq!(
                grant
                    .reserved_per_operation
                    .get(&OperationKind::InspectSnapshot),
                Some(&1)
            );
            assert_eq!(ledger.evidence.events, evidence_before);
        }
    }

    #[test]
    fn settlement_reserved_operation_counter_missing_or_zero_poisons_before_evidence() {
        for missing in [false, true] {
            let (host, _, handle) = fixture();
            let permit = host
                .reserve(
                    &handle,
                    request(if missing {
                        "reserved-op-missing"
                    } else {
                        "reserved-op-zero"
                    }),
                )
                .expect("reserve");
            {
                let mut ledger = host.ledger.lock().expect("ledger");
                let grant = ledger.grants.get_mut(&handle.id).expect("grant");
                if missing {
                    grant
                        .reserved_per_operation
                        .remove(&OperationKind::InspectSnapshot);
                } else {
                    grant
                        .reserved_per_operation
                        .insert(OperationKind::InspectSnapshot, 0);
                }
                // Even when the evidence sink is configured to fail, invalid
                // reservation accounting is detected before append is attempted.
                ledger.evidence.fail_next_append = true;
            }
            let evidence_before = host.evidence();

            assert_eq!(
                permit.settle(Settlement::ConsumedCompleted),
                Err(Denial::LedgerUnavailable)
            );

            let ledger = host.ledger.lock().expect("ledger");
            let grant = ledger.grants.get(&handle.id).expect("grant");
            let reservation = ledger.reservations.values().next().expect("reservation");
            assert!(ledger.poisoned);
            assert_eq!(reservation.state, ReservationState::Reserved);
            assert_eq!(
                grant.reserved,
                Usage {
                    operations: 1,
                    input_bytes: 5,
                    output_bytes: 7,
                    execution_units: 1,
                }
            );
            assert_eq!(grant.spent, Usage::ZERO);
            assert_eq!(
                grant
                    .reserved_per_operation
                    .get(&OperationKind::InspectSnapshot)
                    .copied(),
                if missing { None } else { Some(0) }
            );
            assert_eq!(ledger.evidence.events, evidence_before);
            assert!(ledger.evidence.fail_next_append);
        }
    }

    #[test]
    fn rejected_operations_emit_sanitized_reason_evidence() {
        let (host, _, handle) = fixture();
        let mut denied = request("wrong-repository");
        denied.repository_id = 999;
        assert_eq!(
            host.reserve(&handle, denied).err(),
            Some(Denial::ScopeMismatch)
        );
        let events = host.evidence();
        let rejection = events.last().expect("rejection event");
        assert_eq!(rejection.kind, "operation_rejected");
        assert_eq!(rejection.reason, Some(Denial::ScopeMismatch));
        assert_eq!(rejection.operation, Some(OperationKind::InspectSnapshot));
        assert_eq!(rejection.reservation_id, None);
    }

    #[test]
    fn rejection_evidence_failure_poison_fails_closed() {
        let (host, _, handle) = fixture();
        host.fail_next_evidence_append();
        let mut invalid = request("invalid-but-no-reservation");
        invalid.repository_id = 999;
        assert_eq!(
            host.reserve(&handle, invalid).err(),
            Some(Denial::EvidenceUnavailable)
        );
        assert_eq!(
            host.reserve(&handle, request("after-rejection-log-failure"))
                .err(),
            Some(Denial::LedgerUnavailable)
        );
    }

    #[test]
    fn revocation_race_has_one_serialized_reservation_boundary() {
        let (host, _, handle) = fixture();
        let host = Arc::new(host);
        let handle = Arc::new(handle);
        let barrier = Arc::new(std::sync::Barrier::new(3));

        let reserve_host = Arc::clone(&host);
        let reserve_handle = Arc::clone(&handle);
        let reserve_barrier = Arc::clone(&barrier);
        let reserve_thread = thread::spawn(move || {
            reserve_barrier.wait();
            reserve_host.reserve(&reserve_handle, request("race-reservation"))
        });

        let revoke_host = Arc::clone(&host);
        let revoke_handle = Arc::clone(&handle);
        let revoke_barrier = Arc::clone(&barrier);
        let revoke_thread = thread::spawn(move || {
            revoke_barrier.wait();
            revoke_host.revoke(&revoke_handle)
        });

        barrier.wait();
        let reservation = reserve_thread.join().expect("reservation thread");
        revoke_thread
            .join()
            .expect("revocation thread")
            .expect("revoke");

        let events = host.evidence();
        let reserved_at = events
            .iter()
            .position(|event| event.kind == "operation_reserved");
        let revoked_at = events
            .iter()
            .position(|event| event.kind == "grant_revoked");
        let rejected_at = events.iter().position(|event| {
            event.kind == "operation_rejected" && event.reason == Some(Denial::Revoked)
        });

        match reservation {
            Ok(permit) => {
                assert!(reserved_at.is_some());
                assert!(revoked_at.is_some());
                assert!(reserved_at < revoked_at);
                permit
                    .settle(Settlement::ConsumedCompleted)
                    .expect("in-flight settle");
            }
            Err(Denial::Revoked) => {
                assert!(revoked_at.is_some());
                assert!(rejected_at.is_some());
                assert!(revoked_at < rejected_at);
            }
            Err(other) => panic!("unexpected race result: {other:?}"),
        }

        assert_eq!(
            host.reserve(&handle, request("after-revocation")).err(),
            Some(Denial::Revoked)
        );
    }

    #[test]
    fn each_budget_dimension_rejects_without_partial_reservation() {
        for dimension in ["input", "output", "execution"] {
            let (host, _, handle) = fixture();
            {
                let mut ledger = host.ledger.lock().expect("ledger");
                let grant = ledger.grants.get_mut(&handle.id).expect("grant");
                match dimension {
                    "input" => grant.authorization.limits.input_bytes = 4,
                    "output" => grant.authorization.limits.output_bytes = 6,
                    "execution" => grant.authorization.limits.execution_units = 0,
                    _ => unreachable!(),
                }
            }

            let mut over_limit = request(&format!("over-{dimension}"));
            match dimension {
                "input" => over_limit.input_bytes = 5,
                "output" => over_limit.output_bytes = 7,
                "execution" => over_limit.execution_units = 1,
                _ => unreachable!(),
            }
            assert_eq!(
                host.reserve(&handle, over_limit).err(),
                Some(Denial::BudgetExhausted),
                "{dimension} budget should reject"
            );

            let mut within_limit = request(&format!("within-{dimension}"));
            match dimension {
                "input" => within_limit.input_bytes = 4,
                "output" => within_limit.output_bytes = 6,
                "execution" => within_limit.execution_units = 0,
                _ => unreachable!(),
            }
            host.reserve(&handle, within_limit)
                .expect("failed preflight must not partially reserve other dimensions");
        }
    }

    #[test]
    fn concurrent_reservations_cannot_oversubscribe_multiple_budget_dimensions() {
        let (host, _, handle) = fixture();
        {
            let mut ledger = host.ledger.lock().expect("ledger");
            let grant = ledger.grants.get_mut(&handle.id).expect("grant");
            grant.authorization.limits.input_bytes = 5;
            grant.authorization.limits.output_bytes = 7;
            grant.authorization.limits.execution_units = 1;
        }
        let host = Arc::new(host);
        let handle = Arc::new(handle);
        let barrier = Arc::new(std::sync::Barrier::new(17));
        let mut threads = Vec::new();
        for index in 0..16 {
            let host = Arc::clone(&host);
            let handle = Arc::clone(&handle);
            let barrier = Arc::clone(&barrier);
            threads.push(thread::spawn(move || {
                barrier.wait();
                host.reserve(&handle, request(&format!("multi-budget-{index}")))
            }));
        }
        barrier.wait();
        let permits = threads
            .into_iter()
            .filter_map(|thread| thread.join().expect("reservation thread").ok())
            .collect::<Vec<_>>();
        assert_eq!(permits.len(), 1);

        permits
            .into_iter()
            .next()
            .expect("one reservation")
            .settle(Settlement::ConsumedCompleted)
            .expect("settle");
        let ledger = host.ledger.lock().expect("ledger");
        let grant = ledger.grants.get(&handle.id).expect("grant");
        assert_eq!(grant.spent.operations, 1);
        assert_eq!(grant.spent.input_bytes, 5);
        assert_eq!(grant.spent.output_bytes, 7);
        assert_eq!(grant.spent.execution_units, 1);
        assert_eq!(grant.reserved, Usage::ZERO);
    }

    #[test]
    fn add_usage_overflow_does_not_partially_mutate_counters() {
        let mut usage = Usage {
            operations: 2,
            input_bytes: u64::MAX,
            output_bytes: 4,
            execution_units: 6,
        };
        assert_eq!(
            add_usage(
                &mut usage,
                Usage {
                    operations: 1,
                    input_bytes: 1,
                    output_bytes: 1,
                    execution_units: 1,
                }
            ),
            Err(Denial::BudgetExhausted)
        );
        assert_eq!(
            usage,
            Usage {
                operations: 2,
                input_bytes: u64::MAX,
                output_bytes: 4,
                execution_units: 6,
            }
        );
    }

    #[test]
    fn concurrent_requests_cannot_oversubscribe_total_budget() {
        let (host, _, handle) = fixture();
        let host = Arc::new(host);
        let handle = Arc::new(handle);
        let mut threads = Vec::new();
        for index in 0..16 {
            let host = Arc::clone(&host);
            let handle = Arc::clone(&handle);
            threads.push(thread::spawn(move || {
                let mut req = request(&format!("parallel-{index}"));
                req.operation = OperationKind::RunVerificationSimulation;
                host.reserve(&handle, req).is_ok()
            }));
        }
        let accepted = threads
            .into_iter()
            .map(|thread| thread.join().expect("thread"))
            .filter(|accepted| *accepted)
            .count();
        assert_eq!(accepted, 1);
    }
    #[test]
    fn forged_unknown_and_stale_generation_handles_are_rejected() {
        let (host, _, handle) = fixture();
        let unknown = GrantHandle {
            id: u64::MAX,
            generation: 1,
        };
        assert_eq!(
            host.reserve(&unknown, request("unknown-handle")).err(),
            Some(Denial::UnknownGrant)
        );
        let stale = GrantHandle {
            id: handle.id,
            generation: handle.generation + 1,
        };
        assert_eq!(
            host.reserve(&stale, request("stale-generation")).err(),
            Some(Denial::UnknownGrant)
        );
        assert_eq!(host.revoke(&unknown), Err(Denial::UnknownGrant));
        assert_eq!(host.revoke(&stale), Err(Denial::UnknownGrant));
    }

    #[test]
    fn lock_poisoning_fails_closed_for_issue_revoke_reserve_and_settlement() {
        use std::panic::{AssertUnwindSafe, catch_unwind};
        let (host, _, handle) = fixture();
        let permit = host
            .reserve(&handle, request("poison-settlement"))
            .expect("reserve before poison");
        let ledger = Arc::clone(&host.ledger);
        let _ = catch_unwind(AssertUnwindSafe(|| {
            let _guard = ledger.lock().expect("lock before deliberate poison");
            panic!("deliberately poison coordinator mutex");
        }));
        assert_eq!(
            host.reserve(&handle, request("after-poison-reserve")).err(),
            Some(Denial::LedgerUnavailable)
        );
        assert_eq!(host.revoke(&handle), Err(Denial::LedgerUnavailable));
        assert_eq!(
            host.issue(AuthorizationRecord {
                event_id: "later-auth".into(),
                event_digest: "later-digest".into(),
                scope: GrantScope {
                    task_id: "task".into(),
                    subject_id: "subject".into(),
                    repository_id: 1,
                    repository_name: "owner/repo".into(),
                    base_commit: "a".repeat(40),
                    candidate_commit: "b".repeat(40),
                    branch_ref: "refs/heads/main".into(),
                    operations: [OperationKind::InspectSnapshot].into_iter().collect(),
                    allowed_paths: BTreeSet::new(),
                    policy_digest: "digest".into(),
                    policy_version: 1,
                },
                limits: BudgetLimits {
                    total_operations: 1,
                    per_operation: [(OperationKind::InspectSnapshot, 1)].into_iter().collect(),
                    input_bytes: 1,
                    output_bytes: 1,
                    execution_units: 1,
                },
                expires_at_monotonic: 100,
            })
            .err(),
            Some(Denial::LedgerUnavailable)
        );
        assert_eq!(
            permit.settle(Settlement::ConsumedCompleted),
            Err(Denial::LedgerUnavailable)
        );
    }

    #[test]
    fn accounting_invariants_hold_for_release_completed_and_unknown_settlement() {
        for outcome in [
            Settlement::ReleasedNotStarted,
            Settlement::ConsumedCompleted,
            Settlement::ConsumedOutcomeUnknown,
        ] {
            let (host, _, handle) = fixture();
            let permit = host
                .reserve(&handle, request("accounting"))
                .expect("reserve");
            {
                let ledger = host.ledger.lock().expect("ledger");
                let grant = ledger.grants.get(&handle.id).expect("grant");
                assert_eq!(
                    grant.reserved,
                    Usage {
                        operations: 1,
                        input_bytes: 5,
                        output_bytes: 7,
                        execution_units: 1,
                    }
                );
                assert_eq!(grant.spent, Usage::ZERO);
                let reservation = ledger.reservations.values().next().expect("reservation");
                assert_eq!(reservation.state, ReservationState::Reserved);
            }
            permit.settle(outcome).expect("settle");
            let ledger = host.ledger.lock().expect("ledger");
            let grant = ledger.grants.get(&handle.id).expect("grant");
            assert_eq!(grant.reserved, Usage::ZERO);
            let expected_spent = if outcome == Settlement::ReleasedNotStarted {
                Usage::ZERO
            } else {
                Usage {
                    operations: 1,
                    input_bytes: 5,
                    output_bytes: 7,
                    execution_units: 1,
                }
            };
            assert_eq!(grant.spent, expected_spent);
            let reservation = ledger.reservations.values().next().expect("reservation");
            let expected_state = match outcome {
                Settlement::ReleasedNotStarted => ReservationState::ReleasedNotStarted,
                Settlement::ConsumedCompleted => ReservationState::ConsumedCompleted,
                Settlement::ConsumedOutcomeUnknown => ReservationState::ConsumedOutcomeUnknown,
            };
            assert_eq!(reservation.state, expected_state);
            assert_eq!(
                grant
                    .reserved_per_operation
                    .get(&OperationKind::InspectSnapshot)
                    .copied()
                    .unwrap_or(0),
                0
            );
            assert_eq!(
                grant
                    .spent_per_operation
                    .get(&OperationKind::InspectSnapshot)
                    .copied()
                    .unwrap_or(0),
                if outcome != Settlement::ReleasedNotStarted {
                    1
                } else {
                    0
                }
            );
        }
    }

    #[test]
    fn rejection_evidence_sequence_matches_decision_order_under_contention() {
        let (host, _, handle) = fixture();
        let host = Arc::new(host);
        let handle = Arc::new(handle);
        let barrier = Arc::new(std::sync::Barrier::new(17));
        let mut threads = Vec::new();
        for index in 0..16 {
            let host = Arc::clone(&host);
            let handle = Arc::clone(&handle);
            let barrier = Arc::clone(&barrier);
            threads.push(thread::spawn(move || {
                barrier.wait();
                let mut denied = request(&format!("ordered-denial-{index}"));
                denied.repository_id = 9000 + index;
                assert_eq!(
                    host.reserve(&handle, denied).err(),
                    Some(Denial::ScopeMismatch)
                );
            }));
        }
        barrier.wait();
        for thread in threads {
            thread.join().expect("denial thread");
        }
        let events = host.evidence();
        assert_eq!(events.len(), 17);
        assert_eq!(events.first().map(|event| event.kind), Some("grant_issued"));
        assert!(
            events
                .windows(2)
                .all(|pair| pair[0].sequence < pair[1].sequence)
        );
        assert!(
            events[1..]
                .iter()
                .all(|event| event.kind == "operation_rejected")
        );
    }

    #[test]
    fn authorization_event_can_issue_only_one_grant_even_with_changed_digest() {
        let (host, _, handle) = fixture();
        let authorization = host
            .ledger
            .lock()
            .expect("ledger")
            .grants
            .get(&handle.id)
            .expect("grant")
            .authorization
            .clone();

        assert_eq!(
            host.issue(authorization.clone()).err(),
            Some(Denial::AuthorizationAlreadyConsumed)
        );

        let mut altered = authorization.clone();
        altered.event_digest = "different-digest".into();
        assert_eq!(
            host.issue(altered).err(),
            Some(Denial::AuthorizationAlreadyConsumed)
        );

        let mut altered_scope = authorization;
        altered_scope.scope.task_id = "different-task".into();
        assert_eq!(
            host.issue(altered_scope).err(),
            Some(Denial::AuthorizationAlreadyConsumed)
        );

        let ledger = host.ledger.lock().expect("ledger");
        assert_eq!(ledger.grants.len(), 1);
        assert_eq!(ledger.consumed_authorizations.len(), 1);
        assert_eq!(
            ledger
                .consumed_authorizations
                .get("auth-1")
                .map(String::as_str),
            Some("auth-digest")
        );
        let issued = ledger
            .evidence
            .events
            .iter()
            .find(|event| event.kind == "grant_issued")
            .expect("grant issuance evidence");
        assert_eq!(issued.authorization_event_id.as_deref(), Some("auth-1"));
        assert_eq!(
            issued.authorization_event_digest.as_deref(),
            Some("auth-digest")
        );
    }

    #[test]
    fn authorization_is_not_consumed_when_grant_evidence_append_fails() {
        let (host, _, handle) = fixture();
        let mut authorization = host
            .ledger
            .lock()
            .expect("ledger")
            .grants
            .get(&handle.id)
            .expect("grant")
            .authorization
            .clone();
        authorization.event_id = "auth-evidence-retry".into();
        authorization.event_digest = "evidence-retry-digest".into();

        host.fail_next_evidence_append();
        assert_eq!(
            host.issue(authorization.clone()).err(),
            Some(Denial::EvidenceUnavailable)
        );
        {
            let ledger = host.ledger.lock().expect("ledger");
            assert!(
                !ledger
                    .consumed_authorizations
                    .contains_key("auth-evidence-retry")
            );
            assert_eq!(ledger.grants.len(), 1);
        }

        host.issue(authorization)
            .expect("retry after evidence recovers");
        let ledger = host.ledger.lock().expect("ledger");
        assert_eq!(
            ledger
                .consumed_authorizations
                .get("auth-evidence-retry")
                .map(String::as_str),
            Some("evidence-retry-digest")
        );
        assert_eq!(ledger.grants.len(), 2);
    }

    #[test]
    fn concurrent_replay_of_one_authorization_creates_exactly_one_grant() {
        let (host, _, handle) = fixture();
        let mut authorization = host
            .ledger
            .lock()
            .expect("ledger")
            .grants
            .get(&handle.id)
            .expect("grant")
            .authorization
            .clone();
        authorization.event_id = "auth-concurrent-replay".into();
        authorization.event_digest = "concurrent-replay-digest".into();

        let host = Arc::new(host);
        let barrier = Arc::new(std::sync::Barrier::new(17));
        let mut threads = Vec::new();
        for _ in 0..16 {
            let host = Arc::clone(&host);
            let barrier = Arc::clone(&barrier);
            let authorization = authorization.clone();
            threads.push(thread::spawn(move || {
                barrier.wait();
                host.issue(authorization)
            }));
        }
        barrier.wait();

        let results = threads
            .into_iter()
            .map(|thread| thread.join().expect("authorization thread"))
            .collect::<Vec<_>>();
        assert_eq!(results.iter().filter(|result| result.is_ok()).count(), 1);
        assert_eq!(
            results
                .iter()
                .filter(
                    |result| result.as_ref().err() == Some(&Denial::AuthorizationAlreadyConsumed)
                )
                .count(),
            15
        );

        let ledger = host.ledger.lock().expect("ledger");
        assert_eq!(ledger.grants.len(), 2);
        assert_eq!(ledger.consumed_authorizations.len(), 2);
        assert_eq!(
            ledger
                .evidence
                .events
                .iter()
                .filter(|event| event.kind == "grant_issued")
                .count(),
            2
        );
    }

    #[test]
    fn grant_identifier_exhaustion_fails_before_evidence_or_state_mutation() {
        let (host, _, handle) = fixture();
        let authorization = {
            let mut ledger = host.ledger.lock().expect("ledger");
            ledger.next_grant_id = u64::MAX;
            let mut authorization = ledger
                .grants
                .get(&handle.id)
                .expect("existing grant")
                .authorization
                .clone();
            authorization.event_id = "auth-counter-exhaustion".into();
            authorization.event_digest = "counter-exhaustion-digest".into();
            authorization
        };
        let before = host.evidence();

        assert_eq!(
            host.issue(authorization).err(),
            Some(Denial::LedgerUnavailable)
        );

        let ledger = host.ledger.lock().expect("ledger");
        assert_eq!(ledger.next_grant_id, u64::MAX);
        assert_eq!(ledger.next_sequence, 2);
        assert_eq!(ledger.grants.len(), 1);
        assert_eq!(ledger.evidence.events, before);
        assert!(
            !ledger
                .consumed_authorizations
                .contains_key("auth-counter-exhaustion")
        );
        assert!(!ledger.poisoned);
    }

    #[test]
    fn grant_issuance_sequence_exhaustion_fails_without_issuing_grant() {
        let (host, _, handle) = fixture();
        let authorization = {
            let mut ledger = host.ledger.lock().expect("ledger");
            ledger.next_sequence = u64::MAX;
            let mut authorization = ledger
                .grants
                .get(&handle.id)
                .expect("existing grant")
                .authorization
                .clone();
            authorization.event_id = "auth-sequence-exhaustion".into();
            authorization.event_digest = "sequence-exhaustion-digest".into();
            authorization
        };
        let before = host.evidence();

        assert_eq!(
            host.issue(authorization).err(),
            Some(Denial::LedgerUnavailable)
        );

        let ledger = host.ledger.lock().expect("ledger");
        assert_eq!(ledger.next_grant_id, 2);
        assert_eq!(ledger.next_sequence, u64::MAX);
        assert_eq!(ledger.grants.len(), 1);
        assert_eq!(ledger.evidence.events, before);
        assert!(
            !ledger
                .consumed_authorizations
                .contains_key("auth-sequence-exhaustion")
        );
        assert!(!ledger.poisoned);
    }

    #[test]
    fn revocation_sequence_exhaustion_preserves_grant_and_evidence() {
        let (host, _, handle) = fixture();
        {
            let mut ledger = host.ledger.lock().expect("ledger");
            ledger.next_sequence = u64::MAX;
        }
        let before = host.evidence();

        assert_eq!(host.revoke(&handle), Err(Denial::LedgerUnavailable));

        let ledger = host.ledger.lock().expect("ledger");
        assert_eq!(ledger.next_sequence, u64::MAX);
        assert!(!ledger.grants.get(&handle.id).expect("grant").revoked);
        assert_eq!(ledger.evidence.events, before);
        assert!(!ledger.poisoned);
    }

    #[test]
    fn reservation_identifier_and_sequence_exhaustion_are_atomic() {
        // Reservation-ID exhaustion must not consume the operation, idempotency
        // key, budget, evidence sequence, or append a reservation event.
        let (host, _, handle) = fixture();
        {
            let mut ledger = host.ledger.lock().expect("ledger");
            ledger.next_reservation_id = u64::MAX;
        }
        let before = host.evidence();
        assert_eq!(
            host.reserve(&handle, request("reservation-id-exhausted"))
                .err(),
            Some(Denial::LedgerUnavailable)
        );
        {
            let ledger = host.ledger.lock().expect("ledger");
            let grant = ledger.grants.get(&handle.id).expect("grant");
            assert_eq!(ledger.next_reservation_id, u64::MAX);
            assert_eq!(ledger.next_sequence, 2);
            assert!(ledger.reservations.is_empty());
            assert!(ledger.operation_ids.is_empty());
            assert!(ledger.idempotency_keys.is_empty());
            assert_eq!(grant.reserved, Usage::ZERO);
            assert_eq!(grant.spent, Usage::ZERO);
            assert_eq!(ledger.evidence.events, before);
            assert!(!ledger.poisoned);
        }

        // Evidence-sequence exhaustion has the same no-partial-reservation
        // guarantee, even though the reservation identifier itself is available.
        let (host, _, handle) = fixture();
        {
            let mut ledger = host.ledger.lock().expect("ledger");
            ledger.next_sequence = u64::MAX;
        }
        let before = host.evidence();
        assert_eq!(
            host.reserve(&handle, request("reservation-sequence-exhausted"))
                .err(),
            Some(Denial::LedgerUnavailable)
        );
        let ledger = host.ledger.lock().expect("ledger");
        let grant = ledger.grants.get(&handle.id).expect("grant");
        assert_eq!(ledger.next_reservation_id, 1);
        assert_eq!(ledger.next_sequence, u64::MAX);
        assert!(ledger.reservations.is_empty());
        assert!(ledger.operation_ids.is_empty());
        assert!(ledger.idempotency_keys.is_empty());
        assert_eq!(grant.reserved, Usage::ZERO);
        assert_eq!(grant.spent, Usage::ZERO);
        assert_eq!(ledger.evidence.events, before);
        assert!(!ledger.poisoned);
    }

    #[test]
    fn settlement_sequence_exhaustion_poisons_without_refunding_or_falsely_settling() {
        let (host, _, handle) = fixture();
        let permit = host
            .reserve(&handle, request("settlement-sequence-exhausted"))
            .expect("reserve");
        let before = host.evidence();
        {
            let mut ledger = host.ledger.lock().expect("ledger");
            ledger.next_sequence = u64::MAX;
        }

        assert_eq!(
            permit.settle(Settlement::ConsumedCompleted),
            Err(Denial::LedgerUnavailable)
        );

        let ledger = host.ledger.lock().expect("ledger");
        let grant = ledger.grants.get(&handle.id).expect("grant");
        let reservation = ledger.reservations.values().next().expect("reservation");
        assert_eq!(ledger.next_sequence, u64::MAX);
        assert_eq!(reservation.state, ReservationState::Reserved);
        assert_eq!(
            grant.reserved,
            Usage {
                operations: 1,
                input_bytes: 5,
                output_bytes: 7,
                execution_units: 1,
            }
        );
        assert_eq!(grant.spent, Usage::ZERO);
        assert_eq!(ledger.evidence.events, before);
        assert!(ledger.poisoned);
    }
}
