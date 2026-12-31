//! Deterministic in-memory reference model for SyntraKey rollback-anchor state.
//!
//! This crate performs no I/O and is not a production security mechanism. It
//! models the protocol's compare/prepare/commit contract and fail-closed local
//! recovery decisions so those rules can be tested without touching hardware.

#![forbid(unsafe_code)]

/// Current version used by this reference model.
pub const PROTOCOL_VERSION: u16 = 1;

/// An independently provisioned anchor identity.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct AnchorId(pub [u8; 16]);

/// An unpredictable installation/store identity.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct StoreId(pub [u8; 16]);

/// Identity reported by the selected backend implementation.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct BackendIdentity(pub [u8; 16]);

/// Unique identifier for one pending transition.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct TransactionId(pub [u8; 16]);

/// The exact evidence-chain checkpoint represented by the anchor.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Checkpoint {
    /// Version of this checkpoint protocol and canonical encoding.
    pub protocol_version: u16,
    /// Stable identity of the anchor instance.
    pub anchor_id: AnchorId,
    /// Random installation identity shared by the database and anchor.
    pub store_id: StoreId,
    /// Monotonic anchor generation.
    pub generation: u64,
    /// Last evidence event sequence represented by this checkpoint.
    pub evidence_sequence: u64,
    /// SHA-256 digest of the exact evidence-chain head.
    pub evidence_digest: [u8; 32],
    /// Durable-store schema version represented by this checkpoint.
    pub schema_version: u32,
}

/// An exact intent durably prepared before the local SQLite mutation commits.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PendingTransition {
    /// Unique transaction ID; retries must reuse this exact ID.
    pub transaction_id: TransactionId,
    /// Full active checkpoint against which this transition was prepared.
    pub previous: Checkpoint,
    /// Exact candidate checkpoint to become active.
    pub candidate: Checkpoint,
    /// Digest of the canonical event batch and mutation descriptor.
    pub batch_digest: [u8; 32],
}

/// Whether the model's backend can currently be trusted for operations.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BackendHealth {
    /// Backend state is readable and eligible for protocol operations.
    Healthy,
    /// Backend is unavailable; callers must fail closed.
    Unavailable,
    /// Backend identity/state cannot be trusted; callers must fail closed.
    Untrusted,
}

/// In-memory receipt representation for one exact committed pending intent.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CommitReceipt {
    /// Complete intent promoted to the active checkpoint.
    pub transition: PendingTransition,
}

/// Coherent readback returned by the model.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AnchorSnapshot {
    /// Current fully committed checkpoint.
    pub active: Checkpoint,
    /// At most one unresolved pending transition.
    pub pending: Option<PendingTransition>,
    /// Complete receipt for the most recently committed transition.
    ///
    /// Retaining the full intent binds the transaction ID, previous and
    /// candidate checkpoints, and batch digest for exact local-marker readback.
    /// The coordinator must confirm local finalization before admitting a later
    /// transition; the backend cannot inspect SQLite itself.
    pub last_committed: Option<CommitReceipt>,
    /// Stable identity of the backend instance.
    pub backend_identity: BackendIdentity,
    /// Current health classification.
    pub health: BackendHealth,
}

/// Result of preparing an exact transition.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PrepareOutcome {
    /// The intent was installed as the sole pending transition.
    Prepared,
    /// The exact same intent was already pending; safe retry.
    AlreadyPrepared,
}

/// Result of committing an exact pending transition.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CommitOutcome {
    /// The pending candidate was promoted to active.
    Committed,
    /// The same transaction had already committed; safe retry.
    AlreadyCommitted,
}

/// Errors produced by the deterministic model.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ModelError {
    /// Backend is unavailable.
    BackendUnavailable,
    /// Backend identity or state is not trusted.
    BackendUntrusted,
    /// A different active checkpoint was observed than the caller expected.
    ActiveCheckpointMismatch,
    /// Another, different pending transaction already exists.
    PendingTransitionExists,
    /// The intent's previous checkpoint does not equal the active checkpoint.
    PreviousCheckpointMismatch,
    /// An all-zero transaction ID is not valid.
    ZeroTransactionId,
    /// A transaction ID was already used for a committed transition.
    TransactionIdReused,
    /// The active generation cannot be incremented without overflow.
    GenerationOverflow,
    /// Candidate generation is not exactly previous generation plus one.
    GenerationNotNext,
    /// Anchor, store, or protocol identity changed inside a transition.
    IdentityChanged,
    /// Evidence sequence did not strictly advance.
    EvidenceSequenceNotAdvanced,
    /// Candidate evidence digest did not change.
    EvidenceDigestUnchanged,
    /// Candidate schema version regressed.
    SchemaVersionDowngrade,
    /// No pending transition exists for the supplied transaction.
    NoPendingTransition,
    /// A different transaction is pending.
    PendingTransactionMismatch,
    /// Initial identity fields must not be all zero.
    InvalidProvisioningIdentity,
    /// Schema version zero is reserved and cannot be provisioned.
    InvalidProvisioningSchema,
    /// A prior checkpoint has an impossible generation/evidence or zero-schema shape.
    InvalidCheckpointShape,
}

/// In-memory model of the backend compare/prepare/commit behavior.
///
/// This is a reference simulator only. Its state exists in process memory and
/// has no durability, authentication, TPM, filesystem, or concurrency guarantee
/// beyond ordinary Rust exclusive mutable access.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MemoryAnchor {
    snapshot: AnchorSnapshot,
    used_transaction_ids: Vec<TransactionId>,
}

impl MemoryAnchor {
    /// Provision a generation-zero empty model instance.
    ///
    /// Identifiers are supplied by the test fixture. This method does not
    /// generate identifiers or perform real anchor provisioning.
    pub fn provision(
        anchor_id: AnchorId,
        store_id: StoreId,
        backend_identity: BackendIdentity,
        schema_version: u32,
    ) -> Result<Self, ModelError> {
        if is_zero(&anchor_id.0) || is_zero(&store_id.0) || is_zero(&backend_identity.0) {
            return Err(ModelError::InvalidProvisioningIdentity);
        }
        if schema_version == 0 {
            return Err(ModelError::InvalidProvisioningSchema);
        }

        let active = Checkpoint {
            protocol_version: PROTOCOL_VERSION,
            anchor_id,
            store_id,
            generation: 0,
            evidence_sequence: 0,
            evidence_digest: [0; 32],
            schema_version,
        };

        Ok(Self {
            snapshot: AnchorSnapshot {
                active,
                pending: None,
                last_committed: None,
                backend_identity,
                health: BackendHealth::Healthy,
            },
            used_transaction_ids: Vec::new(),
        })
    }

    /// Return one coherent snapshot of the model state.
    pub fn read_state(&self) -> AnchorSnapshot {
        self.snapshot
    }

    /// Change the simulated health state for failure-path tests.
    pub fn set_health(&mut self, health: BackendHealth) {
        self.snapshot.health = health;
    }

    /// Atomically compare the full active checkpoint and install one pending
    /// transition. Repeating the identical prepare is idempotent.
    pub fn prepare(
        &mut self,
        expected_active: &Checkpoint,
        pending: PendingTransition,
    ) -> Result<PrepareOutcome, ModelError> {
        self.ensure_healthy()?;

        if let Some(existing) = self.snapshot.pending {
            if existing == pending && expected_active == &existing.previous {
                return Ok(PrepareOutcome::AlreadyPrepared);
            }
            return Err(ModelError::PendingTransitionExists);
        }

        if &self.snapshot.active != expected_active {
            return Err(ModelError::ActiveCheckpointMismatch);
        }

        if self.used_transaction_ids.contains(&pending.transaction_id) {
            return Err(ModelError::TransactionIdReused);
        }

        validate_transition(self.snapshot.active, pending)?;
        self.used_transaction_ids.push(pending.transaction_id);
        self.snapshot.pending = Some(pending);
        Ok(PrepareOutcome::Prepared)
    }

    /// Promote the exact pending candidate to active.
    ///
    /// The complete committed intent is retained in readback so a caller can
    /// reconcile a lost response and verify the exact local pending marker.
    pub fn commit_pending(
        &mut self,
        transaction_id: TransactionId,
    ) -> Result<CommitOutcome, ModelError> {
        self.ensure_healthy()?;

        match self.snapshot.pending {
            Some(pending) if pending.transaction_id == transaction_id => {
                self.snapshot.active = pending.candidate;
                self.snapshot.pending = None;
                self.snapshot.last_committed = Some(CommitReceipt {
                    transition: pending,
                });
                Ok(CommitOutcome::Committed)
            }
            Some(_) => Err(ModelError::PendingTransactionMismatch),
            None if self
                .snapshot
                .last_committed
                .map(|receipt| receipt.transition.transaction_id)
                == Some(transaction_id) =>
            {
                Ok(CommitOutcome::AlreadyCommitted)
            }
            None => Err(ModelError::NoPendingTransition),
        }
    }

    fn ensure_healthy(&self) -> Result<(), ModelError> {
        match self.snapshot.health {
            BackendHealth::Healthy => Ok(()),
            BackendHealth::Unavailable => Err(ModelError::BackendUnavailable),
            BackendHealth::Untrusted => Err(ModelError::BackendUntrusted),
        }
    }
}

fn checkpoint_shape_is_valid(checkpoint: Checkpoint) -> bool {
    if checkpoint.schema_version == 0 {
        return false;
    }

    if checkpoint.generation == 0 {
        checkpoint.evidence_sequence == 0 && checkpoint.evidence_digest == [0; 32]
    } else {
        checkpoint.evidence_sequence >= checkpoint.generation
    }
}

fn validate_transition(active: Checkpoint, pending: PendingTransition) -> Result<(), ModelError> {
    if !checkpoint_shape_is_valid(active) {
        return Err(ModelError::InvalidCheckpointShape);
    }
    if pending.transaction_id.0 == [0; 16] {
        return Err(ModelError::ZeroTransactionId);
    }
    if pending.previous != active {
        return Err(ModelError::PreviousCheckpointMismatch);
    }
    if pending.candidate.anchor_id != active.anchor_id
        || pending.candidate.store_id != active.store_id
        || pending.candidate.protocol_version != active.protocol_version
    {
        return Err(ModelError::IdentityChanged);
    }
    let next_generation = active
        .generation
        .checked_add(1)
        .ok_or(ModelError::GenerationOverflow)?;
    if pending.candidate.generation != next_generation {
        return Err(ModelError::GenerationNotNext);
    }
    if pending.candidate.evidence_sequence <= active.evidence_sequence {
        return Err(ModelError::EvidenceSequenceNotAdvanced);
    }
    if pending.candidate.evidence_digest == active.evidence_digest {
        return Err(ModelError::EvidenceDigestUnchanged);
    }
    if pending.candidate.schema_version < active.schema_version {
        return Err(ModelError::SchemaVersionDowngrade);
    }
    Ok(())
}

/// The evidence-chain head observed through a non-mutating local inspection.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EvidenceHead {
    /// Last event sequence in the verified chain.
    pub sequence: u64,
    /// Digest of the exact last event.
    pub digest: [u8; 32],
    /// Schema version represented by this inspected database.
    pub schema_version: u32,
}

impl EvidenceHead {
    /// Construct a head projection from a checkpoint.
    pub fn from_checkpoint(checkpoint: Checkpoint) -> Self {
        Self {
            sequence: checkpoint.evidence_sequence,
            digest: checkpoint.evidence_digest,
            schema_version: checkpoint.schema_version,
        }
    }

    fn matches(self, checkpoint: Checkpoint) -> bool {
        self == Self::from_checkpoint(checkpoint)
    }
}

/// Non-mutating local-store observations required for startup reconciliation.
///
/// A pending local marker is the exact transition written in the same SQLite
/// transaction as the candidate evidence batch. The metadata checkpoint stays
/// at the previous checkpoint until anchor commit has been read back.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LocalStoreSnapshot {
    /// Last finalized local checkpoint metadata.
    pub metadata_checkpoint: Checkpoint,
    /// Actual evidence-chain head after non-mutating integrity verification.
    pub evidence_head: EvidenceHead,
    /// Exact local marker, if a candidate SQLite transaction committed.
    pub pending_marker: Option<PendingTransition>,
    /// Result of SQLite structural integrity and foreign-key checks.
    pub sqlite_integrity_ok: bool,
    /// Result of complete evidence-chain verification.
    pub evidence_chain_ok: bool,
}

