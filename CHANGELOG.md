# Changelog

All notable changes to Syntra Guardian will be documented here.

## Unreleased

### Documentation

- Record the SyntraKey candidate's verified physical Firefox/YubiKey acceptance, exact-head CI state, provider-license blocker, durable-store limits, and current development/test host profiles without describing the work as shipped.
- Map the wider open SyntraKey PR ancestry, parallel branches, and stale parent snapshots so no green downstream branch is mistaken for an independently mergeable stack.
- Record the separate provider candidate findings for `webauthn_rp`, `webauthn-rs`, and `structured-webauthn`, including their distinct security, license, MSRV, NOTICE, and algorithm-policy gates.
- Reproduce the exact-lock RustSec audit for `webauthn_rp 0.3.0` and block the currently resolved candidate on three advisories (RUSTSEC-2026-0387, RUSTSEC-2026-0620, RUSTSEC-2023-0071); no advisories are waived.
- Record the separate positive exact-lock audit/SPDX results and ES256-only adapter control for `structured-webauthn 0.1.1`, while retaining its Rust 1.99, signed-ceremony, and physical-browser adoption gates.
- Add passing isolated W3C ES256 registration and signed-authentication fixtures for the structured provider, including unsupported-algorithm/origin/signature/UV/challenge rejection and signature-counter rollback tests; exact 122-dependency candidate audit and all CI/CodeQL checks pass.
- Add packed ES256 self-attestation registration coverage using the public W3C P-256 test vector; the complete exact-head provider, Guardian MSRV, license, RustSec, SPDX, and CodeQL checks pass.
- Add negative authentication tests for incorrect RP-ID hash and missing User Presence; the current provider head passes both Rust toolchains, exact-lock RustSec/SPDX/license checks, and CodeQL.

- Add source installation, upgrade, and removal guidance, including the trusted-base prerequisites and current platform/release limitations.
- Align crate package metadata with the currently implemented read-only pull-request review capability.
- Clarify the README's opening description so it reflects the shipped bounded, read-only pull-request reviewer rather than future agent capabilities.

### Changed

- Update the locked `libc` dependency from 0.2.191 to 0.2.192 (PR #160; merged at `7b1da563e982882f03ad2336f3199bb7a287757d`).

### Added

- Add bounded, deterministic pull-request review with capped file pagination, retained-patch byte limits, explicit input-coverage reporting, and incomplete-input handling.
- Add schema-v2 reports with versioned rules, stable finding identities, structured evidence, bounded excerpts, and report-completeness indicators.
- Add explicit CLI opt-in via --report-format v2, while preserving schema-v1 output for the legacy invocation.
- Add optional trusted-base policy evaluation via --trust-config PATH --report-format v2. The host-controlled trust configuration selects eligible repositories; policy content is retrieved from and verified against the pull request's exact base commit.
- Add GitHub App installation authentication for trusted-base mode, including repository-scoped installation tokens, explicit installation-state checks, and required read-only contents and pull_requests permissions.

### Security and compatibility

- Keep pull-request content untrusted and never execute it; keep Guardian's GitHub review behavior read-only, with no comments, approvals, review submissions, pushes, or merges.
- Preserve the checked-in schema-v1 regression fixture and schema-v1 default. Schema v2 remains explicit opt-in.
- Fail closed when trusted-base configuration, installation authorization, base-revision identity, or required policy evidence cannot be verified.
- Keep findings advisory; successful policy verification does not establish branch-protection or ruleset enforcement.
