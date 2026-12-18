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

## Evidence limits and outstanding gates

- UI-only security settings are not independently exposed by the connected API read-back. The 2026-12-16 maintainer screenshots remain operator-confirmed; durable owner-visible preservation/export and scheduled alert triage remain outstanding.
- The approved no-automatic-retry/fail-closed GitHub API policy is not live recovery evidence. Live pagination/page-fetch failure, malformed live payloads, transport/timeouts, and actual rate-limit/reset behavior remain unverified.
- The current-main App-authenticated SHA-256 trusted-mode smoke test remains outstanding. The historical report is valid only for its recorded earlier runtime. At the 2026-12-18 check, the required App identifier and installation configuration were absent from the authorized shell environment. Do not substitute GitHub CLI OAuth identity or disclose credentials.
- Independently labelled real-PR evaluation remains outstanding. The open draft Phase B PR stack (#36–#45) has successful hosted checks but has not passed technical acceptance or independent review.
- Security response ownership and evidence custody remain unassigned. Independent review for High-severity exceptions is unavailable under the current single-maintainer arrangement. The zero-required-approval ruleset limitation, SOC 2 operating evidence, final branch disposition, and pre-release SBOM/checksum/signing/provenance remain open.
- The read-back does not establish SOC 2 compliance or certification.

## Handling

This file contains no credentials, private keys, personal machine identifiers, or local filesystem paths. Re-run the read-back on a future checkpoint and preserve each dated snapshot rather than overwriting historical evidence.
