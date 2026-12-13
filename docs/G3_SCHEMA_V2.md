# Report schema v2 contract

**Status:** G3.1a schema contract, G3.1b input provenance/coverage, G3.1c stable finding identity/structured evidence, G3.1d opaque GitHub App token compatibility, and the G3.2 test/API, workflow, and incomplete-listing correctness slices are merged. G3.3 is CLOSED as bounded evaluation characterization with explicit deferred/unverified gaps. The CLI preserves schema v1 as its default and supports explicit schema-v2 output. Trusted-base policy evaluation is available only through the explicit schema-v2 CLI mode described below. The checked-in schema-v1 fixture remains the immutable historical regression reference.

## Compatibility

Guardian supports two explicitly selected report formats and two policy-source modes:

- **Legacy invocation (no format or trust flags):** emits schema v1 and evaluates Guardian's compiled-in deterministic rules. This remains the default for compatibility with existing invocations.
- **--report-format v2:** opts into schema-v2 output while continuing to use the compiled-in rules.
- **--trust-config PATH --report-format v2:** opts into schema-v2 output and trusted-base policy evaluation. The host-side trust configuration controls which repository is eligible; Guardian retrieves the policy from the pull request's exact base commit, verifies Git object and content identity, and fails closed when required trust or policy evidence cannot be established. This mode requires the scoped GitHub App installation-authentication path and does not fall back to GITHUB_TOKEN.

The CLI rejects --trust-config unless --report-format v2 is also supplied. It does not silently switch formats or mix schema-v2 fields into a schema-v1 payload.

The checked-in schema-v1 fixture remains unchanged as the historical regression reference. Keeping schema v1 as the default is an intentional compatibility choice; schema v2 is an explicit opt-in, not an automatic migration.

## Schema-v2 structure

The Rust contract is defined in `src/report_v2.rs` and exported as `syntra_guardian::report_v2`. Input collection provenance is represented by `InputCollectionStopReason` and converted into `InputCoverage` with `InputCoverage::from_snapshot`.

The explicit schema-v2 CLI path and the library builder construct a v2 report from the bounded snapshot and selected, host-established metadata. In compiled-in mode, the policy source is represented as compiled-in. In trusted-base mode, policy provenance is marked verified only after the host-side trust and exact-base Git-object/content checks succeed. The builder does not infer trust or fabricate provenance.

A v2 report contains:

- `schema_version`: fixed by the contract to 2.
- `tool`: tool name, package version, and optional build revision.
- `rule_set`: rule-set identity/version and explicit per-rule versions.
- `pull_request`: repository, number, URL, title, state, and draft state supplied by the caller.
- `commits`: base and head identifiers from the bounded snapshot.
- `policy`: source category, optional revision/hash, and explicit verification flag.
- `input`: file-list coverage, retained-file and patch counts, patch byte count/limit, collection-stop reason, and optional canonical input hash.
- `report_complete`: overall completeness, distinct from individual check outcomes.
- `checks`: rule ID/version, outcome, summary, and optional reason.
- `findings`: stable finding ID, rule ID/version, severity, classification, qualitative confidence, presentation, and structured evidence.
- `limitations`: bounded human-readable limitations.

`ReviewReportV2::from_snapshot` runs the current deterministic review engine against the exact snapshot and constructs a schema-v2 report. It does not change the CLI's schema-v1 output or the underlying detection rules. Host-derived tool, rule-set, pull-request, and policy metadata are explicit inputs; the builder does not infer trust or fabricate provenance.

## Check outcomes

- `passed`: the rule evaluated with sufficient required evidence and produced no finding.
- `findings`: the rule evaluated and produced one or more findings.
- `not_evaluated`: required evidence was unavailable or insufficient.
- `error`: the rule could not complete reliably. This is not a synonym for missing input.

