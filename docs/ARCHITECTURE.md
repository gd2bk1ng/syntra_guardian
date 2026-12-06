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

## Current G1 prototype

The `guardian review OWNER/REPOSITORY PR_NUMBER` CLI uses GitHub REST GET endpoints to retrieve pull-request metadata and changed-file patches. It runs deterministic checks for workflow changes, dependency manifests/lockfiles, likely missing Rust test paths, and potential public Rust API additions.

- Public repositories can be inspected without credentials.
- An optional `GITHUB_TOKEN` can provide authenticated read-only API access and higher rate limits.
- API response size, request time, file count, and combined patch size are bounded.
- The report is JSON and includes evidence, coverage, and explicit limitations.
- Missing patches or malformed commit metadata prevent a complete report.
- Checks are conservative heuristics, not a semantic analyzer or a complete security audit.

The prototype performs no GitHub writes, does not execute PR code, and does not yet load a separately versioned trusted policy file. Its deterministic rules are compiled into the Guardian program; the PR cannot alter those rules through its proposed diff. Policy versioning and stronger provenance verification remain G1 work.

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
