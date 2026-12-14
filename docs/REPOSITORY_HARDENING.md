# GitHub Repository Hardening Baseline

**Status:** The active `Protect main` ruleset was updated by the maintainer and read back successfully on 2026-12-14. Separate repository-level security settings listed below remain unverified.

This document records the observed GitHub configuration. Do not treat a checked-in document or Guardian policy report as proof that GitHub enforces settings; the ruleset values below were verified by reading the saved GitHub ruleset itself.

## Observed active ruleset

Repository: gd2bk1ng/syntra_guardian
Ruleset: Protect main (28842501)
Target: refs/heads/main
Enforcement: active
Bypass actors: none; current bypass mode is never.

The saved ruleset was re-fetched after the maintainer's update. Its verified rules are:

- Block branch deletion.
- Block non-fast-forward updates/force pushes.
- Require pull requests.
- Require linear history.
- Require all review conversations to be resolved before merging.
- Required approvals: 0 (the current single-maintainer model does not require a second human reviewer).
- Strict/up-to-date status checks: enabled.
- Allowed merge methods: rebase only.
- Bypass actors: none; bypass mode is `never`.
- Required status checks (exact contexts):
  - `Format, check, test, clippy`
  - `Rust 1.88 MSRV`
  - `CodeQL (rust)`
  - `CodeQL (actions)`

## Verified ruleset baseline

The saved values match the intended configuration:

| Rule | Required configuration |
|---|---|
| Target | refs/heads/main |
| Enforcement | Active |
| Bypass | No bypass actors |
| Deletion | Block |
| Non-fast-forward | Block |
| Pull request | Require |
| Required approvals | 0 while the repository has one maintainer; revisit when an independent maintainer exists |
| Stale approvals | Not enabled; no approvals are currently required |
| Review-thread resolution | Required |
| Linear history | Required |
| Allowed merge methods | Rebase only |
| Required checks must be up to date | Strict/up-to-date requirement enabled |

The exact required status-check contexts are:

- Format, check, test, clippy
- Rust 1.88 MSRV
- CodeQL (rust)
- CodeQL (actions)

Do not make Cargo dependency advisory audit mandatory on every PR while its workflow is scheduled/Cargo-change-triggered rather than guaranteed on every PR. Continue to monitor its result and remediate advisories promptly.

Do not require CODEOWNERS approval until a maintained CODEOWNERS file and independent reviewers exist. Do not require signed commits until signing is configured, recovery-tested, and documented.

## Other repository security settings to verify

These are separate from the branch ruleset:

- Secret scanning and push protection enabled where available for the repository's plan/visibility.
- Private vulnerability reporting enabled.
- Dependency graph and Dependabot alerts enabled.
- Dependabot security updates enabled.
- Code scanning alerts reviewed and triaged.
- GitHub Actions default token permission set to read-only; individual workflows grant only required permissions.
- Actions pinned to immutable full commit SHAs; review update PRs before adoption.
- No unnecessary GitHub App repository access or write permissions.
- The public repository description intentionally expresses the long-term product vision. It may remain broader than today's shipped CLI; the README and Cargo package metadata are the authoritative descriptions of currently implemented behavior. Revisit the public description only if its wording becomes materially misleading or the product direction changes.

## Verification and change control

- Ruleset ID `28842501` was read back after the maintainer saved the changes on 2026-12-14. The returned configuration confirmed all values in the verified baseline above, including exact status-check names, strict branch freshness, rebase-only merging, review-thread resolution, zero bypass actors, and zero required approvals.
- The exact-head branch CI and post-merge main workflows for the maintenance sequence completed successfully. This provides evidence that the named checks run, but it does not replace re-auditing the ruleset after GitHub configuration changes.
- The separate repository security settings below have not been verified through the current connector and must not be marked enabled by assumption.
- Never claim enforcement based only on this document, a local config, or policy provenance fields.
- Re-audit after GitHub plan changes, workflow renames, new merge methods, new maintainers, or security-setting changes.

Ruleset writes were performed by the maintainer through the GitHub UI; the connected GitHub interface used for this audit supports ruleset read-back but not ruleset writes. No API or permission boundary was bypassed.
