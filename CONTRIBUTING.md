# Contributing

Thank you for helping build Syntra Guardian.

## Current scope

Syntra Guardian is an early-stage Rust library and CLI for bounded, deterministic, read-only pull-request review. The legacy CLI invocation emits schema v1 and evaluates compiled-in rules. The explicit --report-format v2 option emits schema v2; adding --trust-config PATH (with schema v2) selects the separate host-verified trusted-base policy path.

Contributions must preserve the distinction between:
- trusted Guardian implementation and host-controlled trust configuration;
- untrusted pull-request metadata, patches, and repository-controlled files;
- advisory findings and controls enforced by the repository host;
- observed evidence, incomplete input, and conclusions that require evidence not available to the reviewer.

Do not add code that executes pull-request content, exposes credentials to pull-request code, lets a pull request supply or weaken its own approval policy, or performs repository writes under the guise of review. Guardian must not submit reviews, approvals, comments, pushes, or merges.

## Development expectations

- Keep changes small, reviewable, documented, and scoped to an explicit engineering objective.
- Add focused tests for security boundaries, resource limits, incomplete input, and failure paths.
- Preserve bounded resource use, deterministic behavior, and fail-closed handling of trust failures.
- Prefer dependency-light implementations and local/offline testability.
- Do not introduce paid API or hosted-service requirements.
- Do not claim that a host control, branch-protection rule, or ruleset is enforced unless the repository host actually confirms that enforcement.
- Preserve explicit human approval for publishing changes and merging pull requests.
- Treat security findings as advisory evidence that supports, but does not replace, human review and host-side controls.

Build and test commands:
- cargo fmt --all -- --check
- CARGO_BUILD_JOBS=2 cargo check --all-targets --locked
- CARGO_BUILD_JOBS=2 cargo test --all-targets --locked
- CARGO_BUILD_JOBS=2 cargo clippy --all-targets --all-features --locked -- -D warnings

The package declares Rust 1.88 as its minimum supported version. CI runs locked all-target check and test commands on Rust 1.88.0 as well as the configured stable toolchain. Keep the MSRV job passing when changing dependencies or language features.

This is an implemented early-stage prototype, not a production security product or substitute for independent review. See SECURITY.md for its current security posture and reporting guidance.
