# Phase B: Authenticated Authorization Ingress and Durable One-Time Consumption

**Status:** Proposed architecture; design checkpoint only
**Parent implementation checkpoint:** PR #39 merged to main at `81abcb8c250c5fc2fbe65f1678e94eb19e845135`
**Branch:** `architecture/phase-b-auth-ingress-durable-consumption`
**Scope:** Host authorization ingress, persistent grant issuance, replay protection, and recovery contracts
**Explicit exclusion:** No runtime implementation, real capability adapters, production side effects, credentials, or permission changes

## 1. Executive decision

The in-memory one-time authorization prototype in PR #39 establishes a useful process-local invariant: one accepted event ID creates at most one grant during the lifetime of one coordinator instance. It does not authenticate the maintainer, survive restart, or protect against replay after restoring old state.

This design proposes the next host-side trust boundary:

1. The agent may request a capability grant but cannot authorize one.
2. A host-controlled approval surface displays the exact immutable scope and obtains an explicit maintainer gesture.
3. A configured authenticator proves control of a registered maintainer credential and binds that assertion to a fresh, one-use challenge containing the scope digest.
4. A separate host coordinator validates the assertion and atomically consumes the challenge/authorization event, creates the grant, and appends the corresponding evidence in one durable transaction.
5. The agent receives only a narrow opaque handle after durable commit. It never receives authenticator private material, raw assertions, database access, or authority to mint or expand a grant.
6. Every later operation revalidates the persisted grant, exact scope, expiry, revocation state, and budgets at the host boundary.

**Recommended first storage target:** one host, one coordinator service, and a local SQLite database on a supported local filesystem. SQLite is selected for a low-overhead single-host deployment, not as a distributed database. A future multi-host deployment must use a backend with equivalent linearizable uniqueness and transaction guarantees.

The design preserves the single-accountable-maintainer model. Guardian's technical review remains distinct from human authorization; no second human reviewer is introduced.

## 2. Security objectives and invariants

The implementation must enforce these invariants outside the model and outside repository-controlled code:

- **Authenticated principal:** every grant is attributable to a configured maintainer principal authenticated by a registered credential. A username, Git author field, PR comment, model statement, or process environment variable is not proof of identity.
- **Explicit intent:** the maintainer approves a rendered, immutable authorization document—not a free-form prompt or an agent-supplied claim that approval occurred.
- **Exact-scope binding:** the authenticator challenge, authorization event, grant, and evidence all bind to the same versioned scope digest.
- **No self-authorization:** model output, tool arguments, repository files, PR comments, target policy, and agent-generated events cannot create or approve authorization.
- **One-time consumption:** a challenge and authorization event can produce at most one grant, including under concurrent requests and process restart.
- **Atomic issuance:** challenge consumption, authorization-event consumption, grant insertion, and grant-issued evidence are one transaction. No externally usable handle is returned before durable commit.
- **No silent fallback:** authentication, storage, integrity, time, evidence, or recovery uncertainty blocks issuance and use.
- **No authority expansion:** a retry or recovery returns the same existing grant or a narrower replacement; it never creates a second grant or silently broadens scope.
- **Revocation survives restart:** grant state and revocation are persisted and checked on every operation.
- **Least privilege:** the agent cannot read the credential store, signing keys, database files, or host-only approval channel.
- **Honest outcome semantics:** a durable authorization transaction does not make an external GitHub or filesystem side effect exactly-once. External operations need their own idempotency and reconciliation protocol.
- **No privilege by merge:** this design does not authorize merge, release, deployment, protected-base writes, or any other capability not explicitly included in a later grant and phase gate.

## 3. Threat model and trust boundaries

### Protected assets

- Maintainer identity and authenticator credentials.
- The exact authorization document and its scope digest.
- Unconsumed challenges and authorization-event identifiers.
- Persisted grants, budgets, revocations, and operation reservations.
- Evidence needed to reconstruct authorization and subsequent state transitions.
- Host signing/MAC keys and database encryption keys, if used.

### Adversaries and failure sources considered

- Prompt injection and malicious instructions in repository content, diffs, issues, PR comments, dependencies, or model output.
- A compromised or confused agent attempting to self-approve, replay an old event, alter a scope, or bypass the approval surface.
- Forged, stale, malformed, cross-session, cross-origin, or replayed authenticator assertions.
- Concurrent issuance requests, duplicate delivery, process crash, power loss, lost responses, storage-full conditions, and interrupted transactions.
- Database corruption, unavailable storage, invalid time, accidental backup restoration, and stale state.
- A local unprivileged process attempting to access host state or impersonate the approval client.

### Explicitly out of scope

This design does not claim protection against a compromised kernel, privileged root, physical extraction of an unlocked authenticator, a compromised maintainer workstation, malicious firmware, or compromise of the host coordinator process with access to its live keys and state. These require separate host hardening and incident controls.

A same-UID agent and coordinator would not provide a meaningful filesystem isolation boundary. The production design therefore requires a distinct host service identity and explicit IPC permissions; it must not rely on a private filename or an undocumented convention.

## 4. Proposed host architecture

### 4.1 Components

| Component | Trust level | Responsibility |
|---|---|---|
| Agent/model process | Untrusted requester | Proposes a task and requests a scoped capability; cannot approve or mint |
| Task/operation coordinator | Trusted host component | Freezes task, repository, revision, operation, path, budget, and policy inputs |
| Approval client | Trusted presentation boundary | Displays the canonical authorization document and collects explicit maintainer approval |
| Maintainer authenticator | External trust anchor | Proves possession/control of a registered credential and user verification |
| Authorization service | Trusted host boundary | Validates identity assertion, challenge, session, scope digest, expiry, and revocation |
| Capability coordinator | Trusted host boundary | Performs transactional issuance, lookup, revocation, reservation, and settlement |
| Durable state store | Trusted persistence boundary | Enforces unique consumption and atomic state/evidence transitions |
| Evidence verifier/exporter | Trusted host utility | Verifies stored event integrity and exports bounded audit evidence |

The agent must not run inside the authorization service. The authorization service and its credential/key material must not be mounted into an untrusted execution sandbox.

