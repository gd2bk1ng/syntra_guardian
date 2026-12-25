# SyntraKey / Guardian Local Approval Client Security Design

**Status:** DESIGN PROPOSAL — NOT AN AUTHORIZING IMPLEMENTATION  
**Parent checkpoint:** Guardian PR #121, service foundation  
**Purpose:** Define the trust boundary before implementing a local approval client or enabling any authorization endpoint.

## 1. Security objective

An approval must be an explicit human decision over one immutable, canonical authorization document. The service must prove that:

1. the document displayed to the user is byte-for-byte the document whose digest is authorized;
2. the approval belongs to one request, one principal, one host, one purpose, one trust epoch, and one WebAuthn ceremony;
3. a valid WebAuthn assertion proves user presence and user verification for the expected RP origin and exact server-issued challenge;
4. challenge consumption, credential/revocation checks, evidence persistence, and grant issuance are serialized and durable;
5. no browser session, local socket connection, URL, cookie, or UI message by itself grants authority.

The current RP service remains non-authorizing until all gates in this document and the durable-transaction design are implemented and independently reviewed.

## 2. Separate the three roles

- **Agent:** submits a request and cannot approve it.
- **Guardian RP service:** owns canonicalization, request state, challenge issuance/verification, policy, and durable authorization.
- **Local approval client:** trusted presentation surface. It retrieves the canonical document from the service, displays it, and obtains an explicit user decision.

The browser is a WebAuthn ceremony surface only. It is not the approval authority and does not issue grants. The browser must never be able to turn an agent request into an approval merely by loading a page or making an HTTP request.

The agent and approval channels remain separate Unix-domain sockets with kernel peer credentials. The current UID checks are a first access-control layer, not proof that a particular executable or human-operated UI is trustworthy.

## 3. Approval-client transport

**Preferred direction:** a native local client communicates with the service over the dedicated approval Unix socket. It receives a read-only, immutable request snapshot and its canonical digest. It submits a decision only after an explicit user action in the trusted local UI.

Required properties:

- Agent and approval peers have distinct non-root UIDs.
- Peer credentials are checked on every accepted connection.
- Agent connections cannot consume approval-client worker capacity.
- The approval protocol is request-scoped and one-shot.
- The service, not the client, computes and retains the canonical document and digest.
- The client cannot alter the document, principal, host, purpose, policy, trust epoch, or digest.
- The approval response is bound to the exact pending request and expires.
- Repeated, stale, cross-request, or cross-principal decisions fail closed.
- No automatic approval from notifications, background tasks, command-line flags, or agent-supplied text.

### Important unresolved trust issue

A Unix peer UID does not distinguish the intended UI process from another process running under the same UID. Therefore, the service must not treat SO_PEERCRED alone as proof that the trusted UI displayed the document or that a human clicked Approve.

Before authorizing approval, choose and test a concrete OS-mediated UI-integrity mechanism. Candidate mechanisms to evaluate include a desktop-session broker with verifiable process identity or another platform-supported trusted prompt. Polkit may provide an OS-managed user/session authentication step, but it does not by itself prove that a particular application rendered the exact authorization document. Treat it only as an identity/authentication signal, never as display-integrity evidence. Polkit's own guidance says interactive authorization checks should be triggered by a user action and that general-purpose applications should not ship authorization rules. Evaluate spoofing, same-UID process injection, display-session access, headless invocation, replay, and user-session compromise. Do not silently select one based only on convenience.

### Candidate for a Debian 13 prototype: AppArmor peer-label confinement

A concrete candidate worth prototyping is a root-owned native approval-client executable attached to a dedicated AppArmor profile in enforce mode, with the RP service checking both SO_PEERCRED UID and the kernel-reported SO_PEERSEC peer label on the approval socket.

Linux documents SO_PEERSEC as returning the connected Unix peer's security context. AppArmor supports Unix-domain socket mediation and peer-label rules. This could distinguish the confined approval client from an unconfined process that happens to share its UID.

