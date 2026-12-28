# SyntraKey provider conformance

This crate is the shared, provider-neutral test support layer for every
SyntraKey WebAuthn backend. It depends on `syntrakey-webauthn-backend-api`,
not on a concrete WebAuthn library. Provider-specific test targets should call
the same helpers so observable contract requirements cannot drift by provider.

## Implemented in this first slice

- Browser options contain the exact raw challenge returned by the backend.
- Challenge length is bounded to 16–64 bytes.
- Challenge bytes are not normalized, truncated, or replaced by a digest.
- Ceremony identifiers are nonzero opaque values.
- Cancellation is safe to repeat.
- Malformed registration JSON is rejected as invalid input and test ceremony
  state is cleaned up.

The helper currently validates the WebAuthn JSON options shape
`publicKey.challenge`. If a future provider uses a different serialization
shape, its adapter must normalize browser options to the stable API contract;
the conformance helper must not become provider-specific.

## Required follow-on coverage before provider adoption

| Area | Required evidence |
| --- | --- |
| Registration | Successful ceremony, malformed attestation, credential ID/state bounds, exclusion list |
| Authentication | Valid assertion and invalid signature, credential ID binding |
| RP security | RP ID hash, origin, cross-origin and malformed origin rejection |
| User verification | UV-required policy and explicit UV=false denial mapping |
| Backup semantics | BE/BS preservation and invalid combinations |
| Counters | Zero-counter authenticators, monotonic updates, rollback policy |
| Ceremony lifecycle | Expiry, cancellation, replay, concurrent finish, capacity |
| State compatibility | Versioned provider-owned state, explicit migration and recovery |
| Errors | Stable safe categories; no raw payloads, secrets, or provider internals |

Full authentication parity requires deterministic authenticator fixtures or a
controlled authenticator simulator. Do not substitute fabricated assertions
or unit tests of private result structs for end-to-end cryptographic verification.

## Execution

Run this crate with the repository's normal Rust quality gates:

```sh
cargo fmt --manifest-path syntrakey/provider-conformance/Cargo.toml -- --check
cargo test --manifest-path syntrakey/provider-conformance/Cargo.toml
cargo clippy --manifest-path syntrakey/provider-conformance/Cargo.toml --all-targets -- -D warnings
```

This is test infrastructure only. It does not select or replace a provider,
change credential storage, enable browser ingress, issue grants, or authorize
side effects.
