# Syntra Guardian

**An open-source, model-agnostic development review and governance tool for the Syntra ecosystem.**

Syntra Guardian is being built to inspect, review, plan, implement, test, and explain software changes under explicit human-defined constraints. It supports SyntraLang, Syntra Kernel, Syntra OS, and external repositories without requiring those projects to depend on Guardian.

## Current implementation

**Current state on `main`: bounded, read-only deterministic pull-request review; merged G2-P1 host trust-config parsing and exact-base Git-object loading; and G2-P2 explicit trusted-policy CLI/report/evaluation integration (merged 2026-12-13). The ordinary CLI invocation remains compiled-in-rule-only and emits schema v1. Trusted-policy mode is explicit: supply both `--trust-config PATH` and `--report-format v2`; that mode requires the scoped GitHub App installation token, loads policy from the PR's exact trusted base commit, evaluates it, and emits schema-v2 provenance. G3.0–G3.2 implementation slices are merged; G3.3 is closed as bounded evaluation characterization with explicit deferred gaps; G3.4 documentation and release review remain in progress. The two live SHA-256 smoke runs used the same dedicated fixture and do not establish broad compatibility or review quality.**

The guardian CLI retrieves GitHub pull-request metadata and changed-file patches, then runs bounded deterministic checks. It does not execute pull-request code, write to GitHub, approve reviews, or merge pull requests.

Example:

    cargo run --locked -- review gd2bk1ng/syntra_lang 14

For explicit host-trusted target-policy review, use an operator-controlled trust file outside the checkout:

    cargo run --locked -- review OWNER/REPOSITORY PR_NUMBER --trust-config /absolute/path/trust.toml --report-format v2

### GitHub App authentication

The dedicated Syntra Guardian GitHub App can authenticate as an installation using a short-lived installation token. Configure all three variables to enable it:

- SYNTRA_GITHUB_APP_CLIENT_ID: the GitHub App Client ID.
- SYNTRA_GITHUB_APP_INSTALLATION_ID: the installation ID for the account where the App is installed.
- SYNTRA_GITHUB_APP_PRIVATE_KEY_PATH: path to the locally stored PEM private key.

The private key must be a regular, non-symlink file with restrictive permissions. On Unix, group and other permissions must be disabled; use chmod 600. The key contents must never be placed in environment variables, command-line arguments, repository files, logs, or chat.

Guardian signs an RS256 App JWT with a lifetime below GitHub's ten-minute maximum and exchanges it for a short-lived installation token. The merged trusted-policy mode requests `contents: read` and `pull_requests: read` for the single repository being reviewed; Metadata remains GitHub's baseline read-only permission and may be omitted from the token response. A read-only repository-installation preflight verifies the configured installation ID, unsuspended state, and required permissions before token creation. Unexpected or write permissions are rejected. Trusted-policy mode requires the scoped App token and does not fall back to `GITHUB_TOKEN`; ordinary non-trusted review may still use anonymous public access or the operator-managed read-only fallback. The token is held in process memory only. GitHub App authentication fails closed when only some configuration variables are present.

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
- Without `--trust-config`, the default CLI evaluates compiled-in deterministic rules and does not apply a target-repository policy. With both `--trust-config PATH` and `--report-format v2`, the merged trusted-policy mode validates the host trust entry, fetches and verifies policy at the exact PR base commit, evaluates it, and records schema-v2 provenance. Policy mode fails closed and requires the scoped App token. The integration is merged in `main`; it does not verify GitHub branch protection/rulesets or publish GitHub reviews.
- Human maintainers retain approval and merge authority.

## Development

    cargo fmt --all -- --check
    cargo check --all-targets --locked
    cargo test --all-targets --locked
    cargo clippy --all-targets --all-features -- -D warnings

See Architecture, Security Model, and Roadmap in the docs directory.
