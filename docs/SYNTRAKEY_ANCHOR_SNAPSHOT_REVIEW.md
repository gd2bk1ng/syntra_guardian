# SyntraKey Anchor-Snapshot Consistency — Adversarial Review

**Status: MODEL-LEVEL FINDINGS ADDRESSED — PR #189 addressed the initial active-checkpoint, receipt, and cross-field consistency findings; PR #191 corrected a follow-up gap in validation of historical previous-checkpoint shape. Real backend/coordinator guarantees remain unimplemented and unverified.**
**Updated checkpoint:** 2026-12-30 (America/Toronto).
**Original reviewed baseline:** Guardian `main` at `1945e0b9aca0fbebd569cf054c09e659ef077414`.
**Original model source blob:** `6b18fbb298acb2e2761494e190cf28b28d4c5391`.
**Corrective PR:** [#189 — validate anchor snapshot consistency](https://github.com/gd2bk1ng/syntra_guardian/pull/189).
**Corrective PR exact head:** `c0638cfd096dfa85b305d1b6c168db1b68eb3f18`.
**Corrective merge commit:** `d42540807d8d93b13073313323f953053456b528`.

This is a model-coverage review. The in-memory crate is not a production anchor, durable backend, or deployed authorization boundary. These were not findings of an exploitable production vulnerability.

## Summary of findings and disposition

### S1 — Impossible active genesis/checkpoint shape

**Original finding:** the shared observation validator did not validate active checkpoint generation/evidence shape, allowing malformed generation-zero state to reach the normal-open equality branch.

**Disposition: ADDRESSED IN THE REFERENCE MODEL by PR #189.**

The shared validator now requires:
- generation 0 to have evidence sequence 0 and the all-zero genesis digest;
- generation greater than 0 to have evidence sequence greater than or equal to generation, because every valid transition advances the evidence sequence at least once.

Regression tests independently corrupt generation-zero sequence and digest, and test a non-genesis generation whose sequence is too small. Both startup reconciliation and live prepare resolution reject the malformed genesis cases.

### S2 — Last-committed receipt was not validated against active state

**Original finding:** a malformed receipt could be ignored by the shared validator, allowing normal-open or live-operation logic to proceed despite contradictory readback.

**Initial disposition: PARTIALLY ADDRESSED by PR #189; historical-checkpoint gap corrected by PR #191.**

PR #189 made the shared validator check a present receipt as a complete `PendingTransition`, require the receipt candidate checkpoint to equal the anchor's active checkpoint, and reject transaction-ID collision with a coexisting pending transition. That validation still had a gap: `validate_transition` checked the transition's relationship to its supplied previous checkpoint, but did not first require that the previous checkpoint itself had a structurally valid generation/evidence shape and nonzero schema version. A malformed historical checkpoint could therefore remain embedded in an otherwise valid-looking committed receipt.

PR #191 added a shared `checkpoint_shape_is_valid` invariant and applies it inside `validate_transition`, so the active checkpoint passed as the previous checkpoint is validated before transition progression is accepted. The rule requires:
- schema version to be nonzero;
- generation 0 to have evidence sequence 0 and the all-zero genesis digest;
- generation greater than 0 to have evidence sequence greater than or equal to generation.

The same validation path now protects historical `previous` checkpoints in retained commit receipts and local pending markers. Regression tests verify rejection through startup reconciliation, live prepare resolution, and the exact-operation completion gate. These are deterministic in-memory model tests, not durable-backend tests.

### S3 — Pending intent and retained receipt cross-field consistency

**Disposition: ADDRESSED IN THE REFERENCE MODEL by PR #189.**

A present receipt and pending record may legitimately coexist when the receipt represents the immediately preceding committed transition. The shared validator rejects transaction-ID reuse between them. A positive test preserves the valid prior-receipt + next-pending state; a negative test rejects collision through both startup reconciliation and live prepare resolution. Pending transition validity relative to the active checkpoint is still enforced in the respective reconciliation/resolution paths.

## Verification

PR #189 merged into Guardian `main` at `d42540807d8d93b13073313323f953053456b528`, from exact reviewed PR head `c0638cfd096dfa85b305d1b6c168db1b68eb3f18`.

The follow-up correction and crash-boundary model in PR [#191](https://github.com/gd2bk1ng/syntra_guardian/pull/191) merged from exact reviewed PR head `7d9f4d039f1b56b8ab8e202178d0f2b854c1dc76` at merge commit `9e69af81dad707112c8396bc7588ab6f65b2675f`.

Exact-head checks passed on PR #191:
- SyntraKey Rollback Anchor Model workflow #27 — Rust stable and Rust 1.88 format/check/test/Clippy;
- Guardian CI #1207 — stable and Rust 1.88;
- CodeQL #931 — Rust, C++, and Actions;
- Third-party License Policy #780.

These results verify the reference-model changes. They do not verify a durable implementation.

## Remaining implementation boundary

The model still does **not** implement:
- durable anchor receipts or durable pending records;
- SQLite reads/writes, transaction integration, or a crash-safe store;
- a real process-wide exclusive writer lease;
- trusted in-flight operation storage across actual asynchronous I/O;
- a production coordinator, authorization service, or TPM adapter;
- process termination, power-loss, filesystem, hardware, or real-backend fault injection.

The live ambiguous-prepare resolver assumes the caller holds the exact intent in trusted in-memory operation state and owns the exclusive writer lease. The model does not prove either assumption. Startup after restart continues to fail closed for an anchor-pending intent paired with old local state and no matching marker.

## Next engineering sequence

1. Represent the full coordinator lifecycle explicitly, including writer-lease ownership, retained in-flight intent, prepare/local-commit/anchor-commit/finalization, and the exact point at which success can be returned.
2. Add deterministic fault injection at every coordinator operation boundary: unavailable/untrusted backend, lost prepare/commit responses, altered snapshots, duplicate retries, restart, and local finalization failures.
3. Only after the model and coordinator contract are sufficiently complete, design a separately durable coordinator/backend and repeat the acceptance matrix with real storage and fault injection.
4. Keep authorization, grants, and external side effects behind separate explicit gates; model-level store success is not authorization.

## Safety boundary

- Keep the Debian 13 T440p TPM 1.2 test-host record separate from the MiTAC Alice Key Linux Mint development-host record. The Alice Key has no TPM exposed to Linux; physical presence remains unknown.
- Do not install or start TrouSerS.
- Do not query, create, increment, release, or otherwise modify TPM counters or NV indices.
- Do not touch active TPM counter `0x033C55B0`; its provenance and authorization owner remain unknown.
- Do not describe the in-memory model as production rollback protection, hardware acceptance, FIDO certification, or a security boundary.

## Resume checkpoint

- Current Guardian `main` baseline: `9e69af81dad707112c8396bc7588ab6f65b2675f`.
- PR #191 is merged; the initial S1–S3 findings and the historical previous-checkpoint shape gap are addressed at reference-model level only.
- Next work: explicit coordinator lifecycle and deterministic coordinator fault injection; durable storage and process-wide coordination remain unimplemented and unverified.
- Local repository checkout status/synchronization has not been verified as part of this GitHub-only work.