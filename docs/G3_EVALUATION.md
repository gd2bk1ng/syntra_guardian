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

The report-blind real-world evaluation procedure is specified in [G3_REAL_PR_EVALUATION_PROTOCOL.md](G3_REAL_PR_EVALUATION_PROTOCOL.md). A 12-case public-PR candidate frame has been frozen privately; human labels and Guardian runs remain pending. The private manifest does not include Guardian findings and is not committed to this repository.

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

On 2026-12-06, the maintainer ran three initial anonymous, read-only CLI reviews against public pull requests. Those runs explicitly unset `GITHUB_TOKEN` and all three Syntra Guardian GitHub App configuration variables. Four additional complete-input live reviews and one live incomplete-input review were subsequently recorded against public pull requests. The saved reports and stderr establish the CLI invocations and their reported outcomes; the additional records do not independently establish the authentication environment used for those invocations.

The reports show pull-request metadata and changed-file patches being evaluated by the existing compiled-in deterministic rules. The four additional complete-input reports state `input_complete: true` with no collection limitations. The additional Zed report states `input_complete: false`, identifies missing patch coverage, and marks `GDN-DIFF-001` as `not_evaluated`. The recorded commands are review invocations; no PR-controlled code execution is part of this inspection path.

These are integration observations supplied from the maintainer's local CLI output. They are not independently labeled quality examples and are not a statistically meaningful sample.

### Observed cases

