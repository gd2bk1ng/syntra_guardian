# Security Model

## Security objectives

The current dependency baseline uses jsonwebtoken 10.4.0 with the AWS-LC backend and time 0.3.55. Guardian's minimum supported Rust version is 1.88 to accommodate these patched dependency releases.

- Prevent untrusted pull-request content from controlling the rules used to evaluate itself.
- Avoid executing pull-request code in privileged review workflows.
- Minimize credentials, permissions, network access, and retained data.
- Bound remote input and make incomplete evaluation visible.
- Keep human maintainers in control of approval and merge.
- Preserve evidence sufficient to reproduce and challenge a finding.

## Current read-only CLI boundary

The G1 CLI retrieves pull-request metadata and changed-file patches using GitHub REST GET requests. It never runs build scripts, tests, binaries, or other code from the pull request. It does not write comments, submit reviews, approve, merge, push, or change repository settings.

Public repositories can be inspected anonymously. The legacy GITHUB_TOKEN fallback is operator-managed and must be a fine-grained, read-only token limited to the target repository and only the metadata/pull-request read permissions needed. Do not supply a write-capable token to this prototype.

## GitHub App credential boundary

When all GitHub App configuration variables are present, Guardian:

1. Opens the PEM key as a regular file and enforces a 16 KiB size limit. On Unix, it uses O_NOFOLLOW, O_CLOEXEC, and O_NONBLOCK and validates metadata on the opened file descriptor, rejecting symlinks, blocking special-file opens, and group/other permissions. The non-Unix fallback rejects observed symlinks and rechecks the opened handle, but does not claim the same race resistance as Unix O_NOFOLLOW. It does not validate platform-specific file ACLs; protect the key with the operating system's user-only file and directory permissions.
2. Holds the application-owned PEM buffer in a zeroizing container and scopes it to the signing operation. It creates an RS256 JWT using the App Client ID as issuer, with an issued-at clock-skew allowance and an expiration below ten minutes. The JWT and local authorization-header buffers are also zeroized after use.
3. Exchanges the JWT for an installation access token. HTTP redirects are disabled for both the token exchange and PR API requests so bearer credentials are not forwarded to redirect destinations.
4. Before token creation, the installation preflight verifies the configured installation ID, requires the `suspended_at` response member to be explicitly present and null, and requires `contents: read` plus `pull_requests: read`. The scoped installation token is requested for the single repository under review. GitHub Metadata remains the baseline read-only repository permission. Write or unknown permissions are rejected; no write permission is requested or accepted.
5. Parses the returned RFC 3339 expiry and rejects malformed or already-expired tokens. The App permission allowlist accepts only the required read-only `contents` and `pull_requests` permissions (with Metadata as GitHub's baseline); write or unknown permissions are rejected. The access token is kept in process memory only. The deserialized token field is moved into a zeroizing owner, and that same zeroizing owner is returned to the CLI without converting the token back into an ordinary String. The legacy GITHUB_TOKEN environment String is moved directly into a zeroizing owner; surrounding whitespace is rejected rather than trimmed into a second credential copy. The CLI retains either credential in a zeroizing owner for its full application-owned lifetime. Local authorization-header buffers are also zeroized when their scopes end. HTTP-library internal copies, allocator behavior, environment/runtime internals, and process-level memory erasure are outside this guarantee.

Partial App configuration fails closed. The private key is never accepted from an environment variable or command-line argument, and its contents are never logged. The PEM input buffer is zeroized. The selected jsonwebtoken release partially zeroizes EncodingKey on drop, but its PEM parsing intermediate is not guaranteed to be erased; Guardian limits key objects to the signing scope and does not claim complete process-memory erasure. The App private key must remain outside the repository and be protected by the local operating system. Token refresh/persistence and webhook processing are not implemented.

The CI workflow runs tests against pull-request code with a read-only repository token and no configured application private key or other repository secrets. Checkout uses persist-credentials: false so the token is not left in the worktree's Git configuration after checkout. This is defense in depth; the workflow must continue to avoid privileged events and untrusted-code access to secrets.

GitHub installation access tokens are treated as opaque credentials: Guardian does not assume a fixed length, apply a token-format regular expression, or inspect JWT-style contents. The token response is accepted based on successful JSON parsing, a non-empty value without surrounding whitespace, a future RFC 3339 expiry, and the existing least-privilege permission allowlist. Regression tests cover both a short classic-shaped fixture and a synthetic 520-character stateless-shaped fixture. These tests validate local response parsing and preservation only; they do not make a live GitHub App request or validate token authenticity. The token-exchange response remains bounded by the existing 64 KiB response limit.

The GitHub App installation itself must be restricted to explicitly selected repositories. Guardian cannot independently prove the installation's repository-selection setting from its local configuration; GitHub enforces the installation boundary.

## Untrusted input and rule limits

PR titles, metadata, filenames, and patch contents are untrusted data. They are treated as strings and never interpreted as shell commands, source code, YAML, or instructions. Current workflow and public-API checks are lexical heuristics. They can produce false positives and false negatives and must not be used as sole approval gates.

The legacy/default CLI invocation evaluates compiled-in deterministic rules and does not load a target-repository policy. Explicit trusted-base mode requires both `--trust-config PATH` and `--report-format v2`; it invokes the merged trust-config parser and exact-base loader, verifies the trusted policy source, and applies target-policy checks additively. This mode requires the scoped read-only GitHub App token and fails closed on missing or untrusted policy. The presence of provenance fields alone is not proof that this mode was selected or that a policy was applied. PR-controlled content remains untrusted and is never executed.

## Workflow integration

Do not execute pull-request code with privileged credentials. Do not use pull_request_target for the initial inspector. No secrets should be made available to untrusted pull-request content. Any future write permission requires a separate threat model and explicit maintainer authorization.

## Findings and AI

Deterministic findings must identify the rule and evidence. The current CLI does not call an LLM, use embeddings/RAG, spawn agents, or maintain agent memory. Any future AI review must be advisory, cite immutable inspected evidence, distinguish fact from inference, and never approve, merge, suppress findings silently, or authorize tools. Model output and every agent handoff remain untrusted input.

Multi-LLM poisoning/collusion, agentjacking, tool/MCP poisoning, RAG backdoors, memory poisoning, retrieval manipulation, context truncation, secret exfiltration, and resource-amplification threats are covered by [the AI, Agent, and Retrieval Threat Model](AI_THREAT_MODEL.md). That document defines mandatory design and adversarial-verification gates before G5 AI assistance, G7 agents/execution, or any RAG/persistent-memory feature. It is a future-feature threat model, not a claim that the current deterministic reviewer detects or prevents all such attacks.

## Limits

A passing Guardian report does not prove that a host enforces filesystem, process, network, provider, hardware, or data-residency restrictions. A policy declaration is not enforcement. The trusted host must implement and independently verify those controls.
