# SyntraKey External Rollback-Anchor Protocol

**Status: DESIGN ONLY — NOT IMPLEMENTED AND NOT A PRODUCTION SECURITY MECHANISM.**
**Checkpoint:** 2026-12-28 / 2026-12-29 UTC.

This document specifies the minimum protocol required before SyntraKey can claim protection against rollback or whole-database replacement. It does not select TPM 2.0, a secure element, a second device, or a network service. The separate Debian 13 Syntra OS test host now has a verified read-only TPM 1.2 counter-capability snapshot; the active fanless development host remains uninventoried. The test-host result is diagnostic evidence, not evidence of a usable anchor. See [TPM 1.2 Monotonic-Counter Evaluation](SYNTRAKEY_TPM12_COUNTER_EVALUATION.md).

The protocol is backend-neutral. A backend that cannot satisfy the atomicity, durability, identity, and recovery requirements below must be rejected rather than wrapped in an API that overstates its guarantees.

## 1. Security goal and threat boundary

The SQLite evidence chain uses SHA-256 and verifies sequence continuity, previous-digest links, event digests, and the complete surviving chain. This detects internal edits and gaps in the database presented for verification. It does not establish that the presented database is the newest valid database.

The anchor adds an independently persisted checkpoint binding one installation to an exact evidence-chain head. Its intended guarantee is:

> Given an intact and correctly provisioned anchor that an attacker cannot roll back, replace, clone, or advance arbitrarily, startup rejects a database that is older, newer, replaced, or inconsistent with the last fully committed anchored state.

This covers offline storage rollback and stale backup restoration. It is conditional on the anchor's documented trust properties and on every security-relevant store mutation following this protocol.

### In scope

- Restoring an older but internally consistent SQLite database.
- Replacing the database with another valid database from the same installation's earlier state.
- Truncating a valid evidence-chain suffix.
- Replacing the database with a database from another installation.
- Power loss or process termination at any protocol boundary.
- Ambiguous anchor I/O results where the caller cannot know whether a write became durable.
- Backup/restore, anchor unavailability, anchor replacement, and recovery.

### Explicitly out of scope

- A compromised RP-service process that is authorized to request valid state transitions.
- A compromised root/kernel that can impersonate the service or arbitrarily use the anchor interface, unless a selected backend later proves an additional isolation property.
- Live memory modification while a trusted process is operating.
- Physical replacement or destruction where the anchor's independent identity/freshness guarantees are themselves defeated.
- Proof of user intent, WebAuthn correctness, grant correctness, or authorization policy. The anchor protects freshness of committed state; it does not make the state semantically correct.

Do not describe this protocol as protection against a compromised root/kernel or compromised authorization service.

## 2. Required invariants

1. **Independent state:** anchor state is stored outside the rollback domain of SQLite and its ordinary backups.
2. **Installation binding:** database and anchor contain the same unpredictable store ID; a database from another installation cannot be adopted automatically.
3. **Monotonic generation:** every anchored state transition advances exactly one anchor generation. Generations never decrease or repeat.
4. **Exact checkpoint binding:** anchor binds store ID, generation, evidence sequence, evidence digest, and schema version. A sequence number or counter without the digest is insufficient.
5. **Prepare before local commit:** anchor durably records the pending candidate before SQLite commits the corresponding mutation. This closes the rollback window created by committing SQLite first and advancing the anchor afterward.
6. **One pending transition:** at most one pending transaction exists per store. All security-sensitive reads and writes are blocked while a pending transition is unresolved.
7. **Exact recovery:** recovery may complete only the exact transaction ID, previous checkpoint, candidate sequence, candidate digest, and schema version recorded by the anchor.
8. **No success before anchor commit:** caller receives success only after the anchor durably commits the candidate, readback confirms it, and local checkpoint metadata is finalized.
9. **Fail closed:** mismatch, missing/unavailable anchor, invalid backend identity, ambiguous state, or unrecognized migration never falls back to the local database alone.
10. **Complete event coverage:** every security-relevant durable mutation is represented by the evidence batch whose final digest is anchored.

## 3. Checkpoint record and backend contract

The anchor stores an active checkpoint and, optionally, one pending transition.

### Active checkpoint

