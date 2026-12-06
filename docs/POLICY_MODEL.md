# Policy Model

## Two separate policy domains

**Guardian's own trust policy** defines how Guardian is allowed to inspect repositories and what it must never do. It must be loaded from a trusted revision or separately protected source. A PR cannot redefine this policy for its own evaluation.

**Target repository policy** describes project-specific expectations, such as protected paths, required tests, API stability, dependency rules, or architecture constraints. Its trusted source and precedence must be explicit. A target repository must not be able to weaken Guardian's global security boundary.

## Evaluation requirements

- Deterministic rules should have stable identifiers and documented scope.
- Every rule returns passed, failed, or not evaluated.
- Findings include evidence and limitations.
- Missing or untrusted policy is a blocking evaluation error.
- Policy changes require human review and protected merge.
- A rule may recommend a control, but must not claim host enforcement without evidence.

## SyntraLang integration

A future adapter may translate verified SyntraLang policy contracts into Guardian's internal policy representation. Keep the integration versioned and optional until SyntraLang's public contract is stable. Guardian must remain usable without SyntraLang installed.

The schema-v2 report model records policy source kind, optional revision and content hash, and a verification flag. The current evaluation corpus supplies `CompiledIn`, no revision/hash, and `verified: false`. This accurately describes the current implementation; it is not a trusted-base policy loader and does not prove repository policy provenance.

The CLI's current output remains schema v1. Schema-v2 construction is exercised by the corpus and resource benchmark; do not imply that the CLI has migrated its default output to v2.

The initial Rust types only represent policy provenance and report status. They do not load Git history, verify branch protection, or enforce authorization.
