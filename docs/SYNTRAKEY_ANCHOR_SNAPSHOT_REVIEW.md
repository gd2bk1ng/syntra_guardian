# SyntraKey Anchor-Snapshot Consistency — Adversarial Review

**Status: MODEL-LEVEL FINDINGS ADDRESSED — the three findings below were addressed by PR #189 in the deterministic in-memory reference model. Real backend/coordinator guarantees remain unimplemented and unverified.**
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

**Disposition: ADDRESSED IN THE REFERENCE MODEL by PR #189.**

The shared validator now validates a present receipt as a complete `PendingTransition` and requires the receipt candidate checkpoint to equal the anchor's active checkpoint. Malformed transition and candidate/active mismatch regressions prove rejection.

### S3 — Pending intent and retained receipt cross-field consistency

**Original finding:** a committed receipt and current pending record could be supplied with a reused transaction ID; shared validation did not reject this contradictory pair uniformly.

**Disposition: ADDRESSED IN THE REFERENCE MODEL by PR #189.**

A present receipt and pending record may legitimately coexist when the receipt represents the immediately preceding committed transition. The shared validator now rejects transaction-ID reuse between them. A positive test preserves the valid prior-receipt + next-pending state; a negative test rejects collision through both startup reconciliation and live prepare resolution. Pending transition validity relative to the active checkpoint is still enforced in the respective reconciliation/resolution paths.

## Verification

PR #189 merged into Guardian `main` at `d42540807d8d93b13073313323f953053456b528`, from exact reviewed PR head `c0638cfd096dfa85b305d1b6c168db1b68eb3f18`.

Exact-head checks passed:
- SyntraKey Rollback Anchor Model workflow #21 — Rust stable and Rust 1.88 format/check/test/Clippy;
- Guardian CI #1199 — stable and Rust 1.88;
- CodeQL #923;
- Third-party License Policy #772.

These results verify the reference model change. They do not verify a durable implementation.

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

1. Extend deterministic model coverage across every protocol crash boundary: before/after prepare, before/after SQLite commit, local-marker readback, before/during/after anchor commit, local metadata finalization, and final success return.
2. Represent a coordinator lifecycle explicitly enough to prove no authorization, grant, or side effect can escape before the final anchored checkpoint is read back.
3. Add deterministic failure injection for backend unavailable/untrusted state, lost prepare/commit responses, malformed snapshots at each boundary, duplicate retries, and restart.
4. Only after the model and coordinator contract are sufficiently complete, design a separately durable coordinator/backend and repeat the acceptance matrix with real storage and hardware.

## Safety boundary

- Keep the Debian 13 T440p TPM 1.2 test-host record separate from the MiTAC Alice Key Linux Mint development-host record. The Alice Key has no TPM exposed to Linux; physical presence remains unknown.
- Do not install or start TrouSerS.
- Do not query, create, increment, release, or otherwise modify TPM counters or NV indices.
- Do not touch active TPM counter `0x033C55B0`; its provenance and authorization owner remain unknown.
- Do not describe the in-memory model as production rollback protection, hardware acceptance, FIDO certification, or a security boundary.

## Resume checkpoint

- Current main baseline: `d42540807d8d93b13073313323f953053456b528`.
- PR #189 is merged; S1–S3 above are addressed at model level only.
- Next work: expand the deterministic crash-boundary/coordinator fault-injection matrix; keep real durability and process-wide coordination explicitly unverified.
- Local repository checkout status/synchronization has not been verified as part of this GitHub-only work.