The logical active record contains:

| Field | Purpose |
|---|---|
| protocol_version | Version of the anchor protocol and canonical encoding |
| anchor_id | Stable identity of this physical/logical anchor instance |
| store_id | Random installation identifier created at bootstrap |
| generation | Monotonically increasing anchor generation |
| evidence_sequence | Sequence number of the final anchored evidence event |
| evidence_digest | SHA-256 digest of that exact event-chain head |
| schema_version | Durable-store schema version represented by this checkpoint |

The initial empty checkpoint has generation 0, evidence sequence 0, and the protocol-defined all-zero genesis digest. It is valid only during explicit first-time provisioning before any principal or credential exists.

### Pending transition

A pending record contains:
- a cryptographically random, unique transaction ID;
- the complete previous active checkpoint;
- the exact candidate checkpoint, with generation equal to previous generation + 1;
- the candidate evidence sequence and digest;
- a digest of the canonical event batch and mutation descriptor;
- the target schema version, when a schema migration is included.

The pending record must be durable and independently readable before the SQLite transaction begins.

### Minimum backend interface

A concrete backend may use different names but must prove semantics equivalent to:

- **read_state** — return one coherent, strongly consistent snapshot of active checkpoint and pending record, plus backend identity and health. The coordinator must reject impossible active checkpoint shapes: generation 0 is the empty genesis with evidence sequence 0 and the all-zero genesis digest; each generation greater than 0 must represent at least that many evidence-sequence advances. If a last-committed receipt is returned, validate the complete transition and require its candidate to equal the active checkpoint. When a receipt and a new pending transition coexist, their transaction IDs must differ and the pending transition must start at the active checkpoint.
- **prepare(expected_active, pending_candidate)** — atomically compare the complete active checkpoint with expected_active, require no pending transition, and durably install exactly one pending record.
- **commit_pending(transaction_id)** — atomically promote the exact pending candidate to the active checkpoint and clear pending state, with durable completion semantics.
- **read_state again** — read back the committed result after every operation whose completion could be ambiguous.

Compare operations bind every field, not only generation. Repeating prepare or commit_pending for the same transaction ID must be idempotent or return a state that can be reconciled by readback. A different transaction ID or candidate must never overwrite an existing pending record.

For an ambiguous commit response, readback must unambiguously prove whether the exact prepared intent committed. A durable receipt must bind the transaction ID to the complete previous and candidate checkpoints and the canonical pending-intent digest (including the event-batch/mutation `batch_digest`), or provide an equivalent transaction-bound proof. A transaction ID by itself is not proof of intent fields it does not authenticate. A backend may use the candidate evidence digest as part of that proof only when the canonical format demonstrably commits every required intent field.

The anchor backend cannot inspect the local SQLite finalization state. Therefore, before every new transition, the coordinator must perform non-mutating reconciliation under its exclusive writer lease and admit a new prepare only when the result is exactly `OpenNormally`. A pending recovery action, stale/mismatched local marker, or reconciliation error keeps the service locked. This gate prevents a later commit from replacing a one-slot receipt while the prior local checkpoint is unresolved. The in-memory model retains the complete `PendingTransition` in its `CommitReceipt` and includes a reference `prepare_after_reconciliation` gate to test this coordinator obligation.

### Receipt lifetime and operation-level idempotency

A `last_committed` value is a **single-transition recovery receipt**, not a permanent transaction-history or client-request idempotency ledger. Its purpose is to support exact readback of the most recently committed transition, including reconciliation of the matching local pending marker and the coordinator's exact-operation completion gate. The coordinator must perform that completion check while it still owns the exclusive writer lease and before admitting a later mutation.

Once a later transition commits, its receipt replaces the earlier one. After that replacement:

- Retrying the older `commit_pending(transaction_id)` may return `NoPendingTransition`; this does not prove that the older operation never committed.
- A newer active checkpoint does not, by itself, prove the older transaction ID, complete intent, or `batch_digest`.
- The old operation must not be replayed with a new transaction ID merely because its original receipt is no longer present.

Keep two retry contracts separate:

