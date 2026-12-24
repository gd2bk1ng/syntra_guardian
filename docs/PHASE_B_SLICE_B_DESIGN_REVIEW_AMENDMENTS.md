# Phase B Slice B: Design Review Amendments and Implementation-Planning Gate

**Status:** Proposed design-review follow-up; documentation-only
**Parent:** PR #42, exact head `79f6a8d823f6d4c2bb4d6dbce6452ab4a8c0ac63`
**Scope:** Clarify WebAuthn client-data validation, approval assurance, initial principal model, implementation decisions, and adversarial acceptance tests
**Non-goals:** Slice B implementation, authenticator integration, durable storage, capability issuance, production authorization, or repository side effects

## 1. Purpose and relationship to the Slice B design

This document amends and operationalizes the design in [PHASE_B_SLICE_B_AUTHENTICATOR_APPROVAL_DESIGN.md](PHASE_B_SLICE_B_AUTHENTICATOR_APPROVAL_DESIGN.md). It does not replace that design or authorize implementation.

The initial architecture remains:
- One accountable maintainer; no mandatory second human reviewer, quorum, or co-signing.
- One configured maintainer principal may have multiple independently registered credentials.
- A trusted host-installed approval client displays one immutable, validated Slice A `AuthorizationDocument`.
- WebAuthn authenticates use of a registered credential with required user verification.
- The host binds the ceremony to the exact canonical authorization-document digest.
- The result is a host-verified authorization record, not a capability handle.
- Slice B cannot issue grants or perform repository operations. Durable replay protection and atomic grant issuance remain Slice C/D.

## 2. WebAuthn client-data validation amendments

These requirements apply identically to both `webauthn.create` registration and `webauthn.get` assertion ceremonies.

### 2.1 Origin and embedding policy

The first approval client is a top-level, non-embedded local application. It has no iframe integration requirement.

The verifier MUST:
- Require exact byte-decoded string equality with the one configured origin after standards-compliant JSON parsing. Do not use suffix, substring, wildcard, or permissive URL-host matching.
- Accept `crossOrigin` only when absent or the JSON boolean `false`; reject `true` and values of the wrong JSON type.
- Reject any `topOrigin` member in this non-embedded deployment. Do not silently ignore it or infer trust from it.
- Reject malformed or ambiguous client data before cryptographic verification.
- Apply the same rules during registration and assertion verification.

If a future supported client genuinely requires embedded WebAuthn, it needs a separately reviewed origin/top-origin policy and new adversarial tests. No iframe exception is implied here.

### 2.2 Localhost session transport and cookie isolation

The proposed first-party approval client uses a fixed loopback origin such as `http://localhost:<configured-port>`. This deployment MUST NOT use HTTP cookies as approval-session credentials or as another security-sensitive session boundary. Cookies are not isolated by port: RFC 6265 §8.5 warns that a service on another port of the same host can read or overwrite cookies. `Secure`, `HttpOnly`, `SameSite`, host-only scope, and cookie-name prefixes do not create port isolation. The approval service must not accept a cookie as proof of an approval session, even if the browser sends one.

The WebAuthn RP ID is a host-domain identifier and has no scheme or port. With RP ID `localhost`, credential RP-ID scoping is not a per-port isolation boundary. The relying party MUST continue to compare the client-data `origin` with the exact configured origin, including scheme, hostname, and port, for both registration and assertion. HTTP `Host` and request `Origin` validation are complementary checks, not substitutes for WebAuthn client-data origin verification.

A non-ambient session proof is a candidate for further review: a short-lived, high-entropy bearer token bound to one approval session, principal, request, document digest, challenge, host, and expiry; held only in the trusted approval page's memory and sent explicitly in an `Authorization` header. It must never be placed in a URL, query parameter, referrer, persistent browser storage, or logs. The service must not enable CORS, must require exact configured `Origin` and `Host` on every state-changing request, and must reject requests without the explicit session proof. A cross-origin HTML form or navigation cannot supply the Authorization header; a cross-origin script must not receive permission through CORS. The server-side WebAuthn assertion and a separate explicit confirmation gesture remain mandatory; possession of the session proof alone is not approval.

This token arrangement is a design candidate, not a selected or implemented mechanism. Before any HTTP approval service is implemented, its delivery, lifetime, rotation, cancellation/revocation, browser storage behavior, and cross-origin protections require focused security review and adversarial tests. If a defensible non-ambient session mechanism cannot be demonstrated on the supported browser matrix, the HTTP approval surface remains disabled/non-authorizing; do not fall back to cookies or weaker ambient credentials.

