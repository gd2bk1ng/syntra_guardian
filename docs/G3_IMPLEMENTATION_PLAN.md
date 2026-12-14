# G3 — Deterministic Review Intelligence: Implementation Plan

**Status:** Approved implementation plan — G3.0–G3.2 implementation slices merged; G3.3 CLOSED as bounded evaluation characterization with explicit deferred/unverified gaps; G3.4 documentation, review, and release gate IN PROGRESS.
**Baseline:** `main` at the time this branch was created
**Scope:** G3.0–G3.4 only
**Implementation state:** G3.0, G3.1a–G3.1d, and the G3.2 test/API, workflow, and incomplete-listing correctness slices are merged. G3.3 is CLOSED as bounded evaluation characterization: the evidence includes an 18-case synthetic corpus, eight live public-PR observations with documented authentication limitations, collector/HTTP integration tests, and six synthetic resource profiles repeated across three independent processes. Independently labeled real-world quality data, semantic Rust/API analysis, additional live GitHub/transport/recovery cases, broader operational behavior, broader private-repository/App-authenticated operation beyond two controlled runs against the same dedicated SHA-256 fixture, and Debian 13/other platform validation remain DEFERRED / UNVERIFIED. This is not a production-quality evaluation sign-off. G3.4 documentation, review, and release work remains IN PROGRESS; see `docs/G3_EVALUATION.md` for the bounded evidence and non-claims.

## 1. Purpose

G3 makes Guardian's deterministic review output more reliable, explainable, reproducible, and measurable before optional AI assistance or automated repair is considered.

The governing rule is:

> A check may report only what its available, validated evidence supports. Missing or ambiguous evidence must never be converted into a clean result.

G3 preserves the existing small Rust architecture and read-only review boundary. It does not introduce a heavyweight framework, paid service, hosted dependency, or new execution authority.

## 2. Baseline and constraints

The plan builds on the existing read-only pull-request inspector and its bounded GitHub input handling. Existing checks include metadata validation, diff completeness, workflow permission heuristics, dependency-change detection, test-path heuristics, and potential public Rust API detection.

The initial audit identified design risks that must be converted into regression tests before or alongside changes:

- A public-API check may appear clean when a relevant Rust patch is unavailable.
- The presence of any changed test path must not be represented as proof that changed source is adequately tested.
- Workflow permission detection is lexical and must disclose its limitations, including unsupported YAML layouts.
- Evidence represented only as free-form strings is difficult to locate, deduplicate, and compare.
- A schema version alone does not identify the exact rule implementation or inputs that produced a report.
- There is not yet a representative, labeled evaluation corpus or measured quality baseline.

These are audit observations and risks, not claims that a particular production report is already a confirmed false positive or false negative. G3 must establish reproducible fixtures before making quality claims.

Constraints:

- Keep inspection read-only; do not execute PR-controlled code.
- Keep policy provenance distinct from evidence that a policy source is trusted.
- Compiled-in rules must not be described as policy loaded from a verified PR base.
- Preserve bounded input, pagination, patch, memory, and output behavior.
- Prefer existing dependencies and standard-library solutions; justify any dependency by concrete value and measured cost.
- Remain useful without paid APIs or hosted infrastructure, including on constrained 8 GB systems.
- Preserve the existing G0/G1/G2 trust boundaries and tests.
- Do not change `main` directly. Work in small reviewed pull requests.

## 3. Delivery sequence

### G3.0 — Freeze baseline and define contracts

**Goal:** Make current behavior measurable before changing it.

Tasks:

1. Record the exact starting commit, current test inventory, current report examples, and existing limits.
2. Add or finalize a rule inventory. For each rule record its stable ID, initial rule version, method/classification, required inputs, scope, known limitations, and missing-input behavior.
3. Define the report-v2 contract and compatibility policy before changing serialized output.
4. Convert the audit risks into focused regression fixtures, especially missing Rust patches, unrelated test changes, and multiline workflow permission declarations.
5. Capture a deterministic baseline from the existing fixtures. Do not describe it as a quality benchmark until expected outcomes have been independently labeled.

