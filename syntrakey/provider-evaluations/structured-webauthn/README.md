# SyntraKey structured-webauthn compatibility evaluation

Status: **IN PROGRESS / evaluation-only**.

This package pins `structured-webauthn = 0.1.1` and tests its surface independently of the production RP service. It consumes SyntraKey's shared `ChallengeBytes` API, but it is not registered as a production provider and does not access stored credentials.

## Why this candidate is being evaluated

The current `webauthn_rp 0.3.0` candidate compiled and passed its small API probe, but its strict RustSec audit found three advisories in its dependency graph:
- `crypto-bigint 0.5.5` — RUSTSEC-2026-0387;
- `curve25519-dalek 4.1.4` — RUSTSEC-2026-0620;
- `rsa 0.9.10` — RUSTSEC-2023-0071.

The structured candidate currently declares newer major dependency lines (`ed25519-dalek 3`, `p256/p384 0.14`, `rsa 0.10`) corresponding to the patched upstream lines identified by those advisories. This is a hypothesis to verify by auditing its exact generated lockfile, not a presumption that the candidate is free of advisories.

## Compatibility and limitations

- Exact candidate release: 0.1.1.
- Declared MSRV: Rust 1.99.0. This branch tests Rust 1.99.0 and current stable separately. It does not raise the Guardian core MSRV.
- License: Apache-2.0. The upstream crate includes a NOTICE preserving the origin and licensing of code derived from `webauthn_rp`; future distribution must preserve that NOTICE as well as the Apache license.
- Upstream is pre-1.0 and may move its MSRV with patch releases. Re-check exact release metadata for every future selection.
- It advertises ML-DSA-44/65/87 in addition to Ed25519, ES256, ES384 and RS256. This broadens the algorithm surface and requires an explicit SyntraKey algorithm allowlist and compatibility review; do not accept new algorithms just because the library supports them.
- Server ceremony state is move-only/in-memory by default and should remain so in the first provider. Use bounded TTL/capacity and restart invalidation; do not enable serializable state as a shortcut.
- The probe is limited to passkey registration option/challenge construction and exact byte mapping. It does not yet prove signed registration/authentication parity, origin/RP ID enforcement, UV policy, counter semantics, BE/BS, state serialization, or migration.

## Security gate

The workflow runs exact candidate lock generation, strict RustSec audit, deny-by-default SPDX license policy, third-party license evidence generation, format, check, tests and Clippy on Rust 1.99 and stable. Any advisory, policy rejection, MSRV failure or lint/test error blocks the candidate.