1. **Anchor-command retry** applies to the exact in-flight transition. It must reuse the same complete `PendingTransition` and transaction ID. Pending-state and most-recent-receipt readback can resolve the command while the required receipt is still retained.
2. **Client-request idempotency** applies when a caller retries an earlier request after a response was lost, after process restart, or after a later transition has committed. A service that promises this behavior needs a separate durable operation-result journal or an equivalent authenticated proof in the anchored local evidence history. It must bind a stable request/idempotency key to the exact transition intent (including `batch_digest`), terminal outcome/result reference, and committed checkpoint. The record and its state transitions must be covered by the same rollback-detection and integrity guarantees; retention and key-reuse/tombstone policy must be explicit.

If no such durable operation-status mechanism exists, the service must state that its retry guarantee is limited to the in-flight coordinator/recovery window. An older request whose exact outcome can no longer be proven must be reported as indeterminate or rejected fail-closed; it must never be silently re-executed. Do not claim general exactly-once request execution from the one-slot receipt.

The reference model's `used_transaction_ids` collection is also process-local. It demonstrates duplicate-ID rejection only within that model instance; it does not establish durable transaction-ID uniqueness or replay rejection across restart. A real backend/coordinator must define and test that boundary separately.

An ordinary abort_pending operation is intentionally not part of the service API. After a crash, an anchor pending record paired with an old local database is indistinguishable from an attacker restoring a snapshot taken before the local commit. Automatic abort would reopen the rollback window. Clearing such a pending state requires the separately controlled offline recovery procedure.

### Backend rejection criteria

Reject a backend if it provides only:
- a counter without an authenticated binding to store ID, evidence sequence, and evidence digest;
- a value stored on the same filesystem or backup/restore domain as SQLite;
- non-atomic independent writes whose torn/intermediate states cannot be distinguished and recovered safely;
- volatile writes that can be acknowledged before durable persistence;
- no readback/reconciliation path after a lost response;
- an identity that can be silently replaced or reset and re-enrolled from the local database alone.

A TPM NV counter by itself is not this interface. A TPM implementation would need a separately proven protocol for durable pending records, exact digest binding, atomic state selection, readback, access control, reset detection, and recovery. Do not infer those properties from /dev/tpm0 existing.

## 4. Anchored mutation protocol

All security-relevant writes are serialized by one RP-service checkpoint coordinator. The service holds an exclusive store-writer lease and does not permit a second process to mutate the same store. The anchor's compare-and-prepare operation remains the final defense against concurrent or stale writers.

No SQLite transaction is held open while calling the external anchor. No browser, UI, network, filesystem, process, or other external side effect occurs inside the SQLite transaction.

### Phase A — read and prepare

1. Read the anchor. Require a healthy, provisioned backend with one active checkpoint and no pending transition.
2. Open the database through a non-mutating inspection path. Before any schema migration, recovery write, or writable handle is exposed, check store ID, schema version, SQLite structural integrity, and the complete evidence chain.
3. Require exact equality between local checkpoint and active anchor: store ID, generation, evidence sequence, evidence digest, and schema version.
4. Validate the requested domain operation and construct its complete canonical evidence-event batch. Allocate event IDs, trusted timestamps, payload digests, and the predicted next sequence/digest before anchor preparation. The prediction must use the same canonical encoder as the eventual evidence append.
5. Create a unique transaction ID and candidate checkpoint. Candidate generation is exactly one greater than active generation.
6. Call prepare(expected_active, pending_candidate). Require durable success and read back the pending record. If the response is ambiguous while the same coordinator is still live, resolve it using the exact in-flight intent retained by that coordinator and the exclusive writer lease: continue only if readback contains that exact pending intent and the local store is still exactly at the previous checkpoint with no pending marker; if readback proves no pending intent and the active checkpoint is unchanged, retry only the same intent and transaction ID. Do not reconstruct the intent from caller input or create a replacement ID. After process restart, use startup reconciliation, not the live-operation resolver; an unmatched anchor-pending intent with old local state remains offline-recovery/fail-closed.

### Phase B — local SQLite commit

