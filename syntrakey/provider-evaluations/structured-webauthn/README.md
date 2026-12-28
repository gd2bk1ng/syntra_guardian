# SyntraKey structured-webauthn compatibility evaluation

Status: **IN PROGRESS / isolated evaluation only**.

This package now contains an initial implementation of SyntraKey's
provider-neutral `WebauthnBackend` contract using the exact
`structured-webauthn = 0.1.1` release. It remains outside the production RP
service, is not selected by the build, and cannot issue grants or authorize
side effects.

## Provider boundary

- Concrete registration and authentication server-state types remain private
  to this candidate crate and are retained only in process memory.
- Only the stable backend API types cross the provider boundary.
- The candidate uses `Instant`-based ceremony expiry, a 300-second pending
  ceremony lifetime aligned with the library's five-minute browser timeout, a
  1,024-entry pending-state cap, and one-time state
  removal before cryptographic verification.
- A random opaque ceremony identifier is only a lookup handle. It is not
  accepted as a substitute for the library-created typed ceremony state.
- Browser options are serialized by the candidate library. The exact raw
  challenge is extracted without normalization and passed through the shared
  `ChallengeBytes` contract.
- Registration and authentication use a configured domain RP ID and exact
  configured origin. IP-address origins/RP IDs are rejected; the only HTTP
  development origin allowed is `http://localhost`. Cross-origin and top-origin
  allowances are not configured.
- Registration uses the library's passkey option builder, but overrides its
  default algorithm set. This first candidate permits **ES256 only**; it does
  not expose the library's ML-DSA, EdDSA, ES384, or RS256 options. Tests inspect
  the serialized browser options and assert ES256-only, resident-key Required,
  and user-verification Required. Credential-envelope decoding also rejects
  non-P-256 public-key variants. Any expansion requires an explicit SyntraKey
  algorithm-policy decision and new compatibility/security tests.
- Authentication explicitly requests user verification and uses fail-closed
  signature-counter enforcement.
- A verified assertion that reports `user_verified = false` remains a verified
  assertion result for the RP-service coordinator to deny under Guardian
  policy. It is not treated as successful authorization.

## Provider-private credential envelope

The candidate currently encodes a bounded, version-tagged `SWA1` envelope
containing the credential ID, 16-byte user handle, authenticator transports,
the library's encoded static credential state, and dynamic state. Parsing
rejects out-of-range lengths, invalid library state, and trailing bytes.

This envelope is **not** a shared SyntraKey persistence schema or an IPC
format. It does not provide authentication, tamper detection, or anti-rollback
by itself. It must remain an opaque provider-owned field inside the RP
service's independently protected durable credential record. No production
record migration or restart recovery is implemented here.

## Why this candidate is being evaluated

The earlier `webauthn_rp 0.3.0` candidate compiled and passed its small API
probe, but its strict RustSec audit reported advisories in its dependency
graph:
- `crypto-bigint 0.5.5` — RUSTSEC-2026-0387;
- `curve25519-dalek 4.1.4` — RUSTSEC-2026-0620;
- `rsa 0.9.10` — RUSTSEC-2023-0071.

The structured candidate declares newer major dependency lines for several
cryptographic components. That was a reason to evaluate it, not evidence that
its exact dependency graph is free of advisories. The candidate workflow must
audit the generated lockfile; any advisory blocks this evaluation.

## Compatibility and limitations

- Exact candidate release: 0.1.1.
- Declared MSRV: Rust 1.99.0. The isolated workflow tests Rust 1.99.0 and
  current stable separately; this does not raise Guardian core's Rust 1.88 MSRV.
- License: Apache-2.0. The upstream crate includes a NOTICE preserving the
  origin and licensing of code derived from `webauthn_rp`; distribution must
  preserve that NOTICE as well as the Apache license.
- The upstream crate is pre-1.0 and may change its MSRV or API policy. Re-check
  exact release metadata and dependencies on every future candidate update.