When the changed-file listing is incomplete, `GDN-WORKFLOW-001`, `GDN-DEPENDENCY-001`, `GDN-TEST-001`, and `GDN-API-001` must not return `passed` merely because no matching path was observed. If no positive evidence exists, these checks return `not_evaluated` and their summaries disclose incomplete listing coverage. If available files establish a positive finding, the finding and `findings` outcome are preserved, while the summary and report completeness disclose that additional matching files may be absent. For `GDN-API-001`, missing Rust patches remain a separate reason for `not_evaluated` when no positive declaration evidence exists. This behavior is shared by the schema-v1 review engine; the serialized v1 field shape is unchanged.

For `GDN-TEST-001`, changed test-path presence is never treated as proof of source coverage. When Rust source and any test path change together, the report includes an informational path-signal finding with both source and test paths and returns `not_evaluated` because their relationship cannot be established from paths alone. A source change without a test-path change remains a warning. No Rust source change may pass only when the changed-file listing is complete; an incomplete listing without observed Rust source returns `not_evaluated`.

## Input coverage and canonical hash

`files_received` counts file records retained in the bounded snapshot; it is not an inferred total for the pull request. `patches_missing` includes files for which the GitHub API supplied no patch. `patch_bytes` counts UTF-8 bytes in retained patches only. `file_list_complete` is false when pagination or the patch-byte budget stops collection. `collection_stop_reason` distinguishes the page bound from the combined patch-byte bound.

The canonical input hash is a deterministic identifier for the captured input, not an authentication mechanism or proof that the source is trusted. It uses SHA-256 with the domain tag `syntra-guardian:review-input:v1` followed by a zero byte. Its encoding uses fixed-width big-endian 64-bit lengths and counters, explicit option markers, and exact UTF-8 bytes. The configured 1,000-file and 2 MiB patch limits are included in the encoded context. It includes pull-request metadata, completeness and stop-reason state, and every retained file's path, status, additions, deletions, and patch-presence/value. File records are sorted by all represented fields before hashing, so API response ordering does not affect the result. Hashing streams directly into SHA-256 without concatenating patch data. A hash is absent when the snapshot exceeds the configured 1,000-file or 2 MiB retained-patch bounds.

## Finding identity

Finding identity is independent of title, detail, severity, confidence, line number, hunk position, evidence excerpt, and input hash. Those fields may change without changing the logical finding's ID.

The v1 identity algorithm uses SHA-256 and the domain separator `syntra-guardian:finding:v1\\0`. Its exact canonical encoding is:

1. Domain separator bytes.
2. Algorithm version as a 32-bit unsigned big-endian integer (currently 1).
3. Rule ID as a 64-bit unsigned big-endian byte length followed by UTF-8 bytes.
4. Rule version as a 32-bit unsigned big-endian integer.
5. Rule-defined finding key as a 64-bit unsigned big-endian byte length followed by UTF-8 bytes.

Rule ID and finding key must be non-empty and each is limited to 256 UTF-8 bytes. The complete 32-byte SHA-256 digest is rendered as `sgf1:` plus 64 lowercase hexadecimal characters. The prefix makes the algorithm namespace explicit.

Current aggregate finding keys:

| Rule ID | Rule version | Finding key |
| --- | ---: | --- |
| GDN-WORKFLOW-001 | 3 | `workflow-review` |
| GDN-DEPENDENCY-001 | 2 | `dependency-manifest-change` |
| GDN-TEST-001 | 3 | `rust-source-test-path-signal` |
| GDN-API-001 | 3 | `public-rust-api-addition` |

A rule that later emits multiple independent findings must define a distinct stable key for each logical finding. Array positions and iteration order are not identity inputs.

The builder validates each generated ID against its identity inputs and rejects duplicate IDs, conflicting finding records, or a digest collision between different identity inputs. It never silently merges findings. SHA-256 is a practical collision-resistant digest, not a mathematical proof of uniqueness.

Increment a rule version when detection logic, required evidence, interpretation, or output meaning materially changes. Keep rule IDs stable.

## Structured evidence and bounds

Each `EvidenceV2` record contains a kind, optional structured location, optional excerpt, optional canonical input-hash reference, and a `truncated` flag. Evidence is an observation, not an instruction or a trusted conclusion. PR content remains untrusted data and is never executed.

Current evidence mapping:

