# SyntraKey Writer Lease and Read-Only Store Inspection Design

**Status: DESIGN / PROVISIONAL DECISIONS — NOT IMPLEMENTED.** This document narrows the first real coordinator implementation boundary. The proposed Linux lease and SQLite inspection path require an implementation prototype and adversarial acceptance tests before they can be treated as verified.

**Design baseline:** Guardian protected `main` at `126b930d73fba0d048f939c7193c69cab34d4412` (PR #196).  
**Prior lifecycle model:** PR #195 merged at `1529f599f85a69f8d2807d1fe24ca4c9fee2b44c`.  
**Prior integration plan:** [Coordinator and Durable-Store Integration Plan](SYNTRAKEY_COORDINATOR_DURABLE_STORE_INTEGRATION_PLAN.md).  
**Reviewed SQLite candidate:** PR #162 exact head `4c57d9c7d9ba57f4b8804c8ac5a5eb33dd68006a`, based on PR #161. It remains open/draft and is not a dependency to merge around.

## 1. Decision summary

For the first single-host Linux RP-service implementation, use a **stable lock file plus Linux `flock(2)` exclusive advisory lock** as the process-wide writer-lease primitive. Hold the open file descriptor in a private, non-cloneable Rust RAII guard for the entire coordinator lifecycle.

This is a provisional platform-specific choice, not a portable cross-platform contract. It is suitable only when all security-relevant writers cooperate with the same guard and the store resides on an explicitly supported local filesystem. SQLite WAL itself is not supported on network filesystems; do not claim this lock turns NFS/SMB into a supported store. See the SQLite WAL and Linux `flock(2)` references below.

For startup inspection, use a separate **read-only, no-create SQLite connection** that runs before any writable connection, migration, bootstrap, or state-directory mutation. The inspection connection must not alter the database, WAL, SHM, journal, or lock-file contents. A WAL-mode read-only path using `PRAGMA locking_mode=EXCLUSIVE` before the first database access is a candidate to avoid SHM creation; its exact behavior on the project's bundled SQLite and all supported states must be experimentally verified. If read-only inspection cannot proceed without a write, fail closed; do not silently fall back to an immutable or writable connection.

These two decisions do not supply an external rollback anchor, durable operation-result journal, or authorization boundary.

## 2. Writer lease

### 2.1 Primitive and lifetime

- Use one stable, pre-provisioned per-store lock file, provisionally `.syntrakey.writer.lock`, inside the already validated service-owned state directory. It must exist before RP-service startup or read-only inspection begins.
- Normal coordinator acquisition opens this existing file read/write with close-on-exec and no-follow semantics. It must not use `O_CREAT` or `O_TRUNC`, change permissions, repair the entry, or replace the inode. If the file is absent, return a typed `LeaseProvisioningRequired`/integrity error and fail closed before opening SQLite. Use safe directory-relative path resolution; prefer `openat2(2)` with `RESOLVE_BENEATH | RESOLVE_NO_SYMLINKS | RESOLVE_NO_MAGICLINKS` where available. A component-by-component `openat(2)` walk using directory file descriptors and `O_DIRECTORY | O_NOFOLLOW` is the fallback design; do not fall back to a plain unchecked absolute-path open.
- Verify the opened descriptor with `fstat`: regular file, expected service UID, owner-only permissions, one link, same filesystem/device as the state directory, and the expected stable inode identity. Reject unexpected ownership, type, link count, or permissions; do not silently repair an existing lock file.
- Acquire `flock(fd, LOCK_EX | LOCK_NB)`. A held lock produces a bounded, typed `WriterBusy` result; do not block indefinitely and do not treat a stale PID or old file contents as evidence that the lock is free.
- Keep the descriptor alive until after anchor readback, SQLite finalization/readback, and the exact-operation success gate. The lease guard is dropped only after the coordinator has completed or failed closed.
- Never unlink, rotate, truncate, or replace the lock file during normal shutdown or operation. Its persistent inode is the synchronization object; the kernel lock itself is released when the final reference to the open file description closes.
- Do not implement lock upgrades. The coordinator acquires exclusive ownership before inspection and retains it. No shared-to-exclusive transition is needed.
- The lock file contains no authority-bearing PID, lease timeout, epoch, or mutable owner record. Diagnostic metadata, if ever added, must not be used to decide ownership.

Linux `flock` locks are associated with an open file description: `dup`/forked descriptors share the same lock, independent opens are separate lock attempts, and the lock remains until explicitly unlocked or all descriptors referring to that open file description are closed. The descriptor therefore belongs in a private RAII guard and must not be exposed for arbitrary duplication. `O_CLOEXEC` prevents inheritance across `execve`, but it does not prevent inheritance across `fork`; the service must not fork while holding the guard, and child-process creation must use an exec path that closes inherited descriptors. Tests must prove the release behavior rather than infer it from PID metadata. Reference: [Linux flock(2)](https://man7.org/linux/man-pages/man2/flock.2.html).

### 2.2 Rust ownership boundary

The production guard should have private construction and private fields, approximately:

```rust
pub struct WriterLeaseGuard {
    file: OwnedFd,
    store_identity: StoreIdentity,
    lock_file_identity: FileIdentity,
    // Deliberately no Clone and no public raw-fd accessor.
}
```

This is a contract sketch, not final API. The only constructor is the audited acquisition routine. The guard is not serialized, reconstructed from caller data, or accepted as a copyable owner/epoch token.

The coordinator owns the guard and the writable store handle together. Public mutation entry points should live on the coordinator facade and require its exclusive mutable operation path. Internal store mutation methods should not remain independently callable by unrelated service modules. Do not expose a raw SQLite connection, generic SQL execution, or a generic caller closure that can bypass evidence-event coverage.

The model's `WriterLeaseToken` remains useful for deterministic lifecycle tests but is not production authority. In production, possession of the unforgeable guard is the lease assertion; the OS lock arbitrates cooperating processes. The guard does not protect against a privileged/root actor or code that deliberately ignores the protocol.

### 2.3 Lock-file path and filesystem policy

- The state directory is provisioned and owned by the service UID, with no group/other access, and its ancestors must not be writable by untrusted principals.
- Resolve the state directory from a trusted root directory file descriptor, reject symlinks and mount/path escapes, then operate on fixed child names relative to that directory descriptor.
- Create the lock file only through an explicit service-state provisioning/installation or controlled upgrade step, never as a side effect of normal startup, lease acquisition, or inspection. Under the validated state-directory descriptor, create it atomically with exclusive-create and no-follow semantics (`O_CREAT | O_EXCL | O_NOFOLLOW | O_CLOEXEC`) at mode `0600` subject to a restrictive umask; then verify its type, owner, mode, link count, and device/inode identity. Do not overwrite or chmod an existing entry. Existing deployments must provision it through a controlled maintenance step while the RP-service is stopped. If the runtime finds it missing or invalid, fail closed and require explicit maintenance; do not silently recreate it.
- Keep the file present permanently. A process must never unlink it while another process may hold the old inode: unlink/recreate would produce two independently lockable inodes and split coordination.
- Initially support only filesystems whose locking and SQLite behavior have passed the project's acceptance suite. Reject network filesystems and unknown/unvalidated mount types. SQLite WAL requires all users of a database to be on the same host and does not work over a network filesystem. Linux `flock` behavior over NFS/SMB has additional emulation and mandatory-locking caveats; do not infer support from a successful local unit test. References: [SQLite Write-Ahead Logging](https://www.sqlite.org/wal.html), [Linux flock(2)](https://man7.org/linux/man-pages/man2/flock.2.html).
- The lock is advisory. It only serializes participants that use it. Every service mutation and maintenance entry point must be routed through the coordinator; file permissions and service ownership protect against ordinary unprivileged bypass, not root compromise.

### 2.4 Required lease acceptance tests

1. Two independent processes, independently opening the same lock inode: exactly one obtains `LOCK_EX | LOCK_NB`; the other receives the expected busy result.
2. Two independently constructed store handles in one process are also serialized; a process-local mutex alone is not accepted.
3. A process killed while holding the lock releases it after the kernel closes its final descriptor; a second process can then acquire it.
4. A guard dropped normally releases the lock. A stale lock file with no live holder does not block acquisition.
5. Duplicated/inherited descriptors retain the lock after the original guard is dropped. Confirm this behavior in tests and prohibit fork/descriptor leakage in the service architecture.
6. An exec child does not retain the lock descriptor when close-on-exec is set.
7. Symlinked lock path, symlinked parent, hard-linked lock file, wrong UID, permissive mode, non-regular file, and unexpected device/inode changes all fail closed.
8. A missing or invalid pre-provisioned lock file returns `LeaseProvisioningRequired`/integrity failure before SQLite is opened; normal acquisition does not create entries or change directory metadata.
9. Simulated lock-file unlink/replacement is detected as an administrative integrity failure; production code never performs that operation.
10. Concurrent service start and crash/restart races do not admit two active coordinators.
11. Verify filesystem classification and lock behavior on every supported target filesystem. Network/unknown filesystems are rejected rather than guessed.

## 3. Read-only pre-migration inspection

### 3.1 Required order

1. The stable lock file must already have been provisioned by the separate setup/upgrade path. If it is absent or invalid, return `LeaseProvisioningRequired`/integrity failure before opening SQLite; do not create or repair it during startup.
2. Safely resolve and open the existing state directory without creating or changing it.
3. Acquire the exclusive writer lease by opening the existing lock-file inode and taking `flock(LOCK_EX | LOCK_NB)` before inspecting the database.
4. Inspect database and sidecar file identities/metadata using directory-relative file operations. The database must already exist for normal open; a missing database is not an implicit bootstrap request.
5. Open an SQLite connection with `SQLITE_OPEN_READONLY | SQLITE_OPEN_NO_MUTEX | SQLITE_OPEN_NOFOLLOW` (where the bundled SQLite exposes the no-follow flag). Do not pass `SQLITE_OPEN_CREATE` or `SQLITE_OPEN_READWRITE`.
6. Verify with `sqlite3_db_readonly(db, "main")` that the database is read-only. Set connection-local `PRAGMA query_only=ON` as defense in depth, but do not treat it as the read-only guarantee: SQLite documents that query_only does not prevent every operation such as checkpointing.
7. Before the first database access on a WAL-mode database, evaluate `PRAGMA locking_mode=EXCLUSIVE` on the read-only connection. SQLite documents that setting exclusive locking mode before first WAL access avoids shared-memory wal-index creation; the connection remains exclusive while WAL mode is active. Confirm this works without write access using the exact bundled SQLite build. Do not run `PRAGMA journal_mode=WAL`, `PRAGMA synchronous=FULL`, migrations, checkpoint commands, or any pragma with a write/maintenance effect during inspection.
8. Read the existing SQLite version, journal mode, schema version, store identity, schema migration checksums, pending marker, finalized checkpoint, operation-result records (if later implemented), and evidence/snapshot state. Run `PRAGMA integrity_check`, `PRAGMA foreign_key_check`, and deterministic evidence/snapshot verification using SELECT-only code.
9. Return an immutable `ObservedStoreState` value with the full checkpoint tuple and explicit limitations. It is not itself trusted freshness proof; compare it against the independently authenticated anchor while the same writer lease remains held.
10. Do not return a writable `DurableStore` handle until the anchor/protocol layer has approved the exact next action. If migration is required, migration must be an anchored transition; normal startup inspection cannot run it.
11. Close the inspection connection without changing any database/WAL/SHM/journal/lock-file contents, file or directory entries, inode identity, ownership, permissions, link count, size, modification time, or status-change time.



Strict timestamp neutrality includes access time (`atime`), not only database contents or modification time. Ordinary read-only opens may still update atime depending on mount policy (for example, `relatime` or `strictatime`). To satisfy the no-atime-change requirement, the state directory and all SQLite sidecars must be on a verified `noatime` mount, or every relevant lock-file and SQLite VFS open must use a tested `O_NOATIME` path with the exact service UID and bundled SQLite build. The standard `SQLITE_OPEN_READONLY` flag alone is not evidence of atime neutrality. Do not attempt to restore timestamps after inspection; if the atime-preserving path is unavailable or cannot be verified, return `InspectionUnavailable` rather than silently weakening the non-mutation guarantee.

SQLite's WAL documentation says a read-only WAL database can be opened when the `-wal` and `-shm` sidecars already exist and are readable, when SQLite can create them in a writable directory, or when the immutable URI option is used. The latter two conditions are not automatically acceptable for a non-mutating inspection: directory creation is a write, while immutable disables normal locking/change detection and carries a stronger immutability assumption. The documented exclusive-locking-mode path is a candidate because SQLite also documents WAL operation without shared memory when EXCLUSIVE mode is set before first WAL access. Its interaction with a read-only connection must be proven by tests; if it fails, inspection returns a specific fail-closed state instead of enabling writes or silently switching to immutable mode. References: [SQLite WAL, Read-Only Databases and WAL Without Shared Memory](https://www.sqlite.org/wal.html), [SQLite open_v2 flags](https://www.sqlite.org/c3ref/open.html).

### 3.2 Inspection result and error semantics

The inspection API should distinguish at least:
- `ExistingStore(ObservedStoreState)` — all read-only structural and internal checks passed.
- `MissingStore` — database does not exist; only an explicit bootstrap procedure may handle this.
- `MigrationRequired { from, to }` — inspection was successful but schema migration is pending; no migration was applied.
- `PendingRecovery(RecoveryObservation)` — pending or inconsistent state was observed; no automatic abort or repair.
- `AnchorComparisonRequired` — local internal checks passed but freshness/identity remains unproven until external comparison.
- `InspectionUnavailable` — lock busy, unsupported filesystem, unsupported SQLite/WAL state, inaccessible sidecars, or other infrastructure failure.
- `IntegrityFailure(Evidence)` — malformed schema, failed SQLite integrity/foreign-key check, bad migration checksum, chain/snapshot mismatch, or invalid checkpoint metadata.

Errors must not return a usable writable handle. Do not collapse missing, recovery-required, untrusted, and unavailable into one message in the internal typed API. External logs must remain bounded and must not echo credential material or database contents.

### 3.3 What inspection cannot establish

- A valid unkeyed local evidence chain does not establish freshness or resist restoring an older internally consistent database.
- A complete credential snapshot only detects a row changed without a corresponding snapshot; an actor able to rewrite the database and unkeyed chain can rebuild both.
- A filesystem metadata check does not prove power-loss durability, controller behavior, or safe backup/restore.
- A writer lease serializes cooperating local processes; it does not create an independent anti-rollback anchor, authenticate a principal, authorize a request, or protect against a privileged actor.
- A successful SQLite `integrity_check` is structural consistency evidence, not rollback protection.

## 4. Review of current PR #162 candidate boundary

The reviewed PR #162 exact head `4c57d9c7d9ba57f4b8804c8ac5a5eb33dd68006a` is not ready to be wired directly into this coordinator:

- `DurableStore` owns a private `Mutex<Connection>`, which serializes access to that one connection only. It is not a cross-handle or process-wide writer lease.
- Public mutation methods each begin and commit their own SQLite transaction. A caller cannot surround those methods with the external prepare/local candidate/anchor commit/finalize lifecycle without refactoring their transaction ownership.
- `open_internal` opens with read/write flags, configures SQLite, applies migrations, constructs the store, then runs integrity/evidence/credential-snapshot verification. This is not a non-mutating pre-migration inspection path.
- The candidate contains no integrated external anchor checkpoint/pending-marker coordinator. The current RP-service main merely opens the store before starting a non-authorizing service.
- The PR is still a draft on PR #161 and its stable RP-service MPL-2.0 dependency gate remains blocked. Do not merge it around its parent or expand the license allowlist to force acceptance.

The integration should be designed in the durable-store/coordinator ownership boundary, not as an external wrapper around the candidate's current public mutation methods.

## 5. Implementation slices

1. Add a controlled state-provisioning path that atomically creates and verifies the stable lock file during installation or an explicit stopped-service upgrade. Separately add a Linux-only `writer-lease` runtime module whose non-cloneable RAII guard only opens the pre-existing inode and never creates, repairs, or replaces it. Keep both paths private until their semantics and file-system tests pass.
2. Add multi-process tests for acquisition, contention, release on process death, descriptor inheritance, and lock-file tampering. Run them only in temporary directories; no TPM or hardware operations.
3. Add a read-only inspection connection path with `READONLY`, no-create/no-follow flags and the verified WAL locking strategy. Test that a filesystem snapshot of the database, `-wal`, `-shm`, journal, and state directory is unchanged after success and failure.
4. Test inspection against: missing database; clean WAL database with no sidecars; WAL with retained sidecars; uncheckpointed committed WAL; interrupted/crashed writer state; corruption; schema v1/v2/v3/v4; migration needed; malformed sidecars; symlink/hardlink replacement races; and lock contention.
5. Return only an immutable observed snapshot. Keep migration, bootstrap, and writable open behind explicit coordinator decisions.
6. Refactor store mutations into typed, operation-specific candidate transactions owned by the coordinator. The domain mutation, canonical evidence events, and local pending marker must commit in one SQLite transaction.
7. Only then add anchor prepare/commit/readback and local finalization. Keep external anchor selection and hardware adapter work later.

## 6. Acceptance gate before implementation is called verified

The lease and inspection design is not implementation-complete until:
- every writer entry point requires coordinator ownership;
- two separate processes cannot concurrently acquire the same store lease;
- process termination releases the lease without PID-based stale-lock cleanup;
- the lock inode cannot be swapped through the supported threat model;
- all supported filesystems are enumerated and tested;
- read-only inspection returns a correct consistent view of database plus committed WAL state;
- no database, WAL, SHM, journal, or lock-file content changes; no file/directory entry, inode identity, owner, mode, link count, size, atime, mtime, or ctime changes during inspection, with the atime-preserving mount/VFS strategy explicitly verified;
- migrations/bootstrap do not execute during inspection;
- failure, corruption, busy, recovery-required, and missing-store states are distinct and fail closed;
- process-kill and restart tests cover every lock and inspection boundary.

**Non-claim:** this design does not implement or select a rollback-anchor backend, establish production rollback resistance, enable authorization or external effects, certify WebAuthn, or satisfy SOC 2/independent security review.

## References

- Linux `flock(2)`: https://man7.org/linux/man-pages/man2/flock.2.html
- Linux `openat2(2)`: https://man7.org/linux/man-pages/man2/openat2.2.html
- SQLite WAL: https://www.sqlite.org/wal.html
- SQLite connection open flags: https://www.sqlite.org/c3ref/open.html
- SQLite PRAGMA semantics: https://www.sqlite.org/pragma.html