### 2.3 Standards-compatible JSON parsing

WebAuthn `CollectedClientData` is extensible. The verifier MUST tolerate unknown members and arbitrary member ordering. It MUST NOT compare the received JSON to a locally reserialized JSON string or assume a fixed member order.

The parser MUST:
- Enforce a strict maximum byte length before allocation and parsing.
- Require one valid JSON object and the correct types for required members.
- Reject duplicate object member names, at minimum for all security-relevant members; the recommended implementation rejects duplicate names at every object depth to avoid parser disagreement.
- Reject malformed UTF-8, invalid JSON, trailing non-whitespace data, invalid base64url challenge encoding, and incorrect ceremony type.
- Preserve the exact received `clientDataJSON` bytes for the WebAuthn signature verification input. Never parse and reserialize those bytes before signature verification.
- Tolerate unknown extension members without assigning them authorization meaning.

The implementation must use a parser strategy that can detect duplicate keys. A parse-through-generic-map approach that silently keeps the first or last duplicate is insufficient unless duplicate detection occurs before map construction.

### 2.4 Required tests

For both registration and assertion, include:
- Valid client data with required members in multiple orders.
- Unknown top-level members accepted without changing authorization meaning.
- `crossOrigin` absent and `false` accepted; `true`, null, string, number, and other invalid types rejected.
- Any `topOrigin` member rejected by the initial non-embedded policy.
- Duplicate `type`, `challenge`, `origin`, `crossOrigin`, and duplicate unknown members rejected.
- Invalid UTF-8, malformed JSON, trailing data, wrong member types, oversized input, and excessive nesting rejected.
- Signature verification uses the exact original client-data bytes, not reserialized bytes.
- Origin near-misses rejected: scheme, hostname, port, trailing-dot, user-info, path, and case/serialization variants not equal to the configured origin.
- A different `localhost` port cannot authenticate through a cookie: no approval-session cookie is set or accepted, regardless of cookie attributes or a cookie sent by the browser.
- Cross-origin form/navigation requests without the explicit Authorization header are rejected; CORS does not grant another origin access to the session proof or state-changing endpoints. Exact configured `Origin` and `Host` remain mandatory.
- The candidate session proof is never placed in URLs, referrers, persistent browser storage, or logs; expiry, session/document binding, cancellation, rotation, revocation, and absence after session replacement are tested.
- Requests containing only an ambient Cookie, a stale token, a token for another request/document/principal, or no explicit session proof produce no verified result. A valid session proof still requires the explicit human gesture and verified WebAuthn assertion.

## 3. Approval assurance and what is actually signed

The security statement MUST distinguish three things:

1. **WebAuthn assertion:** cryptographically proves control of a registered credential for the relying party's challenge, subject to successful verification of the ceremony and credential state.
2. **Host-side document binding:** the server-generated challenge record binds that ceremony to the exact schema version and canonical digest of the immutable Slice A authorization document.
3. **Human approval:** the maintainer reviews the complete document in the trusted host-installed approval client and performs an explicit gesture before the ceremony is initiated/completed.

WebAuthn does **not** cryptographically sign the full authorization document. It does not independently prove what the maintainer saw, understood, or intended. A digest alone does not prove display integrity.

Therefore:
- The same immutable validated document instance and digest must flow through presentation, challenge creation, assertion verification, and the verified result.
- The approval client must render from that document instance, not a second mutable DTO, agent-generated summary, or repository-provided content.
- The UI must visibly distinguish verified host metadata from untrusted task/repository text.
- All authority-bearing fields must be available in the complete presentation; no collapsed-only, truncated, clipped, or hidden security scope.
- The explicit confirmation must identify that the action approves the displayed scope for the specified task; authentication without that gesture is not approval.
- The service must invalidate the session/challenge if the document changes or the presentation is replaced.
- A compromised host, browser, approval client, or service remains outside the assurance boundary.

Do not describe the process as “the authenticator signs the policy/document” or claim proof of informed human comprehension.

### 3.1 Absolute authorization-document expiry and B7 maximum TTL

