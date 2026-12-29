# SyntraKey durable-state security audit

**Date:** 2026-12-28 / 2026-12-29 UTC  
**Status:** Draft PR #162's full credential-record snapshot implementation and schema-v4 migration are VERIFIED by the durable-store Rust 1.89/stable format, check, test, Clippy, and audit workflow. Guardian CI, CodeQL, Debian 13 systemd acceptance, and third-party License Policy also passed at the reviewed checkpoint. The Rust 1.89 RP-service format/check/test/Clippy lane passed. The stable RP-service license gate remains BLOCKED by the existing MPL-2.0 `webauthn-rs` dependency chain; no allowlist exception was added. Independent anti-rollback remains BLOCKED / NOT IMPLEMENTED.

## Scope and reviewed checkpoints

- Structured WebAuthn candidate: PR #157, head `5777ddbf69999210219fd18b794dfe4dd909c3d7`.
- Physical Firefox acceptance harness: PR #161, head `528daff3bb7efb6f946e7ee343284f6ce9b4fc58`.
- Durable store: PR #162 branch `hardening/syntrakey-verified-store-open-20261228`; proposed schema version 4. The current base PR #161 checkpoint remains schema version 3.
- RP-service startup: current stacked implementation as present at PR #161 head.
- Anti-rollback and recovery architecture: `docs/syntrakey/atomic-authentication-and-trusted-approval-gate.md` on `design/syntrakey-atomic-authorization-transaction`.

This audit is a source review, not an independent security review, a live filesystem/power-loss test, or a production deployment assessment.

## Existing controls — VERIFIED IN SOURCE

- Durable storage requires a pre-provisioned service-owned directory with restrictive permissions; rejects symlinked state paths, unexpected database file types/owners/permissions, and hard-linked database files.
- Normal startup uses `open_existing`; a missing database is an error. Explicit `initialize_new` is separate and requires an empty directory; its caller must first establish the external trust/anti-rollback anchor.
- SQLite runtime policy checks WAL mode, `synchronous=FULL`, foreign keys, and `trusted_schema=OFF`; SQLite version is bounded.
- Schema migrations are transactional and their embedded SQL is SHA-256 checksummed.
- Authentication state commit uses `BEGIN IMMEDIATE`, conditional challenge consumption and credential-version update, durable allow/deny event insertion, and evidence append in one transaction.
- Evidence events are append-only at the SQL-trigger level. The verifier recomputes the complete chain from sequence one and checks sequence continuity, previous-digest links, and event digests. PR #162 additionally proposes dedicated credential-record snapshot events: a domain-separated digest binds credential/principal identity, credential-ID digest, public key, sign counter, backup flags, state version, revocation/creation timestamps, and optional opaque provider-state bytes. Registration, successful authentication, and credential revocation append a record snapshot in the same transaction as the mutation; migration v4 backfills all legacy credential rows, including those with a null provider-state field. Open-time verification compares every current row with its latest snapshot and rejects missing/orphaned/mismatched snapshots.
- RP-service startup currently refuses to bind IPC if SQLite integrity or evidence-chain verification fails.
- The RP service remains explicitly non-authorizing. There is no grant issuance or side-effect dispatch path.

## Findings and limitations

### F-1 — Independent anti-rollback is absent (HIGH / BLOCKING FOR PRODUCTION)

The evidence chain uses unkeyed SHA-256. It detects internal edits and gaps when the surviving chain is verified, but the local database alone cannot prove freshness. A valid suffix can be removed, or the complete database can be replaced with an older internally consistent copy, without an independent trusted checkpoint.

The existing architecture document correctly requires an independent anchor with durable compare-and-advance semantics, a pending-intent protocol, readback/reconciliation, fail-closed startup, and an offline rebootstrap procedure. None of that anchor implementation is present in this checkpoint. Do not claim rollback resistance.

### F-2 — Candidate credential envelope is not authenticated (KNOWN / ISOLATED)

The `SWA1` envelope in the structured-webauthn evaluation crate is bounded and version-tagged, but has no intrinsic authentication or anti-rollback. It is explicitly evaluation-only, not a shared persistence or IPC schema, and is not integrated into the durable store or RP service. Keep it isolated. Do not persist or trust it as a production credential record without a separately reviewed authenticated binding and migration design.

