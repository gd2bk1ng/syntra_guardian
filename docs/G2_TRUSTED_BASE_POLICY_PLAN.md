# G2 — Trusted-Base Policy Loading: Design and Implementation Plan

**Status (2026-12-13, post-merge):** G2-P0/P1/P2 are merged to `main`. PRs #55–#58 were merged in dependency order using rebase; resulting `main` is `2c7d238fb54a8246fdbc484bc229b5126c3527a0`, and post-merge CI run [#271](https://github.com/gd2bk1ng/syntra_guardian/actions/runs/49169805239) completed successfully. The CLI now supports explicit trusted-base policy evaluation with `--trust-config PATH --report-format v2`; the legacy invocation without those flags remains schema v1 and compiled-in-rule only. Two controlled live SHA-256 smoke tests passed on pre-merge stack heads `34e7131cbea1991d47708aa3d50334803927c478` (2026-12-12) and `3034ced4f1086c33ac1c405af62ac82f9baeed5f` (2026-12-13), against the same dedicated private repository and PR. The second exercised installation-suspension parsing and bounded-pagination hardening. These are two observations of one fixture on pre-merge code checkpoints, not independent repository/installation coverage or a live run on the final post-merge `main` SHA. Branch-protection/ruleset status for the smoke fixture remains `not_checked`; broader operational coverage remains outstanding. Merge was explicitly approved and completed; this section does not claim a release or SOC 2 attestation.
**Historical design baseline:** `main` at `36f49c2d91860ee017aa0f0878e20ebe56e7a0d3` was the G2-P1-only state before G2-P2 integration. It has been superseded by the G2-P2 merge checkpoint recorded above. This status header is a dated G2 milestone snapshot: `2c7d238fb54a8246fdbc484bc229b5126c3527a0` is the historical PR #58 integration commit, not the current repository HEAD. Main subsequently advanced through PR #63 and the sequential PR #64–#71 maintenance/documentation merges to `b419c49a311302cdcdc1b03e7e0ff88d74ad8237` (2026-12-14); see `docs/ROADMAP.md` for current G3.4 and release-gate status.
**Scope:** Establish a verifiable, fail-closed source for repository policy at the pull request's actual base commit. Preserve Guardian's compiled-in security invariants and read-only behavior.

## 1. Current verified state

- `src/lib.rs` defines `PolicyOrigin`, `PolicyProvenance`, and provenance-shape validation. These report types do not retrieve policy or establish trust.
- The merged `policy_loader` module retrieves a policy blob through the exact base commit/tree path and verifies Git object identity and decoded content. The loader is a library boundary; it depends on a caller-supplied bounded transport and does not authenticate GitHub itself.
- In explicit trusted-base mode, `src/main.rs` obtains the pull request's exact `base.sha`, invokes the verified loader, binds policy retrieval to the host trust entry and target repository identity, then parses and evaluates the policy. The legacy invocation does not load a target policy.
- The legacy/default review path evaluates compiled-in deterministic rules and identifies that source as `Guardian compiled-in deterministic rules`. Trusted-base target-policy checks are additive; they cannot weaken Guardian's global security invariants.
- `docs/POLICY_MODEL.md` distinguishes Guardian's own trust policy from target-repository policy. A target repository's policy must never weaken Guardian's global security boundary.
- The legacy/default CLI invocation emits schema v1. The explicit trusted-base invocation requires both `--trust-config PATH` and `--report-format v2` and emits schema v2 with target-policy provenance; a global default-output migration is not implied.
- On `main`, the App installation preflight verifies the configured installation ID, requires explicit `suspended_at: null`, and requires `contents: read` plus `pull_requests: read`; GitHub Metadata remains baseline read access. The resulting installation token is scoped to the single requested repository and accepts only the required read-only permissions. Any new GitHub API access must preserve redirect rejection, bounded responses, and finite timeouts.

## 2. Security distinction — two policy domains

These domains must remain separate:

1. **Guardian security invariants:** Rules governing Guardian's own authority, credential handling, untrusted-input treatment, network behavior, and prohibited actions. These remain compiled into the trusted Guardian program for this milestone. A repository policy file must never override or weaken them.
2. **Target-repository review policy:** Project-specific review expectations (for example, protected paths, required checks, architecture constraints, or dependency rules). This is the candidate for loading from the PR's base commit.

Do not call target-repository policy the source of Guardian's global security policy. Do not allow a PR's proposed head revision to supply policy for its own evaluation.

## 3. Approved trust anchor — host-controlled local allowlist

**Decision: use an explicit host-controlled local allowlist for the first implementation. Defer GitHub ruleset/branch-protection verification to a separate enhancement.**

The allowlist is an operator's trust decision, not evidence that GitHub branch protection is enabled. Guardian must never describe an allowlisted ref as protected or ruleset-verified unless a later, separately implemented verification mechanism obtains authoritative evidence.

The trust configuration must be stored outside the target checkout and must not be read from PR-controlled files, environment data supplied by the PR, or the PR head. **Approved invocation: the operator supplies an explicit `--trust-config PATH` CLI argument.** There is no implicit discovery, environment-variable fallback, or repository-local fallback. A missing argument, missing/unreadable file, non-regular file, symlink, or insecure permissions is a hard configuration error.

On Unix-like systems, the initial implementation should require the file to be owned by the effective user running Guardian and reject group- or world-writable mode bits. Open the file without following a final-component symlink, then validate the opened file descriptor with metadata checks to reduce path-swap/TOCTOU risk. Parent-directory trust and non-Unix platform semantics must be specified and tested before claiming equivalent guarantees on those platforms. Do not silently relax checks when ownership or mode information is unavailable.

### 3.1 Proposed version-1 allowlist shape

Use strict TOML for the host configuration. This is a proposal for G2-P0 review, not an existing implementation:

```toml
version = 1

[[trusted_repositories]]
repository_id = 123456789
allowed_base_refs = ["refs/heads/main"]
policy_path = ".guardian/policy.toml"
max_policy_bytes = 65536
```