The canonical document's non-zero expiry field is only a structural check. Before first host-side admission or display, the host must obtain a trusted UTC reading and require now_utc_ms < expires_at_utc_ms and expires_at_utc_ms - now_utc_ms <= 3,600,000, using checked arithmetic. The initial maximum remaining authorization lifetime is **60 minutes**; shorter windows are valid. An expired document or one exceeding the maximum is rejected before challenge creation. The host must not shorten or rewrite the expiry because doing so would change the canonical bytes and digest. Bind the exact expiry and digest to the approval session and challenge. Increasing this ceiling requires a separately documented B0 security review and updated boundary tests.

The assertion verifier must independently recheck now_utc_ms < expires_at_utc_ms after cryptographic verification at the final serialized authorization decision, separately from the challenge's monotonic two-minute deadline. The comparison is strict: equality is expired and must produce no verified result; include a deterministic equality-boundary test in addition to the greater-than case. At the later Slice D durable grant boundary, recheck the same absolute expiry **inside the serialized durable transaction** after acquiring its serialization boundary and immediately before grant insertion/activation. This check is also strict; equality rejects issuance and has its own deterministic test. The grant expiry must never exceed the canonical document expiry. Set the effective persisted grant expiry to the earlier of the host-configured grant TTL deadline and the canonical document expiry; if the store/adapter cannot enforce that exact upper bound, reject issuance rather than persist a longer-lived grant. The grant's expiry comparison is strict: if trusted now_utc_ms equals the canonical expiry at the issuance serialization point, no grant may be created. Every later operation must reject when now_utc_ms is greater than or equal to persisted_grant_expires_at_utc_ms, including equality. If the document expires between assertion verification and durable issuance, the transaction must produce no grant, no grant-issued evidence, and no handle. No earlier verified assertion may be converted into a late grant.

Trusted UTC availability, uncertainty, inconsistency, and rollback policy remain explicit B0 decisions. If the trusted-time result is unavailable, inconsistent, uncertain, or rollback-suspect at admission, assertion decision, durable issuance, or later operation, fail closed. A monotonic clock governs elapsed in-process challenge lifetime only; it is not a substitute for absolute UTC expiry. No trusted-time implementation or durable issuance implementation is claimed by this design amendment.

## 4. Initial principal cardinality

For the first implementation:
- Exactly one configured maintainer principal is supported.
- That principal may have multiple registered credentials for availability and recovery.
- Each credential maps to exactly one principal.
- Credential addition/replacement requires the existing authenticated enrollment/recovery procedure.
- No second-person approval, quorum, co-signing, role hierarchy, delegation, or agent principal is introduced.
- A future multi-principal or delegated model requires a new threat-model and authorization-policy review; it is not a configuration-only expansion.

This preserves the accepted single-accountable-maintainer model while allowing more than one passkey for that same person.

## 5. Eight implementation-planning decisions

The following decisions establish the implementation boundary. A recommendation is not a claim that compatibility or security has already been tested.

| # | Area | Initial decision / direction | Evidence required before implementation approval |
|---|---|---|---|
| 1 | Platform/browser | Debian 13 Trixie is the first target. No universal Linux/browser support claim. | Record exact tested browser names and versions; prove the selected local origin is treated as a WebAuthn secure context; test registration and assertion end to end. |
| 2 | Origin/RP and listener | One fixed host-configured origin, RP ID, service audience, and port policy. No request-header inference or wildcard matching. Bind only to loopback addresses. | Freeze exact values after browser tests; test Host/Origin validation, IPv4/IPv6 behavior, non-loopback rejection, DNS-rebinding attempts, port collision, and origin near-misses. |
| 3 | Rust WebAuthn implementation | Select a maintained Rust WebAuthn library only after a documented API and security review. Prefer a library that validates the protocol rather than hand-rolled cryptography. | Record crate/version, maintenance and advisory review, supported ceremony features, parser limits, algorithm behavior, test-vector coverage, and any wrapper code. Pin the dependency and review transitive changes. |
| 4 | Attestation | Use attestation conveyance `none` initially. | Verify the chosen library's actual behavior and ensure documentation makes no hardware-backed or device-provenance claim. Any attestation trust roots require separate approval. |
| 5 | Credential algorithms | Use an explicit allowlist supported by the selected library and target authenticators; do not accept arbitrary COSE algorithms. | Document selected COSE key/algorithm pairs, key-size/curve constraints, signature encoding rules, and browser/passkey interoperability tests. Unsupported algorithms fail closed. |
| 6 | Bootstrap IPC | Use a dedicated host authorization-service identity and a narrow privileged bootstrap handoff. The agent must not access bootstrap nonce material or service state. | Specify peer credential checks, socket ownership/mode, nonce generation/storage/expiry/one-use semantics, privilege transitions, service startup/shutdown, and adversarial cross-UID tests. If distinct-identity isolation is unavailable, block deployment rather than silently downgrade. |
| 7 | Approval UI packaging | Serve repository-independent, host-installed assets with a restrictive CSP and no third-party runtime assets. | Define package ownership, installation paths, update/rollback integrity, asset version binding, permissions, and tests proving PR-controlled content cannot modify the approval UI. |
| 8 | Store boundary | Slice B uses an explicit fake/in-memory store interface only for deterministic tests. Slice C supplies the durable implementation behind the same semantic contract. | Freeze transaction semantics for challenge creation/consumption, credential state, revocation ordering, trust epoch, idempotency, and evidence append. Contract tests must run against fake and later durable stores. No durability claim for Slice B. |

