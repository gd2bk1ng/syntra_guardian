# SyntraKey Passki provider evaluation

Status: **isolated evaluation candidate — not production-selected**.

This crate evaluates the exact `passki = 0.5.1` release against the existing
SyntraKey `WebauthnBackend` interface. It does not change the production RP
service, durable-store schema, service protocol, Guardian integration, or
authorization policy.

## Compatibility and dependency policy

- Passki 0.5.1 declares Rust 1.89 and Apache-2.0.
- The dependency is pinned to `=0.5.1`.
- Default features are disabled and only `rust-crypto` is enabled. This avoids
  enabling the optional `aws-lc-rs` and `graviola` backends by accident.
- Root `deny.toml` remains unchanged. The dedicated workflow runs the existing
  deny-by-default license policy against this candidate's resolved graph.
- The candidate offers ES256 only in registration parameters, requires a
  discoverable credential and user verification, requests no attestation, and
  caps ceremony lifetime and in-memory pending-state count.
- The browser's raw challenge bytes are preserved exactly. Provider-owned
  registration/authentication state stays typed and process-local, and
  completion consumes the server-side ceremony handle once before verification.

## Security limitations

- This is an evaluation-only adapter. Its JSON credential envelope is
  versioned and size-bounded but is **not authenticated or anti-rollback
  protected**. It must not be persisted or used across IPC as a trusted format.
- Passki's default attestation trust behavior is not a device identity policy.
  This adapter requests `attestation: none`; Guardian must not infer hardware
  model, device assurance, or trust from an AAGUID or client-reported field.
- Tests cover API integration, challenge fidelity, RP/origin configuration,
  required UV/resident-key/ES256 policy, malformed input, cancellation, expiry,
  bounded envelopes, and captured YubiKey 5 packed-registration data. A
  deterministic P-256 test key produces signed ES256 assertions with UP+UV;
  tests cover signature verification, counter update, forged-signature
  rejection, failed-attempt one-shot consumption, and concurrent one-shot
  completion.
- The captured YubiKey registration fixture is retained under its original
  Duo Security BSD-style license in `testdata/captured/LICENSE`. Passki checks
  its attestation statement, but this candidate configures no attestation trust
  anchors, so the fixture does **not** establish hardware model assurance.
- These are captured-fixture and deterministic software tests, not a physical
  YubiKey run of this candidate or live Firefox/Chrome interoperability
  evidence.
- Sustained concurrency, fuzz/property testing, durable restart and backup
  recovery, credential migration, independent security review, and formal
  analysis are not complete.
- The upstream project has a small public footprint. Its source and release
  must receive an independent code/security review before adoption.

## Production boundary

This candidate does not issue grants, authorize actions, or relax the
`untrusted execution disabled` boundary. It is not wired into the RP service.
Selection requires review of the complete dependency/license report, the
provider conformance suite, real browser/authenticator acceptance, authenticated
credential persistence, durable transaction semantics, and independent review.