Contract:

- `repository_id` is the immutable numeric GitHub repository ID, not an owner/name string or URL.
- `allowed_base_refs` is a non-empty list of exact fully qualified refs. No wildcard, prefix, regex, branch-name-only, or implicit default-branch matching.
- A repository/ref pair is trusted only when both the numeric repository ID and exact base ref match one entry.
- Duplicate repository entries, duplicate refs, unknown fields, duplicate TOML keys, unsupported versions, empty values, invalid refs, and conflicting entries are rejected.
- The policy path is a host-configured, repository-relative path. It must be normalized, non-empty, and contain no absolute path, traversal component, empty component, or ambiguous encoding. It is never taken from PR metadata or the policy document.
- `max_policy_bytes` is bounded by a compiled-in hard ceiling; configuration may lower the limit but cannot raise it. Proposed initial default: 65,536 bytes (64 KiB).
- An absent allowlist entry means untrusted. There is no implicit trust for public repositories, the default branch, forks, or same-owner repositories.

The example repository ID is illustrative and must not be copied into production configuration.

### 3.2 Proposed target policy location and schema boundary

Propose `.guardian/policy.toml` as the initial conventional path. The operator-controlled allowlist entry remains authoritative for the path; the convention is only a suggested value and does not permit Guardian to search alternate paths.

The target policy should use strict, versioned TOML with a required top-level schema version. G2-P0 must define the actual supported rule fields and their semantics before implementation. Do not invent or silently accept policy directives outside that reviewed rule surface. The parser must reject unknown fields, duplicate keys, unsupported versions, invalid values, unbounded collections/strings, and executable or dynamically interpreted content.

Initial policy limits:
- Maximum exact source size: 64 KiB by default, with a lower operator-configured value allowed and a compiled-in hard ceiling.
- Bounded rule count and string lengths, to be specified alongside the rule schema.
- No includes, imports, remote references, macros, scripts, or policy-defined code.
- Deterministic parsing and deterministic rule ordering.
- SHA-256 over the exact bounded bytes that are parsed and evaluated.

The rule schema and semantics remain a G2-P0 design item; a path and parser format alone do not authorize policy evaluation behavior.


### 3.3 Approved initial target-policy schema — version 1

**Decision: use exact-path review requirements as the only policy directive in the first version.** The conventional path is `.guardian/policy.toml`, selected exclusively by the host-controlled allowlist. The policy file has this minimal shape:

```toml
version = 1
review_required_paths = [
  "src/auth.rs",
  "crates/guardian/src/policy.rs",
]
```

Schema and validation contract:

- `version` is required and must equal integer `1`.
- `review_required_paths` is required and must be an array of strings. An empty array is valid and means no additional path-specific review requirements.
- Each entry is an exact, case-sensitive, repository-relative POSIX path compared to the changed-file `filename` supplied by the host adapter. Matching is literal; there are no globs, prefixes, regular expressions, path expansion, case folding, or Unicode normalization.
- Reject empty paths, absolute paths, leading/trailing whitespace, empty path components, `.` or `..` components, backslashes, NUL/control characters, and duplicate entries. Reject glob metacharacters rather than interpreting them.
- Bound the list to at most 256 entries and each UTF-8 path to at most 512 bytes. The complete policy remains subject to the 64 KiB default source-byte bound and compiled-in hard ceiling.
- Reject unknown fields, duplicate TOML keys, unsupported versions, wrong value types, invalid paths, and limit violations. No defaults may silently repair malformed input.
- No severity override, suppression, allow/deny expression, required-check declaration, arbitrary rule identifier, external reference, or executable content is supported in v1.

Evaluation semantics:

- Add one deterministic check, `GDN-POLICY-001`, to report whether any configured exact path appears in the changed-file list.
- Each matching path produces a warning finding titled "Configured review-required path changed", with the exact matching path as evidence. This is a request for human review only; it is not a merge block, access-control decision, vulnerability assertion, or proof that the change is unsafe.
- If no configured path matches and the changed-file listing is complete, the check is `passed`.
- If no configured path matches but the changed-file listing is incomplete, the check is `not_evaluated`; Guardian must not claim that no required path changed.
- If one or more configured paths match in an incomplete listing, report the observed warning finding(s) and retain the overall input-incomplete limitation. A positive observed match remains valid evidence even when the listing is incomplete.
- An empty requirement list passes with an explicit summary that no additional exact-path requirements are configured; it does not disable or weaken Guardian's compiled-in checks.
- The first version compares the current changed-file path reported by GitHub. Rename-source matching is not claimed because the current snapshot model does not preserve the previous filename. Rename-aware policy matching requires a separately reviewed model change.
- Policy evaluation is additive. It cannot remove, downgrade, suppress, or alter any compiled-in Guardian finding or security invariant.

This small schema deliberately avoids directives that the current engine cannot substantiate, including CI status requirements, semantic API constraints, dependency allowlists, test-coverage claims, and branch-protection assertions.

## 4. Trust establishment and exact-revision retrieval

A PR's `base.sha` is the immutable revision selector, but its presence or valid hexadecimal shape alone does not prove that the base is trusted.

Before policy is used, the host adapter must establish all of the following:

- The canonical repository numeric ID returned by GitHub matches an allowlist entry.
- The PR base ref is an exact allowed fully qualified ref for that repository.
- The base commit identifier is well-formed and is the exact base SHA returned by the PR metadata response.
- The policy bytes are fetched from that exact immutable base commit, never from the PR head, a moving default branch, a tag that can move, or an unqualified contents URL.
- The fetched Git object is a regular file at the exact configured repository path. Reject symlinks, submodules, unexpected object types, path ambiguity, and any mismatch between the selected tree entry and fetched blob.
- The policy content hash is computed over the exact bounded bytes that are parsed and evaluated.
- Every required lookup, validation, and parsing step succeeds. Otherwise policy loading fails closed and no successful/complete policy-backed review is emitted.