### 5.1 Explicit unresolved values

The following are intentionally not guessed in this design checkpoint:
- Exact browser/version support matrix.
- Exact origin string, RP ID, service audience, and port.
- Selected Rust WebAuthn crate and version.
- Final COSE algorithm allowlist.
- Exact IPC primitive and OS peer-credential API.
- Exact package paths and update-integrity mechanism.
- Store trait/type signatures and durable schema.

These require evidence and a separate implementation plan. Do not treat the table's recommendations as implementation-ready values.

## 6. Additional security and lifecycle requirements

The Slice B implementation plan must carry forward all prior design requirements and additionally specify:

- **Challenge consumption:** one in-process serialization point must ensure concurrent assertions against one challenge produce at most one verified result.
- **Revocation race:** credential/principal revocation and challenge completion must share a well-defined synchronization boundary. Revocation ordered before authorization prevents success; no stale credential snapshot may authorize.
- **Session binding:** a challenge is bound to one host-generated request ID, principal, approval session, purpose, host, audience, trust epoch, exact origin/RP ID, and document digest.
- **Absolute document lifetime:** first host admission requires a future expiry no more than 3,600,000 ms (60 minutes) away using trusted UTC and checked arithmetic; the exact expiry and digest are pinned to the session/challenge, with no document rewrite.
- **Expiry serialization:** recheck document expiry after assertion cryptographic verification at the final challenge-consumption boundary; independently recheck it inside the later Slice D durable grant transaction after acquiring its serialization boundary. If expiry has passed or trusted UTC is uncertain, return no verified result / create no grant, grant-issued evidence, or handle.
- **No authority from agent metadata:** agent-supplied correlation values remain diagnostics only; they are not request IDs, challenge inputs, database keys, idempotency keys, or authorization evidence.
- **Failure:** parser, clock, store, cryptographic, state, or adapter uncertainty returns no verified result.
- **Logging:** never log raw credential assertions, private material, challenge secrets, bootstrap nonce, or unnecessary identifying data. Evidence must use bounded references/digests and explicit provenance.
- **Limits:** bound request bytes, parser depth, outstanding challenges, enrollment attempts, assertion attempts, concurrency, and cryptographic work. Avoid agent-triggerable permanent maintainer lockout.
- **No hidden fallback:** no username/password, unsigned JSON, cached approval, alternate origin, or agent-provided approval result.

## 7. Slice B adversarial acceptance matrix

All tests use synthetic credentials, deterministic clocks, fake host configuration, and an isolated fake store. No real maintainer credential, live GitHub API, paid model, or external service is required.

