# Threat Model

## Assets

- Repository source, history, and release integrity.
- Trusted policy and workflow definitions.
- GitHub tokens and any future credentials.
- Review evidence and maintainer decisions.
- Local workspaces and future execution environments.

## Trust boundaries

- Guardian implementation and trusted base revision.
- Untrusted pull-request diff, metadata, comments, and artifacts.
- GitHub Actions runner and GitHub API.
- Future local execution sandbox.
- Optional external or local model providers.

## Threat actors and scenarios

1. **Malicious contributor:** submits code or metadata intended to execute during review, steal credentials, or manipulate findings.
2. **Policy self-approval:** modifies policy files in the same PR so the change passes its own checks.
3. **Prompt injection:** embeds instructions in source, comments, documentation, or test output to influence an AI reviewer.
4. **Compromised dependency/action:** introduces malicious behavior through an external package or workflow action.
5. **Overprivileged automation:** obtains write permissions and changes branches, settings, or approvals beyond its task.
6. **Incomplete evidence:** missing files, unavailable policy, truncated diffs, or failed checks are incorrectly reported as success.
7. **Resource exhaustion:** oversized diffs, pathological inputs, or unbounded retries consume runner time or money.

## Initial mitigations

- Use pull_request, not privileged pull_request_target, for the read-only workflow.
- Do not execute pull-request code in the Guardian review workflow.
- Use minimal read-only token permissions and no secrets.
- Pin third-party workflow actions to reviewed immutable commit SHAs.
- Load policy from the trusted base revision; reject PR-sourced policy.
- Bound file counts, diff sizes, processing time, and output size.
- Treat all repository text and model output as untrusted data.
- Report unavailable or skipped checks as not evaluated, never as passed.
- Keep approval and merge authority with a human maintainer.

## Residual risks

The read-only GitHub inspector is implemented and has completed selected anonymous public-PR integration observations. Those observations do not independently validate repository branch protection, GitHub App installation selection, effective permissions, runner isolation, or the full hosted workflow configuration. GitHub configuration and runner isolation remain host responsibilities; source-level checks cannot prove those settings.
