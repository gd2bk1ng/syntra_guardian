# G3.3 Evaluation Corpus

## Purpose and scope

This is the first reproducible evaluation corpus for Syntra Guardian's deterministic review engine. It contains 18 synthetic fixtures with explicit scenario descriptions, bounded pull-request inputs, expected input/report completeness, expected finding rule IDs, selected check outcomes, evidence tokens, and label rationales.

The corpus is a regression and behavior-characterization tool. It is **not** a representative sample of production pull requests and does not establish production precision, recall, false-positive rate, false-negative rate, security coverage, or reviewer time saved.

## Reproduce

Run the corpus test with the repository's locked dependencies:

\`\`\`sh
CARGO_BUILD_JOBS=2 cargo test --test evaluation_corpus --locked
\`\`\`

The test invokes the production \`review\` function and \`ReviewReportV2::from_snapshot\`. It checks fixture outcomes, validates selected structured evidence, and verifies stable schema-v2 serialization across repeated evaluations. It does not call GitHub, use model APIs, or execute fixture content.

Run the full verification gates separately:

\`\`\`sh
CARGO_BUILD_JOBS=2 cargo check --all-targets --locked
CARGO_BUILD_JOBS=2 cargo test --all-targets --locked
CARGO_BUILD_JOBS=2 cargo clippy --all-targets --all-features --locked -- -D warnings
git diff --check
\`\`\`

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
- A changed test path cannot prove that tests cover the changed source; G3E-002 and G3E-003 deliberately share the same \`not_evaluated\` outcome.
- Public API detection is a bounded added-line lexical heuristic, not Rust parsing or semantic API compatibility analysis.
- G3E-015 models the explicit patch-budget stop state. It does not allocate a patch at the 2 MiB boundary or independently test the collector's byte accounting.
- The corpus does not currently include independently labeled real PRs, reviewer judgments, or a complete oracle for all possible findings.

Do not calculate or publish production false-positive/false-negative rates from these 18 synthetic cases. Add a separately reviewed, privacy-conscious real-world dataset before making such claims.

## Determinism

For each fixture, the runner evaluates the same immutable in-memory snapshot twice and compares the complete serialized schema-v2 report. This detects nondeterminism in the report path exercised by these fixtures; it does not prove determinism for all possible inputs, process environments, or future tool versions.

## Resource measurement

Runtime, peak RSS, CPU, and report-size measurements are intentionally deferred to G3.3b. The corpus test is a correctness gate, not a performance benchmark. No performance target is claimed as verified by this corpus.
