# SyntraKey webauthn_rp compatibility evaluation

Status: IN PROGRESS / evaluation-only.

This crate is an isolated candidate probe for the exact webauthn_rp 0.3.0 release. It is deliberately not referenced by the RP service, Guardian, or durable store. No existing credentials are read or modified.

## What the first probe checks

- Exact upstream package version and declared project MSRV compatibility (Rust 1.88+).
- The first-passkey registration builder produces a discoverable credential request with userVerification: required.
- The library's server-side registration state is retained as a private, move-only value.
- The serialized browser options contain the exact challenge bytes extracted from the JSON. For this pinned release the challenge is 16 bytes (128 random bits), because webauthn_rp stores Challenge as a u128 and serializes it as 16 little-endian bytes.
- Authentication verification settings explicitly pin allowed origins and enable update_uv.

## Challenge-length compatibility finding

The provider-neutral API originally required an exact 32-byte raw challenge. That fixed-size assumption was stricter than the WebAuthn specification's recommendation of at least 16 bytes and prevented a direct adapter to this candidate.

The stacked challenge-contract change replaces that array with a typed `ChallengeBytes` value, bounded to 16–64 raw bytes. The RP-service coordinator must compute SHA-256 over these exact bytes when creating the existing 32-byte durable challenge digest. The raw challenge remains paired with the provider's private ceremony state and must match byte-for-byte during verification. This preserves:
- a 128-bit minimum random challenge, consistent with W3C guidance;
- exact challenge matching in the provider verifier;
- a fixed 32-byte canonical digest in the durable-store schema and evidence chain.

The candidate probe now constructs the same shared `ChallengeBytes` type used by the public backend API and RustCrypto adapter. Shared-adapter tests cover exact extraction at 16, 32 and 64 bytes, and rejection outside those bounds. The future RP-service coordinator has not yet been implemented, so durable digest creation is documented as a required integration step rather than claimed as active behavior.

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
