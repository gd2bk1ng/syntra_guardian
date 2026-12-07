# G2 — Trusted-Base Policy Loading: Design and Implementation Plan

**Status:** Design in progress; implementation not yet authorized by this document.
**Baseline:** `main` at `3b44c747ccfee65e517423e024351dccbae59e4e`.
**Scope:** Establish a verifiable, fail-closed source for repository policy at the pull request's actual base commit. Preserve Guardian's compiled-in security invariants and read-only behavior.

## 1. Current verified state

- `src/lib.rs` defines `PolicyOrigin`, `PolicyProvenance`, and provenance-shape validation. These are data types and validation helpers only; they do not retrieve policy or establish trust.
- `src/main.rs` obtains `base.sha` from the GitHub pull-request response and passes it into `PullRequestSnapshot`. It does not currently fetch a policy file or verify a trusted base.
- `src/review.rs` evaluates compiled-in deterministic rules. The report identifies this source as `Guardian compiled-in deterministic rules`.
- `docs/POLICY_MODEL.md` distinguishes Guardian's own trust policy from target-repository policy. A target repository's policy must never weaken Guardian's global security boundary.
- The CLI currently emits schema v1. Schema-v2 report structures include richer policy provenance fields, but the CLI has not migrated to v2.
- The existing GitHub client disables redirects, bounds response bodies, and uses read-only PR permissions. Any new GitHub API access must preserve those controls.

## 2. Security distinction — two policy domains

These domains must remain separate:

1. **Guardian security invariants:** Rules governing Guardian's own authority, credential handling, untrusted-input treatment, network behavior, and prohibited actions. These remain compiled into the trusted Guardian program for this milestone. A repository policy file must never override or weaken them.
2. **Target-repository review policy:** Project-specific review expectations (for example, protected paths, required checks, architecture constraints, or dependency rules). This is the candidate for loading from the PR's base commit.

Do not call target-repository policy the source of Guardian's global security policy. Do not allow a PR's proposed head revision to supply policy for its own evaluation.

## 3. Trust establishment requirements

A PR's `base.sha` is the correct immutable revision selector, but its presence or valid hexadecimal shape alone does not prove that the base is trusted.

Before policy is used, the host adapter must establish all of the following:

- The canonical repository identity being reviewed matches the repository identity returned by GitHub for the PR.
- The base commit identifier is well-formed and is the exact base SHA returned by the PR metadata response.
- The base ref is within an explicit host-controlled trust configuration. Do not infer trust solely from a branch name supplied by the PR response.
- The policy bytes are fetched from that exact immutable base commit, never from the PR head, a moving default branch, a tag that can move, or an unqualified contents URL.
- The fetched Git object is a regular file at the exact configured repository path. Reject symlinks, submodules, unexpected object types, path ambiguity, and any mismatch between the selected tree entry and fetched blob.
- The policy content hash is computed over the exact bounded bytes that are parsed and evaluated.
- Every required lookup, validation, and parsing step succeeds. Otherwise policy loading fails closed and no successful/complete review is emitted.

**Important trust-anchor question:** GitHub PR metadata does not prove that a base branch is protected. Do not claim branch protection has been verified unless Guardian has obtained and validated authoritative ruleset/branch-protection evidence with sufficient permissions. The initial design must specify whether the host trust anchor is an explicit local allowlist of repository IDs and base refs, or an independently verified GitHub ruleset. Do not silently substitute one for the other. If neither is available, trusted policy is unavailable and evaluation must fail closed.

## 4. Retrieval and parsing constraints

The implementation design must specify:

- An explicit, versioned policy path. Its default and any override mechanism must be host-controlled, not PR-controlled.
- Exact-commit retrieval using GitHub Git objects/tree data or an equivalently strong method that proves the file is a regular blob at the selected commit.
- Redirects disabled; existing request timeouts and response-size limits retained or tightened.
- A small fixed maximum policy byte size, checked before parsing.
- A strict, versioned data format with unknown fields rejected, bounded collections/strings, and no executable expressions or dynamic code.
- Duplicate-key behavior that cannot silently select a different policy value.
- Deterministic parsing and canonical rule ordering where relevant.
- SHA-256 content digest over the exact source bytes. Reuse an existing vetted digest primitive if appropriate; avoid adding a dependency without need.
- No caching in the first implementation. Cache identity, invalidation, and stale-policy behavior are separate design work.

Do not fetch or interpret policy from changed-file patches. Do not follow repository-provided URLs or references while resolving policy.

## 5. Failure behavior

The following conditions must block policy-backed evaluation rather than fall back silently:

