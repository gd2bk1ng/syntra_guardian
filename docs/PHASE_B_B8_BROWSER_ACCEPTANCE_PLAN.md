# B8 browser acceptance plan — Debian 13

**Status:** TEST PLAN ONLY — NOT EXECUTED  
**Parent renderer checkpoint:** PR #114, `0fbefc6ec4c95963e03e32e82214e680f3b4a372`  
**Purpose:** Define repeatable browser acceptance evidence for the static authorization renderer.  
**Safety boundary:** This plan does not add a server, approval UI, authentication, WebAuthn ceremony, grant issuance, or production authorization.

## 1. Entry criteria and environment freeze

Do not mark a browser run PASS until all of the following are recorded from the actual test host:

- OS release and kernel: Debian GNU/Linux 13 (Trixie), exact point release, architecture, kernel.
- Browser identity and package provenance for **both** Firefox and Chromium: package name, exact package version, executable version, package origin, and whether ESR/distribution packages or vendor packages are used.
- Browser profile is fresh and dedicated to this test; extensions, password managers, sync, and unrelated user data are disabled.
- Renderer source commit, test fixture identifier, generated HTML SHA-256, canonical document bytes SHA-256, canonical document digest, and the exact test harness revision.
- Display resolution, device scale factor, zoom, locale, preferred language, text direction, accessibility settings, and installed fonts.
- Host serving-boundary revision and configuration, including bind address, accepted Host/Origin values, TLS/localhost mode, and response-header configuration.

**Do not invent or preselect browser version numbers.** The supported Debian 13 package builds must be frozen from the actual target image and accepted as a separate B0 decision. A Linux Mint/Chrome smoke test, headless-only run, or browser API-presence check is not Debian 13 browser acceptance.

If the serving boundary is not implemented, mark HTTP header, origin, and host enforcement tests **BLOCKED / NOT APPLICABLE TO THE STATIC RENDERER**. Do not simulate a passing server test by opening a local file or adding a temporary unreviewed server.

## 2. Test artifact and oracle

Use one deterministic, synthetic authorization-document fixture. It must contain unique sentinel values in every authority-bearing field so that omission, duplication, substitution, truncation, or reordering can be detected. Include:

- Request, principal, host, coordinator audience, purpose, task, subject, and schema identifiers.
- Distinct base and candidate repository IDs/names, full commit IDs, and refs.
- Multiple authorized operations and multiple exact paths.
- Aggregate and per-operation budgets, including retries and maximum patch bytes.
- Both denied and allow-listed network policy fixture variants.
- Secret-visibility class, trusted policy identity/version/digest, expiry, trust epoch, and canonical digest.

The fixture must be generated through the canonical model, not hand-authored HTML. Record the canonical bytes and digest **before** rendering. The browser test must compare the exact expected bytes/digest with the values captured from the same immutable fixture after rendering; browser DOM serialization is not a substitute for the canonical byte oracle.

Use a separate adversarial fixture set for invalid documents. Invalid canonical documents must fail before presentation; the browser must never be used to “repair” or normalize them.

## 3. Required browser matrix

Run every applicable test in each frozen supported browser build:

| Browser | Platform | Required disposition |
|---|---|---|
| Firefox (exact Debian 13 package build recorded at run time) | Debian 13 Trixie | PASS only with complete evidence |
| Chromium (exact Debian 13 package build recorded at run time) | Debian 13 Trixie | PASS only with complete evidence |

For each browser, run at minimum:
- Standard viewport: 1366×768 CSS pixels, 100% zoom.
- Narrow viewport: 390×844 CSS pixels, 100% zoom.
- Large viewport: 1920×1080 CSS pixels, 100% zoom.
- Zoom: 200% and 400%, with horizontal/vertical scrolling allowed but no loss of information.
- Keyboard-only navigation and browser accessibility-tree inspection.
- Light and dark color schemes, where supported.

Record actual viewport and device-scale-factor values; screenshots alone do not establish CSS pixel dimensions.

## 4. Adversarial rendering cases

The test fixture and browser assertions must cover these cases:

| Case | Input / condition | Required result |
|---|---|---|
| HTML injection | `<script>`, `<img onerror>`, quotes, ampersands, angle brackets | Rendered only as inert text; no element or executable handler created |
| Bidi override | U+202E embedded in task/repository-controlled text | Canonical validation rejects where forbidden; defensive renderer escape shows visible U+ token |
| Bidi isolates | U+2066–U+2069 | Never able to reorder trusted labels or adjacent authority values; visible escape/rejection follows renderer contract |
| Default-ignorable | U+200B and other pinned Unicode 17 default-ignorable values | Visible escape or fail-closed rejection according to the model/renderer contract |
| Other format controls | Pinned Unicode 17 General_Category=Cf values, including U+06DD and U+13430–U+13440 | Visible U+ token in defensive renderer path; invalid canonical input rejected where model policy requires |
| Mixed direction | RTL/LTR text adjacent to repository IDs, paths, hashes, labels, and budgets | Each value remains isolated; trusted labels remain visually associated with the correct value |
| Long values | Maximum accepted task summary, repository names, refs, paths, and allow-listed hostnames | Complete value remains available; no clipping, ellipsis, line clamp, hidden overflow, or collapsed-only content |
| Empty path scope | Empty allowed-path set | Explicitly says no paths are authorized and that empty does not mean unrestricted |
| Complete scope | All operations, paths, budgets, and policy fields populated | Every expected sentinel appears exactly in its intended semantic field |
| Tampered fixture | Modify one canonical field after fixture digest is captured | Digest/byte comparison fails; no approval surface or authorization action is offered |

