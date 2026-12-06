# Contributing

Thank you for helping build Syntra Guardian.

## Current scope

The initial milestone is a read-only pull-request guardian. Contributions must preserve the distinction between:
- trusted Guardian implementation and policy sources;
- untrusted pull-request content;
- advisory findings and enforceable host controls;
- deterministic checks and model-generated suggestions.

Do not add code that executes pull-request content in a privileged workflow, exposes secrets to pull-request code, or lets a change redefine the rules used to approve itself.

## Development expectations

- Keep changes small, reviewable, and documented.
- Add tests for security boundaries and failure paths.
- Prefer deterministic, dependency-light implementations.
- Do not introduce paid API or hosted-service requirements.
- Do not claim a control is enforced unless the trusted host actually enforces it.
- Preserve explicit human approval for publishing changes and merging pull requests.

Build and test commands:
- cargo fmt --all -- --check
- cargo check --all-targets --locked
- cargo test --all-targets --locked
- cargo clippy --all-targets --all-features -- -D warnings

This repository is an early bootstrap scaffold, not a production release.
