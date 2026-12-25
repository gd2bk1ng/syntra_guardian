# SyntraKey Slice C — Durable SQLite Store Implementation Plan

Status: **DRAFT — implementation plan only; no SQLite runtime code or authorization path is enabled**

Parent architecture: `docs/PHASE_B_AUTH_INGRESS_DURABLE_CONSUMPTION_PLAN.md`  
Credential-state amendment: PR #124  
Challenge primitive: PR #123 (stacked on PR #119)

## 1. Objective and strict scope

Implement the persistence foundation required for SyntraKey's single-host coordinator. Slice C is limited to:

- A dedicated, service-owned SQLite database and schema versioning.
- Explicit, reviewable migrations.
- A narrow Rust storage interface for principals, authenticator credential state, pending challenges, authorization events, grants, reservations, evidence events, and store metadata.
- Database-enforced uniqueness, foreign keys, and state-transition constraints.
- A single transaction boundary capable of atomically updating challenge consumption, credential state, authorization event, grant, and evidence.
- Startup integrity checks and deterministic tests for transaction rollback, uniqueness, restart, and injected storage failures.

**Not in scope:** WebAuthn HTTP ingress, browser handling, authenticator verification, enrollment/recovery UX, approval UI, capability use, real host task execution, GitHub/filesystem/network adapters, autonomous approvals, production grant issuance, multi-host coordination, backup anti-rollback implementation, or deployment enablement.

The store must not be wired into the Guardian read-only review CLI or any existing side-effect path. No caller may receive a usable grant handle from Slice C.

## 2. Dependency and driver selection gate

The implementation must use a synchronous SQLite API behind a small internal abstraction; no async runtime is required for the single host coordinator.

**Compatibility finding (2026-12-25):** upstream `rusqlite` 0.44.0 declares Rust 1.89.0 as its minimum and bundles SQLite 3.55.0; 0.43.0 also declares Rust 1.89.0. The current `libsqlite3-sys` 0.41.0 package declares Rust 1.88.0, but that lower-level FFI package is not itself a safe high-level connection API. Therefore, do not add `rusqlite 0.44` to the Guardian root crate while its MSRV remains 1.88. The current documentation confirms that bundled SQLite avoids relying on an older system library, but compilation time rises because SQLite C sources are built locally. 

This creates an explicit driver/MSRV decision gate for Slice C:

1. Preserve Guardian core at Rust 1.88 and isolate the RP/durable-store service as a separate executable with a Rust 1.89 toolchain, communicating only through the already designed local IPC boundary; or
2. Identify and verify a maintained safe SQLite wrapper that supports Rust 1.88 while bundling a sufficiently current SQLite release and passes the repository's license/security policy.

Do not silently raise the whole repository MSRV, weaken the SQLite version, add handwritten unsafe FFI, or create a second database backend to bypass this decision. Record the selected option and its impact on the existing Rust 1.88/OpenSSL 3 versus Rust 1.89+/RustCrypto backend selection before writing runtime storage code. The decision remains **OPEN**; no dependency has been added.

Before adding a dependency, compare the current maintained `rusqlite` release and its `libsqlite3-sys` configuration against:

- Rust 1.88 MSRV and the repository's exact toolchain matrix.
- Third-party license policy and transitive dependency graph.
- Whether SQLite is bundled or dynamically linked to the supported Debian system library.
- The SQLite version and compile/runtime behavior on Debian 13.
- Build time, binary size, memory use, and reproducibility on the fanless 8 GB target.

Preferred initial posture: a pinned, audited SQLite binding and deterministic SQLite version. If bundled SQLite materially increases build/resource cost, evaluate system linking only with an explicit minimum SQLite version check at startup and a supported package baseline. Do not silently accept an arbitrary host SQLite version. Record the chosen feature flags and lockfile in the implementation PR; do not guess dependency versions in this plan.

The coordinator owns one bounded connection pool (or a single serialized writer connection plus bounded readers). SQLite remains single-host only. Network filesystems are rejected.

## 3. Database file and connection invariants

- Open only beneath a dedicated service-owned state directory; reject symlinked path components and unexpected file types.
- Directory and database must have restrictive ownership and permissions. Do not follow symlinks. Verify file identity across safe open/initialization operations.
- Set and verify foreign-key enforcement on every connection.
- Set WAL mode and a durability setting equivalent to `synchronous=FULL`; verify effective values rather than assuming a pragma succeeded.
- Use a bounded busy timeout. A busy/locked timeout is an error and never a reason to skip a transaction or retry issuance blindly.
- Use an immediate write transaction for every state-changing operation that needs serialization.
- Keep read and write connection counts bounded; no unbounded per-request connection spawning.
- Reject unsupported filesystem, VFS, journal, locking, or durability conditions. Do not claim protection if the storage stack does not honor flush semantics.
- Ensure WAL, shared-memory, journal, temporary, and backup files inherit the intended directory permissions.
- Do not copy the main database file while WAL is active. Backup must use SQLite's online backup API or another SQLite-consistent procedure.
- Do not enable authorization merely because the database opens successfully.