The allowlist establishes operator-configured trust in a repository/ref pair only. GitHub PR metadata does not prove branch protection. Do not claim branch protection has been verified unless Guardian later obtains and validates authoritative ruleset/branch-protection evidence with sufficient permissions.

## 5. Retrieval and parsing constraints

The implementation design must specify:

- Exact-commit retrieval using GitHub Git objects/tree data or an equivalently strong method that proves the file is a regular blob at the selected commit.
- Redirects disabled; existing request timeouts and response-size limits retained or tightened.
- A small fixed maximum policy byte size, checked before parsing and enforced by both the host configuration's lower limit and a compiled-in ceiling.
- Strict versioned TOML for both host trust configuration and target policy, with unknown fields rejected, bounded collections/strings, and no executable expressions or dynamic code.
- Duplicate-key behavior that cannot silently select a different policy value.
- Deterministic parsing and canonical rule ordering where relevant.
- SHA-256 content digest over the exact source bytes. Reuse an existing vetted digest primitive if appropriate; avoid adding a dependency without need.
- No caching in the first implementation. Cache identity, invalidation, and stale-policy behavior are separate design work.

Do not fetch or interpret policy from changed-file patches. Do not follow repository-provided URLs or references while resolving policy.


### 5.1 Exact Git-object retrieval contract

The host adapter must resolve the configured path from the commit object selected by the PR's exact `base.sha`:

1. Fetch the commit object for that exact SHA and obtain its root tree identity. Reject a missing commit, malformed response, or commit response whose SHA does not equal the requested base SHA.
2. Split the host-configured normalized policy path into validated path components. Walk the Git tree one component at a time using non-recursive tree lookups. At each level require exactly one entry with the exact component name; reject duplicate/ambiguous matches, missing entries, unexpected object types, and malformed tree data.
3. Every intermediate component must be a tree entry with tree mode/type. The final component must be a regular blob entry. Accept only regular-file modes `100644` and `100755`; reject symlink mode `120000`, submodule mode `160000`, directories, and all unknown modes/types.
4. Fetch the final blob by the exact blob SHA from the selected tree entry. Require the returned blob SHA to match that tree entry, validate the declared and decoded sizes against the configured limit and compiled-in ceiling, and reject invalid base64 or malformed object metadata.
5. Compute SHA-256 over the exact decoded bytes that will be parsed. Record the Git blob identity and SHA-256 separately: the Git object identifier and the content digest are different provenance values and must not be conflated.
6. Parse only those exact bounded bytes. No later fetch, moving ref lookup, PR-head lookup, alternate path search, or cache substitution may change the selected policy source.

All requests retain the existing no-redirect behavior, bounded response handling, and finite connect/read/write timeouts. Each tree/blob response must have its own strict response-size bound; the implementation must not use recursive tree retrieval or accept a response merely because the HTTP status is successful. GitHub API pagination, rate limits, permissions, malformed JSON, and all transport uncertainty must fail closed. Unit tests use deterministic mock responses and must verify the requested commit/tree/blob identities and exact path walk.

## 6. Failure behavior

The following conditions must block policy-backed evaluation rather than fall back silently:

- Missing, unreadable, malformed, insecurely permissioned, or symlinked host trust configuration.
- Untrusted or unconfigured repository/base-ref pair.
- Missing, malformed, or inconsistent PR repository/base metadata.
- Commit, tree, or blob lookup failure.
- Policy file absent, oversized, non-regular, symlinked, submodule-backed, or ambiguous.
- Blob identity or content-hash mismatch.
- Invalid encoding, duplicate keys, unsupported schema version, unknown fields, or invalid rule values.
- Timeout, rate limit, permission denial, malformed GitHub response, redirect, or incomplete response.
- Any uncertainty about which revision or bytes were evaluated.

A failure report may describe the reason without disclosing credentials or remote response bodies. It must not present a clean review or mark policy-dependent checks as passed. Guardian's compiled-in invariants remain active regardless of target policy availability; that does not authorize silently substituting compiled-in rules for a required target policy.

## 7. Report and compatibility requirements

- Preserve schema-v1 output semantics until an explicit CLI schema migration is separately designed and approved.
- Do not retrofit v2 provenance into a payload still labelled v1.
- For any report format that records policy provenance, include enough information to reproduce the source: repository numeric ID, base ref, immutable commit SHA, configured policy path, Git blob identity, content hash, schema version, and verification state.
- Distinguish operator allowlist verification, exact policy-source verification, and GitHub branch-protection verification. These are separate claims; the first two do not imply the third.
- Do not mark policy as verified merely because the SHA is syntactically valid or the file parsed successfully.
- A required policy-load or policy-validation failure must produce an explicit failed/incomplete policy state and a non-zero CLI outcome; it must not serialize a clean schema-v1 review that implies the required target policy was applied. Preserve schema-v1 compatibility for existing no-policy behavior; the exact CLI error/report transport for a policy-required invocation must be specified before implementation, without mislabeling v1 fields or silently omitting the failure.
- For successful policy-backed evaluation, the future report contract must distinguish trust-config match, exact base commit/ref verification, regular-blob/path verification, parsed schema version, Git blob ID, SHA-256 digest, and policy evaluation result. Do not retrofit these fields into schema v1; define their schema placement in a separately approved report-version decision.
- Update baseline fixtures only through an explicitly reviewed compatibility decision.

## 8. Required adversarial tests

At minimum, test:

1. Policy fetched from the exact PR base SHA, not the head SHA or default branch.
2. A PR that modifies its policy file at head cannot influence its own evaluation.
3. Repository numeric ID mismatch, unconfigured repository, and unconfigured base-ref rejection.
4. Base SHA/ref inconsistency and malformed identifiers.
5. Missing, symlinked, non-regular, unreadable, or insecurely permissioned host configuration.
6. Missing policy and missing GitHub object responses.
7. Tree entries for symlinks, submodules, directories, and ambiguous paths.
8. Blob SHA mismatch and content-hash mismatch.
9. Oversized, malformed, duplicate-key, unknown-field, and unsupported-version policy documents.
10. HTTP redirects, 401/403, 404, 429, 5xx, timeout, malformed JSON, and oversized responses.
11. No fallback to compiled-in rules presented as trusted repository policy after a required policy load fails.
12. Guardian security invariants cannot be weakened by any target-repository policy value.
13. Deterministic policy parsing, provenance, and report serialization.