- Missing policy file when policy is required.
- Untrusted or unconfigured repository/base ref.
- Missing, malformed, or inconsistent PR base metadata.
- Commit, tree, or blob lookup failure.
- Policy file absent, oversized, non-regular, symlinked, submodule-backed, or ambiguous.
- Blob identity or content hash mismatch.
- Invalid encoding, duplicate keys, unsupported schema version, unknown fields, or invalid rule values.
- Timeout, rate limit, permission denial, malformed GitHub response, redirect, or incomplete response.
- Any uncertainty about which revision or bytes were evaluated.

A failure report may describe the reason without disclosing credentials or remote response bodies. It must not present a clean review or mark policy-dependent checks as passed.

## 6. Report and compatibility requirements

- Preserve schema-v1 output semantics until an explicit CLI schema migration is separately designed and approved.
- Do not retrofit v2 provenance into a payload still labelled v1.
- For any report format that records policy provenance, include enough information to reproduce the source: repository identity, base ref, immutable commit SHA, configured policy path, Git blob identity, content hash, schema version, and verification state.
- Distinguish policy-source verification from branch-protection verification. One must not imply the other.
- Do not mark policy as verified merely because the SHA is syntactically valid or the file parsed successfully.
- Update baseline fixtures only through an explicitly reviewed compatibility decision.

## 7. Required adversarial tests

At minimum, test:

1. Policy fetched from the exact PR base SHA, not the head SHA or default branch.
2. A PR that modifies its policy file at head cannot influence its own evaluation.
3. Repository identity mismatch and unconfigured repository/base-ref rejection.
4. Base SHA/ref inconsistency and malformed identifiers.
5. Missing policy and missing GitHub object responses.
6. Tree entries for symlinks, submodules, directories, and ambiguous paths.
7. Blob SHA mismatch and content-hash mismatch.
8. Oversized, malformed, duplicate-key, unknown-field, and unsupported-version policy documents.
9. HTTP redirects, 401/403, 404, 429, 5xx, timeout, malformed JSON, and oversized responses.
10. No fallback to compiled-in rules presented as trusted repository policy after a required policy load fails.
11. Guardian security invariants cannot be weakened by any target-repository policy value.
12. Deterministic policy parsing, provenance, and report serialization.

Tests must use local deterministic fixtures/mock HTTP responses. Do not execute PR-controlled code or contact live GitHub as part of ordinary unit tests.

## 8. Implementation slices and gates

**G2-P0 — Design and trust-anchor decision**
- Resolve the host trust-anchor mechanism and policy path.
- Define the policy schema, supported rule surface, limits, provenance contract, and fail-closed report behavior.
- Review the GitHub retrieval strategy and threat model.
- No production code changes in this slice.

**G2-P1 — Bounded exact-revision loader**
- Implement the smallest read-only Git object retrieval path.
- Verify repository, base ref, commit, tree entry, blob, file type, size, and digest.
- Add deterministic unit and mock-HTTP adversarial tests.
- Keep the loader independent from rule evaluation.

**G2-P2 — Policy validation and evaluation integration**
- Parse the strict versioned policy into typed internal values.
- Keep Guardian invariants non-overridable.
- Make policy load/validation failure block policy-dependent evaluation.
- Preserve explicit provenance and incomplete/error states.

**G2-P3 — Documentation and release gate**
- Review the complete diff for trust-boundary, credential, network, and fallback behavior.
- Verify local formatting, check, tests, Clippy, and exact PR-head CI.
- Verify post-merge CI before marking the slice complete.
- Keep App installation/live authentication as a separate operational gate.

Each slice requires its own review and explicit maintainer approval before merge. A successful compile or passing mock test does not prove GitHub branch protection, production security, or live authenticated operation.

## 9. Explicitly out of scope

- GitHub App private-key generation, installation, or live authentication smoke tests.
- Changing repository permissions or branch-protection/ruleset configuration.
- GitHub comments, reviews, approvals, merges, pushes, or other write operations.
- AI assistance, repair, execution, caching, finding lifecycle, suppressions, or broad change-impact analysis.
- Schema-v2 CLI migration unless separately scoped and approved.
- Treating SyntraLang as a mandatory parser or runtime dependency.

## 10. Current decision and next action

The approved engineering objective is trusted-base policy loading. This document records the initial design constraints; it does not resolve the host trust-anchor choice or authorize implementation.

**Next action:** complete G2-P0 by comparing the explicit local trust-anchor option with GitHub ruleset/branch-protection verification, then present the selected trust model, policy path/schema proposal, and exact failure semantics for maintainer review. Only after that design gate is accepted should G2-P1 implementation begin.
