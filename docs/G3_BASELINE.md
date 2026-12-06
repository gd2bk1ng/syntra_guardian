# G3.0 — Deterministic Review Baseline and Rule Inventory

**Status:** Baseline recorded from repository source; maintainer decisions are identified separately.  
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

The report's `input_complete` currently equals patch completeness AND metadata-shape validity. It does not imply semantic completeness, rule correctness, trusted-base policy loading, or security-audit completeness.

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

## 5. Baseline report example

The current report shape can be summarized as follows. This is a field-shape illustration, not a captured CLI output or a claim that the example values were generated by running the binary:

```json
{
  "schema_version": 1,
  "pull_request": "<GitHub pull request URL>",
  "title": "<pull request title>",
  "base_sha": "<base commit identifier>",
  "head_sha": "<head commit identifier>",
  "state": "open",
  "draft": false,
  "policy_source": "Guardian compiled-in deterministic rules",
  "analysis_scope": "Bounded lexical checks; not semantic analysis or a complete security audit.",
  "files_inspected": 2,
  "input_complete": true,
  "checks": [
    {
      "rule_id": "GDN-META-001",
      "status": "passed",
      "summary": "<rule summary>"
    }
  ],
  "findings": [],
  "limitations": []
}
```

A future captured output fixture must be generated from a known deterministic input and frozen as a test artifact. Do not treat this schematic example as a golden fixture.

## 6. G3.0 decisions still requiring explicit resolution

### 6.1 Report schema compatibility

The current public CLI emits schema v1, but the repository does not yet document a stable external consumer contract or a v1 migration policy.

**Recommended direction for maintainer decision:** introduce schema v2 as a declared breaking-output transition, retain no v1 compatibility mode initially, and publish a field-by-field migration note. Reasons:

- The current project is at version 0.1.0 and the report is an early prototype.
- The proposed v2 contract changes the shape and semantics materially, including structured evidence and explicit per-rule outcomes.
- Maintaining two serializers and two semantic contracts would increase test and maintenance burden on the small-device/local-first project.
- A v1 compatibility mode can be reconsidered if actual external consumers are identified before the v2 release.

This is a recommendation, not an approved implementation decision. No serializer or runtime behavior is changed by this document.

### 6.2 Initial rule version identifiers

**Recommended convention:** start each existing rule at `1` for the first explicitly versioned G3 inventory; increment a rule's version when its detection logic, required evidence, interpretation, or output meaning changes materially. Rule IDs remain stable. This convention should be confirmed before G3.1 implementation.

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
- [ ] Maintainer approves schema-v2 compatibility strategy.
- [ ] Maintainer confirms initial rule-version convention.
- [ ] Capture a real deterministic report fixture from a reproducible test input.
- [ ] Verify post-merge CI on the plan merge commit or a later `main` commit.

**Current status:** baseline source inspection recorded; G3.0 is not complete until the open decisions and fixture/verification items are resolved. No application source changes are made in this baseline document.