### F-3 — Store verification was a caller responsibility (HARDENING IN PR #162)

Before PR #162, `open_existing` and `initialize_new` returned a usable store after migrations and runtime configuration checks, while the RP-service main separately invoked SQLite integrity and evidence-chain verification. That protected the current service startup path, but future callers could omit those checks.

PR #162 moves both checks into the store-open boundary and removes duplicate RP-service scans. It also adds schema v4 full credential-record snapshots and proposes regression tests for direct credential-state, counter, backup-flag, public-key, and revocation-field tampering; snapshot backfill on v3-to-v4 upgrade, and v4 migration checksum integrity. A snapshot mismatch rejects the open. The backfill establishes a baseline from the BLOB present at migration time; it does not retroactively prove that the pre-v4 value was authentic. This narrows accidental/incomplete-write gaps but does not solve F-1.

### F-4 — Filesystem durability and independent recovery remain unverified

WAL plus `synchronous=FULL` is a configured SQLite policy, not proof of power-loss durability on every filesystem, controller, or device. Supported filesystem validation, crash/power-loss fault injection, backup/restore exercises, anchor loss, and recovery/rebootstrap remain separate gates.

## PR #162 change

Draft PR #162, `hardening/syntrakey-verified-store-open-20261228`, is stacked on PR #161.

- After migrations, the store constructs a private handle, runs SQLite `integrity_check`, verifies the complete local evidence chain, then verifies that each complete credential row matches its latest versioned record snapshot before returning it.
- Any failure returns an error and no usable handle.
- RP-service startup no longer repeats the same O(n) scans.
- Regression tests: corrupt an evidence row and verify `open_existing` rejects it; tamper with complete credential-record fields without changing the snapshot (provider-state bytes, sign counter, backup flags, public key, and revocation field); test v3-to-v4 full-record snapshot backfill for both populated and null provider-state rows; enforce the 256-character credential identifier limit; and reject a modified v4 migration checksum.
- README explicitly distinguishes current-state snapshot verification from full-database rewrite, freshness, and anti-rollback. Legacy v3 credentials are given an initial full-record snapshot during migration; this is not a retroactive authenticity proof.

Latest reviewed source checkpoint: `f58e5b2eb139d0cc2f5ff11484f1c687139537f3` (PR #162 head at this audit update). The schema-v4 full-record snapshot implementation, v3-to-v4 backfill, checksum regression, and Rust 1.89/stable durable-store format/check/test/clippy/audit workflow are VERIFIED. Guardian CI, CodeQL, Debian 13 systemd acceptance, and third-party License Policy passed at this head. The Rust 1.89 RP-service format/check/test/clippy matrix also passed. The stable RP-service dependency-license gate remains BLOCKED by existing MPL-2.0 dependencies in the `webauthn-rs` chain; no allowlist exception was added. Independent anti-rollback/freshness anchoring remains BLOCKED / NOT IMPLEMENTED.

## Next gated work

1. Preserve PR #162 as a draft while the stable RP-service MPL-2.0 dependency decision remains unresolved; the durable-store, Guardian CI, CodeQL, Debian 13, and license-policy checks have passed at the reviewed checkpoint, while the RP-service Rust 1.89 lane is green and the stable license gate is not.
2. Preserve the PR as draft until all exact-head checks pass and the diff is reviewed.
3. Design the independent anchor interface and failure/recovery state machine against the existing anti-rollback document. First establish supported hardware and trust boundaries on the actual Debian 13 target; do not assume TPM2 or another anchor is available.
4. Prove complete evidence coverage for every security-relevant state mutation before anchoring a digest.
5. Fault-inject every SQLite/anchor crash window, stale restore, anchor unavailable/lost/replaced, and mismatched store ID/digest.
6. Keep provider selection, credential migration, grant issuance, authorization, production service activation, and side-effect adapters disabled until their separate approvals and reviews.

## Explicit non-claims

This audit does not establish FIDO certification, production readiness, rollback resistance, independent security assurance, SOC 2 compliance, or protection against a compromised root/kernel or live authorization service.
