# Phase B Slice B: Authenticator Registration and Approval Ingress

**Status:** Proposed design; documentation-only checkpoint
**Parent:** PR #41, `e48154407e5ad8321ae326c197203714f3a5ad6c`
**Base design:** PR #40, `47bcf362323951ec94508130db6ec0f1a88c402a`
**Scope:** Host-controlled maintainer enrollment, WebAuthn verification, approval presentation, and in-memory challenge lifecycle
**Explicit boundary:** No durable grant issuance, SQLite, production capability adapters, or repository side effects

## 1. Decision summary

Slice B should implement a host-only approval ingress around the immutable `AuthorizationDocument` from Slice A. The first authenticator adapter is WebAuthn with required user verification. A host-controlled approval client renders the exact validated document, obtains an explicit user gesture, and completes a fresh WebAuthn ceremony. The host verifies the assertion against a server-generated, one-use challenge record bound to the exact document digest and approval session.

The approval ingress produces a typed, host-only verified-authorization result. It does **not** issue a capability grant, perform repository operations, or claim restart-safe replay protection. Durable challenge/event consumption and grant issuance remain later Slice C/D work.

The intended maintainer model remains single-accountable-maintainer. No second human reviewer, self-approval, agent enrollment, autonomous merge, or release authority is introduced.

## 2. Scope and non-goals

### In scope for Slice B design

- Host-configured maintainer principal and credential identity model.
- Local-console bootstrap and WebAuthn credential registration.
- Routine credential addition/replacement and lost-credential recovery contracts.
- Trusted approval-client presentation and explicit confirmation.
- WebAuthn registration and assertion validation requirements.
- Host-generated challenge, approval-session, and authorization-event identifiers.
- In-memory challenge/session lifecycle sufficient for isolated Slice B tests.
- Credential revocation and invalidation of outstanding challenges within the Slice B process.
- Rate limits, failure semantics, audit provenance, and adversarial tests.
- A narrow interface that a later durable store can implement without changing authentication semantics.

### Explicitly out of scope

- SQLite, durable challenge consumption, durable credential revocation, restart recovery, anti-rollback, or backup/restore.
- Connecting verified authorization to the production capability coordinator or creating grants.
- Filesystem/process/network/GitHub/model-provider adapters or repository writes.
- Shell access, commits, pushes, PR reviews/approvals, merges, releases, deployments, or autonomous privilege expansion.
- Changes to GitHub App permissions, rulesets, required checks, branch protection, or `main`.
- Multi-host coordination, identity-provider federation, remote SSH enrollment, email recovery, or a second reviewer.
- Any SOC 2 certification or production security claim.

## 3. Trust boundaries and component responsibilities

| Component | Trust and responsibility | Must not do |
|---|---|---|
| Agent/model | Untrusted requester; submits a task for possible approval | Choose principal, request ID, challenge, credential, approval result, or scope digest |
| Host task coordinator | Freezes task and creates authoritative request ID | Accept agent correlation metadata as authority or idempotency |
| Authorization-document builder | Produces and validates the typed Slice A document | Reconstruct authority from display strings or mutable repository content |
| Approval client | Trusted, host-installed presentation boundary; displays complete scope and collects explicit gesture | Load UI code, scripts, styles, or links from the repository/task |
| Authenticator adapter | Validates WebAuthn registration/assertion data | Trust model booleans, usernames, unsigned records, or client-supplied verification flags |
| Authorization ingress | Owns challenges, sessions, principal mapping, verification, and revocation decisions | Issue grants or call operation adapters in Slice B |
| Later durable store | Slice C responsibility | Be simulated by an in-memory Slice B object while claiming durability |

The authorization ingress and credential material must run under a dedicated non-login host service identity, distinct from the agent identity. The agent must not read the service database, credential records, private keys, challenge store, or approval-only IPC. If the deployment cannot establish distinct identities and restrictive IPC permissions, it must report the isolation boundary as unavailable; it must not silently downgrade to same-UID isolation.

The kernel, privileged root, compromised host administrator, compromised approval client, and compromised authorization service remain outside this threat model. These limits must be visible in operator documentation.

## 4. Approval-client transport and origin

