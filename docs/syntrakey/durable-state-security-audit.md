# SyntraKey durable-state security audit

**Date:** 2026-12-28 / 2026-12-29 UTC  
**Status:** Read-only audit completed; verified-open hardening proposed in draft PR #162. Independent anti-rollback remains BLOCKED / NOT IMPLEMENTED.

## Scope and reviewed checkpoints

- Structured WebAuthn candidate: PR #157, head `5777ddbf69999210219fd18b794dfe4dd909c3d7`.
- Physical Firefox acceptance harness: PR #161, head `528daff3bb7efb6f946e7ee343284f6ce9b4fc58`.
- Durable store: current stacked implementation as present at PR #161 head; schema version 3.
- RP-service startup: current stacked implementation as present at PR #161 head.
- Anti-rollback and recovery architecture: `docs/syntrakey/atomic-authentication-and-trusted-approval-gate.md` on `design/syntrakey-atomic-authorization-transaction`.

This audit is a source review, not an independent security review, a live filesystem/power-loss test, or a production deployment assessment.

## Existing controls — VERIFIED IN SOURCE

- Durable storage requires a pre-provisioned service-owned directory with restrictive permissions; rejects symlinked state paths, unexpected database file types/owners/permissions, and hard-linked database files.
- Normal startup uses `open_existing`; a missing database is an error. Explicit `initialize_new` is separate and requires an empty directory; its caller must first establish the external trust/anti-rollback anchor.
- SQLite runtime policy checks WAL mode, `synchronous=FULL`, foreign keys, and `trusted_schema=OFF`; SQLite version is bounded.
- Schema migrations are transactional and their embedded SQL is SHA-256 checksummed.
- Authentication state commit uses `BEGIN IMMEDIATE`, conditional challenge consumption and credential-version update, durable allow/deny event insertion, and evidence append in one transaction.
- Evidence events are append-only at the SQL-trigger level. The verifier recomputes the complete chain from sequence one and checks sequence continuity, previous-digest links, and event digests.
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

PR #162 moves both checks into the store-open boundary and removes duplicate RP-service scans. A regression test tampers with an evidence row, closes the store, and asserts that reopening fails closed. This narrows the caller contract; it does not solve F-1.

### F-4 — Filesystem durability and independent recovery remain unverified

WAL plus `synchronous=FULL` is a configured SQLite policy, not proof of power-loss durability on every filesystem, controller, or device. Supported filesystem validation, crash/power-loss fault injection, backup/restore exercises, anchor loss, and recovery/rebootstrap remain separate gates.

## PR #162 change

Draft PR #162, `hardening/syntrakey-verified-store-open-20261228`, is stacked on PR #161.

- After migrations, the store constructs a private handle, runs SQLite `integrity_check`, then verifies the complete local evidence chain before returning it.
- Any failure returns an error and no usable handle.
- RP-service startup no longer repeats the same O(n) scans.
- Regression test: corrupt an evidence row, close the store, and verify `open_existing` rejects it.
- README explicitly distinguishes local integrity/chain verification from freshness and anti-rollback.

Exact proposed head at initial PR creation: `5c44cd400f88e28986bb18bdd69a4a4362014e0b`. CI status must be rechecked against the latest PR head before calling this change VERIFIED.

## Next gated work

1. Verify PR #162 exact-head Rust 1.89 formatting, checks, tests, Clippy, Guardian CI, license policy, and CodeQL.
2. Preserve the PR as draft until all exact-head checks pass and the diff is reviewed.
3. Design the independent anchor interface and failure/recovery state machine against the existing anti-rollback document. First establish supported hardware and trust boundaries on the actual Debian 13 target; do not assume TPM2 or another anchor is available.
4. Prove complete evidence coverage for every security-relevant state mutation before anchoring a digest.
5. Fault-inject every SQLite/anchor crash window, stale restore, anchor unavailable/lost/replaced, and mismatched store ID/digest.
6. Keep provider selection, credential migration, grant issuance, authorization, production service activation, and side-effect adapters disabled until their separate approvals and reviews.

## Explicit non-claims

This audit does not establish FIDO certification, production readiness, rollback resistance, independent security assurance, SOC 2 compliance, or protection against a compromised root/kernel or live authorization service.