### 4.2 Process and OS boundary

For the initial Linux deployment:

- Run the authorization/capability coordinator under a dedicated, non-login service account.
- Keep its state directory and database owned by that service identity, with restrictive directory and file permissions.
- Expose a narrow local IPC interface, preferably a Unix domain socket. Validate peer credentials and an explicit client allowlist; do not treat possession of a socket path as authentication.
- Separate the agent request channel from the maintainer approval channel. The agent may submit a request for approval, but cannot invoke the approval-completion operation.
- Do not expose database paths, SQL access, signing keys, authenticator private keys, or raw credential assertions to the agent.
- Avoid ambient root privileges. Any required privileged operation must be a separate, narrowly scoped host service.
- The host approval client must render untrusted strings safely and must not execute markup, scripts, or links supplied by repository content.

A deployment that cannot establish distinct service and agent identities must explicitly report that the intended process-isolation boundary is unavailable; it must not claim the same protection level.

## 5. Maintainer authentication and explicit approval

### 5.1 Provider-neutral interface

Define a host-only `MaintainerAuthenticator` boundary with operations equivalent to:

- Register a credential for a configured maintainer principal.
- Create a fresh challenge for a specific authorization document and session.
- Verify an assertion against the stored credential, challenge, origin, relying-party identity, principal, and required user-verification policy.
- Revoke a credential and invalidate outstanding challenges associated with it.

The interface must not accept a model-generated boolean such as `approved=true`, a username/password copied from a prompt, or an unsigned JSON authorization record as proof.

### 5.2 Initial authenticator recommendation

Use WebAuthn with a registered public-key credential as the initial interactive authenticator:

- Require a valid assertion signature from a credential registered to the configured maintainer principal.
- Require user verification for authorization of side-effecting capability grants.
- Validate the exact challenge, ceremony type, credential ID, user handle/principal mapping, RP ID hash, configured origin, signature, and credential status.
- Bind the challenge to a short expiry, one approval session, one authorization purpose, and one scope digest.
- Treat authenticator signature counters according to WebAuthn semantics; do not impose a simplistic strictly-increasing counter rule that incorrectly rejects synced passkeys or authenticators that report zero.
- Reject unregistered, revoked, cross-principal, cross-origin, expired, or mismatched assertions.
- Do not log or persist raw assertion payloads longer than strictly necessary for verification. Persist only minimal provenance and a digest/reference sufficient for audit.

Credential enrollment is a separate high-trust ceremony. It must require an already trusted bootstrap path and must not allow the agent to enroll its own credential. Credential replacement/recovery must revoke the previous credential and outstanding challenges.

WebAuthn is the recommended first adapter, not a hard-coded dependency of the capability coordinator. Other providers, such as an organization identity provider, require their own explicit threat model and validation contract before implementation.

### 5.3 What the maintainer sees

Before authenticating, the approval surface must render a deterministic authorization document containing at least:

- Stable task/request ID and human-readable task summary.
- Numeric repository ID and canonical repository name.
- Exact base commit and candidate commit; branch/ref where applicable.
- Exact operation set; no wildcard or implied operations.
- Exact path/resource scope and protected-path exclusions.
- Resource budgets, retry limits, execution limits, and output limits.
- Network-egress policy and secret visibility class.
- Trusted policy identity, version, and digest.
- Expiry and authorization lifetime.
- Host identity and authorization purpose.
- Explicit statement that approval grants only the displayed capability and does not approve a merge or release.

The UI must distinguish untrusted task/repository text from host-verified identity and policy metadata. It must not hide critical scope behind collapsed sections or truncate values that affect authority. If the UI cannot display the full security-relevant scope, approval is blocked.

The maintainer confirms through a deliberate gesture and the authenticator ceremony. Merely opening the page, receiving a notification, typing a task prompt, or allowing a timeout is not approval.

### 5.4 Bootstrap, enrollment, replacement, and recovery

The first credential is the initial root of trust for maintainer authentication. It cannot be established through the agent request channel, a repository file, a PR comment, a remote unauthenticated endpoint, or a model-generated instruction.

**Initial bootstrap ceremony (single-host Linux deployment):**

1. The coordinator remains stopped or in a non-authorizing bootstrap state. No capability grant can be issued during bootstrap.
2. An operator with administrative control of the host performs enrollment from its trusted local console. Remote SSH-only enrollment is not accepted for initial bootstrap.
3. The operator authenticates to the host through the configured OS administrator account and a fresh privileged-authentication step (for example, PAM-backed `sudo`). This authenticates the host operator; it is not treated as the long-term WebAuthn credential.
4. A host installation/bootstrap utility, running with the minimum required privilege, creates a one-use, cryptographically random bootstrap nonce. The nonce is stored in a root-owned, non-agent-readable location with restrictive permissions and a short expiry. It is bound to the local host identity and the intended initial principal. It is never printed to logs, passed through the agent, or accepted over the agent IPC channel.
5. The approval client is launched locally and displays the principal identity and relying-party/origin details. The maintainer registers a WebAuthn credential with user verification. The service validates the attestation/registration response under the configured authenticator policy and binds the resulting credential ID/public key to the host-configured principal.
6. The service atomically consumes the bootstrap nonce and records the principal, credential, enrollment provenance, trust epoch, and an enrollment evidence event. The bootstrap nonce cannot be reused. The coordinator remains non-authorizing if this durable commit or its evidence append fails.
7. The operator verifies the registered credential with a fresh authentication ceremony. Only after that verification and a successful recovery/integrity check may the coordinator enter its normal authorization-ready state.

The initial principal identity and allowed authenticator policy are host configuration, not agent input. Bootstrap completion must be explicit and auditable. If the platform cannot establish the local administrative and file-permission boundary, enrollment remains unavailable rather than falling back to an agent-mediated or remote self-service flow.

**Routine credential addition or replacement:**

- Require a fresh assertion from an already registered, non-revoked maintainer credential with user verification, plus proof of possession of the new credential.
- Bind both steps to one host-generated enrollment transaction and the same configured principal.
- Commit the new credential and its enrollment evidence before revoking/replacing the old credential in the same transaction. If the transaction fails, the old credential remains authoritative and the new credential is not active.
- Invalidate outstanding challenges associated with the replaced credential. Do not permit credential replacement to change the maintainer principal or expand its configured authority.

