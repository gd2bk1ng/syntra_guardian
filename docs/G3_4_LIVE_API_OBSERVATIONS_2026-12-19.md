# G3.4 Live API Observations — 2026-12-19

**Repository:** `gd2bk1ng/syntra_guardian`
**Current main checkpoint when recorded:** `c950952af086def6c0be69a07dcc82ab26d340c7`
**Scope:** bounded observations from public-repository, read-only CLI invocations.
**Status:** PARTIAL OPERATIONAL EVIDENCE — not live failure/recovery validation.

## 1. Source and execution identity

The Guardian executable used for the observations was built from repository commit `2976e2693f0a81e10b4a705593e1aab337f4d784`. An isolated Git comparison with `main` at `fd61c46adb5f23a98e7466b77e563ead2d5f1867` showed six differing paths, all under `docs/`; there were no changes in `src/`, Cargo manifests or lockfiles, the build script, or GitHub Actions workflows. PR #92 then advanced `main` by documentation-only changes to `c950952af086def6c0be69a07dcc82ab26d340c7`. Thus the executable's Rust/dependency source was equivalent to the current code at this checkpoint, but the executable was not rebuilt from the exact current documentation commit.

The CLI probes used the default public, legacy schema-v1 read-only mode with credential-bearing environment variables excluded. No GitHub CLI OAuth identity or unrelated App installation was used. These were not GitHub App trusted-base evaluations.

## 2. Sanitized 404 handling and separate valid invocation

A deliberately nonexistent public Guardian PR identifier (#999999) was submitted to the normal CLI. Guardian exited with code 2 and returned its generic sanitized error; no response body, API error JSON, or documentation URL was echoed. The CLI output did not identify the status code.

A separate read-only GitHub API endpoint lookup for the same public repository/PR endpoint confirmed HTTP 404. A separate operator-invoked review of public Guardian PR #16 then completed successfully using legacy schema v1: `input_complete=true`, one finding, and zero limitations.

This demonstrates a sanitized non-2xx failure and that a later, distinct operator invocation can complete. It does not establish transient network recovery, automatic retry, rate-limit recovery, or success of a retry of the same request.

## 3. Live multi-page changed-file listing

External public PR: [kubernetes/kubernetes#141664](https://github.com/kubernetes/kubernetes/pull/141664)

| Attribute | Value |
|---|---|
| GitHub changed-file count | 347 |
| PR base | `3ec3a2a5bf830ac37bcea1bcf137c6ca2abe6084` |
| PR head | `c8370e4fadf036ae2f0817f24f503534963d25ae` |
| Guardian schema | 1 |
| Guardian files inspected | 347 |
| Guardian input complete | false |
| Findings | 1 |
| Limitations | 3 |
| `GDN-DIFF-001` | not_evaluated |

Guardian inspected all 347 returned file entries, and the report did not include the listing-truncated/page-bound limitation. The collector source uses `per_page=100` and declares the file list complete only after receiving a page with fewer than 100 entries. A separate direct read-only GitHub API readback on 2026-12-19 requested the same PR file endpoint with `per_page=100` for pages 1–4 and returned counts of **100, 100, 100, and 47** respectively (347 total). The four page responses contained **347 unique file paths and zero duplicates**. The private, owner-only readback snapshot is retained locally (SHA-256 `69edf04f9d67a74e66b0a60f69fbabbff42e17bfd9be0974ea98c07e0f4bb63c`). This independently confirms GitHub's current page structure for the exact PR base/head above. It still does **not** provide a per-request trace of Guardian's earlier HTTP session, so do not claim it proves which page responses Guardian itself received.

The report remained incomplete because one or more files had no patch (for example generated, binary, or oversized files). It correctly set `input_complete=false`, reported patch-coverage limitations, and left the diff-dependent check unevaluated. It was not a clean review.

Source references at the code checkpoint preceding the documentation-only PR #92:

- [PR file pagination call](https://github.com/gd2bk1ng/syntra_guardian/blob/fd61c46adb5f23a98e7466b77e563ead2d5f1867/src/main.rs#L522-L528)
- [Bounded page loop and short-page completion](https://github.com/gd2bk1ng/syntra_guardian/blob/fd61c46adb5f23a98e7466b77e563ead2d5f1867/src/main.rs#L719-L785)
- [Patch-completeness requirements and limitations](https://github.com/gd2bk1ng/syntra_guardian/blob/fd61c46adb5f23a98e7466b77e563ead2d5f1867/src/review.rs#L304-L332)

This public Kubernetes PR was used only as an operational pagination test. It is not part of the private 12-case blinded accuracy sample and must not be counted as evaluation-quality evidence.

## 4. Local mock coverage versus remaining live validation gaps

The repository's local mock-server suite already covers later-page HTTP 500 failure without partial success, malformed JSON, redirects, 401/403/404/429/500 status rejection without body echo, response-size bounds, and a slow-drip total-request deadline. Those tests exercise deterministic local responses, not GitHub's live failure behavior.

The following remain OPEN as live operational observations:

- a later-page fetch failure from GitHub after one or more earlier pages succeed;
- malformed or partial payloads received from the live GitHub API;
- live transport/read failures and timeout behavior;
- actual primary and secondary rate-limit responses, reset headers, and operator behavior around reset;
- independently documented success after a genuine transient network or rate-limit failure has recovered.

No malformed response, outage, timeout, rate limit, or secondary-rate-limit condition was artificially induced. The approved no-automatic-retry/fail-closed policy remains unchanged.

**Conclusion:** live evidence now includes sanitized handling of a public 404, a separate successful operator invocation, and a successful multi-page file listing with incomplete patch coverage correctly surfaced. It does not establish live failure/recovery or rate-limit resilience. G3.4 remains IN PROGRESS.
