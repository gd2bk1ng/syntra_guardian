# SyntraKey webauthn_rp compatibility evaluation

Status: IN PROGRESS / evaluation-only.

This crate is an isolated candidate probe for the exact webauthn_rp 0.3.0 release. It is deliberately not referenced by the RP service, Guardian, or durable store. No existing credentials are read or modified.

### Exact candidate RustSec result — 2026-12-29

The candidate-specific workflow generated a lockfile with 115 crate dependencies and ran pinned cargo-audit 0.22.2 against that exact file at PR #150 head `f3bb7b8b6ff17ece839f34ba90631594d89e6bba` (workflow run 52453826353). The audit **FAILED** with these three advisories:

| Crate in candidate lock | Advisory | Finding | Upstream fixed-version floor reported by cargo-audit |
|---|---|---|---|
| crypto-bigint 0.5.5 | RUSTSEC-2026-0387 | Multiple timing-variability issues in operations intended to be constant-time | 0.7.6 |
| curve25519-dalek 4.1.4 | RUSTSEC-2026-0620 | Scalar-multiplication arithmetic bug in AVX-512 backend | 5.1.0 |
| rsa 0.9.10 | RUSTSEC-2023-0071 | Marvin attack: potential key recovery through timing side channels (medium severity) | 0.10.0 |

Do not suppress these findings. The candidate is **NOT APPROVED** for provider selection as currently resolved. The workflow now records inverse dependency paths for all three crates so a later review can determine whether upstream-compatible version updates exist. Until the security audit is clean under the project's policy, this candidate remains an isolated API experiment only.

## Security audit status

The evaluation workflow now runs the pinned RustSec auditor (cargo-audit 0.22.2) against the exact candidate Cargo.lock generated for this isolated package. Treat any advisory as a provider-selection blocker until it is either fixed by a compatible dependency update or explicitly assessed with a narrowly scoped, time-bounded security exception under project policy. Do not suppress advisories merely to make the probe green.

## What the first probe checks

- Exact upstream package version and declared project MSRV compatibility (Rust 1.88+).
- The first-passkey registration builder produces a discoverable credential request with userVerification: required.
- The library's server-side registration state is retained as a private, move-only value.
- The serialized browser options contain the exact challenge bytes extracted from the JSON. For this pinned release the challenge is 16 bytes (128 random bits), because webauthn_rp stores Challenge as a u128 and serializes it as 16 little-endian bytes.
- Authentication verification settings explicitly pin allowed origins and enable update_uv.

## Challenge-length compatibility finding

The current backend API in SyntraKey requires an exact 32-byte raw challenge. That fixed-size assumption is stricter than the WebAuthn specification's recommendation of at least 16 bytes and prevents a direct adapter to this candidate.

The provider-neutral API should instead carry exact raw challenge bytes under an explicit bound (minimum 16 bytes, bounded maximum), while the RP-service coordinator computes SHA-256 over those exact bytes for the existing 32-byte durable challenge digest. The raw challenge remains paired with the provider's private ceremony state and must match byte-for-byte during verification. This preserves:
- a 128-bit minimum random challenge, consistent with W3C guidance;
- exact challenge matching in the provider verifier;
- a fixed 32-byte canonical digest in the durable-store schema and evidence chain.

That API contract change is **not included in this evaluation PR**. It is a separate integration slice and must update both existing adapters and the shared contract tests.

## Known gaps before this can implement WebauthnBackend

This probe is not a full provider implementation and does not prove signed registration or authentication parity. It does not yet test real authenticator responses, signature verification, origin/RP ID rejection, challenge replay, cancellation/expiry races, counter enforcement, credential-state encoding, BE/BS mapping, or provider-state migration.

In particular:
- update_uv only causes the library's DynamicState.user_verified to be updated from the authenticator UV flag. The eventual provider must read that state and map it to Guardian's opaque verification result; the verify method's boolean return only says whether the credential was mutated.
- The first-passkey helper is for a first credential only. The actual adapter must use PublicKeyCredentialCreationOptions::passkey with every existing credential ID in its exclusion list.
- The library documents its verifier algorithms as Ed25519, ES256, ES384 and RS256. This requires explicit compatibility review against SyntraKey's supported authenticator population.
- The library uses in-process ceremony state by default. The implementation must provide TTL/capacity limits, one-time move consumption, same-process routing, and restart invalidation. Do not enable serializable server state as a shortcut.
- The current Guardian durable store does not identify provider credential-state formats. This probe does not write to it. A versioned provider-state envelope and migration/re-enrollment contract remain prerequisites.

## Adoption rule

Passing this probe only establishes that the exact candidate API can be compiled and that selected option mappings behave as expected. It does not authorize replacing webauthn-rs, enabling browser ingress, enrolling credentials, or changing production selection policy.