**Exit criteria:**

- Baseline and rule inventory are documented.
- Each rule has explicit required-input and insufficient-evidence behavior.
- Schema versioning and migration policy are approved.
- Regression cases reproduce the identified risks.
- No production rule behavior has been silently reinterpreted.

### G3.1 — Versioned evidence and report contract

**Goal:** Reports explain which tool, rules, policy source, and inputs produced each result.

Tasks:

1. Introduce an explicit report schema version without silently changing v1 semantics.
2. Add tool identity/version and rule-set identity/version metadata where available. Unknown build revision must be represented as unavailable, never fabricated.
3. Record PR identity and base/head commit identifiers, input coverage, completeness, and content hashes for the precisely defined input representation.
4. Define canonical hash inputs. Hashing must use documented bytes or a deterministic canonical serialization; do not hash ambiguous display strings.
5. Represent policy source explicitly. The G3 corpus initially uses the compiled-in source; the separate G2 trusted-base mode is now integrated in `main` behind explicit `--trust-config PATH --report-format v2` flags. When that mode supplies a target policy, report provenance must include verified source revision and content identity. Never assert a trusted source when verification is unavailable or incomplete.
6. Give findings stable IDs derived from documented stable inputs. Keep finding identity separate from display text and line numbers that may shift.
7. Add structured evidence: path, diff side, line/hunk location when genuinely available, evidence kind, bounded excerpt or matched value, and input-hash reference.
8. Represent unavailable locations as unavailable/null. Never invent line numbers or infer a precise location from incomplete patches.
9. Define finding classification (for example metadata, lexical heuristic, syntax-aware, semantic, or coverage) and confidence as a conservative qualitative assessment, not a calibrated probability.
10. Define explicit check outcomes:
    - `passed`: evaluated with sufficient required evidence and no finding.
    - `findings`: evaluated and one or more findings were produced.
    - `not_evaluated`: required evidence was unavailable or insufficient.
    - `error`: the rule could not complete reliably.
11. Keep input completeness, per-rule evaluability, and overall report completeness distinct. A report may contain useful findings and still be incomplete.
12. Bound evidence excerpts, finding counts, and serialized report size.

**Schema compatibility policy:**

- Do not silently reinterpret or mutate v1 fields while continuing to label output as v1.
- Before implementation, decide and document whether the CLI offers an explicit v1 compatibility mode or makes a clearly declared v2 breaking-output transition.
- If v1 compatibility is retained, test it against frozen v1 fixtures and keep its semantics unchanged.
- If v2 becomes the default without a compatibility mode, document the breaking change, migration mapping, and consumer-visible release note.
- Never emit a mixed or ambiguous payload that claims v1 while carrying v2 semantics.

**Exit criteria:**

- Schema contract and compatibility behavior are tested.
- Equivalent inputs and tool/rule versions produce equivalent normalized reports.
- Every finding has stable rule identity and bounded evidence or a clear reason why precise evidence is unavailable.
- Incomplete inputs cannot produce a false complete/clean report.

### G3.2 — Deterministic rule correctness

**Goal:** Make each existing rule conservative about what it claims.

Work rule by rule. Avoid broad rewrites; retain the rule's stable ID and increment its rule version whenever behavior or interpretation changes materially.