/// Permitted next step after reconciling a coherent anchor and local snapshot.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RecoveryAction {
    /// Both sides exactly represent the same committed checkpoint.
    OpenNormally,
    /// Exact pending marker and candidate chain exist; commit the anchor intent.
    CommitAnchorPending {
        /// Transaction that must be committed; no new ID may be generated.
        transaction_id: TransactionId,
    },
    /// Anchor commit is proven; finalize the exact local metadata marker.
    FinalizeLocalCheckpoint {
        /// Transaction whose local metadata finalization must be completed.
        transaction_id: TransactionId,
    },
    /// Pending intent has no matching local committed candidate; require offline
    /// recovery. Automatic abort is prohibited.
    OfflineRecoveryRequired {
        /// Unresolved transaction ID.
        transaction_id: TransactionId,
    },
}

/// Fail-closed reasons from startup reconciliation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReconcileError {
    /// Backend is unavailable.
    BackendUnavailable,
    /// Backend health is explicitly untrusted.
    BackendUntrusted,
    /// The physical/logical backend identity changed.
    BackendIdentityMismatch,
    /// Anchor ID does not match the configured installation binding.
    AnchorIdentityMismatch,
    /// Local and anchor store IDs differ.
    StoreIdentityMismatch,
    /// SQLite structural integrity failed.
    LocalIntegrityFailed,
    /// The complete local evidence chain failed verification.
    LocalEvidenceChainFailed,
    /// The local schema/evidence metadata is malformed or inconsistent.
    LocalCheckpointMalformed,
    /// The anchor or local checkpoint uses an unknown protocol version.
    UnsupportedProtocolVersion,
    /// Anchor reports an internally invalid pending checkpoint.
    MalformedAnchorPendingState,
    /// Anchor pending previous checkpoint does not match local metadata.
    LocalMetadataDoesNotMatchPendingBase,
    /// Pending marker is present but not byte-for-byte equal to anchor intent.
    PendingMarkerMismatch,
    /// Exact pending marker is present, but candidate evidence head is wrong.
    PendingCandidateHeadMismatch,
    /// Anchor has pending state and local state is not the old checkpoint or
    /// the exact committed candidate.
    PendingLocalStateAmbiguous,
    /// Local metadata and evidence head do not match committed anchor state.
    CommittedCheckpointMismatch,
    /// Local state is older than the committed anchor.
    StaleLocalCheckpoint,
    /// Local state is ahead of the committed anchor.
    LocalCheckpointAhead,
    /// Local pending marker is not a valid next transition.
    MalformedLocalPendingMarker,
    /// A receipt exists, but it does not bind the exact local pending intent.
    CommittedIntentMismatch,
    /// Local pending marker has no committed-anchor receipt.
    MissingCommitReceipt,
    /// Active checkpoint generation/evidence fields do not represent a valid state.
    MalformedActiveCheckpoint,
    /// The retained committed receipt is invalid or does not end at the active checkpoint.
    MalformedCommittedReceipt,
}

/// Reconcile the full anchor and local observations without mutating either.
///
/// Only the OpenNormally action is an unlocked startup outcome. Every other
/// successful decision keeps the service locked until the returned exact
/// recovery step is completed and independently read back. Errors are fail-closed.
fn validate_observations(
    expected_backend_identity: BackendIdentity,
    expected_anchor_id: AnchorId,
    anchor: &AnchorSnapshot,
    local: &LocalStoreSnapshot,
) -> Result<(), ReconcileError> {
    match anchor.health {
        BackendHealth::Healthy => {}
        BackendHealth::Unavailable => return Err(ReconcileError::BackendUnavailable),
        BackendHealth::Untrusted => return Err(ReconcileError::BackendUntrusted),
    }

    if is_zero(&anchor.backend_identity.0) || anchor.backend_identity != expected_backend_identity {
        return Err(ReconcileError::BackendIdentityMismatch);
    }
    if is_zero(&anchor.active.anchor_id.0)
        || anchor.active.anchor_id != expected_anchor_id
        || local.metadata_checkpoint.anchor_id != expected_anchor_id
    {
        return Err(ReconcileError::AnchorIdentityMismatch);
    }
    if is_zero(&anchor.active.store_id.0)
        || local.metadata_checkpoint.store_id != anchor.active.store_id
    {
        return Err(ReconcileError::StoreIdentityMismatch);
    }
    if anchor.active.protocol_version != PROTOCOL_VERSION
        || local.metadata_checkpoint.protocol_version != PROTOCOL_VERSION
    {
        return Err(ReconcileError::UnsupportedProtocolVersion);
    }
    if !local.sqlite_integrity_ok {
        return Err(ReconcileError::LocalIntegrityFailed);
    }
    if !local.evidence_chain_ok {
        return Err(ReconcileError::LocalEvidenceChainFailed);
    }
    if anchor.active.schema_version == 0
        || local.metadata_checkpoint.schema_version == 0
        || local.evidence_head.schema_version == 0
    {
        return Err(ReconcileError::LocalCheckpointMalformed);
    }

    // Validate the active checkpoint and every previous checkpoint embedded in
    // receipts/markers through the same generation/evidence invariant.
    if !checkpoint_shape_is_valid(anchor.active) {
        return Err(ReconcileError::MalformedActiveCheckpoint);
    }

    if let Some(receipt) = anchor.last_committed {
        validate_transition(receipt.transition.previous, receipt.transition)
            .map_err(|_| ReconcileError::MalformedCommittedReceipt)?;
        if receipt.transition.candidate != anchor.active {
            return Err(ReconcileError::MalformedCommittedReceipt);
        }

        if anchor
            .pending
            .is_some_and(|pending| receipt.transition.transaction_id == pending.transaction_id)
        {
            return Err(ReconcileError::MalformedCommittedReceipt);
        }
    }

    Ok(())
}

pub fn reconcile(
    expected_backend_identity: BackendIdentity,
    expected_anchor_id: AnchorId,
    anchor: &AnchorSnapshot,
    local: &LocalStoreSnapshot,
) -> Result<RecoveryAction, ReconcileError> {
    validate_observations(expected_backend_identity, expected_anchor_id, anchor, local)?;

    if let Some(pending) = anchor.pending {
        validate_transition(anchor.active, pending)
            .map_err(|_| ReconcileError::MalformedAnchorPendingState)?;
        if local.metadata_checkpoint != pending.previous {
            return Err(ReconcileError::LocalMetadataDoesNotMatchPendingBase);
        }

        match local.pending_marker {
            Some(marker) if marker != pending => Err(ReconcileError::PendingMarkerMismatch),
            Some(_) if local.evidence_head.matches(pending.candidate) => {
                Ok(RecoveryAction::CommitAnchorPending {
                    transaction_id: pending.transaction_id,
                })
            }
            Some(_) => Err(ReconcileError::PendingCandidateHeadMismatch),
            None if local.evidence_head.matches(pending.previous) => {
                Ok(RecoveryAction::OfflineRecoveryRequired {
                    transaction_id: pending.transaction_id,
                })
            }
            None => Err(ReconcileError::PendingLocalStateAmbiguous),
        }
    } else if let Some(marker) = local.pending_marker {
        validate_transition(marker.previous, marker)
            .map_err(|_| ReconcileError::MalformedLocalPendingMarker)?;
        if marker.previous == local.metadata_checkpoint
            && marker.candidate == anchor.active
            && local.evidence_head.matches(anchor.active)
        {
            match anchor.last_committed {
                Some(receipt) if receipt.transition == marker => {
                    Ok(RecoveryAction::FinalizeLocalCheckpoint {
                        transaction_id: marker.transaction_id,
                    })
                }
                Some(_) => Err(ReconcileError::CommittedIntentMismatch),
                None => Err(ReconcileError::MissingCommitReceipt),
            }
        } else {
            Err(ReconcileError::PendingMarkerMismatch)
        }
    } else if local.metadata_checkpoint == anchor.active
        && local.evidence_head.matches(anchor.active)
    {
        Ok(RecoveryAction::OpenNormally)
    } else if local.metadata_checkpoint.generation < anchor.active.generation {
        Err(ReconcileError::StaleLocalCheckpoint)
    } else if local.metadata_checkpoint.generation > anchor.active.generation {
        Err(ReconcileError::LocalCheckpointAhead)
    } else {
        Err(ReconcileError::CommittedCheckpointMismatch)
    }
}

/// Reference coordinator gate for a new anchored mutation.
///
/// A real coordinator must perform the same non-mutating reconciliation while
/// holding its exclusive store-writer lease. A new prepare is admitted only
/// when the complete local store is already reconciled with the committed
/// anchor. Recovery actions and errors leave the service locked.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CoordinatorPrepareError {
    /// The anchor/local snapshot could not be reconciled safely.
    ReconciliationFailed(ReconcileError),
    /// Reconciliation requires a recovery action before another write.
    RecoveryRequired(RecoveryAction),
    /// The backend rejected the exact prepare request.
    BackendPrepareFailed(ModelError),
}

/// Reconcile before admitting a new pending transition.
///
/// This helper is deliberately part of the in-memory reference model. It does
/// not open SQLite or acquire a real process-wide lease; callers supply the
/// non-mutating local snapshot and serialize access to the model.
pub fn prepare_after_reconciliation(
    expected_backend_identity: BackendIdentity,
    expected_anchor_id: AnchorId,
    anchor: &mut MemoryAnchor,
    local: &LocalStoreSnapshot,
    pending: PendingTransition,
) -> Result<PrepareOutcome, CoordinatorPrepareError> {
    let snapshot = anchor.read_state();
    let action = reconcile(
        expected_backend_identity,
        expected_anchor_id,
        &snapshot,
        local,
    )
    .map_err(CoordinatorPrepareError::ReconciliationFailed)?;

    match action {
        RecoveryAction::OpenNormally => anchor
            .prepare(&local.metadata_checkpoint, pending)
            .map_err(CoordinatorPrepareError::BackendPrepareFailed),
        recovery => Err(CoordinatorPrepareError::RecoveryRequired(recovery)),
    }
}

/// Result of resolving an ambiguous prepare response while the original operation is live.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LivePrepareResolution {
    /// Readback shows prepare was not accepted; retry only the same exact intent and transaction ID.
    RetrySameIntent,
    /// Readback shows the exact intent is pending and the local store is still at its previous checkpoint.
    ContinueLocalCommit,
}

/// Fail-closed reasons when resolving an ambiguous prepare response in a live operation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LivePrepareError {
    /// Anchor/local observations failed the shared identity, health, or integrity checks.
    InvalidObservation(ReconcileError),
    /// The retained in-flight intent is not a valid next transition.
    InvalidExpectedIntent(ModelError),
    /// The anchor active checkpoint is no longer the expected previous checkpoint.
    AnchorNotAtPreviousCheckpoint,
    /// The local metadata or evidence head is no longer exactly at the previous checkpoint.
    LocalNotAtPreviousCheckpoint,
    /// A local pending marker exists; this is beyond the pre-SQLite-commit prepare phase.
    LocalPendingMarkerPresent,
    /// The anchor holds a different pending intent.
    DifferentPendingIntent,
    /// The transaction ID already appears in the committed receipt.
    TransactionAlreadyCommitted,
}

/// Resolve a lost/ambiguous prepare response using the exact intent retained by the live coordinator.
///
/// This resolver is for the same still-running operation that submitted prepare. The caller must
/// retain this exact intent in trusted in-flight operation state and hold the exclusive store-writer
/// lease. It must not be reconstructed from untrusted caller input or used after process restart.
/// Startup after restart must continue to use startup reconciliation, which keeps an unmatched
/// anchor-pending intent with old local state locked for offline recovery.
pub fn resolve_live_prepare_response(
    expected_backend_identity: BackendIdentity,
    expected_anchor_id: AnchorId,
    anchor: &AnchorSnapshot,
    local: &LocalStoreSnapshot,
    expected_intent: &PendingTransition,
) -> Result<LivePrepareResolution, LivePrepareError> {
    validate_observations(expected_backend_identity, expected_anchor_id, anchor, local)
        .map_err(LivePrepareError::InvalidObservation)?;
    validate_transition(expected_intent.previous, *expected_intent)
        .map_err(LivePrepareError::InvalidExpectedIntent)?;

    if anchor.active != expected_intent.previous {
        return Err(LivePrepareError::AnchorNotAtPreviousCheckpoint);
    }
    if local.metadata_checkpoint != expected_intent.previous
        || !local.evidence_head.matches(expected_intent.previous)
    {
        return Err(LivePrepareError::LocalNotAtPreviousCheckpoint);
    }
    if local.pending_marker.is_some() {
        return Err(LivePrepareError::LocalPendingMarkerPresent);
    }

    match anchor.pending {
        Some(actual) if actual == *expected_intent => {
            Ok(LivePrepareResolution::ContinueLocalCommit)
        }
        Some(_) => Err(LivePrepareError::DifferentPendingIntent),
        None => {
            if anchor
                .last_committed
                .map(|receipt| receipt.transition.transaction_id)
                == Some(expected_intent.transaction_id)
            {
                return Err(LivePrepareError::TransactionAlreadyCommitted);
            }
            Ok(LivePrepareResolution::RetrySameIntent)
        }
    }
}

