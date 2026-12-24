# Phase B Anchor Operating Profiles and Offline Recovery Boundary

**Status:** PROPOSED / DESIGN ONLY — no backend selected and no recovery implementation authorized.
**Date:** 2026-12-23
**Parent:** `PHASE_B_BACKUP_RESTORE_ANTIROLLBACK_PROTOCOL.md`

## Purpose

Make the operational consequence of an unavailable independent anti-rollback anchor explicit. This record does not select a cloud witness, TPM, secure element, FIDO authenticator, or other backend. It prevents an offline installation from silently treating a database-local value as an independent freshness proof.

## Evidence available for the current target

The latest read-only host probe found neither `/dev/tpm0` nor `/dev/tpmrm0`, and `tpm2-tools` was not installed. This establishes only that the expected TPM device nodes/tools were not exposed in that probe. It does not prove that firmware has no TPM, that no sysfs TPM interface exists, or that another hardware-backed mechanism is impossible. No FIDO authenticator was connected or inspected. A FIDO/WebAuthn authenticator is not assumed to provide a monotonic anti-rollback counter.

The isolated SQLite store's evidence chain is unkeyed and its head is stored in the same database. It detects internal inconsistency but cannot independently distinguish the latest database from a self-consistent older snapshot.

## Operating profiles

### Profile A — `ANCHOR_REQUIRED` (high-assurance admission profile)

- A separately protected, authenticated, monotonic anchor is mandatory before the store may admit authorization-sensitive operations.
- The anchor must be outside the SQLite database's rollback domain and must provide the transaction reconciliation contract defined in the parent protocol.
- If the anchor is absent, unavailable, unauthenticated, behind/ahead ambiguously, or reports a pending transaction that cannot be reconciled, the service remains fenced. No authorization, grant issuance, replay-sensitive consumption, or external effect may proceed.
- A local sidecar, second database, file MAC key stored beside the database, wall-clock timestamp, or unkeyed hash chain is not an acceptable substitute.
- This profile makes no claim of availability while disconnected from its independent anchor unless a separately reviewed hardware backend is proven to satisfy the same contract.

### Profile B — `OFFLINE_RECOVERY_ONLY` (data recovery, not anti-rollback)

- This profile may preserve an unanchored snapshot for forensic inspection or controlled data recovery, but it is not a rollback-resistant recovery point.
- It must not resume authorization using restored grants, challenges, credentials, replay markers, trust decisions, or cached approvals from that snapshot.
- Before any return to service, an independently authorized recovery ceremony must establish a new trust epoch and authority state, rotate/revoke affected keys and credentials, invalidate all pre-recovery challenges/grants/replay state, enroll a fresh maintainer authority, and record the recovery in an independently protected durable record.
- The ceremony must prove that old authority material cannot authorize after recovery. If that proof depends on state contained only in the restored snapshot, the ceremony is insufficient and service remains blocked.
- Without an independently protected record/authority capable of establishing a new generation, this profile permits inspection only; it does not permit service reactivation.
- Offline rebootstrap is a destructive trust reset, not an alternative implementation of monotonic anti-rollback and not a way to bless an older snapshot as current.

## State transition requirements

| Condition | Required state |
|---|---|
| Independent anchor verified and exact database checkpoint agrees | Eligible for normal admission, subject to all other checks |
| Anchor unavailable or unsupported | `ANCHOR_UNAVAILABLE`; admission blocked |
| Anchor/database generation or head mismatch | `ANCHOR_MISMATCH`; admission blocked |
| Anchor transaction pending or ambiguous | `ANCHOR_PENDING`; admission blocked pending exact reconciliation |
| Unanchored backup opened for inspection | `RECOVERY_INSPECTION_ONLY`; no authorization/effects |
| Offline rebootstrap incomplete or cannot invalidate old authority | `RECOVERY_BLOCKED`; no admission |
| New trust epoch and independently recorded authority established | Eligible for a separately reviewed activation decision; never automatic |

These are protocol labels for design and tests, not implemented runtime states.

## Decision gates still open

1. Determine whether any supported target can provide a hardware-backed monotonic primitive and document its threat model, provisioning, reset behavior, anti-cloning, rollback resistance, and failure semantics.
2. If not, assess whether a separately protected local appliance or external witness is acceptable. Network dependence conflicts with a strict offline operating requirement and must be an explicit product decision, not an implicit dependency.
3. Define the independent operator recovery authority and out-of-band record for offline rebootstrap, including key custody, separation of duties, revocation coverage, and recovery drill evidence.
4. Specify transaction prepare/commit/reconciliation ordering and test every crash boundary before implementation.
5. Obtain independent security review and explicit product acceptance of availability, rollback exposure, and recovery trade-offs.

## Non-goals and prohibitions

- No assumption that the current host has a usable TPM or monotonic counter.
- No assumption that a USB/FIDO key supplies the required counter.
- No automatic fallback from `ANCHOR_REQUIRED` to `OFFLINE_RECOVERY_ONLY`.
- No restore-time lowering of a trust epoch or anchor generation.
- No resumption of authorization from an unanchored or stale backup.
- No changes to store schema, dependencies, credentials, key material, service permissions, live databases, or dispatch/effect paths.

## Acceptance criteria for a future implementation

- Backend capability and failure semantics are independently evidenced on each supported hardware profile.
- State transitions and crash reconciliation are modelled and tested, including power-loss boundaries where the platform permits meaningful testing.
- Stale backups cannot resume old credentials, grants, challenges, or replay state.
- Offline recovery requires a separately authenticated authority and demonstrably invalidates old authority material.
- Tests prove fail-closed behavior for missing, reset, cloned, stale, unavailable, and ambiguous anchor states.
- Operator documentation distinguishes integrity, backup consistency, freshness, and availability claims.

**Current outcome:** no backend selected. `ANCHOR_REQUIRED` is the only profile eligible for an anti-rollback claim. `OFFLINE_RECOVERY_ONLY` is inspection/rebootstrap-only and cannot be represented as anti-rollback. All implementation remains blocked on the decision gates above.
