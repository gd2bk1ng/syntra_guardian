# GitHub API reliability and retry policy

**Status: APPROVED INTERNAL POLICY — 2026-12-18.** The maintainer approved no automatic retry/backoff. This document records the existing implementation and the approved fail-closed operating policy. It does not claim live GitHub failure/recovery validation or a contractual SLA.

## Verified current behavior

Review-data collection uses read-only GitHub `GET` requests. The separate GitHub App installation-token exchange is handled by the App-authentication module and is configured for the required read-only repository permissions. The review-data HTTP client disables redirects, sets the GitHub API version and a fixed user agent, and uses a 10-second connection timeout plus a 30-second total timeout **per request**. The default response-body limit is 4 MiB. Changed-file collection is bounded to 10 pages of at most 100 entries, 1,000 files, 16 MiB cumulative page-response bytes, and the existing 2 MiB aggregate patch budget.

Every non-2xx response is rejected. The surfaced error includes the HTTP status and request URL but does not echo the response body. Transport, response-read, response-size, and JSON-parse failures are errors. If a later changed-file page fails, the collector rejects the entire collection rather than returning a partial-success review.

Local mock-server tests cover status rejection for 401, 403, 404, 429, and 500 without echoing response bodies; malformed JSON; redirect rejection; response-size and aggregate page-byte limits; pagination; later-page failure; patch budgets; and a slow-drip response exceeding the configured total request deadline. The specific later-page test returns 100 files on page 1 and HTTP 500 on page 2, then asserts that the collector returns an error rather than partial success. The deadline test uses a local slow-drip response to exercise the configured total request timeout. These are deterministic local/mock tests, not live GitHub failure observations.

## Approved retry decision

**Do not retry automatically in the current CLI.** This is the approved internal operating policy. Treat HTTP 403/429, other non-2xx responses, transport errors, timeouts, malformed responses, and incomplete pagination as fail-closed errors. The operator may initiate a new review after checking credentials, permissions, and GitHub rate-limit state.

Rationale:

- A retry can hide permission/configuration errors behind delay and repeated requests.
- The current 30-second timeout is per request; retries and server-directed waits would need a separate end-to-end operation deadline and a strictly bounded retry budget.
- GitHub 403 responses can represent authorization failures or secondary rate limits; status alone is insufficient to retry safely.
- The reviewer is read-only, so an explicit operator-initiated rerun is preferable to hidden backoff until live evidence justifies a more complex policy.

No `Retry-After` or `X-RateLimit-Reset` header is currently parsed. No automatic retry/backoff is implemented. Any future change to this policy must be separately reviewed and approved, and must specify retryable response classes, bounded attempts, total operation deadline, maximum delay, cancellation behavior, and tests proving that authentication/configuration errors are never retried.

## Remaining validation gaps

- A direct live GitHub API readback now confirms the page structure and unique paths for the 347-file Kubernetes PR recorded below. It does not provide Guardian's historical per-request trace.
- A later-page failure against live GitHub remains unobserved; the page-2 HTTP 500 path is covered only by local mock-server tests.
- A malformed/partial live GitHub payload remains unobserved; malformed JSON is covered only by local mock-server tests.
- A real live transport failure/timeout remains unobserved; slow-drip total-deadline behavior is covered only by a local mock server.
- Actual primary/secondary rate-limit responses, reset headers, and operator behavior at reset remain unobserved. The client rejects HTTP 429 but does not parse `Retry-After` or `X-RateLimit-Reset`.
- Independent evidence that an operator rerun after a genuine transient network or rate-limit recovery succeeds.

Until those are observed, describe the current behavior as **bounded fail-closed handling with mock-server coverage**, not live API recovery or automatic rate-limit resilience.


## Bounded live public-repository observations — 2026-12-19

These observations supplement the local mock-server tests. They are point-in-time examples from public repositories, not a complete reliability test, service-availability measure, or proof of recovery under transient failure.

### Sanitized non-2xx handling and a separate subsequent invocation