/// Errors when proving that one exact mutation is fully committed and locally finalized.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OperationCompletionError {
    /// The expected mutation is not a valid next transition.
    InvalidExpectedIntent(ModelError),
    /// Anchor/local readback failed reconciliation.
    ReconciliationFailed(ReconcileError),
    /// Startup/recovery still requires an explicit step before completion.
    RecoveryRequired(RecoveryAction),
    /// No committed receipt exists for the expected exact intent.
    MissingCommittedReceipt,
    /// A committed receipt exists, but it is not the exact expected intent.
    CommittedIntentMismatch,
}

/// Verify the exact operation is committed, read back, and locally finalized.
///
/// `OpenNormally` alone proves that the current store matches the active anchor;
/// it does not prove that this particular request was the operation committed.
/// This gate additionally requires the complete retained receipt to equal the
/// exact expected intent. A real coordinator must call this while it still
/// holds the exclusive writer lease and before returning success. It does not
/// issue authorization or perform an external side effect.
pub fn verify_operation_complete_for_success(
    expected_backend_identity: BackendIdentity,
    expected_anchor_id: AnchorId,
    anchor: &AnchorSnapshot,
    local: &LocalStoreSnapshot,
    expected_intent: &PendingTransition,
) -> Result<(), OperationCompletionError> {
    validate_transition(expected_intent.previous, *expected_intent)
        .map_err(OperationCompletionError::InvalidExpectedIntent)?;

    match reconcile(expected_backend_identity, expected_anchor_id, anchor, local)
        .map_err(OperationCompletionError::ReconciliationFailed)?
    {
        RecoveryAction::OpenNormally => {}
        recovery => return Err(OperationCompletionError::RecoveryRequired(recovery)),
    }

    match anchor.last_committed {
        Some(receipt) if receipt.transition == *expected_intent => Ok(()),
        Some(_) => Err(OperationCompletionError::CommittedIntentMismatch),
        None => Err(OperationCompletionError::MissingCommittedReceipt),
    }
}

/// Caller-supplied identity of an exclusive store-writer lease.
///
/// This token is an assertion supplied by the coordinator's lock manager. The
/// reference model does not acquire, renew, fence, or prove an OS/process-wide
/// lease. A production coordinator must enforce those properties separately.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WriterLeaseToken {
    /// Stable identity of the lease owner/process instance.
    pub owner_id: [u8; 16],
    /// Monotonically changing lease epoch used to reject stale owners.
    pub epoch: u64,
}

/// Explicit phases of one coordinator-owned mutation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CoordinatorLifecyclePhase {
    /// No operation is in flight; a new exact intent may be admitted.
    Ready,
    /// The exact intent is retained and anchor prepare has been submitted.
    AnchorPrepared,
    /// The exact candidate evidence batch and local marker are committed.
    LocalCandidateCommitted,
    /// Anchor commit is read back with the exact committed receipt.
    AnchorCommitted,
    /// Local metadata is finalized and the exact operation passes its success gate.
    LocalFinalized,
    /// A lease, backend, phase, or readback failure permanently locks this instance.
    Locked,
}

/// Fail-closed coordinator lifecycle errors.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CoordinatorLifecycleError {
    /// The configured lease token has an empty owner or zero epoch.
    InvalidLeaseToken,
    /// The lease is no longer held by this coordinator.
    WriterLeaseUnavailable,
    /// A different owner or lease epoch was observed.
    WriterLeaseOwnershipMismatch,
    /// This coordinator was already locked by an earlier failure.
    AlreadyLocked,
    /// A mutation is already in flight; another transition cannot begin.
    TransitionAlreadyInFlight,
    /// A lifecycle operation was called without the required in-flight operation.
    NoInFlightOperation,
    /// The operation was invoked in a phase that does not permit it.
    UnexpectedPhase,
    /// The current anchor/local observations failed reconciliation.
    ReconciliationFailed(ReconcileError),
    /// Startup reconciliation requires an explicit recovery action first.
    RecoveryRequired(RecoveryAction),
    /// The retained exact intent is malformed.
    InvalidExpectedIntent(ModelError),
    /// Anchor prepare failed.
    BackendPrepareFailed(ModelError),
    /// Live prepare-response resolution failed.
    LivePrepareResolutionFailed(LivePrepareError),
    /// Anchor commit failed.
    BackendCommitFailed(ModelError),
    /// The exact operation failed its completion/success gate.
    OperationCompletionFailed(OperationCompletionError),
    /// An anchor readback did not represent the exact retained intent.
    AnchorReadbackMismatch,
}

/// In-memory coordinator lifecycle reference model.
///
/// The coordinator retains one complete PendingTransition from prepare until
/// the exact-operation success gate passes. It requires the caller to present
/// the same writer-lease token at every step. This models ownership assertions
/// and lifecycle ordering only; it does not implement a real lock, SQLite
/// transaction, durable journal, process fence, or external authorization.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CoordinatorLifecycleModel {
    expected_backend_identity: BackendIdentity,
    expected_anchor_id: AnchorId,
    writer_lease: WriterLeaseToken,
    phase: CoordinatorLifecyclePhase,
    in_flight: Option<PendingTransition>,
}

impl CoordinatorLifecycleModel {
    /// Construct a coordinator bound to one expected backend, anchor, and lease.
    pub fn new(
        expected_backend_identity: BackendIdentity,
        expected_anchor_id: AnchorId,
        writer_lease: WriterLeaseToken,
    ) -> Result<Self, CoordinatorLifecycleError> {
        if is_zero(&writer_lease.owner_id) || writer_lease.epoch == 0 {
            return Err(CoordinatorLifecycleError::InvalidLeaseToken);
        }

        Ok(Self {
            expected_backend_identity,
            expected_anchor_id,
            writer_lease,
            phase: CoordinatorLifecyclePhase::Ready,
            in_flight: None,
        })
    }

    /// Return the current modeled lifecycle phase.
    pub fn phase(&self) -> CoordinatorLifecyclePhase {
        self.phase
    }

    /// Return the exact retained intent, if any.
    pub fn in_flight_intent(&self) -> Option<PendingTransition> {
        self.in_flight
    }

    fn lock_error(&mut self, error: CoordinatorLifecycleError) -> CoordinatorLifecycleError {
        self.phase = CoordinatorLifecyclePhase::Locked;
        error
    }

    fn fail<T>(
        &mut self,
        error: CoordinatorLifecycleError,
    ) -> Result<T, CoordinatorLifecycleError> {
        Err(self.lock_error(error))
    }

    fn assert_writer_lease(
        &mut self,
        observed: Option<WriterLeaseToken>,
    ) -> Result<(), CoordinatorLifecycleError> {
        if self.phase == CoordinatorLifecyclePhase::Locked {
            return Err(CoordinatorLifecycleError::AlreadyLocked);
        }

        match observed {
            None => self.fail(CoordinatorLifecycleError::WriterLeaseUnavailable),
            Some(token) if token == self.writer_lease => Ok(()),
            Some(_) => self.fail(CoordinatorLifecycleError::WriterLeaseOwnershipMismatch),
        }
    }

    fn intent_in_phase(
        &mut self,
        required: CoordinatorLifecyclePhase,
    ) -> Result<PendingTransition, CoordinatorLifecycleError> {
        if self.phase == CoordinatorLifecyclePhase::Locked {
            return Err(CoordinatorLifecycleError::AlreadyLocked);
        }
        if self.phase != required {
            return self.fail(CoordinatorLifecycleError::UnexpectedPhase);
        }
        match self.in_flight {
            Some(intent) => Ok(intent),
            None => self.fail(CoordinatorLifecycleError::NoInFlightOperation),
        }
    }

    /// Admit one new mutation only from a fully reconciled, idle state.
    ///
    /// The complete intent is retained before submitting anchor prepare. Even
    /// if the caller loses the prepare response, the still-live coordinator
    /// can resolve it without rebuilding the intent from caller data.
    pub fn begin(
        &mut self,
        anchor: &mut MemoryAnchor,
        local: &LocalStoreSnapshot,
        intent: PendingTransition,
        observed_lease: Option<WriterLeaseToken>,
    ) -> Result<PrepareOutcome, CoordinatorLifecycleError> {
        self.assert_writer_lease(observed_lease)?;
        if self.phase != CoordinatorLifecyclePhase::Ready || self.in_flight.is_some() {
            return Err(CoordinatorLifecycleError::TransitionAlreadyInFlight);
        }

        let snapshot = anchor.read_state();
        match reconcile(
            self.expected_backend_identity,
            self.expected_anchor_id,
            &snapshot,
            local,
        ) {
            Ok(RecoveryAction::OpenNormally) => {}
            Ok(action) => return self.fail(CoordinatorLifecycleError::RecoveryRequired(action)),
            Err(error) => return self.fail(CoordinatorLifecycleError::ReconciliationFailed(error)),
        }

        validate_transition(intent.previous, intent).map_err(|error| {
            self.lock_error(CoordinatorLifecycleError::InvalidExpectedIntent(error))
        })?;

        // Retain the exact intent before the external anchor operation. A real
        // implementation must keep this state protected by its actual lease.
        self.in_flight = Some(intent);
        self.phase = CoordinatorLifecyclePhase::AnchorPrepared;

        anchor.prepare(&intent.previous, intent).map_err(|error| {
            self.lock_error(CoordinatorLifecycleError::BackendPrepareFailed(error))
        })
    }

    /// Resolve a possibly lost prepare response while the same live operation
    /// still owns the exact intent and writer lease.
    pub fn resolve_prepare_response(
        &mut self,
        anchor: &mut MemoryAnchor,
        local: &LocalStoreSnapshot,
        observed_lease: Option<WriterLeaseToken>,
    ) -> Result<LivePrepareResolution, CoordinatorLifecycleError> {
        self.assert_writer_lease(observed_lease)?;
        let intent = self.intent_in_phase(CoordinatorLifecyclePhase::AnchorPrepared)?;

        let resolution = resolve_live_prepare_response(
            self.expected_backend_identity,
            self.expected_anchor_id,
            &anchor.read_state(),
            local,
            &intent,
        )
        .map_err(|error| {
            self.lock_error(CoordinatorLifecycleError::LivePrepareResolutionFailed(
                error,
            ))
        })?;

        if resolution == LivePrepareResolution::RetrySameIntent {
            anchor.prepare(&intent.previous, intent).map_err(|error| {
                self.lock_error(CoordinatorLifecycleError::BackendPrepareFailed(error))
            })?;
        }

        Ok(resolution)
    }

    /// Record the durable local candidate commit only after exact readback.
    pub fn record_local_candidate_commit(
        &mut self,
        anchor: &MemoryAnchor,
        local: &LocalStoreSnapshot,
        observed_lease: Option<WriterLeaseToken>,
    ) -> Result<(), CoordinatorLifecycleError> {
        self.assert_writer_lease(observed_lease)?;
        let intent = self.intent_in_phase(CoordinatorLifecyclePhase::AnchorPrepared)?;

        let action = reconcile(
            self.expected_backend_identity,
            self.expected_anchor_id,
            &anchor.read_state(),
            local,
        )
        .map_err(|error| self.lock_error(CoordinatorLifecycleError::ReconciliationFailed(error)))?;

        match action {
            RecoveryAction::CommitAnchorPending { transaction_id }
                if transaction_id == intent.transaction_id =>
            {
                self.phase = CoordinatorLifecyclePhase::LocalCandidateCommitted;
                Ok(())
            }
            _ => self.fail(CoordinatorLifecycleError::AnchorReadbackMismatch),
        }
    }

    /// Commit or resolve the exact anchor transition, then verify its readback.
    ///
    /// If a previous commit response was lost, the exact committed receipt and
    /// local marker allow this live coordinator to recognize the completed
    /// commit without issuing a second or replacement transition.
    pub fn commit_anchor(
        &mut self,
        anchor: &mut MemoryAnchor,
        local_candidate: &LocalStoreSnapshot,
        observed_lease: Option<WriterLeaseToken>,
    ) -> Result<(), CoordinatorLifecycleError> {
        self.assert_writer_lease(observed_lease)?;
        let intent = self.intent_in_phase(CoordinatorLifecyclePhase::LocalCandidateCommitted)?;

        let before = reconcile(
            self.expected_backend_identity,
            self.expected_anchor_id,
            &anchor.read_state(),
            local_candidate,
        )
        .map_err(|error| self.lock_error(CoordinatorLifecycleError::ReconciliationFailed(error)))?;

        match before {
            RecoveryAction::CommitAnchorPending { transaction_id }
                if transaction_id == intent.transaction_id =>
            {
                anchor
                    .commit_pending(intent.transaction_id)
                    .map_err(|error| {
                        self.lock_error(CoordinatorLifecycleError::BackendCommitFailed(error))
                    })?;
            }
            RecoveryAction::FinalizeLocalCheckpoint { transaction_id }
                if transaction_id == intent.transaction_id =>
            {
                // Exact readback proves an earlier commit succeeded despite a
                // lost response; do not issue a different transition.
            }
            _ => return self.fail(CoordinatorLifecycleError::AnchorReadbackMismatch),
        }

        match reconcile(
            self.expected_backend_identity,
            self.expected_anchor_id,
            &anchor.read_state(),
            local_candidate,
        ) {
            Ok(RecoveryAction::FinalizeLocalCheckpoint { transaction_id })
                if transaction_id == intent.transaction_id
                    && anchor.read_state().last_committed
                        == Some(CommitReceipt { transition: intent }) =>
            {
                self.phase = CoordinatorLifecyclePhase::AnchorCommitted;
                Ok(())
            }
            Ok(_) => self.fail(CoordinatorLifecycleError::AnchorReadbackMismatch),
            Err(error) => self.fail(CoordinatorLifecycleError::ReconciliationFailed(error)),
        }
    }

