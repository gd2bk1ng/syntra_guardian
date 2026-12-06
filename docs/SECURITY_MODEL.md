# Security Model

## Security objectives

- Prevent untrusted pull-request content from controlling the rules used to evaluate itself.
- Avoid executing pull-request code in privileged review workflows.
- Minimize credentials, permissions, network access, and retained data.
- Make incomplete evaluation visible; fail closed when trusted policy is unavailable.
- Keep human maintainers in control of approval and merge.
- Preserve evidence sufficient to reproduce and challenge a finding.

## Initial read-only boundary

The first GitHub integration is an inspector, not an executor. It may retrieve metadata and diffs and evaluate deterministic rules. It must not run build scripts, tests, binaries, or other code from the pull request. Do not use pull_request_target for this initial design.

Workflow permissions must be explicitly minimal. No secrets should be made available to untrusted pull-request content. Prefer read-only repository contents and pull-request metadata. Any future write permission requires a separate threat model and explicit review.

## Policy integrity

The evaluated policy must come from the trusted base revision or a separately protected source. The proposed change is data, not authority. Changes to Guardian's own policy, workflow, permission model, or security boundaries require maintainer review under repository protections that Guardian cannot change for itself.

## Findings and AI

Deterministic findings must identify the rule and evidence. Later AI review must be labeled advisory, cite the inspected evidence, distinguish fact from inference, and never approve or merge a change. Model output must be treated as untrusted input.

## Limits

A passing Guardian report does not prove that a host enforces filesystem, process, network, provider, hardware, or data-residency restrictions. A policy declaration is not enforcement. The trusted host must implement and independently verify those controls.
