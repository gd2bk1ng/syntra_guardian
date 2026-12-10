# Policy Model

## Two separate policy domains

**Guardian's own trust policy** defines how Guardian is allowed to inspect repositories and what it must never do. It must be loaded from a trusted revision or separately protected source. A PR cannot redefine this policy for its own evaluation.

**Target repository policy** describes project-specific expectations, such as protected paths, required tests, API stability, dependency rules, or architecture constraints. Its trusted source and precedence must be explicit. A target repository must not be able to weaken Guardian's global security boundary.

## Current implementation status

The merged `main` branch includes strict host trust-config parsing (`policy.rs`) and exact-base Git commit/tree/blob retrieval (`policy_loader.rs`) as library components. The loader returns a verified source object bound to the repository identity and exact base revision; it does not authenticate GitHub itself. The default `main` CLI does not invoke these components or evaluate a target-repository policy. The open, unmerged G2-P2 PR stack wires verified source retrieval into explicit schema-v2 CLI policy evaluation, including the exact-path `GDN-POLICY-001` check. Do not describe that integration as released until it is merged and verified.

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

The schema-v2 report types do not themselves load policy or establish trust. The separate merged `policy_loader` module retrieves and verifies the policy blob from the exact base commit, while `policy.rs` parses the host trust configuration and target-policy bytes. In `main`, these remain library components: the default CLI does not call them or apply the target policy. The open G2-P2 PR stack wires the verified source into explicit schema-v2 CLI policy evaluation, but is not released until merged. Neither the loader nor the report model verifies GitHub branch protection/rulesets or enforces host authorization.
