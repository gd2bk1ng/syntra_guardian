# Phase B Backup, Restore, and Anti-Rollback Protocol Refinement

**Status:** PROPOSED / DESIGN ONLY — not implemented or approved for production use.
**Date:** 2026-12-23
**Scope:** Refines §12 of `PHASE_B_AUTH_INGRESS_DURABLE_CONSUMPTION_PLAN.md` for the isolated Slice C SQLite store. It does not add backup, restore, encryption, signing, an anchor service, credentials, or a production recovery path.

## 1. Existing contract and critical distinction

The parent Phase B plan already requires a consistent backup, verification against an independent anti-rollback anchor, and a blocked offline rebootstrap when no independent anchor exists. This document makes the operational boundaries and failure states more explicit.

Three properties must remain separate:

1. **Crash consistency:** a committed database transaction can be recovered after supported process/OS failures.
2. **Backup consistency:** the backup is a coherent SQLite database snapshot with its metadata and required key references.
3. **Freshness / anti-rollback:** the snapshot is not older than the latest trusted authorization, revocation, replay-consumption, and evidence state.

`quick_check`, foreign-key validation, and an internally valid evidence hash chain prove neither backup freshness nor anti-rollback. The present evidence chain is unkeyed, and its head is stored in the same database. An actor able to rewrite the database can rewrite the chain and head together.

## 2. Backup creation protocol

### 2.1 Snapshot mechanism

