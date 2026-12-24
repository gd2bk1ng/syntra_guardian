# Phase B Slice B: Authenticator and Approval Ingress Implementation Plan

**Status:** Proposed implementation plan; documentation-only; approval required before implementation
**Parent implementation plan:** PR #44, `e2dbde2224774801dd8a8e3c002bc4e581ab6bca`
**Parent design:** PR #42, amended by PR #43 at `be0a0e17b5340e90895461a0b924e2db562be0e2`
**Plan branch base:** `architecture/phase-b-slice-b-implementation-plan`
**Exact base commit:** `e2dbde2224774801dd8a8e3c002bc4e581ab6bca`
**Scope:** Host-controlled WebAuthn enrollment and approval ingress, trusted local presentation, and process-local challenge lifecycle
**Explicit boundary:** No production grant issuance, durable storage, repository operations, or autonomous engineering authority

## 1. Executive decision

Implement Slice B as a narrowly scoped host-side approval ingress around the existing private Slice A `AuthorizationDocument`. The first authenticator protocol is WebAuthn with required user verification. A trusted, host-installed approval client presents the complete immutable document, obtains an explicit maintainer gesture, and completes a fresh WebAuthn ceremony.

The three roles are deliberately separate: Guardian is the WebAuthn relying party (RP); Firefox or another tested browser is the WebAuthn client; SyntraKey is a separate FIDO2/CTAP2 authenticator. SyntraKey is intended as a reusable Syntra component for Guardian, Syntra OS, and other Linux applications. It is not the RP library, browser, or approval authority. The Linux UHID virtual-USB route is a candidate integration path, not a verified platform claim. The authenticator assertion is bound to the immutable document only because Guardian binds its fresh challenge to that exact document digest and verifies the response; SyntraKey does not itself sign or understand the full authorization document.

A successful ceremony may produce only a crate-private, non-serializable `VerifiedAuthorization` value. That value is evidence that the host ingress verified one credential ceremony against one exact document digest. It is **not** a capability handle, does not authorize an operation by itself, and remains disconnected from the capability coordinator.

Slice B uses process-local challenge and credential state for deterministic development and tests only. It does not claim restart-safe or cross-process replay resistance. Slice C must supply durable state and atomic transactions; Slice D must separately connect verified authorization to durable grant issuance.

The first release target is Debian 13 Trixie. The connected development host observed during the 2026-12-14 B0 preflight is Linux Mint 22.3; it is not accepted as evidence of Debian 13 compatibility. The Debian 13 package/browser/runtime matrix therefore remains a separate, unverified target until tests run on Debian 13 Trixie. Browser support is not inferred from the operating system or user-agent string: exact browser builds and authenticator combinations must be tested and recorded before the platform is declared supported.

## 2. Frozen scope and exclusions

### Included

- One configured maintainer principal; multiple credentials may map to that same principal.
- Local-console-only initial enrollment, credential addition, replacement, revocation, and recovery workflows.
- A dedicated host authorization service identity, separated from the agent identity.
- A narrow root-controlled bootstrap helper and authenticated local IPC handoff.
- A fixed, host-configured, loopback-only approval origin and RP ID.
- A host-installed, repository-independent approval UI that renders directly from the immutable Slice A document.
- A maintained Rust WebAuthn relying-party library behind a small internal adapter.
- Strict client-data pre-validation, bounded request parsing, and WebAuthn registration/assertion verification.
- Process-local challenge/session lifecycle, serialized one-time consumption, and revocation ordering.
- A fake/in-memory store contract, deterministic tests, sanitized outcomes, and bounded evidence events.

### Explicitly excluded

- SQLite, persistent credentials, durable challenge consumption, restart recovery, anti-rollback, backup/restore, or durable evidence.
- Connecting `VerifiedAuthorization` to `agent_capability`, the production review engine, CLI, or operation adapters.
- Filesystem write, shell/process execution, network egress, GitHub, model-provider, or repository adapters.
- Repository edits, commits, pushes, PR reviews/approvals, merges, releases, deployments, or autonomous privilege expansion.
- Multiple maintainer principals, quorum, delegation, agent identity, or a mandatory second human reviewer.
- Changes to GitHub App permissions, branch rulesets, required checks, protected branches, or `main`.
- Real maintainer credential enrollment during automated tests.
- Any SOC 2 certification or production-security claim.

## 3. Component architecture and trust boundaries

| Component | Runs as / trusts | Responsibility | Prohibited authority |
|---|---|---|---|
| Agent / model | Untrusted agent identity | Submit a task request and receive non-sensitive status | Cannot select principal/request/challenge IDs, read credentials, access approval IPC, approve, or mint authority |
| Host task adapter | Host-controlled caller with authenticated service IPC identity | Freeze the task, obtain host-generated request identity, and submit one frozen document for approval | Cannot treat agent correlation metadata as authority; agent IPC identity is rejected |
| Authorization document adapter | Host process | Accept one validated Slice A document and retain its exact immutable value, canonical bytes, and digest | Cannot reconstruct scope from display strings or mutable repository data |
| Authorization service | Dedicated non-login OS identity | Own credentials, sessions, challenges, WebAuthn verification, and revocation | Cannot issue grants or execute repository operations in Slice B |
| Approval client | Maintainer's browser; host-installed assets only | Display full scope and collect an explicit gesture | Cannot load code/assets from PRs, task text, repositories, models, or remote CDNs |
| Bootstrap helper | Privileged local-console utility | Create and hand off a one-use enrollment bootstrap authorization | Cannot expose nonce material to agent, browser JavaScript, environment, logs, or command line |
| WebAuthn adapter | Authorization service | Call the selected library's safe registration/assertion APIs | Cannot trust client-supplied verification booleans or bypass protocol validation |
| Slice B state store | In-process memory only | Deterministic state transitions and synchronization | Cannot claim persistence, crash recovery, or cross-process exclusivity |
| Slice C durable store | Not implemented in this slice | Later durable transaction boundary | Must not be simulated or claimed by Slice B |

### 3.1 Process and operating-system boundary

The authorization service must run under a dedicated non-login service account, distinct from the agent process identity. Credential records, challenge state, and service-owned secrets must be inaccessible to the agent by filesystem permissions and IPC policy.

The approval browser runs as the maintainer's desktop user and communicates with the service only through the fixed loopback HTTP origin. The browser does not read service files or bootstrap nonce material. The host task coordinator submits a frozen document through a separate authenticated local IPC channel; the service checks peer credentials and rejects the agent identity. The browser-facing HTTP API cannot create an approval request or choose a document, principal, request ID, or challenge.

A privileged local-console helper performs initial bootstrap. It communicates with the service over a narrowly scoped Unix-domain socket. The service validates peer credentials using Linux kernel-provided peer identity (for example, `SO_PEERCRED`) and accepts only the expected privileged helper identity and protocol version. Socket ownership, mode, parent-directory permissions, and lifecycle are checked. No agent-callable bootstrap endpoint exists.

If the host cannot establish a distinct service identity and enforce the IPC boundary, the service must remain disabled/non-authorizing. Same-UID operation is not an acceptable silent fallback. Root, kernel, compromised host administrator, compromised service, compromised browser, and compromised approval UI remain outside the assurance boundary.

## 4. Browser origin, RP ID, and local transport

### 4.1 Candidate configuration (not yet frozen)

The preferred candidate for the first compatibility spike is:

- Origin: `http://localhost:<fixed-configured-port>`
- RP ID: `localhost`
- Service audience: a host-generated, installation-specific opaque identifier.
- Listener: explicit IPv4 and IPv6 loopback sockets where supported; never wildcard or LAN binding.
- Host header: exact configured `localhost:<port>` authority.
- No port randomization. If the configured port is occupied, startup fails closed and reports a sanitized configuration error.

