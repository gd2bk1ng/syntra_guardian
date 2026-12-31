# Syntra Guardian Roadmap

Syntra Guardian is a local-first, resource-conscious development partner. Its purpose is to reduce review fatigue and help a small team ship safer software faster through deterministic evidence, carefully bounded automation, and persistent project context.

This roadmap is intentionally incremental. We will deliver useful capabilities in vertical slices, preserve a working read-only foundation, and avoid building autonomy before the trust boundaries are proven.

A milestone is complete only when implementation, adversarial tests, documentation, and verification support the claim. A merged pull request or a successful compile alone does not establish completion. Performance and quality targets are measured, never assumed.

The approved long-term product direction is documented in [PRODUCT_VISION.md](PRODUCT_VISION.md). It defines the proposed Guardian Trust Graph, Proof-Carrying Changes, competitive evaluation, and independent-assurance programme. The roadmap below remains authoritative for implementation status: planned capabilities must not be described as shipped.

## Product principles

1. **Evidence before confidence.** Every finding should identify the rule, affected input, location, evidence, severity, confidence/classification, limitations, and remediation guidance.
2. **Automation does not grant authority.** Model output, repository content, PR text, and generated patches are untrusted data. They never authorize actions.
3. **Least privilege by default.** Read-only inspection comes first. Any write, execution, credential, or publication capability is separate, explicit, auditable, and opt-in.
4. **Local-first and affordable.** The core must remain useful without paid model APIs or hosted infrastructure. Prefer deterministic computation, local storage, and local/open models where practical.
5. **Small-device discipline.** Keep the default runtime suitable for constrained machines, including 8 GB systems. Add concurrency, heavyweight dependencies, or services only when measurements justify them.
6. **Human control at consequential boundaries.** Humans retain approval for applying changes, publishing, pushing, creating PRs, changing permissions, and merging.
7. **Continuity is a feature.** Preserve verified checkpoints, decisions, test evidence, open risks, and next steps so work can resume without rediscovery.
8. **Measure review fatigue.** Track false positives, repeated findings, dismissed findings, time to resolution, human review time, and useful findings—not just the number of checks.

## G0 — Repository foundation

<badge>VERIFIED BASELINE</badge>

- [x] Establish the public repository and project intent.
- [x] Document architecture, security, threat model, and policy model.
- [x] Add policy-provenance/report types and trust-boundary tests.
- [x] Verify local formatting, compilation, tests, and Clippy on constrained hardware.
- [x] Verify hosted CI on the foundation branch.
- [x] Verify that an active ruleset protects `main` and identify its configured required CI check.
- [x] Apply and re-fetch the complete `Protect main` ruleset baseline (ID `28842501`). API read-back on 2026-12-16 verified: active on `refs/heads/main`, no bypass actors, deletion and non-fast-forward blocked, pull requests and linear history required, zero approvals, conversation resolution required, rebase-only merging, strict/up-to-date checks, and the five exact required checks (`Format, check, test, clippy`, `Rust 1.88 MSRV`, `CodeQL (rust)`, `CodeQL (actions)`, `Deny unapproved licenses and preserve attributions`). The connected GitHub interface remains read-only for ruleset writes; the maintainer applied the settings in the UI.

## G1 — Read-only PR inspection

<badge>IMPLEMENTED — EVALUATION AND SCHEMA WORK REMAIN</badge>

- [x] Add a bounded, read-only GitHub REST client for public pull requests.
- [x] Add deterministic checks for workflow changes, dependency manifests, likely missing tests, and potential public Rust API additions.
- [x] Produce machine-readable reports with explicit incomplete-input states and limitations.
- [x] Add adversarial tests for missing patches and malformed metadata.
- [x] Run the CLI against a real SyntraLang PR and inspect the resulting report.
- [ ] Expand real-world evaluation across varied PR sizes and change types; record false positives and missed cases.
- [x] Establish stable finding identifiers and report-schema versioning (delivered in G3; schema v1 compatibility is preserved).

G1's read-only CLI and bounded deterministic checks are merged and hosted-CI verified. Its real-world evaluation remains limited; the existing clean report must not be interpreted as evidence that the engine catches all relevant defects.

The current engine is deliberately bounded and lexical in places. Its clean report is not a semantic analysis or a complete security audit.

## G2 — Trusted GitHub identity and policy

<badge>G2-P0 APPROVED; G2-P1/P2 MERGED TO MAIN — TWO CONTROLLED PRE-MERGE SHA-256 SMOKE PASSES; BROADER GATES PENDING</badge>