- A default read-only Guardian CLI invocation against the deliberately nonexistent public Guardian PR identifier `#999999` exited with code 2 and returned the generic sanitized failure message. No GitHub response body, API error JSON, or documentation URL was echoed. The CLI did not expose the HTTP status in its output.
- A separate read-only GitHub API lookup of the same public repository/PR endpoint confirmed that GitHub returned HTTP 404. This corroborates the failure class; it does not mean the CLI itself reported the status code.
- A separate, operator-invoked review of public Guardian PR #16 then completed successfully using the ordinary legacy schema-v1 path. The JSON report had `input_complete=true`, one finding, and no limitations. This was a new invocation after the prior request had ended, not an automatic retry, a retry of the same request, or evidence of recovery from a transient network fault.
- Credential-bearing environment variables were excluded from the CLI child process; GitHub CLI authentication and unrelated App identities were not used.

The executable used for these probes was built from repository commit `2976e2693f0a81e10b4a705593e1aab337f4d784`. An isolated source comparison against `main` at `fd61c46adb5f23a98e7466b77e563ead2d5f1867` found only six documentation-path differences and no Rust source, build script, Cargo manifest/lockfile, or workflow differences. PR #92 subsequently changed documentation only; the executable's code/dependency source was therefore equivalent to the current source at this observation point, but it was not rebuilt from the exact current documentation commit. This distinction must be preserved in any later evidence summary.

### Live multi-page changed-file listing with incomplete patch coverage

- Public Kubernetes PR [#141664](https://github.com/kubernetes/kubernetes/pull/141664) reported 347 changed files. The recorded base was `3ec3a2a5bf830ac37bcea1bcf137c6ca2abe6084`; the recorded head was `c8370e4fadf036ae2f0817f24f503534963d25ae`.
- Guardian's default legacy schema-v1 report recorded `files_inspected=347`, one finding, three limitations, and `input_complete=false`. The diff-dependent rule `GDN-DIFF-001` was `not_evaluated`; the report did not claim a clean or complete review.
- The inspected collector requests changed-file pages with `per_page=100` and sets the file listing complete only when it receives a page containing fewer than 100 entries. The live report contained no file-list truncation/page-bound limitation, and it recorded all 347 entries. Together, the observed count and collector completion semantics are consistent with a successful four-page listing (100 + 100 + 100 + 47). The report does not contain a per-request trace, so this is a bounded inference from the report and source logic, not a separately retained HTTP page log.
- Patch coverage remained incomplete because one or more returned file records had no patch (for example generated, binary, or oversized files). This correctly kept `input_complete=false` and `GDN-DIFF-001` unevaluated despite complete file-list pagination.
- This operational test is not part of the frozen 12-case blinded real-PR accuracy sample and must not be used as an accuracy or security-effectiveness result.

The relevant bounded collector behavior is in [`src/main.rs`](https://github.com/gd2bk1ng/syntra_guardian/blob/fd61c46adb5f23a98e7466b77e563ead2d5f1867/src/main.rs#L522-L528) and [the page loop/completion condition](https://github.com/gd2bk1ng/syntra_guardian/blob/fd61c46adb5f23a98e7466b77e563ead2d5f1867/src/main.rs#L719-L785). Patch completeness requires every inspected file to have patch data in [`src/review.rs`](https://github.com/gd2bk1ng/syntra_guardian/blob/fd61c46adb5f23a98e7466b77e563ead2d5f1867/src/review.rs#L304-L332).

### Still-unverified live failure/recovery behavior

The observations above do **not** close the following gaps:

- a later-page GitHub file-fetch request failing after earlier pages succeed;
- malformed or partial live GitHub payloads;
- real transport/read failures or timeouts;
- primary or secondary rate-limit responses, reset headers, and operator behavior at reset;
- independent evidence that a fresh operator invocation succeeds after a transient network or rate-limit condition has actually recovered.

No outage, malformed response, timeout, rate limit, or secondary-rate-limit event was artificially induced. The approved no-automatic-retry/fail-closed policy remains unchanged. The live pagination observation is positive collection evidence only; it is not live failure/recovery validation.