This is a candidate, not a finalized production configuration. The exact port and whether dual-stack loopback binding is reliable must be tested before implementation approval. No origin may be inferred from `Host`, `Origin`, forwarded headers, DNS, or browser input.

The standards permit potentially trustworthy loopback origins, and Chromium documents WebAuthn support for HTTP localhost origins. MDN documents localhost/loopback secure-context behavior and Firefox's localhost support. Those standards and vendor statements do not replace an end-to-end test of the exact Debian package/browser builds and the selected WebAuthn library. See the references in §14.

### 4.2 Required request checks

- Require exact configured `Origin` on state-changing browser requests.
- Require exact `Host` authority and reject unexpected hostnames, ports, user-info, paths, suffix matches, and alternate loopback spellings.
- Bind only to loopback addresses; independently verify the accepted local socket destination.
- Reject requests arriving on non-loopback interfaces.
- Apply CSRF defenses for state-changing requests, strict same-origin behavior, no permissive CORS, and Fetch Metadata checks where available. These controls are additional to—not substitutes for—the explicit session-proof and exact Origin/Host requirements below.
- **Never use HTTP cookies as approval-session credentials or as another security-sensitive session boundary on the shared `localhost` host.** Cookies are not isolated by port (RFC 6265 §8.5); `Secure`, `HttpOnly`, `SameSite`, host-only scope, and cookie-name prefixes do not create port isolation. The approval service must not set or accept a cookie as proof of an approval session, even if the browser sends one.
- A non-ambient, short-lived session proof sent explicitly in an `Authorization` header remains only the candidate described by PR #43, not a selected or implemented mechanism. Its delivery, expiry, rotation, cancellation/revocation, browser-memory handling, request/document/principal binding, and cross-origin behavior require focused security review and adversarial tests. It must not appear in URLs, query strings, referrers, persistent browser storage, or logs; CORS must remain disabled and exact configured Origin/Host checks are mandatory. A separate explicit maintainer gesture and valid WebAuthn assertion remain required. If a defensible non-ambient session mechanism cannot be demonstrated, keep the approval HTTP surface disabled/non-authorizing; do not fall back to cookies or weaker ambient credentials.
- Do not trust forwarded headers or proxy metadata.
- The HTTP surface is limited to reading an already-created session presentation and submitting a WebAuthn response for that session. It cannot create sessions, select scope or principals, mint challenges, enroll or revoke credentials, or invoke bootstrap.
- New approval requests and challenge creation are accepted only from the authenticated host task coordinator IPC peer. The service rejects requests from the agent UID and all unrecognized peers.
- Use a restrictive Content Security Policy; no third-party scripts, styles, fonts, images, or runtime assets.
- Disable embedding with appropriate response headers and frame policy.
- Use bounded request bodies and bounded concurrent connections.
- Do not use browser storage as the authority for challenge state; server-side session/challenge state is authoritative.

### 4.3 Browser compatibility gate

The implementation plan does not assert a browser support matrix yet. Before implementation approval, record exact Debian package versions and exact browser versions for at least:
- The user's installed Chromium-based browser.
- Debian's supported Firefox ESR build.
- Any additional browser only if the user explicitly wants it supported.

For each exact build, test `window.isSecureContext`, `PublicKeyCredential` availability, registration, assertion, required user verification, credential cancellation, and restart/session behavior. Test both supported loopback address families and the exact configured origin/RP ID. A browser failing any required ceremony is unsupported; there is no insecure-origin fallback.

If SyntraKey is used as the authenticator, separately verify that the exact browser build discovers the Linux UHID device, classifies it as an external/roaming USB authenticator, completes CTAP HID/CTAP2 registration and assertion, and honours required user verification. Do not request or advertise platform attachment for a virtual USB device. A dedicated physical FIDO2 key is an intended control-test path, but it is not yet validated or claimed as supported for this project. Do not rely on it as an approved fallback until the exact Debian 13/browser/key combination passes end-to-end registration and assertion with required user verification. A read-only headless local probe on 2026-12-14 observed Firefox 162.0 (firefox package 162.0+linuxmint1) and Google Chrome 159.0.8154.58 (google-chrome-stable package 159.0.8154.58-1) on Linux Mint 22.3. Both exposed the WebAuthn APIs and treated http://127.0.0.1 as a secure context. In these headless runs, isUserVerifyingPlatformAuthenticatorAvailable() resolved to false; this is not evidence about platform-authenticator availability in a normal interactive desktop session. This was an API-availability probe only: no navigator.credentials.create() or .get() call, credential creation, registration, assertion, or authenticator discovery occurred. The first-release Debian 13 package/browser matrix remains untested, and local UHID interoperability remains unverified.

## 5. WebAuthn library and cryptographic policy

### 5.1 Candidate assessment

The initial high-level relying-party candidate remains `webauthn-rs`, but version compatibility must be checked against Guardian's required MSRV and the exact published crate artifact. On 2026-12-19, the crates.io sparse index listed `webauthn-rs` 0.6.3 as the latest stable published version (published 2026-12-10). I downloaded and inspected the exact 0.6.3 `.crate` archive's normalized `Cargo.toml`: it declares `rust-version = "1.89"` and `MPL-2.0`. The exact 0.5.5 `.crate` archive declares `rust-version = "1.88"` and `MPL-2.0`. A 2026-12-22 docs.rs version-list recheck still lists 0.6.3 (2026-12-10) as the latest stable release; no later stable version is shown. This confirms that 0.6.3 is **not compatible with Guardian's current Rust 1.88 MSRV** and must not be added while that constraint remains unchanged. The project documentation states that the 0.6.x line uses RustCrypto for core cryptographic operations; the high-level `webauthn-rs` API and low-level `webauthn-rs-core` remain distinct interfaces.

Version 0.5.5 is therefore a compatibility candidate for B0 evaluation only; it is not automatically approved or selected. B0 must compare its complete dependency tree, cryptographic backend, API behavior, security advisories, license obligations, and exact-byte/parser compatibility against the 0.6.3 line. If those results do not support 0.5.5, the alternative is a separate, explicit maintainer decision to raise Guardian's MSRV to at least 1.89 and update CI/toolchain policy before adopting 0.6.3. Do not silently raise the MSRV or add either release. These registry and artifact observations are a 2026-12-19 preflight snapshot, not a completed dependency approval or proof that either release meets every Guardian-specific requirement.

SyntraKey's authenticator-side candidates are separate and are assessed in `docs/SYNTRAKEY_FOUNDATION_ASSESSMENT.md`. They are not alternatives to Guardian's relying-party library. Do not implement WebAuthn cryptography manually and do not depend directly on the low-level `webauthn-rs-core` API.

Before adding any dependency, the implementation PR must record:
- Exact crate version and license review.
- Current maintenance/release activity and Rust version requirements.
- Security advisory and known-vulnerability review for the crate and transitive dependency graph.
- Public API review for registration, assertion, required UV, `attestation=none`, user-handle semantics, backup flags, and credential serialization.
- Parser limits and exact raw client-data handling.
- Supported COSE algorithms and cryptographic implementation.
- Error behavior and whether any error leaks credential or challenge data.
- Whether the library can enforce the Guardian origin, `crossOrigin`, `topOrigin`, and duplicate-key requirements without weakening its own verification.
- Test vectors and interoperability results on the supported browser matrix.

Do not enable optional library features that weaken user verification or move authentication state into client-controlled storage. Registration/authentication state must remain host-side.

### 5.2 Provisional algorithm direction

Start the compatibility evaluation with ES256 (COSE `-7`) as the baseline candidate. Consider EdDSA (COSE `-8`) only if the selected library and intended authenticators pass the same interoperability and security tests. Do not enable RS1, SHA-1, unknown algorithms, or arbitrary client-selected algorithms. The final allowlist is an explicit implementation-plan gate and must match the actual selected library configuration; it must not be inferred from browser-supplied values.