**Lost, unavailable, or suspected-compromised credential recovery:**

- There is no agent-callable recovery endpoint, recovery token in prompts, email-only reset, or silent fallback authenticator.
- Recovery requires an offline local-console ceremony by a host administrator, using the same fresh OS privileged-authentication boundary as initial bootstrap. Stop the coordinator and prevent all grant operations before recovery begins.
- The operator explicitly selects a full authorization rebootstrap. The recovery utility records the reason and operator provenance, increments the trust epoch, revokes all previously enrolled credentials, invalidates all outstanding challenges, and revokes all active grants. It rotates host evidence/authentication keys where their exposure is plausible and records a recovery checkpoint.
- Existing grants are not migrated or reactivated. The maintainer enrolls a new credential through the initial bootstrap procedure, verifies it with a fresh ceremony, and explicitly reauthorizes any work that must continue.
- If the utility cannot prove the trust-epoch transition and required revocations were durably committed, the coordinator remains blocked. If an independent anti-rollback anchor is configured, recovery must advance and verify it before service resumes.
- If host administrator access itself is unavailable or suspected compromised, this documented recovery path is not trusted; the machine requires a separately controlled OS-level recovery/reprovisioning procedure before Guardian authorization is enabled.

The threat model does not protect against a compromised host administrator account, kernel, or privileged bootstrap utility. The ceremony must state that limitation and must not describe OS administrator authentication as protection from a compromised host.

### 5.5 Canonical scope binding

Define a versioned, deterministic serialization for the authorization document. Prefer a deterministic binary encoding with explicit field types, lengths, ordering, and normalization rules. Sets must be sorted; ambiguous paths, duplicate fields, floating-point budget values, and unspecified defaults are rejected.

Compute a domain-separated SHA-256 digest over the canonical bytes, including a schema/version identifier and authorization purpose. The digest must cover every field that can change authority, including repository identity, immutable revisions, operations, paths, budgets, policy digest, network/secret constraints, principal, expiry, and coordinator audience.

The same canonical bytes and digest must be used by:
- the approval UI;
- the challenge creator;
- the authenticator verifier;
- the transaction that creates the grant;
- the persisted grant;
- the grant-issued evidence event;
- later adapter-side scope revalidation.

Do not hash a display string, a noncanonical JSON serialization, or only a subset of the grant fields.

## 6. Challenge and authorization-event lifecycle

Use distinct identifiers for distinct purposes:

- `request_id`: authoritative, host-generated idempotency key for one frozen host task/request. It is created when the trusted host task coordinator accepts the request, before approval begins, and is immutable for that request's lifetime.
- `agent_correlation_id`: optional agent-supplied, untrusted metadata used only to correlate diagnostics or messages. It is never an idempotency key, database key, authorization input, lookup authority, or basis for grant recovery. Validate its size/encoding, namespace it to the authenticated agent session, and prevent it from colliding with host identifiers.
- `challenge_id`: unique identifier for one short-lived authentication ceremony.
- `challenge_nonce`: cryptographically random challenge bytes generated by the host.
- `authorization_event_id`: cryptographically random, globally unique identifier generated by the host only after a valid approval assertion is verified.
- `grant_id`: host-generated persistent grant identifier.
- `grant_generation`: monotonically increasing generation used to invalidate stale handles.

The agent must never choose, override, reuse, or supply the authoritative `request_id`. Retries are resolved using the host-generated request ID plus the authenticated host task/session and exact frozen scope digest. An agent correlation ID may be recorded as sanitized metadata, but changing, replaying, or omitting it must not change authorization or idempotency behavior.

### Proposed state transitions

```text
RequestReceived
  -> ScopeFrozen
  -> AwaitingMaintainer
  -> AssertionVerified
  -> [single durable transaction]
       ChallengeConsumed
       AuthorizationEventConsumed
       GrantCreated
       GrantIssuedEvidenceAppended
  -> CommitConfirmed
  -> OpaqueGrantHandleReturned

Any uncertain validation/storage state -> Denied or CoordinatorUnavailable
```

The transaction is the only point at which the authorization event becomes consumed and the grant becomes active. A failed transaction must not leave a partially issued grant. A transaction whose commit result is ambiguous must not trigger a second issuance attempt; recovery must reconcile by stable request/challenge identifiers.

Challenge rules:

- Generate at least 256 bits of entropy from the host OS CSPRNG.
- Use a short configurable expiry and bind the challenge to the exact scope digest, principal, approval session, origin/RP identity, and purpose.
- Permit one successful consumption only.
- Reject challenge reuse, cross-session use, stale challenge, scope change, credential revocation, or principal mismatch.
- Invalidate outstanding challenges when the underlying request scope changes, the task is cancelled, the credential is revoked, or the host trust epoch changes.
- Do not silently refresh a challenge and carry approval forward to a changed scope; require a new display and approval ceremony.

## 7. Durable storage decision

### 7.1 Initial backend: local SQLite

For the first single-host implementation, use SQLite behind a narrow storage interface. This is appropriate for a fanless/8GB Linux host because it avoids a separate database service and keeps the operational footprint small.

Required configuration and deployment constraints:

- Database on a supported local filesystem with working SQLite locking and durable flush semantics; network filesystems are not accepted for the initial backend.
- Dedicated service-owned state directory; restrictive ownership and permissions; reject symlinked or unexpected paths.
- Enable foreign-key enforcement.
- Use a write-ahead log and a durability setting equivalent to `synchronous=FULL`; verify the actual SQLite version, VFS, filesystem, and platform behavior.
- Use bounded busy handling and a single host coordinator service. Concurrent callers serialize through the coordinator and database transaction boundary.
- Perform secure initialization and directory synchronization when creating or atomically replacing database/key files.
- Use the SQLite online backup API or another SQLite-consistent backup procedure; copying only the main database file while WAL is active is not an acceptable backup.
- Do not claim durability on hardware/filesystems that lie about flush completion or cannot provide the required locking semantics.
- Run integrity checks at defined startup/recovery points; corruption or an unexpected schema/epoch state blocks authorization.

