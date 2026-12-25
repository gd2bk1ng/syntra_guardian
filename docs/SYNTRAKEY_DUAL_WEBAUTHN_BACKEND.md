# SyntraKey Dual WebAuthn Backend Strategy

Status: **IN PROGRESS — high-level adapter implementation exists on this branch; durable production integration and full verification remain blocked.** This document distinguishes the implemented adapter slice from the production authentication path. No production deployment or credential enrollment is claimed.

## Goal and compiler selection

Preserve Guardian's Rust 1.88 MSRV while enabling the RustCrypto-backed verifier on Rust 1.89 and newer.

| Detected compiler | Backend | Verifier line | Native prerequisite |
|---|---|---|---|
| Stable Rust 1.88.x | OpenSSL 3 | `webauthn-rs = 0.5.5` | OpenSSL 3 development libraries |
| Stable Rust 1.89+ | RustCrypto | `webauthn-rs = 0.6.3` | No OpenSSL dependency from this verifier line |
| Below 1.88, nightly/prerelease, or unrecognized output | Unsupported | None | Build fails closed |

The upstream `webauthn-rs` 0.6.0 release line moved its core cryptographic operations from OpenSSL to RustCrypto. The two isolated manifests therefore pin different versions and must be built independently:
- https://docs.rs/crate/webauthn-rs/0.5.5
- https://docs.rs/crate/webauthn-rs/0.6.3

The selection is based on the compiler that will actually compile the selected backend, not the newest toolchain installed on the machine. It is a build-time decision; a compiled executable does not dynamically switch crypto providers when another Rust toolchain is installed.

## Cargo package boundary

Cargo resolves a package's dependency graph before compiling Rust source. A `build.rs` script cannot safely select an incompatible dependency version after resolution, and Cargo features are not a general compiler-version dependency resolver.

Each backend therefore has its own manifest and lockfile. The Guardian root manifest remains at `rust-version = "1.88"` and does not depend on either WebAuthn line. The shared adapter source is compiled separately against each pinned dependency graph.

## Implemented adapter slice

The shared adapter implementation is in `syntrakey/backends/shared/adapter.rs`, with thin backend-specific crates under:
- `syntrakey/backends/openssl3/`
- `syntrakey/backends/rustcrypto/`

The adapter currently:
- constructs a relying-party instance from an explicit RP ID and origin;
- accepts HTTPS origins and loopback HTTP origins for local development only;
- starts passkey registration using a stable 16-byte identity handle and existing credential exclusions;
- starts authentication for one previously stored passkey;
- serializes browser-facing options and extracts the exact 32-byte base64url challenge;
- retains the library's typed registration/authentication state server-side in a bounded process-local map;
- applies a 120-second ceremony lifetime and a 1,024-pending-ceremony capacity ceiling;
- verifies browser responses through the high-level `webauthn-rs` API;
- rejects authentication results without user verification;
- updates and returns the serialized passkey credential state after successful authentication;\n- returns the WebAuthn backup-eligibility (BE) and backup-state (BS) flags so Guardian policy can distinguish potentially syncable credentials from their current backup state;
- bounds response, credential-state, credential-ID, and display-name inputs;
- uses generic fail-closed error categories rather than returning raw WebAuthn payloads.

Both backends use the same adapter source so policy behavior does not drift between crypto implementations. The backend identity reported to audit consumers is derived from the compiling backend package name.

The adapter returns backup eligibility (BE) and backup state (BS) from the first successful authentication result. The safe high-level `Passkey` API does not expose the registration-time BE/BS fields directly. Therefore a production enrollment flow must keep a new credential **pending** until its first successful assertion has supplied BE/BS, then apply the account's explicit synchronization policy before activating it. BE and BS are not interchangeable: BE indicates potential multi-device/sync eligibility; BS indicates current backup state. Do not infer that every passkey is hardware-bound.

## Important production blockers

**The current ceremony map is process-local memory only.** It does not survive process restart and does not provide multi-process replay protection. It is an integration/testing slice, not a production persistence layer.

Production integration remains blocked until Guardian provides:
1. a durable, encrypted, access-controlled server-side store for typed WebAuthn ceremony state;
2. cross-process concurrency control and atomic one-time ceremony consumption;
3. binding of every ceremony to principal, session, request, host, relying-party context, purpose, credential, document digest, and trust epoch;
4. a final transaction that rechecks credential revocation and trust state, serializes credential-counter updates, consumes the challenge, and issues the authorization grant exactly once;
5. explicit credential-ID uniqueness enforcement across accounts;
6. rate limits and operational limits at the HTTP ingress;
7. independent attestation policy. The basic passkey flow does not establish manufacturer trust. The previous physical YubiKey exercise verified a real registration and assertion but did not validate a manufacturer attestation chain.

The adapter intentionally does not enable `danger-allow-state-serialisation`. That feature must not be enabled merely to make state transport convenient. Any future serialization must remain strictly server-side, encrypted at rest, integrity protected, versioned, access controlled, and covered by replay and tamper tests. The upstream documentation warns that exposing serialized ceremony state to a client can defeat WebAuthn's replay protections:
https://docs.rs/crate/webauthn-rs/0.5.5

## Security invariants shared by both backends

Backend selection must not change:
- challenge generation, exact challenge binding, expiry, and one-time consumption;
- RP ID and origin validation;
- signature verification and accepted algorithm policy;
- user-presence and user-verification requirements;
- credential lifecycle, uniqueness, revocation, and counter handling;\n- explicit policy treatment of backup eligibility (BE) and backup state (BS), rather than silently assuming every passkey is hardware-bound;
- trust epoch and authorization-document checks;
- attestation policy and metadata trust configuration;
- audit events, generic error handling, or fail-closed behavior.

The high-level `webauthn-rs` API is used rather than its lower-level core API. The upstream project explicitly recommends its high-level API because WebAuthn has security-sensitive protocol edge cases.

## Verification plan

1. Verify exact dependency lockfiles independently on Rust 1.88/OpenSSL 3 and Rust 1.89/RustCrypto.
2. Run formatting, check, tests, and Clippy with `-D warnings` on both adapter packages.
3. Verify the OpenSSL dependency is absent from the RustCrypto graph and vice versa.
4. Run shared contract tests against both backend implementations.
5. Add negative tests for malformed options, malformed browser responses, expired and reused ceremonies, credential-state substitution, and missing user verification.
6. Integrate durable ceremony storage and atomic finalization only after its storage and transaction contract is reviewed.
7. Perform real browser/hardware tests for both backend builds, then independent security review.
8. Connect the selected adapter to production ingress only after all blockers are closed.

## Current checkpoint

- Guardian global MSRV remains Rust 1.88.
- The compiler selector and separate backend manifests are implemented.
- A shared high-level adapter source now exists for both pinned verifier lines.
- Adapter code has not yet been confirmed green on the latest branch commit.
- The current typed ceremony-state store is process-local and is not production-safe.
- The PR remains open/draft and unmerged.
