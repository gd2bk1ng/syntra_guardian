# Report schema v2 contract

**Status:** G3.1a schema contract and G3.1b input provenance/coverage implemented; v2 report generation is not yet wired to the CLI.

## Compatibility

Guardian's existing review engine and CLI continue to emit schema v1 during this staged implementation. The checked-in schema-v1 fixture remains the immutable regression reference for that behavior.

The eventual v2 CLI transition is a declared breaking output change. There is no v1 compatibility mode initially. The CLI must not emit v2 semantics under a v1 schema label or a mixed payload.

## Schema-v2 structure

The Rust contract is defined in src/report_v2.rs and exported as syntra_guardian::report_v2. Input collection provenance is represented by `InputCollectionStopReason` and converted into `InputCoverage` with `InputCoverage::from_snapshot`.

A v2 report contains:

- schema_version: fixed by the contract to 2.
- tool: tool name, package version, and optional build revision.
- rule_set: rule-set identity/version and explicit per-rule versions.
- pull_request: repository, number, URL, title, state, and draft state.
- commits: base and head identifiers.
- policy: source category, optional revision/hash, and an explicit verification flag.
- input: file-list coverage, retained-file and patch counts, patch byte count/limit, collection-stop reason, and optional canonical input hash.
- report_complete: overall completeness, distinct from individual check outcomes.
- checks: rule ID/version, outcome, summary, and optional reason.
- findings: stable finding ID, rule ID/version, severity, classification, qualitative confidence, presentation, and structured evidence.
- limitations: bounded human-readable limitations.

## Contract semantics

### Check outcomes

- passed: the rule evaluated with sufficient required evidence and produced no finding.
- findings: the rule evaluated and produced one or more findings.
- not_evaluated: required evidence was unavailable or insufficient.
- error: the rule could not complete reliably. This is not a synonym for missing input.

### Input coverage and canonical hash

`files_received` counts file records retained in the bounded snapshot; it is not an inferred total for the pull request. `patches_missing` includes files for which the GitHub API supplied no patch. `patch_bytes` counts UTF-8 bytes in retained patches only. `file_list_complete` is false when pagination or the patch-byte budget stops collection. `collection_stop_reason` distinguishes the page bound from the combined patch-byte bound.

The canonical input hash is a deterministic identifier for the captured input, not an authentication mechanism or proof that the source is trusted. It uses SHA-256 with the domain tag `syntra-guardian:review-input:v1` followed by a zero byte. Its encoding uses fixed-width big-endian 64-bit lengths and counters, explicit option markers, and exact UTF-8 bytes. The configured 1,000-file and 2 MiB patch limits are included in the encoded context. It includes pull-request metadata, completeness and stop-reason state, and every retained file's path, status, additions, deletions, and patch-presence/value. File records are sorted by all represented fields before hashing, so API response ordering does not affect the result. Hashing streams directly into SHA-256 without concatenating patch data. A hash is absent when the snapshot exceeds the configured 1,000-file or 2 MiB retained-patch bounds.

### Provenance

Unknown build revision, policy revision/hash, and canonical input hash are represented as absent values. Callers must not invent them.

A policy source label, commit identifier, or content hash alone does not establish trust. verified may be true only when a trusted host-side verification process has actually established that property. The current compiled-in policy must be represented as compiled_in, with no asserted external revision or hash.

### Evidence

Evidence locations are optional where exact locations cannot be established. Line and hunk positions must remain absent when unavailable. Evidence excerpts and total report size require explicit bounds before report generation is wired to the CLI.

### Finding identity

The finding_id field is reserved for a deterministic identifier defined in G3.1c. Its algorithm and canonical identity inputs must be documented and tested before production findings populate it. Display text and unstable line numbers must not be the sole identity inputs.

### Classification and confidence

Classification describes the method actually used (for example, a lexical heuristic); it does not imply semantic analysis. Confidence is qualitative and is not a calibrated probability.

## Rule-version policy

All existing rule IDs begin at version 1:

| Rule ID | Version |
| --- | ---: |
| GDN-META-001 | 1 |
| GDN-DIFF-001 | 1 |
| GDN-WORKFLOW-001 | 1 |
| GDN-DEPENDENCY-001 | 1 |
| GDN-TEST-001 | 1 |
| GDN-API-001 | 1 |

Increment a rule version when detection logic, required evidence, interpretation, or output meaning materially changes. Keep rule IDs stable.

## Staged delivery boundary

G3.1a introduced the serializable schema types. G3.1b adds bounded input-coverage accounting and canonical input hashing. The staged boundary remains:

- the CLI continues to emit schema v1;
- finding IDs and production structured evidence remain reserved for G3.1c;
- existing rule behavior is unchanged;
- policy verification and build-revision claims remain absent unless genuinely established.

The v1 regression fixture remains unchanged. Schema-v2 input provenance can be derived from the exact bounded `PullRequestSnapshot` through `InputCoverage::from_snapshot`; this does not imply that the CLI has migrated to schema v2.
