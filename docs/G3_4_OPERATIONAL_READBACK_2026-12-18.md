# G3.4 Operational Readback — 2026-12-18

## Scope and checkpoint

- Repository: `gd2bk1ng/syntra_guardian`.
- Branch: `main`.
- Exact commit: `f8a24477d3ebadcdfbe7113c6d822d79b3b9bc36`.
- Purpose: retain a dated, bounded read-back of selected GitHub repository controls and current-main CI. This is evidence of observations at one point in time, not a security certification or an operating-effectiveness assertion.

## Merge and CI evidence

- PR #85, `docs(api): propose fail-closed rate-limit policy`, merged by rebase as `24cdfa034123ab7a9c48126131c4d11398a9081f`.
- PR #86, `docs(api): record approved fail-closed policy`, merged as `f8a24477d3ebadcdfbe7113c6d822d79b3b9bc36`.
- Current-main push workflows completed successfully: Guardian CI run `50407762555`; Third-party License Policy run `50407762605`; CodeQL run `50407762639`, including Rust and Actions analysis.
- An isolated local diff from the previously verified source baseline `a2622865fdb56a6eda9d36a6aedcd12185c4337c` to this checkpoint contained documentation paths only. No `src/`, `Cargo.toml`, or `Cargo.lock` changes were present. The prior local formatting, locked check, 184-test, and strict Clippy evidence therefore remains applicable to the unchanged Rust/dependency tree. No redundant Rust rebuild was run for documentation-only changes.

## GitHub API read-back

Authenticated read-back on 2026-12-18 returned:

| Control inventory | Observed result |
|---|---:|
| Open Dependabot alerts | 0 |
| Open code-scanning alerts | 0 |
| Open secret-scanning alerts | 0 |
| Default Actions workflow-token permissions | `read` |
| Actions token may approve pull-request reviews | `false` |

The alert counts describe only the open-alert state returned at the time of the query. They do not establish that detection is complete, that historical alerts were correctly dispositioned, or that security controls operated effectively over time. The workflow-permission read-back reports repository defaults; it does not prove that every workflow lacks an explicit permission override.

## Repository security settings and ruleset read-back

The authenticated repository-settings read-back on 2026-12-18 confirmed:

- Repository visibility is public and the owner is a user account. Secret scanning, secret-scanning push protection, and Dependabot security updates are enabled.
- GitHub documents baseline secret scanning as free for public repositories; the enabled baseline does not require a paid plan.
- Generic-pattern scanning is disabled. GitHub documents this feature as available only for organization-owned repositories on GitHub Team with GitHub Secret Protection; this user-owned Free repository is not eligible. No paid upgrade is recommended. Generic patterns would otherwise detect items such as private keys, database connection strings, and generic API keys.
- Secret-scanning validity checks are disabled. GitHub documents that validity checks may send a detected secret to its issuing service and test it against that service's API. They remain off to avoid adding external credential-validation traffic; the feature is also unavailable for this repository/plan.
- The active Protect main ruleset (ID 28842501) has zero bypass actors. It blocks branch deletion and non-fast-forward updates, requires linear history, pull requests, the five required status contexts, and review-thread resolution.
- Required status contexts are Format/check/test/clippy, Rust 1.88 MSRV, CodeQL (rust), CodeQL (actions), and Deny unapproved licenses and preserve attributions.
- The ruleset requires zero approving reviews and does not require code-owner review. Review-thread resolution is required. This is a documented single-maintainer limitation, not independent review.
- The repository default Actions workflow-token permission is read and the token cannot approve pull-request reviews. Repository defaults do not prove every workflow lacks an explicit permission override. The legacy branch-protection endpoint was unavailable; the active ruleset detail endpoint supplied the evidence above.

GitHub documentation: [public-repository secret scanning](https://docs.github.com/en/code-security/concepts/secret-security/secret-scanning), [generic-pattern eligibility](https://docs.github.com/en/code-security/how-tos/secure-your-secrets/detect-secret-leaks/enabling-secret-scanning-for-generic-patterns), [secret-scanning validity checks](https://docs.github.com/en/code-security/concepts/secret-security/validity-checks).

## Post-readback merge verification

- PR #87 merged the documentation readback as `6075707d0c144894308e0753f69bd7ee5bda6bc3`. Post-merge Guardian CI run `50410923438`, Third-party License Policy run `50410923442`, and CodeQL run `50410923389` all completed successfully.
- This post-readback merge changed documentation only; it did not change the Rust source or dependency tree.

## Evidence limits and outstanding gates

- UI-only security settings are not independently exposed by the connected API read-back. The 2026-12-16 maintainer screenshots remain operator-confirmed; durable owner-visible preservation/export and scheduled alert triage remain outstanding.
- The approved no-automatic-retry/fail-closed GitHub API policy is not live recovery evidence. Live pagination/page-fetch failure, malformed live payloads, transport/timeouts, and actual rate-limit/reset behavior remain unverified.
- The current-main App-authenticated SHA-256 trusted-mode smoke test remains outstanding. Two earlier controlled App-authenticated runs passed on 2026-12-12 and 2026-12-13 against the same fixture, but neither is a current-main run. At the 2026-12-18 check, SYNTRA_GITHUB_APP_CLIENT_ID, SYNTRA_GITHUB_APP_INSTALLATION_ID, and SYNTRA_GITHUB_APP_PRIVATE_KEY_PATH were absent from the authorized process environment. The Client ID and installation ID had previously been entered interactively and passed installation preflight/token creation, but are not persisted in the current environment. Do not substitute GitHub CLI OAuth identity or disclose credentials/private-key material.
- Independently labelled real-PR evaluation remains outstanding. The open draft Phase B PR stack (#36–#45) has successful hosted checks but has not passed technical acceptance or independent review.
- Security response ownership and evidence custody remain unassigned. Independent review for High-severity exceptions is unavailable under the current single-maintainer arrangement. The zero-required-approval ruleset limitation, SOC 2 operating evidence, final branch disposition, and pre-release SBOM/checksum/signing/provenance remain open.
- The read-back does not establish SOC 2 compliance or certification.

## Handling

This file contains no credentials, private keys, personal machine identifiers, or local filesystem paths. Re-run the read-back on a future checkpoint and preserve each dated snapshot rather than overwriting historical evidence.