- The upstream crate exposes ML-DSA-44/65/87 as well as Ed25519, ES256, ES384,
  and RS256. The adapter explicitly restricts this evaluation to ES256, and
  the test suite checks the serialized options. A production algorithm-policy
  decision and interoperability review remain mandatory before any expansion.
- The credential envelope format is experimental and version 1 is not a
  migration contract. Credential schema compatibility, backup/restore,
  authenticated state binding, crash recovery, and provider-upgrade migration
  tests remain outstanding.
- The Rust unit/conformance tests cover API wiring, configuration rejection,
  envelope bounds, raw challenge mapping, malformed registration input,
  cancellation, and ceremony type separation. The shared conformance crate also
  starts 32 registration ceremonies from synchronized concurrent callers and
  checks that every ceremony ID and raw challenge is unique, every options
  challenge maps byte-for-byte, and all pending test ceremonies are cleaned up.
  This is a bounded concurrency-isolation check, not a throughput benchmark.
- Private deterministic clock-sample helpers exercise the candidate's 1,024-entry
  pending-ceremony capacity (rejecting the next start and recovering one slot
  after cancellation) and its exact 300-second expiry boundary. Tests accept a
  ceremony at 299 seconds, reject it at 300 seconds, and verify that a new
  insertion prunes state that has reached expiry. Production samples the
  monotonic clock internally after acquiring the pending-state lock; no clock
  or test control is exposed through the provider API.
- The browser harness also submits one unchanged, genuinely signed Chromium
  assertion to two synchronized Rust worker threads for the same pending
  ceremony. It requires exactly one successful verification and exactly one
  `CeremonyNotFoundOrExpired` result. This exercises the candidate's
  take-before-verify single-use boundary under a real concurrent finish race;
  it is not a broad load or stress test.
- A separate test-only browser bridge is enabled by the `browser-harness`
  Cargo feature. Its CI job runs Chromium's DevTools Protocol virtual CTAP2
  authenticator through the browser's native `navigator.credentials.create`
  and `navigator.credentials.get` APIs. Chromium generates the credential
  key, attestation, client data, authenticator data, and signed assertions;
  the harness passes those exact browser responses into the provider.
- The browser job checks successful registration and authentication,
  malformed-attestation rejection, configured-origin rejection for both
  ceremonies, invalid-signature rejection, challenge-to-ceremony binding by
  submitting one genuine signed assertion against a different pending
  challenge, one-time ceremony consumption and replay rejection,
  credential-envelope tampering, UV behavior, BE/BS reporting and a BS state
  transition, and signature-counter regression. The negative
  signature/attestation cases mutate bytes of genuine browser responses; the
  challenge-mismatch and concurrent-finish cases reuse unchanged genuine signed
  responses. They do not invent replacement credential material.
- The UV-negative browser case allows the user agent to reject the request when
  UV is unavailable, or accepts only an adapter result that explicitly keeps
  user_verified=false; Guardian's coordinator must still deny authorization
  for that result. A false UV flag is never reinterpreted as successful
  authorization.
- The virtual authenticator is a deterministic software test device, not a
  physical security key and not a FIDO certification test. Native YubiKey
  acceptance remains separate. Broader concurrency stress, real-device diversity,
  credential migration across provider implementations, backup/restore,
  restart recovery, and cross-provider compatibility remain outstanding.
- No independent security review or formal verification is claimed.

## Security and adoption gates

The isolated workflow generates and audits the exact candidate lockfile,
applies the repository's deny-by-default SPDX license policy, produces
third-party license evidence, and runs format, check, tests, and strict Clippy
on Rust 1.99 and stable. A separate Rust 1.99 job installs pinned Node.js and
Chrome actions, builds the test-only bridge, and runs the Chromium virtual
authenticator suite. Any advisory, license-policy rejection, MSRV failure,
test failure, lint failure, or browser-conformance failure blocks the candidate.

Even with green CI, adoption requires real authenticator/simulator test
fixtures, full shared cryptographic conformance, a documented algorithm
allowlist, credential envelope integrity and migration design, restart and
rollback/recovery analysis, native platform acceptance, and independent
security review. Until then this candidate remains an isolated research
implementation only.