SQLite is not the multi-host solution. A future distributed deployment must provide serializable/linearizable transactions, durable uniqueness constraints, atomic evidence append, and a documented consistency/failure model. A best-effort cache or eventually consistent key-value store is not sufficient.

### 7.2 Logical schema

The exact SQL schema is an implementation deliverable, but it must preserve these logical records and constraints:

| Record | Required fields/constraints |
|---|---|
| `principals` | Stable principal ID, status, enrollment metadata, credential policy |
| `authenticator_credentials` | Credential ID unique, principal ID, public key and algorithm, status/revocation version, current WebAuthn `signCount` (u32), backup-eligibility (`BE`) and backup-state (`BS`) flags, credential-state version, registration provenance |
| `approval_challenges` | Challenge ID unique, nonce or protected nonce representation, request ID, principal ID, scope digest, purpose, origin/RP binding, expiry, consumed state |
| `authorization_events` | Event ID primary key, unique challenge ID, principal ID, scope digest, assertion provenance digest, accepted time, trust epoch |
| `grants` | Grant ID primary key, host-generated request ID with a database-enforced unique constraint, unique authorization event ID, exact canonical scope, scope digest, state, generation, expiry, budget state |
| `reservations` | Unique reservation/operation IDs and idempotency keys within grant scope, immutable request digest, state and accounting |
| `evidence_events` | Monotonic sequence, event type, principal/event/grant references, minimal sanitized payload, previous digest, event digest or MAC |
| `store_metadata` | Schema version, trust epoch, key identifiers, last trusted time, migration/recovery state |

Enforce uniqueness and referential integrity in the database, not only in Rust maps:
- one challenge can be consumed at most once;
- one authorization event ID can exist at most once;
- one challenge can create at most one authorization event;
- one authorization event can create at most one grant;
- one host-generated request ID can create at most one grant across all challenges, processes, and restarts; a retry with a different challenge cannot create a second grant;
- one operation/idempotency key can reserve at most once in its defined grant scope;
- evidence sequence allocation and state transitions occur in the same transaction.

Consumed authorization identifiers must not be deleted merely to reduce database size. If compaction is later required, it must preserve a verifiable replay-rejection structure and be a separate design gate.

### 7.3 Credential state and signature-counter concurrency

The credential record must preserve the WebAuthn state needed to validate subsequent assertions, not merely the public key and revocation status. At minimum it stores the most recently accepted `signCount` as the protocol's unsigned 32-bit value, the credential's backup-eligibility (`BE`) flag, the latest backup-state (`BS`) flag, and a monotonically increasing host-side credential-state version. The initial counter and BE/BS values are captured during registration. BE is immutable for the credential and must match the value recorded at registration; BS may change and is refreshed from successfully verified authenticator data. The invalid combination BE=0/BS=1 is rejected.

Counter policy must follow WebAuthn semantics:

- A zero counter is valid. If both the stored and newly verified counters are zero, do not reject the credential for lacking counter support.
- If either the stored or new counter is non-zero, compare the new value with the latest stored value. A value greater than the stored value is an advancing counter and may be committed.
- A new value less than or equal to a non-zero stored value is a clone/malfunction/out-of-order-processing signal, not proof of cloning. Apply an explicit relying-party risk policy; do not automatically revoke the credential solely on this signal.
- Do not reject a credential merely because BE indicates a backup-eligible/synced passkey. Validate the permitted BE/BS combinations; BE is fixed at registration and BS is mutable state.
- The high-assurance authorization policy should fail closed for a counter anomaly pending a fresh ceremony or operator review, while recording a stable reason code. This is a policy decision, not a claim that WebAuthn requires universal rejection.

Assertion verification may occur outside the write transaction using a snapshot of the credential public key and state version. Inside the issuance transaction, re-read the credential row and require it to remain active, bound to the same principal, and at the same state version/revocation version used for verification. Re-evaluate the verified counter against the current stored counter; if another assertion or revocation changed the row, do not apply a stale update. Resolve the race by aborting this attempt and requiring a fresh ceremony/reverification against current state. Never let two concurrent assertions overwrite each other's counter state.

For an accepted assertion, update `signCount`, BS, and the credential-state version in the same transaction as challenge consumption, authorization-event insertion, grant creation, and grant-issued evidence. A rollback therefore cannot leave a partially advanced credential state alongside an unissued grant, and a committed grant cannot omit the corresponding credential-state transition. Registration initializes this state in its own separate, non-agent-callable enrollment transaction.

