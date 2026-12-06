# Roadmap

A stage is complete only after implementation, adversarial tests, documentation, and verification support the claim.

## G0 — Repository foundation
- [x] Establish public repository and project intent.
- [x] Document architecture, security, threat model, and policy model.
- [x] Add policy-provenance/report types and trust-boundary tests.
- [x] Verify local formatting, compilation, tests, and Clippy on the maintainer's constrained hardware.
- [x] Verify hosted CI on the foundation branch.
- [ ] Review initial repository settings and branch protections.

## G1 — Read-only PR Guardian
- [x] Add a bounded, read-only GitHub REST client for public pull requests.
- [x] Add deterministic checks for workflow changes, dependency manifests, likely missing tests, and potential public Rust API additions.
- [x] Produce machine-readable reports with evidence and explicit incomplete states.
- [x] Add adversarial unit tests for missing patches and malformed metadata.
- [ ] Run Guardian against a real SyntraLang pull request and inspect false positives.
- [ ] Add trusted, versioned policy configuration with independently verified provenance.
- [ ] Add a dedicated GitHub App identity and least-privilege installation.
- [ ] Publish review comments only after explicit maintainer configuration and authorization.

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