- **GDN-META-001:** Validate metadata shape. A valid-looking SHA is not proof that the commit exists, is reachable, or is trusted.
- **GDN-DIFF-001:** Distinguish an empty diff from an unavailable patch. Track pagination, file-list, patch, and size-limit coverage. Explain exactly why input is incomplete.
- **GDN-WORKFLOW-001:** Treat workflow detection as a bounded lexical heuristic. Inspect added lines plus diff context needed to recognize inline/multiline write permissions and `pull_request_target` only when declared as a workflow event under `on:`. Ignore matching text in unrelated values such as shell commands; cover formatting and comment-only text. Report matched patterns as warnings, never as confirmed security errors. Do not claim complete YAML interpretation or effective permissions. If the changed-file listing is incomplete and no workflow file was observed, return `not_evaluated`, not `passed`; preserve positive workflow findings and disclose incomplete listing coverage.
- **GDN-DEPENDENCY-001:** Identify supported manifest and lockfile paths. Distinguish manifest changes from lockfile-only changes where practical. Do not imply vulnerability, license, or supply-chain analysis that has not been performed. If the changed-file listing is incomplete and no dependency file was observed, return `not_evaluated`, not `passed`; preserve positive dependency findings and disclose incomplete listing coverage.
- **GDN-TEST-001:** Report changed test-path presence only as a path-based signal. When Rust source and any test path change together, emit an informational finding and `not_evaluated`; the path-only relationship is unproven, even if the test path appears relevant. With source changes and no test path, retain the warning. With no Rust source changes, the rule may pass only when the changed-file listing is complete. If the listing is incomplete and no Rust source was observed, return `not_evaluated`. Preserve positive source/test-path findings and disclose incomplete listing coverage. Never claim regression adequacy.
- **GDN-API-001:** Evaluate only when the relevant Rust patch and file-list coverage is sufficient. If no public declaration is found and any changed Rust patch is missing or the changed-file listing is incomplete, report `not_evaluated`, not `passed`. If available patches establish a positive public-declaration finding, preserve that finding while disclosing unavailable Rust patches or incomplete listing coverage in the check summary and report completeness. Do not claim semantic compatibility analysis.

The first G3.2 correctness slice incremented GDN-TEST-001 and GDN-API-001 to schema-v2 rule version 2. The workflow-rule slice incremented GDN-WORKFLOW-001 to version 2. The incomplete-listing slice increments GDN-WORKFLOW-001, GDN-TEST-001, and GDN-API-001 to version 3, and GDN-DEPENDENCY-001 to version 2, because their clean-result semantics now require a complete changed-file listing. Positive findings from observed files remain findings, with incomplete coverage disclosed. Keep rule IDs stable. The schema-v1 JSON shape remains unchanged; the frozen pre-G3 fixture remains historical evidence, while current behavior is covered by dedicated regression tests.

Every rule must specify:
- Required inputs and the exact scope examined.
- Behavior for missing, truncated, malformed, or over-limit inputs.
- Classification and confidence rationale.
- Evidence and location requirements.
- Known blind spots and explicit non-claims.
- Stable rule version and regression fixtures.

**Exit criteria:**

- All rule-specific regression tests pass.
- No rule reports `passed` when its required evidence is missing.
- Heuristic output is visibly distinguished from syntax-aware or semantic analysis.
- Existing trust-boundary behavior remains unchanged.

### G3.3 — Evaluation corpus and measurements

**Goal:** Establish a reproducible basis for quality and resource claims.

Start with small synthetic fixtures. Each fixture must include an ID, scenario, input files/metadata/patches, expected completeness, expected check outcomes/findings, expected evidence, and documented limitations.

Minimum scenario coverage:

1. Documentation-only change.
2. Source change with a relevant test change.
3. Source change with an unrelated test change.
4. Source change with no test-path change.
5. Workflow permission escalation in a simple layout.
6. Workflow permission declaration across multiple YAML lines.
7. Harmless workflow formatting/comment changes.
8. Dependency manifest change.
9. Lockfile-only dependency change.
10. Potential public API addition.
11. Public-looking text inside comments or strings.
12. Binary/generated file with no patch.
13. Missing patch for a relevant Rust file.
14. Truncated file pagination.
15. Patch or response size-limit reached.
16. Malformed commit metadata.
17. Mixed source, workflow, dependency, and documentation changes.
18. Adversarial filenames, malformed diff structure, duplicate evidence, and bounded-output cases.