Tests must use local deterministic fixtures/mock HTTP responses. Do not execute PR-controlled code or contact live GitHub as part of ordinary unit tests.

## 9. Implementation slices and gates

**G2-P0 — Design and trust-anchor decision**
- Approved: host-controlled local allowlist keyed by numeric repository ID and exact fully qualified base refs.
- Approved invocation: explicit `--trust-config PATH`, with no implicit fallback.
- Define and test platform-specific ownership, permission, no-follow, and parent-directory handling.
- Confirm the conventional policy path and complete strict rule schema, limits, provenance contract, and fail-closed report behavior.
- Review the GitHub exact-object retrieval strategy and threat model.
- No production code changes in this slice.

**G2-P1 implementation contract (implemented as library components in merged `main`)**

Host trust-file handling:
- The initial supported secure trust-config file implementation is Unix-only. On non-Unix platforms, policy-backed mode must fail closed with a clear unsupported-platform error until equivalent ACL, no-follow, and directory-handle guarantees are designed and tested. The existing compiled-in-only review mode remains available.
- Require an absolute `--trust-config` path. Reject a symlinked final component and inspect every parent component with `symlink_metadata`; each must be a real directory, not a symlink, and owned by root or the effective user.
- Parent directories must not be group/world writable. Exception: a root-owned sticky directory (such as a correctly configured system temporary directory) may be accepted because the sticky bit restricts other users' ability to replace entries. Reject any other writable parent directory.
- Open the final file with no-follow, close-on-exec, and nonblocking flags; then validate the opened descriptor: regular file, effective-user ownership, no group/world write bits, nonzero size, and at most 64 KiB. Read through the opened descriptor with a hard limit. These checks are fail-closed; do not downgrade on metadata errors.
- Parent-component checks are a conservative path-hardening policy, not a claim of protection against a privileged root attacker or a compromised process running as the same effective user.

Parsing and dependencies:
- Use a maintained TOML parser with Serde `deny_unknown_fields` structures; rely on parser duplicate-key rejection and add explicit duplicate semantic-entry checks. Do not hand-roll TOML parsing.
- Use the existing vetted `ring` dependency for SHA-256. Use a maintained base64 decoder for GitHub blob content, with encoded and decoded size bounds checked before policy parsing.
- Keep host trust configuration, target-policy parsing/evaluation, and GitHub transport/object traversal in separate modules/boundaries. The policy parser must not perform network or filesystem access.

GitHub object traversal:
- Verify the PR metadata's canonical repository identity and numeric repository ID, plus exact base ref and base SHA.
- Fetch the commit by the exact base SHA and require the returned commit SHA to match. Walk the tree one component at a time with non-recursive tree requests; reject truncated trees, duplicate exact-name entries, unexpected modes/types, missing entries, and malformed object IDs.
- Accept only intermediate tree entries with tree mode/type and a final regular blob with mode `100644` or `100755`. Reject symlink, submodule, directory-at-final-path, and unknown object modes.
- Fetch the blob by the exact tree-entry blob SHA; require response SHA and declared size to match, enforce response and decoded-byte bounds, and compute SHA-256 over the exact decoded bytes passed to the TOML parser.
- Use the existing bounded HTTP client behavior (no redirects, finite connect/read/write timeouts, bounded response body, no response-body disclosure). No recursive trees, alternate ref/path fallback, or cache.

Compatibility and operation:
- `--trust-config PATH` enables required target-policy mode. If the flag is omitted, preserve the existing compiled-in-only CLI behavior and clearly identify that no target-repository policy was loaded. If the flag is present but malformed, unreadable, untrusted, or incomplete, fail the invocation; do not silently fall back.
- If a trust config is supplied, the repository ID and exact base-ref pair must match. An unlisted repository or ref is a hard error, not a no-policy result.
- A matching allowlist entry makes the target policy required. Missing policy or any retrieval/validation uncertainty is a hard error.
- G2-P1 returns verified source bytes plus typed provenance from a loader boundary. G2-P2 completed the separate CLI policy-evaluation integration and versioned schema-v2 report path; on `main`, only the explicit trusted-base invocation applies target-repository policy.

**G2-P1 — Bounded exact-revision loader (implemented in merged `main`)**
- Implement the smallest read-only Git object retrieval path.
- Verify repository, base ref, commit, tree entry, blob, file type, size, and digest.
- Verify Unix trust-config parent-component and opened-file checks; non-Unix policy mode remains explicitly unsupported until separately reviewed.
- Add deterministic unit and mock-HTTP adversarial tests.
- Keep the loader independent from rule evaluation.

