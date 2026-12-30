# SyntraKey Rollback-Anchor Model — Adversarial Review

**Status: IN PROGRESS — the three original model-level findings are addressed by merged PR #186. The live ambiguous-prepare-response path and production coordinator/backend remain unimplemented and unverified.**
**Checkpoint:** 2026-12-30 (America/Toronto).
**Current Guardian `main` baseline:** `a08f311ab22d8189641b890f413abbdf3dffd302`.
**Original reviewed model source blob:** `ec453d200c962af95e874b21febf42097c6bf20c` (PR #181).
**Hardened model source blob:** `a56ca064182765a2e5719dab716b32fc8c89d405` (current `main`).
**Corrective implementation:** PR #186 exact head `919d7e3d174ec3b9038f5cd1c6508aca9a21617a`, merged at `a08f311ab22d8189641b890f413abbdf3dffd302`.
**Scope:** static source/protocol review and model-level follow-up. No local checkout, TPM command, counter/NV operation, service startup, package installation, or hardware mutation was performed.

This review concerns a deterministic in-memory reference model, not a production rollback-anchor backend. The crate performs no durable storage, cryptography, TPM, filesystem, SQLite, or authorization operations.

## Summary

PR #181 established an executable reference model with full-checkpoint compare-before-prepare, a single pending intent, idempotent operations, generation advancement, local recovery observations, and fail-closed stale-state handling. Its exact-head model workflow, Guardian CI, CodeQL, and third-party license checks passed.

The static adversarial review recorded three follow-up findings:
- R1: the next-transition path did not model the local-finalization barrier.
- R2: committed local pending markers were not validated as complete transitions.
- R3: the post-commit receipt did not retain the full prepared intent, including `batch_digest`.

PR #186 addressed these at the reference-model/protocol level. The exact-head Rust stable and Rust 1.88 model workflow, Guardian CI, CodeQL, and third-party license checks all passed before merge. These changes improve the testable model; they do not create a production coordinator or prove durable-backend behavior.

## Original findings and disposition

### R1 — Local-finalization barrier

**Original classification:** missing modelled invariant; not a deployed vulnerability.

**Disposition: ADDRESSED IN THE REFERENCE MODEL; integration remains unverified.**

The original `MemoryAnchor::prepare` primitive could accept another pending transition after a prior commit had cleared `pending`, even while the local database still needed checkpoint finalization. A newer commit could overwrite the single most-recent commit receipt.

PR #186 added `prepare_after_reconciliation`. It reads the model snapshot, calls `reconcile`, and admits a new prepare only when the result is exactly `RecoveryAction::OpenNormally`. Pending recovery actions and reconciliation errors keep the reference coordinator path locked. A regression test checks that another transition is rejected both while an anchor intent is pending and after anchor commit while the local marker still requires finalization; only exact finalized local state admits the next prepare.

**Boundary:** this is a reference helper, not a real SQLite/process coordinator. It accepts a caller-supplied local snapshot and uses Rust mutable access to the in-memory model; it does not acquire a process-wide writer lease, read SQLite, or force every future caller to use the gate. A production coordinator must enforce the exclusive writer lease and route every security-relevant mutation through equivalent reconciliation.

### R2 — Complete committed-marker validation

**Original classification:** fail-closed validation hardening.

**Disposition: ADDRESSED IN THE REFERENCE MODEL.**

The committed-local-marker branch now calls `validate_transition(marker.previous, marker)` before comparing it with the active checkpoint and committed receipt. The complete local marker must equal the receipt's complete transition. Added negative coverage includes a modified batch digest and malformed transaction ID, protocol/store identity, generation, sequence, evidence digest, and schema version.

### R3 — Exact receipt-to-intent binding

**Original classification:** protocol/receipt contract clarification.

**Disposition: ADDRESSED IN THE IN-MEMORY MODEL; DURABLE BACKEND PROOF REMAINS UNVERIFIED.**

PR #186 replaced the transaction-ID-only receipt with `CommitReceipt`, retaining the complete `PendingTransition`: transaction ID, previous checkpoint, candidate checkpoint, and batch digest. Post-commit reconciliation requires exact equality between this receipt and the local pending marker. The protocol now requires a durable backend receipt to bind the exact intent (or provide an equivalent proof); a transaction ID alone is insufficient.

**Boundary:** the Rust receipt is explicitly an in-memory representation. A real backend must independently prove authentication, durable persistence, reset/replacement behavior, complete intent binding, and unambiguous readback after lost responses.

## Remaining finding — ambiguous prepare response

**Status: OPEN FOLLOW-UP; conservative fail-closed behavior exists, but live-operation recovery is not modelled separately from startup recovery.**

The protocol requires readback after an ambiguous prepare response. Consider a prepare request that is durably accepted by the backend but whose response is lost before the local SQLite candidate transaction begins:

- anchor active checkpoint remains the previous checkpoint;
- anchor pending record contains the exact prepared intent;
- local metadata and evidence head remain at the previous checkpoint;
- no local pending marker exists yet.

The current startup-oriented `reconcile` decision maps anchor-pending plus old local state/no marker to `OfflineRecoveryRequired`. This is appropriate after a process restart when the system cannot prove which live operation owned the intent. It is also the current result for a still-running coordinator that may retain the exact original intent in trusted in-memory operation state. The API does not distinguish those two contexts.

This is safe against silently proceeding with an unknown intent, but may unnecessarily abandon an operation whose exact intent and exclusive writer ownership remain provable in the same live process. The protocol's ambiguous-prepare readback requirement deserves a dedicated model path rather than weakening startup recovery.

**Required next design/test slice:**
1. Add a distinct live-operation resolution function that receives the exact expected `PendingTransition` retained by the in-flight coordinator.
2. Permit continuation only when backend readback matches that exact pending intent and the local store is still exactly at its previous checkpoint with no candidate marker; preserve the same transaction ID and never synthesize a replacement.
3. Reject a different pending intent, changed backend/anchor/store identity, unexpected local marker/head, or unavailable/untrusted backend.
4. Keep startup reconciliation unchanged: after process restart, an anchor pending record with old local state and no matching marker remains offline-recovery/fail-closed unless independently trusted durable operation evidence is introduced.
5. Test lost prepare response, duplicated prepare response, exact and altered intent, process restart, local commit already completed, backend no-pending/old-active response, and attempts to use a new transaction ID for the unresolved operation.

The exact conditions under which a live process may continue must be tied to trusted in-flight operation state and an exclusive writer lease. Do not infer liveness merely from a matching transaction ID supplied by an untrusted caller.

## Remaining coverage boundary

PR #181 and PR #186 still do not implement:
- a durable anchor backend;
- a production SQLite transaction coordinator;
- an actual process-wide or cross-process writer lease;
- real process termination, filesystem fault, or power-loss injection;
- end-to-end crash/restart testing on the target filesystem;
- a TPM adapter or authorization boundary.

The reference model is a useful state-machine test oracle, but passing its tests is necessary rather than sufficient for backend selection or any rollback-resistance claim.

## Recommended order

1. Implement and adversarially test the distinct live ambiguous-prepare resolution path while preserving fail-closed startup behavior.
2. Extend deterministic tests across all documented prepare, SQLite commit, anchor commit/readback, local finalization, lost-response, and restart boundaries.
3. Design the real coordinator and durable-store interaction with an enforceable writer lease and no mutation before anchor preparation.
4. Only then evaluate durable backend candidates; repeat the full fault-injection matrix on each candidate.
5. Do not claim production rollback resistance until an independently reviewed backend passes the real storage, reset/replacement, authorization, recovery, and hardware acceptance gates.

## Safety boundary

- Do not install or start TrouSerS for this work.
- Do not query, create, increment, release, or otherwise modify TPM counters or NV indices.
- Do not touch active T440p counter `0x033C55B0`; its provenance and authorization owner are unknown.
- Keep the Debian 13 T440p Syntra OS test-host record separate from the MiTAC Alice Key Linux Mint 22.3 development-host record. The latter has no TPM exposed to Linux; physical TPM presence remains unknown.
- Do not describe the reference model, PR #186, or any current candidate as production rollback protection, FIDO certification, or a security boundary.

## Autosave / resume checkpoint

- Current Guardian `main`: `a08f311ab22d8189641b890f413abbdf3dffd302`.
- PR #181 original model: `a7d94ddab9f5359832f823cd4d3a76b0eb6e62ec`; original source blob `ec453d200c962af95e874b21febf42097c6bf20c`.
- PR #186 hardening: exact head `919d7e3d174ec3b9038f5cd1c6508aca9a21617a`; merge commit `a08f311ab22d8189641b890f413abbdf3dffd302`.
- PR #186 exact-head checks passed: model workflow #11 (stable and Rust 1.88), Guardian CI #1186, CodeQL #910, Third-party License Policy #759.
- Next task: model the distinct live ambiguous-prepare-response path without relaxing startup fail-closed behavior.
- Local worktree/branch alignment has not been inspected or synchronized in this checkpoint.
- No TPM command, counter/NV operation, service startup, package installation, or hardware mutation occurred.
