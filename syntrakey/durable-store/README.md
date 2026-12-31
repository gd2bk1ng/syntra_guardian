# SyntraKey durable store

This package is the isolated, single-host SQLite persistence foundation for SyntraKey.

## Compatibility

- Rust minimum: 1.89.
- SQLite binding: rusqlite 0.44.0 with the bundled feature.
- SQLite minimum checked at startup: 3.55.0.
- Guardian core remains Rust 1.88 and must not depend on this package.
- The durable RP service is a separate Rust 1.89+ executable and is not yet wired to this crate.

## Current scope

- Owns one private SQLite connection and serializes access.
- Requires a pre-provisioned state directory owned by the effective service UID with no group/other permissions.
- Separates explicit `initialize_new` bootstrap from `open_existing`; normal RP-service startup uses `open_existing` and fails closed if the database is absent.
- `initialize_new` requires a completely empty state directory and refuses to overwrite any existing database or unexpected contents. It is a bootstrap API, not a service-startup fallback; its caller must establish the independent trust/anti-rollback anchor first.
- Rejects a database symlink, non-regular file, unexpected owner, or group/other file permissions.
- Verifies WAL mode, synchronous=FULL, foreign keys, and trusted_schema=OFF.
- Refuses to return a usable store until SQLite integrity, the complete local evidence chain, and complete credential-record snapshots have been verified on every open/initialization. The domain-separated snapshot binds credential/principal identity, credential-ID digest, public key, sign counter, backup-eligibility and backup-state flags, state version, revocation timestamp, creation timestamp, and optional opaque provider state. Registration, successful authentication, and credential revocation append the snapshot in the same transaction as the state mutation. This detects a changed credential row when its snapshot is left unchanged, but does not resist a database writer who can rewrite the row, snapshot, and unkeyed chain together.
- Applies checksummed, transactional schema migrations v1 through v4. Migration v4 adds a no-delete credential guard and backfills one complete record snapshot for every legacy credential, including legacy rows whose opaque provider-state field is null.
- Provides narrow typed principal/credential registration and server-bound authentication-challenge creation.
- Commits a cryptographically verified authentication result in one IMMEDIATE transaction: conditional challenge consumption, credential state/counter/version update on allow, allow/deny event insertion, complete credential-record snapshot insertion on allow, and append-only evidence-chain insertion.
- Records verified-but-policy-denied assertions as one-shot denials without mutating credential state.
- Enforces trust-epoch advancement on principal/credential revocation and prevents grants from referencing denial events.
- Exposes integrity inspection, but no raw connection or arbitrary SQL.

## Explicit limitations

This is not yet a production authorization store. The authentication commit does not issue grants or authorize operations. The crate is connected to the non-authorizing RP-service startup path for existing-store inspection only. It is not connected to browser ingress, an approval UI, Guardian's agent channel, or any side-effect adapter. No bootstrap utility currently calls `initialize_new`. Approval evidence, grant issuance/revocation, operation reservations, full evidence-chain verification against an independent anchor, backup/restore, anti-rollback anchoring, and external trust anchoring remain separate gates.

A successful SQLite integrity check and the unkeyed evidence/snapshot checks do not prove freshness or anti-rollback. Migration v4's first snapshot for a pre-v4 credential is a baseline of the state present at migration time; it does not retroactively prove that the legacy BLOB was authentic before upgrade. Existing credentials should be validated through an independently trusted process before being treated as trusted after migration when tampering is plausible. A database writer able to replace the full database and recompute its unkeyed chain remains outside this protection. WAL/FULL settings do not by themselves prove power-loss durability on every filesystem or storage device. Supported filesystem validation and crash/power-loss testing remain separate gates.

## Linux writer-lease prototype (not integrated)

The private `src/writer_lease.rs` module is an isolated prototype for the first
process-wide writer-lease slice. It is not used by `DurableStore`, the RP service,
or a production coordinator.

- It opens each path component relative to the previously validated
  directory descriptor, preferring `openat2` with beneath/no-symlink resolution
  and using a component-by-component `openat` fallback only when the syscall is
  unavailable. The trusted-root descriptor and every traversed directory must
  be owned by root or the effective service UID and must not be group/other
  writable. The final state directory must still be service-owned mode `0700`.
  Writable or differently owned ancestors fail closed, preventing an
  untrusted principal from replacing a path component after validation.
- A separate provisioning function creates `.syntrakey.writer.lock` with
  exclusive-create semantics. It never modifies an existing entry and syncs the
  created file and containing directory.
- Runtime acquisition never creates, truncates, chmods, repairs, or replaces the
  lock file. It requires the existing regular-file inode to have the expected
  owner, exact private mode, one link, zero length, and the same device as the
  state directory. It opens with `O_NOATIME` and takes a nonblocking exclusive
  `flock`. This checks/preserves atime for the lock-file inode only; it does
  not prove that pathname lookup leaves the containing directory's atime
  unchanged, and it makes no claim about SQLite files or sidecars.
