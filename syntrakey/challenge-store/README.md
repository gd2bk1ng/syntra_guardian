# SyntraKey Challenge Store

A bounded, process-local challenge lifecycle primitive extracted from Syntra Guardian.

## Guarantees

- 256-bit challenges from the operating-system CSPRNG; only SHA-256 digests are retained.
- Exact context binding across session, request, principal, host, audience, ceremony purpose, credential digest, trust epoch, canonical document digest, RP ID, and origin.
- Monotonic expiry, explicit bounded capacity, atomic one-time consumption, invalidation, and expiry reaping.
- Exact library-generated WebAuthn challenge binding without challenge replacement.

## Explicit limitations

This crate is **not** durable, restart-safe, or multi-process. It does not verify WebAuthn signatures, establish trusted UI integrity, check trusted UTC document expiry, serialize credential revocation/counter updates, or issue authorization grants. Callers must verify the ceremony before consuming a challenge and must coordinate challenge consumption with credential state in a future durable transaction.

The in-memory mutex serializes only operations on one ChallengeStore instance. It is not a substitute for an atomic database transaction.