Prototype requirements:
- Install the approval client and its AppArmor profile as root-owned package files; require the profile to be loaded in enforce mode.
- Service accepts approval-channel peers only when both the configured UID and exact expected AppArmor label match. Missing, unsupported, truncated, or unexpected peer labels fail closed.
- AppArmor confines the UI's executable, libraries, plugins, filesystem access, process interactions, and network access; deny ptrace and user-writable code/library/plugin paths.
- The UI has no headless approval command, no remotely callable approve method, no untrusted plugin loading, and no approval decision sourced from command-line arguments or environment variables.
- The service sends only the immutable pending request; the UI renders the service-owned canonical document and returns a one-shot decision over the same authenticated socket.
- A same-UID process that launches the legitimate client must still receive the genuine interactive UI. It must not be able to inject a decision, alter the displayed document, preload code, or bypass the UI event path.
- If AppArmor is disabled, the profile is not enforced, or SO_PEERSEC is unavailable, the approval channel remains non-authorizing rather than falling back to UID-only trust.

This is a prototype candidate, not an accepted production design. It must be tested on the actual supported Debian 13 kernel/AppArmor configuration, including label behavior on connected AF_UNIX streams, profile transition, environment/library injection, UI automation, and same-UID adversarial processes. A successful peer-label check proves the confined process identity, not that the user understood the displayed content; document integrity and explicit UI confirmation remain separate requirements.