Normative reference: [W3C Web Authentication Level 3, Recommendation](https://www.w3.org/TR/2026/REC-webauthn-3/), especially §6.1.1 (signature counters), §6.1.3 (credential backup state), and the assertion-verification procedure. The relying-party anomaly response remains an explicit local risk-policy decision.

## 8. Atomic issuance transaction

The storage API must expose a narrow transaction operation; callers must not compose issuance from independent writes.

The issuance sequence is:

1. Verify the authenticator assertion cryptographically outside the write transaction using a snapshot of the credential and trust configuration.
2. Begin a write transaction that obtains the serialization boundary (for SQLite, use an immediate write transaction).
3. Re-read and validate the challenge: pending, unexpired, correct principal, exact request ID, exact scope digest, correct purpose/session/origin binding, and current trust epoch.
4. Re-read credential/principal status, revocation version, credential-state version, stored signature counter, and BE/BS state. Reject if the credential or principal was revoked or changed after assertion verification; apply the counter policy in §7.3 against the latest stored state.
5. Verify the request is still active and its frozen canonical scope digest is unchanged.
6. Insert the unique authorization-event record. A uniqueness conflict is a replay/reconciliation case, never permission to create another grant.
7. Insert exactly one grant referencing that authorization event and the host-generated request ID; the database-enforced unique request-ID constraint is the final cross-challenge/cross-process guard against a second grant for the same task request.
8. Append the `grant_issued` evidence event, including the event/grant IDs, principal, scope digest, credential identifier or privacy-preserving reference, policy digest, and trust epoch. Do not include raw assertions, private keys, tokens, or secret values.
9. Mark the challenge consumed and commit the accepted credential counter/BS/state-version update plus any required monotonic metadata in this same transaction.
10. Commit with the configured durable-commit semantics.
11. Only after commit success, return an opaque grant handle to the authorized host-side task coordinator.

The challenge consumption, authorization-event insertion, grant creation, and evidence append must be one all-or-nothing transaction. Any constraint violation, evidence append failure, arithmetic overflow, storage error, or validation mismatch aborts issuance.

The transaction must be idempotent by stable host-generated request identity, with challenge identity used to reject assertion replay. The database must enforce at most one grant row per `request_id`; application-level prechecks are not sufficient. If a retry arrives with the same request ID, principal, and exact canonical scope, the host reconciles to the existing grant and returns a handle only to the same authenticated host task after revalidating grant state, expiry, revocation, trust epoch, and scope. A retry with a different principal or scope is denied and audited. A retry carrying a different challenge must not create another authorization event/grant pair for that request. Renewal or materially changed work requires a new host-generated request ID and a fresh approval. It must never mint a second grant for one request.

## 9. Crash, restart, and ambiguous-outcome recovery

The implementation must distinguish at least these cases:

| Failure point | Required result |
|---|---|
| Crash before transaction begins | No consumption or grant; challenge expires or can be retried only while valid |
| Crash during transaction before commit | Database recovery rolls back the incomplete transaction; no handle was returned |
| Crash after durable commit but before response | Grant and consumed event remain committed; retry reconciles to the same grant, never issues another |
| Client loses response | Query by host-generated request/challenge ID and exact principal/scope; return the existing grant only to the same authorized host task |
| Commit returns an I/O/uncertain error | Do not retry issuance blindly; mark coordinator unavailable, reopen/recover storage, and reconcile durable rows before any response |
| Database unavailable, full, corrupt, or read-only | Fail closed; no new grants and no operations relying on uncertain state |
| Evidence insert fails | Transaction aborts; no grant and no consumed authorization event |
| Credential/principal revoked during ceremony | Revalidation inside the transaction denies issuance |
| Clock moves backwards beyond configured tolerance | Block expiry-sensitive authorization until trusted time is re-established |

After restart, the coordinator must recover the database before accepting any capability operation. It must verify schema version, integrity, trust epoch, key availability, and pending/unknown operation state. It must not recreate grants from process memory or from agent-provided serialized records.

Persisted grant handles must be opaque and unforgeable. The host may use a random handle with only a verifier stored, or a versioned authenticated handle bound to grant ID and generation. The chosen format must not expose secrets or permit the agent to alter scope. If a process loses its in-memory handle after restart, the trusted host task coordinator may re-resolve the existing grant by stable task/request identity and exact principal/scope, then issue a fresh handle for the same grant generation. That recovery path must not create or widen a grant.

## 10. Revocation, expiry, and time

- Persist revocation state and generation changes in the same durable store.
- Revocation and operation reservation must share a serialization boundary. A reservation is either committed before revocation or denied after it; there is no partially authorized state.
- Revocation blocks future reservations. It cannot retroactively undo an external operation already dispatched.
- Expiry is checked by the host on every use, not trusted to agent clocks.
- Persisted expiry uses UTC wall-clock timestamps. Within a running process, monotonic time may additionally enforce elapsed deadlines.
- Persist the last accepted trusted-time observation. If the system clock moves backwards beyond a documented tolerance after restart, fail closed until the configured trusted-time condition is restored.
- **Timestamp provenance is a separate trust boundary.** The current durable-store typed inputs accept integer timestamps from their caller; those values are not proof of trusted time. Only the private host coordinator may populate registration, challenge, authentication, and revocation timestamps, sampling the host clock itself. It must never forward browser-, agent-, or RP-client-supplied timestamps. The coordinator must reject excessive future skew and clock rollback against its persisted last-accepted observation, and fail closed until trusted time is re-established. The store may validate bounds and event ordering, but it cannot independently prove timestamp provenance.

The durable-store implementation in descendant PR #129 now enforces local chronology at its typed persistence boundary: credential registration cannot predate principal creation; authentication challenge creation cannot predate either its principal or credential; and revocation cannot predate the entity being revoked. These checks reject inconsistent event ordering but do not authenticate the caller's clock. The exact implementation checkpoint is commit `994bd37b29722ca1a9092252ba87a9853b07f11e`; its stable/Rust 1.88 CI, durable-store tests and Clippy, and license policy have passed, while Rust CodeQL remains in progress.
- Expiry, cancellation, revocation, credential removal, and trust-epoch changes invalidate pending challenges.
- A grant renewal is a new authorization event and new grant; it does not reset or enlarge an existing grant in place.

## 11. Evidence integrity and audit boundary

The authorization transaction and its required evidence event share the same database transaction. This gives atomic state/evidence consistency; it does **not** by itself make the database tamper-proof.

Minimum design:

- Append-only evidence semantics enforced by the storage API and database constraints/triggers.
- Monotonic event sequence and domain-separated event digests.
- Integrity protection using a key held outside the database file, preferably in an OS keystore or hardware-backed facility where available.
- Key identifiers and rotation history in metadata; never store private key material in the database.
- Minimal, sanitized provenance: principal ID, credential reference, event/grant IDs, scope digest, policy digest, operation, decision, stable reason, timestamps, trust epoch, and transaction correlation.
- No raw WebAuthn assertion, private key, access token, Authorization header, secret-bearing environment, or full prompt transcript in evidence.
- Defined access control, retention, export, backup, recovery, and key-loss behavior.
- A verifier that checks event ordering, digest/MAC/signature, schema version, and referenced state transitions.
- Periodic signed checkpoints exported to an independently protected destination if stronger tamper evidence is required. This must be an explicit operational control, not hidden telemetry.

A local hash chain alone is not sufficient: an actor able to rewrite the whole database can recompute an unkeyed chain. A MAC whose key is stored beside the database is also insufficient. Even a hardware-backed key does not protect against a compromised live host service using that key; state the remaining trust boundary accurately.

## 12. Backup, restore, and anti-rollback

Crash durability and backup anti-rollback are different properties.

- SQLite transactions protect against ordinary process crashes and supported power-loss scenarios when the storage stack honors flush semantics.
- A valid but stale backup can roll back consumed-event records and revocation state. Restoring it without detection can re-enable replay.
- Backups must include a consistent database snapshot, schema/version metadata, and references to required key material; they must be encrypted and access-controlled.
- Restore must verify the database's trust epoch and latest security-state checkpoint against an independent anti-rollback anchor before the coordinator accepts authorization or capability operations.
- A successful SQLite integrity check, a local hash chain, or a MAC key stored beside the database does not prove that the database is the newest trusted state.

### 12.1 Required anchor contract

The anchor is an independent persistence boundary, not another table or file in the SQLite backup set. Its minimum logical value is:

`(format_version, store_id, trust_epoch, sequence, checkpoint_digest)`

- `store_id` is generated during controlled bootstrap and prevents a checkpoint from another database instance being substituted.
- `trust_epoch` changes only through the separately controlled recovery/rebootstrap procedure.
- `sequence` increases monotonically for every anchored security-state transition.
- `checkpoint_digest` binds the sequence and trust epoch to the canonical evidence-chain head and store identity.
- The anchor must provide a durable read operation and a linearizable compare-and-advance operation from an exact expected value to one exact next value.
- Repeating compare-and-advance when the anchor already equals the requested target must be idempotent success. Any unrelated current value is a conflict, never permission to overwrite or move the anchor backwards.
- The anchor must be protected independently of the database and its backups. Its administrative trust boundary, availability, key lifecycle, and recovery procedure must be documented.

A TPM-backed implementation is only a candidate. A hardware counter by itself does not necessarily provide an atomic binding between the counter and checkpoint digest; that property must be demonstrated for the selected TPM/NV design. A second-machine witness service is another candidate if it provides durable compare-and-advance and is administered independently. No hardware or witness service is assumed to exist until the actual target host is inspected and tested. The YubiKey WebAuthn sign counter is not a general-purpose database rollback counter and must not be repurposed as one.

### 12.2 Database-to-anchor commit protocol

A SQLite transaction and an external anchor update cannot be made one atomic transaction. Therefore, the coordinator must use a durable intent protocol and must not expose authority while an anchor transition is pending.

1. Serialize security-state writers. Refuse to start a second transition while one anchor intent is pending.
2. In one SQLite transaction, validate the current confirmed anchor tuple, persist the complete security-state transition and its evidence event, calculate the target checkpoint, and persist a durable pending-anchor intent containing both the expected old tuple and exact target tuple. Any grant or authority created by this transition remains pending/inactive.
3. Commit SQLite. A successful local commit is not yet authorization success.
4. Call anchor compare-and-advance with the exact expected old tuple and target tuple. If the call result is ambiguous, read the anchor before retrying; never guess whether it advanced.
5. In a second SQLite transaction, verify the pending intent and observed anchor target, mark the checkpoint confirmed, and only then make any associated grant/authority active.
6. Return success or permit authority-bearing operations only after the confirmed state is durable and the anchor matches it.

The protocol must be idempotent across restart. Recovery reads the database intent and anchor before opening any authorization or operation path:

| Durable database state | Independent anchor state | Recovery action |
|---|---|---|
| No pending intent; database checkpoint equals anchor | Exact same tuple | Verify evidence chain, then service may start |
| Pending intent; anchor equals expected old tuple | Previous checkpoint | Retry the exact compare-and-advance |
| Pending intent; anchor equals exact target tuple | Target already advanced | Finalize the pending database transition |
| Database is behind the anchor with no matching pending intent | Anchor is newer | Fail closed; treat as stale restore or lost database state |
| Anchor is behind or ahead by any unrelated value, store ID differs, or digest differs | Unexpected state | Fail closed; require controlled recovery |
| Anchor cannot be read or advanced | Unknown | Keep authorization and capability operations blocked |

If the process crashes after the SQLite intent commit but before anchor advancement, recovery can retry from the recorded intent. If it crashes after anchor advancement but before database finalization, recovery recognizes the exact target and finalizes. If an older database backup is restored after the anchor advanced, the missing or stale intent cannot match the independent anchor and the service remains blocked. The coordinator must never silently reset the anchor to match a restored database.

### 12.3 Complete checkpoint coverage

The anchored digest is meaningful only if the evidence log represents every security-relevant state transition that can affect replay, identity, revocation, or authority. This includes at least principal creation/status changes, credential enrollment/state changes/revocation, challenge creation/consumption/invalidation, authentication allow/deny decisions, trust-epoch changes, grant creation/revocation/expiry, recovery actions, and any future operation reservation or settlement state that affects authorization.

Each such state mutation and its evidence event must commit atomically. A mutation that is not represented in the checkpoint can be rolled back without changing the anchored digest; therefore, the anchor must not be implemented as a claim of complete anti-rollback protection until event coverage is demonstrated and tested.

The current RP-service startup verifier in descendant PR #127 scans the evidence log from sequence one through its current head and recomputes every event digest. Its verification work therefore grows linearly with retained evidence rows. This is the intentional fail-closed baseline while no independent anchor exists. Do not replace it with tail-only verification, skip a prefix, or prune evidence merely to reduce startup time. Before production, define a retained-evidence capacity/availability budget and measure startup verification on representative maximum-size stores. Any future checkpoint optimization must first verify an independently protected anchor, then verify the complete suffix from that trusted checkpoint; checkpoint creation, durable readback, and crash recovery must follow the anchor protocol above.

### 12.4 No-anchor recovery

If no independent anti-rollback anchor is available, the system must not claim rollback-resistant recovery. A restore requires a documented offline rebootstrap ceremony that invalidates prior grants, challenges, and credentials as appropriate; rotates the authorization epoch and signing keys; and requires fresh maintainer enrollment and approval before resuming. The inability to prove that rebootstrap occurred must leave the coordinator blocked.

Consumed event IDs and tombstones remain available for replay rejection for the lifetime of the trust epoch. Any compaction strategy must prove that old authorization material cannot become valid again. Anchor loss, replacement, or suspected compromise requires the same fail-closed recovery path; it must never be treated as an empty or fresh anchor.

## 13. External side effects and exactly-once limits

Atomic local authorization issuance is achievable within one durable database transaction. Atomicity between that database and a remote GitHub API, filesystem, process, or other external service is not generally achievable without cooperation from the remote system.

Therefore:

- Every future side-effecting operation needs a stable operation ID and idempotency key bound to immutable request parameters.
- Persist a prepared/dispatched/completed/unknown operation state and evidence before/after dispatch according to a separately specified protocol.
- If the remote outcome is ambiguous, do not automatically retry a non-idempotent operation.
- Reconcile by querying remote state using stable identifiers and expected postconditions.
- Use remote idempotency support or compare-and-swap/conditional writes where available; document when unavailable.
- Never describe this design as providing exactly-once external execution. It provides durable one-time authorization consumption and the basis for safe, explicit operation reconciliation.

### 13.1 Durable operation-reservation state machine — proposed, not implemented

The current schema-v3 `operation_reservations` table admits `prepared`, `dispatched`, `completed`, `unknown`, and `failed`, but the durable-store API exposes no reservation methods, transition guards, budget accounting, or reservation evidence events. The `grants` table is also schema groundwork: it does not yet persist grant budget limits/usage, and no public method issues or revokes grants. Do not infer operational guarantees from these tables or their SQL constraints.

Before any operation adapter is connected, implement and fault-test this conservative transition graph:

| From | To | Required condition |
|---|---|---|
| absent | `prepared` | One transaction validates an active grant, exact immutable scope/parameter digest, stable host operation ID, and budget availability; inserts the reservation and evidence atomically. |
| `prepared` | `dispatched` | A second transaction rechecks grant revocation/expiry, principal and credential trust state, trust epoch, scope, and budget immediately before dispatch; records the dispatch intent and evidence atomically. The external call occurs only after this commit. |
| `prepared` | `failed` | Only when the trusted dispatcher can prove no external request was sent and no side effect occurred; record the reason and evidence atomically. |
| `dispatched` | `completed` | Trusted reconciliation verifies the required external postcondition; persist the outcome and evidence atomically. |
| `dispatched` | `failed` | Only when authoritative downstream evidence proves the operation did not take effect; ambiguous transport errors are not failure proof. |
| `dispatched` | `unknown` | Timeout, process crash, lost response, or any ambiguous external outcome; persist when possible, otherwise recovery must conservatively treat an in-flight `dispatched` row as unknown. |
| `unknown` | `completed` or `failed` | Only through explicit trusted reconciliation using authoritative remote state/postconditions; record reconciliation evidence. Never retry automatically from `unknown`. |

`completed` and `failed` are terminal. `unknown` is not permission to retry. Any future retry requires a separately verified downstream idempotency contract and the exact same stable operation ID and immutable parameter digest; absent that contract, keep the operation blocked for reconciliation.

Crash and revocation rules:

- Persist `prepared` before dispatch is possible. A crash while still `prepared` proves the external call was not started under this protocol; recovery may revalidate and proceed, or fail closed.
- Persist `dispatched` and its evidence before making the external call. A crash after that commit but before/during the call is ambiguous and must recover as `unknown`; do not assume the call did or did not happen.
- A lost response after the remote side effect is `unknown` until remote state is reconciled. Never claim exactly-once execution from the local SQLite transaction.
- Recheck grant state and budget in the `prepared` → `dispatched` transaction. Revocation that serializes first blocks dispatch; dispatch intent that serializes first is already in flight and cannot be retroactively undone by later revocation.
- Every reservation creation, state transition, and reconciliation must append its evidence event in the same SQLite transaction as that state change. Evidence failure rolls back the reservation transition.
- `operation_id` must be host-generated and unique; the canonical parameter digest must bind all side-effect-relevant inputs. Agent correlation IDs are diagnostic metadata only.
- Define whether one grant permits one or multiple concurrent reservations, and how aggregate/per-operation budgets are reserved, consumed, released, and reconciled. The current schema does not encode these rules; do not ship reservation APIs until the policy and persistent accounting representation are explicit.
- Expiry and revocation block new reservations and dispatch starts. They do not claim to cancel an external operation already dispatched.

This state machine is a design proposal only. It does not add store methods, grant authority, operation dispatch, or a production execution path.

## 14. Failure codes and operator behavior

Define stable sanitized outcomes for at least:

- authentication required/failed;
- principal or credential unknown/revoked;
- user verification absent;
- challenge expired/replayed/mismatched;
- scope changed or approval document stale;
- authorization event already consumed;
- grant already exists for this request;
- policy/repository/revision identity changed;
- storage unavailable/full/corrupt/read-only;
- evidence append/integrity failure;
- trust epoch mismatch or suspected rollback;
- time source invalid;
- coordinator recovery in progress;
- operation outcome unknown.

Errors must not echo raw assertions, secrets, private material, or untrusted payloads. Distinguish a definitive denial from an uncertain storage/commit outcome. Uncertain outcomes block new authority until reconciliation.

Operational recovery must be documented and tested. There is no automatic fallback to in-memory issuance, no fallback to a less secure authenticator, and no bypass switch hidden in environment variables.

## 15. Required adversarial and recovery verification

The implementation plan must include deterministic tests for:

### Authentication and scope binding
- Invalid signature, unknown/revoked credential, wrong principal/user handle, missing user verification, wrong origin/RP ID, wrong ceremony type, wrong challenge, and expired challenge are rejected.
- A valid assertion for one scope cannot authorize a changed repository, revision, operation, path, budget, policy digest, network rule, or expiry.
- Model output, repository files, PR comments, forged JSON, and unsigned records cannot complete approval.
- Enrollment, credential rotation, and recovery cannot be initiated by the agent.
- Counterless credentials with stored/new `signCount=0` are accepted; a transition from zero to a positive counter is persisted; a strictly advancing non-zero counter is accepted.
- A non-increasing counter when either value is non-zero produces the configured anomaly outcome and stable evidence reason; it never silently passes or automatically revokes the credential.
- Backup-eligible credentials are not rejected solely because BE=1; BE changes after registration and the invalid BE=0/BS=1 combination are rejected.
- BS changes are persisted only from successfully verified authenticator data; registration initializes signCount/BE/BS.
- A stale credential-state version, concurrent assertion update, or concurrent revocation prevents a stale counter write or grant issuance.

### Replay and concurrency
- Exact assertion/challenge replay denied.
- Same event ID with changed digest/scope denied.
- Concurrent requests racing on one challenge produce exactly one grant and one grant-issued evidence event.
- Concurrent requests using different challenges but the same request ID/scope follow documented idempotency semantics.
- Duplicate database uniqueness constraints remain effective across separate coordinator processes.
- A stale grant handle/generation cannot be revived by restart.

### Transaction and crash recovery
- Failure at every transaction step leaves either no grant/consumption/evidence or all three committed.
- Injected crash before commit rolls back; crash after commit but before response reconciles to the same grant.
- Lost response and duplicate client retry do not create another grant.
- Storage full, read-only, lock timeout, I/O error, corruption, and evidence insert failure all fail closed.
- Process restart preserves consumed event IDs, grants, revocations, budgets, and evidence sequence.
- Clock rollback and trust-epoch mismatch block use.
- Backup restore from a stale snapshot is detected by the independent anti-rollback mechanism or remains blocked under the documented no-anchor recovery path.

### Revocation, audit, and isolation
- Credential revocation racing with assertion completion prevents grant issuance.
- Grant revocation racing with reservation has one deterministic transaction order.
- Evidence tampering, event deletion/reordering, key loss, and key rotation produce explicit verifier outcomes.
- Agent UID cannot read database, credential store, or signing keys; cannot access approval-only IPC; cannot forge host peer credentials.
- No test requires live GitHub, real maintainer secrets, paid model APIs, or external services. Use synthetic credentials and deterministic clocks.

Use fault injection at the storage abstraction boundary and process-level crash/restart tests against temporary databases. Do not introduce a public production test hook solely to seed impossible states.

## 16. Implementation slices and acceptance gates

This design is not a single authorization to implement all components. Recommended sequence:

### Slice A — Canonical authorization document and threat model
- Freeze typed scope schema, canonical encoding, digest versioning, UI presentation requirements, and test vectors.
- Define principal, credential, challenge, event, grant, and trust-epoch state machines.
- **Gate:** independently inspectable vectors prove display/approval/grant digest identity.

### Slice B — Authenticator registration and approval ingress
- Implement host-only bootstrap, credential enrollment/replacement/recovery, WebAuthn assertion verification, explicit approval client, challenge lifecycle, and principal/credential revocation.
- Keep capability issuance disconnected.
- **Gate:** adversarial authenticator tests pass; agent cannot approve or enroll.

### Slice C — Durable transactional store
- Implement SQLite schema, migrations, restrictive service-owned state directory, transaction API, evidence append, and startup integrity checks.
- Keep production side-effect adapters disconnected.
- **Gate:** uniqueness, atomicity, crash/restart, storage-fault, and evidence-failure tests pass.

### Slice D — Durable grant coordinator
- Connect verified host authorization events to the durable issuance transaction and persisted grant lookup/revocation.
- Preserve exact scope binding and bounded budgets.
- **Gate:** concurrent multi-process issuance and restart replay tests pass; no handle returned before commit.

### Slice E — Recovery, backup, anti-rollback, and operations
- Verify actual target-host hardware/platform support before selecting an anchor backend; document its independent trust boundary and durable compare-and-advance semantics.
- Implement the durable pending-intent protocol, anchor readback/reconciliation, fail-closed startup, offline rebootstrap, key rotation, evidence verification/export, and operator runbook.
- Ensure every security-relevant state mutation is represented in the evidence checkpoint before claiming complete anti-rollback coverage.
- **Gate:** fault injection at every SQLite/anchor crash window, stale-backup and mismatched-anchor tests, anchor-unavailable/lost-anchor tests, key-loss tests, and documented recovery exercises pass on supported hardware and filesystems.

Each slice receives a separate implementation plan/approval and exact-head verification. No slice implicitly authorizes the next.

## 17. Non-goals and retained restrictions

This proposal does not implement or authorize:

- Real filesystem, shell, process, network, GitHub, model-provider, or deployment adapters.
- Repository writes, commits, pushes, PR approvals, merges, releases, or deployments.
- Autonomous merge/release authority.
- Broad or wildcard capability grants.
- Agent-controlled credential enrollment, credential storage, or authorization.
- Multi-host/distributed authorization coordination.
- A claim of protection against compromised root/kernel or a compromised live authorization service.
- SOC 2 certification or independent security assurance.

No dependencies, workflows, GitHub App permissions, rulesets, required checks, branch protections, or `main` settings are changed by this design.

## 18. Acceptance criteria for this design checkpoint

The design is ready for a separately approved implementation plan only when reviewers can answer yes to all of the following:

- Is the human principal authenticated by a host-controlled cryptographic ceremony rather than model or repository claims?
- Does the maintainer see and approve the exact complete immutable scope later granted?
- Is the authoritative request ID generated by the host, with agent correlation IDs excluded from authorization and idempotency decisions?
- Are initial enrollment, routine credential replacement, and lost-credential recovery host-controlled, auditable, and unavailable to the agent?
- Are challenge and event identifiers generated by the host and bound to principal, session, purpose, origin, and scope digest?
- Are challenge consumption, authorization-event consumption, grant creation, and evidence append atomic?
- Do database uniqueness constraints enforce one-time semantics across processes and restarts?
- Is no grant handle returned before durable commit, and is lost-response recovery idempotent?
- Are revocation, expiry, clock rollback, corruption, evidence failure, and stale-backup behavior explicit and fail closed?
- Is the storage/key/IPC boundary isolated from the agent and documented with honest limits?
- Are crash durability, anti-rollback, and external side-effect exactly-once semantics clearly distinguished?
- Are implementation slices and their separate approval gates bounded and testable?

**Current status:** design proposed; no runtime behavior changed. PR #39 remains the verified in-memory prototype and is not superseded by this document.
