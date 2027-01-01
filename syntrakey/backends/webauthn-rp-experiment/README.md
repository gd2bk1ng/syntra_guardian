# SyntraKey webauthn_rp adapter experiment

**Status: IN PROGRESS — API-feasibility probe only. Not a production backend and not selected.**

This standalone crate probes webauthn_rp 0.3.0 in an isolated directory. It is deliberately not wired into syntrakey-backend-api, RP-service startup, durable credential storage, IPC, authorization, or any production path.

## Why this candidate is being evaluated

- Published crate metadata declares dual MIT/Apache-2.0 licensing and Rust 1.86 MSRV, compatible on paper with SyntraKey's Rust 1.89 floor.
- Its passkey registration and discoverable authentication constructors explicitly request user verification.
- It provides a typed server-side ceremony state model and uses a 16-byte user-handle alias compatible with the current backend API.
- It supports Ed25519, ES256, ES384, and RS256 according to its published documentation.

The latest published version remains 0.3.0, dated 2025-04-03. This is a material maintenance/freshness risk, not evidence of active release cadence. Before adoption, inspect upstream repository activity, security advisories, issue response, transitive dependency maintenance, and compatibility with current WebAuthn/FIDO specifications.

## What this probe verifies

- The crate and selected features compile on Rust 1.89 and stable.
- The candidate can construct typed passkey registration and per-credential non-discoverable authentication ceremonies.
- Its passkey registration options serialize with userVerification = required.
- Its second-factor authentication helper can be explicitly overridden to userVerification = required and serialize the exact stored credential ID in allowCredentials.
- The generated challenge can be extracted as exact bounded base64url bytes for the stable backend API contract.
- Exact allowed-origin options and UV-state update configuration compile with the provider's verification API.
- It accepts the current 16-byte user-handle shape.
- Its strict custom JSON response parsers are reachable and reject bounded-invalid inputs.

These checks do not verify cryptographic assertion/attestation behavior, cryptographic ceremony verification, credential state persistence, sign-counter/backup-state semantics, replay/expiry/concurrency behavior, or real browser/authenticator interoperability.

The initial CI probe also found that the candidate's AsciiDomain conversion accepts a syntactically invalid value such as `bad domain`. The experiment therefore validates ASCII DNS-label syntax and rejects IP/URL/port/path forms before constructing RpId::Domain. This is a required host-side validation boundary, not a property to assume from the provider type.

## Required gates before a real adapter

1. Verify exact origin handling for the configured HTTPS origins and localhost development origin; do not rely on RP-ID-derived defaults. Explicitly set AuthenticationVerificationOptions.update_uv = true.
2. Implement bounded, versioned opaque credential-state encoding for credential ID, user handle, immutable public-key state, and mutable dynamic state. Provider types must remain inside the adapter.
3. Preserve authenticator transports from registration and encode them with the credential ID; this probe currently uses an empty transport set only. Demonstrate that successful verification updates UV, backup flags, sign counter, and credential state with the required semantics.
4. Bind response credential ID and user handle to the exact stored credential before state update.
5. Prove ceremony consumption is one-shot under concurrent finish calls, expiry is enforced, and malformed responses fail closed.
6. Preserve required attestation policy and determine whether the candidate's supported algorithms and attestation validation match existing SyntraKey acceptance requirements.
7. Run equivalent contract tests against the existing provider and this candidate, then perform real browser/authenticator acceptance before considering a provider switch.
8. Review current upstream maintenance and security posture. The published release date is 2025-04-03; documentation build timestamps do not establish a new crate release.

## Non-goals and safety boundary

- No production backend selection or dependency change to the existing adapter.
- No license-policy exception or allowlist relaxation.
- No durable-store schema, migration, credential, or IPC change.
- No authorization/grant issuance or side-effect capability.
- No TPM/NV operations or hardware commands.

A green compile/test workflow for this isolated crate is only an API-feasibility result. It is not production readiness, a security certification, or evidence of physical authenticator acceptance.
