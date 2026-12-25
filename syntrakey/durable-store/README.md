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
- Rejects a database symlink, non-regular file, unexpected owner, or group/other file permissions.
- Verifies WAL mode, synchronous=FULL, foreign keys, and trusted_schema=OFF.
- Applies a checksummed, transactional initial schema migration.
- Enforces credential counter bounds, BE/BS constraints, immutable backup eligibility, monotonic challenge consumption, monotonic revocation, uniqueness constraints, and append-only evidence rows.
- Exposes integrity inspection, but no raw connection or arbitrary SQL.

## Explicit limitations

This is not yet a production authorization store. It does not expose challenge issuance/consumption, credential updates, grant issuance, revocation APIs, operation reservations, evidence-chain verification, backup/restore, or an anti-rollback anchor. It is not connected to browser ingress, approval UI, the RP service, Guardian's agent channel, or any side-effect adapter.

A successful SQLite integrity check does not prove freshness or anti-rollback. WAL/FULL settings do not by themselves prove power-loss durability on every filesystem or storage device. Supported filesystem validation and crash/power-loss testing remain separate gates.

## Build

Run from this directory:

    cargo +1.89.0 fmt -- --check
    cargo +1.89.0 check --all-targets --locked
    cargo +1.89.0 test --all-targets --locked
    cargo +1.89.0 clippy --all-targets --all-features --locked -- -D warnings
