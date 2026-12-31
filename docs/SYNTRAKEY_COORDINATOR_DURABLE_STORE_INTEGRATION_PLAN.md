# SyntraKey Coordinator and Durable-Store Integration Plan

**Status: DESIGN / NOT IMPLEMENTED.** This document defines the next integration boundary after the in-memory coordinator lifecycle model. It does not authorize provider selection, production service activation, a TPM operation, or a change to the open provider/physical-acceptance stack.

**Design baseline:** Guardian `main` merge commit `1529f599f85a69f8d2807d1fe24ca4c9fee2b44c` (PR #195).  
**Model PR:** #195 exact head `08e06b97b3868f5960fbd9fbed76e1c6c69984fd`, merged as `1529f599f85a69f8d2807d1fe24ca4c9fee2b44c`.  
**Durable-store candidate reviewed:** PR #162 exact head `4c57d9c7d9ba57f4b8804c8ac5a5eb33dd68006a`, based on PR #161 head `528daff3bb7efb6f946e7ee343284f6ce9b4fc58`. It remains OPEN / DRAFT and is not part of `main`.

## 1. Purpose and non-goals

The next engineering step is to connect the modelled lifecycle to a real store/coordinator boundary without weakening the pending-before-local-commit protocol. The coordinator must serialize every security-relevant persistent mutation, retain the exact intent until completion, and fail closed across ambiguous I/O, process death, stale state, and ownership changes.

The target is a provider-neutral coordinator contract. It must not depend on a TPM generation, a particular WebAuthn library, or a remote paid service. The initial durable-store candidate is SQLite on a single Linux host, but the design must keep platform-specific writer-lock mechanics behind a narrow adapter if broader platform support is later required.

This work does **not**:
- select or implement an external rollback-anchor backend;
- turn a TPM counter into a checkpoint store;
- enable production authorization, grant issuance, operation dispatch, or external side effects;
- certify filesystem power-loss durability from SQLite settings alone;
- provide historical client-request idempotency unless a separately reviewed durable operation-result journal is implemented;
- merge or rebase PRs #154–#162 or bypass their prerequisite ancestry and license gates.

## 2. Verified baseline and integration gaps

### 2.1 What is merged

PR #195 adds a deterministic, in-memory `CoordinatorLifecycleModel` with explicit phases:

`Ready → AnchorPrepared → LocalCandidateCommitted → AnchorCommitted → LocalFinalized → Ready`

Any lease, backend, phase, or readback failure moves that model instance to `Locked`. It retains one complete `PendingTransition` through the exact-operation success gate and does not admit a second transition while the first remains unresolved.

The model accepts a caller-supplied owner/epoch token at each step. It tests lease loss, owner/epoch mismatch, retained intent, lost prepare/commit responses, process restart, altered readbacks, unavailable/untrusted backend, duplicate begin, and local-finalization failure. Exact-head Rust stable and Rust 1.88 model checks, Guardian CI, Rust 1.88 MSRV, license policy, and the three language-specific CodeQL jobs passed before merge.

**Important limit:** `WriterLeaseToken` in the model is an assertion value, not a lock. The model does not acquire, renew, fence, or prove an OS/process-wide lease. It receives caller-supplied store observations; it does not execute SQLite transactions or process-kill/power-loss tests.

### 2.2 What is not on main

The current `main` tree contains the isolated rollback-anchor model and protocol documentation, but no SyntraKey durable-store crate or production coordinator. The SQLite implementation described below exists only on the open PR #162 stack.

PR #162's reviewed `DurableStore` has:
- one private `Mutex<Connection>` per store handle;
- `open_existing` and separately gated `initialize_new`;
- security-relevant mutation methods that open and commit their own SQLite `IMMEDIATE` transaction;
- evidence-chain verification and schema-v4 full credential-record snapshots;
- no anchor checkpoint metadata/pending-transition coordinator integrated on that branch.

A per-handle mutex does not serialize two independently opened handles or provide a lease across multiple SQLite transactions and external anchor calls. SQLite `BEGIN IMMEDIATE` serializes writers only while a database transaction is held; the protocol expressly forbids holding that transaction open while calling the external anchor.

The candidate's open path configures a writable connection, applies migrations, and then verifies SQLite integrity, the local evidence chain, and credential snapshots before returning a handle. That is useful open-time hardening, but it is not the required non-mutating pre-migration inspection path. An anchored startup must prove the existing store's identity/checkpoint before any migration or writable initialization.

The candidate RP service is also not a production coordinator: its current wire protocol is non-authorizing, and `service::run` is not given a store/coordinator API. Opening the store in `main` does not integrate mutation requests with the anchored protocol.

### 2.3 Independent blockers remain

- PR #162 is still draft and inherits PR #161 and the larger open prerequisite stack.
- The stable RP-service dependency-license gate remains blocked by the inherited MPL-2.0 `webauthn-rs` chain. Do not widen `deny.toml` to force a merge.
- The active MiTAC Alice Key development host has no TPM exposed to Linux. The separate Debian 13 T440p test host has TPM 1.2 observations, but no suitable compound durable anchor has been proven. Its active counter `0x033C55B0` remains untouched.
- No hardware-backed or other durable anchor backend has been selected.

## 3. Required coordinator contract

The Linux-specific writer-lease and non-mutating store-inspection design is detailed in [SyntraKey Writer Lease and Read-Only Store Inspection Design](SYNTRAKEY_WRITER_LEASE_AND_READONLY_INSPECTION_DESIGN.md). Its `flock` choice is provisional pending supported-filesystem and multi-process tests; the WAL-mode read-only inspection strategy is explicitly unverified until it demonstrates zero side effects with the exact bundled SQLite build.

The production coordinator should own the operation lifecycle, not merely expose helper functions that callers can choose to invoke. The following sequence is the target contract; names are descriptive, not an approved public API.

### Phase 0 — acquire an enforceable writer lease

1. Acquire one exclusive store-writer lease before inspection, mutation planning, or opening a writable store.
2. Keep the same lease guard alive through anchor prepare, local candidate commit/readback, anchor commit/readback, local finalization/readback, and the exact-operation success gate.
3. Bind the guard to the canonical store identity and a process-instance owner identity. A stale owner, changed owner, released lease, or fencing-epoch mismatch must prevent further mutation and keep the operation locked.
4. Do not treat a Rust `Mutex`, a per-connection lock, or a SQLite transaction as this whole-lifecycle lease.
5. The lease must be released by the operating system when the process exits or is killed. The lock object must not be replaceable/unlinked while it is held, and all production write entry points must require the coordinator-owned guard.

**Design remains open:** choose and review the concrete OS locking primitive and its file-opening, symlink, inode, permission, crash-release, and platform-compatibility behavior before implementation. The public copyable model token must not be reused as production authority. Production code should use an unforgeable guard with private construction and lifetime ownership.

### Phase 1 — non-mutating store inspection

1. Inspect the existing state directory and database without applying migrations, creating files, switching journal mode, or exposing a writable handle.
2. Verify directory/database identity, ownership, permissions, file type, hard-link/symlink constraints, supported SQLite version, schema version, store ID, current checkpoint metadata, SQLite structural integrity, and the complete evidence chain.
3. Read any local pending-transition marker and operation-result state in the same consistent read snapshot.
4. Read the independent anchor and verify its identity, health, active checkpoint, pending intent, and retained receipt.
5. Reconcile the complete checkpoint tuple. Only exact `OpenNormally` state can admit a new mutation. Recovery actions and mismatches keep the service locked.
6. A required schema migration is itself an anchored transition; do not run it as an incidental side effect of opening the store.

A read-only inspection path must be separate from `open_existing` if that function continues to configure a writable connection or apply migrations.

### Phase 2 — build and retain one exact mutation plan

Before anchor preparation, validate the domain request and derive a typed, canonical plan containing:
- the previous full checkpoint;
- one transaction ID;
- the exact ordered evidence-event batch and canonical encoding/version;
- the predicted next evidence sequence and digest;
- the exact candidate checkpoint, including schema version;
- the digest binding the mutation descriptor and event batch (`batch_digest`);
- the operation/request binding needed by the selected retry contract.

The coordinator retains this complete intent in trusted in-flight state. It must not reconstruct it from caller data after an ambiguous response, and it must never substitute a new transaction ID for an unresolved mutation.

Planning must be deterministic. Any clock sample, event ID, credential-state projection, request digest, or policy input used by the final event batch must be selected and validated before prepare. Commit-time revalidation must reject any state difference from the plan.

### Phase 3 — anchor prepare and readback

1. Call `prepare(expected_active, exact_intent)` while holding the writer lease and with no SQLite write transaction open.
2. Require durable prepare semantics and read back one coherent anchor state.
3. Continue only when readback contains the exact pending intent and the local store still matches the exact previous checkpoint with no candidate marker.
4. If readback proves the active checkpoint is unchanged and no pending intent exists, retry only the same exact intent and transaction ID.
5. A different pending intent, changed identity, altered checkpoint, unavailable/untrusted backend, or ambiguous readback locks the operation.
6. If the response is lost while the original process still owns both the retained exact intent and the lease, use the live-operation resolver modelled by PR #195. After restart, use startup reconciliation instead; do not revive in-memory ceremony state or infer the original caller intent.

### Phase 4 — one local candidate transaction

The store must expose an operation-specific, typed commit path that:
1. starts one SQLite `IMMEDIATE` transaction;
2. re-reads and compares the exact previous metadata/evidence head and relevant domain state;
3. executes exactly the validated domain mutation;
4. appends the complete canonical evidence batch;
5. writes a local pending marker binding transaction ID, previous/candidate checkpoints, protocol/encoding version, and `batch_digest`;
6. verifies the actual evidence head equals the predicted candidate;
7. commits the transaction once.

The marker and domain mutation/evidence batch must be atomic in the same SQLite transaction. The coordinator releases the SQLite transaction before any external anchor call, then performs a fresh readback and integrity/evidence verification. A local marker is recovery metadata, never authorization evidence.

**API constraint:** do not expose the raw SQLite connection, arbitrary SQL, or a generic caller-supplied closure that can bypass evidence coverage. Prefer sealed, operation-specific plan variants and narrow internal transaction methods. All security-relevant mutators—including principal/credential changes, challenge creation/consumption, denials, revocation, migration, and future grant/reservation state—must route through the coordinator or remain unavailable in production.

The existing PR #162 methods each own their own transaction. They cannot be wrapped one by one by an external anchor without changing the API boundary. The integration must provide a single coordinator-owned transaction per planned mutation, not nest independent store transactions.

### Phase 5 — anchor commit and readback

1. Call `commit_pending` for the exact retained transaction ID, with no SQLite transaction open.
2. Read back the anchor and require active checkpoint equality with the exact candidate, no pending transition, and a complete receipt binding the entire original intent.
3. If the response was lost, accept only a readback proving the same complete intent committed. A transaction ID or candidate generation alone is insufficient.
4. A new transition remains prohibited until local finalization and the exact-operation success gate complete.

### Phase 6 — local finalization and success gate

1. In a new SQLite transaction, idempotently set finalized local checkpoint metadata to the exact candidate and clear/close the matching pending marker.
2. Read back local metadata and evidence head; require exact equality with the anchor.
3. Re-run the exact-operation success gate against the complete retained intent and anchor receipt while still holding the writer lease.
4. Only then return store-commit success to the caller. This proves neither human approval nor permission to perform an external side effect; authorization and effect dispatch remain separate gates.
5. Keep the operation locked on any failure. Do not admit another mutation or report a successful result from a partial state.

## 4. SQLite schema and retry contracts

The durable-store integration needs explicit, versioned records for:
- the store/anchor binding and finalized checkpoint tuple;
- the one unresolved local pending transition, including complete intent binding;
- a stable protocol and event-canonicalization version;
- any durable operation-result journal adopted for client-request idempotency.

The anchor's `last_committed` value remains a one-transition recovery receipt, not a permanent history. Anchor-command retry and client-request retry are different contracts.

A request retry after restart or after a later transition has replaced the one-slot receipt requires a separate durable operation-result journal (or equivalent independently authenticated, rollback-protected proof). If implemented, it must bind a stable request key to the exact intent including `batch_digest`, terminal outcome/result reference, and committed checkpoint. Retention, uniqueness, tombstones/key reuse, and backup/restore behavior must be explicit and covered by the anchored evidence contract.

Until that journal exists, the service must limit its retry promise to the in-flight/recovery window. An older request whose result cannot be proved must be reported indeterminate or rejected fail-closed; it must never be silently re-executed. Do not claim exactly-once execution from transaction IDs or the one-slot receipt.

## 5. Startup, crash, and failure semantics

Startup after process death has no live in-memory intent. It must:
- reacquire the exclusive writer lease;
- use a non-mutating inspection path;
- compare anchor and local state using the full checkpoint tuple;
- resume only the exact durable state transitions permitted by the protocol;
- keep anchor-pending plus old local state/no marker in offline-recovery/fail-closed state;
- never auto-abort a pending anchor transition;
- never silently initialize a missing/replaced store or downgrade the anchor to match a backup.

The durable acceptance suite must inject failures at every boundary: before/after prepare, lost prepare response, local transaction begin/mutation/evidence append/commit, local marker readback, lost anchor commit response, anchor receipt mismatch, local finalization begin/commit/readback, lease loss/owner change, process termination/restart, stale backup restore, anchor unavailable/untrusted/replaced, interrupted migration, missing database, stale WAL/SHM, and duplicate client request keys.

Tests must distinguish safe availability loss from safety failure. Fail-closed/offline recovery is acceptable; silently accepting stale or mismatched state is not.

## 6. Implementation order and gates

1. **Preserve and reconcile branch ancestry.** Re-read the current open PR stack and exact bases. Do not merge PR #162 around its PR #161 parent, and do not bypass the larger foundation ancestry.
2. **Keep the provider/license blocker intact.** Resolve the stable RP-service MPL-2.0 dependency path without weakening the approved license policy. Provider selection remains a separate decision.
3. **Define the writer-lease adapter and non-mutating inspection contract.** Review lock acquisition/release, process death, file identity, and every write entry point before opening writable storage.
4. **Refactor the durable store to typed plans and one candidate transaction.** Preserve the current evidence, schema migration, credential snapshot, and no-raw-connection contracts. Add checkpoint metadata and pending marker as explicit schema changes.
5. **Integrate the coordinator with an abstract anchor contract and the in-memory model only.** Prove operation ordering and success gating without hardware I/O. The model is a test oracle, not the production backend.
6. **Add durable SQLite/file-system fault injection.** Validate independent connections, multiple processes, process-kill recovery, WAL/SHM behavior, stale backups, and interrupted migration on supported filesystems.
7. **Design the durable operation-result contract** before promising retries across restart or later commits.
8. **Evaluate a real anchor backend only after steps 1–7.** Re-inventory the actual target read-only and require independent proof of authentication, identity custody, durable atomic state, readback, reset/replacement handling, recovery, and the full acceptance matrix. No TPM/NV/counter operation is authorized by this plan.

## 7. Acceptance criteria

The coordinator/store integration is not complete until:
- every security-relevant write is forced through the lease-owning coordinator;
- the coordinator alone can create/advance the lifecycle state;
- inspection is non-mutating and occurs before migrations/writes;
- exact event-batch prediction matches the committed evidence chain;
- pending marker plus domain mutation/evidence batch are one SQLite transaction;
- anchor prepare/commit/readback and local finalization are idempotently reconcilable;
- lease loss, stale ownership, changed identity, altered readback, or backend unavailability fail closed;
- no new mutation begins before exact-operation success completion;
- restart and real filesystem fault tests match the documented recovery table;
- client-request retry semantics are explicitly bounded or backed by a durable operation-result journal;
- grants, authorization, and external effects remain separate and disabled until their independent gates pass.

**Non-claim:** passing this plan's model or SQLite tests will not alone establish an anti-rollback backend, production authorization, FIDO certification, SOC 2 compliance, independent security review, or production readiness.
