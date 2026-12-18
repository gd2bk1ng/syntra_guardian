# GitHub Repository Hardening Baseline

**Status:** The `Protect main` ruleset was API-read-back verified on 2026-12-16, including the fifth required license-policy check. The maintainer also confirmed selected repository security features enabled in the GitHub UI on 2026-12-16; the connected read-only interface does not expose their feature flags or alert records for independent API verification. Secret-scanning alerts are operator-confirmed enabled from the 2026-12-16 GitHub Security overview screenshot; alert inventory/triage and evidence retention remain open. PR #80 remediated top-level cleartext error logging; the individual CodeQL alert closure state remains unverified pending alert-level confirmation.

This document separates observed GitHub configuration from settings that still require verification. Do not treat a checked-in document or Guardian policy report as proof that GitHub enforces these settings.

## 2026-12-18 API readback supplement

The authenticated GitHub API returned the following point-in-time results:

- Open secret-scanning alerts: **0**.
- Open Dependabot alerts: **0**.
- Open code-scanning alerts: **0**.
- Default GitHub Actions workflow token permissions: **read**.
- `can_approve_pull_request_reviews`: **false**.

These observations do not establish complete alert coverage, historical response performance, or the correctness of every workflow-level permission. UI-only feature flags listed below remain operator-confirmed from 2026-12-16 screenshots, not independent API read-back. Recheck alert inventories on the documented cadence and after security events. Response targets and exception constraints are approved internal policy in `docs/SECURITY_RESPONSE_POLICY.md` and `docs/SECURITY_EXCEPTION_PROCESS.md`. Their consistent operation is not yet evidenced; ownership, evidence custody, and independent review remain gaps.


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
- `Deny unapproved licenses and preserve attributions`

The Cargo dependency advisory audit is intentionally not a required PR check because its workflow is scheduled/Cargo-change-triggered rather than guaranteed on every PR. It remains monitored and must be remediated promptly.

The ruleset was re-fetched through the read-only GitHub API on 2026-12-16. The read-back verified the exact five context strings, `allowed_merge_methods: ["rebase"]`, strict freshness, thread resolution, active enforcement on `refs/heads/main`, and the empty bypass list. The ruleset still requires zero approving reviews; independent human review is not enforced. PR #71 previously demonstrated the freshness workflow: after `main` advanced, GitHub marked its branch as requiring an update; the branch was rebased and the required checks passed before it merged. No deliberate bypass or intentionally failing branch-protection test was performed.

## Repository security settings — operator confirmation and remaining verification

The maintainer confirmed in the GitHub UI on 2026-12-16 that these requested settings were enabled:

- Private vulnerability reporting.
- Dependency graph.
- Dependabot alerts.
- Dependabot security updates (enabled); grouped security updates (disabled, as shown in the 2026-12-16 Advanced Security screenshot).
- Push protection.
- Secret-scanning alerts (shown as Enabled in the Security overview).
- Code-scanning alerts (shown as Enabled; CodeQL advanced setup active).

The repository's `.github/dependabot.yml` was independently inspected: Cargo and GitHub Actions updates are scheduled weekly, with a maximum of five open update PRs per ecosystem. The connected read-only GitHub interface does not expose the selected security feature flags or alert records. The UI settings above are therefore operator-confirmed, not independent API read-back; retain dated screenshots or an owner-visible settings export as durable audit evidence. The Security overview screenshot explicitly showed Security policy, security advisories, private vulnerability reporting, Dependabot alerts, code-scanning alerts, and secret-scanning alerts as Enabled. The Advanced Security screenshot showed the dependency graph, Dependabot alerts/security updates, push protection, and CodeQL advanced setup enabled; AI scan features were off and were not requested as required controls.

Remaining verification and operations:

- Review the secret-scanning alert inventory and coverage; the maintainer-confirmed Security overview showed secret-scanning alerts Enabled on 2026-12-16.
- Review and triage Dependabot and CodeQL alerts; record severity, owner, disposition, and remediation evidence. PR #80 fixed the top-level cleartext error logging path; do not dismiss the original alert without verifying its resolved state against the merged main commit.
- Verify GitHub Actions default token permissions are read-only; inspect the workflow-level permission grants separately.
- Establish vulnerability response targets and an exception register.
- Actions pinned to immutable full commit SHAs; review update PRs before adoption.
- No unnecessary GitHub App repository access or write permissions.
- The public repository description intentionally expresses the long-term product vision. It may remain broader than today's shipped CLI; the README and Cargo package metadata are the authoritative descriptions of currently implemented behavior. Revisit the public description only if its wording becomes materially misleading or the product direction changes.

## Verification and change control

1. **Ruleset UI configuration:** updated by the maintainer before the 2026-12-16 API read-back.
2. **Ruleset API read-back:** completed on 2026-12-16; exact values and timestamp are recorded above.
3. **Operational evidence:** PR #71 was flagged as behind when `main` advanced, then rebased and successfully passed its required checks. Review-thread resolution was required and the relevant PR #70 review thread was resolved before merge. A deliberately failing check, bypass attempt, or unresolved-thread negative test was not performed.
4. **Other repository security settings:** selected toggles are operator-confirmed as listed above, but are not independently API-read-back. Retain a dated screenshot/export, inspect and triage secret-scanning, Dependabot, and CodeQL alerts, and verify Actions default token permissions before treating the related operating controls as fully evidenced.
5. Never claim enforcement based only on this document, a local config, or policy provenance fields.
6. Re-audit after GitHub plan changes, workflow renames, new merge methods, new maintainers, or security-setting changes.

The connected GitHub interface can read the ruleset but does not expose a ruleset-write operation or the security feature/alert data needed for independent read-back. The maintainer applied the ruleset and security-setting changes manually through the GitHub UI; ruleset values were then verified by API read-back, while the selected security toggles remain operator-confirmed pending durable UI evidence. No API or permission boundary was bypassed.