Measure:
- Fixture-level true/false positives and true/false negatives where labels support those terms.
- Precision/recall only when the corpus and ground truth are sufficient to make those metrics meaningful.
- Incomplete-input handling and rule-level evaluability.
- Runtime, peak memory, and report size for documented workloads.
- Regression stability across rule/schema versions.

Record hardware, OS, Rust/tool versions, input sizes, workload, cache conditions, raw results, and methodology. Benchmark the constrained 8 GB machine. Do not extrapolate from synthetic fixtures to production accuracy without real-world evaluation.

**Exit criteria:**

- Corpus is version-controlled and reproducible.
- Expected outcomes have explicit rationale.
- Regression results are stable and explainable.
- Resource measurements include methodology and raw observations.
- Quality claims are limited to what the corpus actually establishes.

### G3.4 — Documentation, review, and release gate

**Goal:** Deliver a coherent, reviewed G3 slice without overstating completion.

Tasks:

1. Update README current-state wording to distinguish merged implementation, verified tests, and outstanding evaluation/operational work.
2. Update architecture and policy documentation to match the actual schema and trust behavior.
3. Update the roadmap only for work demonstrably completed; keep trusted-base policy loading, App installation/live authentication, lifecycle/deduplication, caching, and later milestones explicitly separate if unfinished.
4. Document schema migration and compatibility behavior.
5. Publish known limitations and evaluation methodology.
6. Review the complete diff for trust-boundary changes, dependency changes, accidental write/execution paths, and claims unsupported by tests.
7. Run required local checks and exact PR-head CI; verify post-merge CI before calling the work merged/verified.

**Exit criteria:**

- Documentation matches implementation and test evidence.
- No unsupported security, semantic-analysis, compliance, or accuracy claims.
- Required local checks and hosted PR CI pass.
- Maintainer explicitly approves the implementation PR before merge.

## 4. Required verification gates

Run the repository's established checks with the constrained-device job limit:

```sh
CARGO_BUILD_JOBS=2 cargo check --all-targets --locked
CARGO_BUILD_JOBS=2 cargo test --all-targets --locked
CARGO_BUILD_JOBS=2 cargo clippy --all-targets --all-features --locked -- -D warnings
git diff --check
```

Formatting must follow the repository's file-scoped workflow. Do not use broad formatting commands that rewrite unrelated files. For a module declaration file, preserve the established `skip_children=true` behavior.

Also require:

- Existing trust-boundary and authentication tests remain green.
- New schema, completeness, rule, corpus, determinism, and adversarial tests pass.
- No test relies on PR-controlled code execution in the inspector.
- Exact PR-head hosted CI succeeds.
- Post-merge `main` CI succeeds before marking the slice verified.

A successful command is evidence only for the check it actually ran. It is not proof of overall security or correctness.

## 5. Explicitly out of scope

This plan does not authorize or implement:

- GitHub App private-key generation, App installation, or live authentication.
- Defining or expanding trusted-base policy loading is outside this G3 plan; the existing G2 implementation is documented in `G2_TRUSTED_BASE_POLICY_PLAN.md`. Compiled-in rules must never be described as verified repository policy.
- GitHub comments, reviews, approvals, merges, pushes, or permission changes.
- Local report dashboard (G4) and AI context packing or model calls (G5).
- Automated repair or file modification (G6).
- PR-code execution, sandboxing, or a coding agent (G7).
- Persistent cross-repository memory/agent behavior (G8).
- Caching, finding lifecycle, suppressions, or broad change-impact analysis unless separately scoped and approved after the core G3 evidence contract is stable.

These remain separate design and approval gates. G3 must not quietly expand into them.

## 6. Risks and controls

| Risk | Control |
|---|---|
| Report consumers silently misread changed fields | Explicit schema version, frozen v1 semantics or documented breaking migration |
| Missing patches appear clean | Per-rule required-input contracts and `not_evaluated` outcomes |
| Heuristics sound more authoritative than they are | Classification, confidence rationale, limitations, conservative wording |
| Unstable finding identity causes noisy comparisons | Documented stable ID inputs and determinism fixtures |
| Hashes cannot be reproduced | Precisely define canonical bytes/serialization |
| Corpus metrics are mistaken for production accuracy | Publish corpus scope, labels, sample limitations, and methodology |
| Resource costs grow on small devices | Bounded input/output and measured RSS/runtime |
| G3 expands into unsafe automation | Keep write, execution, policy loading, AI, and repair outside this approval |