Attestation conveyance remains `none`. No hardware-backed, device-unique, or manufacturer identity claim is permitted. Synced passkeys and zero/non-monotonic signature counters must be handled according to WebAuthn semantics, not rejected by a simplistic strictly-increasing counter rule.

### 5.3 Strict client-data parser boundary

The verifier must accept valid unknown members and arbitrary JSON member ordering, reject duplicate member names and malformed/ambiguous input, and preserve the exact received `clientDataJSON` bytes for signature verification.

The implementation must not parse into a generic map that silently discards duplicate keys. Use a bounded duplicate-detecting parser/preflight that:
- Checks byte length before parsing.
- Requires one complete JSON object, valid UTF-8, correct required-member types, and no trailing non-whitespace data.
- Rejects duplicate names at every object depth.
- Tolerates unknown members and arbitrary order.
- Enforces exact configured origin, expected ceremony type, exact challenge, `crossOrigin` absent/false only, and no `topOrigin` member for this non-embedded client.
- Retains the original raw bytes and passes those exact bytes into the library's cryptographic verification path.

A preflight parser must not become an alternate WebAuthn verifier. The selected library remains responsible for protocol and cryptographic validation. Before selecting it, prove that the adapter can apply the stricter Guardian parser policy without reconstructing or changing the signed bytes. If the library API does not expose a safe way to preserve and verify the original bytes, stop and reassess the library rather than bypassing its safe API.

### 5.4 SyntraKey authenticator boundary (separate component; not selected)

SyntraKey is the proposed reusable Syntra-side FIDO2/CTAP2 authenticator. It is distinct from the WebAuthn RP library selected by Guardian and is not a dependency of the Guardian approval service in this slice.

- The initial Linux integration candidate is a separate Rust service that exposes a virtual external/roaming FIDO2 authenticator through Linux UHID and standard CTAP HID. The browser remains an ordinary WebAuthn client; no browser fork or custom extension is required by this design.
- The service must not host Guardian's RP endpoints, create Guardian challenges, choose authorization scope, approve Guardian tasks, or decide whether an assertion authorizes an operation. Guardian alone owns the RP challenge, exact origin/RP ID, challenge-to-document-digest binding, credential-to-principal mapping, signature verification, challenge consumption, and authorization decision.
- A virtual USB authenticator must not advertise itself as a platform authenticator. Do not require `authenticatorAttachment: platform`, set the CTAP platform flag, or claim a physical security-key touch. Browser-visible attachment and transport values must be established by exact Firefox and Chromium tests.
- Guardian's trusted UI continues to render the full immutable Slice A document and obtain the explicit approval gesture. The SyntraKey assertion is bound to that display only through Guardian's one-time challenge-to-document-digest relationship; the authenticator does not independently inspect the complete document.
- SyntraKey must enforce actual user verification and user presence for the requested operation. The current leading candidate path is CTAP2 ClientPIN plus a separately defined explicit local-presence interaction. Never copy an example that auto-accepts UP or UV, and never advertise UV when the chosen mechanism has not actually verified the user. A software-generated UP response is not equivalent to a physical button.
- The `/dev/uhid` device node must be controlled by a dedicated service identity. Do not grant the agent or every desktop user broad write access to the device node or management IPC. The exact service identity, udev/ACL rule, IPC protocol, and service sandbox remain B0/independent SyntraKey design gates.
- Credential key generation/signing, credential metadata storage, PIN state, and persistence require separate reviewed boundaries. A key-provider interface does not prove TPM support. Do not claim TPM-backed or hardware-backed keys until a real provider and the exact supported hardware path are implemented and tested.
- A dedicated physical FIDO2 security key is the intended external/roaming control-test path, but it is not yet validated or claimed as supported for this project. Do not describe it as an acceptable fallback until the exact Debian 13/browser/key combination passes end-to-end registration and assertion with required user verification. SyntraKey remains a separate optional future authenticator, not a prerequisite for Guardian's WebAuthn design.

The read-only candidate comparison is recorded in `docs/SYNTRAKEY_FOUNDATION_ASSESSMENT.md`. It found `soft-fido2` to be the closest functional UHID/ClientPIN reference but AGPL-3.0-licensed and not approved for production adoption; `passkey-rs` is permissively licensed but currently lacks the needed virtual UHID transport and CTAP2 ClientPIN support. No SyntraKey crate, source, or dependency is selected by this plan. A separate explicit approval is required before creating a SyntraKey repository or prototype.

## 6. Internal interfaces and data ownership

All interfaces remain crate-private. No public API, CLI flag, environment-variable configuration, or deserialization entry point is added in Slice B.

Proposed conceptual interfaces (names may change during implementation, semantics may not):

| Interface | Required responsibility | Key invariant |
|---|---|---|
| `HostApprovalConfig` | Validated immutable origin, RP ID, audience, service identity, authenticated coordinator peer identity, limits, and one principal | Constructed only from host-controlled configuration |
| `AuthorizationDocumentInput` | Borrow or own the validated Slice A document | One exact immutable document instance is used throughout |
| Absolute expiry policy | Validate the canonical UTC expiry before presentation/session creation | Trusted UTC; maximum remaining TTL 3,600,000 ms; no document rewrite; exact expiry/digest pinned |
| `ApprovalSession` | Bind request ID, principal, document version/digest, session ID, and expiry | Created only from an authenticated host-coordinator IPC request; host-generated identifiers only |
| `WebAuthnAdapter` | Start/finish registration and assertion through the selected safe library | No caller-supplied “verified” flags |
| `CredentialRecord` | Credential ID, public key/algorithm, principal mapping, RP ID, status, backup metadata, and bounded provenance | Private key material never stored |
| `ChallengeRecord` | Random challenge, request/session/principal binding, exact document digest, purpose, host/audience/trust epoch, origin/RP ID, expiry, and lifecycle | One challenge for one frozen document and one ceremony |
| `ApprovalStore` | Narrow state operations for credentials, challenges, sessions, and revocation | Slice B implementation is memory-only |
| `VerifiedAuthorization` | Private-constructor result containing minimum verified facts and document digest | Not serializable, forgeable, or usable as a capability |
| `ApprovalEvidenceSink` | Bounded in-memory event collection for tests and diagnostics | No durable/tamper-resistant audit claim |

The exact Rust trait signatures are to be proposed in the implementation PR after the library API review. Avoid designing a generic plugin framework or public extension API for this one fixed authenticator.

### 6.1 Document and digest identity

The approval ingress accepts a validated Slice A document and obtains its schema version, canonical bytes, and raw 32-byte digest once. The same immutable value is used for:
1. UI rendering.
2. Challenge record creation.
3. WebAuthn challenge issuance.
4. Assertion verification and challenge consumption.
5. Construction of the private verified result.

No mutable DTO, display string, agent summary, or independently reconstructed document may replace it. If any authority-bearing field changes, the session and challenge are invalidated and a new document must be presented and approved.

### 6.2 Verified result

The result contains only:
- Host-generated request ID.
- Principal ID and credential reference.
- Document schema version and exact 32-byte digest.
- Challenge ID and host-generated authorization-event ID.
- Purpose, host ID, audience, and trust epoch.
- Verification timestamp and bounded verification provenance.

It has private fields, no public constructor, no `Deserialize` implementation, and no agent-controlled construction path. Its type must not implement or imply a capability handle. Slice B must not pass it to the capability coordinator or production review path.

## 7. State machines and synchronization

### 7.1 Enrollment

`Unenrolled -> BootstrapPending -> RegistrationPending -> CredentialActive -> EnrollmentVerified`

