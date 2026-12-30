# Syntra Guardian

**An open-source, local-first tool for bounded, deterministic, read-only GitHub pull-request review in the Syntra ecosystem.**

Syntra Guardian retrieves pull-request metadata and changed-file patches, applies deterministic checks, and produces structured reports with evidence and explicit input-coverage limitations. Its optional trusted-base mode verifies host-controlled policy against the pull request's exact base commit. It supports SyntraLang, Syntra Kernel, Syntra OS, and external repositories without requiring those projects to depend on Guardian.

## Current implementation

**Current state on `main`: bounded, read-only deterministic pull-request review; an explicit trusted-base policy mode using `--trust-config PATH --report-format v2`; host-controlled trust configuration and exact-base Git-object verification; fail-closed schema-v2 target-policy evaluation; and scoped GitHub App authentication. The legacy invocation without those flags intentionally remains schema v1 and evaluates compiled-in rules only. G2-P0/P1/P2 implementation and hardening are merged. G3.0–G3.2 implementation slices are merged; G3.3 is closed as bounded evaluation characterization with explicit deferred gaps; G3.4 documentation and release review remain in progress.**

The guardian CLI retrieves GitHub pull-request metadata and changed-file patches, then runs bounded deterministic checks. It does not execute pull-request code, write to GitHub, approve reviews, or merge pull requests.

Example of the legacy compiled-in-only invocation:

    cargo run --locked -- review gd2bk1ng/syntra_lang 14

To opt into trusted-base policy evaluation, supply both required flags:

    cargo run --locked -- review OWNER/REPOSITORY PR_NUMBER --trust-config PATH --report-format v2

This mode loads and verifies the target repository's policy from the pull request's exact base commit. It requires the host trust configuration and GitHub App installation authentication; it does not fall back to `GITHUB_TOKEN`.
### GitHub App authentication

The dedicated Syntra Guardian GitHub App can authenticate as an installation using a short-lived installation token. Configure all three variables to enable it:

- SYNTRA_GITHUB_APP_CLIENT_ID: the GitHub App Client ID.
- SYNTRA_GITHUB_APP_INSTALLATION_ID: the installation ID for the account where the App is installed.
- SYNTRA_GITHUB_APP_PRIVATE_KEY_PATH: path to the locally stored PEM private key.

The private key must be a regular, non-symlink file with restrictive permissions. On Unix, group and other permissions must be disabled; use chmod 600. The key contents must never be placed in environment variables, command-line arguments, repository files, logs, or chat.

Guardian signs an RS256 App JWT with a lifetime below GitHub's ten-minute maximum and exchanges it for an installation token. Before token creation, the installation preflight checks the configured installation ID, requires an explicit unsuspended state, and validates the required read-only `contents: read` and `pull_requests: read` permissions. The scoped installation token is restricted to the single repository under review; Metadata remains GitHub's baseline read-only permission. Write or unknown permissions are rejected. Trusted-base policy mode requires this App authentication path and does not fall back to `GITHUB_TOKEN`. The token is held in process memory only. GitHub App authentication fails closed when only some configuration variables are present.

If App authentication is not configured, public repositories remain accessible anonymously. The legacy GITHUB_TOKEN may still be used as an operator-managed, read-only fallback. Do not use a write-capable token.

## Review limits

The output is JSON and includes pull-request base/head commit identifiers, changed-file coverage, deterministic checks and evidence-backed findings, and explicit limitations when patches or metadata are unavailable.

Current checks are conservative heuristics, not a full Rust semantic analyzer, YAML parser, SAST engine, or security certification. Findings require human review.

## Security boundaries

- PR contents are untrusted data and are never executed.
- The current CLI has no LLM, embedding, RAG index, agent runtime, or model-provider integration; these are separately gated future capabilities.
- The CLI performs GitHub GET requests for review data; App authentication additionally performs the required token-exchange POST.
- The installation token is restricted to the repository under review and the read permissions required by the current inspector.
- No GitHub comments, reviews, approvals, merges, pushes, or repository-setting changes are performed.
- No PR can provide its own approval policy.
- The legacy CLI invocation (without `--trust-config` and `--report-format v2`) remains schema v1 and compiled-in-rule only. Supplying both flags enables explicit trusted-base mode: Guardian uses the host-controlled repository allowlist, requires the scoped read-only GitHub App token, loads policy from the PR's exact base commit, verifies the Git object and content identity, and fails closed if required policy cannot be verified. Target policy is additive and cannot weaken Guardian's compiled-in security invariants. Guardian does not publish GitHub reviews; branch-protection/ruleset enforcement is not established by policy provenance.
- Human maintainers retain approval and merge authority.

## SyntraKey development status (not shipped)

SyntraKey's WebAuthn maintainer-authentication work is being developed in a separate open draft PR stack. Its candidate RP service, provider adapter, durable store, and acceptance harness are **not part of `main` and are not shipped**. Physical Firefox/YubiKey acceptance on the isolated candidate bridge is test evidence, not a production deployment or FIDO certification. See [SyntraKey Development Status](docs/SYNTRAKEY_DEVELOPMENT_STATUS.md) for the exact PR/checkpoint state, licensing blocker, machine profiles, and unresolved security gates. The [External Rollback-Anchor Protocol](docs/SYNTRAKEY_ROLLBACK_ANCHOR_PROTOCOL.md) is a design-only specification; no anti-rollback backend is implemented or selected.

## Installation

Syntra Guardian is currently distributed as source; prebuilt binary downloads and tagged releases are not yet available. See the [installation and upgrade guide](docs/INSTALL.md) for Rust requirements, source installation, updates, removal, and trusted-base configuration.

## Development

    cargo fmt --all -- --check
    cargo check --all-targets --locked
    cargo test --all-targets --locked
    cargo clippy --all-targets --all-features -- -D warnings

See [Product Vision](docs/PRODUCT_VISION.md), [Architecture](docs/ARCHITECTURE.md), [Security Model](docs/SECURITY_MODEL.md), [AI/Agent/Retrieval Threat Model](docs/AI_THREAT_MODEL.md), [Repository Hardening Baseline](docs/REPOSITORY_HARDENING.md), and [Roadmap](docs/ROADMAP.md) in the docs directory.


## Read-only project dashboard

A local static dashboard prototype is available at [docs/dashboard](docs/dashboard/). Open `docs/dashboard/index.html` in a browser. It displays a dated snapshot only; it does not connect to GitHub, store credentials, or perform repository actions. See its [read-only security contract](docs/dashboard/README.md) before refreshing snapshot data.
