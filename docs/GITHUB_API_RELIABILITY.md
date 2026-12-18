# GitHub API reliability and retry policy

**Status: APPROVED INTERNAL POLICY — 2026-12-18.** The maintainer approved no automatic retry/backoff. This document records the existing implementation and the approved fail-closed operating policy. It does not claim live GitHub failure/recovery validation or a contractual SLA.

## Verified current behavior

Review-data collection uses read-only GitHub `GET` requests. The separate GitHub App installation-token exchange is handled by the App-authentication module and is configured for the required read-only repository permissions. The review-data HTTP client disables redirects, sets the GitHub API version and a fixed user agent, and uses a 10-second connection timeout plus a 30-second total timeout **per request**. The default response-body limit is 4 MiB. Changed-file collection is bounded to 10 pages of at most 100 entries, 1,000 files, 16 MiB cumulative page-response bytes, and the existing 2 MiB aggregate patch budget.

Every non-2xx response is rejected. The surfaced error includes the HTTP status and request URL but does not echo the response body. Transport, response-read, response-size, and JSON-parse failures are errors. If a later changed-file page fails, the collector rejects the entire collection rather than returning a partial-success review.

Local mock-server tests cover status rejection for 401, 403, 404, 429, and 500; malformed JSON; redirect rejection; response-size limits; pagination; later-page failure; aggregate budgets; and a slow-drip response exceeding the configured total request deadline. These tests do not establish live GitHub behavior under rate limiting or network faults.

## Approved retry decision

**Do not retry automatically in the current CLI.** This is the approved internal operating policy. Treat HTTP 403/429, other non-2xx responses, transport errors, timeouts, malformed responses, and incomplete pagination as fail-closed errors. The operator may initiate a new review after checking credentials, permissions, and GitHub rate-limit state.

Rationale:

- A retry can hide permission/configuration errors behind delay and repeated requests.
- The current 30-second timeout is per request; retries and server-directed waits would need a separate end-to-end operation deadline and a strictly bounded retry budget.
- GitHub 403 responses can represent authorization failures or secondary rate limits; status alone is insufficient to retry safely.
- The reviewer is read-only, so an explicit operator-initiated rerun is preferable to hidden backoff until live evidence justifies a more complex policy.

No `Retry-After` or `X-RateLimit-Reset` header is currently parsed. No automatic retry/backoff is implemented. Any future change to this policy must be separately reviewed and approved, and must specify retryable response classes, bounded attempts, total operation deadline, maximum delay, cancellation behavior, and tests proving that authentication/configuration errors are never retried.

## Remaining validation gaps

- Live GitHub pagination and page-fetch failure behavior.
- Live malformed/partial payload and transport-failure behavior.
- Actual primary/secondary rate-limit responses and reset behavior.
- Independent evidence that an operator rerun after recovery succeeds.

Until those are observed, describe the current behavior as **bounded fail-closed handling with mock-server coverage**, not live API recovery or automatic rate-limit resilience.
