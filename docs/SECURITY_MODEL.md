# Security Model

## Security objectives

- Prevent untrusted pull-request content from controlling the rules used to evaluate itself.
- Avoid executing pull-request code in privileged review workflows.
- Minimize credentials, permissions, network access, and retained data.
- Bound remote input and make incomplete evaluation visible.
- Keep human maintainers in control of approval and merge.
- Preserve evidence sufficient to reproduce and challenge a finding.

## Current read-only CLI boundary

The G1 CLI retrieves pull-request metadata and changed-file patches using GitHub REST GET requests. It never runs build scripts, tests, binaries, or other code from the pull request. It does not write comments, submit reviews, approve, merge, push, or change repository settings.

Public repositories can be inspected anonymously. If `GITHUB_TOKEN` is supplied, it must be a fine-grained, read-only token limited to the target repository and only the metadata/pull-request read permissions needed. Do not supply a write-capable token to this prototype. Token scope is the operator's responsibility; the CLI does not elevate or validate token permissions.

The HTTP client has connection/read/write timeouts and a response-size bound. Pagination, file count, and combined patch bytes are bounded. A missing patch, malformed commit identifier, or truncated listing results in an incomplete report rather than a claim of complete review.

## Untrusted input and rule limits

PR titles, metadata, filenames, and patch contents are untrusted data. They are treated as strings and never interpreted as shell commands, source code, YAML, or instructions. Current workflow and public-API checks are lexical heuristics. They can produce false positives and false negatives and must not be used as sole approval gates.

The current deterministic rules are compiled into the Guardian program. The PR cannot modify the running review rules by changing its own files. A separately versioned policy configuration with independently verified provenance is still future G1 work.

## Future GitHub App identity

A dedicated Guardian GitHub App should be installed only on explicitly selected repositories with minimal permissions. Read-only inspection must be kept separate from any future comment/write permission. The current CLI does not create or impersonate a bot identity.

## Workflow integration

Do not execute pull-request code with privileged credentials. Do not use `pull_request_target` for the initial inspector. No secrets should be made available to untrusted pull-request content. Any future write permission requires a separate threat model and explicit maintainer authorization.

## Findings and AI

Deterministic findings must identify the rule and evidence. Later AI review must be labeled advisory, cite inspected evidence, distinguish fact from inference, and never approve or merge a change. Model output must be treated as untrusted input.

## Limits

A passing Guardian report does not prove that a host enforces filesystem, process, network, provider, hardware, or data-residency restrictions. A policy declaration is not enforcement. The trusted host must implement and independently verify those controls.