| Case | Pull request | Change profile | Observed result |
|---|---|---|---|
| A | [gd2bk1ng/syntra_lang#14](https://github.com/gd2bk1ng/syntra_lang/pull/14) | Rust example and test paths; draft PR | One informational `GDN-TEST-001` finding. The check was `not_evaluated` because path presence cannot establish a source-to-test relationship. Three changed files were inspected. |
| B | [gd2bk1ng/syntra_lang#11](https://github.com/gd2bk1ng/syntra_lang/pull/11) | GitHub Actions workflow changes | One warning `GDN-WORKFLOW-001` finding requiring maintainer review of triggers, permissions, action pinning, and untrusted-input handling. Two changed files were inspected. |
| C | [laudebugs/laminapdf#1012](https://github.com/laudebugs/laminapdf/pull/1012) | Cargo dependency manifest and lockfile changes | One warning `GDN-DEPENDENCY-001` finding recommending review of provenance, maintenance, licensing, feature flags, and supply-chain risk. Two changed files were inspected. |

The reports also recorded valid-looking base/head SHA metadata and successful patch retrieval for all inspected files. Other applicable checks passed when their required evidence was available; checks outside the observed change profile were not evidence of broader rule correctness.

### Additional live CLI observations

The following five saved reports were inspected on 2026-12-06. Four are complete-input reviews; one is an incomplete-input review caused by unavailable patch coverage.

| Case | Pull request | Change profile | Observed result |
|---|---|---|---|
| D | [hyperium/hyper#4277](https://github.com/hyperium/hyper/pull/4277) | Documentation-only change | Complete input; two changed-file patches available; applicable checks passed; no findings. |
| E | [hyperium/hyper#4293](https://github.com/hyperium/hyper/pull/4293) | Public API addition | Complete input; five changed-file patches available; one informational `GDN-API-001` finding for the potential public `idle_timeout` declaration. `GDN-TEST-001` was `not_evaluated` because test-path presence did not establish a source-to-test relationship. |
| F | [tokio-rs/tokio#8850](https://github.com/tokio-rs/tokio/pull/8850) | Rust source change without an obvious test-file change | Complete input; two changed-file patches available; one warning `GDN-TEST-001` finding. |
| G | [tokio-rs/tokio#8878](https://github.com/tokio-rs/tokio/pull/8878) | Rust source and test paths both changed | Complete input; four changed-file patches available; informational `GDN-TEST-001` finding and `not_evaluated` check because path presence cannot establish test relevance. |
| H | [zed-industries/zed#58788](https://github.com/zed-industries/zed/pull/58788) | Incomplete patch coverage | Eight files inspected; at least one file had no patch. The report set `input_complete: false`, marked `GDN-DIFF-001` `not_evaluated`, and included limitations explaining that full diff coverage was unavailable. The CLI stderr warned users to inspect limitations before relying on findings. |

These records are retained locally in `g3-live-reviews-20261206-054250/` and `g3-incomplete-input-20261206-060317/`; they are not committed as a dataset. The API-change case establishes that the lexical detector emitted a signal for this observed declaration, not that it performed semantic Rust analysis or judged API compatibility. The incomplete-input case exercises a live missing-patch outcome; it does not establish live pagination truncation, a live page-fetch failure, or every incomplete-listing condition.

### What these observations establish

- The three initial anonymous examples establish that the public-repository path retrieved metadata and patches without a configured GitHub token or App credentials. The saved outputs for the five additional reports do not independently establish their authentication environment.
- Across the eight recorded live observations, the CLI exercised source/test-path changes, workflow changes, dependency manifest/lockfile changes, documentation-only changes, a potential public API addition, source changes without an obvious test-path change, and missing-patch incomplete input.
- The current test-path rule conservatively declines to infer source-to-test coverage from path names alone.
- The current workflow and dependency rules produce review signals for the corresponding changed-file categories.
- The four additional complete-input reports declared no collection limitations; the fifth additional report explicitly declared incomplete input because patch coverage was unavailable.

### What they do not establish

- They do not establish that any finding was correct, incorrect, useful, or actionable; no independent maintainer labels or reviewer judgments were collected.
- They do not measure precision, recall, false-positive rate, false-negative rate, review fatigue, time saved, or security effectiveness.
- Eight selected public PR observations still do not represent the distribution or difficulty of real pull requests.
- They do not test authenticated private-repository access, GitHub App installation behavior, write paths, or policy loading.
- The live observations include one positive public-API lexical signal and one live missing-patch/incomplete-input case, but they do not establish semantic API compatibility analysis, API-detector recall, live incomplete-pagination handling, live page-fetch failure behavior, or every malformed/incomplete API response path. Separately, deterministic localhost HTTP-adapter tests cover successful JSON/header handling, HTTP 403/429 status handling without response-body disclosure, malformed JSON, redirects, and the 4 MiB response bound. They do not establish GitHub-specific rate-limit recovery (including `Retry-After`/reset handling), real network failure behavior, timeout behavior, or live rate-limit recovery.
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
2. **API-change profile:** A live Hyper PR now exercises a positive public-API addition signal, and the synthetic corpus includes public-looking Rust declaration and comment/string negative cases. Broader independently reviewed positive and negative examples are still needed before making claims about detector quality, recall, or semantic API compatibility.
3. **Incomplete-input and collector boundaries:** The synthetic corpus models incomplete listings and missing patches. Eight deterministic collector tests exercise pagination completion, the ten-page stop, missing patches, exact patch-budget boundaries, retention behavior, and page-fetch error propagation using a stubbed fetcher. Three additional local TCP mock-server integration tests now exercise the actual HTTP JSON adapter and bounded collector together: a full 100-file page followed by a short final page (102 files total), an exact 2 MiB patch followed by an over-budget patch, and a later-page HTTP 500 that propagates without returning partial success or exposing the response body. A live Zed PR review also encountered unavailable patch coverage and correctly returned `input_complete: false` with `GDN-DIFF-001` `not_evaluated`. These localhost tests establish the tested HTTP/collector composition, not live GitHub pagination-limit behavior, live page-fetch failure, or every malformed API payload. G3E-015 remains a report-state fixture, not a live pagination-limit integration test.
4. **Error handling:** Local HTTP-adapter tests cover HTTP 403/429 responses, malformed JSON, redirects, oversized bodies, expected request headers, and successful parsing. The three local HTTP/collector integration tests additionally verify real page requests across pagination, patch-budget enforcement at the collector boundary, and fail-closed behavior after a later-page HTTP 500. The adapter rejects non-2xx responses and does not echo error response bodies. Still untested are connection failures, read/write/connect timeout behavior, GitHub rate-limit headers and reset/retry guidance, unexpected-but-valid JSON shapes, real GitHub transport behavior, and recovery/retry behavior.
5. **Broader operational behavior:** Long-running operation, concurrent reviews, full application memory, and private-repository/App-authenticated operation remain outside the historical G3 evidence. Two controlled private-repository/App-authenticated SHA-256 smoke tests passed on 2026-12-12 and 2026-12-13 against the same dedicated fixture, on two Guardian commits; see the separate G2 operational evidence note below.

Do not expand product scope to close these gaps. Prefer a small, bounded evaluation follow-up, and only collect additional real PR data with appropriate privacy and maintainer review.

## G3.3 checkpoint assessment

**Historical checkpoint before maintainer closure: IN PROGRESS.** The evidence recorded at that checkpoint is summarized below. The subsequent maintainer closure decision and explicit deferrals are authoritative; see “Maintainer closure decision” at the end of this document.

Completed evidence:
- The 18-case synthetic corpus is version-controlled and reproducible.
- Expected fixture outcomes have explicit rationales and the test exercises production review and schema-v2 report construction.
- Eight live CLI observations are recorded: three initial anonymous integrations plus five additional public-PR reports covering documentation-only, public-API addition, source without an obvious test-path change, source/test-path changes, and missing-patch incomplete input. The additional five records' authentication environment is not independently established by their saved outputs.
- Six synthetic resource profiles each completed in three independent processes (18 total) on the current Linux Mint 22.3 device; raw local outputs and process-level measurements are retained and summarized in the resource benchmark document.
- Three local TCP mock-server integration tests exercise the production HTTP adapter and bounded collector composition for full-page pagination, the exact patch-byte boundary, and later-page HTTP failure; all passed locally and in hosted CI.

Not yet established:
- Representative or independently labeled real-world quality data.
- Meaningful production precision/recall or reviewer-impact metrics.
- Broader API-change quality/negative-case evaluation, live GitHub pagination and page-fetch-failure behavior, connection/timeout behavior, and GitHub rate-limit reset/retry handling remain unestablished.

Historical status at the time of this checkpoint: G3.3 remained open pending a maintainer decision. The maintainer has since explicitly deferred the remaining gaps with reduced claims and closed the bounded characterization milestone; see the closure decision below.



## Maintainer closure decision — 2026-12-06

**G3.3 status: CLOSED — bounded evaluation characterization, with explicit deferred gaps.**

The maintainer approved closing G3.3 on the basis of the evidence and reduced claims recorded above. This decision closes the bounded characterization milestone; it does **not** declare production-quality evaluation complete and does not convert untested behavior into verified behavior.

The following gaps are explicitly deferred and remain unverified:

1. **Independent real-world labels and quality metrics:** No representative, independently labeled PR corpus or reviewer judgments are available. Do not claim production precision, recall, false-positive/false-negative rates, reviewer impact, or security effectiveness.
2. **Semantic Rust/API analysis:** Public API detection remains a lexical heuristic. Semantic compatibility analysis and detector-quality claims are out of scope for this milestone.
3. **Live GitHub collector edge cases:** Local mock-server tests establish only the tested HTTP-adapter/collector composition. Live GitHub pagination-limit behavior, live page-fetch failures, and all malformed/incomplete API response shapes remain unverified.
4. **Transport and recovery:** Connection failures, timeout behavior, GitHub rate-limit reset/retry guidance, and recovery/retry behavior remain unverified.
5. **Broader operational behavior:** Two controlled private SHA-256 App-authenticated smoke tests passed on 2026-12-12 and 2026-12-13 against the same dedicated fixture, but they are not evidence of review quality and are not part of the G3 dataset. Concurrency, long-running operation, full-application resource use, repeatability across repositories/installations, and broader private-repository/App-authenticated operation remain unverified.
6. **Platform coverage:** Debian 13 Trixie and other compatibility targets remain unverified; the recorded resource measurements characterize one Linux Mint 22.3 device only.

The accepted claims are limited to the synthetic regression corpus, the eight recorded public-PR CLI observations and their stated authentication limitations, deterministic collector/HTTP tests, and the six synthetic resource profiles repeated across three independent processes on one device. These are behavior-characterization evidence, not production quality or universal compatibility guarantees.

No additional implementation or benchmark reruns are required to close this bounded milestone. Any future work on deferred gaps must be separately scoped, evidence-driven, and approved. G3.4 documentation/review/release work remains a separate gate.

This decision supersedes earlier statements in this document that G3.3 must remain open pending these same gaps. The gaps are now **DEFERRED**, not resolved.

## Separate G2 operational evidence — 2026-12-12 and 2026-12-13

After the G3.3 closure, two controlled live trusted-mode smoke tests passed against the same dedicated private SHA-256 test repository and PR #1. The first passed on Guardian head `34e7131cbea1991d47708aa3d50334803927c478` on 2026-12-12. The second passed on the updated combined Guardian head `3034ced4f1086c33ac1c405af62ac82f9baeed5f` on 2026-12-13, after the explicit installation-suspension parsing and bounded-pagination hardening were included. The second complete schema-v2 report verified repository ID `1492558926`, exact `refs/heads/main` trust binding, SHA-256 Git object format, verified policy provenance and parsing, complete input (one file, one patch, no missing patches), the expected `GDN-POLICY-001` policy finding, and an empty limitations list. Its branch-protection status remained `not_checked`. The reports concern two Guardian commits on the same fixture, not independent repository/installation coverage.

This is separate G2 integration evidence, not a ninth G3 live observation and not a new quality label. It does not alter the G3.3 accepted claims or establish precision/recall, security effectiveness, concurrency, long-running behavior, failure recovery, broad GitHub compatibility, or repeatability across repositories/installations. The G2 plan records both Guardian SHAs and the shared test PR/base/head identities in sections 13.12 and 13.13.