The initial deployment should use a host-local browser approval client served by the trusted installed Guardian package, not repository content. The service binds only to loopback interfaces. The exact origin, RP ID, port, and service audience are host configuration and are fixed before enrollment.

Requirements:

- Use one exact configured origin and one exact RP ID; reject wildcard, suffix, substring, or dynamically inferred origin matching.
- Accept only the configured loopback host and port. Validate the HTTP Host header and reject unexpected hostnames to prevent DNS-rebinding-style confusion.
- Require same-origin requests, validate Origin and Fetch Metadata where available, use CSRF protection, and do not enable permissive CORS.
- **Do not use HTTP cookies for approval-session authentication or other security-sensitive session state on the shared `localhost` host.** Cookies are not isolated by port ([RFC 6265 §8.5](https://datatracker.ietf.org/doc/html/rfc6265#section-8.5)); `Secure`, `HttpOnly`, `SameSite`, host-only scope, and cookie-name prefixes do not create a port boundary. A different local service on another port may receive or overwrite cookies for the same host.
- Use a non-ambient, origin-scoped session proof instead. A candidate is a short-lived, unguessable per-session bearer token held only in the trusted approval page's memory and sent explicitly in an `Authorization` header; it must never appear in a URL, query string, referrer, logs, or persistent browser storage. Do not enable CORS. Every state-changing request still requires exact configured `Origin` and `Host` validation, and requests without the explicit session proof are rejected. This is a design candidate, not implementation approval; the final token lifecycle and browser behavior must pass the acceptance tests before the HTTP service is implemented.
- Bind each session proof to one principal, request, document digest, challenge, and short expiry; revoke it on cancellation, replacement, credential/principal revocation, scope change, or trust-epoch change. It must not authorize approval without the separate explicit UI gesture and valid WebAuthn assertion.
- Serve no third-party scripts, remote assets, repository-provided HTML, or model-generated markup. Apply a restrictive Content Security Policy.
- Render untrusted task and repository strings as inert text. Never interpret Markdown, HTML, SVG, links, or scripts in approval content.
- Do not accept approval-completion calls from the agent IPC channel. The completion path requires a valid WebAuthn assertion and the active host approval session.
- Do not expose the approval endpoint on LAN interfaces or accept remote SSH-mediated bootstrap.

A localhost origin is acceptable only when the browser/platform recognizes it as a secure context for WebAuthn and the exact configured origin is validated. If a supported platform cannot provide a secure local WebAuthn context, enrollment is unavailable on that platform; do not fall back to an unauthenticated local form.

WebAuthn RP IDs are host-domain identifiers and do not include a scheme or port. For an origin such as `http://localhost:<fixed-port>`, the RP ID is `localhost`; credential RP-ID scoping is therefore not a per-port isolation boundary. The relying party MUST validate the `origin` member of client data against the exact configured origin, including scheme, host, and port, during both registration and assertion. Reject another `localhost` port or any other origin even when the RP ID hash matches. The request `Host`/`Origin` checks and the WebAuthn client-data `origin` check are complementary and must all remain enforced.

The concrete port and origin string should be selected during implementation planning and then frozen in host configuration. They must not be inferred from untrusted request headers.

## 5. Maintainer identity and credential records

The initial Slice B release configures exactly one explicitly authorized maintainer principal. That principal may have multiple independently registered credentials for availability and recovery. Multiple principals, quorum, co-signing, role hierarchy, and delegation are out of scope; expanding cardinality requires a new threat-model and authorization-policy review. The principal record has:

- A stable opaque host-generated principal ID.
- A display label used by the approval client, clearly distinguished from the cryptographic identity.
- A stable WebAuthn user handle generated by the host and not derived from an email address or GitHub username.
- An enabled/revoked state and host trust epoch.
- A credential collection whose records map credential IDs and public keys to exactly one principal.

Each credential record stores only what verification requires: credential ID, public key and algorithm, principal mapping, relying-party ID, registration time, credential status, and the WebAuthn backup-eligibility/state metadata needed for correct policy and audit. Authenticator transport hints are not proof of identity. Do not store authenticator private keys; they remain with the authenticator.

The credential ID is the lookup key, but it is never sufficient by itself to authenticate. A valid signature, correct challenge, origin/RP binding, required flags, and active credential status are all mandatory.

A WebAuthn assertion may omit `userHandle` for a non-discoverable credential. When present, it must match the stored host-generated user handle for the credential's principal. When absent, the credential ID's host-side principal mapping remains authoritative; do not reject valid non-discoverable assertions solely because the optional field is absent.

## 6. WebAuthn registration policy

Registration is permitted only during the host-controlled bootstrap or authenticated credential-addition ceremony.

The verifier must validate:

- Ceremony type is `webauthn.create`.
- The exact fresh server challenge and active enrollment session.
- Exact configured origin and RP ID hash.
- User-presence and user-verification requirements.
- Credential ID uniqueness and association with the intended host-generated user handle.
- Attestation object structure, authenticator data, credential public key, and selected signature algorithm.
- Supported COSE key type/algorithm combinations against an explicit allowlist.
- Registration response bounds and parser limits before cryptographic processing.

Use attestation conveyance `none` by default. Do not claim hardware-backed identity or trusted authenticator provenance unless a separately reviewed attestation trust policy is configured and verified. AAGUID, transport hints, and client-reported authenticator labels are not independently trusted evidence.

The implementation must explicitly handle backup-eligible and backup-state flags according to WebAuthn semantics. Synced passkeys are not to be rejected merely because they are backed up. The product's security statement is proof of a registered credential with required user verification, not proof of a particular physical device.

## 7. WebAuthn assertion policy

### Bounded CollectedClientData parsing

For both registration (webauthn.create) and assertion (webauthn.get), parse clientDataJSON with explicit byte and nesting limits before cryptographic processing. The parser must accept valid member ordering and unknown extension members, but reject duplicate object member names, malformed UTF-8, malformed JSON, trailing non-whitespace data, excessive size/depth, invalid member types, an invalid ceremony type, or a challenge that does not decode to the exact outstanding challenge bytes. Preserve the exact received clientDataJSON byte sequence for the WebAuthn signed-input hash; never parse and reserialize those bytes before signature verification. Compare the parsed origin exactly with the configured origin without normalization. For this initial non-embedded client, crossOrigin may be absent or the JSON boolean false only; reject true and any other type. Reject any presence of topOrigin. These rules apply equally to registration and assertion and must have duplicate-key, unknown-member/order, raw-byte, origin-near-miss, and embedding regression vectors.

### Absolute document lifetime cap (B7)

The canonical schema's non-zero expiry check is syntactic only; it cannot establish a time-relative maximum. Before first host-side admission or display, obtain a trusted UTC reading and require now_utc_ms < expires_at_utc_ms and expires_at_utc_ms - now_utc_ms <= MAX_AUTHORIZATION_DOCUMENT_TTL_MS, using checked arithmetic. The initial policy ceiling is **3,600,000 ms (60 minutes)** of remaining authorization lifetime. An expired document or one exceeding this ceiling is rejected before challenge creation; it must not be shortened or silently rewritten because that would change the approved canonical bytes/digest. Pin the exact expiry and digest to the approval session/challenge. The 60-minute ceiling is a maximum, not a target; shorter expiry is valid. Increasing it requires a documented B0 security review and new boundary tests.

The trusted-time source and uncertainty/rollback policy remain B0 decisions. If trusted UTC is unavailable, inconsistent, or uncertain, the host must not admit or display an authorizable document and must fail closed; a monotonic clock is only for in-process elapsed deadlines. No trusted-time implementation is claimed by this design.

For every approval assertion, the host verifier must check all of the following against host-side state:

1. The credential ID resolves to an active credential bound to the configured principal.
2. The ceremony type is exactly `webauthn.get`.
3. The client-data challenge exactly matches the outstanding server-generated challenge bytes.
4. The client-data origin exactly matches the configured origin.
5. The authenticator RP ID hash matches the configured RP ID.
6. User presence and user verification flags are set.
7. The signature verifies over the exact WebAuthn-specified signed bytes using the stored public key and allowed algorithm.
8. Any returned user handle matches the credential's stored principal mapping.
9. The challenge is unexpired, unconsumed, and bound to the same session, request ID, principal, purpose, trust epoch, and canonical document digest. Its process-local deadline is evaluated with the monotonic clock.
10. `AuthorizationDocument.expires_at_utc_ms` is still in the future at the authorization decision's serialization point, using an explicit trusted-UTC clock result. The two-minute challenge lifetime is independent and never extends the document's absolute expiry.
11. The credential and principal remain active at the authorization decision's serialization point.

The verifier must recheck document expiry after cryptographic verification, at the same final serialization boundary used for challenge consumption and credential/principal revalidation. A document that expires while an assertion is being processed cannot produce a verified result. If the trusted UTC reading is unavailable, inconsistent, or flagged as uncertain by the host clock policy, fail closed. The monotonic clock is suitable for the in-process challenge deadline only; it is not a substitute for checking the document's UTC expiry. The trusted-time source and rollback/uncertainty policy remain explicit B0 decisions and are not implemented by this design.

Signature counters must follow WebAuthn semantics. Do not require a strictly increasing counter: synced passkeys and authenticators that report zero can be valid. Record counter observations where useful, but counter anomalies are a risk signal, not a substitute for signature validation or a reason to implement a nonconforming universal rejection rule.

Do not log raw assertions, client data, attestation objects, or unnecessary identifying authenticator data. Retain only bounded verification provenance and cryptographic digests/references needed for later audit.

## 8. Challenge and session contract

The host generates at least 256 bits of challenge entropy using the operating system CSPRNG. Agent-supplied values are never used as challenge material, request IDs, database keys, or authorization-event IDs.

A challenge record binds:

- Challenge ID and random challenge bytes.
- Host-generated request ID and immutable task/session identity.
- Principal ID and credential eligibility at creation.
- Canonical authorization-document schema version and exact 32-byte digest.
- Purpose, host ID, coordinator audience, and trust epoch.
- Exact origin and RP ID.
- Creation time, short expiry, and lifecycle state.

Use a short configurable lifetime with a conservative default of two minutes. A challenge is for one approval ceremony and one frozen document. Any task cancellation, scope change, principal change, credential revocation, trust-epoch change, or approval-session replacement invalidates the outstanding challenge and requires a fresh display and approval.

The browser receives only the opaque random challenge bytes and the minimum WebAuthn request options. The server-side challenge record—not a client-supplied digest—binds those bytes to the full scope digest. The same validated document instance and digest must be used for display, challenge creation, assertion verification, and the verified-authorization result.

Challenge states for Slice B:

```text
Created -> AssertionVerified -> InMemoryConsumed
   |              |
   +-> Expired    +-> Invalidated
   +-> Invalidated
```

Slice B may enforce one-time use within one running process for deterministic tests. It must label this as process-local only. It must not claim restart-safe replay resistance. Slice C/D must move challenge and authorization-event consumption into the durable atomic issuance transaction.

A monotonic clock should govern in-process challenge deadlines. Persisted wall-clock expiry and clock-rollback handling belong to Slice C/D; no persisted expiry guarantee is claimed by Slice B.

## 9. Explicit approval and display integrity

The approval client renders directly from the validated `AuthorizationDocument`, not from a second JSON object or formatted summary. It displays every field required by the Slice A presentation contract, including complete repository IDs/names, full commit IDs, refs, operations, exact paths, every budget, egress and secret policy, trusted-policy identity/digest, principal, host, audience, expiry, trust epoch, schema version, and full canonical digest.

The maintainer must take a deliberate confirmation action in the trusted approval client before the WebAuthn ceremony is accepted. Page load, notification delivery, focus, timeout, agent request, or successful authentication without the pending explicit confirmation is not approval.

Display requirements for untrusted Unicode text:

- Escape all markup and render content as inert text.
- Apply bidirectional isolation to untrusted strings.
- Make bidirectional formatting controls, zero-width format characters, and other invisible formatting characters visible or reject them in security-relevant display fields.
- Include explicit adversarial display tests for U+202E, U+2066–U+2069, and U+200B. Verify the original untrusted string cannot visually reorder host-verified scope labels and that any escaped representation remains visibly distinguishable while the canonical bytes/digest remain unchanged.
- Do not silently normalize, trim, case-fold, truncate, or replace text that is included in the canonical digest.
- Distinguish host-verified identity/policy metadata from untrusted task summaries and repository-provided text.
- Provide a complete scrollable presentation; no security-relevant value may be hidden behind collapsed sections or clipped.
- If the UI cannot faithfully display the complete scope, approval is blocked.

The canonical digest does not itself prove what a person saw. Assurance depends on the trusted display path, the explicit gesture, and the assertion challenge being bound to the exact same immutable document. A compromised approval client or host remains outside this threat model.

**B8 handoff from Slice A:** This section carries forward the open display-integrity requirement recorded in `PHASE_B_CANONICAL_AUTHORIZATION.md` and B8 in the technical acceptance register. The `AuthorizationDocument` preserves exact UTF-8 bytes and does not sanitize bidi/format/default-ignorable characters. No approval UI may consume it until this trusted presentation boundary is implemented and the adversarial vectors above pass. The presence of this design requirement is not implementation evidence and does not close B8.

## 10. Bootstrap, credential change, and recovery

### Initial bootstrap

- Coordinator starts stopped or explicitly non-authorizing.
- A host administrator uses the trusted local console and performs fresh OS privileged authentication.
- A privileged host bootstrap utility creates a cryptographically random one-use nonce, stores it in a root-owned non-agent-readable location, and binds it to the host, intended principal, and short expiry.
- The approval client does not read the root-owned file directly. A narrow bootstrap service validates the local ceremony and transfers only the minimum one-time enrollment authorization over a protected local IPC channel. The nonce is never exposed to the agent, logs, environment variables, command-line arguments, or remote endpoint.
- Registration verifies the WebAuthn create ceremony and binds the credential to the host-configured principal.
- Nonce consumption, credential activation, trust-epoch binding, and enrollment evidence must be committed by the later durable store before normal authorization mode is enabled. Until Slice C exists, Slice B tests only the protocol through a fake/in-memory store and cannot enable production authorization.
- A fresh assertion with the newly registered credential is required before the service reports enrollment verification complete.

### Routine credential addition or replacement

- Require a fresh assertion with an existing active credential and proof of possession of the new credential.
- Bind both ceremonies to one host-generated enrollment transaction and the same principal.
- Activate the new credential and record evidence before retiring the old credential in one later durable transaction. If that transaction fails, the old credential remains authoritative and the new one remains inactive.
- Invalidate challenges created under the old credential.
- Do not permit a credential ceremony to change principal identity, trust epoch, or authorization scope.

### Lost credential or suspected compromise

- No agent-callable recovery, email-only reset, prompt-carried recovery token, or silent fallback authenticator.
- Stop the coordinator and block all grant operations before local-console recovery.
- Advance the trust epoch; revoke old credentials and grants; invalidate challenges; rotate affected host keys where exposure is plausible; record operator provenance.
- Require fresh credential enrollment and verification. Existing grants are not reactivated.
- If durable revocation, trust-epoch advancement, or anti-rollback state cannot be proven, remain blocked. These durable requirements are Slice C/E gates, not claims made by Slice B.

## 11. Concurrency, revocation, and failure semantics

The authorization decision must have one explicit serialization point relative to credential/principal revocation, challenge invalidation/consumption, and document expiry. At that point the verifier must obtain a trusted UTC reading, confirm `now_utc_ms < AuthorizationDocument.expires_at_utc_ms`, revalidate credential/principal state, and consume the still-live challenge before creating the verified result. A credential revoked before that point or a document expired by that point cannot authorize. If revocation, expiry, and verification race, the implementation must produce one deterministic order and corresponding evidence; it must not accept a stale cached credential state or rely on the challenge's separate two-minute monotonic lifetime to extend document validity. An unavailable or uncertain trusted-time reading fails closed.

Slice B must bound:

- Outstanding challenges per principal, request, and host.
- Registration/assertion request sizes and parser depth.
- Authentication attempts and failed assertions per session/principal.
- Concurrent approval sessions and pending enrollment operations.
- Time spent in cryptographic parsing/verification where the platform permits a reliable bound.

Rate limiting must not create a lockout mechanism that an agent can trivially use to deny the maintainer access. Apply bounded backoff and host-visible diagnostics; never reveal whether an unknown credential ID belongs to another principal.

All uncertainty fails closed: malformed assertion, invalid signature, origin/RP mismatch, missing user verification, stale/revoked credential, expired/invalidated challenge, changed digest, clock uncertainty, parser limit, internal state inconsistency, or unavailable authenticator adapter yields no verified authorization result.

No fallback to username/password, agent confirmation, unsigned JSON, cached approval, or a different origin is allowed.

## 12. Verified result and downstream contract

A successful Slice B ceremony returns a crate-private typed result containing only the minimum host-verified facts needed by a future coordinator:

- Host-generated request ID.
- Principal ID and credential ID/reference.
- Exact canonical document schema version and digest.
- Challenge ID and authorization-event ID.
- Purpose, host ID, coordinator audience, and trust epoch.
- Verification timestamp and bounded verification provenance.

The result must not be constructible from model input, deserialized from an agent-controlled payload, or accepted without the authorization ingress having verified the ceremony. It is not a capability handle and grants no operation by itself.

Slice B must keep this result disconnected from grant issuance. Slice D will define how a durable transaction consumes the challenge/event, creates a grant, appends evidence, and returns an opaque handle only after commit.

At the Slice D durable issuance boundary, the coordinator must recheck the canonical document's absolute expiry inside the same serialized durable transaction that consumes the authorization event and creates the grant. Obtain trusted UTC after acquiring the transaction's serialization boundary and immediately before inserting/activating the grant; require now_utc_ms < AuthorizationDocument.expires_at_utc_ms. The persisted grant expiry must be no later than the canonical document expiry. If the document expires after assertion verification but before this transaction, abort with no grant, no grant-issued evidence, and no returned handle; do not convert the earlier Slice B verified result into a late grant. An unavailable, inconsistent, uncertain, or rollback-suspect trusted-time reading aborts issuance. Every later operation must continue to enforce the persisted grant expiry at the host boundary. This is a Slice C/D requirement, not an implementation or durability claim for Slice B.

## 13. Verification plan and acceptance gates

Tests must use synthetic credentials, deterministic clocks, fake host configuration, and an isolated fake store. No real maintainer secret, live GitHub request, paid model API, or external service is required.

### Registration and identity

- Valid registration binds exactly one credential to the configured principal.
- Wrong challenge, origin, RP ID, ceremony type, user handle, or trust epoch is rejected.
- Duplicate credential ID and unsupported key/algorithm are rejected.
- Invalid attestation structures, malformed CBOR/COSE, oversized inputs, and parser-depth limits fail closed.
- Agent IPC, repository files, PR comments, environment variables, and model output cannot initiate or complete enrollment.
- Bootstrap nonce replay, expiry, wrong host, wrong principal, and wrong local ceremony are rejected.

### Assertion verification

- Valid assertion with required user verification succeeds only for its exact pending scope/session.
- Invalid signature, unknown/revoked credential, wrong principal, wrong origin/RP ID, wrong challenge, wrong ceremony type, missing UP/UV, malformed client data, and expired challenge are rejected.
- Optional absent userHandle is handled according to WebAuthn semantics; a present mismatched handle is rejected.
- Synced passkeys and zero/non-monotonic signature counters are handled without a simplistic counter rule.
- An assertion for one digest cannot authorize any changed authority-bearing field.
- Exact assertion/challenge replay is rejected within the Slice B process.

### UI and request binding

- The approval client displays every canonical field without truncation.
- HTML/Markdown/script injection is rendered inert.
- Bidirectional controls, zero-width characters, and invisible formatting cannot visually rewrite authority-bearing labels.
- Include U+202E, U+2066–U+2069, and U+200B test vectors; verify that untrusted task text cannot visually reorder host-verified identity/policy fields, and that the exact underlying document bytes/digest remain bound.
- A changed task, candidate commit, repository, path, budget, policy digest, egress rule, expiry, or trust epoch invalidates the challenge.
- First host-side admission rejects an expiry at/past trusted UTC and any remaining lifetime greater than 3,600,000 ms; the exact 60-minute boundary is accepted, and a value one millisecond above it is rejected.
- If the document expires after challenge creation but before the assertion's final authorization decision, no verified result is produced, even when the separate monotonic challenge deadline has not elapsed; unavailable or uncertain trusted UTC also produces no result.
- If a document expires after assertion verification but before the Slice D durable grant transaction obtains/uses its serialization boundary, the transaction produces no grant, no grant-issued evidence, and no handle. Trusted UTC unavailable, inconsistent, uncertain, or rollback-suspect at issuance also aborts.
- Cross-origin requests, invalid Host headers, CSRF attempts, and non-loopback access are rejected.
- A service on a different `localhost` port cannot receive or use the approval-session proof: no Cookie-based session credential is set; the token is not sent automatically to another port; cross-origin form/navigation requests without the explicit authorization header fail; and CORS does not authorize the other origin.
- The session proof is absent from URLs, referrers, persistent browser storage, crash/error logs, and diagnostic output; token expiry, one-session binding, and invalidation are tested.
- Agent-originated requests cannot trigger the approval-completion path or forge a maintainer gesture.

### Lifecycle and failure

- Credential revocation racing with assertion verification has one deterministic result.
- Challenge invalidation on request cancellation, scope change, credential revocation, and trust-epoch change is tested.
- Concurrent attempts on one challenge yield at most one in-process verified result.
- Parser failures, adapter errors, clock failures, internal poison/inconsistency, and resource limits fail closed.
- No test or API suggests that in-memory challenge consumption survives restart.

**Slice B design acceptance gate:** the exact approval presentation, WebAuthn ceremony, principal/credential mapping, challenge binding, bootstrap/recovery boundaries, revocation ordering, and process-local assurance limits are specified, together with mandatory adversarial tests. Those tests must be implemented and pass before B8 or the presentation boundary can be accepted. This document is a design proposal, not test evidence. No production grant can be issued by this slice.

## 14. Dependencies and sequence

- Slice A (#41) supplies the private typed document, canonical bytes, validation, and digest.
- Slice B supplies the host authenticator/approval ingress and a typed verified result, with grant issuance disconnected.
- Slice C supplies durable storage, migrations, atomic state transitions, and evidence persistence.
- Slice D connects verified authorization to durable grant issuance and handle return.
- Slice E supplies operational recovery, anti-rollback, backup/restore, key rotation, and runbooks.

The implementation order must not be collapsed. Slice B's in-memory test store is not a substitute for Slice C, and Slice B completion does not authorize production capability use.

## 15. Open implementation-planning decisions

These must be resolved before Slice B implementation approval:

1. **Supported platform/browser matrix:** identify the minimum supported Linux distribution/browser versions and verify WebAuthn support in the exact local approval origin.
2. **Origin/RP configuration:** freeze the exact loopback origin, RP ID, port policy, and service audience; test Host-header and DNS-rebinding defenses.
3. **WebAuthn library and parser:** select a maintained Rust implementation; review its algorithm support, CBOR/COSE bounds, error handling, and security advisories before adding a dependency.
4. **Attestation policy:** retain `none` unless a concrete hardware-attestation requirement and trust-root lifecycle are justified.
5. **Credential algorithm allowlist:** select interoperable public-key algorithms supported by the chosen library and intended passkey platforms.
6. **Bootstrap IPC:** specify the privileged utility, nonce handoff, peer-credential validation, and exact privilege boundary.
7. **Approval UI packaging:** define how trusted UI assets are installed, updated, and integrity-checked independently of repository content.
8. **Durable boundary:** define the fake-store contract used in Slice B and the compatibility contract Slice C must implement without changing challenge semantics.

No implementation begins until these decisions are recorded in a separate Slice B implementation plan and explicitly approved.

## 16. Assurance limitations

This is a design proposal, not implemented behavior or a production security boundary. WebAuthn proves control of a registered credential under the validated ceremony; it does not prove that the host, kernel, browser, approval client, maintainer workstation, or service is uncompromised. A trusted display is essential: a digest alone does not prove what the maintainer saw.

Slice B's in-memory challenge lifecycle cannot provide cross-process or restart-safe replay resistance. Durable one-time consumption, atomic grant issuance, evidence integrity, anti-rollback, and recovery remain later gates. No SOC 2 certification or independent security assurance is claimed.
