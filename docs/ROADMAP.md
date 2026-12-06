# Roadmap

This roadmap is directional. A stage is not complete until implementation, adversarial tests, documentation, and verification support the claim.

## G0 — Repository foundation
- [x] Establish public repository and project intent.
- [x] Document architecture, security model, threat model, and policy model.
- [x] Add minimal policy-provenance/report types and unit tests.
- [ ] Verify locally on the maintainer's constrained hardware.
- [ ] Review initial CI and repository settings.

## G1 — Read-only PR Guardian
- [ ] Retrieve PR metadata and diffs without executing PR content.
- [ ] Load Guardian policy from a verified trusted base revision.
- [ ] Add deterministic checks for protected paths, workflow permissions, dependency changes, public API changes, tests, and docs drift.
- [ ] Bound input sizes and processing.
- [ ] Produce structured evidence and explicit not-evaluated states.
- [ ] Add adversarial fixtures for prompt injection, policy tampering, malformed diffs, and oversized input.

## G2 — Advisory AI review
- [ ] Provider-neutral model interface.
- [ ] Local/open model path where practical; no paid API requirement.
- [ ] Prompt-injection-resistant evidence packaging.
- [ ] AI findings labeled advisory and independently testable.
- [ ] Measure precision, false positives, false negatives, latency, and cost.

## G3 — Controlled coding agent
- [ ] Isolated disposable workspace.
- [ ] Explicit task and file scope.
- [ ] Allowlisted commands and resource limits.
- [ ] No production credentials in the workspace.
- [ ] Bounded repair attempts and complete action logs.
- [ ] Human approval before push or PR creation.

## G4 — Multi-agent development partner
- [ ] Separate implementation, test, security, and documentation roles.
- [ ] Independent review and conflict resolution.
- [ ] Cross-repository context adapters for Syntra projects.
- [ ] Persistent, inspectable project memory with user-controlled retention.

## G5 — Reusable developer platform
- [ ] Stable interfaces and versioned integrations.
- [ ] External repository pilots and documented outcomes.
- [ ] Operational hardening and independent security review before production claims.
