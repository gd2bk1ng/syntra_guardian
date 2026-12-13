# Policy Model

## Two separate policy domains

**Guardian's own trust policy** defines how Guardian is allowed to inspect repositories and what it must never do. It must be loaded from a trusted revision or separately protected source. A PR cannot redefine this policy for its own evaluation.

**Target repository policy** describes project-specific expectations, such as protected paths, required tests, API stability, dependency rules, or architecture constraints. Its trusted source and precedence must be explicit. A target repository must not be able to weaken Guardian's global security boundary.

## Current implementation status

The merged `main` branch includes strict host trust-config parsing (`policy.rs`), exact-base Git commit/tree/blob retrieval (`policy_loader.rs`), and the G2-P2 explicit trusted-policy CLI integration. The loader returns a verified source object bound to the repository identity and exact base revision; GitHub App authentication is handled by the host adapter. With both `--trust-config PATH` and `--report-format v2`, the CLI invokes verified source retrieval, parses and evaluates the target policy, and emits schema-v2 provenance including the exact-path `GDN-POLICY-001` check. Without those explicit flags, the default CLI remains compiled-in-rule-only and does not evaluate a target-repository policy. Branch protection/ruleset enforcement is not verified by the trust loader.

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

The CLI's current output remains schema v1. Schema-v2 construction is exercised by the corpus and resource benchmark; do not imply that the CLI has migrated its default output to v2.

The schema-v2 report types do not themselves load policy or establish trust. The merged `policy_loader` module retrieves and verifies the policy blob from the exact base commit, while `policy.rs` parses the host trust configuration and target-policy bytes. The explicit trusted-policy CLI mode connects those components when both required flags are supplied; the ordinary CLI mode remains compiled-in-rule-only. Neither the loader nor the report model verifies GitHub branch protection/rulesets or replaces host authorization.
