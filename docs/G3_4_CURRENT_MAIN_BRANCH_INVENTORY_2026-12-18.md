# G3.4 follow-up — current-main verification and branch inventory

**Date:** 2026-12-18  
**Repository:** `gd2bk1ng/syntra_guardian`  
**Main commit checked:** `e907ec2685c3751ff6e8f2eb016fd3edef240ab0`

## PR #89 post-merge verification

PR #89 (documentation correction for the GitHub App smoke-test configuration names) merged to `main` as `e907ec2685c3751ff6e8f2eb016fd3edef240ab0`. Its push-triggered workflows were independently read back after merge:

| Workflow | Run | Status |
|---|---:|---|
| Guardian CI | #475 | Success |
| CodeQL | #197 | Success |
| Third-party License Policy | #48 | Success |

All three runs completed successfully. This is post-merge workflow evidence for the exact commit above. PR #89 was documentation-only; it did not change Rust source or dependency manifests/lockfiles.

## Remote branch and pull-request inventory

A fresh GitHub read-back found 89 remote branch refs, including `main`, and 89 pull-request records. The current inventory reconciles as follows:

| Disposition | Branch refs | Notes |
|---|---:|---|
| Current `main` | 1 | Exact head recorded above. |
| Associated with at least one merged PR | 74 | Historical merged feature/documentation branches retained remotely. One branch was reused across PR #33 and #75. |
| Open draft PR heads | 10 | PRs #36–#45; all remain open/draft/unmerged and are not accepted for production use. |
| Closed, unmerged PR heads | 2 | PRs #59 and #72; their remote refs remain preserved. |
| Historical refs without a PR record | 2 | Legacy G2/archival refs; retained pending explicit intent/content review. |

### Divergent references requiring retention review

An isolated, temporary Git repository fetched the exact current `main` and the four historical non-open references below. No existing worktree was changed.

| Reference | PR state | Main-only commits | Branch-only commits | Disposition |
|---|---|---:|---:|---|
| `docs/g2-p2-mainline-status-reconciliation` | PR #59 closed, unmerged | 99 | 1 | Preserve; previously documented as superseded. |
| `docs/g3-4-control-reconciliation` | PR #72 closed, unmerged | 49 | 1 | Preserve; no deletion decision made. |
| `archive/g2-p2-sha256-app-permissions-pre-rebase` | No PR record | 217 | 66 | Preserve; divergent legacy history. |
| `g2/g2-p2-sha256-app-permissions-rebased` | No PR record | 217 | 51 | Preserve; divergent legacy history. |

The ten active Phase B branches remain exactly as represented by open draft PRs #36–#45. Their successful hosted checks are not technical acceptance or independent security review. No branch was deleted, rewritten, or rebased as part of this inventory. The two historical refs without a PR and the two closed/unmerged PR refs are not safe deletion candidates based on age, name, or CI status alone.

## Remaining G3.4 gates — unchanged

- Fresh App-authenticated SHA-256 trusted-mode smoke test on the exact current `main` commit remains blocked until the local GitHub App configuration is available. Never substitute GitHub CLI OAuth for the App identity or put credential material in chat.
- Independently labelled real-PR evaluation remains outstanding; the synthetic corpus and prior CLI observations do not establish production accuracy.
- Live GitHub pagination/page-fetch failure, malformed live payload, transport/timeout, rate-limit/reset, and operator recovery behavior remain unverified beyond the existing local mock-server tests and bounded fail-closed implementation.
- Named security ownership and evidence custody, independent review, SOC 2 operating evidence, and first-release SBOM/checksum/signing/provenance remain open. This is SOC 2 readiness work, not a compliance or certification claim.

This addendum records point-in-time repository observations only. It does not constitute a security audit, independent evaluation, release authorization, or SOC 2 assurance opinion.