Any malformed response, wrong host/principal, replayed/expired nonce, duplicate credential ID, unsupported algorithm, interrupted transaction, or failed assertion leaves the service non-authorizing. The initial credential must complete a fresh assertion before the in-memory test service reports enrollment verified.

### 7.2 Assertion and challenge

`Created -> AssertionVerified -> InMemoryConsumed`

Alternative terminal transitions from `Created`: `Expired` or `Invalidated`. A failed assertion does not produce a verified result. Repeated attempts follow bounded retry policy; a consumed, expired, invalidated, or replaced challenge can never return a result.

### 7.3 Credential and principal lifecycle

- Credential: `PendingRegistration -> Active -> Revoked`.
- Principal: `Unenrolled -> Active -> Revoked`.
- Credential addition/replacement requires an assertion from an existing active credential plus proof of the new credential.
- Revocation invalidates all challenges and sessions that could use the revoked credential/principal.
- Lost-credential recovery is local-console-only and remains non-authorizing until fresh enrollment is verified. Durable revocation, trust epoch, grant revocation, and anti-rollback are Slice C/E requirements, not Slice B guarantees.

### 7.4 One serialization boundary

One in-process synchronization boundary must serialize:
- Challenge lookup and state validation.
- Credential/principal active-state revalidation.
- Assertion completion decision.
- Challenge transition to consumed.
- Verified-result creation.
- Credential/principal revocation and challenge invalidation.

The implementation must not hold a global lock while performing unbounded parsing or expensive cryptographic work. Instead, perform bounded parsing and cryptographic verification against immutable snapshots, then reacquire the serialization boundary and revalidate challenge/session/credential/principal state before the single consume transition. Revocation and consume must use the same state lock/version protocol so a stale snapshot cannot authorize after revocation.

For a race, the lock-protected state transition determines the order:
- If revocation/invalidation wins first, assertion completion returns no result.
- If consume wins first, the result is the one in-process authorization event; subsequent revocation cannot retroactively erase that already returned result, and Slice B must not imply otherwise.

Poisoned synchronization state, counter exhaustion, inconsistent maps, or inability to record the transition fails closed. No panic recovery may manufacture success or silently refund a consumed challenge.

### 7.5 Absolute authorization-document expiry and durable grant boundary

The canonical document's non-zero expiry field is only a structural check. Before first host-side admission or display, obtain a trusted UTC reading and require now_utc_ms < expires_at_utc_ms and expires_at_utc_ms - now_utc_ms <= 3,600,000 using checked arithmetic. The initial maximum remaining authorization lifetime is 60 minutes; shorter windows are valid. Reject expired or over-limit documents before creating a session or challenge. Do not shorten or rewrite the canonical document: bind the exact expiry and digest through presentation, session, challenge, assertion, and eventual grant. Increasing this ceiling requires a separate B0 security review and updated deterministic boundary tests.

After bounded parsing and cryptographic assertion verification, reacquire the same process-local serialization boundary used for credential/principal revalidation and challenge consumption. Obtain trusted UTC at that final decision point and require now_utc_ms < expires_at_utc_ms. Equality is expired and must produce no VerifiedAuthorization result. This check is independent of the two-minute monotonic challenge deadline; the monotonic clock cannot extend absolute document validity.

Slice D must independently repeat the absolute expiry check inside the serialized durable transaction that consumes the authorization event and creates the grant, after acquiring the transaction serialization boundary and immediately before inserting/activating the grant. Require now_utc_ms < expires_at_utc_ms; equality aborts issuance with no grant, grant-issued evidence, or returned handle. The effective persisted grant expiry must be the earlier of the host-configured grant TTL deadline and the canonical document expiry. If the storage/adapter cannot enforce that upper bound exactly, reject issuance. Every later operation must reject when now_utc_ms >= persisted_grant_expires_at_utc_ms. A prior Slice B verified result never permits a late grant.

Trusted UTC availability, consistency, rollback, and uncertainty policy remain B0 decisions. If trusted time is unavailable, inconsistent, uncertain, or rollback-suspect at admission, assertion decision, durable issuance, or later operation, fail closed. No trusted-time implementation or durable grant service is claimed by this plan; those remain explicit implementation and verification gates.

## 8. Bootstrap, credential replacement, and recovery implementation

### 8.1 Initial bootstrap

1. Service starts stopped or explicitly non-authorizing.
2. Maintainer uses local console and fresh OS privileged authentication.
3. Root helper creates a CSPRNG-generated, one-use nonce with a short expiry and binds it to the host and the one configured principal.
4. Nonce is stored root-owned and unreadable by the agent and service account except through the narrow helper handoff.
5. Helper authenticates the service peer and transfers a one-time enrollment authorization over the protected local socket. No nonce is passed through command-line arguments, environment, browser JavaScript, agent messages, logs, or remote endpoints.
6. Service validates host, principal, expiry, and one-use state, then begins WebAuthn registration.
7. Synthetic/test flow records activation only in the in-memory fake store. It does not enable production authorization.
8. A fresh assertion with the newly registered credential completes the in-memory test lifecycle.

Because durable nonce consumption and credential activation cannot be made crash-safe in Slice B, the bootstrap implementation must be explicitly test/development-only and must not be exposed as a production enrollment command.

### 8.2 Routine credential change

Require an existing credential assertion and new credential proof, bound to one host-generated enrollment transaction and the same principal. In the Slice B in-memory model, activate the new credential and retire the old one as one serialized transition. Tests must prove failures leave the old credential active and the new one inactive. Durable atomicity remains Slice C.

### 8.3 Lost credential

There is no agent-callable endpoint, email reset, recovery token in a prompt, or silent alternate authenticator. The operational design is local-console-only. Slice B may model the transition with fake state but must not claim it can safely recover a real installation. Production recovery is blocked until durable trust-epoch advancement, credential/grant revocation, key rotation, and anti-rollback are implemented and verified in later slices.

## 9. Trusted approval UI and presentation

The UI is installed and updated as part of the trusted Guardian package, independent of the target repository. It has no dynamic scripts, styles, HTML, links, or assets from repository content, PR descriptions, model output, or remote services.

Render directly from the immutable typed document. Display every field required by the Slice A presentation contract:
- Request/task identity, purpose, task summary, principal, host, and audience.
- Numeric IDs and exact names for base and candidate repositories.
- Full base/candidate commits and refs.
- Every operation, every exact allowed path, and all per-operation/aggregate budgets.
- Network egress policy and complete allowlist.
- Secret-visibility class.
- Trusted base-policy identity, version, and digest.
- Expiry, trust epoch, schema version, and full document digest.
- Explicit statement that this approval does not authorize merge, release, or deployment.

Untrusted text must be inert, visibly distinguished, and protected against bidirectional/invisible-character spoofing. Do not silently normalize or alter digest-bound content. Display suspicious controls visibly or reject the approval presentation; never silently strip characters. No authority-bearing field may be clipped, truncated, hidden, or collapsed-only. If the full scope cannot be displayed, approval is blocked.

B8 presentation-integrity invariant: the trusted renderer must treat all task/repository-controlled strings as inert data, apply bidi isolation between untrusted text and trusted labels, and visibly escape or reject control/default-ignorable characters that could change visual order or disappear. At minimum, tests cover U+202E, U+2066 through U+2069, and U+200B, plus HTML/Markdown/script payloads. Compare the immutable document, canonical byte sequence, and digest before and after presentation/escaping and assert byte-for-byte/digest equality. The renderer operates on a separate presentation representation; it must never normalize, strip, rewrite, or serialize a replacement authorization document. If a supported browser/rendering engine cannot meet this invariant, the service remains non-authorizing.

