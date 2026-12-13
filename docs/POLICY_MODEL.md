# Policy Model

## Two separate policy domains

**Guardian's own trust policy** defines how Guardian is allowed to inspect repositories and what it must never do. It must be loaded from a trusted revision or separately protected source. A PR cannot redefine this policy for its own evaluation.

**Target repository policy** describes project-specific expectations, such as protected paths, required tests, API stability, dependency rules, or architecture constraints. Its trusted source and precedence must be explicit. A target repository must not be able to weaken Guardian's global security boundary.

## Current implementation status

`main` includes strict host trust-config parsing (`policy.rs`), exact-base Git commit/tree/blob retrieval (`policy_loader.rs`), and the G2-P2 CLI/report/evaluation integration. Supplying both `--trust-config PATH` and `--report-format v2` opts into trusted-base policy mode: Guardian binds retrieval to the host trust entry, target repository identity, and exact PR base revision; verifies the policy Git object and content; parses the policy; and evaluates its requirements, including the exact-path `GDN-POLICY-001` check. The mode requires the scoped read-only GitHub App installation token and fails closed if required policy cannot be verified. The legacy invocation without these flags remains schema v1 and compiled-in-rule only. The implementation merged through PRs #55–#58; it is merged code, not a claim of a tagged release or broad operational certification.

Neither the loader nor the report model establishes GitHub branch protection/ruleset status or enforces host authorization.

## Evaluation requirements

- Deterministic rules should have stable identifiers and documented scope.
- Every rule returns passed, failed, or not evaluated.
- Findings include evidence and limitations.
- In explicit policy-backed mode, missing or untrusted required policy is a blocking evaluation error; it must never silently fall back to compiled-in-only evaluation.
- Policy changes require human review and protected merge.
- A rule may recommend a control, but must not claim host enforcement without evidence.

## SyntraLang integration

A future adapter may translate verified SyntraLang policy contracts into Guardian's internal policy representation. Keep the integration versioned and optional until SyntraLang's public contract is stable. Guardian must remain usable without SyntraLang installed.

The schema-v2 report model records policy source kind, optional revision and content hash, and a verification flag. The current evaluation corpus supplies `CompiledIn`, no revision/hash, and `verified: false`. This accurately describes the current implementation; it is not a trusted-base policy loader and does not prove repository policy provenance.

The legacy/default CLI output remains schema v1. Explicit trusted-base mode emits schema v2 when both required flags are supplied. This is an opt-in mode; do not imply that every CLI invocation has migrated to v2.

The schema-v2 report types do not themselves load policy or establish trust. The merged `policy_loader` module retrieves and verifies the policy blob from the exact base commit, while `policy.rs` parses the host trust configuration and target-policy bytes. In `main`, the explicit trusted-base CLI mode invokes these components; the legacy/default CLI intentionally does not load or apply target policy. Neither the loader nor the report model verifies GitHub branch protection/rulesets or enforces host authorization.
