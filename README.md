# Syntra Guardian

**An open-source, model-agnostic development review and governance tool for the Syntra ecosystem.**

Syntra Guardian is being built to inspect, review, plan, implement, test, and explain software changes under explicit human-defined constraints. It supports SyntraLang, Syntra Kernel, Syntra OS, and external repositories without requiring those projects to depend on Guardian.

## Current implementation

**Current state on `main`: bounded, read-only deterministic pull-request review; merged G2-P1 host trust-config parsing and exact-base Git-object loading library components; a tested schema-v2 report model; and GitHub App authentication code. The default CLI still emits schema v1 and evaluates compiled-in rules only—it does not yet connect the G2-P1 loader to target-policy evaluation. G3.0–G3.2 implementation slices are merged; G3.3 is closed as a bounded evaluation-characterization milestone with explicit deferred gaps; G3.4 documentation and release review remain in progress.**

The guardian CLI retrieves GitHub pull-request metadata and changed-file patches, then runs bounded deterministic checks. It does not execute pull-request code, write to GitHub, approve reviews, or merge pull requests.

Example:

    cargo run --locked -- review gd2bk1ng/syntra_lang 14

### GitHub App authentication

The dedicated Syntra Guardian GitHub App can authenticate as an installation using a short-lived installation token. Configure all three variables to enable it:

- SYNTRA_GITHUB_APP_CLIENT_ID: the GitHub App Client ID.
- SYNTRA_GITHUB_APP_INSTALLATION_ID: the installation ID for the account where the App is installed.
- SYNTRA_GITHUB_APP_PRIVATE_KEY_PATH: path to the locally stored PEM private key.

The private key must be a regular, non-symlink file with restrictive permissions. On Unix, group and other permissions must be disabled; use chmod 600. The key contents must never be placed in environment variables, command-line arguments, repository files, logs, or chat.

Guardian signs an RS256 App JWT with a lifetime below GitHub's ten-minute maximum and exchanges it for an installation token. On `main`, it requests only `pull_requests: read` for the single repository being reviewed; Metadata remains GitHub's baseline read-only repository permission. The open, unmerged G2-P2 PR stack also requests `contents: read` for exact Git commit/tree/blob retrieval and validates that `metadata`, `contents`, and `pull_requests` are all read-only. Those expanded permissions are not part of the current `main` CLI. The staged trusted-policy mode requires that scoped App token and does not fall back to `GITHUB_TOKEN`. The token is held in process memory only. GitHub App authentication fails closed when only some configuration variables are present.

If App authentication is not configured, public repositories remain accessible anonymously. The legacy GITHUB_TOKEN may still be used as an operator-managed, read-only fallback. Do not use a write-capable token.

## Review limits

The output is JSON and includes pull-request base/head commit identifiers, changed-file coverage, deterministic checks and evidence-backed findings, and explicit limitations when patches or metadata are unavailable.

Current checks are conservative heuristics, not a full Rust semantic analyzer, YAML parser, SAST engine, or security certification. Findings require human review.

## Security boundaries

- PR contents are untrusted data and are never executed.
- The CLI performs GitHub GET requests for review data; App authentication additionally performs the required token-exchange POST.
- The installation token is restricted to the repository under review and the read permissions required by the current inspector.
- No GitHub comments, reviews, approvals, merges, pushes, or repository-setting changes are performed.
- No PR can provide its own approval policy.
- On `main`, the default CLI does not apply a separately versioned target-policy file. The merged G2-P1 parser and exact-base loader are library components; the open G2-P2 PR stack wires them into explicit policy-backed CLI evaluation but remains unmerged. Guardian does not publish GitHub reviews.
- Human maintainers retain approval and merge authority.

## Development

    cargo fmt --all -- --check
    cargo check --all-targets --locked
    cargo test --all-targets --locked
    cargo clippy --all-targets --all-features -- -D warnings

See Architecture, Security Model, and Roadmap in the docs directory.