- The non-cloneable guard owns the only descriptor and releases the lock when
  dropped. A process must not fork while a guard is alive; `CLOEXEC` prevents
  inheritance across exec but does not change fork semantics.
- Linux-only tests cover provisioning, non-replacement, same-process and
  cross-process contention, process-death release, path/file tampering, and
  lock-file timestamp stability.

The caller-supplied root descriptor is a trust boundary and must already refer
to a trusted directory. This prototype does not classify or allowlist local
filesystems, test behavior across filesystem types, validate mount flags, or
prove that the containing filesystem provides the required lock semantics.
Its tests use temporary directories on the CI runner filesystem only. It also
does not yet integrate the guard into the SQLite open path or enforce
whole-coordinator ownership. Do not use it in production until supported
filesystem policy and cross-process behavior are explicitly enumerated and
tested, and whole-coordinator integration is complete. This is not a
production readiness or rollback-resistance claim.

## Linux read-only SQLite inspection prototype (not integrated)

The private `src/read_only_inspection.rs` module is an isolated experiment.
It is not used by `DurableStore::open_existing`, RP-service startup, or a
production coordinator.

- It requires the matching writer-lease guard. It resolves the retained
  state-directory descriptor through `/proc/self/fd` and verifies the
  resolved path's device, inode, owner, and mode against the descriptor before
  and after inspection. The path is used only to identify the store's mount;
  SQLite never opens the original database path. Every traversed ancestor was
  already checked as root/service-owned and not group/other-writable when the
  state-directory descriptor was opened.
- It requires the active store mount to explicitly report `noatime` in
  `/proc/self/mountinfo`; unknown, missing, or ambiguous mount information
  fails closed. Source database/WAL/SHM/lock reads use descriptor-relative
  `openat` with `O_NOFOLLOW | O_NOATIME | O_NONBLOCK`.
- It copies only the main database and WAL (when present) into a uniquely
  named, private mode-`0700` workspace on a verified `tmpfs` mount at
  `/dev/shm`. The combined copy is bounded to 256 MiB. On ordinary return and
  unwinding paths, cleanup is explicit and required; a cleanup failure makes
  inspection fail closed, with `Drop` providing a final best-effort fallback.
  The copy operation verifies each source file's identity and SHA-256 against
  the pre-inspection snapshot. The original SHM file is not copied; SQLite
  rebuilds its transient WAL index in the private workspace, where WAL-index
  and temporary-sidecar writes cannot affect the source store.
- SQLite opens only the private snapshot with
  `SQLITE_OPEN_READ_ONLY | SQLITE_OPEN_NO_MUTEX | SQLITE_OPEN_NOFOLLOW`.
  It verifies `sqlite3_db_readonly` and sets `query_only` as defense in depth.
  It does not use `immutable=1` or force exclusive locking: the bundled SQLite
  read-only connection returned a disk-I/O failure when switching an existing
  WAL database to exclusive locking. Normal SQLite WAL coordination now occurs
  only against the private tmpfs snapshot.
- It runs read-only schema, migration-version, integrity, and foreign-key
  observations. It does not run migrations, bootstrap, checkpoint, or change
  journal/synchronous settings.
- It hashes the database, WAL, SHM, and lock file before/after, and checks file
  and directory identity, owner, mode, link count, size, atime, mtime, and
  ctime. A rollback journal causes an explicit recovery-required failure.
  Any persistent source-file or metadata change fails closed.

The tmpfs snapshot path must pass the bundled-SQLite CI tests for a clean
checkpointed database, uncheckpointed/crash-left WAL, valid/invalid sidecars,
crash recovery, corruption, and lock contention. The CI tests bypass only the
production noatime-mount gate; source copies still use `O_NOATIME` and assert
exact source metadata preservation. The production entry point remains
unavailable on non-`noatime` mounts, where `/dev/shm` is not a verified
`tmpfs`, or where the 256 MiB snapshot bound/tmpfs capacity is insufficient.
Abrupt termination (for example, forced process kill or power loss) can bypass
Rust cleanup and leave a stale private directory in tmpfs. A production
integrator must provide a safe, race-resistant stale-workspace cleanup policy
that distinguishes active inspections from abandoned snapshots. Tmpfs pages
may also be swapped by the host; production requires an explicit encrypted-
swap/no-swap confidentiality policy. Neither requirement is implemented here.
The module is not integrated with the full evidence/anchor comparison, and
its observations do not establish rollback resistance. Do not use it in
production.

## Build

Run from this directory:

    cargo +1.89.0 fmt -- --check
    cargo +1.89.0 check --all-targets --locked
    cargo +1.89.0 test --all-targets --locked
    cargo +1.89.0 clippy --all-targets --all-features --locked -- -D warnings
