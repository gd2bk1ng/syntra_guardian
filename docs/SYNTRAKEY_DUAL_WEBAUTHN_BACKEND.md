# SyntraKey Dual WebAuthn Backend Strategy

Status: **VERIFIED adapter slice; production integration remains blocked.** Both isolated verifier backends pass their current build/test/security gates. This document distinguishes the verified RP-side adapter from the still-unimplemented production authentication path. No production deployment or credential enrollment is claimed.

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
- serializes browser-facing options and extracts exact base64url challenge bytes into a bounded 16–64 byte provider-neutral value;
- retains the library's typed registration/authentication state server-side in a bounded process-local map;
- applies a 120-second ceremony lifetime and a 1,024-pending-ceremony capacity ceiling;
- verifies browser responses through the high-level `webauthn-rs` API;
- rejects authentication results without user verification;
- updates and returns the serialized passkey credential state after successful authentication;
- returns the WebAuthn backup-eligibility (BE) and backup-state (BS) flags so Guardian policy can distinguish potentially syncable credentials from their current backup state;
- bounds response, credential-state, credential-ID, and display-name inputs;
- uses generic fail-closed error categories rather than returning raw WebAuthn payloads.

Both backends use the same adapter source so policy behavior does not drift between crypto implementations. The backend identity reported to audit consumers is derived from the compiling backend package name.

The adapter returns backup eligibility (BE) and backup state (BS) from the first successful authentication result. The safe high-level `Passkey` API does not expose the registration-time BE/BS fields directly. Therefore a production enrollment flow must keep a new credential **pending** until its first successful assertion has supplied BE/BS, then apply the account's explicit synchronization policy before activating it. BE and BS are not interchangeable: BE indicates potential multi-device/sync eligibility; BS indicates current backup state. Do not infer that every passkey is hardware-bound.

## Important production blockers

**The current ceremony map is process-local memory only.** It is bounded, server-side, and protected by a mutex; it does not survive restart and does not support multiple workers. This can be a valid production deployment contract for the local Syntra service if Guardian explicitly enforces one active process, routes each ceremony's start and finish to that same process, and invalidates every in-flight ceremony on restart. A restart must require the user to begin a fresh ceremony. Do not silently run multiple workers with independent maps.

Production integration remains blocked until Guardian provides:
1. an enforced single-process runtime with same-process ceremony routing and restart invalidation, or a shared protected state store if multi-worker deployment is required;
2. binding of every ceremony to principal, session, request, host, relying-party context, purpose, credential, document digest, and trust epoch;
3. a final transaction that rechecks credential revocation and trust state, serializes credential-counter updates, consumes the challenge, and issues the authorization grant exactly once;
4. explicit credential-ID uniqueness enforcement across accounts;
5. rate limits and operational limits at the HTTP ingress;
6. independent attestation policy. The basic passkey flow does not establish manufacturer trust. The previous physical YubiKey exercise on Linux Mint 22.3 used a temporary Python RP and verified a real registration and assertion; it did not exercise this Rust adapter or validate a manufacturer attestation chain.

The adapter intentionally does not enable `danger-allow-state-serialisation`. Typed ceremony state stays server-side in memory for the current single-process design. If a future multi-worker store serializes it, state must remain server-side, encrypted at rest, integrity protected, versioned, access controlled, and covered by replay and tamper tests. Never expose serialized ceremony state to a browser or client.

## Security invariants shared by both backends

Backend selection must not change:
- challenge generation, exact raw challenge binding, expiry, and one-time consumption; canonical durable binding is SHA-256 of those exact bytes;
- RP ID and origin validation;
- signature verification and accepted algorithm policy;
- user-presence and user-verification requirements;
- credential lifecycle, uniqueness, revocation, and counter handling;
- explicit policy treatment of backup eligibility (BE) and backup state (BS), rather than silently assuming every passkey is hardware-bound;
- trust epoch and authorization-document checks;
- attestation policy and metadata trust configuration;
- audit events, generic error handling, or fail-closed behavior.

The high-level `webauthn-rs` API is used rather than its lower-level core API. The upstream project explicitly recommends its high-level API because WebAuthn has security-sensitive protocol edge cases.

## Verification plan

1. Verify exact dependency lockfiles independently on Rust 1.88/OpenSSL 3 and Rust 1.89/RustCrypto.
2. **VERIFIED:** formatting, check, seven unit tests, and Clippy with `-D warnings` pass on both adapter packages.
3. **VERIFIED:** persistent CI asserts OpenSSL 3 for the legacy backend and rejects OpenSSL/OpenSSL-sys from the RustCrypto all-target dependency graph.
4. Extend shared contract tests to cover full signed registration/assertion and negative verification cases; current seven-test suites do not yet exercise a complete signed ceremony.
5. Add negative tests for malformed browser responses, expired and reused ceremonies, credential-state substitution, and missing user verification.
6. Integrate durable ceremony storage and atomic finalization only after its storage and transaction contract is reviewed.
7. Perform real browser/hardware tests for both backend builds, then independent security review.
8. Connect the selected adapter to production ingress only after all blockers are closed.

## Current checkpoint

- Guardian global MSRV remains Rust 1.88.
- The compiler selector and separate backend manifests are implemented.
- Separate lockfiles are committed and verified with their matching toolchains.
- Both adapters passed formatting, check, seven unit tests, and Clippy with `-D warnings`.
- The latest PR #120 commit passed all eight checks: Guardian CI, Rust 1.88 MSRV, both backend jobs, CodeQL Rust and Actions, license policy, and aggregate CodeQL.
- The RustCrypto all-target dependency graph excludes OpenSSL/OpenSSL-sys; the OpenSSL backend verifies native OpenSSL 3.
- The current typed ceremony-state store is process-local; production use requires the explicit single-process/restart-invalidation contract or a shared protected store for multi-worker deployments.
- The challenge-binding prototype is in sibling open draft PR #119 and is not part of PR #120's base. No production ingress currently wires the two together.
- PR #120 remains open/draft and unmerged.


## Provider-neutral challenge length

The shared backend API now uses `ChallengeBytes`, preserving the exact challenge bytes emitted by each selected provider while enforcing a 16–64 byte bound. This avoids hard-coding one library's raw challenge length into the provider interface. The minimum follows WebAuthn's recommendation for at least 16 bytes of cryptographically random challenge data; the maximum is a local resource bound.

The RP-service coordinator must compute SHA-256 over the exact raw challenge returned by the backend and pass that 32-byte digest to the durable challenge store. It must not replace the browser-visible challenge with that digest, generate a second challenge, truncate/pad the challenge, or compare a normalized value. The selected provider's typed server-side state remains the authoritative verifier binding. A future integration test must prove the browser options' challenge, the challenge inside the signed client data, the provider state, and the digest submitted to the store all correspond to the same raw bytes.

The coordinator is not yet implemented; this document records its required behavior, not a verified runtime path.
