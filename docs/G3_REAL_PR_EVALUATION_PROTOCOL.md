# G3 Real Pull Request Evaluation Protocol

**Status:** PROPOSED — candidate frame frozen; human labels and Guardian runs not yet performed.
**Engine checkpoint:** `fd61c46adb5f23a98e7466b77e563ead2d5f1867`.
**Purpose:** characterize the current deterministic review rules against a small, privacy-conscious set of real public pull requests.
**Not a security audit:** this protocol cannot establish production precision/recall, vulnerability-detection effectiveness, or SOC 2 control effectiveness.

## 1. Evaluation boundary

This evaluation concerns only the deterministic rules actually shipped at the pinned Guardian engine checkpoint. It does not evaluate planned AI, agent, repair, execution, write, hosted-service, or trusted-base authorization capabilities.

The initial run is limited to public repositories and the ordinary anonymous, compiled-in review path (legacy schema v1). It does not evaluate GitHub App authentication, private-repository behavior, trusted-base policy evaluation, or schema-v2 trusted-mode reporting. Any later trusted-mode study must be separately scoped and run only when the correct Syntra Guardian App configuration is available. The GitHub CLI OAuth identity or another GitHub App installation must not be substituted for Guardian's App identity.

## 2. Candidate sampling

A private, access-controlled candidate manifest freezes 12 merged pull requests from the SyntraLang, Syntra Guardian, and Syntra Kernel repositories. It records each candidate's immutable base/head commit, repository, PR number, changed-file count, change volume, sampling stratum, and patch-availability observations. Exact candidate identities are withheld from this public protocol until the blind-label stage is complete.

The frame is purposive and stratified rather than random. It covers small and large changes, Rust behavior and bug fixes, workflow/supply-chain changes, documentation/governance, incomplete patch input, HTTP/collector integration, benchmarking, and dependency maintenance. One large candidate has unavailable file patches; this case is intentionally retained so incomplete-input behavior can be assessed rather than discarded.

The frame is a convenience sample drawn from public Syntra ecosystem history. It is not statistically representative of all Guardian users, repositories, languages, PR sizes, or threat classes. Do not infer population rates from this selection.

## 3. Blinded maintainer-label stage

Human labels must be recorded and frozen **before anyone inspects Guardian output for these candidates**.

For each exact base/head pair, the labeler should inspect the PR description, complete file listing, available diffs, relevant tests and context, and record:

- the review scope and whether each implemented Guardian rule is applicable;
- independently identified actionable concerns, with path and line/hunk evidence where possible;
- expected review actions and any genuinely useful findings;
- areas that cannot be assessed because input, context, or evidence is missing;
- severity rationale and uncertainty;
- whether the labeler authored, materially contributed to, or previously reviewed the change.

Do not treat a PR's eventual merge as proof that it was safe, correct, or free of defects. Do not treat the absence of later incidents as a negative label. A lack of an independently identified issue is not a claim that no issue exists; it is a bounded reviewer observation.

Labels must be independent of Guardian's findings and summaries. This is **report-blind maintainer labeling**, not independent second-person security review. Where a second qualified reviewer becomes available, disagreements should be retained and adjudicated transparently. A single maintainer cannot establish inter-rater agreement or independent assurance.

## 4. Label schema

For each independently identified concern, record its category, affected rule (if any), path/line evidence, impact, severity rationale, actionability, and confidence. After label freeze, evaluate each Guardian finding using:

| Dimension | Allowed values |
|---|---|
| Support from the PR evidence | supported / partially supported / unsupported / cannot assess |
| Actionability | actionable / informational only / noise / cannot assess |
| Severity | appropriate / too high / too low / not applicable / cannot assess |
| Evidence quality | sufficient / incomplete / mismatched / cannot assess |
| Relationship to a frozen human label | matched / partial match / unmatched / out of scope |

Separately record independently identified concerns that Guardian did not report. Call these *potential misses* only when the concern falls within the documented scope of an implemented rule and the necessary input was available. Otherwise mark the case out of scope or not assessable; do not label it a false negative.

A finding that arises only from missing patches or incomplete file coverage must be judged against the actual report coverage state. Missing or truncated evidence must never be scored as a clean review.

## 5. Guardian execution stage

Only after labels are frozen:

1. Before each run, construct a child process environment that explicitly removes `GITHUB_TOKEN`, `GH_TOKEN`, `GITHUB_APP_TOKEN`, `GITHUB_PAT`, `GITHUB_API_TOKEN`, `SYNTRA_GITHUB_APP_CLIENT_ID`, `SYNTRA_GITHUB_APP_INSTALLATION_ID`, and `SYNTRA_GITHUB_APP_PRIVATE_KEY_PATH`. Verify only that these variable names are absent; never print, log, or record values. Do not use GitHub CLI authentication or substitute another App identity. If a credential-bearing environment cannot be reliably excluded, mark the run `AUTH_MODE_UNVERIFIED` and do not treat it as an anonymous-path result. Run the same pinned Guardian engine against each frozen PR once, using the ordinary public-repository invocation without `--trust-config` or trusted-mode flags.
2. Record the exact Guardian commit, package version, rule-set/rule versions, invocation mode, UTC execution time, PR base/head SHAs, report schema, and all input-coverage/completeness fields.
3. Preserve the full JSON report and stderr privately with integrity hashes. Do not commit raw PR reports, copied patches, source snapshots, or sensitive repository content.
4. Do not silently retry failures or replace incomplete results. Record collection errors, missing patches, pagination stop reasons, response limits, and timeouts as their own outcomes.
5. A report is eligible for comparison only when its exact source revisions and invocation mode match the frozen manifest. A moved PR, changed base/head, or different engine commit requires a new manifest entry and a new blinded label cycle.

The no-automatic-retry / fail-closed GitHub API policy remains in force. This experiment must not create artificial rate limits, induce outages, bypass pagination budgets, or probe private repositories.

## 6. Comparison and reporting

Compare Guardian findings with the frozen human labels at the level of rule, concern, evidence location, and expected action. Preserve partial matches, duplicate findings, unsupported findings, missing findings, and not-assessable cases separately.

Report case-level observations and descriptive counts only. The 12-case purposive frame is too small and biased for precision, recall, false-positive/false-negative rates, confidence intervals, benchmark rankings, or claims of production effectiveness. Any later metric study requires a separately approved sampling design, sufficient sample size, independent labels, and a documented analysis plan.

Publish only an aggregate, privacy-reviewed summary after labels and comparison are complete. Keep raw reports and labels in the private evidence store. Record limitations, disagreements, missing input, and deviations from the protocol.

## 7. Execution gates and current state

- [x] Freeze a 12-case public-PR candidate frame with exact base/head revisions and sampling strata in the private owner-only evidence store.
- [x] Record patch-availability observations for the candidates; preserve unavailable-patch cases as incomplete-input samples.
- [ ] Obtain report-blind human maintainer labels for all candidates and freeze/hash the label set.
- [ ] Run Guardian on the exact frozen revisions after the label freeze.
- [ ] Compare findings against labels and retain per-case limitations and disagreements.
- [ ] Review the aggregate summary for privacy and claim accuracy before publication.

**Current status:** candidate frame frozen; no human labels have been recorded and no Guardian reports have been generated for this frame. The G3 real-world evaluation gate remains OPEN. This protocol does not close the gate by itself.
