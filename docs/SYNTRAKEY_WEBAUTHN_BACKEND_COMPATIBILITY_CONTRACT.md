# SyntraKey WebAuthn verifier backend compatibility contract

Status: **target architecture and first replacement candidate documented; library migration and production authorization are not complete**

Date: 2026-12-28

## Objective

Keep Guardian and SyntraKey independent of any one third-party WebAuthn implementation. The project-owned `syntrakey-webauthn-backend-api` is the stable boundary. A concrete adapter may use `webauthn_rp` now and a separate `structured-webauthn` adapter later when its API, compatibility and security gates are satisfactory.

A change of Rust compiler or verifier library must never silently change WebAuthn policy, challenge binding, credential lifecycle, audit semantics or authorization behavior.

## Stable project-owned contract

The shared backend API must contain only Syntra-owned types and error categories. It must not expose third-party crate types, traits, feature flags, serializers or concrete server-state types.

The contract covers:

- RP ID and origin validation.
- Registration and authentication start/finish operations.
- Exact raw challenge bytes returned with the browser-facing options.
- Opaque ceremony handles paired only with the typed state held by the selected adapter.
- Opaque credential-state bytes, credential IDs and normalized verification results.
- UP, UV, backup eligibility (BE), backup state (BS) and signature-counter values.
- Bounded input sizes, bounded pending ceremonies, expiry, one-time completion and cancellation.
- Generic fail-closed error categories, without raw browser payloads or verifier internals.

The API now allows exact challenge byte lengths from 16 through 64 bytes. This is intentional: both `webauthn_rp 0.3.0` and `structured-webauthn 0.1.1` expose a 128-bit challenge encoded as exactly 16 little-endian bytes, while the existing `webauthn-rs` adapter currently emits 32 bytes. The adapter returns the exact byte sequence represented in its own options; it must not pad, truncate, re-encode or invent entropy to satisfy another library's width. Each adapter must preserve the bytes as serialized by its own library, including the specified byte order.

Do not confuse the 16-byte challenge width with the separate 16-byte user-handle type. Both candidate libraries expose a `UserHandle16` variant, which is the intended mapping for SyntraKey's existing `UserHandle([u8; 16])` identity handle. The RustCrypto adapter should use `UserHandle16` / the equivalent 16-byte public-key user entity alias; it must not silently substitute a 64-byte user handle or regenerate the principal identifier.

The future RP-service coordinator will verify that the response contains the exact challenge bytes started by the selected adapter. For the fixed-width durable record it will store a SHA-256 digest of those exact bytes. The digest is a binding identifier, not a replacement challenge or a source of additional entropy.

## Candidate library compatibility

| Verifier | Current published line | Declared Rust requirement | License | Capability notes | Decision |
|---|---:|---:|---|---|---|
| `webauthn_rp` | 0.3.0 | 1.86.0 | MIT OR Apache-2.0 | Ed25519, ES256, ES384, RS256; documented UV, BE/BS and counter types | First replacement adapter candidate |
| `structured-webauthn` | 0.1.1 | 1.99.0 | Apache-2.0 | Pure Rust; ML-DSA 44/65/87 support in addition to traditional algorithms; diverged public API | Future adapter candidate; not selected yet |

Sources:
- `webauthn_rp 0.3.0`: challenge is exposed as `u128` and serialized as 16 little-endian bytes; a `UserHandle16` authentication type is available: https://docs.rs/webauthn_rp/0.3.0/webauthn_rp/request/struct.Challenge.html and https://docs.rs/webauthn_rp/0.3.0/webauthn_rp/index.html
- `structured-webauthn 0.1.1`: challenge converts to `[u8; 16]` in little-endian order; `UserHandle16` aliases are available: https://docs.rs/structured-webauthn/0.1.1/structured_webauthn/request/struct.Challenge.html and https://docs.rs/structured-webauthn/0.1.1/structured_webauthn/request/register/type.UserHandle16.html
- Package metadata / features / origins: https://docs.rs/crate/webauthn_rp/0.3.0 and https://docs.rs/crate/structured-webauthn/0.1.1

The structured project states that it began from `webauthn_rp` at commit `2ae8bb96c939cb21510afcbc0adc0f58ffe06c2b` on 2026-08-10 and is developed independently since then. Its current package requires Rust 1.99.0 and is pre-1.0. Its API changes include different user-handle aliases, credential-state types and additional ML-DSA key variants. It is therefore a separate adapter target, not a drop-in dependency update.

The `webauthn_rp` package metadata declares Rust 1.86.0 and dual MIT/Apache-2.0 licensing. Its current documented algorithm set is Ed25519, ES256, ES384 and RS256. It also exposes UV, BE/BS and signature-counter information needed by the current Guardian policy contract. Its latest published 0.3.0 release is dated 2025-04-03; upstream documentation describes the crate as maintained, but the project will still review its current release activity, advisories and compatibility before adopting it.

## Rust compatibility and selection