7. Begin one SQLite IMMEDIATE transaction.
8. Re-read local metadata and evidence head inside the transaction. Require that they still equal the previous checkpoint in the anchor's pending record.
9. Apply the requested state mutation(s), append the exact canonical evidence-event batch, and write a local pending-checkpoint marker binding the same transaction ID and candidate checkpoint. Any difference from the prepared batch is a hard failure.
10. Require the resulting evidence sequence and digest to equal the candidate exactly. Commit the SQLite transaction.
11. Close/release the write transaction, then read back the local marker and chain head. Verify SQLite integrity and the complete evidence chain before asking the anchor to advance.

The local pending marker is recovery metadata, not authorization evidence. It must not be sufficient to authorize a request or operation by itself.

### Phase C — anchor commit and local finalization

12. Call commit_pending(transaction_id) for the exact pending intent.
13. Read back the anchor. Require that its active checkpoint equals the candidate exactly and that no pending transition remains.
14. In a new SQLite transaction, finalize local checkpoint metadata to the new active anchor generation and clear/close the local pending marker. This metadata-only finalization must be idempotent.
15. Read back the local checkpoint and evidence head one final time. Require exact equality with the anchor.
16. Only now return success to the coordinator. While it still holds the exclusive writer lease, the coordinator must verify that the retained committed receipt equals this operation's complete pending intent and that the local checkpoint/evidence head are finalized at the candidate; `OpenNormally` alone proves store consistency, not completion of this particular request. This is an immediate completion gate, not a permanent request-status lookup: any promised retry after a lost client response, restart, or later committed transition must be resolved through the durable operation-result contract in Section 3. No grant or side effect is implied by this store result; separate authorization and approval gates still apply.

If any step fails or has an ambiguous result, the service enters a locked state and performs only read-only reconciliation. It must not start another mutation or serve a security-sensitive read using unresolved state.

## 5. Startup and crash reconciliation

Startup first reads the anchor, then inspects the database without applying migrations or mutating files. Comparison uses the full checkpoint tuple, not a sequence-only comparison.

| Anchor state | Local state | Required action |
|---|---|---|
| Committed C, no pending | Exact committed C, same store/anchor identity and schema | Verify SQLite integrity and full evidence chain; open normally |
| Committed C, no pending | Local chain or generation older than C | **FAIL CLOSED:** stale restore, truncation, or lost state |
| Committed C, no pending | Local chain or generation ahead of C | **FAIL CLOSED:** unanchored or inconsistent local mutation |
| Committed C, no pending | Local pending marker exists | **FAIL CLOSED:** anchor lost corresponding pending state or local metadata was altered |
| Pending C to N | Exact local pending transaction and exact candidate chain N | Verify complete local state; idempotently commit anchor pending; read back; finalize local metadata |
| Pending C to N | Local state still equals old C, with no matching pending marker | **FAIL CLOSED / OFFLINE RECOVERY:** do not auto-abort; rollback and pre-commit crash are indistinguishable |
| Pending C to N | Local transaction, ID, event batch, schema, sequence, or digest differs | **FAIL CLOSED:** preserve evidence; no automatic repair |
| Committed N, no pending | Exact local candidate N with matching local pending marker | Verify; idempotently finalize local metadata; reopen |
| Committed N, no pending | Local database is at C or any older state | **FAIL CLOSED:** stale database restored after anchor advance |
| Any | Anchor unavailable, missing, reset, replaced, wrong identity, or malformed | **FAIL CLOSED:** no local-only fallback or implicit rebootstrap |

A process restart invalidates in-memory ceremony/verifier state. An anchored database checkpoint does not restore or revive in-memory WebAuthn ceremony state.

### Ambiguous I/O

A timeout, broken pipe, process death, or lost response from the anchor is not proof that an anchor operation failed. The next action is a fresh read_state and deterministic resolution against the exact intent. A still-running coordinator may use a separately defined live-operation resolver only while it retains the exact prepared intent in trusted in-memory operation state and holds the exclusive writer lease. An exact matching pending record with the local store still at the previous checkpoint and no marker may continue that same operation; an unchanged active checkpoint with no pending record may retry only the same intent and transaction ID. A process restart loses the live-operation context and must use startup reconciliation; it must not infer that an old local state can safely resume an unmatched anchor-pending intent. Never generate a second transaction ID for the same unresolved mutation.

## 6. Security-relevant mutation coverage