For bidi tests, assess both visual placement and the accessibility tree. A screenshot without a DOM/accessibility assertion is insufficient.

## 5. DOM, semantic order, and accessibility

For each browser and viewport:

1. Verify the document has one top-level main landmark and correctly nested headings/sections.
2. Verify each visible field label is programmatically associated with its value in a stable reading order.
3. Verify the DOM order follows the intended authority-review sequence: document metadata, task summary, repository scope, operations, paths, budgets, network egress, secret visibility, trusted policy, canonical digest, and final non-authorization notice.
4. Verify every value is text, not interpreted markup; no document-controlled value becomes an element name, attribute, CSS value, URL, or script.
5. Verify no buttons, forms, links, inputs, event handlers, scripts, external assets, or hidden approval controls exist.
6. Verify keyboard reading order and screen-reader reading order match the intended DOM order and do not omit or duplicate any authority-bearing field.
7. Verify all text remains available at 200% and 400% zoom and at the narrow viewport. Scrolling is acceptable; clipping or hiding is not.
8. Verify contrast and focus indicators for browser-native controls, if any are introduced by the host shell. The static renderer itself must remain non-interactive.

Any visual/DOM/accessibility disagreement about the meaning, association, or visibility of an authority-bearing field is a FAIL and blocks B8.

## 6. Serving-boundary security tests — only after a host server exists

The current renderer emits static HTML and does not implement HTTP. These checks are future host-integration requirements, not claims about PR #114.

For the exact approved origin and host configuration, verify:

- Exact Host and Origin allowlist; reject unexpected hostnames, ports, schemes, and origins.
- No wildcard CORS; no credentialed cross-origin access.
- No cross-origin framing; response CSP includes `frame-ancestors 'none'`.
- `X-Content-Type-Options: nosniff`.
- `Cache-Control: no-store` (and an explicit policy for intermediary caches).
- `Referrer-Policy: no-referrer`.
- A response CSP compatible with the renderer's inline static stylesheet, while prohibiting scripts, objects, forms, base-URI changes, and external connections/assets. The current document meta-CSP is defense-in-depth only; response headers are authoritative.
- Correct content type and character encoding.
- No cookies, bearer tokens, secrets, or authorization state in URLs, HTML, browser storage, or logs.
- Request failures, unexpected methods, malformed Host/Origin headers, and cross-site requests fail closed without returning sensitive document content.

Do not weaken CSP merely to make a test pass. If the host shell requires a policy change, review the exact policy and its impact before implementation.

## 7. Canonical-byte preservation

The test harness must retain an immutable copy of the original canonical bytes and digest. After rendering and browser presentation:

- Recompute canonical bytes/digest from the original typed document object, not from the DOM.
- Compare byte-for-byte and digest-for-digest with the pre-render values.
- Confirm the browser-facing representation has not caused mutation of the source document or changed the approval-scope identity.
- Treat any mismatch, missing fixture value, or unexplainable normalization as FAIL.

A matching SHA-256 displayed in the page is a content-identity check only; it is not a signature, authenticated origin, trusted timestamp, or proof that a human approved the document.

## 8. Evidence package

For each browser build, retain a sanitized, reproducible evidence package containing:

- Environment manifest and package provenance.
- Source commit, harness commit, fixture ID, and fixture hashes.
- Test command and complete exit status/output.
- DOM assertions and accessibility-tree results.
- Screenshots for each viewport, zoom, directionality, and color-scheme case.
- Captured HTTP response headers and negative origin/Host test results, if a server exists.
- Canonical pre/post byte and digest comparison output.
- Every failure, unexpected result, and deviation; do not silently rerun until green or discard failed evidence.

Do not include real credentials, authenticator assertions, private keys, user data, production authorization documents, or secrets in fixtures or evidence. Use synthetic values only.

## 9. Acceptance and stop conditions

B8 browser acceptance is **PASS** only when every required browser/build and applicable test case passes, all evidence is retained, the exact serving boundary is reviewed, and an independent reviewer confirms the result.

Use these labels precisely:

- **VERIFIED:** test executed on the frozen target and evidence reviewed.
- **FAILED:** test executed and an acceptance assertion failed.
- **BLOCKED:** prerequisite unavailable, including missing Debian 13 environment or unimplemented serving boundary.
- **UNVERIFIED:** no execution evidence exists.
- **NOT APPLICABLE:** only for checks that genuinely do not apply to the current static renderer; never use it to imply the future serving-boundary gate passed.

A test plan, source-level inspection, green CI, or a browser opened manually is not a browser acceptance result.

Until all required gates pass, B8 remains **PARTIAL / OPEN**, PR #41 remains held, and no approval UI, WebAuthn ingress, grant issuance, or production authorization may be connected to this renderer.