- Guardian core remains at Rust 1.88. Do not raise its global MSRV to accommodate an optional verifier.
- The current SyntraKey RP-service package line is Rust 1.89. The `webauthn_rp` candidate's declared MSRV of 1.86 is compatible with that line.
- A `structured-webauthn` adapter cannot be built with Rust 1.89. Its declared 1.99.0 requirement must be treated as a separate compiler compatibility target.
- Each concrete adapter must have its own Cargo package, pinned manifest dependencies and committed lockfile/fingerprint.
- The actual compiler used for this build determines the eligible adapter. Selection occurs before Cargo dependency resolution (for example, in a pinned build/packaging selector), never by a runtime fallback or a `build.rs` attempt to change an already-resolved dependency graph.
- CI must build each supported adapter with its declared minimum compiler, the current stable compiler, and the project's strict fmt/check/test/Clippy/security/license gates.
- An unsupported compiler, unknown version, missing adapter, failed capability check or invalid dependency graph fails closed. Never silently select an older verifier or weaken the policy.

At the present compatibility boundary, `webauthn_rp` is the candidate for the Rust 1.89+ RP-service line. A future Rust 1.99+ build may select `structured-webauthn` only after its adapter passes the same contract and independent review. Guardian core's Rust 1.88 baseline is unchanged.

## Credential and ceremony state boundaries

- Library-owned registration/authentication ceremony state stays typed and private inside the selected adapter, is retained server-side, bounded and expiring, and is never accepted from a browser or IPC message.
- The current single-process design must continue to invalidate all in-flight ceremonies on restart. Multi-worker operation requires a separately reviewed protected shared-state design.
- Persistent credential state is opaque to the shared API. The RP service must bind every persisted credential record to the selected backend identity and a versioned adapter-state format before enabling authorization.
- An adapter switch must not assume that one library's serialized credential bytes can be decoded by another. Migration must use a reviewed, versioned converter with positive/negative fixtures or require explicit credential re-enrollment. No best-effort fallback decode.
- Ceremony state, credential state, request state and authorization evidence are distinct. No library-specific state becomes an authorization decision.
- The selected verifier must expose the capability set required by Guardian's policy. Missing UV, BE/BS, counter or required algorithm information is not synthesized as false/zero; it blocks use until a reviewed policy decision exists.

**Important `webauthn_rp` option defaults:** `AuthenticationVerificationOptions::default()` sets `update_uv = false`. The adapter must construct explicit verification options with `update_uv = true`; it must not rely on the default. The helper `NonDiscoverableCredentialRequestOptions::passkey` requests `UserVerificationRequirement::Required`, but the adapter must still require the verified assertion to meet Guardian's UV policy before returning a result. Tests must prove assertions without the UV flag fail closed and that a previously UV-verified credential cannot cause an assertion lacking current UV to be treated as satisfying current-request policy. The library's dynamic-state `user_verified` field is persistent/sticky state, so it must not be confused with a per-assertion UV decision.

The adapter must configure the exact RP ID and allowed origin used when creating the ceremony. Although the library can derive an origin from the RP ID when `allowed_origins` is empty, SyntraKey should pass an explicit allowlist containing only its configured origin. Top-level/cross-origin origins remain disabled. Counter enforcement and backup-state requirements must be chosen explicitly and tested against Guardian's existing counter and BE/BS policy; defaults are not accepted as an undocumented policy choice.

## Conformance gates for every adapter

Every adapter must pass the same shared tests and fixtures:

1. RP ID and origin exact-match and mismatch.
2. Exact challenge extraction, byte-length boundaries, challenge binding, expiry and replay.
3. Registration signature/attestation parsing, malformed CBOR/JSON, duplicate credential IDs and credential ownership binding.
4. Authentication signature verification, user presence, required UV, BE/BS consistency and counter semantics.
5. Unknown/duplicate fields, unsupported algorithms, malformed extension data and oversized input.
6. One-time state consumption under concurrent finish attempts, cancellation and restart invalidation.
7. Credential-state serialization integrity, version mismatch and backend identity mismatch.
8. RustSec audit with no unresolved warning, deny-by-default license review, lockfile fingerprint, stable/MSRV fmt/check/test/Clippy, CodeQL and independent security review.

The shared test suite must compare normalized outcomes, not assume that two libraries have byte-identical internal state or identical internal error strings. No adapter may broaden accepted algorithms or downgrade UV/attestation requirements without a separate policy review.

## Planned sequence

1. Introduce the length-agnostic challenge contract without changing WebAuthn behavior in the existing adapter.
2. Build an isolated `webauthn_rp` adapter against the project-owned API and pin its own lockfile.
3. Add shared cross-adapter contract tests and verify BE/BS, UV, counters, challenge and one-time ceremony semantics.
4. Run RustSec, license, exact MSRV/stable CI and Debian 13 native/browser acceptance.
5. Only after parity and security review, select `webauthn_rp` for the Rust 1.89+ RP-service build and remove the MPL-licensed verifier from that selected dependency graph.
6. Keep the adapter API stable. Re-evaluate `structured-webauthn` when its maintenance, API and Rust 1.99+ compatibility are suitable; add it as a separate adapter and run the same gates before making it selectable.

## Current limitations

This file and the widened challenge contract do not implement a `webauthn_rp` adapter, do not replace the current `webauthn-rs` backends, do not enable browser ingress or credential enrollment, and do not authorize operations. The durable-store anti-rollback, trusted-clock, migration/recovery, identity and independent-review gates remain in force.