The anchor is useful only if no security-relevant persistent mutation bypasses it. Evidence-event coverage must include at least:

- store bootstrap identity and subsequent schema migrations;
- principal creation, state changes, and revocation/trust-epoch advancement;
- credential registration, revocation, counter changes, backup-state changes, verifier-state changes, and credential-version advancement;
- authentication challenge creation, consumption, expiry/revocation transitions if persisted, and immutable allow/deny decisions;
- future approval evidence, grant creation/revocation, generation changes, and operation-reservation state transitions;
- future key rotation, trust-policy version changes, recovery metadata, or persisted state that can affect whether an operation is accepted.

A method that mutates one of these records without a matching canonical event in the same local transaction is a release blocker. Review SQL triggers, migration code, error paths, maintenance operations, and future cleanup/backup/restore APIs—not only happy-path Rust methods.

Read-only snapshots and diagnostics must also be blocked or clearly marked untrusted while a pending transition exists. An unanchored state must never be presented as the latest authorized state.

## 7. Bootstrap, backup, and recovery

### First-time bootstrap

- Provision a new anchor identity and random store ID through an explicit, offline-authorized setup procedure.
- Establish the anchor's initial generation-0 empty checkpoint before any principal or credential is created.
- Create the database with the same store ID and genesis evidence state; verify it against the anchor.
- If power fails during first-time provisioning, resume only if the anchor proves it is still in the unused generation-0 state and the database is empty or absent. Any non-empty unexpected state fails closed.
- Normal open_existing must never silently call initialize_new.

### Backup and restore

A backup is a copy of the database, not a copy of the anchor. Every backup is tagged with the store ID and checkpoint tuple observed at capture time. Restoring an older backup after the anchor advanced must fail closed.

A supported backup/restore workflow must either:
- produce a snapshot at an already committed anchor checkpoint and verify it on restore; or
- use a separate explicit maintenance protocol that serializes writers, records the snapshot checkpoint, and advances/reconciles the anchor without allowing an unanchored database to become active.

Do not downgrade the anchor to match a restored backup. Do not clone the live anchor identity with the database. Do not treat an ordinary SQLite backup as a recovery authority.

### Anchor loss or replacement

If the anchor is lost, reset, replaced, or cannot prove its identity, the local database alone cannot establish freshness. Recovery requires an offline ceremony using an independently retained recovery checkpoint or other trusted recovery material, explicit operator authorization, and assessment of principals, credentials, and policy state. If no independent recovery authority exists, the safe outcome is a new installation and credential re-enrollment—not trusting the local database because its hash chain is internally consistent.

Preserve the failed database and anchor diagnostics for forensic review. Do not overwrite them during automatic recovery.

## 8. Schema migrations and protocol evolution

The current store-open path applies migrations before returning a handle. An anchored implementation must split non-mutating inspection from writable open/migration. It must not mutate the database before proving that the current store matches its anchor.

A schema migration is a checkpointed state transition:
- declare source and target schema versions;
- verify the pre-migration checkpoint;
- define deterministic migration evidence and candidate checkpoint;
- prepare the anchor before committing the migration;
- apply the migration and append its evidence in one SQLite transaction;
- commit/read back the anchor and finalize local checkpoint metadata;
- fail closed on any mismatch.

Anchor protocol version and event canonicalization version are explicit. Unknown future versions fail closed. Existing event digests must never be silently reinterpreted under a changed encoder.

## 9. Fault-injection and acceptance matrix

The state machine must be tested with deterministic model tests before any hardware adapter is selected. Then repeat the same tests with the real backend and filesystem.

Inject process termination, storage errors, power loss, lost responses, and stale backup restoration at each boundary:

1. before and after anchor prepare;
2. before SQLite transaction begin;
3. after each security mutation but before evidence append;
4. after evidence append but before SQLite commit;
5. immediately after SQLite commit;
6. during local pending-marker readback;
7. before, during, and after anchor commit_pending;
8. after anchor commit but before local finalization;
9. during local finalization and final readback;
10. immediately before returning success to the caller.

Required adversarial cases:

