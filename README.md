# Syntra Guardian

**An open-source, model-agnostic AI development and governance agent for the Syntra ecosystem.**

Syntra Guardian is being built to inspect, review, plan, implement, test, and explain software changes under explicit human-defined constraints. It supports SyntraLang, Syntra Kernel, Syntra OS, and external repositories without requiring those projects to depend on Guardian.

## Current implementation

**G1 read-only review prototype — implementation in progress; local maintainer verification required.**

The `guardian` CLI can retrieve public GitHub pull-request metadata and changed-file patches, then run bounded deterministic checks. It does not execute pull-request code, write to GitHub, approve reviews, or merge pull requests.

Example:

```bash
cargo run --locked -- review gd2bk1ng/syntra_lang 14
```

For authenticated read-only API access and higher rate limits, set `GITHUB_TOKEN` to a token with only the repository contents/metadata and pull-request read permissions needed for the target repository. Do not use a write-capable token for this prototype.

The output is JSON and includes pull-request base/head commit identifiers, changed-file coverage, deterministic checks and evidence-backed findings, and explicit limitations when patches or metadata are unavailable.

Current checks are conservative heuristics, not a full Rust semantic analyzer, YAML parser, SAST engine, or security certification. Findings require human review.

## Security boundaries

- PR contents are untrusted data and are never executed.
- The CLI performs GET requests only.
- No GitHub credentials are required for public repositories; optional `GITHUB_TOKEN` is read-only.
- No PR can provide its own approval policy.
- This prototype does not yet load a separately versioned trusted policy file or publish GitHub reviews.
- Human maintainers retain approval and merge authority.

A future dedicated GitHub App will give Guardian a distinct contributor identity. It must be installed only on explicitly selected repositories with minimal permissions. This prototype does not create or impersonate that identity.

## Development

```bash
cargo fmt --all -- --check
cargo check --all-targets --locked
cargo test --all-targets --locked
cargo clippy --all-targets --all-features -- -D warnings
```

See [Architecture](docs/ARCHITECTURE.md), [Security Model](docs/SECURITY_MODEL.md), and [Roadmap](docs/ROADMAP.md).
