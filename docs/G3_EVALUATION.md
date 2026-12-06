# G3.3 Evaluation Corpus

## Purpose and scope

This is the first reproducible evaluation corpus for Syntra Guardian's deterministic review engine. It contains 18 synthetic fixtures with explicit scenario descriptions, bounded pull-request inputs, expected input/report completeness, expected finding rule IDs, selected check outcomes, evidence tokens, and label rationales.

The corpus is a regression and behavior-characterization tool. It is **not** a representative sample of production pull requests and does not establish production precision, recall, false-positive rate, false-negative rate, security coverage, or reviewer time saved.

## Reproduce

Run the corpus test with the repository's locked dependencies:

```sh
CARGO_BUILD_JOBS=2 cargo test --test evaluation_corpus --locked
```

The test invokes the production `review` function and `ReviewReportV2::from_snapshot`. It checks fixture outcomes, validates selected structured evidence, and verifies stable schema-v2 serialization across repeated evaluations. It does not call GitHub, use model APIs, or execute fixture content.

Run the full verification gates separately:

```sh
CARGO_BUILD_JOBS=2 cargo check --all-targets --locked
CARGO_BUILD_JOBS=2 cargo test --all-targets --locked
CARGO_BUILD_JOBS=2 cargo clippy --all-targets --all-features --locked -- -D warnings
git diff --check
```

## Corpus coverage

| IDs | Scenario group | What is characterized |
|---|---|---|
| G3E-001 | Documentation-only | Clean non-source change |
| G3E-002–004 | Source/test paths | Path signals and inability to prove test relevance |
| G3E-005–007 | Workflow | Inline/multiline permission patterns and broad workflow-file false-positive risk |
| G3E-008–009 | Dependencies | Manifest and lockfile changes |
| G3E-010–011 | Public API | Added public-looking declaration versus comment/string text |
| G3E-012–013 | Missing patches | Non-Rust missing patch and relevant Rust missing patch |
| G3E-014–015 | Incomplete listing | Pagination and patch-budget stop metadata |
| G3E-016 | Metadata | Malformed commit identifier |
| G3E-017 | Mixed changes | Multiple rule signals in one snapshot |
| G3E-018 | Adversarial shape | Unusual filename, malformed diff, duplicate added lines |

## Labeling and metric interpretation

Expected outcomes are labels for the current implementation's intended observable behavior, not claims about the underlying change's actual safety or correctness. Each fixture carries a rationale so future rule changes require deliberate relabeling.

The synthetic set is deliberately small and hand-authored. It is useful for deterministic regression checks and examples of known limitations, but it is not suitable for meaningful aggregate precision/recall estimates. In particular:

- A workflow-file change currently produces a workflow finding even when the changed line is a harmless comment; G3E-007 records this known broad signal.
- A changed test path cannot prove that tests cover the changed source; G3E-002 and G3E-003 deliberately share the same `not_evaluated` outcome.
- Public API detection is a bounded added-line lexical heuristic, not Rust parsing or semantic API compatibility analysis.
- G3E-015 models the explicit patch-budget stop state. It does not allocate a patch at the 2 MiB boundary or independently test the collector's byte accounting.
- The corpus does not currently include independently labeled real PRs, reviewer judgments, or a complete oracle for all possible findings.

Do not calculate or publish production false-positive/false-negative rates from these 18 synthetic cases. Add a separately reviewed, privacy-conscious real-world dataset before making such claims.

## Real-world CLI integration observations

### Method

On 2026-12-06, the maintainer ran three anonymous, read-only CLI reviews against public pull requests. The runs explicitly unset `GITHUB_TOKEN` and all three Syntra Guardian GitHub App configuration variables. The inspector retrieved pull-request metadata and changed-file patches, then evaluated the existing compiled-in deterministic rules.

All three commands returned normally. Each report stated `input_complete: true`, reported no collection limitations, and did not execute PR-controlled code. No GitHub comments, reviews, approvals, pushes, or other writes were performed. No model-provider API calls were involved; GitHub API calls were used to retrieve the public pull-request metadata and changed-file patches.

These are integration observations supplied from the maintainer's local CLI output. They are not independently labeled quality examples and are not a statistically meaningful sample.

### Observed cases