- [x] Implement GitHub App authentication and repository-scoped installation-token handling. The installation preflight validates the configured installation ID, explicit unsuspended state, and required `contents: read` plus `pull_requests: read` permissions; Metadata is GitHub's baseline read-only permission. Tokens are scoped to the single target repository, and write/unknown permissions are rejected. The two controlled SHA-256 runs exercised this expanded read-only path on pre-merge G2-P2 stack commits against the same dedicated private fixture.
- [x] Implement strict host trust-config parsing and exact-base Git commit/tree/blob retrieval (G2-P1, merged to `main` and invoked by explicit trusted-base CLI mode).
- [x] Keep the App integration read-only. The installation preflight and scoped token path require `contents: read` and `pull_requests: read` (with Metadata as baseline); write and unknown permissions are rejected.
- [x] Harden private-key file handling, credential-buffer lifetimes, and installation-token expiry validation.
- [x] Add tests for configuration, file permissions, symlink handling, and token expiry.
- [x] Complete the scoped G2 security review of authentication and CI boundaries; this is not an independent full security audit.
- [x] Verify hosted CI on the exact PR heads and post-merge `main` commits.
- [x] Merge the G2-P0/P1/P2 implementation and hardening to `main` after explicit maintainer approval (PRs #55–#58 merged in dependency order using rebase).
- [x] Generate and store the App private key locally; never commit it or paste it into chat.
- [x] Install the App with the maintainer-selected repository set; the trusted-mode smoke-test preflight confirmed the target repository installation and required read-only permissions.

The Guardian App is installed and its private key is configured locally. Two controlled trusted-mode reviews succeeded against the same dedicated private SHA-256 smoke repository and PR #1: the first on pre-merge Guardian head `34e7131cbea1991d47708aa3d50334803927c478` (2026-12-12), and the second on pre-merge combined head `3034ced4f1086c33ac1c405af62ac82f9baeed5f` (2026-12-13). The second run includes the stricter installation-suspension parsing and bounded-pagination hardening. PRs #55–#58 subsequently merged the implementation into `main` at `0c5717a5fcd6343fc61e8187570af2e68b390b16`; post-merge CI run #271 passed. The two smoke tests remain observations of one fixture on two pre-merge code checkpoints, not a post-merge live run or cross-repository/installation coverage. Failure/recovery behavior and broader operational reliability remain outstanding.
- [x] Integrate the G2-P1 loader into explicit trusted-base CLI mode (`--trust-config PATH --report-format v2`), verifying, parsing, and evaluating target policy from the PR's exact trusted base commit (G2-P2).
- [x] Record verified policy source revision, Git object identity, and content hash; fail closed when authoritative policy cannot be verified.

The G2-P1 trust-config parser and exact-base Git-object loader are merged in `main` and are invoked by the explicit G2-P2 trusted-base mode. Supplying both `--trust-config PATH` and `--report-format v2` loads and evaluates the policy from the PR's exact base commit; omitting those flags intentionally preserves the legacy schema-v1 compiled-in-only mode. The two controlled live runs exercised the pre-merge stack on the same SHA-256 fixture; they are not a post-merge live test of the final `main` commit.
- [ ] Keep any future write/comment capability separate from the read-only inspection identity.

The operator-run smoke-test preflight verified the selected target repository's App installation and required read-only permissions, and both controlled runs completed successfully. The installation's repository-selection settings remain operator-controlled; Guardian does not independently attest to the full installation selection list. Provenance metadata alone does not prove host branch-protection/ruleset enforcement.

## G3 — Deterministic review intelligence

**Implementation slices merged — G3.3 bounded characterization closed; G3.4 release gate in progress**

G3.0, G3.1a–d, and the G3.2 test/API, workflow, and incomplete-listing correctness slices are merged. The implementation includes a versioned schema-v2 report model, stable finding identity and structured evidence, conservative rule outcomes, an 18-case synthetic evaluation corpus, and a bounded offline resource benchmark. The legacy CLI invocation remains schema v1; G2's explicit trusted-base mode emits schema v2. A broader migration of every invocation to v2 is not part of this milestone.

- [x] Define and test the schema-v2 finding/evidence contract without silently changing schema-v1 semantics.
- [x] Add stable finding identity, structured evidence, rule/tool metadata, input coverage, and explicit completeness semantics to the schema-v2 report model.
- [x] Make deterministic checks conservative when required patches or complete file-list evidence are unavailable.
- [x] Add a versioned 18-case synthetic corpus with expected outcomes, evidence tokens, label rationales, and deterministic schema-v2 serialization tests.
- [x] Record eight bounded live CLI observations across source/test, workflow, dependency, potential public API, and incomplete-input cases. Only the initial three are independently established as anonymous; authentication context for the five additional saved reports is not independently established.
- [x] Run six synthetic resource profiles three times each as independent processes on the Linux Mint 22.3 development device; retain raw local observations and document methodology and limits.
- [ ] Complete report-blind maintainer labeling and one exact-checkpoint Guardian run for the privately frozen 12-case public-PR candidate frame; see [G3_REAL_PR_EVALUATION_PROTOCOL.md](G3_REAL_PR_EVALUATION_PROTOCOL.md). Candidate frame is frozen; labels and reports have not been produced. No quality metrics or effectiveness claims until comparison and limitations are documented. This is maintainer labeling independent of Guardian output, not independent second-person security review.
- [x] Add local HTTP/collector integration tests for full-page pagination followed by a final page, exact patch-budget enforcement, and later-page HTTP failure without partial success or response-body disclosure (three local TCP mock-server tests; local and hosted CI verified).
- [x] Approve and document the internal no-automatic-retry/fail-closed operating policy (PR #85). HTTP 403/429, other non-2xx responses, transport errors, timeouts, malformed responses, and incomplete pagination fail closed; an operator may initiate a fresh review after investigating. This is not live recovery evidence or a contractual SLA. See [GITHUB_API_RELIABILITY.md](GITHUB_API_RELIABILITY.md).
- [x] Observe a successful live multi-page changed-file listing on a 347-file public PR. Guardian recorded all 347 file entries and did not report listing truncation, while correctly setting `input_complete=false` and leaving `GDN-DIFF-001` unevaluated because some files had no patch. This is positive pagination evidence only, not a clean review, accuracy result, or failure/recovery test; see `docs/GITHUB_API_RELIABILITY.md`.
- [x] Reconcile existing local mock-server coverage: 401/403/404/429/500 rejection without body echo, malformed JSON, redirect rejection, response-size and aggregate page-byte limits, later-page HTTP 500 with no partial-success result, patch budgets, and slow-drip total-request deadline. This is local deterministic test evidence, not live GitHub failure evidence.
- [x] Confirm direct live pagination shape for Kubernetes PR #141664: pages returned 100/100/100/47, 347 total unique paths and zero duplicates. This is a direct GitHub endpoint readback, not a Guardian per-request trace. Guardian's own report still had incomplete patch coverage, `input_complete=false`, and `GDN-DIFF-001` not evaluated.
- [ ] Complete live/API failure and recovery validation: later-page failure from GitHub, malformed/partial live payload, real transport/timeouts, actual primary/secondary rate-limit/reset behavior, and independent evidence of an operator invocation succeeding after a genuine transient recovery. A sanitized live 404 and a separate valid invocation are recorded, but do not establish transient recovery. Local mock-server tests and positive pagination evidence do not close these remaining live gaps.
- [x] Record the maintainer-approved bounded G3.3 evaluation closure claim with explicit deferred/unverified gaps; do not imply production precision/recall or broad operational readiness.
- [x] Complete the G3.4 documentation and source-package/CI closeout through PRs #70–#71, sequential maintenance PRs #64–#69, and Debian lifecycle PR #77. The installation and upgrade guide, current-capability README/Cargo metadata, AI threat model, hardening baseline, and roadmap reconciliation are on `main`; the install lifecycle, local locked checks/tests/Clippy, source-package verification, and exact-head hosted checks passed. This does not create a tag or release.

### G3.4 closeout gates reconciled against the 2026-12-18 mainline

- [x] Align the README's opening description with the shipped bounded, read-only reviewer; remove unimplemented planning, coding, and testing capabilities from the product summary.
- [x] Confirm the public GitHub repository description may continue to express the long-term autonomous-development vision. The README and Cargo package metadata separately and accurately describe the currently shipped bounded, deterministic, read-only reviewer; revisit public wording only if it becomes materially misleading or the product direction changes.
- [x] Merge PR #70 by rebase after exact-head verification. Its installation guide, package metadata, AI threat model, repository-hardening baseline, and current-capability documentation are on `main`. The fresh-clone install/update/reinstall/uninstall lifecycle and `cargo package --locked` verification passed before merge. PR head `f7b02bbba53ab55928ec4784aaa206bc1dc86639` merged as `c43b2dfc32ff76fc6fae6526bec777344eec4e73`; all five post-merge workflows passed.
- [x] Add `--locked` to the Clippy command in `.github/workflows/ci.yml` in PR #71. Rebased head `a3ad12a7937ebb93f688884233246d38573ee3cc` passed local formatting, locked check, 180 tests, strict Clippy, and diff checks; all required exact-head hosted checks passed. PR #71 merged as `ce6993f01e3e5acf1f5cf484654ff34a032cc0a3`; all four post-merge CI/MSRV/CodeQL checks passed.
- [x] Update and re-fetch the active `Protect main` ruleset (ID `28842501`). API read-back verified on 2026-12-16: active on `refs/heads/main`, no bypass actors, deletion and non-fast-forward blocked, PR required, linear history required, zero required approvals, review-thread resolution required, rebase-only merge method, strict/up-to-date checks enabled, and all five exact contexts required (`Format, check, test, clippy`; `Rust 1.88 MSRV`; `CodeQL (rust)`; `CodeQL (actions)`; `Deny unapproved licenses and preserve attributions`). The weekly/path-filtered RustSec audit remains monitored but is not a required status context.
- [x] Trusted-mode SHA-256 smoke test verified on `main` at `7579ddfdc17aea089d30fcc25ae80f93f11e68a1`: SHA-256 object format, dedicated fixture `gd2bk1ng/syntra-guardian-sha256-smoke` PR #1, exact trusted installation ID/read permissions, required-path finding, complete report, verified policy, 3 findings, 0 limitations. Private maintainer report retained locally (SHA-256 `de1bb570a4d08c86b4cc64c70cbeb4c8e78436d4b3f109c8b63d8d0f9012ac8`). The smoke report is bound to the earlier tested runtime checkpoint `7579ddfdc17aea089d30fcc25ae80f93f11e68a1`; it is not evidence for the current runtime after PR #80 changed `src/main.rs`, and it is not a post-PR-80 trusted-mode smoke test. Preserve the original report and its hash as historical evidence; run a new smoke test against current `main` only when the dedicated fixture and credentials are available and the value justifies the cost.
- [ ] Run a fresh App-authenticated SHA-256 trusted-mode smoke test against the exact current `main` HEAD at execution time and record that SHA in the report. The historical reports above remain valid only for their recorded earlier runtimes and must not be reused as current-main evidence. The dedicated SHA-256 fixture worktree is clean. The required `SYNTRA_GITHUB_APP_CLIENT_ID`, `SYNTRA_GITHUB_APP_INSTALLATION_ID`, and `SYNTRA_GITHUB_APP_PRIVATE_KEY_PATH` variables were absent from the authorized shell environment at the 2026-12-18 check; the first two were previously entered interactively and successfully passed installation preflight/token creation, but are not persisted in the current environment. Do not substitute the GitHub CLI OAuth identity for the GitHub App identity, and do not put credentials or the private key in chat. Resume only after the non-secret Client ID and installation ID are re-entered locally; keep the private key in protected local storage.
- [x] Complete Debian 13 Trixie lifecycle validation in PR #77. Exact PR head `f735fd029283f303e5b8a7f9d7335ba1820c8550` passed the six explicit lifecycle assertions; rebase merge `43df1bc0a96c042cf4e9d746b58f84e6283b6694` then passed all six post-merge check runs, including the Debian lifecycle job and aggregate CodeQL check.
- [x] Close superseded draft PR #59 on 2026-12-14 after reviewing all six changed files and confirming its G2-P2 corrections are already represented in current mainline documentation and the newer G3.4 docs branch. The PR was closed unmerged with a preservation note; its remote branch and commit remain intact.
- [x] Rebase, verify, and merge Dependabot PRs #64–#69 sequentially to resolve overlapping `Cargo.lock` changes. The updates are `actions/checkout` 7.0.1, `nix` 0.32.0, `jsonwebtoken` 12.0.0, `base64` 0.23.1, `ureq` 3.6.0, and `toml` 1.2.3+spec-1.1.0. All six exact rebased PR heads passed Guardian CI, Rust 1.88 MSRV, CodeQL Rust/Actions, and RustSec; PR #66 retained its ephemeral-key RS256 round-trip coverage, and PR #68's ureq v3 migration retained bounded reads, no redirects, explicit HTTP-status handling, 10-second connect/30-second total deadlines, and pagination budgets. The resulting `main` head at that historical checkpoint was `fb6cd1228bba6f44f04bbee4178651687b9ae524`; all five main-branch workflows passed on that exact commit.
- [x] Reconcile the foundational architecture PR status: PRs #33, #34, and #35 are **CLOSED / MERGED**. They are not open drafts and are no longer pending review.
- [x] Preserve the active Phase B future-agent stack without batch mutation: PRs #36–#45 remain **OPEN / DRAFT / UNMERGED** in dependency order. On 2026-12-18, all six check runs succeeded on each exact current PR head; this is hosted CI evidence only, not security acceptance or independent review.
- [ ] Complete the file-by-file content and security review of PRs #36–#45. Reconcile PR #36 against current `main`, then review each dependent slice against its exact parent in order. Identify unique material, apply the AI/agent/RAG threat-model gates, and resolve authorization durability, evidence attribution, immutable request binding, canonical-validation consistency, and host-enforced isolation before any production adapter. Do not batch-rebase or merge the chain. The current mainline AI threat model remains authoritative; model, RAG, memory, execution, and write adapters are not present in the shipped reviewer.
- [x] Apply the requested repository security-setting changes in GitHub UI; maintainer-provided 2026-12-16 UI screenshots confirm Security policy, security advisories, private vulnerability reporting, dependency graph, Dependabot alerts/security updates (grouped security updates OFF), code-scanning alerts with CodeQL advanced setup, secret-scanning alerts, and push protection enabled. This is operator-confirmed, not independent API read-back: the connected read-only GitHub interface does not expose these feature flags or alert data. Preserve dated UI screenshots/export as durable audit evidence before treating the control as independently evidenced.
- [x] Read back GitHub alert inventories and Actions workflow permissions on 2026-12-18: 0 open secret-scanning alerts, 0 open Dependabot alerts, 0 open code-scanning alerts; default workflow token permissions are `read`; `can_approve_pull_request_reviews` is `false`. These are point-in-time API observations, not proof of complete detection coverage or operating effectiveness.
- [ ] Preserve durable owner-visible evidence for UI-only repository security toggles and continue scheduled alert triage. The 2026-12-16 settings screenshots remain operator-confirmed; the connected API does not expose those feature flags for independent read-back.
- [x] Approve vulnerability severity/response targets and exception constraints. The maintainer approved the internal policy and exception process documented in `docs/SECURITY_RESPONSE_POLICY.md` and `docs/SECURITY_EXCEPTION_PROCESS.md` (PR #83). This is not a contractual SLA or evidence of operating effectiveness. PR #83 merged by rebase as `4a16fe196bcc8c6377d4b7151e6fce51479033f9`; all five required post-merge checks completed successfully on that exact `main` commit.
- [ ] Operationalize the approved response process: assign named security ownership and evidence custody; establish intake, triage, tracking, and periodic review; retain evidence of operation; and obtain independent review before any High-severity exception. The private exception register is initialized but empty; that does not establish absence of risks. SOC 2 readiness remains in progress.
- [x] Create a draft SOC 2 operating-control register in [SOC2_READINESS_REGISTER.md](SOC2_READINESS_REGISTER.md). It records 23 internal control objectives, proposed owners/cadences/evidence, observed status, gaps, and management decisions required. This is readiness planning only: it is not an approved policy, a mapped CPA control matrix, an operating-effectiveness assertion, or a SOC 2 report/certification. The controls themselves remain unimplemented or only partially evidenced as stated in the register.
- [x] Implement and merge the maintainer-approved third-party license policy in PR #78. The policy is permissive-first (MIT, Apache-2.0, ISC, BSD-3-Clause, Zlib, Unicode-3.0), with only a version-pinned CDLA-Permissive-2.0 exception for `webpki-roots 1.0.12` and MIT selection for `r-efi 6.0.0`. PR #78 merged by rebase as `979b8f164b834d9eb75a7407c788fc460b0efb4c`. All seven exact-head PR check runs on `edcce5f673391854f49abac77b3a7e63cd9affbe` completed SUCCESS; all four post-merge workflows and all six returned check runs on the merge commit completed SUCCESS. The license policy, SPDX enforcement, license-text inventory, and attribution collector are now on `main`. Human source/notice review remains required; this is not legal advice.
- [x] Add and verify the exact status context `Deny unapproved licenses and preserve attributions` in the active `Protect main` ruleset (ID `28842501`). The 2026-12-16 API read-back confirms it is required alongside the four existing contexts, with strict branch freshness and no bypass actors; see `docs/REPOSITORY_HARDENING.md`.
- [x] Re-run exact-current-main local code verification on 2026-12-18 at `a2622865fdb56a6eda9d36a6aedcd12185c4337c` in an isolated clean worktree: `cargo fmt --all -- --check`, locked offline all-target `cargo check`, locked offline all-target tests (**184 passed, 0 failed**), and strict all-target/all-features locked Clippy with warnings denied. The worktree remained clean. PRs #82 and #83 subsequently advanced `main` to `4a16fe196bcc8c6377d4b7151e6fce51479033f9` through documentation-only changes; all five required post-merge checks passed on that exact current-main commit (Guardian CI format/check/test/Clippy and Rust 1.88 MSRV, CodeQL Rust, CodeQL Actions, and third-party license policy). No Rust source or dependency changes occurred after the locally verified code baseline. This does not close the outstanding G3.4 operational/release gates. PRs #85 and #86 subsequently advanced `main` to `f8a24477d3ebadcdfbe7113c6d822d79b3b9bc36` through documentation-only changes; an isolated diff from the verified source baseline contains documentation paths only and no `src/`, `Cargo.toml`, or `Cargo.lock` changes. The current-main push workflows also passed: Guardian CI run `50407762555`, License Policy run `50407762605`, and CodeQL run `50407762639`. The previous local source verification remains applicable to the unchanged Rust/dependency tree; it was not redundantly rerun for documentation-only changes. PR #87 then advanced main to `6075707d0c144894308e0753f69bd7ee5bda6bc3` through documentation-only changes; its post-merge Guardian CI, License Policy, and CodeQL runs (`50410923438`, `50410923442`, `50410923389`) all succeeded.
- [ ] Before the first tagged release, generate a machine-readable SBOM (SPDX or CycloneDX), include a dependency/license inventory, publish checksums, and define artifact/tag signing plus build-provenance/attestation. Keep the release process separate from routine PR merges and require explicit maintainer authorization.
- [ ] Complete final disposition of the remote branch inventory after active PRs are resolved. The 2026-12-16 inventory snapshot was captured before PR #78 merged. It recorded 78 live remote branch refs (including `main`; 77 non-main heads); `git cherry` classified 40 non-main refs as unique-patch-only, 35 as patch-equivalent-only, and 2 as mixed (the archive and long-term roadmap branches). At snapshot time, the then-active license-policy branch was included in the unique-patch-only count; PR #77's merged branch was patch-equivalent. After PR #78 merged, its preserved remote head `edcce5f673391854f49abac77b3a7e63cd9affbe` was independently checked locally and its Git tree exactly matched the current `main` tree `bca5bbc8e6ae9bcde5efb61fb36d62b9b5af0716`. Rebase merge means the old feature commit is not an ancestor of `main`; the matching tree confirms no content was lost. The remote feature branch remains present and was not deleted. Patch-equivalence alone is not sufficient evidence for branch deletion because it does not prove tree/content identity or resolve PR-history intent. Reconcile each classification against PR history and unique tree content, retain future-agent/G2/G3/archive evidence and all six local G3 evidence roots, and delete only branches proven merged, superseded, or explicitly abandoned. A fresh 2026-12-19 read-back after PR #93 merged as `2fae62b6bd02ed5bd4a677a89a134dc05f066186` found 93 remote refs (including `main`) and 93 PR records with 92 unique PR head branch names (PRs #33 and #75 share one branch). Disposition at that point: 78 refs associated with at least one merged PR; 10 open draft PR heads #36–#45; two closed/unmerged PR heads (#59 and #72); two historical refs without a PR record; and `main`. Four historical non-open branches remain divergent from current main: #59 (1 branch-only / 116 main-only commits), #72 (1 / 66), archive G2 ref (66 / 234), and rebased G2 ref (51 / 234). All four refs are preserved; no branch deletion, rewrite, or local worktree mutation occurred. See `docs/G3_4_CURRENT_MAIN_BRANCH_INVENTORY_2026-12-19.md`. Final branch disposition remains OPEN until Phase B drafts are technically accepted or explicitly abandoned and historical refs receive an intent/content decision.

### 2026-12-18 follow-up — current-main verification and branch inventory

- [x] Verify PR #89 after merge. It merged as `e907ec2685c3751ff6e8f2eb016fd3edef240ab0`; the push-triggered Guardian CI run #475, CodeQL run #197, and Third-party License Policy run #48 all completed successfully. PR #89 changed documentation only.
- [x] Refresh the remote branch inventory against current `main` and all PR states. The repository had 89 remote branch refs including `main`: 74 non-main refs associated with at least one merged PR, 10 open draft PR heads (#36–#45), two closed/unmerged PR heads (#59 and #72), and two historical refs without a corresponding PR record. The #33/#75 history reuses one head branch, so PR count and unique branch count are not interchangeable.
- [ ] Keep final branch disposition open. No refs were deleted, rewritten, or rebased during this inventory. PR #59 remains closed/unmerged and previously documented as superseded; PR #72 is closed/unmerged and preserved. The two refs without PR records — `archive/g2-p2-sha256-app-permissions-pre-rebase` and `g2/g2-p2-sha256-app-permissions-rebased` — remain divergent from current `main`; isolated ancestry checks found respectively 66 and 51 branch-only commits (with 217 main-only commits for each). They are not safe deletion candidates based on naming or age alone. The ten Phase B drafts remain open and unmerged pending their separate technical acceptance.
- The closed PR branches #59 and #72 each retain one branch-only commit and are respectively 99 and 49 main-only commits behind. Their remote refs were preserved. No local worktree was modified by the inventory.

The refreshed inventory is a point-in-time snapshot. Final disposition still requires a per-reference intent/content review after active Phase B work is resolved; a successful CI result or a branch name is not sufficient authority to delete historical evidence.



The 18 synthetic fixtures characterize intended behavior and known limitations; they do not establish production accuracy. Eight live CLI observations provide bounded examples, not independent labels or statistically representative quality evidence; only the initial three establish the anonymous public-repository path. The five additional saved reports do not independently establish their authentication environment. Three local HTTP/collector integration tests verify selected pagination, patch-budget, and later-page failure paths against a localhost mock server, not live GitHub transport, rate-limit recovery, or every API failure mode. The repeated resource benchmark is synthetic, offline, and device-specific. It does not establish full-application memory use, concurrency, long-running behavior, authenticated private-repository operation, or universal 8 GiB compatibility.

The G2-P1 parser/loader and G2-P2 trusted-base CLI evaluation, read-only App permission checks, explicit Git object-format discovery, and bounded collection/path hardening are merged in `main` through PRs #55–#58. The G2 plan records `0c5717a5fcd6343fc61e8187570af2e68b390b16` as the historical G2-P2 integration checkpoint; it is not the current repository HEAD. Main subsequently advanced through PR #63, maintenance/documentation merges #64–#71, and Debian lifecycle PR #77 to verified checkpoint `43df1bc0a96c042cf4e9d746b58f84e6283b6694` (2026-12-16). The two earlier controlled App-authenticated SHA-256 tests passed on pre-merge Guardian heads `34e7131cbea1991d47708aa3d50334803927c478` and `3034ced4f1086c33ac1c405af62ac82f9baeed5f`. A later trusted-mode SHA-256 smoke test is recorded against `7579ddfdc17aea089d30fcc25ae80f93f11e68a1`; its exact report hash and scope are recorded in the G3.4 gate above. PR #80 subsequently changed `src/main.rs`, so the historical smoke report is not bound to current main. It remains evidence for the tested fixture/runtime path at its recorded checkpoint, not broader operational reliability or a current-main smoke test. Finding lifecycle, suppressions, caching, broader change-impact analysis, AI assistance, repair, and execution remain separate future work. Do not treat schema-v2 provenance fields alone as proof of branch-protection/ruleset enforcement, or expand G3 into later milestones.

## G4 — Trust Graph foundation and local, read-only operations dashboard

**Status: PLANNED — begin only after the G3.4 release gate and current release-blocking work are closed.**

G4 establishes the first user-visible layer of the approved product vision: a verifiable evidence model and a local viewer. The Trust Graph is a read-only projection of evidence Guardian actually possesses, not a second review engine, a source of authority, or a decorative green-score dashboard. See [PRODUCT_VISION.md](PRODUCT_VISION.md) for the complete proposed model.

### G4.0 — Trust Graph and Proof-Carrying Change contract

- [ ] Define a versioned, typed evidence-graph model over the existing report schema v1/v2 without silently changing either report contract.
- [ ] Define node and edge identities, provenance, content digests, schema compatibility, bounded references, and explicit completeness semantics.
- [ ] Represent source revisions, evaluated inputs, tools/configurations, policy provenance, findings, decisions, and artifacts only when supported by actual evidence.
- [ ] Represent authentication, approval, execution, and resulting-artifact nodes as unavailable/not present until those capabilities exist and produce verifiable evidence. Never synthesize a successful authorization node.
- [ ] Define invalidation rules: a changed commit/diff, policy, tool/configuration, credential, approval scope, or action parameter cannot silently reuse an earlier decision.
- [ ] Define a portable Proof-Carrying Change envelope with integrity references, verification instructions, access-controlled evidence references, and explicit limitations.
- [ ] Test malformed nodes/edges, duplicate identities, unknown schema versions, dangling references, inconsistent provenance, incomplete inputs, stale evidence, and attempted suppression or tampering.
- [ ] Do not claim signatures, immutable storage, trusted timestamps, non-repudiation, or external anchoring until canonicalization, key custody, rotation, revocation, timestamping, and verification have been independently reviewed.
- [ ] Keep graph generation deterministic and bounded. The graph must preserve disagreements and missing evidence rather than averaging them into a pass.

### G4.1 — Local, read-only dashboard

The dashboard is a human-facing observability interface for Guardian, not a second review engine and not an authority surface. It should make existing reports and operational state easier to inspect without changing Guardian's read-only security model.

- [ ] Define the report-viewer contract around the existing versioned JSON reports (schema v1 and schema v2); do not duplicate or reinterpret deterministic review logic.
- [ ] Build the first vertical slice as a local static report viewer that opens a user-selected report file. Do not introduce a listening service, remote hosting, telemetry, paid API, or mandatory model dependency in the first slice.
- [ ] Display repository identity, PR number, exact base/head commits, report schema/version, creation time, policy provenance, findings, evidence, limitations, and input-coverage/completeness state.
- [ ] Distinguish passed, failed, not evaluated, incomplete, stale, and unavailable states. Mark a report stale only when comparable newer ref/status evidence is available; never infer staleness from age alone or turn missing evidence into a clean status.
- [ ] Treat every report field and PR-controlled string as untrusted. Escape text, reject unsafe link schemes, prohibit raw HTML, and test malicious markup/prompt-injection strings. If a local service is later justified, bind only to loopback and define origin/CSRF protections before implementation.
- [ ] Keep secrets and credentials out of browser storage, report files, logs, URLs, and rendered output. Any later live GitHub integration must keep credentials in a trusted local backend and use repository-scoped read-only permissions.
- [ ] Add bounded local review history with explicit export, retention, and deletion controls; make storage limits and data locations visible.
- [ ] Add resource limits, schema-compatibility tests, safe file/path handling tests, and accessibility checks (keyboard operation, readable contrast, scaling, and responsive layouts).
- [ ] Add live GitHub status and governance views only as a later opt-in slice; the dashboard must never approve, comment, merge, push, alter policies, or change repository settings.

The initial implementation should use the smallest maintainable UI stack that meets these requirements. A richer frontend framework or background service requires a separate measured justification and security review.

## AI, multi-agent, and retrieval security gates

**Mandatory cross-cutting requirements for G5, G7, G8, and any RAG or persistent-memory feature.** See [AI_THREAT_MODEL.md](AI_THREAT_MODEL.md) for the threat register, architecture rules, and adversarial test programme. The Phase B prototype and approval-design stack is tracked separately in [PHASE_B_TECHNICAL_ACCEPTANCE_REGISTER.md](PHASE_B_TECHNICAL_ACCEPTANCE_REGISTER.md); its current drafts have passing CI but remain unaccepted for production integration.

- [ ] Preserve the current deterministic, read-only CLI as a model-free baseline; optional AI must not become a runtime dependency.
- [ ] Treat PR/repository content, retrieved documents, tool descriptions/results, model output, memory, and every agent handoff as untrusted data. Never elevate embedded instructions into host policy.
- [ ] Define a host-owned, least-privilege capability broker; models cannot create tools, expand permissions, select arbitrary destinations, or grant themselves access.
- [ ] Keep credentials outside model context, RAG indexes, agent workspaces, reports, and logs; test secret-canary exfiltration paths.
- [ ] Require source/revision/hash provenance and access-control enforcement for every retrieved chunk; isolate repositories and tenants; test RAG poisoning, stale indexes, ACL bypass, chunk/ranking manipulation, and deletion.
- [ ] Require typed, versioned, scope-bound agent handoffs; test agentjacking, role impersonation, cross-agent poisoning/collusion, replay, and cross-task leakage.
- [ ] Do not treat model consensus as independent evidence or authorization. Preserve disagreement and validate security claims against deterministic checks and authoritative sources.
- [ ] Bound model calls, tokens, context bytes, agents, recursion, tools, retrieval, retries, time, memory, disk, and network; cancellation and exhaustion must fail closed.
- [ ] Maintain a versioned adversarial corpus for direct/indirect prompt injection, multimodal payloads, tool/MCP poisoning, Unicode/parser differentials, context truncation, provider/model supply-chain changes, and novel observed techniques.
- [ ] Require explicit, transaction-bound human approval for any future consequential action; approval expires and is invalidated by changes to action, target, or parameters.
- [ ] Publish residual risks and measured attack outcomes; never claim immunity to prompt injection or novel attacks.

No G5/G7/G8 AI, agent, RAG, or memory capability may be considered complete until its applicable threat-model gates and adversarial regression suite pass on the exact reviewed commit.

## G5 — Review productivity and optional AI assistance

**Build only after deterministic evidence is useful and measurable.**

- [ ] Add a context packer that creates compact, task-specific review bundles (for example, `guardian pack --for-llm --budget 4000`).
- [ ] Include the verified checkpoint, relevant diffs, high-risk evidence, affected interfaces, test context, previous attempts, open questions, and known limitations.
- [ ] Redact secrets and clearly label PR-controlled text and other untrusted content to reduce prompt-injection risk.
- [ ] Define a provider-neutral model interface without requiring a paid API.
- [ ] Prefer deterministic analysis and cached evidence; call a model only when it adds measurable value.
- [ ] Support local/open models where the host can run them; keep remote providers optional.
- [ ] Label AI output advisory, preserve provenance, and require independent validation before treating a claim as verified.
- [ ] Measure quality, latency, memory, token use, and cost; benchmark the context packer rather than promising a fixed reduction.
- [ ] Add review summaries that prioritize actionable, novel, high-confidence findings and avoid repeating dismissed or unchanged feedback.

No model response may grant permissions, suppress a finding silently, execute a command, or publish a review.

## G6 — Safe, deterministic repair tools

- [ ] Add dry-run-first repair proposals with patch preview.
- [ ] Require explicit `--apply` (or equivalent user confirmation) to modify files.
- [ ] Start with narrow, allowlisted, deterministic transformations.
- [ ] Preserve pre-existing user changes; detect dirty worktrees and refuse unsafe overwrites.
- [ ] Provide rollback/recovery information and record exactly what changed.
- [ ] Re-run the relevant checks after a repair and report verified versus unverified outcomes.
- [ ] Keep broad formatters and automatic fixers opt-in and tightly scoped.
- [ ] Never invent legal, licensing, security-policy, or compliance text.

Suggested interface: `guardian fix --dry-run` by default, `--show-patch` to inspect, and explicit `--apply` to make changes.

## G7 — Controlled coding and testing agent

- [ ] Define an explicit task, allowed files, allowed tools, expected outputs, and stop conditions.
- [ ] Use a disposable isolated workspace; never execute untrusted PR code in the Guardian process or with Guardian credentials.
- [ ] Deny network access by default; provide no production secrets or host credentials to the workspace.
- [ ] Apply CPU, memory, disk, process, and time limits; clean up reliably and record cleanup failures.
- [ ] Use allowlisted commands and capture command, exit status, output, environment, and artifact hashes.
- [ ] Bound planning and repair attempts; stop on uncertainty, policy violations, repeated failure, or resource exhaustion.
- [ ] Compare proposed changes against the original task and report scope drift.
- [ ] Require human approval before copying changes into a trusted workspace, pushing, or opening a PR.
- [ ] Test isolation boundaries and failure modes before describing the agent as sandboxed or safe.

A container alone is not automatically a security boundary. Isolation claims require threat modelling and adversarial validation for the actual host configuration.

The existing open draft PR chain #33–#45 contains the autonomous-agent mandate, capability-coordinator prototype, canonical authorization data model, and proposed WebAuthn/SyntraKey approval-ingress architecture. It is a separately gated future workstream, not part of the current deterministic reviewer or G3.4 release. Before resuming it, reconcile each stacked branch against current `main`, repeat the security review, and run exact-head CI; the in-memory coordinator and process-local authorization/challenge designs must not be described as durable or production authorization.

## G8 — Persistent development partner

- [ ] Add durable project checkpoints: repository, branch, commit, working-tree state, decisions, verified tests, failures, blockers, risks, and next actions.
- [ ] Detect dirty or changed state before resuming; never overwrite or discard user work.
- [ ] Add user-inspectable, exportable, and controllable project memory with explicit retention and deletion behavior.
- [ ] Add cross-repository adapters for SyntraLang, Syntra Kernel, and other explicitly configured projects without coupling their repositories.
- [ ] Predict change impact across configured repositories and clearly distinguish verified dependencies from inferred relationships.
- [ ] Separate implementation, test, security, and documentation roles while keeping one accountable coordinator.
- [ ] Require independent review of agent-produced patches and surface disagreements rather than hiding them.
- [ ] Support handoff/context packages so work can continue across sessions and between local and remote environments.

Do not build a complex multi-agent system before a single-agent workflow demonstrates reliable task completion, safe tool use, and measurable time savings.

## G9 — Reusable developer platform

The current live-development handoff is recorded in [DEVELOPMENT_CHECKPOINTS.md](DEVELOPMENT_CHECKPOINTS.md). This is an operator-maintained repository history, not an implemented Guardian runtime checkpoint or durable-memory feature.


- [ ] Stabilize CLI, library, report, policy, and integration interfaces with versioning and compatibility tests.
- [ ] Add optional integrations only when they solve a demonstrated workflow problem.
- [ ] Pilot with external repositories and publish reproducible outcomes, limitations, and benchmark methodology.
- [ ] Add opt-in reporting and team workflows without making hosted services mandatory.
- [ ] Complete independent security review before production-grade or compliance claims.
- [ ] Document deployment, upgrades, recovery, data handling, and operational support.

## Competitive evaluation and independent assurance

**Cross-cutting gate for G4–G9 and any production-security or compliance claim.**

- [ ] Maintain a versioned, privacy-conscious evaluation corpus with independently labeled real-world examples as well as adversarial synthetic fixtures.
- [ ] Compare Guardian and relevant external tools using pinned versions, equivalent inputs/configurations, documented methodology, and retained raw results. Publish where Guardian is stronger, weaker, or not comparable.
- [ ] Measure detection precision/recall, false positives/negatives, evidence completeness, independent verification success, authorization rejection correctness, policy regression resistance, operational recovery, developer time, latency, memory, and cost.
- [ ] Do not make universal superiority claims over CodeRabbit, Semgrep, Open Policy Agent, or other tools from feature checklists, synthetic-only data, or selected examples.
- [ ] Obtain independent architecture/threat-model review before high-risk implementation; independent cryptographic/authentication review before relying on those mechanisms for production authority; and external code review/penetration testing before production-grade security claims.
- [ ] Track every review finding to a documented disposition, fix commit, exact-head retest, and residual-risk decision. Record reviewer independence, scope, exclusions, and reviewed revision.
- [ ] Reconcile the SOC 2 readiness register with actual implemented controls and operating evidence. Readiness work is not an audit, report, or certification; any attestation must be performed by the appropriate independent assessor.
- [ ] Publish security limitations, vulnerability disclosure and response procedures, SBOM/dependency evidence, release provenance, and review summaries where safe.

## Performance and quality gates

These are engineering targets, not current claims:

- Target less than 50 MiB peak RSS for ordinary deterministic metadata/diff review on a documented workload.
- Target sub-second latency only for bounded deterministic preflight checks on documented hardware and cache conditions; compilation and test execution are measured separately.
- Keep input sizes, pagination, patch bytes, cache storage, concurrency, and repair attempts explicitly bounded.
- Benchmark on the constrained 8 GB development machine as well as a reference environment.
- Record hardware, OS, Rust/tool versions, workload, warm/cold cache state, raw results, and methodology.
- Optimize for useful findings and reduced human review time, not maximum rule count or maximum automation.

## Explicit non-goals and safety boundaries

- No paid API or hosted service is required for core operation.
- No replacement of existing model providers; Guardian remains provider-neutral.
- No execution of PR-controlled code during read-only inspection.
- No automatic merge, approval, permission escalation, or silent publication.
- No secrets in model prompts, PR workspaces, logs, reports, or caches.
- No claim that SyntraLang policy alone enforces host, network, filesystem, provider, or data-residency restrictions.
- No premature microservices, heavyweight async runtime, parallelism framework, or multi-crate split without measured need.
- No production security, compliance, or sandbox guarantees without appropriate independent evidence.

## Delivery strategy

Prioritize one useful, testable vertical slice at a time. G2-P1 trust-config parsing/exact-base retrieval and G2-P2 explicit trusted-base CLI evaluation, policy validation, schema-v2 provenance, read-only App permission checks, object-format discovery, and bounded resource hardening are merged in `main` through PRs #55–#58. The legacy CLI invocation remains compiled-in-only; explicit `--trust-config PATH --report-format v2` selects trusted-base evaluation. Two controlled App-authenticated SHA-256 smoke tests passed on the pre-merge stack heads recorded in the G2 plan against the same dedicated fixture; they are not a live run on the final post-merge `main` SHA, and broader operational testing remains outstanding. G3 implementation slices are merged; G3.3 bounded evaluation characterization is closed with explicit deferred gaps; the G3.4 documentation, review, source-package, and CI work is now complete; finish the remaining operational and governance release gates listed above before starting G4. Do not describe the legacy CLI invocation as applying trusted-base policy. Introduce AI only after deterministic findings are useful and measurable; build the context packer around trusted, bounded evidence. Add repair and execution capabilities behind separate controls. Persistent cross-repository collaboration comes after safe single-agent behavior is proven.

At every handoff, record the exact branch and commit, working-tree status, verification results, unresolved risks, and the next smallest safe action.


## G3.3 closure decision — 2026-12-06

**G3.3 is CLOSED as a bounded evaluation-characterization milestone.** The maintainer accepted the documented evidence and explicitly deferred the remaining gaps rather than treating them as passed. The evidence supports only the synthetic corpus, eight recorded public-PR observations with stated authentication limitations, deterministic collector and localhost HTTP integration tests, and repeated synthetic resource profiles on one Linux Mint 22.3 device.

Deferred and unverified: independently labeled real-world quality data and production metrics; semantic Rust/API analysis; live GitHub pagination and page-fetch-failure behavior; connection/timeouts and rate-limit recovery; concurrent/long-running/full-application operation; broader private-repository/App-authenticated operation beyond two controlled runs against the same dedicated SHA-256 fixture; and validation on platforms beyond Debian 13 Trixie. Do not claim these are implemented, tested, or solved. Do not claim production precision/recall, security effectiveness, or universal 8 GiB compatibility.

Historical 2026-12-16 G3.3/G3.4 status snapshot, superseded by the 2026-12-18 current-main reconciliation below. PR #79 subsequently merged on 2026-12-17 as `0a6d02b462015c50045c87be0d6866e5edb9f7a1`; do not use this historical paragraph as the current G3.4 status.

### G2 operational evidence update — 2026-12-13

Two controlled trusted-mode end-to-end smoke tests passed against the same dedicated private SHA-256 test repository and PR #1: first on Guardian head `34e7131cbea1991d47708aa3d50334803927c478` and then on updated combined head `3034ced4f1086c33ac1c405af62ac82f9baeed5f`. The second report verified SHA-256 Git object format, repository ID `1492558926`, exact base-policy provenance, complete input (one file, one patch, no missing patches), the expected `GDN-POLICY-001` finding, and no report limitations; branch protection remained `not_checked`. See `docs/G2_TRUSTED_BASE_POLICY_PLAN.md` sections 13.12–13.13 for exact fixture identities and bounded claims. This separate operational evidence is not part of the historical G3 evaluation dataset and does not establish production review quality, cross-repository repeatability, or broad operational reliability.


### G3.4 post-merge and repository-control reconciliation — 2026-12-16

- At the PR #78 checkpoint, main was `979b8f164b834d9eb75a7407c788fc460b0efb4c` (2026-12-16). All six independently fetched post-merge check runs on that commit completed SUCCESS: Format/check/test/Clippy, Trixie source install/update/removal, Rust 1.88 MSRV, CodeQL Rust, third-party license policy, and CodeQL Actions. The four associated post-merge workflows (Guardian CI, Debian 13 Installation Lifecycle, CodeQL, and Third-party License Policy) also completed SUCCESS. The current mainline checkpoint after PR #80 is `bf32f03f1494cfb1488a1dd48f1df3acc59608b3`; post-merge checks on this newer commit are tracked separately below. The RustSec workflow did not need a new run because Cargo.toml/Cargo.lock were unchanged; its latest successful audit remains the recorded 106-dependency scan.
- PR #70 (G3.4 installation, packaging, documentation, and AI threat-model baseline), PR #71 (locked Clippy dependency resolution), PR #77 (Debian 13 lifecycle CI gate), PR #78 (third-party license policy and attribution enforcement), and PR #80 (cleartext error-logging remediation) are merged. PR #78's exact head passed all seven hosted checks, and its merge commit passed all six returned check runs plus all four post-merge workflows. Dependabot PRs #64–#69 were rebased, checked, and merged sequentially. Each exact PR head passed its required hosted checks; dependency PRs #64–#69 also passed RustSec.
- The active `Protect main` ruleset `28842501` was re-fetched through the API on 2026-12-16. It remains active on `refs/heads/main`, has no bypass actors, blocks deletion and non-fast-forward updates, requires pull requests and linear history, requires conversation resolution, allows rebase-only merging, and enforces strict branch freshness. Its five required contexts are `Format, check, test, clippy`, `Rust 1.88 MSRV`, `CodeQL (rust)`, `CodeQL (actions)`, and `Deny unapproved licenses and preserve attributions`. Required approving reviews remain zero, so independent human approval is not enforced. Strict branch freshness was exercised operationally when PR #71 became outdated after `main` advanced, then was rebased and passed checks.
- Cargo metadata at the locked dependency baseline reports 106 package records, 18 distinct license expressions, and zero missing license declarations. The active all-features dependency graph and optional transitive packages are distinguished in `docs/THIRD_PARTY_LICENSE_POLICY.md`. The maintainer-approved permissive-first policy, SPDX enforcement, license-text inventory, and attribution workflow are merged to `main` in PR #78 and passed exact-head plus post-merge hosted validation. Its exact status context is now a required `Protect main` check.
- PR #80 replaced top-level raw error interpolation with a fixed generic stderr message; a separate allowlisted diagnostic interface is a future design item and must not reintroduce raw error/body/header/token logging. The original local developer worktree remains preserved on its PR #70 documentation branch at `f7b02bbba53ab55928ec4784aaa206bc1dc86639`; its six historical local G3 evidence roots remain present. A separate clean worktree was created at current main for the license-policy work. Separate temporary worktrees were used for rebasing and verifying PRs #71 and the documentation reconciliation. The pre-PR #78 2026-12-16 remote-inventory snapshot contained 78 branch refs including `main` (77 non-main); its `git cherry` classification was 40 unique-patch-only, 35 patch-equivalent-only, and 2 mixed. No branch was deleted.

Historical G3.4 status snapshot as of 2026-12-16; superseded by the 2026-12-18 current-main reconciliation below. Its references to alert inventory and current-main SHA are historical and must not be read as current status.

### G3.4 current-main operational readback — 2026-12-18

- The 2026-12-18 operational readback checkpoint was `main` at `f8a24477d3ebadcdfbe7113c6d822d79b3b9bc36`. PR #85 merged by rebase as `24cdfa034123ab7a9c48126131c4d11398a9081f`; PR #86 merged as the f8a checkpoint; PR #87 subsequently merged the readback documentation as `6075707d0c144894308e0753f69bd7ee5bda6bc3`. These changes were documentation-only. The f8a checkpoint push runs passed: Guardian CI `50407762555`, License Policy `50407762605`, and CodeQL `50407762639`. PR #87 post-merge runs on 6075 also passed: Guardian CI `50410923438`, License Policy `50410923442`, and CodeQL `50410923389`. The readback document remains tied to f8a, not a claim that the branch remains at that SHA.
- An isolated clean worktree comparison from the previously locally verified source baseline `a2622865fdb56a6eda9d36a6aedcd12185c4337c` to the f8a readback checkpoint found documentation-only changes and no changes under `src/`, to `Cargo.toml`, or to `Cargo.lock`. PR #87 then added documentation only and advanced main to 6075; the Rust/dependency tree remained unchanged. The prior local formatting, locked check, 184-test, and strict Clippy evidence therefore still applies; no redundant Rust rebuild was run for documentation-only advances.
- Authenticated GitHub API read-back on 2026-12-18 found 0 open Dependabot alerts, 0 open code-scanning alerts, and 0 open secret-scanning alerts. The repository's default Actions workflow-token permission was `read`, and `can_approve_pull_request_reviews` was `false`. This is a point-in-time inventory only; it does not prove detection coverage, alert-history disposition, or operating effectiveness, and it does not read back every workflow's individual permission override.
- API read-back confirmed secret scanning, secret-scanning push protection, and Dependabot security updates enabled. Generic-pattern scanning remains disabled and is not available for this user-owned Free repository; GitHub documents it for organization-owned repositories on GitHub Team with Secret Protection. Validity checks remain disabled because GitHub may send detected secrets to issuer APIs; this is also not an available feature for this repository/plan. The 2026-12-16 screenshots still provide operator evidence for other UI-only settings; durable owner-visible preservation/export and scheduled alert triage remain open.
- The approved fail-closed/no-automatic-retry GitHub API policy is documented in PRs #85–#86. Live pagination/page-fetch failure, malformed live payloads, transport/timeouts, and actual rate-limit/reset behavior remain unverified; do not infer recovery from mock-server tests or policy approval.
- The current-main App-authenticated SHA-256 trusted-mode smoke test remains open. The historical report is retained only for its exact earlier runtime checkpoint; the required App identifier and installation configuration were not present in the authorized shell environment at the 2026-12-18 check. Do not substitute the GitHub CLI OAuth identity or expose credentials in chat.
- The independently labelled real-PR evaluation remains open. PRs #36–#45 remain an open draft Phase B future-agent stack; successful hosted checks are not technical acceptance, independent review, or production readiness.
- Operational security response ownership and evidence custody remain unassigned; independent review for High-severity exceptions is unavailable under the current single-maintainer arrangement. The zero-required-approval ruleset limitation, durable SOC 2 operating evidence, final branch disposition, and pre-release SBOM/checksum/signing/provenance work remain open. This project is SOC 2 readiness-oriented, not SOC 2 certified.
- G4 remains planned and must not begin until G3.4 release gates are closed with evidence.


## SyntraKey / maintainer-authentication workstream

**Status: IN PROGRESS — design documentation and an in-memory rollback-anchor reference model are merged; production WebAuthn provider/RP-service integration and a durable rollback-anchor backend are not shipped.** Candidate branches and isolated acceptance evidence remain separately gated. The current checkpoint, exact-head workflow readback, machine profiles, and open security gates are maintained in [SyntraKey Development Status](SYNTRAKEY_DEVELOPMENT_STATUS.md).

- [x] Complete the isolated physical Firefox ESR + YubiKey candidate acceptance on the Debian 13 test host: registration/authentication, UP+UV, signature verification, wrong-challenge rejection, and replay rejection. This does not establish FIDO certification or production deployment.
- [x] Complete the Chromium virtual-authenticator conformance, bounded concurrency/race, capacity, and expiry test slices on their recorded PR heads. These are software tests, not physical Chrome/YubiKey acceptance.
- [ ] Resolve the `webauthn-rs-proto 0.6.3` MPL-2.0 dependency blocker without expanding or weakening the approved license allowlist.
- [ ] Complete provider selection across the isolated candidates. `webauthn_rp 0.3.0` remains **NOT APPROVED as currently resolved** because exact-lock RustSec run `52453826353` found RUSTSEC-2026-0387 (`crypto-bigint` 0.5.5), RUSTSEC-2026-0620 (`curve25519-dalek` 4.1.4), and RUSTSEC-2023-0071 (`rsa` 0.9.10). `structured-webauthn 0.1.1` has positive exact-lock audit/SPDX and signed-ceremony evidence at PR #157 head `f509248a645699ea79988fed352b2a9132899342`: W3C `fmt=none` and packed ES256 self-attestation registration, signed ES256 assertion, and negative algorithm/origin/signature/UV/challenge/RP-ID-hash/User-Presence/counter fixtures. Its 122-dependency candidate lock `dbb5d20a84494c0914ed75d0c94b41a827c53f044308dca23625834239f2cbea` passed cargo-audit/SPDX; stable and Rust 1.99 tests/Clippy, Guardian stable/Rust 1.88, license and CodeQL passed. It remains **evaluation-only** pending Rust 1.99 service-MSRV decision, physical Firefox/Chrome acceptance, production RP-service integration, upstream NOTICE preservation, and broader provider-neutral conformance. `webauthn-rs 0.6.3` remains blocked by MPL-2.0. Do not relax policy to force a choice.
- [ ] Reconcile and verify the provider/conformance PR stack in dependency order, with fresh exact-head CI after each parent change.
- [x] Specify the backend-neutral external rollback-anchor protocol, including pending-before-local-commit ordering, crash reconciliation, fail-closed restore behavior, schema migration, and fault-injection requirements. See [External Rollback-Anchor Protocol](SYNTRAKEY_ROLLBACK_ANCHOR_PROTOCOL.md). This is design only; no anchor implementation or provider is selected.
- [x] Evaluate TPM 1.2 monotonic-counter semantics and the exact Debian Trixie TrouSerS counter auth-session path against SyntraKey's full checkpoint contract. The test-host read-only query, Build-ID-matched counter-dispatch/auth-session disassembly, and TCG ordinal authorization distinctions are recorded in [TPM 1.2 Monotonic-Counter Evaluation](SYNTRAKEY_TPM12_COUNTER_EVALUATION.md); a TPM counter alone is rejected, and no compound backend is selected or implemented. Runtime RPC reachability, effective owner authorization, and local caller isolation remain unverified.
- [x] Merge a deterministic, dependency-free in-memory rollback-anchor reference model (Guardian PR #181, merge commit `55aea5a271897b0a846e2fc36edb3d7e8c943490`). Exact-head model workflow (stable + Rust 1.88), Guardian CI, CodeQL, and Third-party License Policy passed. The model has no filesystem, SQLite, network, cryptographic, TPM, or hardware I/O and does not establish durable backend guarantees.

- [x] Add the live prepare-response resolver and exact-operation completion gate to the in-memory model, preserving fail-closed startup recovery and the single-receipt lifetime. This model-level work is present on Guardian \`main\`; it does not make the receipt a durable request-result ledger.
- [x] Add an explicit coordinator lifecycle reference model (Guardian PR #195, exact head \`08e06b97b3868f5960fbd9fbed76e1c6c69984fd\`, merged at \`1529f599f85a69f8d2807d1fe24ca4c9fee2b44c\`). The model retains the full intent through prepare, local-candidate, anchor-commit/readback, local-finalization, and the success gate; it blocks a second transition and locks on lease-token loss/mismatch or altered observations. Rust stable/Rust 1.88 model checks, Guardian CI, Rust 1.88 MSRV, license policy, and CodeQL Rust/C++/Actions passed on the exact PR head. The caller-supplied token only models an ownership assertion; it is not an OS/process-wide writer lock.
- [ ] Implement an enforceable store-writer lease, non-mutating pre-migration inspection, and typed coordinator-owned SQLite mutation/finalization paths. The design gates are recorded in [Coordinator and Durable-Store Integration Plan](SYNTRAKEY_COORDINATOR_DURABLE_STORE_INTEGRATION_PLAN.md). PR #162 remains an unmerged draft on PR #161 and is not a production coordinator.
- [ ] Add real SQLite/file-system/process-kill fault injection, including lease loss, independent connections/processes, interrupted migrations, WAL/SHM, stale backup restore, local finalization, and operation-result retention. The in-memory model is necessary but not sufficient.

- [ ] Verify a complete anchor backend on the actual active Debian 13 development target. The separate Syntra OS TPM 1.2 test-host query is capability evidence only; its counter alone cannot satisfy the full atomic/durable checkpoint contract. Any compound TPM design requires separate proof of authenticated state binding, single-writer coordination, crash recovery, and power-loss behavior.
- [ ] Validate filesystem durability, crash/restart, backup/restore, stale-restore, anchor-loss, and recovery behavior.
- [ ] Complete production-provider, credential-lifecycle, independent security-review, and operational gates before any authorization or privileged side effects are enabled.

PR #162's durable-store open verification remains an unmerged candidate. Its local SHA-256 evidence chain does not provide independent freshness or anti-rollback. No grants, credential migration, authorization, production provider selection, or side-effect dispatch are enabled by this workstream.


SyntraKey integration control: the current provider/physical-acceptance PR tail (#154–#162) depends on a larger unmerged foundation, SQLite/RP-service, IPC, host-preflight, and provisioning ancestry (#119–#153). GitHub reports stale child-parent base snapshots on several parallel branches and one non-mergeable branch. The dependency tree must be mapped, patch-equivalence reviewed, and replayed onto current `main` before any broad merge. See [SyntraKey Development Status](SYNTRAKEY_DEVELOPMENT_STATUS.md). No bulk branch closure or force merge is authorized by this roadmap item.