| Boundary | Required adversarial cases | Required outcome |
|---|---|---|
| Client-data parsing | Reordered fields, unknown members, duplicate keys, malformed JSON, wrong types, invalid UTF-8, trailing data, excessive depth, size limit | Valid extensible input accepted; malformed or ambiguous input rejected |
| Origin / embedding | Wrong scheme/host/port, user-info, path, suffix tricks, Host mismatch, `crossOrigin=true`, invalid type, any `topOrigin`, iframe attempt | No verified result |
| Signature | Wrong key, altered clientDataJSON bytes, invalid signature, unsupported algorithm, malformed authenticator data | No verified result |
| Registration | Wrong ceremony, challenge, origin, RP hash, user handle, duplicate credential ID, unsupported COSE key, malformed attestation | No credential activation |
| Assertion | Wrong ceremony/challenge/digest/session/principal, missing UP/UV, unknown or revoked credential, mismatched present userHandle | No verified result |
| Passkey semantics | Absent userHandle for mapped non-discoverable credential; zero/non-monotonic counters; backup-eligible/state combinations | Follow WebAuthn semantics; do not impose a simplistic counter rule |
| Display binding | Changed task, repo, base/candidate commit, refs, paths, operations, budgets, egress, secret policy, policy digest, expiry, trust epoch | Invalidate challenge and require fresh display/approval |
| Absolute expiry / B7 | Expired admission; exactly 60 minutes remaining; 60 minutes + 1 ms; assertion-time now equals expires_at; durable-issuance now equals expires_at; expiry between assertion and grant transaction; proposed grant TTL later than document expiry; later operation at persisted grant expiry equality; trusted UTC unavailable/uncertain/inconsistent/rollback-suspect | Reject expired/over-limit admission; accept only the exact configured ceiling; reject equality at both authorization boundaries; cap persisted grant expiry at the canonical document expiry or reject if unenforceable; no verified result or grant/evidence/handle after expiry; fail closed on uncertain time |
| UI integrity (B8) | HTML/Markdown/script injection, U+202E, U+2066–U+2069, U+200B, other bidi controls, zero-width/invisible formatting, truncation, clipping, collapsed scope | Render inertly, bidi-isolate untrusted strings, visibly escape or reject relevant characters; prove trusted labels cannot be visually reordered and escaping preserves canonical bytes/digest, otherwise block approval |
| Browser/service boundary | Cross-origin request, CSRF, hostile Host, non-loopback connection, DNS rebinding, port collision, agent IPC completion attempt, cookie sent from another localhost port, stale/missing/wrong-session proof, cross-origin form/navigation without Authorization header | Reject request; no approval; cookies never authenticate the session |
| Bootstrap | Replayed/expired/wrong-host/wrong-principal nonce, agent access, wrong peer UID, interrupted enrollment | No credential activation; service remains non-authorizing |
| Concurrency | Two valid assertions racing on one challenge; revocation racing with assertion; session replacement racing with completion | At most one result; deterministic serialized revocation semantics |
| Failure/restart | Parser/crypto/store/clock failure, poisoned state, process restart, stale cache | Fail closed; restart-safe replay resistance is explicitly not claimed by Slice B |

## 8. Slice B implementation-plan deliverables

A separate implementation plan must include, in order:

1. Exact dependency and WebAuthn library review with pinned version and supported algorithms.
2. Verified Debian/browser/origin compatibility evidence.
3. Frozen origin/RP/listener/Host validation configuration.
4. Component diagram and privilege/IPC boundary, including peer authentication.
5. Approval UI packaging and immutable-document rendering contract.
6. Typed interfaces for authenticator verification, host configuration, challenge/session state, credential state, clock, and fake store.
7. State machines and serialization points for enrollment, assertion, challenge consumption, revocation, and invalidation.
8. Resource limits and sanitized error/evidence taxonomy.
9. Test plan mapped to every row of the acceptance matrix.
10. Explicit statement of what remains process-local and what Slice C must implement durably.

The plan must not introduce SQLite, production grant issuance, real operation adapters, filesystem/process/network/GitHub/model access, or repository side effects. Those are separate gates.

## 9. Acceptance and authorization boundary

This document is accepted for design review only when:
- The client-data parsing/origin amendments are reflected in the Slice B design.
- The assurance statement accurately distinguishes WebAuthn proof, host document binding, and human approval.
- The one-principal initial model is explicit.
- All eight planning decisions and unresolved values are recorded.
- The adversarial acceptance matrix is mapped to future tests.
- No claim of production security, durable replay resistance, or SOC 2 certification is made.

**This document does not authorize Slice B implementation.** A separate implementation plan must be reviewed and explicitly approved before source changes, dependency additions, credential handling, or runtime integration begin. It does not authorize merging PR #42 or this follow-up, changing GitHub permissions/rulesets, or modifying `main`.

## 10. Normative reference

- [W3C Web Authentication: An API for accessing Public Key Credentials, Level 3 (W3C Recommendation, 25 August 2026)](https://www.w3.org/TR/2026/REC-webauthn-3-20260825/) — especially `CollectedClientData`, serialization/limited verification, assertion verification, and origin validation. The stable publication alias is [webauthn-3](https://www.w3.org/TR/webauthn-3/). The implementation must use the current normative specification and verify library behavior against it.
