# SyntraKey RP service

This is the isolated Rust 1.89+ Linux RP-service executable. It is deliberately separate from Guardian's Rust 1.88 core and from the Rust 1.88/OpenSSL 3 backend.

## Startup boundary

- The service loads and validates the root-owned configuration.
- Before binding either Unix socket, it opens the durable store at `/var/lib/syntra-guardian-auth`, runs SQLite integrity inspection, and verifies the complete append-only evidence chain from sequence one through its current head.
- The systemd unit provisions that path with `StateDirectory=` and mode `0700`, owned by the dedicated service identity.
- The process retains the store handle for its lifetime. The current durable-store API exposes no raw connection, grant issuance, or authorization operation.
- The RustCrypto backend is a library dependency only; the executable is owned by this service package.

## Current behavior

The service remains **non-authorizing**. It has no browser HTTP endpoint, no registration/assertion ingress, no approval confirmation, no challenge consumption, no credential mutation, no grant issuance, and no side-effect adapter. Every protocol response reports `authorization_enabled = false`.

The backend library contains WebAuthn ceremony methods, but this service does not call them or expose them through IPC. Their presence is not an enabled authentication path.

## Compatibility

- Minimum Rust: 1.89.
- WebAuthn verifier: pinned `webauthn-rs = 0.6.3` RustCrypto adapter.
- Durable store: local path dependency on `syntrakey-durable-store` (Rust 1.89).
- Guardian core and OpenSSL 3 adapter remain on Rust 1.88 and are not dependencies of this package.

## Build

From the repository root:

    cargo +1.89.0 fmt --manifest-path syntrakey/rp-service/Cargo.toml -- --check
    cargo +1.89.0 check --manifest-path syntrakey/rp-service/Cargo.toml --all-targets
    cargo +1.89.0 test --manifest-path syntrakey/rp-service/Cargo.toml --all-targets
    cargo +1.89.0 clippy --manifest-path syntrakey/rp-service/Cargo.toml --all-targets --all-features -- -D warnings

The workflow generates the isolated lockfile in CI, verifies its SHA-256 against the committed `Cargo.lock.sha256` fingerprint, then runs all Cargo checks with `--locked`. The exact generated lockfile is also uploaded as a short-lived artifact for inspection. This keeps transitive dependency drift fail-closed; committing the full generated `Cargo.lock` remains a follow-up improvement.

## Deployment status

The systemd unit is a template, not installed deployment evidence. No Debian 13 production deployment or real browser/YubiKey end-to-end ceremony is claimed.
