# Phase B Slice C — isolated durable-store implementation

**Checkpoint:** 2026-12-23 — IN PROGRESS / PARTIAL.

## Package isolation

`phase-b-store/` is a standalone host-service crate. It is intentionally not a dependency of Guardian's read-only reviewer binary. The reviewer keeps its existing Rust 1.88 MSRV; the new store declares Rust 1.89 and pins `rusqlite 0.41.0` with bundled `libsqlite3-sys 0.39.1` (SQLite 3.54.1). Store startup independently checks the runtime SQLite version and refuses anything below 3.54.0. Its own lockfile is committed independently; root Cargo files are unchanged.

## Implemented primitives

- Versioned STRICT schema v1; transactional migration; SQLite application ID and user-version checks.
- Tables for store metadata, principals, authenticator credential records, approval challenges, authorization events, grants, operation reservations, and append-only evidence.
- SQL unique/FK/budget constraints; challenge-event request/principal/scope/trust-epoch and active-credential identity matching; challenge consumption gated on a matching authorization event; grants bound to exact authorization request/principal/scope/policy; grant identity/generation immutability and monotonic revocation; immutable authorization/evidence events.
- Reservation rows must start `Prepared`, bind immutable operation/idempotency/request digests, and require an active unexpired grant with budget available. Triggers reserve budget, release it on cancellation/proven-not-started, consume it on completed/outcome-unknown, and cancel only `Prepared` reservations on revocation/expiry while preserving an already `DispatchStarted` attempt. Evidence digests include timestamps as well as event identity and prior digest.
- Canonical private state-directory validation and pre-open database/WAL/SHM/journal sidecar checks. Database file mode is 0600; state directory must be pre-provisioned by the service manager as owner-only 0700 under the dedicated service identity. Initial database creation syncs both the file and parent directory. WAL sidecars are rechecked after opening and tightened to 0600 if SQLite created them with a broader umask-derived mode.
- WAL mode, `synchronous=FULL`, `foreign_keys=ON`, `trusted_schema=OFF`, and bounded busy timeout (1ms–2s). Writes use IMMEDIATE transactions. Integrity checking uses a single read snapshot.
- Domain-separated, length-delimited SHA-256 evidence chain with monotonic sequence/head update in the same transaction. Evidence inputs accept IDs and digests only, not raw assertions, credentials, tokens or secret payloads. History is capped at 100,000 records; append fails closed at capacity.

## Local evidence

Nineteen unit tests pass on the current implementation snapshot. They cover migration/reopen, private path checks, `NOFOLLOW` and sidecar symlink preflight, bounded timeout, SQLite security floor, authorization event/challenge/request/scope/credential matching, challenge consumption gate, exact grant/event scope/policy binding, principal/credential/trust-epoch revocation propagation, reservation state/accounting and dispatch/revocation ordering, FK reference failure, evidence append/restart/hash/timestamp verification, tamper detection, request uniqueness, SQL-error rollback, and concurrent independently opened connection sequencing.

Final exact-snapshot local verification: Rust 1.89 and stable format/test/strict Clippy pass; 19 tests pass on each toolchain. `cargo audit --file phase-b-store/Cargo.lock` passes on 41 locked dependencies; repository deny-by-default license policy passes with two unused inherited allowances. Workflow YAML parsing and `git diff --check` pass. The dedicated Rust 1.89/stable workflow and workflow extensions for RustSec and license/attribution evidence have been added locally; hosted checks are pending until publication.

## Boundaries / not yet accepted

The event digest is unkeyed and the head is stored in the same database. This is internal consistency/corruption detection, not a tamper-proof audit seal against privileged database rewrite. There is no independent anchor, anti-rollback or stale-backup detection.

Not implemented: WebAuthn verification, credential APIs, approval UI/IPC, trusted-time, atomic grant issuance/revocation APIs, persisted handles, backup/restore, archive/rotation, production dispatch permits, real side-effect adapters, or external effects. The service identity, OS confinement, and 0700 directory provisioning are not installed/configured. Process-level crash at each transaction point, storage full/read-only/corruption fault injection, power-loss checks, backup/restore drills, and independent security review remain acceptance gates.

The schema and crate are not integrated with the agent or reviewer. No production authorization or production-readiness claim is made.


### Process-level crash/recovery follow-up — 2026-12-23

Two child-process tests now exercise explicit abrupt-exit boundaries. One child exits from inside an open IMMEDIATE transaction after an insert but before commit; reopening confirms the row did not survive and the store remains integrity-valid. A second child exits after `append_evidence` returns (the durable transaction has committed) but before the caller can acknowledge the result; reopening recovers the committed evidence event and matching metadata head. These tests simulate process termination with `std::process::exit`, not power loss, kernel failure, media failure, every possible transaction boundary, or backup/restore.


### Multi-process evidence-writer serialization follow-up — 2026-12-23

A bounded test launches four independent OS processes simultaneously against one pre-initialized database. Each process opens the store with a bounded two-second busy timeout and appends one evidence event. The parent waits for every child, reopens the database, and verifies four unique sequential event numbers, each previous-digest link, the metadata sequence/head, and full evidence-chain integrity. This supplements the existing independently opened connection/thread test and proves only this four-process workload; it is not sustained stress, a multi-host test, or a power-loss/storage-fault guarantee.


### Controlled SQLite storage-failure simulations — 2026-12-23

Two deterministic fault simulations exercise SQLite's failure paths without changing host filesystem state. A connection-local `max_page_count` constraint allows a small principal insert, then forces `SQLITE_FULL` on a second oversized insert in the same IMMEDIATE transaction; the test verifies that the first successful DML is rolled back too, checks the unchanged evidence head, then verifies successful reopen, integrity, and a later successful append. A connection-local `PRAGMA query_only=ON` forces `SQLITE_READONLY` during an evidence append; the test verifies no event/head mutation, removes the setting, reopens, and successfully appends. These are SQLite engine simulations, not actual host disk exhaustion, a read-only mount, media damage, physical I/O error, or power-loss testing.
