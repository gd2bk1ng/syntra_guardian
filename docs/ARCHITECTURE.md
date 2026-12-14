# Architecture

## Objective

Long-term objective: evolve Guardian into a model-agnostic development partner that can review, plan, implement, test, and explain software changes while keeping authority and enforcement in a trusted host. The currently shipped implementation is the bounded, deterministic, read-only GitHub pull-request reviewer described below; planning, implementation, model integration, and execution are future milestones, not current capabilities.

Guardian must remain independently useful. SyntraLang is an optional policy-contract integration, not a bootstrap dependency. Syntra Kernel and Syntra OS are optional downstream integrations, not prerequisites.

## Logical components

1. **Core:** task lifecycle, typed results, findings, and orchestration.
2. **Policy:** trusted policy provenance, deterministic rules, policy versioning, and evaluation.
3. **Review:** source/diff inspection and later optional AI-assisted analysis.
4. **Evidence:** check inputs, outputs, provenance, limitations, and reproducible reports.
5. **Adapters:** GitHub first; local workspace and model-provider adapters only after their threat boundaries are specified.
6. **Execution host (future):** isolated workspaces and narrowly scoped operations. This is not part of the read-only milestone.

These are logical boundaries. Crates should be split only when real dependency or security boundaries justify it.

## Current deterministic review implementation (G1–G3)

The `guardian review OWNER/REPOSITORY PR_NUMBER` CLI retrieves pull-request metadata and changed-file patches through the GitHub API. The host adapter bounds response bodies, request timeouts, pagination (10 pages of up to 100 files), retained file count (1,000), and combined retained patch bytes (2 MiB). It reports incomplete collection rather than treating a stopped or partial listing as complete.

The deterministic review path checks metadata shape, diff completeness, workflow changes, dependency manifests/lockfiles, Rust source/test-path signals, and potential public Rust API additions. These checks are conservative heuristics; they are not a semantic analyzer, complete YAML parser, SAST engine, or security audit.

- On `main`, public repositories can still be inspected anonymously, and ordinary review can use configured GitHub App authentication or the legacy operator-managed read-only `GITHUB_TOKEN` fallback. Explicit trusted-base mode (both `--trust-config PATH` and `--report-format v2`) requires the scoped App token and never uses the legacy fallback. The App preflight validates the configured installation identity, explicit unsuspended state, and required read-only `contents` and `pull_requests` permissions; the resulting token is scoped to the single repository. Two controlled App-authenticated private SHA-256 smoke tests passed on pre-merge stack heads `34e7131cbea1991d47708aa3d50334803927c478` (2026-12-12) and `3034ced4f1086c33ac1c405af62ac82f9baeed5f` (2026-12-13) against the same dedicated fixture. The second run exercised the explicit installation-suspension parsing and bounded-pagination hardening. PRs #55–#58 subsequently merged the stack into `main` at the historical G2-P2 checkpoint `2c7d238fb54a8246fdbc484bc229b5126c3527a0`. Main later advanced through PR #63 and the sequential PR #64–#71 maintenance/documentation merges to `b419c49a311302cdcdc1b03e7e0ff88d74ad8237` (2026-12-14). The recorded SHA-256 smoke tests themselves were not run on the G2-P2 post-merge checkpoint or on current `main`; a current-main trusted-mode smoke test remains outstanding. Broader authenticated operation remains unverified.
- The legacy CLI invocation continues to emit schema v1. The explicit trusted-base invocation using `--trust-config PATH --report-format v2` emits schema v2; this is an opt-in mode, not a migration of the legacy default. The schema-v2 report model is also exercised by the evaluation corpus and resource benchmark.
- The versioned 18-case synthetic corpus exercises production review and schema-v2 report construction, including expected outcomes, selected evidence, and deterministic serialization.
- The CLI performs no GitHub comments, reviews, approvals, merges, pushes, or repository-setting changes, and does not execute PR-controlled code.
- The legacy/default CLI invocation evaluates compiled-in deterministic rules only. In explicit trusted-base mode, `main` invokes the host trust-config parser and exact-base Git-object loader, validates the target policy, and evaluates it additively (including the exact-path `GDN-POLICY-001` check). Guardian's compiled-in security invariants remain non-overridable. Report provenance does not prove that the target repository's branch protection or ruleset is enforced; the smoke fixture's branch-protection status remains `not_checked`.

G3.3 is CLOSED as bounded evaluation characterization, not as a production-quality evaluation sign-off. Its historical evidence consists of the versioned synthetic corpus, eight live CLI observations (only the initial three are independently established as anonymous), local collector/HTTP integration tests, and repeated synthetic resource measurements on one Linux Mint 22.3 device. Two controlled App-authenticated private SHA-256 policy-review smoke tests passed on 2026-12-12 and 2026-12-13 on the two exact Guardian heads recorded in the G2 plan; they are recorded as G2 operational evidence, not as additions to the G3 quality dataset. Deferred/unverified gaps include independently labeled real-world quality data, semantic Rust/API analysis, live GitHub pagination and page-fetch failures beyond the tested bounded PR-file route, malformed live payloads, transport/timeouts, rate-limit recovery, concurrency and long-running/full-application behavior, broader authenticated operation, and Debian 13/other platform validation. These gaps are not passed or solved; see `G3_EVALUATION.md` for evidence and limitations.

## Trust flow

- Obtain the PR base and head commit identifiers from GitHub metadata.
- Load Guardian's global security invariants from the trusted Guardian program, not from the proposed change.
- In explicit trusted-base mode, load target-repository policy from the PR's exact base commit through the host-authorized, verified source path; never use the proposed head as its own policy source.
- Inspect the proposed change as untrusted data.
- Evaluate deterministic rules and emit findings with evidence and limitations.
- Never allow the pull request to change its own approval rules.

A valid SHA shape is metadata validation, not proof that the base branch is protected or that a host is trusted. The current CLI does not claim stronger policy provenance than it establishes.

## Future cognitive workflow

A later agent may decompose a task, retrieve project context, plan changes, ask specialized agents for independent review, and reflect on test results. Each step must have bounded scope, explicit capabilities, traceable evidence, and approval gates. AI-generated reasoning is advisory; it is not itself authorization.

## SyntraLang relationship

SyntraLang can eventually express policy contracts and uncertainty/governance semantics. Guardian's trusted host remains responsible for authorization and enforcement. The current SyntraLang runtime does not execute shell commands, Git operations, GitHub API calls, or operating-system controls.
