# SyntraKey webauthn_rp compatibility evaluation

Status: IN PROGRESS / evaluation-only.

This crate is an isolated candidate probe for the exact webauthn_rp 0.3.0 release. It is deliberately not referenced by the RP service, Guardian, or durable store. No existing credentials are read or modified.

## What the first probe checks

- Exact upstream package version and declared project MSRV compatibility (Rust 1.88+).
- The first-passkey registration builder produces a discoverable credential request with userVerification: required.
- The library's server-side registration state is retained as a private, move-only value.
- The serialized browser options contain the exact 32-byte challenge extracted from the JSON.
- Authentication verification settings explicitly pin allowed origins and enable update_uv.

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
