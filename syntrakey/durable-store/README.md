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

## Build

Run from this directory:

    cargo +1.89.0 fmt -- --check
    cargo +1.89.0 check --all-targets --locked
    cargo +1.89.0 test --all-targets --locked
    cargo +1.89.0 clippy --all-targets --all-features --locked -- -D warnings