    /// Accept local metadata finalization only after the exact-operation gate passes.
    pub fn record_local_finalized(
        &mut self,
        anchor: &MemoryAnchor,
        local_finalized: &LocalStoreSnapshot,
        observed_lease: Option<WriterLeaseToken>,
    ) -> Result<(), CoordinatorLifecycleError> {
        self.assert_writer_lease(observed_lease)?;
        let intent = self.intent_in_phase(CoordinatorLifecyclePhase::AnchorCommitted)?;

        verify_operation_complete_for_success(
            self.expected_backend_identity,
            self.expected_anchor_id,
            &anchor.read_state(),
            local_finalized,
            &intent,
        )
        .map_err(|error| {
            self.lock_error(CoordinatorLifecycleError::OperationCompletionFailed(error))
        })?;

        self.phase = CoordinatorLifecyclePhase::LocalFinalized;
        Ok(())
    }

    /// Re-check all final readbacks immediately before allowing operation success.
    ///
    /// Completing the gate clears only this coordinator's in-flight state. It
    /// does not create a durable historical request-result ledger; the anchor
    /// still retains only its documented one-slot committed receipt.
    pub fn complete_success(
        &mut self,
        anchor: &MemoryAnchor,
        local_finalized: &LocalStoreSnapshot,
        observed_lease: Option<WriterLeaseToken>,
    ) -> Result<(), CoordinatorLifecycleError> {
        self.assert_writer_lease(observed_lease)?;
        let intent = self.intent_in_phase(CoordinatorLifecyclePhase::LocalFinalized)?;

        verify_operation_complete_for_success(
            self.expected_backend_identity,
            self.expected_anchor_id,
            &anchor.read_state(),
            local_finalized,
            &intent,
        )
        .map_err(|error| {
            self.lock_error(CoordinatorLifecycleError::OperationCompletionFailed(error))
        })?;

        self.in_flight = None;
        self.phase = CoordinatorLifecyclePhase::Ready;
        Ok(())
    }
}