The explicit confirmation action must name the task and clearly state that the displayed scope is being approved. Page load, focus, notification, keyboard shortcut from another process, agent request, or successful authentication without the pending explicit gesture is not approval.

## 10. Resource limits, errors, and evidence

All limits are host-configured constants or validated host configuration, not agent-selectable values. Initial values must be justified and recorded in the implementation PR.

At minimum bound:
- Registration/assertion body bytes and decoded WebAuthn field sizes.
- JSON/CBOR/COSE parser depth, collection counts, and allocation.
- Outstanding challenges per host, principal, request, and session.
- Pending enrollment transactions and active sessions.
- Concurrent connections and cryptographic verification work.
- Attempts per session/principal with bounded backoff that cannot be trivially weaponized by the agent into permanent maintainer lockout.
- Challenge lifetime using a monotonic clock; default target remains two minutes unless compatibility testing justifies another short value.

Sanitized error categories should distinguish configuration unavailable, unsupported browser/origin, malformed input, ceremony rejected, credential inactive, challenge expired/invalidated/consumed, rate limited, and internal state unavailable. Do not reveal whether an unknown credential ID belongs to another principal.

Never log raw assertions, raw client data, attestation objects, private material, challenge secrets, bootstrap nonce, full user handles, or unnecessary identifying metadata. In-memory evidence records may include event type, host-generated opaque IDs, bounded reason code, timestamps, and document digest. This is test/diagnostic evidence only; it is not a durable or tamper-resistant audit log.

## 11. Adversarial verification plan

Tests use synthetic credentials, deterministic clocks, fake host configuration, and an isolated fake store. No real maintainer credential, paid API, live GitHub request, or external service is required.

| Test group | Required cases | Acceptance |
|---|---|---|
| Config/origin | Invalid origin, wildcard/suffix matching, wrong scheme/host/port, Host mismatch, user-info/path, trailing dot, alternate loopback spelling, non-loopback bind, port collision | Startup or request fails closed |
| Secure context | Exact browser build, `isSecureContext`, WebAuthn API presence, localhost origin, RP ID, IPv4/IPv6 | Only explicitly tested combinations supported |
| Client JSON | Reordered keys, unknown members, duplicate known/unknown keys at nested depths, invalid UTF-8, malformed JSON, wrong types, trailing data, size/depth overflow | Extensible valid JSON accepted; ambiguous/malformed input rejected |
| Origin / embedding | crossOrigin=true; crossOrigin with null/string/number/other non-boolean types; any topOrigin member; iframe or embedded-client attempt; wrong scheme/host/port and origin near-miss | No verified result; initial client accepts only crossOrigin absent or boolean false and rejects topOrigin/embedding |
| Raw signature bytes | Re-serialization attempt, altered clientDataJSON bytes, duplicate-key preflight, library adapter input | Original bytes reach cryptographic verification unchanged |
| Registration | Wrong type/challenge/origin/RP hash/user handle, duplicate credential ID, invalid attestation, unsupported COSE key/algorithm, malformed CBOR | No credential activation |
| Assertion | Wrong type/challenge/origin/RP hash/session/principal/digest, invalid signature, missing UP/UV, inactive/revoked credential, mismatched present userHandle | No verified result |
| Passkey semantics | Absent userHandle where valid, zero/non-monotonic counters, backup-eligible/state combinations | Standards-compatible behavior; no simplistic counter rejection |
| Document binding | Mutate each authority-bearing field between presentation and assertion: task, repositories, commits, refs, paths, operations, budgets, egress, secret visibility, policy identity/digest, expiry, trust epoch | Old challenge invalidated; fresh presentation/approval required |
| Absolute expiry / B7 | Expired admission; exactly 60 minutes remaining; 60 minutes + 1 ms; trusted time unavailable/uncertain/inconsistent/rollback-suspect at admission, assertion serialization, durable grant transaction, or later operation; assertion now equals document expiry; grant transaction now equals document expiry; expiry between assertion and grant transaction; proposed grant TTL exceeds document expiry; later operation at persisted grant expiry equality | Reject expired/over-limit admission; strict equality rejection at assertion and grant transaction; no grant/evidence/handle after expiry; persisted grant expiry capped at document expiry or issuance rejected; later operation rejected at equality |
| UI integrity (B8) | HTML/Markdown/script injection; explicit bidi/vector cases U+202E (right-to-left override), U+2066–U+2069 (isolate controls), U+200B (zero-width space); other bidi controls and default-ignorable formatting; long strings; clipping, truncation, collapsed content; trusted-label reordering | Render untrusted strings as inert text, bidi-isolate them from trusted labels, and visibly escape the listed controls or reject the presentation. Tests must prove no trusted label/scope can be visually reordered or concealed. Rendering/escaping must not mutate the immutable AuthorizationDocument, canonical bytes, or digest; the digest before and after presentation must be identical. If faithful safe presentation cannot be established, approval is blocked. |
| Bootstrap/IPC | Wrong peer UID, wrong socket owner/mode, nonce replay/expiry/wrong host/principal, agent access, interrupted helper/service | No credential activation |
| Session/CSRF | Cross-origin POST; absent/wrong Origin; hostile Host; CSRF; session replacement; browser navigation; cookie set/sent by a second localhost port regardless of cookie attributes; ambient Cookie without explicit session proof; missing, stale, expired, wrong-session, wrong-request, wrong-principal, or wrong-document Authorization proof; cross-origin form/navigation without Authorization header; hostile origin without CORS grant | No approval and no verified result; cookies never authenticate sessions; missing or mismatched non-ambient proof rejected |
| Session-proof lifecycle / secrecy | Proof appears in URL/query/fragment, Referer, localStorage/sessionStorage/IndexedDB, browser console, application/error/crash logs; cancellation; proof rotation; credential/principal revocation; session replacement; authorization-scope/document-digest change while browser remains open; trust-epoch change while browser remains open; reuse after invalidation; proof bound to wrong host or challenge | Proof is never disclosed in URL/referrer/persistent storage/logs; cancellation, rotation, revocation, replacement, scope change, trust-epoch change, wrong host, or wrong challenge makes the old proof unusable; no verified result |
| Concurrency | Two assertions on one challenge, assertion racing revocation, scope invalidation racing assertion, duplicate enrollment | At most one verified result; deterministic ordering |
| Failure | Parser/library/clock/store failure, poisoned lock, counter exhaustion, inconsistent state, process restart | No result; no claim of restart-safe replay protection |
| Privacy | Error/log capture for malformed and valid flows | No raw credential/challenge/bootstrap secrets emitted |

Where browser-native authenticator automation is available, use a virtual authenticator in an isolated test browser profile. Never automate against or record a real maintainer credential. If the selected browser has no safe virtual-authenticator test facility, separate protocol unit tests from a documented manual compatibility check; do not weaken production checks to make tests pass.

Every acceptance-matrix row in PR #43 must map to one or more named tests. Any untested row remains explicitly open; test count alone is not the acceptance criterion.

## 12. Implementation sequence and review gates

The implementation PR must follow these ordered stages. Each stage has a stop condition; later stages do not begin when an earlier gate fails.

### B0 — Compatibility and dependency preflight

- Record Debian package versions and exact Chromium/Firefox builds.
- Run a no-secret localhost secure-context/WebAuthn capability probe.
- Test candidate origin/RP behavior using a browser virtual authenticator.
- Revalidate the current `webauthn-rs` release, declared Rust MSRV, license, advisory status, parser behavior, algorithm support, and complete transitive dependency tree.
- Resolve the current MSRV incompatibility explicitly: evaluate the Rust-1.88-compatible 0.5.5 line without assuming approval, or obtain separate approval to raise Guardian's MSRV to at least 1.89 before considering 0.6.3.
- Complete the read-only SyntraKey candidate/role review recorded in `docs/SYNTRAKEY_FOUNDATION_ASSESSMENT.md`; do not add an authenticator dependency or begin a SyntraKey prototype in B0.
- Test the exact browser build's interaction with a virtual UHID FIDO2 device if available; classify virtual USB as external/roaming, verify CTAP2 ClientPIN/required UV and real user-presence behaviour, and retain a physical FIDO2 key as a comparison.
- Record the SyntraKey licence decision as unresolved until AGPL compatibility or a permissive foundation is explicitly reviewed and approved.
- Freeze origin, RP ID, port, service audience, RP library version, and algorithm allowlist.