- Do not copy only `guardian-auth.sqlite3` while the live store is in WAL mode. Committed pages may be represented in SQLite's WAL state; an external byte copy of the main database file is not the approved live-backup procedure.
- Use SQLite's Online Backup API to copy the logical database into a new destination database. SQLite documents that the completed API sequence produces a snapshot of the source database; it reads the source in bounded page steps so other source connections can continue operating between read locks ([SQLite Online Backup API](https://www.sqlite.org/backup.html)).
- The pinned `rusqlite 0.41.0` backup feature is now enabled only in the isolated `phase-b-store` package for a bounded snapshot experiment. The root Guardian reviewer manifest, root lockfile, and Rust 1.88 MSRV remain unchanged. The API uses distinct source and destination `Connection`s and bounded page steps ([rusqlite 0.41.0 backup module](https://docs.rs/rusqlite/0.41.0/rusqlite/backup/index.html)).
- The experiment deliberately holds the existing `Store` connection mutex during the snapshot, integrity checks, and file publication. This serializes operations through that `Store` instance. It is a correctness-first prototype, not the production concurrency design.
- A production service implementation still requires a separately opened, hardened source connection and explicit service-level backup coordination so normal store operations are not blocked for the full snapshot. Its concurrency and failure model require separate review.
- Bound backup page size, busy/locked retry count or total elapsed time, and cancellation. Failure to finish within the configured budget discards the temporary snapshot and returns a sanitized failure; it must not publish a partial backup or block indefinitely.

### 2.2 Staging, verification, and publication

1. Allocate a fresh, unpredictable backup ID and a private staging directory/file. Create with owner-only permissions; never reuse a partially written destination.
2. Run the SQLite Online Backup API into the staging database. Do not copy `-wal`, `-shm`, or `-journal` sidecars as independent backup files.
3. Close the destination connection. Flush the staged database file and its containing directory using the platform's documented durability operations.
4. Reopen the staged database through a dedicated read-only verifier. Validate SQLite application ID, supported schema version, `quick_check`, foreign-key constraints, metadata invariants, evidence sequence/head, and the complete evidence chain. Check required key identifiers against separately protected key inventory; do not store private keys in the database or plain manifest.
5. Compute a domain-separated SHA-256 digest over the completed backup file. The digest is content identity, not authenticity by itself.
6. Create a canonical manifest containing at least: manifest version, service identity, backup ID, database file digest/size, SQLite application ID/schema version, store generation, trust epoch, evidence sequence/head digest, source software/schema build identity, key identifiers needed for recovery, creation time, and the external anchor checkpoint ID/generation.
7. Obtain an authenticated signature/receipt for the manifest from the independently protected backup/anchor service. The database-local hash chain or a signing key stored beside the database is not sufficient.
8. Publish only after all prior steps succeed. Write the final manifest and data using temporary names followed by same-filesystem atomic rename and parent-directory flush. Preserve older valid backups; never overwrite the last known-good backup in place.
9. Encrypt the backup at rest using a key protected outside the database and backup file. Key backup/rotation/recovery must be a separate reviewed procedure. A manifest may name required key IDs but must not contain private key material.

If the backup store, encryption key, manifest signer, or external anchor is unavailable, the backup must be clearly labelled unanchored/unverified and must not be presented as a rollback-resistant recovery point. The operator policy must decide whether an unanchored backup is retained for forensic/data-recovery purposes; it cannot be used to resume authorization.

## 3. Independent anchor contract

### 3.1 Required separation

The anchor must live outside the database's rollback domain. Acceptable candidates require a separate B0 decision and evidence, such as a hardware-backed monotonic service or a separately protected service that maintains authenticated compare-and-set state. Merely storing a second file, signing key, or manifest beside the SQLite database does not provide rollback resistance.

The anchor record should bind at least:

- stable service identity and anchor format version;
- monotonic generation and trust epoch;
- SQLite application/schema version;
- last committed authorization/evidence sequence and evidence-head digest;
- checkpoint/transaction identifier;
- relevant key identifiers and policy/version identifiers;
- authentication/signature metadata and creation time.

The anchor must enforce monotonic compare-and-set semantics and authenticate its responses. A clock timestamp alone is not a monotonic counter. The current database's `trust_epoch` and unkeyed head are not independent anchors.

### 3.2 Commit ordering is an unresolved design gate

SQLite and an external anchor cannot be assumed to participate in one atomic transaction. A simple “commit database, then write anchor” sequence leaves a crash window: the database may contain a committed revocation/consumption that the anchor has not recorded. A “write anchor, then commit database” sequence can leave the anchor ahead if the SQLite transaction fails.

Before implementation, choose and test an explicit protocol. At minimum, the anchor API must expose idempotent, authenticated state transitions equivalent to:

- `read_current`;
- `prepare(expected_previous, proposed_next, transaction_id)` using monotonic compare-and-set;
- `commit(transaction_id)`;
- `read_transaction(transaction_id)` for crash reconciliation;
- an explicitly authorized recovery/rebootstrap operation that never silently decreases the monotonic generation.

The local database must persist the exact anchor transaction ID and proposed generation alongside the corresponding committed state. The service remains in `ANCHOR_PENDING` / recovery-blocked mode until both stores agree.

**No automatic abort on ambiguous recovery:** if the external anchor reports a pending transition but the database contains the previous checkpoint, the system cannot infer from the old database alone whether SQLite never committed or whether a stale backup was restored. Do not silently clear the pending anchor. Require an independently justified idempotent replay or a documented recovery ceremony. If the backend cannot support safe reconciliation, the anchor design is not ready for implementation.

The anchor cadence is also a policy decision. Periodic checkpoints leave a corresponding rollback window; they cannot support a claim of strict anti-rollback for unanchored authorization/revocation updates. The intended high-assurance profile should anchor every replay/revocation-critical transaction or explicitly document a bounded rollback exposure and block use after unanchored state changes.

## 4. Restore protocol

1. Stop/fence every writer, coordinator, and adapter. Disable new authorization and external effects. No process may retain an open connection to the active database.
2. Read the independent anchor and verify the backup manifest signature, service identity, backup ID, file digest, schema compatibility, required key IDs, trust epoch, generation, evidence sequence/head, and anchor checkpoint.
3. Copy/decrypt the backup into a new private staging directory. Verify the file digest before opening it; then perform database and evidence checks on the staged copy.
4. Compare the staged checkpoint with the latest anchor. A snapshot behind the committed anchor is a stale backup and **must be rejected** for ordinary restore. Do not treat a valid local hash chain as proof of freshness.
5. If the source is stale, keep the service blocked. Recovery requires the separately authorized offline rebootstrap path: explicit operator authorization, new trust epoch/generation, invalidation of old challenges/grants/replay state and credential trust as required by the reviewed ceremony, key rotation, fresh maintainer enrollment/approval, and a durable external recovery record. A rebootstrap must advance—not decrement—the independent anchor. If any step cannot be proven, remain blocked.
6. Only after staging and anchor checks pass, stop all old connections and atomically switch the database file/directory using same-filesystem rename under the private state directory. Quarantine the prior database for controlled forensics; never merge its WAL/SHM/journal sidecars into the restored database. The exact replacement sequence and stale-sidecar cleanup need platform tests.
7. Reopen via the normal hardened `Store::open` path. Verify application/schema version, SQLite integrity, foreign keys, trust epoch, evidence chain, anchor state, file ownership/modes, and absence of unsafe sidecars.
8. Complete the anchor recovery/commit transition and append a restore/recovery event bound to the backup digest and prior anchor checkpoint. Service admission remains disabled until the external anchor and reopened database agree exactly.
9. Record the restore operator, authenticated authorization, source backup ID/digest, old/new generations and trust epochs, invalidated state, key-rotation identifiers, and verification results. Never place credentials or private key material in the record.

## 5. Fail-closed state matrix

| Observed state | Required action |
|---|---|
| Backup creation incomplete or SQLite API fails | Discard staging file; keep existing published backups; no active-store change. |
| Backup database passes integrity but has no authenticated manifest/anchor receipt | May retain only as explicitly unanchored recovery/forensic data; cannot resume authorization. |
| Backup digest, signature, service identity, schema, key IDs, or evidence chain mismatch | Reject backup; quarantine; no active-store replacement. |
| Backup checkpoint exactly matches latest committed anchor | Eligible for staged restore, subject to all other checks. |
| Backup is older than anchor | Reject ordinary restore; require offline rebootstrap and a new anchor generation. |
| Database is ahead of anchor or anchor transaction is pending/ambiguous | Block service; reconcile using the exact external transaction record or operator recovery. Never auto-advance/rollback based only on the database file. |
| Anchor is ahead of database | Treat as stale/ambiguous restore or incomplete transaction; block until the pending transition is reconciled. |
| Anchor unavailable or unverifiable | No rollback-resistant restore and no authorization resume. |
| Restore crashes before activation | Keep staged/quarantined files; service remains fenced; repeat verification idempotently. |
| Restore crashes after database switch but before anchor completion | Service remains blocked; reconcile exact restore transaction; no fallback to in-memory or prior authorization state. |

## 6. Required adversarial and recovery tests

- Consistent backup while another connection/process writes: snapshot sequence, metadata head, and event set must describe one valid point-in-time state; the live writer continues without an unbounded lock.
- Backup progress handles busy/locked conditions within a configured budget; timeout/error never publishes a partial snapshot.
- Missing WAL/SHM copy, corrupted backup bytes, truncated backup, invalid application ID/schema, foreign-key violation, altered evidence row/head, wrong file digest, bad manifest signature, wrong service ID, missing key reference, and expired/invalid anchor receipt all reject before active-store replacement.
- Destination path symlink, unsafe permissions, path traversal, pre-existing backup file, failed fsync, failed rename, and insufficient destination storage leave the previous published backup intact.
- Restore of exact anchor-matching snapshot succeeds; stale valid snapshot is rejected; restored database plus sidecars do not accept old challenges/grants/replay IDs.
- Anchor tests cover lower/equal/higher generation, sequence/head mismatch, altered transaction ID, replayed prepare/commit, wrong service identity, anchor unavailable, pending transaction after process crash at each step, database ahead/behind anchor, and idempotent recovery.
- Rebootstrap tests prove a stale backup cannot resume with old grants/challenges/credentials, old keys do not authorize, new trust epoch/generation increases, and fresh maintainer approval is required.
- Crash injection around stage write, DB flush, manifest write/sign, publication rename, restore switch, anchor prepare/commit, restore event, and service unlock; every ambiguous state remains blocked until reconciliation.
- Independent reviewer verifies the threat model, key custody, anchor availability/failure behavior, rollback exposure/RPO, filesystem durability assumptions, and operator procedures before production acceptance.

## 7. Implementation gates and current status

1. Select and evidence the independent anchor backend and its monotonic/failure semantics (B0 / host platform decision).
2. Review the anchor/database transaction protocol and pending-state reconciliation, including exact crash matrix.
3. Approve key custody and encryption design, key-loss procedure, backup destination and retention policy.
4. The isolated package currently enables `rusqlite`'s `backup` feature for the snapshot experiment. Review its bounded progress behavior, filesystem staging, integrity checks, and serialized-operation limitation before service integration.
5. Implement backup/manifest publication separately from restore; verify integrity and signatures before publication.
6. Implement staged restore and anchor reconciliation; test stale snapshot rejection and rebootstrap.
7. Complete independent adversarial review and operator recovery drills before any service integration or authorization resume.

**Current state:** the isolated package has a bounded SQLite Online Backup API snapshot-copy experiment with local tests. It does not implement a backup manifest, encryption, signature, external anchor, freshness authentication, restore, or anti-rollback. It is not integrated with the service and does not authorize credential/grant/challenge/reservation/replay-state restoration. The production backup/restore/anchor protocol remains NOT IMPLEMENTED / UNVERIFIED.

## References

- [SQLite Online Backup API](https://www.sqlite.org/backup.html) — source/destination snapshot semantics and online page-copy behavior.
- [rusqlite 0.41.0 backup module](https://docs.rs/rusqlite/0.41.0/rusqlite/backup/index.html) — optional `backup` feature, two-connection requirement, page-stepped backup, and `run_to_completion`.