| Rule ID | Structured evidence |
| --- | --- |
| GDN-WORKFLOW-001 | Workflow file changes and lexically matched added lines |
| GDN-DEPENDENCY-001 | Changed dependency manifest or lockfile paths |
| GDN-TEST-001 | Changed Rust source and test paths; a coverage-gap observation when no obvious test path changed |
| GDN-API-001 | Added public-declaration lines when reliably identifiable |

Missing patches are represented as `missing_patch` evidence when relevant to an existing finding. A missing patch is never represented as an empty patch. API checks that lack required Rust patch content are marked `not_evaluated` when no positive finding can be established; positive findings from available patches are retained and the report remains incomplete.

Evidence locations contain repository-relative paths, optional diff side, optional line number, and optional hunk representation. The current builder records a diff side for matched added lines but leaves line and hunk positions absent because the existing lexical scanner does not parse reliable unified-diff coordinates. It never fabricates positions.

Hard bounds:

| Resource | Limit |
| --- | ---: |
| Files considered | 1,000 |
| Combined retained patch bytes | 2 MiB |
| Evidence records per finding | 100 |
| Excerpt length | 512 UTF-8 bytes |
| Total excerpt bytes per report | 256 KiB |
| Path length | 1 KiB |
| Hunk representation | 512 UTF-8 bytes |

The current builder does not populate hunk text. Excerpts are truncated only at valid UTF-8 boundaries and set `truncated: true`. Locations with paths exceeding 1 KiB are omitted rather than shortened, and the evidence record is marked truncated. When evidence-record or report-wide excerpt limits prevent retention, the report gains a limitation and `report_complete` becomes false. A truncated report must not appear complete.

## Classification and confidence

Classification describes the method actually used; it does not imply correctness:

- `metadata`
- `lexical_heuristic`
- `syntax_aware`
- `semantic`
- `coverage`

Current workflow, test-path, and API findings are lexical heuristics. The workflow heuristic examines added lines and relevant diff context to recognize multiline permission mappings and `pull_request_target` declarations within the workflow `on:` mapping. It ignores occurrences outside that mapping, but is not a YAML parser and cannot establish effective permissions or exploitability; matched patterns are warnings, not confirmed security errors. Dependency findings are based on changed path metadata. Confidence values (`low`, `moderate`, `high`) are qualitative and are not calibrated probabilities.

## Provenance

Unknown build revision, policy revision/hash, and canonical input hash are represented as absent values. Callers must not invent them.

A policy source label, commit identifier, or content hash alone does not establish trust. `verified` may be true only when a trusted host-side verification process has actually established that property. The current compiled-in policy must be represented as `compiled_in`, with no asserted external revision or hash.

## Report completeness

A report is complete only when the underlying schema-v1 review input is complete, all schema-v2 checks are evaluated, and structured evidence was not truncated. A finding may exist while its supporting evidence is incomplete. Missing patches and evidence truncation remain visible through check status, evidence records, and report limitations.

## Staged delivery boundary

- G3.1a introduced the serializable schema types.
- G3.1b adds bounded input-coverage accounting and canonical input hashing.
- G3.1c implements versioned finding identity, duplicate/conflict validation, bounded structured evidence, and a production schema-v2 builder; merged in PR #14 with local verification and GitHub CI passed.
- G3.1d adds opaque installation-token format compatibility; merged in PR #15 with local verification and post-merge CI passed.
- G3.2 increments GDN-TEST-001 and GDN-API-001 to rule version 2 for corrected evidence interpretation; later workflow and incomplete-listing slices increment GDN-WORKFLOW-001, GDN-TEST-001, and GDN-API-001 to version 3 and GDN-DEPENDENCY-001 to version 2.
- The CLI preserves schema v1 for the legacy invocation; --report-format v2 explicitly opts into schema-v2 output.
- --trust-config PATH is accepted only with --report-format v2 and selects the host-verified trusted-base policy path.
- The v1 regression fixture remains unchanged as a historical compatibility reference.
- Policy verification, build revision, and input-hash claims remain absent unless genuinely established by the corresponding implementation path.