- every anchor state transition is durable, atomic, and idempotent under retries within its documented receipt lifetime;
- a request retry after a later transition has replaced the one-slot receipt is resolved from the durable operation-result mechanism, or is rejected/indeterminate without replay;
- operation-result retention, process restart, duplicate request keys, and key-reuse/tombstone behavior are tested independently from anchor-command retries;
- exactly one of two concurrent prepares against the same checkpoint can succeed;
- pending state blocks all other writes and security-sensitive reads;
- old backup restored before anchor prepare, during pending, after local commit, and after anchor commit follows the specified reconciliation outcome;
- anchor unavailable, reset, replaced, wrong-store, wrong-digest, wrong-sequence, wrong-generation, and wrong-schema states fail closed;
- altered, removed, reordered, truncated, and substituted evidence events fail closed;
- missing local database, duplicate database file, stale WAL/SHM state, and interrupted migration are explicitly covered;
- no grant, authorization, or side effect is emitted before the fully anchored commit returns success;
- recovery cannot reduce generation, replace the active store ID, or bless a database chosen by an untrusted caller.

Tests must distinguish expected availability loss from safety failure. A fail-closed recovery state is a valid safe result; silently accepting stale state is not.

## 10. Hardware selection gate and next implementation sequence

The historical device inventory referenced by the first draft is not a reliable description of the current target matrix. The active development environment was subsequently corrected to Debian GNU/Linux 13 on the fanless hardware being targeted by Syntra; the bootable Syntra OS test installation is a separate environment on an external drive and must not be conflated with the development host or with an offline Remote Desktop Commander device report. No current, target-specific TPM capability report has been verified in this checkpoint. An earlier device-node observation, including any historical /dev/tpm0 presence, is not proof of the active target's TPM capabilities or of a usable atomic anchor. Re-run a read-only inventory on the actual machine selected for SyntraKey before choosing a backend.

Before adapter work:
1. collect a read-only hardware inventory on the actual Debian 13 target, including TPM version, manufacturer, firmware, NV capacity/attributes, object hierarchy, policy support, reset/clear behavior, and available device interfaces;
2. determine whether a backend can satisfy the complete pending/commit/readback contract—not merely increment a counter;
3. document physical-presence, root-access, reset, wear, capacity, and failure assumptions;
4. prototype the protocol against an in-memory deterministic anchor model and exhaustive crash-window tests;
5. only then build a hardware adapter and repeat the same acceptance matrix on the real target.

No paid remote service is assumed or required by this design. A networked anchor is a separate optional architecture and must not become a hidden dependency.

## 11. Current implementation boundary

- The local SQLite evidence chain and startup integrity verification are present only in the open Guardian SyntraKey PR stack; PR #162 moves verification into the store-open boundary but is still draft and inherits the RP-service license blocker.
- No independent anti-rollback anchor implementation exists.
- No TPM backend has been selected or validated.
- The RP service remains non-authorizing. Grant issuance, credential migration, trusted approval UI, operation dispatch, and production side effects remain disabled.
- This document is a design proposal, not evidence of implementation, rollback resistance, filesystem durability, FIDO certification, SOC 2 compliance, or independent security review.

## 12. TPM 1.2 monotonic-counter evaluation

The separate Syntra OS test host returned three available counters, a maximum of four, a non-sentinel active counter ID `0x033C55B0`, and a reported minimum increment interval of zero tenths of a second. The active ID is an identifier, not a counter value, and its origin/owner is unknown.

The TCG TPM 1.2 design rules select one counter handle on the first successful increment after `TPM_Startup(ST_CLEAR)`; increments using a different handle during that startup interval must fail. The current handle resets to NULL on `TPM_Startup(ST_CLEAR)`. The standard TSS 1.2 TSP API exposes `Tspi_TPM_ReadCurrentCounter`, not application-level create/increment functions. A `TPM_COUNTER_VALUE` carries only a four-byte label and 32-bit value.

**Decision:** a counter alone is rejected as a SyntraKey rollback-anchor backend because it cannot atomically bind the full active/pending checkpoint tuple. A counter may be investigated only as one component of a compound backend with a single serialized system coordinator and independently proven authenticated/durable checkpoint state. No counter or NV mutation is authorized by this design checkpoint. See [the detailed evaluation](SYNTRAKEY_TPM12_COUNTER_EVALUATION.md).