## 4. Schema and migration rules

Implement schema version 1 using explicit SQL migration files embedded in or shipped with the crate. Migrations are ordered, checksummed, and applied transactionally. A migration checksum mismatch, unknown future schema version, missing required table/index/trigger, or failed integrity check blocks the store from entering a writable/ready state.

Required logical tables:

| Table | Minimum required state |
|---|---|
| `principals` | Stable ID, active/revoked status, status version, enrollment metadata |
| `authenticator_credentials` | Unique credential identifier, principal FK, public key and algorithm, active/revoked status, revocation version, unsigned 32-bit `sign_count`, immutable `backup_eligible` (BE), mutable `backup_state` (BS), credential-state version, registration provenance |
| `approval_challenges` | Unique challenge digest, request/principal/session/host binding, scope/document digest, purpose, RP ID, origin, trust epoch, trusted UTC expiry, pending/consumed state |
| `authorization_events` | Stable event ID, unique challenge FK/digest, principal, request ID, exact scope digest, assertion provenance digest, accepted time, trust epoch |
| `grants` | Stable grant ID, unique host-generated request ID, unique authorization-event FK, canonical scope and digest, state, generation, expiry, budget state |
| `reservations` | Unique reservation/operation IDs, grant FK, idempotency key, immutable request digest, state and accounting |
| `evidence_events` | Monotonic sequence, event type, principal/event/grant references, sanitized payload, previous digest, event digest or MAC |
| `store_metadata` | Schema version, trust epoch, key identifiers, last trusted time, migration/recovery state |

Required database invariants:

- One challenge digest can produce at most one accepted authorization event.
- One authorization event can produce at most one grant.
- One host-generated request ID can produce at most one grant, regardless of challenge ID.
- Credential IDs are unique; every credential belongs to one principal.
- A credential's BE value cannot change after enrollment; BE=0/BS=1 is invalid.
- Status/version fields cannot move backwards; state changes use compare-and-update semantics.
- A consumed challenge cannot return to pending.
- Evidence sequence numbers are unique and strictly ordered; every event's previous digest must match the preceding committed event.
- Foreign-key enforcement is active on every connection.
- Use explicit CHECK, UNIQUE, and FOREIGN KEY constraints; Rust prechecks are not a substitute.

Represent WebAuthn `sign_count` without signed-integer ambiguity. Validate the full u32 range before binding to SQLite's signed 64-bit INTEGER representation; reject out-of-range values. Do not cast unchecked. The schema must enforce `0 <= sign_count <= 4294967295`, boolean-domain checks for BE/BS, `BE=0 => BS=0`, and positive credential-state versions. Rust validation and SQL CHECK constraints must agree.

The exact SQL, indexes, trigger policy, and canonical binary encodings are implementation deliverables and must be reviewed in the code PR. Never use SQLite triggers as a hidden substitute for the explicit Rust transaction state machine.

## 5. Transaction API and trust boundary

The crate must not expose a generic public transaction closure or public method that lets an untrusted IPC caller manufacture a verified authorization event. Keep the database connection and transaction types private.

The coordinator-facing API should expose typed operations with validated input structures. Where practical, accept a non-serializable verified-assertion type whose fields and constructor are private to the WebAuthn adapter; never deserialize this trust-bearing type from JSON or IPC. The final issuance transaction is invoked only by the trusted coordinator after WebAuthn verification and immutable-scope validation. The agent receives no database path, credentials, connection, or issuance IPC operation. The storage API is not a security boundary against arbitrary malicious code already executing inside the trusted coordinator process; OS/process isolation and the coordinator's narrow IPC contract enforce that boundary.

For an accepted assertion, the single immediate transaction must:

1. Re-read the challenge and confirm pending status, trusted UTC expiry, exact request/scope/session/origin/RP binding, purpose, and current trust epoch.
2. Re-read principal and credential state; confirm active status, principal binding, revocation version, credential-state version, BE, BS, and current stored counter.
3. Compare the verified snapshot version with current state. If another assertion or revocation changed it, abort and require a fresh ceremony/reverification.
4. Apply the documented WebAuthn counter policy. Zero/zero remains valid; a transition from zero to positive is stored; non-increasing non-zero values take the configured anomaly path and are never silently accepted.
5. Revalidate the immutable request and exact canonical scope digest.
6. Insert the unique authorization event.
7. Insert exactly one grant for the host-generated request ID.
8. Append the grant-issued evidence record in the same transaction, without raw assertions, secrets, private keys, or bearer tokens.
9. Mark the challenge consumed and update credential `sign_count`, BS, and credential-state version in the same transaction.
10. Commit with verified durability settings. No grant handle or success response is returned before commit succeeds.