**G2-P2 — Policy validation and evaluation integration (implemented and merged to `main` through PRs #55–#57)**
- Parse the strict versioned policy into typed internal values.
- Keep Guardian invariants non-overridable.
- Make policy load/validation failure block policy-dependent evaluation.
- Preserve explicit provenance and incomplete/error states.

**G2-P3 — Documentation and release gate**
- Review the complete diff for trust-boundary, credential, network, and fallback behavior.
- Verify local formatting, check, tests, Clippy, and exact PR-head CI.
- Verify post-merge CI before marking the slice complete.
- Keep App installation/live authentication as a separate operational gate.

Each slice requires its own review and explicit maintainer approval before merge. A successful compile or passing mock test does not prove GitHub branch protection, production security, or live authenticated operation.

## 10. SOC 2-oriented engineering requirements

The project must be engineered to support a future SOC 2 examination of the relevant organization and system boundary. This is a standing engineering requirement, not a claim that Guardian or any other software is SOC 2 certified. SOC 2 is an independent attestation of controls over a defined system and period; passing software tests or implementing individual safeguards does not establish attestation.

For this project, maintain evidence and controls proportionate to the actual deployment and system boundary:

- **Security:** least privilege; explicit trust configuration; secure secret handling; dependency and vulnerability management; threat modeling; access control; security review; incident response readiness.
- **Availability:** bounded resource use; failure handling; backup/recovery expectations for operational data; documented service dependencies and availability assumptions.
- **Processing integrity:** deterministic and reproducible evaluation where applicable; input completeness and provenance; fail-closed behavior; test evidence; release integrity.
- **Confidentiality:** data minimization; no credential or sensitive-response-body disclosure; encryption in transit and at rest where applicable; retention and access rules.
- **Privacy:** identify personal data in scope; document purpose, collection, access, retention, deletion, and disclosure practices where applicable.

Engineering evidence should be retained in reviewable form: approved design decisions, threat models, code reviews, CI results tied to exact commits, dependency/security scan results, release artifacts and provenance, access/configuration change records, and documented exceptions. Avoid claiming a control is operating merely because documentation says it should; verify the implementation and retain evidence. Establish organization-level policies, owners, periodic reviews, vendor/subservice assessments, incident procedures, and control-operation records as part of the broader compliance program.

Do not add telemetry, logging, or data collection solely in the name of compliance without defining its purpose, sensitivity, access, retention, and privacy impact. Compliance requirements must not weaken Guardian's read-only and least-privilege boundaries.

## 11. Explicitly out of scope

- GitHub App private-key generation, installation, or live authentication smoke tests.
- Changing repository permissions or branch-protection/ruleset configuration.
- GitHub comments, reviews, approvals, merges, pushes, or other write operations.
- AI assistance, repair, execution, caching, finding lifecycle, suppressions, or broad change-impact analysis.
- Making schema v2 the default output format; schema v2 remains explicit opt-in for policy-backed mode.
- Treating SyntraLang as a mandatory parser or runtime dependency.

## 12. Current decision and next action

The host-controlled local allowlist is approved as Guardian's initial trust anchor. GitHub ruleset/branch-protection verification is deferred. The maintainer subsequently approved G2-P1 implementation and the G2-P2 report/CLI amendment in section 13. That approval authorizes implementation on a separate branch; it does not authorize PR merge.


## 13. Approved G2-P2 report and CLI amendment

**Decision status: APPROVED by the maintainer.** This section supersedes earlier G2-P2 statements that deferred report-version placement or required another design approval for the following work.

### 13.1 Compatibility and invocation

- Existing invocation without `--trust-config` remains on the current schema-v1 output path with unchanged serialized field semantics.
- Add explicit `--report-format v2` opt-in.
- Policy-backed mode requires both `--trust-config PATH` and `--report-format v2`.
- `--trust-config` without explicit v2 is a hard CLI usage error. Do not silently change output formats.
- V2 without `--trust-config` may be supported as a compiled-in-only report, but its policy metadata must explicitly say no target-repository policy was loaded. This does not create a trust-config fallback.
- Invalid or conflicting flags fail before network access. Preserve the legacy positional command shape when neither new flag is present.

### 13.2 Schema-v2 target-policy provenance

Extend schema v2 with a dedicated target-policy metadata object. It must not be added to schema v1; its nested source identity is absent when no target policy was loaded. When policy-backed mode succeeds, the object records:

- Host trust decision: repository numeric ID, canonical repository full name, exact fully-qualified base ref, and trust-config match state.
- Exact source: base commit SHA, configured policy path, Git blob object ID, SHA-256 of the exact decoded bytes, and parsed target-policy schema version.
- Independent states for trust-config match, exact source verification, policy parsing, and policy evaluation.
- Policy evaluation outcome and bounded matched exact paths.

Use explicit enums/states rather than a single ambiguous `verified` boolean. Do not infer GitHub branch-protection or ruleset status; that status remains unknown/not checked.

For no-target-policy v2 reports, provenance must explicitly identify compiled-in-only operation and indicate that no repository policy was loaded. Do not populate source identity fields with invented values.

### 13.3 Policy evaluation

- Add deterministic check `GDN-POLICY-001`, version 1, for exact-path review requirements.
- A match is based only on exact changed-file path equality against the parsed `review_required_paths`.
- A match produces a finding requesting human review; it does not block, approve, comment on, or otherwise act on the pull request.
- A complete file listing with no matches may pass. An incomplete file listing with no observed match must be `not_evaluated`, never pass.
- An observed exact match may be reported as a finding even if the listing is incomplete; report completeness remains false.
- The target policy cannot change Guardian's compiled-in invariants, transport rules, trust configuration, or execution permissions.

### 13.4 Fail-closed CLI behavior

- A required-policy load, trust, identity, transport, source verification, or parse failure emits no ordinary review JSON to stdout.
- Emit only a stable sanitized error code and concise message to stderr; never include credentials, authorization headers, or remote response bodies.
- Exit with code 2, consistent with the current CLI.
- Never fall back to compiled-in-only evaluation after `--trust-config` is supplied.
- Do not create a partial or clean policy-backed report after required-policy failure.

### 13.5 G2-P2 implementation and verification scope

- Parse flags before authentication or network activity; preserve legacy behavior exactly when no new flags are used.
- Extend authenticated PR metadata handling to capture and validate numeric repository ID, canonical repository name, exact base ref, and base SHA.
- Construct `VerifiedRepositoryIdentity` only from the authenticated PR metadata response and require the requested repository path to match the canonical response name.
- Reuse the existing no-redirect, finite-timeout HTTPS client, but add strict GitHub API origin validation and smaller per-object response limits for commit/tree/blob retrieval.
- Bind the host allowlist entry, metadata identity, exact base ref/SHA, exact Git object source, parsed policy, evaluation result, and schema-v2 provenance without substituting values from PR-head content.
- Keep schema-v1 serialization and no-policy behavior covered by compatibility tests.
- Add adversarial tests for CLI flag combinations, authenticated identity binding, repository/ref/SHA mismatches, transport status/redirect/timeout/size handling, parse failures, exact path matches, incomplete file-list semantics, provenance accuracy, deterministic serialization, and no fallback.
- Do not contact live GitHub in ordinary unit tests. GitHub App installation and live authentication remain a separate operational gate.
- Run format, check, all tests, Clippy with warnings denied, exact-head CI, and post-merge CI. Each implementation slice still requires separate review and explicit maintainer approval before merge.

### 13.6 G2-P2.1 transport and trust-file hardening

The G2-P2.1 hardening follow-up adds two defenses without changing the CLI or report contract:

- GitHub API requests use ureq's overall request timeout in addition to a separately bounded connection timeout. The current policy is a 30-second overall request budget and a 10-second connection budget; redirects remain disabled and response byte limits remain unchanged.
- The overall timeout prevents a peer from extending a response indefinitely by periodically sending small amounts of body data. ureq documents that system DNS resolution may still exceed the configured request timeout because the underlying resolver cannot be interrupted; this is an explicit residual limitation, not a strict process-wide wall-clock guarantee.
- Unix trust-file loading now walks every parent component with descriptor-relative `openat` calls using `O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC`. Each opened directory descriptor is metadata-checked before it is used for the next component.
- The final trust file is opened relative to the already-open parent descriptor with `O_NOFOLLOW | O_CLOEXEC | O_NONBLOCK`, then ownership, regular-file type, mode, and size are checked on that descriptor before bounded reading.
- This removes the prior pathname-check/open TOCTOU window for parent-directory replacement: renaming or replacing a pathname cannot redirect an already-open directory descriptor. It does not defend against a privileged-root attacker or a compromised process running as the same effective user that can modify the trust file itself.
- The implementation uses the safe descriptor APIs in nix 0.31.3 with its `fs` feature; Guardian continues to forbid unsafe Rust.
- Adversarial tests cover symlinked parent rejection and reading from an already-open trust-file descriptor after the parent pathname is renamed and replaced by a symlink.
- A slow-drip HTTP fixture verifies that periodic response bytes do not reset the overall request budget.

The timeout's DNS-resolution caveat and the same-user/root threat boundary remain documented. Do not describe either as fully eliminated.

### 13.7 G2-P2.2 GitHub App permission alignment and explicit Git object format

The P2.1 review identified two integration gaps that are corrected by this follow-up.

**GitHub App permission scope**

- Pull-request metadata retrieval requires `Pull requests: read`.
- Exact Git commit/tree/blob retrieval requires `Contents: read`.
- Repository hash-algorithm discovery requires `Metadata: read`; GitHub supplies this as the repository metadata permission.
- The previous installation-token request asked only for `pull_requests: read`, which was insufficient for the exact Git object endpoints. P2.2 requests `contents: read` and `pull_requests: read`, and validates the returned token contains exactly the allowed read-only permission names `metadata`, `contents`, and `pull_requests`.
- Any write permission, unknown permission, or missing required read permission fails closed.
- The GitHub App's configured permissions and installation grant must be updated to include **Contents: read-only** and **Pull requests: read-only**. Metadata is read-only. No write permissions are required or requested.
- Installation tokens remain scoped to the one repository being reviewed. The request body and permission validator have unit coverage.

**Explicit repository object format**

- GitHub SHA-256 repositories entered public preview in December 2026. GitHub documents a repository hash-algorithm REST endpoint and explicitly advises clients not to infer the algorithm from object-ID length.
- Trusted-policy mode now calls `GET /repos/{owner}/{repo}/hash-algorithm` using API version `2026-03-10`, with a 16 KiB response bound, the exact GitHub HTTPS origin, redirects disabled, and the global request timeout.
- Only the explicit API values `sha1` and `sha256` are accepted. Missing, malformed, unavailable, or unknown values fail closed before Git object retrieval.
- The explicit format is passed into the exact-base loader. Commit, tree, and blob object IDs are checked against the selected format; blob verification uses the corresponding Git object hash algorithm. Object-ID length is no longer used to choose the algorithm.
- Schema-v2 source provenance now includes `git_object_format`; report construction validates that base commit and Git blob IDs have the length required by the explicit format.
- Unit coverage includes complete SHA-1 and SHA-256 base-commit/tree/blob fixtures, unknown-format rejection, mismatched object-ID lengths, and schema-v2 SHA-256 provenance.

**Live validation boundary**

- GitHub's SHA-256 support is public preview and may change. The repository hash-algorithm endpoint and unit fixtures alone do not prove end-to-end GitHub Git Database API behavior. The two controlled live SHA-256 smoke tests are recorded in sections 13.12 and 13.13; their results are limited to the specific repository, installation, PR, fixture, and respective Guardian commits.
- A repeat or expansion of the live smoke test must continue to use a dedicated non-production SHA-256 repository, an explicitly selected App installation, the read-only permissions above, and a host trust-config entry bound to the repository's immutable numeric ID and exact base ref.
- Do not use the production Syntra Guardian repository for this test; its object format is already fixed and cannot be converted in place.
- Do not store private keys or installation tokens in the repository, trust config, command history, CI logs, or review output. Use a restricted local private-key file and short-lived installation token flow.
- The live test must verify the API reports `sha256`, authenticated PR base metadata matches the allowlist, the exact base commit/tree/blob are fetched and verified, and schema-v2 reports `git_object_format: "sha256"` with a 64-character base and blob object ID.
- The controlled end-to-end SHA-256 integration path is **VERIFIED for the two runs recorded in sections 13.12 and 13.13**, on two Guardian commits against the same fixture. Broader compatibility, repeatability across repositories/installations, and failure/recovery behavior remain **UNVERIFIED**.

### 13.8 GitHub App private-key path hardening

The private-key loader now uses the same descriptor-relative, no-follow parent traversal model as the host trust file:

- The configured private-key path must be absolute.
- Every parent directory is opened relative to the already-open parent descriptor with no-follow directory flags and checked for real-directory type, trusted ownership (root or effective user), and safe write permissions. Root-owned sticky directories are permitted.
- The final key file is opened relative to the pinned parent descriptor with no-follow and nonblocking flags, then checked on the opened descriptor for regular-file type, effective-user ownership, owner-only permissions, and the 16 KiB size bound.
- Symlinked parent directories and parent-path replacement after opening are covered by adversarial tests.
- This protects against path redirection and untrusted parent-directory replacement; it does not protect against root compromise or a malicious process running as the same effective user that can modify the key file.
- GitHub App authentication now fails closed on non-Unix platforms rather than using a pathname-based fallback that cannot provide equivalent handle-relative guarantees. Non-Unix App authentication can be reconsidered only after a platform-specific ACL/reparse-point and handle-relative design is implemented and tested.

### 13.9 Live GitHub App and SHA-256 smoke-test runbook

This is an operator-run gate. It must be completed against a dedicated non-production repository; do not use the production Guardian repository.

1. In GitHub App settings, enable repository permissions **Contents: read-only** and **Pull requests: read-only**. Metadata remains read-only. Do not grant write permissions. Save the permission change and approve/update the installation grant.
2. Install or update the App installation so it has access to only the dedicated test repository.
3. Create a new test repository and select **SHA-256** at creation (public preview). Existing repositories cannot be converted. Confirm the local clone reports `git rev-parse --show-object-format` as `sha256`.
4. On the test repository's base branch, add `.guardian/policy.toml` with a small valid policy, for example:
   ```toml
   version = 1
   review_required_paths = ["src/lib.rs"]
   ```
   Open a test pull request that changes exactly `src/lib.rs`.
5. Add the repository's immutable numeric `id` and exact base ref to a host-controlled trust file. Use an absolute path, a file owned by the effective user, and restrictive parent/file permissions. Example:
   ```toml
   version = 1

   [[trusted_repositories]]
   repository_id = 123456789
   allowed_base_refs = ["refs/heads/main"]
   policy_path = ".guardian/policy.toml"
   max_policy_bytes = 65536
   ```
   Replace the example ID with the test repository's actual numeric ID.
6. Store the App private key outside the repository in an absolute path. Its parent directories must be trusted and not group/world-writable; the key file must be owned by the effective user and mode `0600`. Do not print or paste the key.
7. In a shell without command tracing, set `SYNTRA_GITHUB_APP_CLIENT_ID`, `SYNTRA_GITHUB_APP_INSTALLATION_ID`, and `SYNTRA_GITHUB_APP_PRIVATE_KEY_PATH` to the test App values. Unset `GITHUB_TOKEN` so the test proves the App-token path rather than a personal-token fallback.
8. From the tested Guardian checkout, run:
   ```bash
   CARGO_BUILD_JOBS=2 cargo run -- review OWNER/REPOSITORY PULL_REQUEST_NUMBER \
     --trust-config /absolute/path/to/trust.toml --report-format v2
   ```
9. Verify the resulting schema-v2 report records `git_object_format: "sha256"`, a 64-character base commit SHA and Git blob SHA, the expected repository ID/full name, exact base ref, policy path, SHA-256 content digest, successful source verification/parse, and the expected `GDN-POLICY-001` exact-path finding. Branch-protection status must remain `not_checked`.
10. Confirm the command output and captured diagnostics contain no private key, installation token, JWT, or Authorization header. Share only redacted report metadata and sanitized error codes for review.

Both controlled runs recorded in sections 13.12 and 13.13 passed. They exercise the same dedicated fixture on two Guardian commits and do not establish cross-repository or cross-installation repeatability. If a future setup fails, retain only stable sanitized error codes and non-secret environment facts; never paste credentials into issues, PR comments, chat, or logs.
### 13.10 Trusted policy-path traversal bound

The configured repository-relative policy path is bounded by both the existing 512-byte maximum and a new maximum of **16 non-empty path components**.

- Trust-config parsing rejects a policy path with more than 16 components. This is specific to the operator-selected policy source path; it does not impose a component-count restriction on the target policy's `review_required_paths`, which are matched against the changed-file list without Git tree traversal.
- The exact-base loader independently checks the component count before its first Git object request. This preserves the bound at the network boundary even if a future internal caller bypasses the public trust-config parser.
- Each component requires one non-recursive Git tree request. The component ceiling therefore limits one policy load to at most 16 sequential tree requests, plus the commit and final blob requests.
- Existing per-resource response-byte limits, redirect rejection, and per-request connect/read timeouts remain in force. This is a bound on the number of tree traversal requests, not an aggregate wall-clock deadline; system DNS resolution remains outside the strict ureq timeout guarantee.
- A path using exactly 16 components is accepted; a path using 17 is rejected before network access. The conventional `.guardian/policy.toml` path remains unchanged.

The new cap does not imply that a live GitHub request will complete or that GitHub App authentication is operational. Those remain separate operator smoke-test requirements.

### 13.11 Current implementation and release state

- G2-P1 trust-config parsing and exact-base Git-object retrieval are merged in `main` as library components. G2-P2 adds the explicit `--trust-config PATH --report-format v2` CLI mode, strict target-policy parsing/evaluation, authenticated repository identity binding, schema-v2 provenance, and the exact-path `GDN-POLICY-001` check. The legacy invocation remains schema-v1 and compiled-in-rule only.
- The merged hardening includes explicit repository hash-algorithm discovery, installation preflight requiring read-only `contents` and `pull_requests` permissions, explicit installation-suspension parsing, and bounded collection/evidence/path handling. These changes merged through PRs #55–#58; the final `main` HEAD is `2c7d238fb54a8246fdbc484bc229b5126c3527a0`.
- Two controlled private-repository App-authenticated SHA-256 runs passed on pre-merge Guardian heads `34e7131cbea1991d47708aa3d50334803927c478` and `3034ced4f1086c33ac1c405af62ac82f9baeed5f`; see sections 13.12 and 13.13. The second used the combined stack with explicit installation-suspension parsing and bounded-pagination hardening. These runs do not constitute a live run on the final post-merge `main` SHA, broader operational coverage, or testing of every supported GitHub response path. Branch-protection/ruleset enforcement for the smoke fixture remains `not_checked`.
- The post-merge CI workflow run #271 passed on the resulting `main` commit. Merge is complete; this does not claim a tagged product release or SOC 2 attestation.

### 13.12 Controlled live SHA-256 trusted-mode smoke test — 2026-12-12

**Result: PASS for one controlled end-to-end run.** The maintainer ran the trusted-mode CLI once on exact Guardian head `34e7131cbea1991d47708aa3d50334803927c478` against the dedicated private repository `gd2bk1ng/syntra-guardian-sha256-smoke`.

Test identity and evidence:

- Smoke-test PR #1: `https://github.com/gd2bk1ng/syntra-guardian-sha256-smoke/pull/1`; it remained open and draft.
- Base commit: `1048d26d52268edddd533326494bbb4387edbfbef80ccd551ca3509ec2c4a3ee`.
- Head commit: `ebce8be711fafa28cb9cab2f26f1466cd2c7724f489ccb9c0964813e4ada58f1`.
- The PR contained exactly one changed path, `src/lib.rs`.
- The live report identified the SHA-256 Git object format and verified the exact base commit, policy blob identity, and policy content hash.
- The operator-configured numeric repository trust entry and exact `refs/heads/main` base ref matched.
- The policy was parsed and evaluated; the changed `src/lib.rs` produced the expected `GDN-POLICY-001` human-review finding.
- Changed-file input was complete (one file, one patch, no missing patches); `report_complete` was true and limitations were empty.
- Branch protection remained `not_checked`; the smoke test did not attempt to prove or enforce it.

The successful run demonstrates that the tested installation preflight, read-only token exchange, SHA-256 object retrieval, policy provenance, and bounded PR-file pagination path worked together for this fixture. It is not a production-readiness assessment, broad GitHub compatibility certification, review-quality evaluation, or SOC 2 attestation. At the time of this run, the G2-P2 implementation was still in review; it was subsequently merged to `main` through PRs #55–#58. This test was performed on the pre-merge Guardian head recorded above, not on the final post-merge `main` commit.


### 13.13 Controlled repeat on the hardened combined stack — 2026-12-13

**Result: PASS for one additional controlled end-to-end run.** The maintainer invoked the trusted-mode CLI exactly once on Guardian head `3034ced4f1086c33ac1c405af62ac82f9baeed5f` (PR #57's current exact head). The invocation exited 0 and produced a complete schema-v2 report. This is the second successful run of the same dedicated fixture first tested on 2026-12-12; it is not a second repository, installation, or independent PR fixture.

Test identity and report evidence:

- Dedicated private repository: `gd2bk1ng/syntra-guardian-sha256-smoke`, immutable numeric repository ID `1492558926`.
- Smoke-test PR #1 remained open and draft. Its base commit was `1048d26d52268edddd533326494bbb4387edbfbef80ccd551ca3509ec2c4a3ee`; its head commit was `ebce8be711fafa28cb9cab2f26f1466cd2c7724f489ccb9c0964813e4ada58f1`. The fixture's single changed path remains `src/lib.rs`.
- Report schema version was 2; `report_complete` was `true`.
- Trust configuration matched repository ID `1492558926` and exact base ref `refs/heads/main`; policy source verification was `verified`, parsing was `parsed`, and evaluation state was `findings`.
- Verified policy source: base commit `1048d26d52268edddd533326494bbb4387edbfbef80ccd551ca3509ec2c4a3ee`; path `.guardian/policy.toml`; Git object format `sha256`; blob SHA `cf9c0d2164b54430ffdfab419fec8350a4f651cc5b925de79beaadb1355dae48`; content SHA-256 `5c9fba2e9661ffff2ebf45f46eb8a9013dac43888755f097646ee92bb3863aac`.
- Input coverage was complete: one file, one patch, zero missing patches, 167 patch bytes, no collection stop reason. The report's canonical input hash was `8ade6fd567f5bab0714aa6b00b4e7bacec7b53fbd34fc4b791e95df880c6d2b2`.
- Check results included the expected `GDN-POLICY-001` target-policy finding; finding rule IDs were `GDN-TEST-001`, `GDN-API-001`, and `GDN-POLICY-001`.
- Limitations were empty. Branch protection remained `not_checked`; this run did not inspect or prove branch-protection/ruleset enforcement.

The second run exercised the updated combined PR #57 stack, including the explicit installation-suspension-field handling added in PR #55 and the bounded pagination validation in PR #57. Together, the two runs verify the tested read-only App-authenticated SHA-256 policy retrieval and changed-file collection path on two pre-merge Guardian commits against one fixture. They do not establish broad GitHub compatibility, repeatability across repositories/installations, failure/recovery behavior, production readiness, review quality, or SOC 2 attestation. PRs #55–#58 subsequently merged the implementation and evidence reconciliation into `main`; the final post-merge commit was verified by CI, but the live smoke test was not rerun on that final commit.


### 13.14 Post-merge integration and CI checkpoint — 2026-12-13

PRs #55–#58 were merged to `main` in dependency order using rebase. Their resulting merge commits were `74d64645dd9700ba6c87cf1d5afd2cb0e5b79671` (#55), `04e64a5b9ad023f3a320484ae1d00b58b65cd13f` (#56), `a496e66afe5ab7fc4ea92f0a339d79d902875c56` (#57), and `2c7d238fb54a8246fdbc484bc229b5126c3527a0` (#58). The resulting `main` HEAD is `2c7d238fb54a8246fdbc484bc229b5126c3527a0`.

The push-triggered GitHub Actions workflow run [#271](https://github.com/gd2bk1ng/syntra_guardian/actions/runs/49169805239) completed successfully on that exact commit; its `Format, check, test, clippy` job concluded `success`. The maintainer then fast-forwarded the local `main` to that exact SHA while preserving the original feature branch and all six local untracked G3 evidence artifacts. This is post-merge CI and synchronization evidence. It is not a post-merge live GitHub App smoke test; the two live SHA-256 runs above remain pre-merge stack observations on the same single fixture.