## 7. Approval gates and handoff

This implementation plan was approved by the maintainer before G3 implementation. Work proceeds as separate, reviewable slices. Each slice has its own diff review, tests, CI evidence, and explicit maintainer approval before merge.

**Current status (2026-12-06):** G3.0, G3.1a–d, and G3.2 test/API, workflow, and incomplete-listing correctness slices are merged. G3.3 includes the 18-case synthetic corpus, eight live CLI observations (three initial anonymous integrations and five additional public-PR reports), six synthetic resource profiles each repeated in three independent processes (18 successful processes total), eight deterministic collector tests, and five localhost HTTP-adapter tests. The additional live reports include a positive lexical signal for a potential public API addition and a live missing-patch case that correctly reports incomplete input and leaves the diff check `not_evaluated`. These observations are not independently labeled quality data; the authentication environment for the additional five reports is not established by their saved outputs. The repeated resource benchmark criterion is **VERIFIED** and recorded in [G3_RESOURCE_BENCHMARK.md](G3_RESOURCE_BENCHMARK.md); raw repeat files are retained locally and are not committed. The collector and HTTP-adapter tests passed locally on the follow-up branch, including the then-recorded 83-test suite and Clippy. By subsequent maintainer decision, G3.3 is **CLOSED as bounded evaluation characterization**, with independently labeled quality data, semantic API analysis, live GitHub edge cases, transport/recovery, broader operational behavior, and additional platform validation explicitly **DEFERRED / UNVERIFIED**. This is not a production-quality evaluation sign-off. See [G3_EVALUATION.md](G3_EVALUATION.md) for the evidence, reduced claims, and limitations. G3.4 release gates remain outstanding.


## Maintainer decision — G3.3 closure (2026-12-06)

**G3.3: CLOSED — bounded evaluation characterization.** The maintainer approved closure with reduced claims and explicit deferral of outstanding evaluation gaps. This is not a production-quality evaluation sign-off.

Deferred/unverified work includes independently labeled real-world PRs and meaningful quality metrics; semantic Rust/API analysis; live GitHub pagination and page-fetch-failure behavior; connection and timeout handling; rate-limit reset/retry/recovery; concurrency, long-running and full-application resource behavior; broader private-repository/App-authenticated operation beyond two controlled runs against the same dedicated SHA-256 fixture; and Debian 13/other platform validation. The existing evidence and non-claims are detailed in [G3_EVALUATION.md](G3_EVALUATION.md).

Do not infer that deferred gaps passed. Do not claim production precision/recall, security effectiveness, or universal 8 GiB compatibility. No additional implementation or benchmark rerun is required for this bounded closure. Any work on deferred gaps requires a separately approved scope.

**G3.4 remains IN PROGRESS** as the separate documentation, review, and release gate. This decision supersedes earlier status text above that says G3.3 must remain open pending the now-deferred gaps.

### Post-G3.3 operational evidence update — 2026-12-13

Two controlled App-authenticated end-to-end reviews against the same dedicated private SHA-256 repository and PR #1 passed: first on Guardian head `34e7131cbea1991d47708aa3d50334803927c478` (2026-12-12), then on updated combined Guardian head `3034ced4f1086c33ac1c405af62ac82f9baeed5f` (2026-12-13). The second run verified the hardened installation-suspension preflight and bounded-pagination path, complete schema-v2 report, SHA-256 policy provenance, and complete changed-file retrieval. These are two observations of one fixture, not broader repository/installation coverage. They do not change the historical G3.3 dataset, close deferred evaluation gaps, establish broad operational readiness, or verify Debian 13 compatibility.