**Gate:** written evidence and explicit approval of all frozen values. No source/dependency changes before this gate.

### B1 — Private host configuration and protocol types

- Add crate-private validated host configuration and closed error/state types.
- Add host-generated opaque identifier and CSPRNG challenge handling.
- Define internal interfaces and fake-store contract.
- Keep all types disconnected from CLI, review engine, and capability coordinator.

**Gate:** unit tests prove invalid config, agent-controlled identifiers, invalid state transitions, and malformed scope fail closed.

### B2 — WebAuthn adapter and strict client-data gate

- Add the selected WebAuthn dependency only after B0 approval.
- Implement the safe high-level adapter for registration and assertion.
- Add duplicate-detecting, bounded client-data preflight preserving raw bytes.
- Enforce exact origin, challenge, ceremony, `crossOrigin`, and `topOrigin` policy.
- Enforce required UV and explicit algorithm allowlist.

**Gate:** protocol vectors, malformed-input corpus, and adapter tests prove the exact original signed bytes reach verification; no custom cryptography.

### B3 — In-memory challenge, credential, and revocation lifecycle

- Implement fake/in-memory store with one serialization boundary.
- Implement enrollment, assertion completion, one-use challenge consumption, invalidation, credential replacement, and revocation.
- Construct the non-serializable verified result only after the final locked revalidation/consume transition.
- Fail closed on poisoned state, counter exhaustion, and inconsistent records.

**Gate:** adversarial race tests prove at most one result and deterministic revocation ordering. Explicitly test process-local limitation.

### B4 — Trusted local approval client and loopback service

- Package repository-independent UI assets.
- Implement fixed loopback listener, Host/Origin/CSRF checks, CSP, frame policy, bounded bodies, and session binding.
- Render the immutable document and require an explicit gesture before assertion completion.
- Keep agent IPC unable to complete or approve a ceremony.

**Gate:** UI injection/display tests and hostile-origin/Host/loopback tests pass; no scope field can be hidden.

### B5 — Bootstrap and credential lifecycle test harness

- Implement test-only host helper/IPC boundary or a narrowly isolated harness that validates peer credentials and one-use bootstrap semantics.
- Test initial enrollment, fresh assertion, credential addition/replacement, revocation, and lost-credential blocked state.
- Do not expose production enrollment or recovery commands while durable state is absent.

**Gate:** wrong UID, nonce replay/expiry, interruption, and agent access tests all fail closed.

### B6 — Full adversarial matrix and platform verification

- Map every PR #43 acceptance row to named tests.
- Run all existing project gates plus the new targeted suites.
- Run RP-side virtual-authenticator browser tests on the exact supported Debian/browser builds, using a test-only virtual authenticator or the separately approved SyntraKey prototype if one exists.
- Verify the virtual device does not claim platform attachment, and prove no UP/UV auto-approval or insecure fallback is possible.
- Review dependency tree, licences, advisories, binary/package contents, and logs for sensitive data.

**Gate:** all required cases pass or are explicitly listed as blocked; no unsupported platform claim.

### B7 — Isolation and non-authority proof

- Demonstrate by code structure and tests that no call path exists from the verified result to grant issuance or repository operations.
- Confirm no new CLI flags, environment switches, production credentials, GitHub calls, model calls, or side effects.
- Confirm Slice B state is process-local and the service cannot enable production authorization.

**Gate:** final review confirms the implementation remains a non-authorizing prototype. Slice C design/implementation and separate approval are still required before durable enrollment or production operation.

## 13. Resource, build, and change-management constraints

- Keep the dependency footprint minimal; no web framework or async runtime is added solely for convenience without a documented need and review.
- Prefer a small synchronous loopback server or the smallest already-supported HTTP component if it meets the threat model. Do not add a large framework stack without measured justification.
- No telemetry or external service dependency.
- Tests are offline and deterministic by default.
- Use `CARGO_BUILD_JOBS=2` for local verification on the 8 GB development machine.
- Required Rust gates: `cargo fmt --all -- --check`, `CARGO_BUILD_JOBS=2 cargo check --all-targets --locked`, `CARGO_BUILD_JOBS=2 cargo test --all-targets --locked`, and `CARGO_BUILD_JOBS=2 cargo clippy --all-targets --all-features -- -D warnings`.
- Run `git diff --check` and any repository-configured documentation checks. Do not invent a Markdown lint command if the repository has no configured tool.
- Preserve unrelated local/untracked evidence. No clean/reset/stash-pop or broad formatting outside the changed files.
- Work on a dedicated implementation branch stacked on the approved plan only after explicit implementation approval. Draft PR; no merge without separate authorization.

## 14. Dependencies and downstream contract

| Slice | Responsibility | Slice B dependency |
|---|---|---|
| A | Typed canonical authorization document, validation, encoding, digest | Existing private `AuthorizationDocument`; no reimplementation |
| B | Host WebAuthn enrollment/approval ingress and process-local challenge lifecycle | Produces only a verified, non-capability result |
| C | Durable SQLite state, schema/migrations, atomic challenge/event consumption, durable evidence, anti-rollback | Must preserve Slice B semantics and make replay/revocation crash-safe |
| D | Durable grant issuance and opaque capability handle return | Consumes verified authorization only inside one durable transaction |
| E | Operational recovery, backups, key rotation, anti-rollback, runbooks | Must define production recovery and fail-closed operations |

Slice B completion does not close Slice C/D/E, authorize real repository operations, or grant the autonomous agent shell, filesystem, network, GitHub, commit, push, review, merge, release, or deployment authority.

## 15. Approval checklist and unresolved gates

Before Slice B implementation begins, the maintainer must explicitly approve:
- [ ] Exact Debian and browser support matrix, with exact build identifiers.
- [ ] Exact origin, RP ID, listener addresses, fixed port, Host policy, and service audience.
- [ ] Selected WebAuthn RP crate/version, licence, advisory review, API review, parser strategy, and dependency tree.
- [ ] Explicit separation between Guardian's RP role and SyntraKey's authenticator role; SyntraKey remains optional and separately approved.
- [ ] Exact browser-to-UHID interoperability and external/roaming attachment classification, or explicit deferral, with a physical FIDO2 key recorded only as an intended but unvalidated control-test path until the exact Debian 13/browser/key ceremony passes.
- [ ] SyntraKey licence/foundation decision and real UP/UV/key-protection model; no TPM, biometric, hardware, or certification claim without evidence.
- [ ] Exact COSE algorithm allowlist and attestation policy.
- [ ] Service account, helper identity, Unix socket path/ownership/mode, peer-credential checks, and bootstrap protocol.
- [ ] Approval UI packaging/update-integrity boundary and full-document rendering contract.
- [ ] Internal Rust interface signatures and fake-store state semantics.
- [ ] Resource limits, error taxonomy, evidence fields, and privacy review.
- [ ] Named tests covering every PR #43 adversarial acceptance row.
- [ ] Confirmation that no durable replay resistance, production grant issuance, or repository operation is included.

The following remain intentionally unresolved until B0 evidence is collected: exact browser versions, exact port/origin configuration, final library version and Rust/MSRV compatibility path (0.5.5 under current Rust 1.88, or a separately approved MSRV increase for 0.6.3), final algorithm set, exact HTTP server implementation, exact IPC socket path/protocol, package paths, and concrete Rust interface signatures. They are not guessed in this plan.

