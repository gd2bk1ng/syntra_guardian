# Guardian Phase B durable store (Slice C)

This is a deliberately isolated host-service storage crate. It is not a dependency of the read-only Guardian reviewer binary and is not yet connected to authenticated ingress, grant issuance, dispatch adapters, filesystem effects, GitHub, or the agent.

## Compatibility and SQLite security

The store is a separate package with Rust 1.89 MSRV. It pins `rusqlite` 0.41.0 with its bundled SQLite feature. The bundle uses the patched `libsqlite3-sys` 0.39.x line (SQLite 3.54.1). This avoids depending on Debian 13's system SQLite 3.46.1 and keeps the existing Guardian reviewer crate's Rust 1.88 MSRV unchanged. Do not downgrade the bundled SQLite below 3.54.0; see RUSTSEC-2026-0459 / CVE-2026-119375.

## Current implementation boundary

Implemented in this slice: initial versioned schema, private service-owned state-directory/database checks, pre-open DB/WAL/SHM/journal symlink and ownership validation, WAL + `synchronous=FULL`, bounded busy handling, foreign-key enforcement, immediate write transactions, append-only chained evidence whose digest includes the event timestamp, startup quick/foreign-key/evidence-chain checks, a runtime SQLite 3.54.0 minimum-version guard, and file/parent-directory fsync after initial database creation. The schema binds authorization events to a pending challenge request/principal/scope/trust epoch and an active credential for that principal; a challenge cannot become consumed without a matching event in the same transaction. Grants must match the authorization event request/principal/scope/policy identity and revalidate current principal/credential revocation versions and trust epoch. Principal/credential revocation and trust-epoch changes invalidate dependent grants and pending challenges. Reservations must start Prepared, require an active unexpired grant with budget available, and automatically reserve/release/consume operation budget. Revocation cancels Prepared reservations but does not retract DispatchStarted attempts.

Not implemented: WebAuthn verification, credential storage APIs, approval UI/IPC, atomic grant issuance/revocation APIs, persisted grant handles, trusted-time/anti-rollback anchors, independent backup/restore, archive/rotation, production adapter permits, or any external side effect. Logical tables exist for later slices; their presence is not an operational authorization service. The event hash chain detects accidental/tampered history when checked against its stored head but is not a keyed tamper-proof audit seal. Filesystem/sidecar validation occurs before transaction commit so a failed safety check rolls back rather than returns an ambiguous post-commit error. The concurrency test uses independently opened connections in threads; process-level crash/restart and multi-process fault injection remain acceptance gates.

The service manager must create the state directory owned by the dedicated service identity with mode 0700. The store rejects symlinked/non-canonical directories, non-service-owned directories/files, and group/world-accessible database files. Existing DB/WAL/SHM/journal siblings are checked before SQLite opens the database; new sidecars are checked and tightened to mode 0600 before returning to callers. The service identity and OS boundary are not configured by this crate. Evidence history is bounded at 100,000 events; append fails closed at that limit until separately designed archive/rotation exists.

## Build and test

```sh
rustup toolchain install 1.89.0 --profile minimal --component rustfmt --component clippy
cargo +1.89.0 fmt --manifest-path phase-b-store/Cargo.toml -- --check
cargo +1.89.0 test --manifest-path phase-b-store/Cargo.toml --locked
cargo +1.89.0 clippy --manifest-path phase-b-store/Cargo.toml --all-targets --locked -- -D warnings
```


## Verified SQLite snapshot experiment

The store exposes an isolated create_verified_snapshot capability using SQLite's Online Backup API. It stages a new mode-0600 database file in a canonical service-owned mode-0700 directory, bounds source size and backup progress, normalizes the copy to a standalone DELETE-journal database, and checks quick_check, foreign keys, schema metadata, and the evidence chain. After fsync and digest calculation, it creates the requested destination name with a same-directory hard link that does not replace an existing path. Tests exercise evidence already committed through WAL and prove an existing destination is not overwritten.

The first implementation holds the current Store connection mutex throughout backup, verification, hashing, and publication; operations through that Store instance are serialized while it runs. A production service needs a separate hardened source connection and explicit backup coordination.

This is a snapshot-copy primitive only. It does not publish a backup manifest, encrypt the snapshot, authenticate its origin, sign or anchor its freshness, atomically replace a published backup, or provide restore/anti-rollback protection. It must not be used to resume credentials, grants, challenges, reservations, replay state, or dispatch authority. Those controls remain blocked on a separate recovery design and independently authenticated anchor.
