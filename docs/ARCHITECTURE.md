# Architecture

## Objective

Build a model-agnostic development partner that can review, plan, implement, test, and explain software changes while keeping authority and enforcement in a trusted host.

Guardian must remain independently useful. SyntraLang is a future policy-contract integration, not a bootstrap dependency. Syntra Kernel and Syntra OS are optional downstream integrations, not prerequisites.

## Logical components

1. **Core:** task lifecycle, typed results, findings, and orchestration.
2. **Policy:** trusted policy provenance, deterministic rules, policy versioning, and evaluation.
3. **Review:** source/diff inspection and later optional AI-assisted analysis.
4. **Evidence:** check inputs, outputs, provenance, limitations, and reproducible reports.
5. **Adapters:** GitHub first; local workspace and model-provider adapters only after their threat boundaries are specified.
6. **Execution host (future):** isolated workspaces and narrowly scoped operations. This is not part of the read-only milestone.

These are logical boundaries. Crates should be split only when real dependency or security boundaries justify it.

## Trust flow

- Obtain the trusted base revision from the GitHub event/host context.
- Load policy from that trusted revision or another explicitly protected source.
- Inspect the proposed change as untrusted data.
- Evaluate deterministic rules against the proposed change using the trusted policy.
- Emit findings and evidence, including checks that could not be evaluated.
- Never allow the pull request to change its own approval rules.

If trusted policy provenance cannot be established, evaluation must fail closed.

## Future cognitive workflow

A later agent may decompose a task, retrieve project context, plan changes, ask specialized agents for independent review, and reflect on test results. Each step must have bounded scope, explicit capabilities, traceable evidence, and approval gates. AI-generated reasoning is advisory; it is not itself authorization.

## SyntraLang relationship

SyntraLang can eventually express policy contracts and uncertainty/governance semantics. Guardian's trusted host remains responsible for authorization and enforcement. Do not imply that the current SyntraLang runtime executes shell commands, Git operations, GitHub API calls, or operating-system controls.