**This plan does not authorize Slice B implementation.** It authorizes design review of the plan only. Source changes, dependency additions, credential handling, UI/service implementation, and runtime integration require a separate explicit maintainer approval after the unresolved gates are answered.

## 16. References

- [W3C Web Authentication: An API for accessing Public Key Credentials, Level 3](https://www.w3.org/TR/webauthn-3/) — protocol, client data, origin, registration, assertion, and authenticator data requirements.
- [W3C Secure Contexts](https://www.w3.org/TR/secure-contexts/) — potentially trustworthy loopback origins and secure-context requirements.
- [MDN Secure Contexts](https://developer.mozilla.org/en-US/docs/Web/Security/Defenses/Secure_Contexts) — localhost/loopback behavior and `isSecureContext` feature detection.
- [Chromium: Origins that support WebAuthn](https://chromium.googlesource.com/chromium/src/+/refs/heads/main/content/browser/webauth/origins.md) — Chromium's documented localhost WebAuthn origin handling.
- [webauthn-rs 0.6.3 documentation](https://docs.rs/webauthn-rs/0.6.3/webauthn_rs/), [normalized crate manifest](https://docs.rs/crate/webauthn-rs/0.6.3/source/Cargo.toml), and [crates.io version page](https://crates.io/crates/webauthn-rs/0.6.3) — latest published stable candidate rechecked on docs.rs 2026-12-22 (0.6.3 published 2026-12-10); exact published archive inspected 2026-12-19 declares Rust 1.89 and MPL-2.0, so it does not satisfy Guardian's current Rust 1.88 MSRV.
- [webauthn-rs 0.5.5 manifest](https://docs.rs/crate/webauthn-rs/0.5.5/source/Cargo.toml) and [crates.io version page](https://crates.io/crates/webauthn-rs/0.5.5) — exact published archive declares Rust 1.88 and MPL-2.0; B0 evaluation candidate only, not selected or approved.
- [SyntraKey foundation assessment](SYNTRAKEY_FOUNDATION_ASSESSMENT.md) — read-only role separation, candidate comparison, licensing, functional gaps, and independent implementation gates.
- [soft-fido2](https://github.com/pando85/soft-fido2) — CTAP2 authenticator, Linux UHID, ClientPIN, and key-provider reference; not an approved dependency.
- [1Password passkey-rs](https://github.com/1Password/passkey-rs) — permissively licensed authenticator-side library; its current Linux transport is HIDRAW client-side, not a UHID virtual authenticator.
- [Linux UHID documentation](https://docs.kernel.org/hid/uhid.html) — kernel userspace HID interface underlying the proposed virtual-device path.
- [Debian 13 Trixie release notes](https://www.debian.org/releases/trixie/release-notes) — Debian browser support context; exact installed package versions still require local verification.

## 17. Design acceptance criteria

The plan is ready for implementation approval only when:
- Architecture preserves the one-maintainer model and host-only authorization provenance.
- The WebAuthn RP, browser client, and FIDO2 authenticator roles are distinct; Guardian retains the RP challenge/document binding and authorization decision.
- A virtual UHID authenticator is external/roaming, does not claim platform or hardware assurance, and requires tested UP/UV behaviour.
- WebAuthn is delegated to a reviewed safe library; no custom cryptographic implementation is proposed.
- Exact signed client-data bytes, duplicate-key rejection, origin rules, required UV, and passkey semantics are testable.
- The trusted UI presents the exact immutable Slice A document and cannot load repository-controlled code.
- Bootstrap and service identity boundaries are explicit and do not silently downgrade.
- Challenge consumption and revocation have one defined process-local serialization boundary.
- The verified result cannot be forged, deserialized from agent input, or used as a capability.
- Every adversarial acceptance case maps to a test.
- Process-local limitations and Slice C/D/E dependencies remain explicit.
- No implementation, production authority, merge, or release permission is inferred from plan acceptance.


## 18. B0 compatibility preflight evidence snapshot — 2026-12-14

**Status: PARTIAL / BLOCKED.** This is a read-only compatibility and dependency preflight, not implementation approval or dependency selection.

### 18.1 Host and exact browser builds

- The connected development rig is Linux Mint 22.3 Zena (Ubuntu Noble base), x86_64, kernel 7.0.0-44-generic. This is not Debian 13 Trixie. Debian 13 remains the intended first-release target; its package/browser matrix has not been exercised on this host.
- Host rustc/cargo are 1.99.1. Installed rustup toolchains are stable (1.99.1) and 1.85.0; Rust 1.88 is not installed locally. The host toolchain therefore cannot independently establish the Guardian Rust 1.88 MSRV build.
- Firefox is /usr/bin/firefox, version 162.0, package firefox version 162.0+linuxmint1, sourced from the Linux Mint Zena upstream repository.
- Google Chrome is version 159.0.8154.58, package google-chrome-stable version 159.0.8154.58-1, sourced from Google's stable APT repository.

### 18.2 No-secret localhost WebAuthn API probe

A temporary static page was served only on 127.0.0.1:18765; the page did not contain a challenge, account, credential, or secret. Firefox 162.0 and Chrome 159.0.8154.58 both reported:

- window.isSecureContext === true for http://127.0.0.1.
- PublicKeyCredential is available.
- navigator.credentials is available, with create and get methods.
- PublicKeyCredential.isUserVerifyingPlatformAuthenticatorAvailable() is available and resolved to false in both headless runs. This headless-only result does not establish platform-authenticator availability or unavailability in a normal interactive desktop session.

This confirms secure-context treatment and API exposure only. It does not prove registration/assertion success, required-UV enforcement, RP/origin validation, browser-to-authenticator transport, or support for any particular authenticator. No create()/get() ceremony was invoked and no credential was created. The same result was observed in both browsers using a Chrome DOM capture and a Firefox headless screenshot.

### 18.3 Linux UHID readiness

- /dev/uhid exists as character device 10:239 with owner/group root:root and mode 0600.
- The running kernel configuration reports CONFIG_UHID=m and CONFIG_HIDRAW=y; modinfo uhid finds the installed uhid.ko.zst module. /sys/module/uhid and /sys/class/misc/uhid were absent during inspection, so the UHID module was not loaded at that time.
- /dev/hidraw0 and /dev/hidraw1 are also root-only (0600).
- No geckodriver, chromedriver, Selenium, or Playwright installation was found. No UHID virtual authenticator was created or exposed during this inspection; no browser-to-UHID test was attempted.

**Result:** browser discovery, external/roaming classification, CTAP HID/CTAP2 exchange, ClientPIN, real UP/UV, cancellation, and physical-key comparison remain untested. Do not relax device permissions or load/configure UHID as part of this read-only checkpoint.

### 18.4 webauthn-rs 0.5.5 isolated dependency evaluation

- An isolated scratch manifest pinned webauthn-rs = 0.5.5; it did not modify Guardian's Cargo.toml, Cargo.lock, source, CI, or configuration.
- Cargo resolved 101 dependency packages for x86_64-unknown-linux-gnu with incompatible-rust-versions = fallback. No resolved package that declares rust-version declared a version above 1.88; 13 packages omit rust-version, so their MSRV remains unverified from metadata. The webauthn-rs and webauthn-rs-core 0.5.5 crates declare Rust 1.88 and MPL-2.0.
- The normal dependency tree includes webauthn-rs-core 0.5.5, which uses OpenSSL (openssl 0.10.82, openssl-sys 0.9.118) alongside parser, randomness, serialization, and X.509 dependencies. This creates a native OpenSSL development dependency for a Linux build.
- A host cargo check --locked attempt using Rust 1.99.1 stopped in openssl-sys: the host has OpenSSL runtime 3.0.13 but no libssl-dev package and no openssl.pc for pkg-config. This is an environment prerequisite failure, not evidence that the crate's Rust code fails to compile. No package was installed and no retry was made.
- cargo-audit is not installed. A full RustSec audit of the resolved dependency graph was therefore NOT performed. No Docker, Podman, nerdctl, Distrobox, systemd-nspawn, or debootstrap executable was found, so this host has no discovered local disposable Debian 13 container path. APT reports libssl-dev 3.0.13-0ubuntu3.18 as available, but it was not installed. The reviewed upstream advisory GHSA-22w3-693w-x895 affects webauthn-rs-core/webauthn-authenticator-rs through 0.5.4 and is patched in 0.5.5; its documented origin-suffix issue is relevant when subdomain-origin allowance is enabled (disabled by default). This one advisory check is not a substitute for a full graph audit.
- License metadata was present for all 101 resolved packages, but automated metadata presence is not a legal compatibility review. No SBOM approval or licence decision is made.
- Exact 0.5.5 high-level API source review found an important distinction: generic start_passkey_registration uses UserVerificationPolicy::Required, authenticator_attachment(None), and require_resident_key(false); start_passkey_authentication also requests Required. The source describes this passkey path as usable by any cryptographic authenticator, including security keys. By contrast, start_securitykey_registration and start_securitykey_authentication use Preferred by default (or Discouraged_DO_NOT_USE when the dangerous user-presence-only feature is enabled); the library documentation explicitly says UV is not guaranteed for security-key credentials. A future Guardian integration must not assume the security-key convenience API enforces mandatory UV. The generic passkey API is a plausible route for an external authenticator, but actual virtual-USB discovery, classification, browser UX, and UV behavior remain untested.
- Exact parser behavior was tested against webauthn-rs-proto 0.5.5 using serde_json 1.0.157, the same serde_json version resolved in the candidate lockfile. The test accepted a normal unknown field, rejected duplicate recognized fields type and challenge, but accepted a duplicate unknown top-level field and retained the last value in CollectedClientData.unknown_keys. Source inspection confirms the core retains the original clientDataJSON byte vector and hashes those exact bytes, so exact-byte hashing is preserved; however, strict rejection of every duplicate JSON key is NOT provided by this parser path. Guardian's duplicate-key acceptance requirement therefore needs a strict bounded pre-validation layer before the RP library, or a different verified parser strategy. No such layer has been implemented.

### 18.5 Evidence, decision, and remaining gates

- Evidence is retained under ~/.syntra-guardian/b0-preflight-20261214/, including the probe HTML, Chrome DOM output, Firefox screenshot, isolated manifest and lockfile, Cargo metadata, dependency tree, and failed build log. SHA-256 digests were recorded during the run.
- The isolated candidate resolution is useful evidence, but the build, exact Rust 1.88 verification, full advisory scan, Debian 13 matrix, actual registration/assertion, and UHID interoperability remain incomplete. The 0.5.5 API and parser source review is now partially complete: raw-byte hashing is retained, generic passkey helpers request required UV, security-key helpers default to preferred UV, and duplicate unknown top-level client-data keys are accepted.
- webauthn-rs 0.5.5 remains an evaluation candidate only. It is not selected or approved. Version 0.6.3 remains incompatible with the current Rust 1.88 MSRV unless a separate MSRV decision is made.
- No Guardian source, tests, dependencies, lockfiles, package files, runtime behavior, credentials, device permissions, kernel state, or GitHub settings changed. No SyntraKey prototype, CTAP implementation, or production integration was created.

**B0 gate remains closed.** To continue beyond this read-only snapshot, the remaining environment blockers must be addressed explicitly: a Debian 13 test environment, a reproducible Rust 1.88 build environment, OpenSSL development headers for the candidate build, and a full dependency advisory scan. UHID/browser tests require an independently reviewed test authenticator and a deliberate device-access design; do not broaden /dev/uhid permissions to make the test pass.


## 19. Required UP/UV acceptance contract

The normative registration/assertion user-presence and user-verification policy, negative-case matrix, library-adapter gates, SyntraKey-specific conformance requirements, and per-platform evidence requirements are maintained in `docs/SYNTRAKEY_REQUIRED_UV_ACCEPTANCE_MATRIX.md`.

This matrix is a design-only acceptance contract. It does not select `webauthn-rs`, approve a security-key or passkey helper, approve SyntraKey, or authorize implementation. In particular, a helper that requests UV `Preferred` is not acceptable for the mandatory-UV approval path. The RP must request UV `Required`. During registration, it must check UP/UV in the returned attestation object's authenticator data while recognizing that the plan's `attestation: none` setting provides no authenticator attestation signature or trust path; these registration flags are not cryptographically attested. On every assertion, the RP must verify the signature and require both UP and UV in the signed authenticator data. Historical enrollment without the required request/flags is not grandfathered. See the matrix for the complete negative and interoperability tests.

B0 remains **PARTIAL / BLOCKED** until a safe adapter and real supported-platform ceremonies demonstrate the contract, with independent security review.


## 20. B0 preflight evidence update — 2026-12-16

Section 18 is retained as a historical snapshot of the 2026-12-14 state. This update supersedes its statements that Rust 1.88 was unavailable, OpenSSL development headers were absent, a full dependency audit was outstanding, and no duplicate-key guard evaluation existed.

Verified since that snapshot:

- The isolated webauthn-rs 0.5.5 evaluation passed Rust 1.88.0 locked all-targets check, Clippy (`-D warnings`), rustfmt, metadata/lock validation, and cargo audit. The evaluation executable has no tests; no API behavior is inferred. The local audit reported zero known vulnerabilities in that locked graph.
- The exact OpenSSL development package prerequisite was installed and independently verified on the development host. No Guardian manifest, lockfile, source, runtime, or service configuration was changed.
- An isolated, non-production strict JSON duplicate-key guard prototype passed 29 unit tests and two parser-gate integration tests on Rust 1.88.0, plus format/check/Clippy. It rejects duplicate unknown JSON keys before the candidate WebAuthn parser and preserves the original input slice for the valid parse path.
- The deterministic 100,000-case mutation campaign and extended 303-second coverage-guided fuzz campaign completed without observed crash, timeout, OOM, or crash artifact. The extended campaign recorded 4,270,786 executions, 1,258 coverage counters, and 4,423 feature edges. This is bounded evidence, not exhaustive testing.
- Targeted Miri parser-gate tests passed 2/2. The full Miri unit suite remains incomplete; do not describe it as passing.

The exact evidence inventory, hashes, caveats, and independent reviewer scope are in [B0_SECURITY_REVIEW_PACKAGE.md](B0_SECURITY_REVIEW_PACKAGE.md). The detailed source findings remain in [SYNTRAKEY_FOUNDATION_ASSESSMENT.md](SYNTRAKEY_FOUNDATION_ASSESSMENT.md) and the normative [SYNTRAKEY_REQUIRED_UV_ACCEPTANCE_MATRIX.md](SYNTRAKEY_REQUIRED_UV_ACCEPTANCE_MATRIX.md).

Unchanged blockers: no independent third-party security review; no API-level serialized Required-option regression tests; no production parser integration; no Debian 13 interactive ceremony; no physical FIDO2 control ceremony; no SyntraKey UHID/CTAP2/ClientPIN ceremony; no production credential lifecycle implementation; and no formal BE/BS policy decision. The current host remains Linux Mint 22.3. The 0.5.5 candidate remains unselected, and B0 remains **PARTIAL / BLOCKED**.

This update is documentation-only. It does not authorize a dependency, source integration, credential handling, device permissions, production runtime, release, or merge.