fn is_zero(bytes: &[u8]) -> bool {
    bytes.iter().all(|byte| *byte == 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};
    use std::thread;

    const ANCHOR_ID: AnchorId = AnchorId([1; 16]);
    const STORE_ID: StoreId = StoreId([2; 16]);
    const BACKEND_ID: BackendIdentity = BackendIdentity([3; 16]);

    fn provisioned() -> MemoryAnchor {
        MemoryAnchor::provision(ANCHOR_ID, STORE_ID, BACKEND_ID, 1).expect("valid genesis")
    }

    fn genesis(anchor: &MemoryAnchor) -> Checkpoint {
        anchor.read_state().active
    }

    fn transaction(value: u8) -> TransactionId {
        TransactionId([value; 16])
    }

    fn transition(previous: Checkpoint, value: u8) -> PendingTransition {
        let candidate = Checkpoint {
            generation: previous.generation + 1,
            evidence_sequence: previous.evidence_sequence + 1,
            evidence_digest: [value; 32],
            ..previous
        };
        PendingTransition {
            transaction_id: transaction(value),
            previous,
            candidate,
            batch_digest: [value.wrapping_add(1); 32],
        }
    }

    fn local_at(checkpoint: Checkpoint) -> LocalStoreSnapshot {
        LocalStoreSnapshot {
            metadata_checkpoint: checkpoint,
            evidence_head: EvidenceHead::from_checkpoint(checkpoint),
            pending_marker: None,
            sqlite_integrity_ok: true,
            evidence_chain_ok: true,
        }
    }

    fn reconcile_model(
        anchor: &MemoryAnchor,
        local: &LocalStoreSnapshot,
    ) -> Result<RecoveryAction, ReconcileError> {
        reconcile(BACKEND_ID, ANCHOR_ID, &anchor.read_state(), local)
    }

    #[test]
    fn provisioning_creates_only_empty_genesis() {
        let anchor = provisioned();
        let snapshot = anchor.read_state();
        assert_eq!(snapshot.active.generation, 0);
        assert_eq!(snapshot.active.evidence_sequence, 0);
        assert_eq!(snapshot.active.evidence_digest, [0; 32]);
        assert_eq!(snapshot.pending, None);
        assert_eq!(snapshot.last_committed, None);
    }

    #[test]
    fn provisioning_rejects_zero_identity_and_schema() {
        assert_eq!(
            MemoryAnchor::provision(AnchorId([0; 16]), STORE_ID, BACKEND_ID, 1).err(),
            Some(ModelError::InvalidProvisioningIdentity)
        );
        assert_eq!(
            MemoryAnchor::provision(ANCHOR_ID, STORE_ID, BACKEND_ID, 0).err(),
            Some(ModelError::InvalidProvisioningSchema)
        );
    }

    #[test]
    fn prepare_compares_the_full_active_checkpoint() {
        let mut anchor = provisioned();
        let active = genesis(&anchor);
        let mut wrong_expected = active;
        wrong_expected.evidence_digest[0] = 9;
        assert_eq!(
            anchor.prepare(&wrong_expected, transition(active, 4)),
            Err(ModelError::ActiveCheckpointMismatch)
        );
        assert_eq!(anchor.read_state().pending, None);
    }

    #[test]
    fn prepare_is_idempotent_only_for_the_exact_intent() {
        let mut anchor = provisioned();
        let active = genesis(&anchor);
        let pending = transition(active, 4);
        assert_eq!(
            anchor.prepare(&active, pending),
            Ok(PrepareOutcome::Prepared)
        );
        assert_eq!(
            anchor.prepare(&active, pending),
            Ok(PrepareOutcome::AlreadyPrepared)
        );
        assert_eq!(
            anchor.prepare(&active, transition(active, 5)),
            Err(ModelError::PendingTransitionExists)
        );
    }

    #[test]
    fn prepare_rejects_zero_transaction_id_and_reused_id() {
        let mut anchor = provisioned();
        let active = genesis(&anchor);
        let mut pending = transition(active, 4);
        pending.transaction_id = TransactionId([0; 16]);
        assert_eq!(
            anchor.prepare(&active, pending),
            Err(ModelError::ZeroTransactionId)
        );

        let first = transition(active, 4);
        anchor.prepare(&active, first).expect("first prepare");
        anchor
            .commit_pending(first.transaction_id)
            .expect("first commit");

        let active = anchor.read_state().active;
        let mut second = transition(active, 5);
        second.transaction_id = first.transaction_id;
        assert_eq!(
            anchor.prepare(&active, second),
            Err(ModelError::TransactionIdReused)
        );
    }

    #[test]
    fn prepare_requires_exactly_one_generation_advance() {
        let mut anchor = provisioned();
        let active = genesis(&anchor);
        let mut pending = transition(active, 4);
        pending.candidate.generation = 2;
        assert_eq!(
            anchor.prepare(&active, pending),
            Err(ModelError::GenerationNotNext)
        );
    }

    #[test]
    fn prepare_rejects_generation_overflow() {
        let mut anchor = provisioned();
        let active = genesis(&anchor);
        let mut pending = transition(active, 4);
        pending.previous.generation = u64::MAX;
        pending.previous.evidence_sequence = u64::MAX;
        pending.previous.evidence_digest = [8; 32];
        pending.candidate.generation = 0;
        let expected_active = pending.previous;
        anchor.snapshot.active = expected_active;
        assert_eq!(
            anchor.prepare(&expected_active, pending),
            Err(ModelError::GenerationOverflow)
        );
    }

    #[test]
    fn prepare_rejects_nonadvancing_evidence_and_schema_downgrade() {
        let mut anchor = provisioned();
        let active = genesis(&anchor);
        let mut pending = transition(active, 4);
        pending.candidate.evidence_sequence = active.evidence_sequence;
        assert_eq!(
            anchor.prepare(&active, pending),
            Err(ModelError::EvidenceSequenceNotAdvanced)
        );

        let mut anchor = provisioned();
        let active = genesis(&anchor);
        let mut pending = transition(active, 4);
        pending.candidate.schema_version = 0;
        assert_eq!(
            anchor.prepare(&active, pending),
            Err(ModelError::SchemaVersionDowngrade)
        );
    }

    #[test]
    fn prepare_rejects_identity_or_digest_reuse() {
        let mut anchor = provisioned();
        let active = genesis(&anchor);
        let mut pending = transition(active, 4);
        pending.candidate.store_id = StoreId([8; 16]);
        assert_eq!(
            anchor.prepare(&active, pending),
            Err(ModelError::IdentityChanged)
        );

        let mut anchor = provisioned();
        let active = genesis(&anchor);
        let mut pending = transition(active, 4);
        pending.candidate.evidence_digest = active.evidence_digest;
        assert_eq!(
            anchor.prepare(&active, pending),
            Err(ModelError::EvidenceDigestUnchanged)
        );
    }

    #[test]
    fn commit_is_idempotent_after_a_lost_response() {
        let mut anchor = provisioned();
        let active = genesis(&anchor);
        let pending = transition(active, 4);
        anchor.prepare(&active, pending).expect("prepare");

        assert_eq!(
            anchor.commit_pending(pending.transaction_id),
            Ok(CommitOutcome::Committed)
        );
        assert_eq!(
            anchor.commit_pending(pending.transaction_id),
            Ok(CommitOutcome::AlreadyCommitted)
        );
        let snapshot = anchor.read_state();
        assert_eq!(snapshot.active, pending.candidate);
        assert_eq!(snapshot.pending, None);
        assert_eq!(
            snapshot.last_committed,
            Some(CommitReceipt {
                transition: pending
            })
        );
    }

    #[test]
    fn commit_rejects_a_different_transaction_without_changing_state() {
        let mut anchor = provisioned();
        let active = genesis(&anchor);
        let pending = transition(active, 4);
        anchor.prepare(&active, pending).expect("prepare");
        let before = anchor.read_state();

        assert_eq!(
            anchor.commit_pending(transaction(5)),
            Err(ModelError::PendingTransactionMismatch)
        );
        assert_eq!(anchor.read_state(), before);
    }

    #[test]
    fn concurrent_prepare_has_exactly_one_winner() {
        let anchor = Arc::new(Mutex::new(provisioned()));
        let active = genesis(&anchor.lock().expect("lock"));
        let mut handles = Vec::new();

        for value in 1_u8..=32 {
            let shared = Arc::clone(&anchor);
            handles.push(thread::spawn(move || {
                let pending = transition(active, value);
                shared.lock().expect("lock").prepare(&active, pending)
            }));
        }

        let mut winners = 0;
        for handle in handles {
            if handle.join().expect("thread") == Ok(PrepareOutcome::Prepared) {
                winners += 1;
            }
        }
        assert_eq!(winners, 1);
        assert!(anchor.lock().expect("lock").read_state().pending.is_some());
    }

    #[test]
    fn exact_pending_candidate_recovers_by_committing_anchor() {
        let mut anchor = provisioned();
        let previous = genesis(&anchor);
        let pending = transition(previous, 4);
        anchor.prepare(&previous, pending).expect("prepare");

        let mut local = local_at(previous);
        local.evidence_head = EvidenceHead::from_checkpoint(pending.candidate);
        local.pending_marker = Some(pending);

        assert_eq!(
            reconcile_model(&anchor, &local),
            Ok(RecoveryAction::CommitAnchorPending {
                transaction_id: pending.transaction_id
            })
        );
    }

    #[test]
    fn unmatched_pending_and_old_local_state_require_offline_recovery() {
        let mut anchor = provisioned();
        let previous = genesis(&anchor);
        let pending = transition(previous, 4);
        anchor.prepare(&previous, pending).expect("prepare");

        assert_eq!(
            reconcile_model(&anchor, &local_at(previous)),
            Ok(RecoveryAction::OfflineRecoveryRequired {
                transaction_id: pending.transaction_id
            })
        );
    }

    #[test]
    fn pending_recovery_rejects_a_different_local_marker() {
        let mut anchor = provisioned();
        let previous = genesis(&anchor);
        let pending = transition(previous, 4);
        anchor.prepare(&previous, pending).expect("prepare");

        let mut local = local_at(previous);
        local.evidence_head = EvidenceHead::from_checkpoint(pending.candidate);
        local.pending_marker = Some(transition(previous, 5));
        assert_eq!(
            reconcile_model(&anchor, &local),
            Err(ReconcileError::PendingMarkerMismatch)
        );
    }

    #[test]
    fn pending_recovery_rejects_candidate_chain_without_marker() {
        let mut anchor = provisioned();
        let previous = genesis(&anchor);
        let pending = transition(previous, 4);
        anchor.prepare(&previous, pending).expect("prepare");

        let mut local = local_at(previous);
        local.evidence_head = EvidenceHead::from_checkpoint(pending.candidate);
        assert_eq!(
            reconcile_model(&anchor, &local),
            Err(ReconcileError::PendingLocalStateAmbiguous)
        );
    }

    #[test]
    fn committed_anchor_with_exact_local_marker_recovers_finalization() {
        let mut anchor = provisioned();
        let previous = genesis(&anchor);
        let pending = transition(previous, 4);
        anchor.prepare(&previous, pending).expect("prepare");
        anchor
            .commit_pending(pending.transaction_id)
            .expect("commit");

        let mut local = local_at(previous);
        local.evidence_head = EvidenceHead::from_checkpoint(pending.candidate);
        local.pending_marker = Some(pending);

        assert_eq!(
            reconcile_model(&anchor, &local),
            Ok(RecoveryAction::FinalizeLocalCheckpoint {
                transaction_id: pending.transaction_id
            })
        );
    }

    #[test]
    fn committed_anchor_without_matching_receipt_fails_closed() {
        let mut anchor = provisioned();
        let previous = genesis(&anchor);
        let pending = transition(previous, 4);
        anchor.prepare(&previous, pending).expect("prepare");
        anchor
            .commit_pending(pending.transaction_id)
            .expect("commit");
        anchor.snapshot.last_committed = None;

        let mut local = local_at(previous);
        local.evidence_head = EvidenceHead::from_checkpoint(pending.candidate);
        local.pending_marker = Some(pending);

        assert_eq!(
            reconcile_model(&anchor, &local),
            Err(ReconcileError::MissingCommitReceipt)
        );
    }

    #[test]
    fn committed_marker_with_modified_batch_digest_fails_closed() {
        let mut anchor = provisioned();
        let previous = genesis(&anchor);
        let pending = transition(previous, 4);
        anchor.prepare(&previous, pending).expect("prepare");
        anchor
            .commit_pending(pending.transaction_id)
            .expect("commit");

        let mut local = local_at(previous);
        local.evidence_head = EvidenceHead::from_checkpoint(pending.candidate);
        let mut altered_marker = pending;
        altered_marker.batch_digest[0] ^= 1;
        local.pending_marker = Some(altered_marker);

        assert_eq!(
            reconcile_model(&anchor, &local),
            Err(ReconcileError::CommittedIntentMismatch)
        );
    }

    #[test]
    fn committed_marker_validation_rejects_malformed_transitions() {
        for case in 0..7 {
            let mut anchor = provisioned();
            let previous = genesis(&anchor);
            let pending = transition(previous, 4);
            anchor.prepare(&previous, pending).expect("prepare");
            anchor
                .commit_pending(pending.transaction_id)
                .expect("commit");

            let mut malformed = pending;
            match case {
                0 => malformed.transaction_id = TransactionId([0; 16]),
                1 => malformed.candidate.protocol_version += 1,
                2 => malformed.candidate.store_id = StoreId([8; 16]),
                3 => malformed.candidate.generation += 1,
                4 => malformed.candidate.evidence_sequence = previous.evidence_sequence,
                5 => malformed.candidate.evidence_digest = previous.evidence_digest,
                6 => malformed.candidate.schema_version = 0,
                _ => unreachable!(),
            }

            let mut local = local_at(previous);
            local.evidence_head = EvidenceHead::from_checkpoint(pending.candidate);
            local.pending_marker = Some(malformed);

            assert_eq!(
                reconcile_model(&anchor, &local),
                Err(ReconcileError::MalformedLocalPendingMarker),
                "malformed marker case {case}"
            );
        }
    }

    #[test]
    fn coordinator_blocks_next_transition_until_local_finalization() {
        let mut anchor = provisioned();
        let previous = genesis(&anchor);
        let local_initial = local_at(previous);
        let first = transition(previous, 4);

        assert_eq!(
            prepare_after_reconciliation(BACKEND_ID, ANCHOR_ID, &mut anchor, &local_initial, first),
            Ok(PrepareOutcome::Prepared)
        );

        let second = transition(first.candidate, 5);

        // Before the local SQLite candidate transaction is committed, the
        // unresolved anchor intent requires offline recovery; no next prepare.
        assert_eq!(
            prepare_after_reconciliation(
                BACKEND_ID,
                ANCHOR_ID,
                &mut anchor,
                &local_initial,
                second
            ),
            Err(CoordinatorPrepareError::RecoveryRequired(
                RecoveryAction::OfflineRecoveryRequired {
                    transaction_id: first.transaction_id
                }
            ))
        );
        assert_eq!(anchor.read_state().pending, Some(first));

        // Simulate the local candidate transaction committing with its exact
        // marker, followed by a successful anchor commit response/readback.
        let mut local_candidate = local_at(previous);
        local_candidate.evidence_head = EvidenceHead::from_checkpoint(first.candidate);
        local_candidate.pending_marker = Some(first);
        anchor
            .commit_pending(first.transaction_id)
            .expect("commit first transition");

        // The local checkpoint metadata is still old, so the coordinator must
        // finish finalization before admitting transition two.
        assert_eq!(
            prepare_after_reconciliation(
                BACKEND_ID,
                ANCHOR_ID,
                &mut anchor,
                &local_candidate,
                second
            ),
            Err(CoordinatorPrepareError::RecoveryRequired(
                RecoveryAction::FinalizeLocalCheckpoint {
                    transaction_id: first.transaction_id
                }
            ))
        );
        assert_eq!(anchor.read_state().pending, None);

        // Only the exact finalized local checkpoint unlocks the next prepare.
        let local_finalized = local_at(first.candidate);
        assert_eq!(
            prepare_after_reconciliation(
                BACKEND_ID,
                ANCHOR_ID,
                &mut anchor,
                &local_finalized,
                second
            ),
            Ok(PrepareOutcome::Prepared)
        );
        assert_eq!(anchor.read_state().pending, Some(second));
    }

    #[test]
    fn live_prepare_response_continues_only_for_the_exact_pending_intent() {
        let mut anchor = provisioned();
        let previous = genesis(&anchor);
        let pending = transition(previous, 4);
        anchor
            .prepare(&previous, pending)
            .expect("prepare accepted");
        let anchor_snapshot = anchor.read_state();
        let local = local_at(previous);

        assert_eq!(
            resolve_live_prepare_response(
                BACKEND_ID,
                ANCHOR_ID,
                &anchor_snapshot,
                &local,
                &pending
            ),
            Ok(LivePrepareResolution::ContinueLocalCommit)
        );

        // A process restart has no trusted live intent; startup stays locked.
        assert_eq!(
            reconcile(BACKEND_ID, ANCHOR_ID, &anchor_snapshot, &local),
            Ok(RecoveryAction::OfflineRecoveryRequired {
                transaction_id: pending.transaction_id
            })
        );
    }

    #[test]
    fn live_prepare_response_retries_only_the_same_intent_when_not_accepted() {
        let mut anchor = provisioned();
        let previous = genesis(&anchor);
        let pending = transition(previous, 4);
        let anchor_snapshot = anchor.read_state();
        let local = local_at(previous);

        assert_eq!(
            resolve_live_prepare_response(
                BACKEND_ID,
                ANCHOR_ID,
                &anchor_snapshot,
                &local,
                &pending
            ),
            Ok(LivePrepareResolution::RetrySameIntent)
        );

        assert_eq!(
            anchor.prepare(&previous, pending),
            Ok(PrepareOutcome::Prepared)
        );
        assert_eq!(anchor.read_state().pending, Some(pending));
    }

    #[test]
    fn live_prepare_response_rejects_a_different_pending_intent() {
        let mut anchor = provisioned();
        let previous = genesis(&anchor);
        let actual = transition(previous, 4);
        let expected = transition(previous, 5);
        anchor
            .prepare(&previous, actual)
            .expect("prepare actual intent");

        assert_eq!(
            resolve_live_prepare_response(
                BACKEND_ID,
                ANCHOR_ID,
                &anchor.read_state(),
                &local_at(previous),
                &expected
            ),
            Err(LivePrepareError::DifferentPendingIntent)
        );
    }

    #[test]
    fn live_prepare_response_rejects_an_altered_batch_digest() {
        let mut anchor = provisioned();
        let previous = genesis(&anchor);
        let pending = transition(previous, 4);
        anchor.prepare(&previous, pending).expect("prepare");
        let mut altered = pending;
        altered.batch_digest[0] ^= 1;

        assert_eq!(
            resolve_live_prepare_response(
                BACKEND_ID,
                ANCHOR_ID,
                &anchor.read_state(),
                &local_at(previous),
                &altered
            ),
            Err(LivePrepareError::DifferentPendingIntent)
        );
    }

    #[test]
    fn live_prepare_response_rejects_local_progress_or_marker() {
        let mut anchor = provisioned();
        let previous = genesis(&anchor);
        let pending = transition(previous, 4);
        anchor.prepare(&previous, pending).expect("prepare");

        let mut advanced = local_at(previous);
        advanced.evidence_head = EvidenceHead::from_checkpoint(pending.candidate);
        assert_eq!(
            resolve_live_prepare_response(
                BACKEND_ID,
                ANCHOR_ID,
                &anchor.read_state(),
                &advanced,
                &pending
            ),
            Err(LivePrepareError::LocalNotAtPreviousCheckpoint)
        );

        let mut marked = local_at(previous);
        marked.pending_marker = Some(pending);
        assert_eq!(
            resolve_live_prepare_response(
                BACKEND_ID,
                ANCHOR_ID,
                &anchor.read_state(),
                &marked,
                &pending
            ),
            Err(LivePrepareError::LocalPendingMarkerPresent)
        );
    }

    #[test]
    fn live_prepare_response_rejects_untrusted_observations_and_invalid_intent() {
        let anchor = provisioned();
        let previous = genesis(&anchor);
        let pending = transition(previous, 4);
        let mut unhealthy = anchor.read_state();
        unhealthy.health = BackendHealth::Untrusted;
        assert_eq!(
            resolve_live_prepare_response(
                BACKEND_ID,
                ANCHOR_ID,
                &unhealthy,
                &local_at(previous),
                &pending
            ),
            Err(LivePrepareError::InvalidObservation(
                ReconcileError::BackendUntrusted
            ))
        );

        let mut invalid = pending;
        invalid.transaction_id = TransactionId([0; 16]);
        assert_eq!(
            resolve_live_prepare_response(
                BACKEND_ID,
                ANCHOR_ID,
                &anchor.read_state(),
                &local_at(previous),
                &invalid
            ),
            Err(LivePrepareError::InvalidExpectedIntent(
                ModelError::ZeroTransactionId
            ))
        );
    }

    #[test]
    fn live_prepare_response_rejects_a_previously_committed_transaction_id() {
        let mut anchor = provisioned();
        let previous = genesis(&anchor);
        let first = transition(previous, 4);
        anchor.prepare(&previous, first).expect("prepare first");
        anchor
            .commit_pending(first.transaction_id)
            .expect("commit first");

        let active = anchor.read_state().active;
        let mut replay = transition(active, 5);
        replay.transaction_id = first.transaction_id;
        assert_eq!(
            resolve_live_prepare_response(
                BACKEND_ID,
                ANCHOR_ID,
                &anchor.read_state(),
                &local_at(active),
                &replay
            ),
            Err(LivePrepareError::TransactionAlreadyCommitted)
        );
    }

    #[test]
    fn exact_finalized_local_and_anchor_state_opens_normally() {
        let mut anchor = provisioned();
        let previous = genesis(&anchor);
        let pending = transition(previous, 4);
        anchor.prepare(&previous, pending).expect("prepare");
        anchor
            .commit_pending(pending.transaction_id)
            .expect("commit");

        assert_eq!(
            reconcile_model(&anchor, &local_at(pending.candidate)),
            Ok(RecoveryAction::OpenNormally)
        );
    }

    #[test]
    fn stale_backup_and_local_ahead_states_fail_closed() {
        let mut anchor = provisioned();
        let previous = genesis(&anchor);
        let pending = transition(previous, 4);
        anchor.prepare(&previous, pending).expect("prepare");
        anchor
            .commit_pending(pending.transaction_id)
            .expect("commit");

        assert_eq!(
            reconcile_model(&anchor, &local_at(previous)),
            Err(ReconcileError::StaleLocalCheckpoint)
        );

        let mut ahead = pending.candidate;
        ahead.generation += 1;
        ahead.evidence_sequence += 1;
        ahead.evidence_digest = [9; 32];
        assert_eq!(
            reconcile_model(&anchor, &local_at(ahead)),
            Err(ReconcileError::LocalCheckpointAhead)
        );
    }

    #[test]
    fn invalid_integrity_chain_and_identity_fail_closed() {
        let anchor = provisioned();
        let active = genesis(&anchor);
        let mut local = local_at(active);
        local.sqlite_integrity_ok = false;
        assert_eq!(
            reconcile_model(&anchor, &local),
            Err(ReconcileError::LocalIntegrityFailed)
        );

        let mut local = local_at(active);
        local.evidence_chain_ok = false;
        assert_eq!(
            reconcile_model(&anchor, &local),
            Err(ReconcileError::LocalEvidenceChainFailed)
        );

        let mut local = local_at(active);
        local.metadata_checkpoint.store_id = StoreId([8; 16]);
        assert_eq!(
            reconcile_model(&anchor, &local),
            Err(ReconcileError::StoreIdentityMismatch)
        );
    }

    #[test]
    fn unsupported_protocol_versions_fail_closed() {
        let anchor = provisioned();
        let mut snapshot = anchor.read_state();
        snapshot.active.protocol_version = PROTOCOL_VERSION + 1;
        let mut local = local_at(snapshot.active);
        local.metadata_checkpoint.protocol_version = PROTOCOL_VERSION + 1;

        assert_eq!(
            reconcile(BACKEND_ID, ANCHOR_ID, &snapshot, &local),
            Err(ReconcileError::UnsupportedProtocolVersion)
        );
    }

    #[test]
    fn malformed_genesis_sequence_or_digest_fails_closed() {
        let anchor = provisioned();

        for malformed_case in 0..2 {
            let mut snapshot = anchor.read_state();
            match malformed_case {
                0 => snapshot.active.evidence_sequence = 1,
                1 => snapshot.active.evidence_digest = [9; 32],
                _ => unreachable!(),
            }
            let local = local_at(snapshot.active);

            assert_eq!(
                reconcile(BACKEND_ID, ANCHOR_ID, &snapshot, &local),
                Err(ReconcileError::MalformedActiveCheckpoint),
                "malformed genesis case {malformed_case}"
            );

            assert_eq!(
                resolve_live_prepare_response(
                    BACKEND_ID,
                    ANCHOR_ID,
                    &snapshot,
                    &local,
                    &transition(snapshot.active, 4)
                ),
                Err(LivePrepareError::InvalidObservation(
                    ReconcileError::MalformedActiveCheckpoint
                )),
                "live resolver malformed genesis case {malformed_case}"
            );
        }
    }

    #[test]
    fn non_genesis_checkpoint_requires_at_least_one_event_per_generation() {
        let mut anchor = provisioned();
        anchor.snapshot.active.generation = 2;
        anchor.snapshot.active.evidence_sequence = 1;
        anchor.snapshot.active.evidence_digest = [7; 32];
        let snapshot = anchor.read_state();
        let local = local_at(snapshot.active);

        assert_eq!(
            reconcile_model(&anchor, &local),
            Err(ReconcileError::MalformedActiveCheckpoint)
        );
    }

    #[test]
    fn committed_receipt_rejects_invalid_previous_checkpoint_shape() {
        let mut anchor = provisioned();
        let previous = genesis(&anchor);
        let pending = transition(previous, 4);
        anchor.prepare(&previous, pending).expect("prepare");
        anchor
            .commit_pending(pending.transaction_id)
            .expect("commit");

        for malformed_case in 0..2 {
            let mut snapshot = anchor.read_state();
            let mut receipt = snapshot.last_committed.expect("receipt");
            match malformed_case {
                0 => receipt.transition.previous.evidence_digest = [9; 32],
                1 => receipt.transition.previous.schema_version = 0,
                _ => unreachable!(),
            }
            snapshot.last_committed = Some(receipt);
            let local = local_at(snapshot.active);
            let next_intent = transition(snapshot.active, 5);

            assert_eq!(
                reconcile(BACKEND_ID, ANCHOR_ID, &snapshot, &local),
                Err(ReconcileError::MalformedCommittedReceipt),
                "malformed previous checkpoint case {malformed_case}"
            );
            assert_eq!(
                resolve_live_prepare_response(
                    BACKEND_ID,
                    ANCHOR_ID,
                    &snapshot,
                    &local,
                    &next_intent
                ),
                Err(LivePrepareError::InvalidObservation(
                    ReconcileError::MalformedCommittedReceipt
                )),
                "live resolver malformed previous checkpoint case {malformed_case}"
            );
            assert_eq!(
                verify_operation_complete_for_success(
                    BACKEND_ID, ANCHOR_ID, &snapshot, &local, &pending
                ),
                Err(OperationCompletionError::ReconciliationFailed(
                    ReconcileError::MalformedCommittedReceipt
                )),
                "completion gate malformed previous checkpoint case {malformed_case}"
            );
        }
    }

    #[test]
    fn local_pending_marker_rejects_invalid_previous_checkpoint_shape() {
        let mut anchor = provisioned();
        let previous = genesis(&anchor);
        let pending = transition(previous, 4);
        anchor.prepare(&previous, pending).expect("prepare");
        anchor
            .commit_pending(pending.transaction_id)
            .expect("commit");

        let mut local = local_at(previous);
        local.evidence_head = EvidenceHead::from_checkpoint(pending.candidate);
        let mut malformed_marker = pending;
        malformed_marker.previous.evidence_digest[0] ^= 1;
        local.pending_marker = Some(malformed_marker);

        assert_eq!(
            reconcile_model(&anchor, &local),
            Err(ReconcileError::MalformedLocalPendingMarker)
        );
    }

    #[test]
    fn committed_receipt_candidate_mismatch_fails_closed_for_normal_open() {
        let mut anchor = provisioned();
        let previous = genesis(&anchor);
        let pending = transition(previous, 4);
        anchor.prepare(&previous, pending).expect("prepare");
        anchor
            .commit_pending(pending.transaction_id)
            .expect("commit");

        let mut snapshot = anchor.read_state();
        let mut receipt = snapshot.last_committed.expect("receipt");
        receipt.transition.candidate.evidence_digest[0] ^= 1;
        snapshot.last_committed = Some(receipt);
        let local = local_at(snapshot.active);

        assert_eq!(
            reconcile(BACKEND_ID, ANCHOR_ID, &snapshot, &local),
            Err(ReconcileError::MalformedCommittedReceipt)
        );
    }

    #[test]
    fn malformed_committed_receipt_transition_fails_closed() {
        let mut anchor = provisioned();
        let previous = genesis(&anchor);
        let pending = transition(previous, 4);
        anchor.prepare(&previous, pending).expect("prepare");
        anchor
            .commit_pending(pending.transaction_id)
            .expect("commit");

        let mut snapshot = anchor.read_state();
        let mut receipt = snapshot.last_committed.expect("receipt");
        receipt.transition.previous = receipt.transition.candidate;
        snapshot.last_committed = Some(receipt);
        let local = local_at(snapshot.active);

        assert_eq!(
            reconcile(BACKEND_ID, ANCHOR_ID, &snapshot, &local),
            Err(ReconcileError::MalformedCommittedReceipt)
        );
        assert_eq!(
            resolve_live_prepare_response(
                BACKEND_ID,
                ANCHOR_ID,
                &snapshot,
                &local,
                &transition(snapshot.active, 5)
            ),
            Err(LivePrepareError::InvalidObservation(
                ReconcileError::MalformedCommittedReceipt
            ))
        );
    }

    #[test]
    fn prior_receipt_and_next_pending_must_form_one_consistent_chain() {
        let mut anchor = provisioned();
        let first_previous = genesis(&anchor);
        let first = transition(first_previous, 4);
        anchor
            .prepare(&first_previous, first)
            .expect("prepare first");
        anchor
            .commit_pending(first.transaction_id)
            .expect("commit first");

        let active = anchor.read_state().active;
        let second = transition(active, 5);
        anchor.prepare(&active, second).expect("prepare second");
        let local = local_at(active);

        assert_eq!(
            resolve_live_prepare_response(
                BACKEND_ID,
                ANCHOR_ID,
                &anchor.read_state(),
                &local,
                &second
            ),
            Ok(LivePrepareResolution::ContinueLocalCommit)
        );

        let mut contradictory = anchor.read_state();
        let mut receipt = contradictory.last_committed.expect("prior receipt");
        receipt.transition.candidate.evidence_digest[0] ^= 1;
        contradictory.last_committed = Some(receipt);

        assert_eq!(
            reconcile(BACKEND_ID, ANCHOR_ID, &contradictory, &local),
            Err(ReconcileError::MalformedCommittedReceipt)
        );
        assert_eq!(
            resolve_live_prepare_response(BACKEND_ID, ANCHOR_ID, &contradictory, &local, &second),
            Err(LivePrepareError::InvalidObservation(
                ReconcileError::MalformedCommittedReceipt
            ))
        );
    }

    #[test]
    fn pending_and_committed_receipt_cannot_reuse_transaction_id() {
        let mut anchor = provisioned();
        let previous = genesis(&anchor);
        let first = transition(previous, 4);
        anchor.prepare(&previous, first).expect("prepare first");
        anchor
            .commit_pending(first.transaction_id)
            .expect("commit first");

        let active = anchor.read_state().active;
        let second = transition(active, 5);
        anchor.prepare(&active, second).expect("prepare second");

        let mut contradictory = anchor.read_state();
        contradictory
            .pending
            .as_mut()
            .expect("pending")
            .transaction_id = first.transaction_id;
        let local = local_at(active);

        assert_eq!(
            reconcile(BACKEND_ID, ANCHOR_ID, &contradictory, &local),
            Err(ReconcileError::MalformedCommittedReceipt)
        );
        assert_eq!(
            resolve_live_prepare_response(BACKEND_ID, ANCHOR_ID, &contradictory, &local, &second),
            Err(LivePrepareError::InvalidObservation(
                ReconcileError::MalformedCommittedReceipt
            ))
        );
    }

    #[test]
    fn startup_recovery_matches_each_committed_crash_boundary() {
        let mut anchor = provisioned();
        let previous = genesis(&anchor);
        let pending = transition(previous, 4);
        let local_initial = local_at(previous);

        // Before prepare, the old store and active anchor are consistent.
        assert_eq!(
            reconcile_model(&anchor, &local_initial),
            Ok(RecoveryAction::OpenNormally),
            "before prepare"
        );

        // After durable prepare but before SQLite commits, uncommitted local
        // domain/evidence changes are not visible in the recovered snapshot.
        anchor.prepare(&previous, pending).expect("prepare");
        assert_eq!(
            reconcile_model(&anchor, &local_initial),
            Ok(RecoveryAction::OfflineRecoveryRequired {
                transaction_id: pending.transaction_id
            }),
            "after prepare / before local commit"
        );

        // A committed SQLite candidate is represented by both the exact local
        // marker and candidate evidence head, while metadata remains at previous.
        let mut local_candidate = local_at(previous);
        local_candidate.evidence_head = EvidenceHead::from_checkpoint(pending.candidate);
        local_candidate.pending_marker = Some(pending);
        assert_eq!(
            reconcile_model(&anchor, &local_candidate),
            Ok(RecoveryAction::CommitAnchorPending {
                transaction_id: pending.transaction_id
            }),
            "after SQLite commit / before anchor commit"
        );

        // Anchor commit may have succeeded even if its response was lost.
        // Readback with the retained exact receipt requires local finalization.
        anchor
            .commit_pending(pending.transaction_id)
            .expect("commit pending");
        assert_eq!(
            reconcile_model(&anchor, &local_candidate),
            Ok(RecoveryAction::FinalizeLocalCheckpoint {
                transaction_id: pending.transaction_id
            }),
            "after anchor commit / before local finalization"
        );

        // SQLite finalization is one atomic transaction. A mixed view is not a
        // valid recovery state and must not be opened.
        let mut partial_finalization = local_candidate;
        partial_finalization.metadata_checkpoint = pending.candidate;
        assert_eq!(
            reconcile_model(&anchor, &partial_finalization),
            Err(ReconcileError::PendingMarkerMismatch),
            "inconsistent partial finalization"
        );

        // After atomic finalization and final readback, normal open is permitted.
        let local_finalized = local_at(pending.candidate);
        assert_eq!(
            reconcile_model(&anchor, &local_finalized),
            Ok(RecoveryAction::OpenNormally),
            "after local finalization / before success return"
        );
    }

    #[test]
    fn success_gate_requires_exact_receipt_and_finalized_local_checkpoint() {
        let mut anchor = provisioned();
        let previous = genesis(&anchor);
        let pending = transition(previous, 4);
        let local_initial = local_at(previous);

        assert_eq!(
            verify_operation_complete_for_success(
                BACKEND_ID,
                ANCHOR_ID,
                &anchor.read_state(),
                &local_initial,
                &pending
            ),
            Err(OperationCompletionError::MissingCommittedReceipt),
            "consistent old state is not proof this operation committed"
        );

        anchor.prepare(&previous, pending).expect("prepare");
        assert_eq!(
            verify_operation_complete_for_success(
                BACKEND_ID,
                ANCHOR_ID,
                &anchor.read_state(),
                &local_initial,
                &pending
            ),
            Err(OperationCompletionError::RecoveryRequired(
                RecoveryAction::OfflineRecoveryRequired {
                    transaction_id: pending.transaction_id
                }
            )),
            "pending anchor is not success"
        );

        let mut local_candidate = local_at(previous);
        local_candidate.evidence_head = EvidenceHead::from_checkpoint(pending.candidate);
        local_candidate.pending_marker = Some(pending);
        assert_eq!(
            verify_operation_complete_for_success(
                BACKEND_ID,
                ANCHOR_ID,
                &anchor.read_state(),
                &local_candidate,
                &pending
            ),
            Err(OperationCompletionError::RecoveryRequired(
                RecoveryAction::CommitAnchorPending {
                    transaction_id: pending.transaction_id
                }
            )),
            "local commit without anchor commit is not success"
        );

        anchor
            .commit_pending(pending.transaction_id)
            .expect("commit pending");
        assert_eq!(
            verify_operation_complete_for_success(
                BACKEND_ID,
                ANCHOR_ID,
                &anchor.read_state(),
                &local_candidate,
                &pending
            ),
            Err(OperationCompletionError::RecoveryRequired(
                RecoveryAction::FinalizeLocalCheckpoint {
                    transaction_id: pending.transaction_id
                }
            )),
            "anchor commit without local finalization is not success"
        );

        let local_finalized = local_at(pending.candidate);
        assert_eq!(
            verify_operation_complete_for_success(
                BACKEND_ID,
                ANCHOR_ID,
                &anchor.read_state(),
                &local_finalized,
                &pending
            ),
            Ok(()),
            "only the exact committed receipt plus finalized local checkpoint permits success"
        );

        let mut altered = pending;
        altered.batch_digest[0] ^= 1;
        assert_eq!(
            verify_operation_complete_for_success(
                BACKEND_ID,
                ANCHOR_ID,
                &anchor.read_state(),
                &local_finalized,
                &altered
            ),
            Err(OperationCompletionError::CommittedIntentMismatch),
            "receipt must match the complete intent"
        );
    }

    #[test]
    fn untrusted_or_replaced_backend_fails_closed() {
        let mut anchor = provisioned();
        let local = local_at(genesis(&anchor));
        anchor.set_health(BackendHealth::Unavailable);
        assert_eq!(
            reconcile_model(&anchor, &local),
            Err(ReconcileError::BackendUnavailable)
        );

        let mut snapshot = anchor.read_state();
        snapshot.backend_identity = BackendIdentity([9; 16]);
        snapshot.health = BackendHealth::Healthy;
        assert_eq!(
            reconcile(BACKEND_ID, ANCHOR_ID, &snapshot, &local),
            Err(ReconcileError::BackendIdentityMismatch)
        );

        snapshot.health = BackendHealth::Untrusted;
        assert_eq!(
            reconcile(BACKEND_ID, ANCHOR_ID, &snapshot, &local),
            Err(ReconcileError::BackendUntrusted)
        );
    }

    #[test]
    fn unavailable_backend_cannot_prepare_or_commit() {
        let mut anchor = provisioned();
        let active = genesis(&anchor);
        let pending = transition(active, 4);
        anchor.set_health(BackendHealth::Unavailable);
        assert_eq!(
            anchor.prepare(&active, pending),
            Err(ModelError::BackendUnavailable)
        );
        assert_eq!(
            anchor.commit_pending(pending.transaction_id),
            Err(ModelError::BackendUnavailable)
        );
    }

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    enum SimulatedCrashBoundary {
        BeforeAnchorPrepare,
        AfterAnchorPrepareResponseLost,
        DuringLocalTransactionBeforeCommit,
        AfterLocalCommitBeforeAnchorCommit,
        AfterAnchorCommitResponseLost,
        DuringLocalFinalizationBeforeCommit,
        AfterLocalFinalizationBeforeSuccess,
    }

    /// Materialize only the state that would survive a process interruption at
    /// the selected boundary. Uncommitted SQLite work is intentionally absent.
    fn state_at_crash_boundary(
        boundary: SimulatedCrashBoundary,
    ) -> (MemoryAnchor, LocalStoreSnapshot, PendingTransition) {
        let mut anchor = provisioned();
        let previous = genesis(&anchor);
        let pending = transition(previous, 4);
        let mut local = local_at(previous);

        if boundary != SimulatedCrashBoundary::BeforeAnchorPrepare {
            anchor
                .prepare(&previous, pending)
                .expect("durable anchor prepare");
        }

        if matches!(
            boundary,
            SimulatedCrashBoundary::AfterLocalCommitBeforeAnchorCommit
                | SimulatedCrashBoundary::AfterAnchorCommitResponseLost
                | SimulatedCrashBoundary::DuringLocalFinalizationBeforeCommit
                | SimulatedCrashBoundary::AfterLocalFinalizationBeforeSuccess
        ) {
            local.evidence_head = EvidenceHead::from_checkpoint(pending.candidate);
            local.pending_marker = Some(pending);
        }

        if matches!(
            boundary,
            SimulatedCrashBoundary::AfterAnchorCommitResponseLost
                | SimulatedCrashBoundary::DuringLocalFinalizationBeforeCommit
                | SimulatedCrashBoundary::AfterLocalFinalizationBeforeSuccess
        ) {
            anchor
                .commit_pending(pending.transaction_id)
                .expect("durable anchor commit");
        }

        if boundary == SimulatedCrashBoundary::AfterLocalFinalizationBeforeSuccess {
            // The SQLite finalization is modeled as one atomic transaction.
            local = local_at(pending.candidate);
        }

        (anchor, local, pending)
    }

    #[test]
    fn deterministic_crash_injection_covers_each_durable_lifecycle_boundary() {
        let cases = [
            (
                SimulatedCrashBoundary::BeforeAnchorPrepare,
                RecoveryAction::OpenNormally,
                false,
            ),
            (
                SimulatedCrashBoundary::AfterAnchorPrepareResponseLost,
                RecoveryAction::OfflineRecoveryRequired {
                    transaction_id: transaction(4),
                },
                false,
            ),
            (
                SimulatedCrashBoundary::DuringLocalTransactionBeforeCommit,
                RecoveryAction::OfflineRecoveryRequired {
                    transaction_id: transaction(4),
                },
                false,
            ),
            (
                SimulatedCrashBoundary::AfterLocalCommitBeforeAnchorCommit,
                RecoveryAction::CommitAnchorPending {
                    transaction_id: transaction(4),
                },
                false,
            ),
            (
                SimulatedCrashBoundary::AfterAnchorCommitResponseLost,
                RecoveryAction::FinalizeLocalCheckpoint {
                    transaction_id: transaction(4),
                },
                false,
            ),
            (
                SimulatedCrashBoundary::DuringLocalFinalizationBeforeCommit,
                RecoveryAction::FinalizeLocalCheckpoint {
                    transaction_id: transaction(4),
                },
                false,
            ),
            (
                SimulatedCrashBoundary::AfterLocalFinalizationBeforeSuccess,
                RecoveryAction::OpenNormally,
                true,
            ),
        ];

        for (boundary, expected_recovery, success_is_proven) in cases {
            let (anchor, local, intent) = state_at_crash_boundary(boundary);
            let snapshot = anchor.read_state();

            assert_eq!(
                reconcile(BACKEND_ID, ANCHOR_ID, &snapshot, &local),
                Ok(expected_recovery),
                "recovery at {boundary:?}"
            );

            let mut unavailable = snapshot;
            unavailable.health = BackendHealth::Unavailable;
            assert_eq!(
                reconcile(BACKEND_ID, ANCHOR_ID, &unavailable, &local),
                Err(ReconcileError::BackendUnavailable),
                "unavailable backend must fail closed at {boundary:?}"
            );

            assert_eq!(
                verify_operation_complete_for_success(
                    BACKEND_ID, ANCHOR_ID, &snapshot, &local, &intent
                )
                .is_ok(),
                success_is_proven,
                "success gate at {boundary:?}"
            );
        }

        let (anchor, local, intent) =
            state_at_crash_boundary(SimulatedCrashBoundary::AfterAnchorPrepareResponseLost);
        assert_eq!(
            resolve_live_prepare_response(
                BACKEND_ID,
                ANCHOR_ID,
                &anchor.read_state(),
                &local,
                &intent
            ),
            Ok(LivePrepareResolution::ContinueLocalCommit),
            "a live coordinator with the exact retained intent may continue"
        );
        assert_eq!(
            reconcile_model(&anchor, &local),
            Ok(RecoveryAction::OfflineRecoveryRequired {
                transaction_id: intent.transaction_id
            }),
            "the same state after process restart remains fail-closed"
        );
    }

    #[test]
    fn one_slot_receipt_does_not_answer_historical_request_status() {
        let mut anchor = provisioned();
        let first_previous = genesis(&anchor);
        let first = transition(first_previous, 4);
        anchor
            .prepare(&first_previous, first)
            .expect("prepare first");
        anchor
            .commit_pending(first.transaction_id)
            .expect("commit first");

        let first_finalized_local = local_at(first.candidate);
        assert_eq!(
            verify_operation_complete_for_success(
                BACKEND_ID,
                ANCHOR_ID,
                &anchor.read_state(),
                &first_finalized_local,
                &first
            ),
            Ok(()),
            "the immediate completion gate proves the first operation"
        );

        let second = transition(first.candidate, 5);
        assert_eq!(
            prepare_after_reconciliation(
                BACKEND_ID,
                ANCHOR_ID,
                &mut anchor,
                &first_finalized_local,
                second
            ),
            Ok(PrepareOutcome::Prepared)
        );
        anchor
            .commit_pending(second.transaction_id)
            .expect("commit second");

        let second_finalized_local = local_at(second.candidate);
        assert_eq!(
            reconcile_model(&anchor, &second_finalized_local),
            Ok(RecoveryAction::OpenNormally)
        );
        assert_eq!(
            anchor.commit_pending(first.transaction_id),
            Err(ModelError::NoPendingTransition),
            "the replaced receipt cannot answer the old anchor-command retry"
        );
        assert_eq!(
            verify_operation_complete_for_success(
                BACKEND_ID,
                ANCHOR_ID,
                &anchor.read_state(),
                &second_finalized_local,
                &first
            ),
            Err(OperationCompletionError::CommittedIntentMismatch),
            "the one-slot receipt cannot serve as a historical request-result ledger"
        );
    }

    const WRITER_LEASE: WriterLeaseToken = WriterLeaseToken {
        owner_id: [7; 16],
        epoch: 1,
    };

    fn coordinator() -> CoordinatorLifecycleModel {
        CoordinatorLifecycleModel::new(BACKEND_ID, ANCHOR_ID, WRITER_LEASE)
            .expect("valid writer lease")
    }

    fn local_candidate(previous: Checkpoint, intent: PendingTransition) -> LocalStoreSnapshot {
        let mut local = local_at(previous);
        local.evidence_head = EvidenceHead::from_checkpoint(intent.candidate);
        local.pending_marker = Some(intent);
        local
    }

    #[test]
    fn coordinator_lifecycle_requires_exact_order_and_retains_intent() {
        let mut anchor = provisioned();
        let previous = genesis(&anchor);
        let intent = transition(previous, 4);
        let local = local_at(previous);
        let mut coordinator = coordinator();

        assert_eq!(
            coordinator.begin(&mut anchor, &local, intent, Some(WRITER_LEASE)),
            Ok(PrepareOutcome::Prepared)
        );
        assert_eq!(
            coordinator.phase(),
            CoordinatorLifecyclePhase::AnchorPrepared
        );
        assert_eq!(coordinator.in_flight_intent(), Some(intent));

        // A second transition cannot displace the retained in-flight intent.
        assert_eq!(
            coordinator.begin(
                &mut anchor,
                &local,
                transition(previous, 5),
                Some(WRITER_LEASE)
            ),
            Err(CoordinatorLifecycleError::TransitionAlreadyInFlight)
        );
        assert_eq!(coordinator.in_flight_intent(), Some(intent));
        assert_eq!(
            anchor.read_state().pending,
            Some(intent),
            "the second operation must not alter anchor state"
        );

        let candidate = local_candidate(previous, intent);
        assert_eq!(
            coordinator.record_local_candidate_commit(&anchor, &candidate, Some(WRITER_LEASE)),
            Ok(())
        );
        assert_eq!(
            coordinator.phase(),
            CoordinatorLifecyclePhase::LocalCandidateCommitted
        );

        assert_eq!(
            coordinator.commit_anchor(&mut anchor, &candidate, Some(WRITER_LEASE)),
            Ok(())
        );
        assert_eq!(
            coordinator.phase(),
            CoordinatorLifecyclePhase::AnchorCommitted
        );
        assert_eq!(
            anchor.read_state().last_committed,
            Some(CommitReceipt { transition: intent })
        );

        let finalized = local_at(intent.candidate);
        assert_eq!(
            coordinator.record_local_finalized(&anchor, &finalized, Some(WRITER_LEASE)),
            Ok(())
        );
        assert_eq!(
            coordinator.phase(),
            CoordinatorLifecyclePhase::LocalFinalized
        );

        assert_eq!(
            coordinator.complete_success(&anchor, &finalized, Some(WRITER_LEASE)),
            Ok(())
        );
        assert_eq!(coordinator.phase(), CoordinatorLifecyclePhase::Ready);
        assert_eq!(coordinator.in_flight_intent(), None);
    }

    #[test]
    fn live_prepare_response_uses_retained_intent_but_restart_does_not() {
        let mut anchor = provisioned();
        let previous = genesis(&anchor);
        let intent = transition(previous, 4);
        let local = local_at(previous);
        let mut live = coordinator();

        live.begin(&mut anchor, &local, intent, Some(WRITER_LEASE))
            .expect("prepare intent");
        assert_eq!(
            live.resolve_prepare_response(&mut anchor, &local, Some(WRITER_LEASE)),
            Ok(LivePrepareResolution::ContinueLocalCommit)
        );
        assert_eq!(live.in_flight_intent(), Some(intent));

        // A newly created coordinator has no retained live-operation context.
        // It must use startup reconciliation and cannot resume this intent.
        let mut restarted = coordinator();
        assert_eq!(
            restarted.begin(
                &mut anchor,
                &local,
                transition(previous, 5),
                Some(WRITER_LEASE)
            ),
            Err(CoordinatorLifecycleError::RecoveryRequired(
                RecoveryAction::OfflineRecoveryRequired {
                    transaction_id: intent.transaction_id
                }
            ))
        );
        assert_eq!(restarted.phase(), CoordinatorLifecyclePhase::Locked);
        assert_eq!(restarted.in_flight_intent(), None);
    }

    #[test]
    fn live_prepare_retry_reuses_the_exact_retained_transaction() {
        let mut anchor = provisioned();
        let previous = genesis(&anchor);
        let intent = transition(previous, 4);
        let local = local_at(previous);
        let mut live = coordinator();

        // Model an unresolved call whose readback proves prepare was not
        // accepted. This is not a restart: the original coordinator still owns
        // the exact intent and lease.
        live.in_flight = Some(intent);
        live.phase = CoordinatorLifecyclePhase::AnchorPrepared;

        assert_eq!(
            live.resolve_prepare_response(&mut anchor, &local, Some(WRITER_LEASE)),
            Ok(LivePrepareResolution::RetrySameIntent)
        );
        assert_eq!(anchor.read_state().pending, Some(intent));
        assert_eq!(live.in_flight_intent(), Some(intent));
    }

    #[test]
    fn lost_anchor_commit_response_resolves_from_exact_receipt() {
        let mut anchor = provisioned();
        let previous = genesis(&anchor);
        let intent = transition(previous, 4);
        let local = local_at(previous);
        let candidate = local_candidate(previous, intent);
        let mut coordinator = coordinator();

        coordinator
            .begin(&mut anchor, &local, intent, Some(WRITER_LEASE))
            .expect("prepare");
        coordinator
            .record_local_candidate_commit(&anchor, &candidate, Some(WRITER_LEASE))
            .expect("local candidate readback");

        // Simulate commit having succeeded while its response was lost.
        anchor
            .commit_pending(intent.transaction_id)
            .expect("commit before lost response");
        assert_eq!(
            coordinator.commit_anchor(&mut anchor, &candidate, Some(WRITER_LEASE)),
            Ok(())
        );
        assert_eq!(
            coordinator.phase(),
            CoordinatorLifecyclePhase::AnchorCommitted
        );

        let finalized = local_at(intent.candidate);
        coordinator
            .record_local_finalized(&anchor, &finalized, Some(WRITER_LEASE))
            .expect("finalized readback");
        coordinator
            .complete_success(&anchor, &finalized, Some(WRITER_LEASE))
            .expect("success gate");
        assert_eq!(coordinator.phase(), CoordinatorLifecyclePhase::Ready);
    }

    #[test]
    fn lease_loss_locks_and_preserves_the_exact_in_flight_intent() {
        let mut anchor = provisioned();
        let previous = genesis(&anchor);
        let intent = transition(previous, 4);
        let local = local_at(previous);
        let mut coordinator = coordinator();

        coordinator
            .begin(&mut anchor, &local, intent, Some(WRITER_LEASE))
            .expect("prepare");

        assert_eq!(
            coordinator.record_local_candidate_commit(&anchor, &local, None),
            Err(CoordinatorLifecycleError::WriterLeaseUnavailable)
        );
        assert_eq!(coordinator.phase(), CoordinatorLifecyclePhase::Locked);
        assert_eq!(coordinator.in_flight_intent(), Some(intent));

        let candidate = local_candidate(previous, intent);
        assert_eq!(
            coordinator.commit_anchor(&mut anchor, &candidate, Some(WRITER_LEASE)),
            Err(CoordinatorLifecycleError::AlreadyLocked)
        );
        assert_eq!(anchor.read_state().pending, Some(intent));
    }

    #[test]
    fn changed_lease_owner_or_epoch_locks_the_coordinator() {
        let mut anchor = provisioned();
        let previous = genesis(&anchor);
        let intent = transition(previous, 4);
        let local = local_at(previous);
        let mut coordinator = coordinator();
        coordinator
            .begin(&mut anchor, &local, intent, Some(WRITER_LEASE))
            .expect("prepare");

        let changed_lease = WriterLeaseToken {
            owner_id: WRITER_LEASE.owner_id,
            epoch: WRITER_LEASE.epoch + 1,
        };
        assert_eq!(
            coordinator.resolve_prepare_response(&mut anchor, &local, Some(changed_lease)),
            Err(CoordinatorLifecycleError::WriterLeaseOwnershipMismatch)
        );
        assert_eq!(coordinator.phase(), CoordinatorLifecyclePhase::Locked);
        assert_eq!(coordinator.in_flight_intent(), Some(intent));
    }

    #[test]
    fn unavailable_or_untrusted_backend_locks_without_releasing_intent() {
        for health in [BackendHealth::Unavailable, BackendHealth::Untrusted] {
            let mut anchor = provisioned();
            let previous = genesis(&anchor);
            let intent = transition(previous, 4);
            let local = local_at(previous);
            let mut coordinator = coordinator();
            coordinator
                .begin(&mut anchor, &local, intent, Some(WRITER_LEASE))
                .expect("prepare");
            anchor.set_health(health);

            let candidate = local_candidate(previous, intent);
            assert_eq!(
                coordinator.record_local_candidate_commit(&anchor, &candidate, Some(WRITER_LEASE)),
                Err(CoordinatorLifecycleError::ReconciliationFailed(
                    match health {
                        BackendHealth::Unavailable => ReconcileError::BackendUnavailable,
                        BackendHealth::Untrusted => ReconcileError::BackendUntrusted,
                        BackendHealth::Healthy => unreachable!(),
                    }
                ))
            );
            assert_eq!(coordinator.phase(), CoordinatorLifecyclePhase::Locked);
            assert_eq!(coordinator.in_flight_intent(), Some(intent));
        }
    }

    #[test]
    fn altered_local_candidate_readback_locks_before_anchor_commit() {
        let mut anchor = provisioned();
        let previous = genesis(&anchor);
        let intent = transition(previous, 4);
        let local = local_at(previous);
        let mut coordinator = coordinator();
        coordinator
            .begin(&mut anchor, &local, intent, Some(WRITER_LEASE))
            .expect("prepare");

        let mut altered = local_candidate(previous, intent);
        altered.evidence_head.digest[0] ^= 1;
        assert_eq!(
            coordinator.record_local_candidate_commit(&anchor, &altered, Some(WRITER_LEASE)),
            Err(CoordinatorLifecycleError::ReconciliationFailed(
                ReconcileError::PendingCandidateHeadMismatch
            ))
        );
        assert_eq!(coordinator.phase(), CoordinatorLifecyclePhase::Locked);
        assert_eq!(coordinator.in_flight_intent(), Some(intent));
        assert_eq!(anchor.read_state().active, previous);
    }

    #[test]
    fn altered_anchor_receipt_locks_before_local_finalization() {
        let mut anchor = provisioned();
        let previous = genesis(&anchor);
        let intent = transition(previous, 4);
        let local = local_at(previous);
        let candidate = local_candidate(previous, intent);
        let mut coordinator = coordinator();

        coordinator
            .begin(&mut anchor, &local, intent, Some(WRITER_LEASE))
            .expect("prepare");
        coordinator
            .record_local_candidate_commit(&anchor, &candidate, Some(WRITER_LEASE))
            .expect("candidate readback");
        anchor
            .commit_pending(intent.transaction_id)
            .expect("commit");
        anchor
            .snapshot
            .last_committed
            .as_mut()
            .expect("receipt")
            .transition
            .batch_digest[0] ^= 1;

        assert_eq!(
            coordinator.commit_anchor(&mut anchor, &candidate, Some(WRITER_LEASE)),
            Err(CoordinatorLifecycleError::ReconciliationFailed(
                ReconcileError::CommittedIntentMismatch
            ))
        );
        assert_eq!(coordinator.phase(), CoordinatorLifecyclePhase::Locked);
        assert_eq!(coordinator.in_flight_intent(), Some(intent));
    }

    #[test]
    fn failed_local_finalization_never_releases_the_writer_for_another_transition() {
        let mut anchor = provisioned();
        let previous = genesis(&anchor);
        let intent = transition(previous, 4);
        let local = local_at(previous);
        let candidate = local_candidate(previous, intent);
        let mut coordinator = coordinator();

        coordinator
            .begin(&mut anchor, &local, intent, Some(WRITER_LEASE))
            .expect("prepare");
        coordinator
            .record_local_candidate_commit(&anchor, &candidate, Some(WRITER_LEASE))
            .expect("candidate readback");
        coordinator
            .commit_anchor(&mut anchor, &candidate, Some(WRITER_LEASE))
            .expect("anchor commit");

        // The old metadata and marker still exist: finalization did not commit.
        assert_eq!(
            coordinator.record_local_finalized(&anchor, &candidate, Some(WRITER_LEASE)),
            Err(CoordinatorLifecycleError::OperationCompletionFailed(
                OperationCompletionError::RecoveryRequired(
                    RecoveryAction::FinalizeLocalCheckpoint {
                        transaction_id: intent.transaction_id
                    }
                )
            ))
        );
        assert_eq!(coordinator.phase(), CoordinatorLifecyclePhase::Locked);
        assert_eq!(coordinator.in_flight_intent(), Some(intent));
        assert_eq!(
            coordinator.begin(
                &mut anchor,
                &local_at(intent.candidate),
                transition(intent.candidate, 5),
                Some(WRITER_LEASE)
            ),
            Err(CoordinatorLifecycleError::AlreadyLocked)
        );
    }

    #[test]
    fn invalid_writer_lease_tokens_are_rejected_at_construction() {
        assert_eq!(
            CoordinatorLifecycleModel::new(
                BACKEND_ID,
                ANCHOR_ID,
                WriterLeaseToken {
                    owner_id: [0; 16],
                    epoch: 1
                }
            ),
            Err(CoordinatorLifecycleError::InvalidLeaseToken)
        );
        assert_eq!(
            CoordinatorLifecycleModel::new(
                BACKEND_ID,
                ANCHOR_ID,
                WriterLeaseToken {
                    owner_id: [7; 16],
                    epoch: 0
                }
            ),
            Err(CoordinatorLifecycleError::InvalidLeaseToken)
        );
    }
}
