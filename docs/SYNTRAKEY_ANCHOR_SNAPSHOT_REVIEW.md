# SyntraKey Anchor-Snapshot Consistency — Adversarial Review

**Status: IN PROGRESS — static review identified malformed snapshot states that the reference model currently accepts. Follow-up validation and regression tests are required before backend/coordinator adoption.**
**Checkpoint:** 2026-12-30 (America/Toronto).
**Reviewed Guardian main:** `1945e0b9aca0fbebd569cf054c09e659ef077414`.
**Reviewed model source blob:** `6b18fbb298acb2e2761494e190cf28b28d4c5391` (`syntrakey/rollback-anchor-model/src/lib.rs`).
**Scope:** read-only source/protocol audit. No local checkout, TPM operation, package installation, service startup, or hardware mutation was performed.

This is a model-coverage review. The in-memory crate is not a production anchor, durable backend, or deployed authorization boundary. Findings below are not claims of an exploitable production vulnerability.

## Summary

The model now distinguishes a live ambiguous prepare response from startup recovery and retains complete transaction receipts. The audit found that the shared observation validator does not yet validate the internal consistency of all fields in an `AnchorSnapshot`.

Two malformed states can be accepted by current model paths:
1. an impossible active checkpoint at generation zero can be reconciled as `OpenNormally`;
2. a contradictory or malformed last-committed receipt can be ignored by normal reconciliation or live prepare resolution.

Because the protocol requires a coherent strongly consistent readback and defines a strict empty genesis checkpoint, these states should fail closed.

## Findings

### S1 — Impossible active genesis/checkpoint shape can be accepted

**Priority: High follow-up before backend adoption.**
**Classification: Reference-model fail-open acceptance of malformed observations; not a deployed vulnerability.**

The protocol defines the initial empty checkpoint as generation 0, evidence sequence 0, and the all-zero genesis digest. A non-genesis state must result from a valid transition; each transition advances generation exactly one and advances evidence sequence strictly.

The current `validate_observations` checks protocol version, identities, integrity flags, and nonzero schema version, but it does not validate the active checkpoint's generation/evidence shape. In `reconcile`, when no anchor pending state and no local pending marker exist, equality of the local metadata checkpoint, local evidence head, and anchor active checkpoint returns `OpenNormally`.

A reproducible malformed input is:
- correct nonzero anchor/store/backend identities;
- supported protocol and nonzero schema;
- active generation = 0, evidence sequence = 1, non-genesis digest;
- local metadata and verified evidence-head projection copied to that same malformed checkpoint;
- healthy backend, valid integrity flags, no pending record/marker.

The shared validator accepts these observations and the equality branch can return `OpenNormally`, even though this is not the protocol's genesis state and cannot be produced by the model's valid transition sequence.

**Required follow-up:** validate the active checkpoint's structural shape before any reconcile/live-resolution decision. At minimum, generation 0 must have sequence 0 and the exact all-zero genesis digest. For generation greater than zero, evidence sequence must be at least generation because every transition advances sequence by at least one. Add tests proving malformed shapes fail closed through both `reconcile` and the live resolver.

### S2 — Last-committed receipt is not checked for consistency with the active checkpoint

**Priority: High follow-up before backend adoption.**
**Classification: Reference-model acceptance of contradictory readback; not a deployed vulnerability.**

`AnchorSnapshot` is documented as one coherent readback containing active checkpoint, pending intent, last committed receipt, backend identity, and health. However, `validate_observations` does not inspect `last_committed`.

The normal reconciliation branch can therefore return `OpenNormally` when the local store matches `anchor.active` even if a supplied last-committed receipt is malformed or its candidate checkpoint differs from the active checkpoint.

Similarly, the live ambiguous-prepare resolver only checks the receipt's transaction ID when deciding whether an apparently absent pending intent may be retried. A malformed receipt with a different transaction ID can be ignored, allowing `RetrySameIntent` despite contradictory anchor readback.

**Required follow-up:** if a receipt is present, validate its complete transition and require its candidate checkpoint to equal the current active checkpoint. A malformed receipt or mismatched candidate must fail closed before `OpenNormally`, `RetrySameIntent`, or `ContinueLocalCommit` can be returned.

### S3 — Pending intent and retained receipt need cross-field consistency

**Priority: Medium; part of snapshot-shape hardening.**

After a committed transition A, a new pending transition B may coexist with receipt A while B is unresolved. That is valid only when receipt A's candidate is exactly the current active checkpoint and B's previous checkpoint is exactly that same active checkpoint. The transaction IDs must differ.

The current code validates a pending intent when its branch is selected, and it compares the expected pending intent in the live resolver. It does not validate a retained receipt against the active checkpoint or against the pending transaction ID as part of the shared snapshot validation. Thus malformed receipt/pending combinations are not uniformly rejected across all consumers.

**Required follow-up:** validate a present pending transition against active state and validate a present receipt against active state in the shared snapshot validator. When both are present, require the receipt transaction ID and pending transaction ID to differ. Preserve the valid prior-receipt-plus-new-pending case in positive tests.

## Suggested regression matrix

- Generation 0 with nonzero evidence sequence.
- Generation 0 with nonzero genesis digest.
- Nonzero generation with evidence sequence below generation.
- Malformed last-committed receipt transition.
- Receipt candidate differs from active checkpoint.
- Valid prior receipt plus valid next pending transition is accepted.
- Receipt and pending intent reuse the same transaction ID is rejected.
- The same invalid snapshots fail closed in both startup reconciliation and live prepare resolution.

## Existing verified boundary

PR #187 merged at `1945e0b9aca0fbebd569cf054c09e659ef077414`. Its exact-head model workflow (Rust stable and 1.88), Guardian CI, CodeQL, and third-party license checks passed. It adds a live ambiguous-prepare resolver, but does not create durable storage, a real process-wide writer lease, or a production coordinator.

## Safety boundary

- Keep the T440p Debian 13 TPM 1.2 test-host record separate from the MiTAC Alice Key Linux Mint development-host record.
- Do not install or start TrouSerS.
- Do not query, create, increment, release, or otherwise modify TPM counters or NV indices.
- Do not touch active TPM counter `0x033C55B0`; its provenance and authorization owner remain unknown.
- The in-memory model is not a production rollback-protection mechanism or hardware acceptance result.

## Resume checkpoint

- Main baseline: `1945e0b9aca0fbebd569cf054c09e659ef077414`.
- Reviewed model source blob: `6b18fbb298acb2e2761494e190cf28b28d4c5391`.
- PR #187 live ambiguous-prepare resolver is merged; exact-head checks passed.
- Next engineering change: shared anchor-snapshot shape/receipt validation plus deterministic regression tests for S1–S3. Preserve this review and implement as a separate small PR.
- After that: continue the wider crash-boundary and coordinator fault-injection matrix. No real durable backend or actual process-wide lease is implemented.