| Case | Pull request | Change profile | Observed result |
|---|---|---|---|
| A | [gd2bk1ng/syntra_lang#14](https://github.com/gd2bk1ng/syntra_lang/pull/14) | Rust example and test paths; draft PR | One informational `GDN-TEST-001` finding. The check was `not_evaluated` because path presence cannot establish a source-to-test relationship. Three changed files were inspected. |
| B | [gd2bk1ng/syntra_lang#11](https://github.com/gd2bk1ng/syntra_lang/pull/11) | GitHub Actions workflow changes | One warning `GDN-WORKFLOW-001` finding requiring maintainer review of triggers, permissions, action pinning, and untrusted-input handling. Two changed files were inspected. |
| C | [laudebugs/laminapdf#1012](https://github.com/laudebugs/laminapdf/pull/1012) | Cargo dependency manifest and lockfile changes | One warning `GDN-DEPENDENCY-001` finding recommending review of provenance, maintenance, licensing, feature flags, and supply-chain risk. Two changed files were inspected. |

The reports also recorded valid-looking base/head SHA metadata and successful patch retrieval for all inspected files. Other applicable checks passed when their required evidence was available; checks outside the observed change profile were not evidence of broader rule correctness.

### What these observations establish

- The anonymous public-repository path can retrieve metadata and patches for these three examples without a configured GitHub token or App credentials.
- The CLI can pass three distinct change profiles through the existing deterministic review/report path: source/test paths, workflow files, and dependency manifests/lockfiles.
- The current test-path rule conservatively declines to infer source-to-test coverage from path names alone.
- The current workflow and dependency rules produce review signals for the corresponding changed-file categories.
- The tested reports represented their collected inputs as complete and reported no collection limitations for these cases.

### What they do not establish

- They do not establish that any finding was correct, incorrect, useful, or actionable; no independent maintainer labels or reviewer judgments were collected.
- They do not measure precision, recall, false-positive rate, false-negative rate, review fatigue, time saved, or security effectiveness.
- Three selected public PRs do not represent the distribution or difficulty of real pull requests.
- They do not test authenticated private-repository access, GitHub App installation behavior, write paths, or policy loading.
- These live PR observations do not establish behavior for incomplete file listings, missing/truncated patches, API changes, or error paths. Separately, deterministic localhost HTTP-adapter tests cover successful JSON/header handling, HTTP 403/429 status handling without response-body disclosure, malformed JSON, redirects, and the 4 MiB response bound. They do not establish GitHub-specific rate-limit recovery (including `Retry-After`/reset handling), real network failure behavior, timeout behavior, or partial retrieval through the live API.
- They do not test every rule or prove that a `passed` result is correct outside the exact evidence available in each report.

Keep these cases separate from the 18 synthetic fixtures. Do not add them to synthetic fixture counts or use them to calculate quality metrics.

## Determinism

For each fixture, the runner evaluates the same immutable in-memory snapshot twice and compares the complete serialized schema-v2 report. This detects nondeterminism in the report path exercised by these fixtures; it does not prove determinism for all possible inputs, process environments, or future tool versions.

## Resource measurement

Runtime, peak RSS, CPU, and report-size measurements are recorded in [G3_RESOURCE_BENCHMARK.md](G3_RESOURCE_BENCHMARK.md). All six synthetic workload profiles have now been run three times each as separate processes on the maintainer's Linux Mint 22.3 device, with five in-process iterations per process. All 18 repeated processes exited successfully, produced empty stderr, and recorded zero major page faults and zero process swaps. The largest observed process peak RSS was 4,820 KiB.

The raw repeat observations are retained locally in `g3-resource-repeat-20261206-074514/`; they are not committed in the repository. The benchmark remains a synthetic, offline characterization of the review/schema-v2/serialization path, not a measurement of the entire long-running Guardian application. It does not establish a general performance budget, production quality, or universal 8 GiB suitability.

## Remaining evaluation gaps

The current evidence supports closing neither production-quality evaluation nor the full G3.3 measurement gate. The following gaps remain explicit:

1. **Independent real-world labels:** Collect a broader, privacy-conscious set of real PR examples with maintainer judgments about finding correctness, missed issues, usefulness, and dismissals before considering quality metrics.
2. **API-change profile:** Exercise public API additions and relevant negative cases against real or carefully reviewed examples. The synthetic corpus includes public-looking Rust declaration and comment/string negative cases, but the three live CLI runs did not include a public-API change profile.
3. **Incomplete-input and collector boundaries:** The synthetic corpus models incomplete listings and missing patches. Eight deterministic collector tests exercise pagination completion, the ten-page stop, missing patches, exact patch-budget boundaries, retention behavior, and page-fetch error propagation. These tests exercise the production collection helper with a stubbed page fetcher; they do not exercise the complete CLI against GitHub's live file-listing endpoint or prove behavior for every malformed API payload. G3E-015 remains a report-state fixture, not a live API integration test.
4. **Error handling:** Local HTTP-adapter tests cover HTTP 403/429 responses, malformed JSON, redirects, oversized bodies, expected request headers, and successful parsing. The adapter rejects non-2xx responses and does not echo error response bodies. Still untested are connection failures, read/write/connect timeout behavior, GitHub rate-limit headers and reset/retry guidance, unexpected-but-valid JSON shapes, and end-to-end partial retrieval.
5. **Broader operational behavior:** Long-running operation, concurrent reviews, full application memory, and private-repository/App-authenticated operation remain outside the evidence collected so far.

Do not expand product scope to close these gaps. Prefer a small, bounded evaluation follow-up, and only collect additional real PR data with appropriate privacy and maintainer review.

## G3.3 checkpoint assessment

**Status: IN PROGRESS — synthetic corpus and three-process resource repetition are verified; selected anonymous live integrations are recorded; evaluation closure criteria are not yet fully met.**

Completed evidence:
- The 18-case synthetic corpus is version-controlled and reproducible.
- Expected fixture outcomes have explicit rationales and the test exercises production review and schema-v2 report construction.
- Three anonymous, read-only live CLI integrations completed for three distinct change profiles.
- Six synthetic resource profiles each completed in three independent processes (18 total) on the current Linux Mint 22.3 device; raw local outputs and process-level measurements are retained and summarized in the resource benchmark document.

Not yet established:
- Representative or independently labeled real-world quality data.
- Meaningful production precision/recall or reviewer-impact metrics.
- A live API-change profile and end-to-end live collector behavior for incomplete inputs; connection/timeout behavior and GitHub rate-limit reset/retry handling remain unestablished.

G3.3 should remain open until the maintainer and implementation review decide whether the remaining gaps require a narrowly scoped follow-up or are explicitly deferred with a reduced claim. Do not silently mark the evaluation gate complete.

