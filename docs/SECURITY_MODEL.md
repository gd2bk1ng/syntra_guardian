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
4. The merged trusted-policy mode requests `contents: read` and `pull_requests: read`, scoped to the one repository being reviewed; Metadata remains GitHub's baseline read-only permission and may be omitted from token-response permission data. Before token creation, the App JWT performs a read-only repository-installation preflight that verifies the configured installation ID, unsuspended state, and required read permissions. The token remains repository-scoped. Write or unexpected permissions are rejected; ordinary mode may still use its separate anonymous or operator-managed read-only fallback, but trusted-policy mode does not fall back to `GITHUB_TOKEN`.
5. Parses the returned RFC 3339 expiry and rejects malformed or already-expired tokens. The installation-token permission validator requires `contents: read` and `pull_requests: read`; GitHub may omit implicit `metadata: read` from the response, while write or unexpected permissions are rejected. The access token is held in process memory only. The deserialized token field is moved into a zeroizing owner, and that same zeroizing owner is returned to the CLI without converting the token back into an ordinary String. The legacy GITHUB_TOKEN environment String is moved directly into a zeroizing owner; surrounding whitespace is rejected rather than trimmed into a second credential copy. The CLI retains either credential in a zeroizing owner for its full application-owned lifetime. Local authorization-header buffers are also zeroized when their scopes end. HTTP-library internal copies, allocator behavior, environment/runtime internals, and process-level memory erasure are outside this guarantee.

Partial App configuration fails closed. The private key is never accepted from an environment variable or command-line argument, and its contents are never logged. The PEM input buffer is zeroized. The selected jsonwebtoken release partially zeroizes EncodingKey on drop, but its PEM parsing intermediate is not guaranteed to be erased; Guardian limits key objects to the signing scope and does not claim complete process-memory erasure. The App private key must remain outside the repository and be protected by the local operating system. Token refresh/persistence and webhook processing are not implemented.

The CI workflow runs tests against pull-request code with a read-only repository token and no configured application private key or other repository secrets. Checkout uses persist-credentials: false so the token is not left in the worktree's Git configuration after checkout. This is defense in depth; the workflow must continue to avoid privileged events and untrusted-code access to secrets.

GitHub installation access tokens are treated as opaque credentials: Guardian does not assume a fixed length, apply a token-format regular expression, or inspect JWT-style contents. The token response is accepted based on successful JSON parsing, a non-empty value without surrounding whitespace, a future RFC 3339 expiry, and the existing least-privilege permission allowlist. Regression tests cover both a short classic-shaped fixture and a synthetic 520-character stateless-shaped fixture. These tests validate local response parsing and preservation only; they do not make a live GitHub App request or validate token authenticity. The token-exchange response remains bounded by the existing 64 KiB response limit.

The GitHub App installation itself must be restricted to explicitly selected repositories. Guardian cannot independently prove the installation's repository-selection setting from its local configuration; GitHub enforces the installation boundary.

## Untrusted input and rule limits

PR titles, metadata, filenames, and patch contents are untrusted data. They are treated as strings and never interpreted as shell commands, source code, YAML, or instructions. Current workflow and public-API checks are lexical heuristics. They can produce false positives and false negatives and must not be used as sole approval gates.

The default CLI on `main`, when `--trust-config` is omitted, evaluates compiled-in deterministic rules. Explicit trusted-policy mode requires both `--trust-config PATH` and `--report-format v2`; it invokes the merged G2-P1 trust-config parser and exact-base loader, then evaluates the supported target-policy exact-path check. Policy mode requires the scoped App token and fails closed rather than using the legacy GITHUB_TOKEN fallback. PR-controlled content remains untrusted and is never executed. The trust model does not verify GitHub branch protection/rulesets.

## Workflow integration

Do not execute pull-request code with privileged credentials. Do not use pull_request_target for the initial inspector. No secrets should be made available to untrusted pull-request content. Any future write permission requires a separate threat model and explicit maintainer authorization.

## Findings and AI

Deterministic findings must identify the rule and evidence. Later AI review must be labeled advisory, cite inspected evidence, distinguish fact from inference, and never approve or merge a change. Model output must be treated as untrusted input.

## Limits

A passing Guardian report does not prove that a host enforces filesystem, process, network, provider, hardware, or data-residency restrictions. A policy declaration is not enforcement. The trusted host must implement and independently verify those controls.