Any constraint conflict, evidence append failure, stale state, I/O error, storage-full condition, or validation mismatch aborts the complete transaction. Ambiguous commit errors force the coordinator into unavailable/reconciliation mode; never blindly replay issuance.

The store's low-level Slice C tests may exercise transaction rollback using synthetic fixture-only data, but no production-facing approval or issuance endpoint is added.

## 6. Evidence integrity and privacy

- Evidence append is part of the same SQLite transaction as the state change it describes.
- Use canonical, versioned event encoding and a documented digest/MAC construction; do not hash unspecified JSON serialization.
- Do not log raw assertions, authenticator responses, private keys, PINs, tokens, raw challenge bytes, or sensitive UI contents.
- Minimize credential identifiers in evidence; use a stable privacy-preserving reference where feasible.
- Evidence verification must detect sequence gaps, reordering, modification, truncation, and missing key identifiers.
- Key creation, permissions, rotation, backup, and anti-rollback anchoring are not completed by this slice. Until the key/anchor lifecycle exists, evidence integrity claims must be explicitly limited.

## 7. Startup, recovery, and failure behavior

Startup sequence:

1. Validate service state-directory ownership, permissions, path components, and filesystem support.
2. Safely open the database and verify the effective SQLite version, VFS, journal mode, synchronous setting, foreign-key enforcement, and busy timeout.
3. Apply only known, checksummed migrations transactionally.
4. Verify schema objects and migration checksums.
5. Run the required SQLite integrity and foreign-key checks.
6. Verify evidence chain continuity and metadata consistency.
7. Mark the store ready only if all checks pass; otherwise remain unavailable/read-only for diagnostics and issue no grants.

Tests must cover restart with pending and consumed challenges, credential state, revocations, event/grant uniqueness, evidence sequence, and schema metadata. A crash before commit must leave no partial state. A crash after commit but before response must reconcile to the already committed state without creating another grant.

A stale backup restore is not solved by SQLite alone. Slice C must expose and persist the trust-epoch/metadata fields needed by a later independent anti-rollback anchor, but must not claim stale-restore protection until Slice E is implemented and tested.

## 8. Required test matrix

Use temporary local databases and deterministic fixtures; no live authenticator, GitHub, network service, paid API, or real maintainer secret is required.

- Schema creation, every migration, migration checksum mismatch, unknown schema version, and migration rollback.
- Unique constraints for credential, challenge, event, grant, request ID, reservation, and evidence sequence.
- Foreign-key enforcement on every new connection.
- Valid and invalid BE/BS combinations; immutable BE.
- Full u32 counter range, zero counter, zero-to-positive transition, advancing non-zero counter, non-increasing anomaly, and overflow/rejection.
- Two concurrent assertions against one credential: exactly one current-state update; stale version rejected.
- Revocation racing with assertion completion: no grant after revocation wins serialization.
- Challenge replay and two distinct challenges racing for one request ID: at most one event/grant.
- Fault injection at each transaction step: either all intended rows/evidence commit or none.
- Process termination before commit, after commit before response, and restart reconciliation.
- Busy/locked timeout, full disk (simulated at storage boundary), read-only database, I/O error, corrupt database, evidence append failure, and failed integrity check.
- Evidence tamper, deletion, reordering, truncation, and key-ID mismatch.
- Restrictive file permissions and rejection of symlink/path substitution.
- Verify effective WAL and FULL synchronous behavior in tests where the platform permits; platform-specific durability claims remain deployment-gated.

Do not add public production test hooks solely to seed impossible states. Keep fault injection behind private test abstractions.

## 9. Resource and cost controls

- Keep the first deployment single-host and single-coordinator; no separate database service.
- Use bounded readers/writers and bounded busy waits.
- Keep SQL queries indexed and bounded; avoid full-table scans on hot request paths.
- Build/test with `CARGO_BUILD_JOBS=2` on constrained hardware.
- Avoid repeated dependency upgrades and lockfile churn; pin and audit the selected SQLite binding.
- Do not add paid services, external telemetry, hosted databases, or network dependencies.

## 10. Acceptance gate and explicit non-claims

Slice C is complete only when:

- The exact Rust 1.88 MSRV, stable, formatting, tests, Clippy, CodeQL, and third-party license policy checks pass.
- Schema, migration, file safety, transaction, crash/restart, concurrency, and evidence tests pass.
- Independent review confirms database constraints duplicate critical application invariants.
- Supported Debian 13 filesystem/VFS behavior is tested on the target rig before deployment claims.
- The store remains disconnected from production authorization and all real side-effect adapters.

A passing unit-test suite does not prove power-loss durability, filesystem correctness, backup anti-rollback, trusted UI integrity, WebAuthn handler security, or production readiness. Those remain separate gates.

## 11. Next step

After review of this plan, implement the isolated `syntrakey/durable-store` crate and schema/migration tests as a separate code checkpoint. Do not wire it into RP ingress or issue grants. Slice D and Slice E remain separate plans and approvals.
