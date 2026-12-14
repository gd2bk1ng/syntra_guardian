# GitHub Repository Hardening Baseline

**Status:** The `Protect main` ruleset is configured and API-read-back verified. Other repository-level security settings listed below remain unverified. Last ruleset read-back: 2026-12-14 00:42 -05:00.

This document separates observed GitHub configuration from settings that still require verification. Do not treat a checked-in document or Guardian policy report as proof that GitHub enforces these settings.

## Observed active ruleset — verified

Repository: `gd2bk1ng/syntra_guardian`

Ruleset: `Protect main` (`28842501`)

Target: `refs/heads/main` only

Enforcement: `active`

Bypass actors: none

Current user's bypass mode: `never`

The saved API configuration contains:

- Block branch deletion.
- Block non-fast-forward updates (force pushes).
- Require a pull request before merging.
- Require linear history.
- Require all review conversations to be resolved.
- Required approvals: `0` (appropriate for the current single-maintainer arrangement; revisit when an independent maintainer exists).
- Dismiss stale approvals on push: `false` (no approvals are required today).
- Code-owner review and most-recent-push approval: disabled.
- Additional approval for unattributed Copilot pull requests: enabled; with zero required approvals, this does not create a normal approval requirement.
- Allowed merge methods: `rebase` only.
- Require branches to be up to date: enabled (`strict_required_status_checks_policy: true`).
- Do not require status checks on branch creation: disabled.

The exact required status-check contexts, all selected from GitHub's check suggestions, are:

- `Format, check, test, clippy`
- `Rust 1.88 MSRV`
- `CodeQL (rust)`
- `CodeQL (actions)`

The Cargo dependency advisory audit is intentionally not a required PR check because its workflow is scheduled/Cargo-change-triggered rather than guaranteed on every PR. It remains monitored and must be remediated promptly.

The ruleset was re-fetched after the UI changes. The read-back verified the exact four context strings, `allowed_merge_methods: ["rebase"]`, strict freshness, thread resolution, active enforcement, the target branch, and the empty bypass list. PR #71 also demonstrated the freshness workflow: after `main` advanced, GitHub marked its branch as requiring an update; the branch was rebased and the required checks passed before it merged. No deliberate bypass or intentionally failing branch-protection test was performed.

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

1. **Ruleset UI configuration:** completed by the maintainer on 2026-12-14.
2. **Ruleset API read-back:** completed; exact values and timestamp are recorded above.
3. **Operational evidence:** PR #71 was flagged as behind when `main` advanced, then rebased and successfully passed its required checks. Review-thread resolution was required and the relevant PR #70 review thread was resolved before merge. A deliberately failing check, bypass attempt, or unresolved-thread negative test was not performed.
4. **Other repository security settings:** still unverified. Inspect secret scanning/push protection, private vulnerability reporting, dependency graph/Dependabot alerts, code-scanning alert triage, and Actions default token permissions in the GitHub UI; record the exact observed values and date before marking them complete.
5. Never claim enforcement based only on this document, a local config, or policy provenance fields.
6. Re-audit after GitHub plan changes, workflow renames, new merge methods, new maintainers, or security-setting changes.

The connected GitHub interface can read the ruleset but does not expose a ruleset-write operation. The ruleset changes were therefore applied manually through the GitHub UI and then verified by API read-back. No API or permission boundary was bypassed. Repository-level security settings remain a separate manual verification checkpoint.
