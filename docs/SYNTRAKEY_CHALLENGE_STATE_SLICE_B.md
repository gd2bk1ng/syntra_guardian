# SyntraKey Slice B Challenge State Prototype

Status: **IN PROGRESS — isolated reference implementation; not production authorization**

This checkpoint adds `src/syntrakey_challenge.rs` as a private, independently testable process-local challenge-state primitive. It is intentionally not connected to WebAuthn HTTP ingress, the CLI, credential activation, authorization-result creation, or grant issuance.

## Implemented contract

- Generates 32-byte challenges with `ring::rand::SystemRandom` (256 bits from the operating-system CSPRNG).
- Stores only SHA-256 challenge digests as map keys; raw challenge bytes are returned to the caller and are not retained in the state map.
- Bounds identifier, RP-ID, and origin fields before storing state; control characters are rejected.
- Binds each challenge to the exact session ID, request ID, principal ID, host ID, coordinator audience, purpose, trust epoch, credential-ID digest for assertions, canonical document digest, RP ID, and origin. Registration bindings cannot carry an existing credential reference.
- Uses an injectable monotonic clock for challenge deadlines. The lifetime is explicitly configured and constrained to 1–120 seconds; the caller chooses the intended default (the existing design specifies 120 seconds).
- Requires explicit capacity limits for total outstanding challenges and per-principal, per-request, and per-host outstanding challenges. No implicit capacity policy is introduced.
- Serializes challenge-map expiry check, exact-binding comparison, and one-time removal under one mutex. Concurrent consumers of the same challenge therefore have at most one successful consume. This mutex does not serialize credential revocation or trusted-UTC document expiry; the eventual coordinator must place those checks and challenge consumption under one shared final-decision boundary.
- Supports invalidation by principal, credential, session, request, and host trust-epoch change, plus expiry reaping.
- Treats poisoned state as unavailable and fails closed.

## WebAuthn library challenge binding

The module also exposes `bind_library_challenge` for the eventual RP adapter. The adapter must decode the exact 32-byte challenge emitted in the high-level WebAuthn library's browser options and pass those bytes to this method. The store hashes those bytes and binds them to the same full server-side context used by `issue`; it does not generate a replacement challenge. Wrong-length values and duplicate live challenge digests fail closed. Tests cover exact-value consumption, duplicate rejection, and malformed lengths.

This API does not itself parse browser options, validate base64url, or prove that the caller extracted the correct field. Those responsibilities belong to the adapter and require end-to-end tests proving that the browser-visible challenge, verifier challenge, and stored challenge are byte-for-byte identical.

## Important boundaries

1. This state is **process-local only**. Restart loses outstanding challenges. Multiple processes do not share state. No restart-safe or multi-worker replay-resistance claim is made.
2. The caller must complete WebAuthn cryptographic and semantic verification before calling `consume`. This module is not a WebAuthn verifier.
3. The caller must recheck canonical authorization-document UTC expiry, credential/principal revocation, and all other final authorization conditions at the same shared serialization boundary as challenge consumption. This prototype does not provide that cross-store boundary. A monotonic challenge deadline does not extend document expiry.
4. Durable challenge/event consumption and grant creation remain a separate later transaction. This module creates no authorization result, capability, or grant.
5. This is not a maintained HTTP handler and does not close the handler-integration gate. It is not enabled by any production path.

## Test plan in this checkpoint

The module includes unit tests for successful one-time use, replay, wrong-purpose/binding rejection without burning the legitimate challenge, exact monotonic expiry, principal/credential/session/request invalidation, trust-epoch invalidation, registration-versus-authentication purpose rules, per-request/per-principal/per-host capacity limits, invalid configuration and oversized bindings, concurrent consumption, malformed challenge length, and automatic/explicit expiry reaping.

CI must verify formatting, compilation, unit tests, Clippy, the declared Rust 1.88 MSRV, CodeQL, and dependency/license policy before this checkpoint is considered verified. A passing CI run proves this isolated code compiles and its tests pass; it does not prove WebAuthn handler integration or production readiness.

## Next gates

- Review the capacity values and lifecycle semantics at the coordinator boundary.
- Define the maintained WebAuthn verifier API and ensure the final consume operation occurs only after signature/origin/RP-ID/UP/UV/principal/document checks.
- Add handler-level registration and authentication tests, including request parsing, CSRF/cross-origin behavior, session-proof handling, and no sensitive logging.
- Define restart and multi-worker policy. If multiple workers are required, replace this map with a shared atomic store; do not emulate atomicity with per-process locks.
- Keep durable grant issuance disconnected until its transaction and expiry/revocation serialization requirements are implemented and independently reviewed.
