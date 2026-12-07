# Architecture

## Objective

Build a model-agnostic development partner that can review, plan, implement, test, and explain software changes while keeping authority and enforcement in a trusted host.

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

- Public repositories can be inspected anonymously. Optional GitHub App installation authentication or the legacy operator-managed `GITHUB_TOKEN` read-only fallback is supported by code; App installation and live authenticated operation remain unverified.
- The schema-v1 report remains the CLI's current JSON output. The production schema-v2 report model is built and tested by the evaluation corpus and resource benchmark; a CLI v2 output migration remains a separate decision.
- The versioned 18-case synthetic corpus exercises production review and schema-v2 report construction, including expected outcomes, selected evidence, and deterministic serialization.
- The CLI performs no GitHub comments, reviews, approvals, merges, pushes, or repository-setting changes, and does not execute PR-controlled code.
- The current policy source is compiled-in deterministic rules. No separately versioned trusted-base policy loader is implemented; provenance metadata does not prove policy trust.

G3.3 evaluation remains in progress. The versioned synthetic corpus and repeated offline resource measurements are recorded. Eight live CLI observations are documented: three initial anonymous read-only integrations and five additional saved public-PR reports whose authentication environment is not independently established. The observations include a potential public Rust API addition, source/test-path cases, and a missing-patch/incomplete-input case. They do not establish independent labels, detector precision/recall, semantic API analysis, live pagination or page-fetch failure, malformed-payload coverage, transport/timeout behavior, rate-limit recovery, or broad operational readiness.

## Trust flow

- Obtain the PR base and head commit identifiers from GitHub metadata.
- Load review logic from the trusted Guardian program, not from the proposed change.
- Inspect the proposed change as untrusted data.
- Evaluate deterministic rules and emit findings with evidence and limitations.
- Never allow the pull request to change its own approval rules.

A valid SHA shape is metadata validation, not proof that the base branch is protected or that a host is trusted. The current CLI does not claim stronger policy provenance than it establishes.

## Future cognitive workflow

A later agent may decompose a task, retrieve project context, plan changes, ask specialized agents for independent review, and reflect on test results. Each step must have bounded scope, explicit capabilities, traceable evidence, and approval gates. AI-generated reasoning is advisory; it is not itself authorization.

## SyntraLang relationship

SyntraLang can eventually express policy contracts and uncertainty/governance semantics. Guardian's trusted host remains responsible for authorization and enforcement. The current SyntraLang runtime does not execute shell commands, Git operations, GitHub API calls, or operating-system controls.
