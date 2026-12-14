# Changelog

All notable changes to Syntra Guardian will be documented here.

## Unreleased

### Documentation

- Add source installation, upgrade, and removal guidance, including the trusted-base prerequisites and current platform/release limitations.
- Align crate package metadata with the currently implemented read-only pull-request review capability.
- Clarify the README's opening description so it reflects the shipped bounded, read-only pull-request reviewer rather than future agent capabilities.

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
