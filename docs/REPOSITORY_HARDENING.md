# GitHub Repository Hardening Baseline

**Status:** Desired configuration documented; repository settings have not yet been changed. Last read-only verification: 2026-12-14.

This document separates observed GitHub configuration from the intended baseline. Do not treat a checked-in document or Guardian policy report as proof that GitHub enforces these settings.

## Observed active ruleset

Repository: gd2bk1ng/syntra_guardian
Ruleset: Protect main (28842501)
Target: refs/heads/main
Enforcement: active
Bypass actors: none; current bypass mode is never.

The last observed rules were:

- Block branch deletion.
- Block non-fast-forward updates.
- Require pull requests.
- Require linear history.
- Required status check: Format, check, test, clippy.
- Required approvals: 0.
- Strict/up-to-date status checks: disabled.
- Required review-thread resolution: disabled.
- Merge methods: merge, squash, rebase.

## Intended ruleset configuration

Configure the Protect main ruleset as follows:

| Rule | Required configuration |
|---|---|
| Target | refs/heads/main |
| Enforcement | Active |
| Bypass | No bypass actors |
| Deletion | Block |
| Non-fast-forward | Block |
| Pull request | Require |
| Required approvals | 0 while the repository has one maintainer; revisit when an independent maintainer exists |
| Stale approvals | Dismiss on new commits if/when approvals are required |
| Review-thread resolution | Require all conversations resolved |
| Linear history | Require |
| Allowed merge methods | Rebase only, matching the repository's linear-history workflow |
| Required checks must be up to date | Enable strict/up-to-date requirement |

Select these exact required status-check contexts from the current workflows:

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

1. Apply the settings in GitHub repository Settings / Rules / Rulesets and Security.
2. Re-fetch the ruleset and security settings after saving; record the timestamp and exact values.
3. Use a disposable test branch/PR to verify required checks, branch freshness, thread resolution, and absence of bypass.
4. Never claim enforcement based only on this document, a local config, or policy provenance fields.
5. Re-audit after GitHub plan changes, workflow renames, new merge methods, new maintainers, or security-setting changes.

The current connected GitHub interface can read the ruleset but does not expose a ruleset-write or repository-description-write operation. The settings therefore remain a manual GitHub UI checkpoint until a supported authorized write path is available. No API or permission boundary should be bypassed to force these changes.