References: [Debian 13 unix(7), SO_PEERSEC](https://dokk.org/manpages/debian/13/manpages/unix.7.en), [AppArmor Unix socket mediation and peer labels](https://apparmor.dev/man/apparmor.d/).

If the UI-integrity mechanism cannot be demonstrated, approval remains disabled.

Reference material: [polkit architecture and authentication agents](https://www.freedesktop.org/software/polkit/docs/latest/polkit.8), [writing polkit applications and best practices](https://freedesktop.org/software/polkit/docs/latest/polkit-apps.html), and [CheckAuthorization details and user-interaction guidance](https://www.freedesktop.org/software/polkit/docs/latest/eggdbus-interface-org.freedesktop.PolicyKit1.Authority.html).

## 4. Browser ceremony: no ambient approval session

The browser is used only for WebAuthn registration/assertion. Avoid bearer credentials in browser navigation or persistent browser storage.

Prohibited:
- approval tokens or secrets in URLs, query strings, fragments, referrers, or browser history;
- cookies as approval authority;
- localStorage, sessionStorage, IndexedDB, or service-worker caches for approval credentials;
- CORS access by arbitrary origins;
- wildcard or reflected origins;
- GET requests that create, approve, consume, or mutate state;
- redirects that cross origins or weaken Host/Origin checks;
- a browser endpoint that accepts an approval decision from the agent.

Preferred protocol properties:

1. The service creates a fresh random 32-byte WebAuthn challenge and stores only its digest with the complete server-side request binding.
2. The challenge is carried in the WebAuthn options and is not treated as a bearer credential.
3. The server stores ceremony state server-side; the browser receives only the minimum options required by the WebAuthn API.
4. The verifier validates the signature, challenge, RP ID hash, exact origin, UP, UV, credential status, and applicable counter semantics.
5. The ceremony is one-purpose, one-request, short-lived, and one-time.
6. The browser cannot choose or rewrite the authorization document or its digest.
7. Cross-origin requests are rejected using exact Host and Origin policy plus Fetch Metadata where available; missing, opaque, null, malformed, or unexpected values fail closed.
8. Responses use a restrictive CSP, no third-party scripts/resources, no permissive CORS, no credentialed cross-origin fetch, and no open redirects.
9. No state-changing action is exposed through GET. POST bodies are strictly bounded and typed.
10. A ceremony identifier is a lookup handle only, never authority. Knowledge of it cannot approve a request or bypass a signature check.

A browser ceremony may be initiated only for an already approved, still-live request snapshot. The exact challenge must be bound to the immutable canonical document digest, principal, session, request, host, purpose, trust epoch, and credential identity. The final transaction must re-check revocation and trust state before issuing a grant.

## 5. End-to-end sequence (proposed)

1. Agent submits a bounded request over the agent socket.
2. Service validates the request, constructs the canonical authorization document, computes its digest, and stores a pending request.
3. Local approval client obtains the immutable document and digest from the approval socket.
4. Trusted UI-integrity mechanism establishes that the user explicitly approved the exact displayed document. The service records a short-lived, one-shot approval event bound to the pending request and digest.
5. The service creates a WebAuthn assertion ceremony for that approved request. It binds the library-generated challenge bytes to the complete request context.
6. Browser invokes WebAuthn. The browser does not hold approval authority.
7. The selected adapter verifies the assertion and returns verified credential state.
8. One serialized durable transaction re-checks request expiry, approval event, challenge, credential revocation/replacement, trust epoch, and all policy constraints; consumes the one-time events; records evidence; and issues the least-privilege grant.
9. Any failed check, ambiguous commit, process restart, or duplicate request fails closed. The client receives no capability handle unless the transaction commits successfully.

The order above is a design target, not current behavior. Approval and WebAuthn verification must be joined without a time-of-check/time-of-use gap.

## 6. Threats and required adversarial tests

| Threat | Required defense / test |
|---|---|
| Agent self-approves | Agent socket cannot invoke approval operation; attempt every protocol operation from agent UID. |
| Same-UID process impersonates UI | Prove the selected OS-mediated UI-integrity mechanism; direct socket calls and headless invocation must not approve. |
| Document substitution | Mutate every displayed field after approval; digest mismatch must reject. |
| Cross-request replay | Reuse approval event or assertion against another request/principal/host/purpose; reject. |
| Cross-origin browser request | Missing, null, malformed, attacker, sibling-port, IP-literal, and alternate-host Origin/Host cases reject. |
| DNS rebinding / Host confusion | Exact allowed Host/origin and RP ID; reject aliases and unexpected resolution paths. |
| CSRF / ambient authority | Cross-site form, iframe, image, navigation, and fetch attempts cannot mutate state or consume challenges. |
| Browser storage leakage | Inspect URL, referrer, history, cookies, storage, cache, service workers, and logs; no approval secret is present. |
| XSS / third-party script | Strict CSP; no third-party code; script injection and unsafe HTML rendering tests. |
| UI spoofing / display mismatch | UI shows canonical service-owned content, origin, principal, host, purpose, effects, and digest; adversarial rendering and truncation tests. |
| Worker exhaustion | Agent saturation does not block approval channel; per-channel limits and timeouts remain enforced. |
| Crash/restart/rollback | Expiry, restart, clock rollback, stale backup, ambiguous commit, concurrent verifier, and duplicate-consumption tests. |

## 7. Implementation gates

Do not implement an authorizing browser endpoint until all of the following are complete:

- Select and independently review the local UI-integrity mechanism.
- Finalize the immutable canonical authorization-document schema and safe display contract.
- Define the approval protocol and its one-shot server-side state machine.
- Finalize exact Host/Origin and WebAuthn RP policy for the supported Debian 13 deployment.
- Integrate the existing challenge-binding module with the exact challenge generated by the selected WebAuthn library.
- Implement durable credential state and a single serialized SQLite transaction for approval, challenge consumption, revocation checks, evidence, and grant issuance.
- Add restart, concurrency, rollback, replay, cross-origin, and UI-spoofing tests.
- Run the real browser + physical YubiKey matrix on Debian 13.
- Obtain independent security review before enabling authorization.

## 8. Current status

- **VERIFIED:** the RP service foundation is non-authorizing and has no browser HTTP listener.
- **VERIFIED:** agent and approval Unix sockets are separate; kernel peer UID checks are enforced.
- **VERIFIED:** agent and approval worker budgets are independently bounded (8 agent / 4 approval).
- **UNVERIFIED:** trusted UI process integrity, native approval UI, browser ceremony ingress, durable credential storage, atomic grant transaction, and Debian 13 deployment.
- **BLOCKED by design gate:** no approval or grant operation may be enabled until the same-UID UI impersonation problem and all implementation gates above are resolved.

This document is a security design proposal, not evidence that the proposed controls are implemented.
