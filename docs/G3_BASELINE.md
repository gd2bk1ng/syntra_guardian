# G3.0 — Deterministic Review Baseline and Rule Inventory

**Status:** Source baseline and deterministic schema-v1 fixture recorded; schema compatibility and rule-version conventions approved by maintainer.  
**Plan:** `docs/G3_IMPLEMENTATION_PLAN.md` (approved and merged in PR #9).  
**Baseline source commit:** `5754e14abdbabe7ac392d64660ccc6899fb5aeea`  
**Plan merge commit:** `1d16d3401ca2877499d893eb1161d1f56178aafb`  
**Application-source baseline:** unchanged from `5754e14`; PR #9 added documentation only.

This document records the observed implementation before G3 changes. It is not a claim that the current checks are comprehensive or that the audit risks have already been measured against real-world ground truth.

## 1. Repository and implementation baseline

Observed project configuration:

- Package: `syntra-guardian`, version `0.1.0`.
- Rust edition: 2024; declared minimum Rust version: 1.88.
- Library: `src/lib.rs`; CLI binary: `src/main.rs`.
- Existing dependencies: `jsonwebtoken` 10.4.0, `serde`, `serde_json`, `time` 0.3.55, `ureq` 2.12, `zeroize` 1.9.2, and Unix-only `libc`.
- Rust unsafe code is forbidden by crate lint configuration; Clippy `all` is warned.
- No new dependency is proposed by this baseline document.

The review implementation is a small Rust library plus CLI. The deterministic review module is separate from GitHub authentication and HTTP retrieval. The review module consumes a `PullRequestSnapshot` and does not execute patches.

### Current read-only CLI bounds

Observed in `src/main.rs`:

| Bound | Current value |
|---|---:|
| GitHub file-list pages | 10 |
| Files per page requested | 100 |
| Maximum returned file-list entries from page bound | 1,000 |
| Maximum GitHub API response body | 4 MiB |
| Combined patch bytes retained by CLI | 2 MiB |
| Connect timeout | 10 seconds |
| Read timeout | 20 seconds |
| Write timeout | 10 seconds |
| Redirects | Disabled |

The review module independently enforces a 1,000-file limit and 2 MiB combined patch limit. Its completeness calculation requires the file listing to be complete, every listed file to have a patch, the file count to be within the bound, and the combined available patch bytes to remain within the bound.

These are input bounds, not measured runtime or memory guarantees. No G3 performance benchmark is established by this document.

## 2. Current rule inventory

The following describes actual behavior observed in `src/review.rs`, not the desired G3 behavior.

| Rule | Current method | Required evidence / behavior | Current limitations |
|---|---|---|---|
| GDN-META-001 | Metadata shape validation | Base and head identifiers must each be 40 or 64 hexadecimal characters. | Valid shape does not prove commit existence, reachability, trusted base, or branch protection. |
| GDN-DIFF-001 | Snapshot coverage validation | `files_complete`, at most 1,000 files, every file has a patch, and combined patch bytes at most 2 MiB. | A missing patch is grouped with other incomplete coverage causes; report does not provide structured per-file coverage reasons. |
| GDN-WORKFLOW-001 | Added-line lexical heuristic | Scans added lines in changed paths beginning `.github/workflows/`. Looks for `pull_request_target`, `write-all`, and selected inline write-permission patterns. | Not a YAML parser. Multiline permission values and alternate YAML layouts can be missed. A changed workflow produces a finding even without suspicious matches. |
| GDN-DEPENDENCY-001 | Path classification | Detects a fixed set of common manifest/lockfile paths plus `.csproj` and `.sln`. | Does not inspect dependency semantics, vulnerability status, license risk, provenance, or whether a dependency actually changed semantically. |
| GDN-TEST-001 | Path-presence heuristic | Detects non-test Rust source paths and whether any obvious test path changed. | Any test-path change makes the check `passed`, regardless of whether that test relates to the changed source. No test adequacy or coverage analysis. |
| GDN-API-001 | Added-line lexical heuristic | Scans available Rust patches for lines beginning `+pub ` or `+    pub `; collects at most 50 evidence strings. | Missing Rust patches are skipped. If no match is found in the available patches, the check reports `passed` even if a relevant Rust patch is unavailable. Not Rust syntax or semantic analysis. |

### Current check outcomes

The review JSON uses these statuses:

- `passed`
- `findings`
- `not_evaluated`

There is no distinct `error` status in the current review JSON contract. The library's separate `CheckStatus` type uses `Passed`, `Failed`, and `NotEvaluated`; do not conflate that domain type with the CLI review report's `ReviewStatus`.

Important current behaviors:

- GDN-META-001 returns `not_evaluated` for malformed SHA shape.
- GDN-DIFF-001 returns `not_evaluated` when patch coverage is incomplete.
- GDN-WORKFLOW-001 returns `passed` when no workflow path changed; otherwise it returns `findings` with either a suspicious-pattern warning or a general workflow-review finding.
- GDN-DEPENDENCY-001 returns `passed` when no recognized dependency path changed; otherwise it returns `findings`.
- GDN-TEST-001 returns `passed` if no Rust source changed **or** at least one obvious test path changed.
- GDN-API-001 returns `passed` when its collected lexical evidence is empty, including the case where one or more Rust patches are missing.

The last two bullets are important G3 regression targets. They describe current implementation behavior, not acceptable future semantics.

## 3. Current report contract (schema v1)

Observed `ReviewReport` fields:

- `schema_version`
- `pull_request`
- `title`
- `base_sha`
- `head_sha`
- `state`
- `draft`
- `policy_source`
- `analysis_scope`
- `files_inspected`
- `input_complete`
- `checks`
- `findings`
- `limitations`

Each check currently contains `rule_id`, `status`, and `summary`.

Each finding currently contains `rule_id`, `severity`, `title`, `detail`, and a list of free-form `evidence` strings.

The current report does **not** contain:

- A stable finding identifier.
- A rule version or rule-set version.
- A Guardian tool/build revision.
- A structured input manifest or input-content hash.
- Structured file/line/diff-side evidence locations.
- A formal classification or confidence field.
- A remediation field.
- A per-rule input-coverage/evaluability record.
- A separate error status.
- A documented schema migration mechanism.

The report sets `schema_version: 1` and uses the literal policy source `Guardian compiled-in deterministic rules`. This accurately describes the rules' origin, but is not evidence that a target repository policy was loaded from a verified base revision.

The report's `input_complete` currently equals patch completeness AND metadata-shape validity. It does not imply semantic completeness, rule correctness, that the CLI loaded or evaluated a target policy from a verified base revision, or security-audit completeness.

## 4. Existing test inventory

The reviewed source tree contains 29 explicit Rust tests in the following locations:

| Test location | Count | Coverage area |
|---|---:|---|
| `src/github_app.rs` | 16 | App configuration, fail-closed partial configuration, key-file handling, permission allowlist, token expiry |
| `tests/review_engine.rs` | 7 | Ordinary source/test change, workflow permission pattern, dependency path, missing patch, source without test path, malformed metadata, truncated listing |
| `tests/trust_boundary.rs` | 6 | SHA-1/SHA-256 shape, PR-supplied policy rejection, malformed identifier, report completeness |

No test count beyond these reviewed test-bearing files is asserted here. CI success on a particular commit is separate evidence and must be recorded against that exact commit.

### Known missing regression cases from the audit

The current tests do not yet explicitly cover:

1. A Rust source file with no patch while GDN-API-001 reports no lexical match.
2. A source change accompanied by an unrelated test-path change.
3. A multiline YAML permission declaration that the current lexical detector may miss.
4. Public-looking declarations inside comments or strings.
5. Deterministic comparison of normalized report output across repeated runs.
6. Explicit bounded-output behavior for an adversarially large number of evidence matches.

These should become focused, independently understandable fixtures. The tests should assert the current baseline first where useful, then be updated only with the corresponding intentional behavior change and rule-version update.

## 5. Captured schema-v1 baseline fixture

**Captured fixture:** `tests/fixtures/g3_schema_v1_baseline.json`  
**Reproduction test:** `tests/baseline_capture.rs`  
**Capture method:** fixed in-memory `PullRequestSnapshot`, passed directly to the existing `review()` function, then serialized with `serde_json::to_string_pretty`.

The maintainer ran the capture test locally on 2026-12-06. It completed with **1 passed, 0 failed** and asserted byte-for-byte equality between two serializations of the same pre-G3 report. The emitted JSON was checked into the fixture path above. The fixture is retained unchanged as historical evidence. After the intentional G3.2 rule corrections, `tests/baseline_capture.rs` validates that this historical fixture remains canonical and unchanged; current rule behavior is covered by focused tests in `tests/review_engine.rs` and `src/report_v2.rs`.

Fixture characteristics:

- Synthetic, deterministic input; it is **not** a report fetched from a live GitHub pull request.
- Example PR URL: `https://github.com/example/project/pull/42`.
- Fixed 40-character base/head SHA-shaped values.
- Two changed-file entries with complete patches: one Rust source path and one test path.
- Six existing rule checks, all `passed`; no findings or limitations.
- No network access or PR-code execution.

The exact serialized output is the checked-in JSON file. The fixture is historical evidence of schema-v1 behavior for this controlled input, not a claim that the rules are correct or comprehensive.

## 6. G3.0 decisions still requiring explicit resolution

### 6.1 Report schema compatibility — historical decision and implemented outcome

This subsection preserves the original G3.0 decision record from 2026-12-06. At that point, the approved design direction was to treat schema v2 as a breaking CLI transition and not initially maintain a schema-v1 compatibility mode. That was a planning decision, not a description of the eventual CLI behavior.

**Implemented outcome on current main:** Guardian deliberately preserves the legacy schema-v1 invocation as the default and adds explicit schema-v2 opt-in:

- No format or trust flags: schema v1 with compiled-in deterministic rules.
- --report-format v2: schema v2 with compiled-in deterministic rules.
- --trust-config PATH --report-format v2: schema v2 with host-controlled trusted-base policy evaluation.

Trusted-base mode requires the host trust configuration and scoped GitHub App authentication. It verifies the target policy against the pull request's exact base commit and fails closed when required trust or policy evidence is unavailable. --trust-config without explicit --report-format v2 is rejected.

The implementation therefore supersedes the original “no v1 compatibility mode initially” proposal. Schema v1 remains the default and its checked-in fixture remains unchanged; schema v2 is opt-in. This is the current compatibility contract, not a claim that every external consumer has been migrated or tested.

### 6.2 Initial rule version identifiers

**APPROVED:** Start each existing rule at `1` for the first explicitly versioned G3 inventory; increment a rule's version when its detection logic, required evidence, interpretation, or output meaning changes materially. Rule IDs remain stable.

### 6.3 Current baseline and post-merge verification

PR #9's exact PR-head CI run `47607279079` completed successfully. The available workflow-run lookup did not return a push-triggered run for merge commit `1d16d3401ca2877499d893eb1161d1f56178aafb`. Therefore post-merge `main` CI is **not verified in this record**. Do not infer success from PR-head CI.

## 7. G3.0 exit checklist

- [x] Record the application-source baseline commit.
- [x] Record package/toolchain and dependency baseline.
- [x] Record CLI and review input bounds.
- [x] Inventory the six existing deterministic rules and their actual behavior.
- [x] Record schema-v1 fields and known omissions.
- [x] Inventory 29 tests in the reviewed test-bearing files.
- [x] Identify missing regression scenarios from the first audit.
- [x] Maintainer approves schema-v2 compatibility strategy (2026-12-06).
- [x] Maintainer confirms initial rule-version convention (2026-12-06).
- [x] Capture and check in a deterministic schema-v1 report fixture from a reproducible in-memory test input (PR #11; maintainer capture passed 1/1 on 2026-12-06).
- [x] Verify post-merge CI on a later `main` commit: merge `00e743b1ae67e8506e7ca333ddc24b0ee63ff402`, push workflow run `47607974044` completed successfully; Format, Check, Test, and Clippy steps all passed.

## 8. G3.2 follow-up — current rule behavior

The sections above intentionally preserve the pre-G3 implementation as a historical baseline. The first G3.2 correctness slice updates two rule interpretations without changing the schema-v1 JSON field structure:

- **GDN-TEST-001, rule version 2:** A changed test path is only a path-presence signal. If Rust source and any test path change together, the check is `not_evaluated` and an informational finding records both path sets; the path-only evidence cannot establish a source-to-test relationship. Source changes without a test path retain a warning. With no changed Rust source, the rule may pass.
- **GDN-API-001, rule version 2:** If no public declaration is detected and any changed Rust file has no patch, the check is `not_evaluated`. A positive lexical declaration found in available Rust patches remains a finding even if another changed Rust patch is missing; the check summary and overall report completeness disclose the missing evidence.

The schema-v1 fixture above is not regenerated from the corrected implementation: it remains the immutable record of the pre-G3 output. The schema-v2 rule metadata and finding identity use version 2 for these two rules. Neither rule performs semantic Rust analysis, test discovery, or test adequacy measurement.

**Current status:** the G3.0 baseline artifacts and acceptance evidence are recorded. G3.0 is ready for maintainer review/closure. This document and the fixture do not change application runtime behavior.


## 9. G3.4 documentation reconciliation — current CLI contract

This historical baseline was captured before the later schema-v2 CLI and trusted-base policy work. Its source observations, pre-G3 rule inventory, and schema-v1 fixture remain historical records; they must not be read as a description of every current CLI mode.

At the current implementation checkpoint, src/main.rs provides the following behavior:

| Invocation | Report format | Policy source |
|---|---|---|
| guardian review OWNER/REPOSITORY PR_NUMBER | Schema v1 | Guardian compiled-in rules |
| guardian review OWNER/REPOSITORY PR_NUMBER --report-format v2 | Schema v2 | Guardian compiled-in rules |
| guardian review OWNER/REPOSITORY PR_NUMBER --trust-config PATH --report-format v2 | Schema v2 | Host-verified policy from the pull request's exact base commit |

The trusted-base path requires the host-controlled trust configuration and GitHub App installation authentication. It checks the intended installation and repository, requires an explicit unsuspended installation state and the required read permissions, and verifies the policy's Git object and content identity. It does not fall back to GITHUB_TOKEN.

These modes do not make pull-request content trusted or executable. Guardian remains a bounded review tool; findings are advisory, and branch-protection or ruleset enforcement is not established by successful policy verification. See README.md, docs/G3_SCHEMA_V2.md, and SECURITY.md for the current operational and security boundaries.
