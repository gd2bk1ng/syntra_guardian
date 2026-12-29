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
- Refuses to return a usable store until SQLite integrity and the complete local evidence chain have been verified on every open/initialization. This detects internal corruption/tampering, not database rollback or whole-store replacement without an independent anchor.
- Applies checksummed, transactional schema migrations v1 through v3.
- Provides narrow typed principal/credential registration and server-bound authentication-challenge creation.
- Commits a cryptographically verified authentication result in one IMMEDIATE transaction: conditional challenge consumption, credential state/counter/version update on allow, allow/deny event insertion, and append-only evidence-chain insertion.
- Records verified-but-policy-denied assertions as one-shot denials without mutating credential state.
- Enforces trust-epoch advancement on principal/credential revocation and prevents grants from referencing denial events.
- Exposes integrity inspection, but no raw connection or arbitrary SQL.

## Explicit limitations

This is not yet a production authorization store. The authentication commit does not issue grants or authorize operations. The crate is connected to the non-authorizing RP-service startup path for existing-store inspection only. It is not connected to browser ingress, an approval UI, Guardian's agent channel, or any side-effect adapter. No bootstrap utility currently calls `initialize_new`. Approval evidence, grant issuance/revocation, operation reservations, full evidence-chain verification, backup/restore, anti-rollback anchoring, and external trust anchoring remain separate gates.

A successful SQLite integrity check does not prove freshness or anti-rollback. WAL/FULL settings do not by themselves prove power-loss durability on every filesystem or storage device. Supported filesystem validation and crash/power-loss testing remain separate gates.

## Build

Run from this directory:

    cargo +1.89.0 fmt -- --check
    cargo +1.89.0 check --all-targets --locked
    cargo +1.89.0 test --all-targets --locked
    cargo +1.89.0 clippy --all-targets --all-features --locked -- -D warnings
