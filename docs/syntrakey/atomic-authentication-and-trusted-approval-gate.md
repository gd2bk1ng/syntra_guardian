# SyntraKey atomic authentication and trusted-approval gate

**Status:** design checkpoint only. No authorization path is enabled by this document.

## Purpose

Define the security boundary that must exist before a cryptographically verified WebAuthn assertion can update durable credential state or create an authorization grant. This specification was drafted against the PR #126 schema-v2 base, where the durable store exposed no challenge-consumption, credential-update, grant-issuance, or evidence-append API. Descendant PR #129 now implements typed authentication challenge consumption, credential-state updates, allow/deny events, and atomic evidence append; it still exposes no grant-issuance or operation-dispatch API. The RP service remains non-authorizing.

## Implementation status — 2026-12-26

The following descendant draft checkpoints now implement portions of the original sequence. They remain unmerged and must be reviewed as one dependency chain:

- **PR #120** (`53a8b243e53679e0b3510d4c2a54bc5ed6c756ad`): backend-neutral WebAuthn adapter contract with concrete Rust 1.88/OpenSSL 3 and Rust 1.89+/RustCrypto implementations. The verifier result is opaque and adapter-owned.
- **PR #129** (`37355c51ad30067837ad30d64419f10224dbd89c`): schema v3 and typed store operations for principal/credential lifecycle, active credential snapshots, challenge creation, atomic authentication allow/deny, revocation, and evidence verification. Authentication state transitions append evidence atomically.
- **PR #127** (current head at this checkpoint: `c3a78fe0b90d5b57e0df71edf6b6e167a53f605b`): standalone Rust 1.89 RP service startup verifies SQLite integrity and the complete evidence chain before IPC binding. Its Rust 1.88, Rust 1.89, stable, license, and CodeQL Actions checks pass; Rust CodeQL is still running.
- **Not implemented:** grant issuance, operation-reservation APIs/state transitions, coordinator-to-verifier/store integration, browser ingress, trusted approval confirmation, external anti-rollback anchor, and production side-effect dispatch. The grants and operation-reservations tables are schema groundwork only; no public store methods issue grants or reserve/dispatch operations.

The original sequence below remains the acceptance plan. Completed implementation slices do not close the separate approval, recovery, independent-review, Debian 13/AppArmor, or production-readiness gates.
## Trust boundaries

1. **Browser/client input is untrusted.** Browser JSON, credential IDs, ceremony handles, request IDs, correlation IDs, display text, and client-supplied approval flags are never proof of authorization.
2. **WebAuthn adapter is a verifier, not an authorizer.** It verifies against the exact server-retained, typed ceremony state and configured RP ID/origin. It returns a successful verification result only after signature, challenge, origin, RP ID, user-presence, and user-verification policy checks. The browser never supplies serialized ceremony state.
3. **Authorization coordinator owns policy.** It binds the verified result to the durable challenge and the exact immutable request, checks principal/credential/trust state, and asks the durable store to commit the state transition atomically.
4. **Durable store owns persistence invariants.** It owns its SQLite connection and exposes only narrow domain operations. No raw connection, arbitrary SQL, public transaction closure, or general-purpose grant-creation endpoint is allowed.
5. **Approval UI is a separate trust boundary.** The agent cannot approve its own request, manufacture approval evidence, or call an approval-confirmation operation. A peer UID alone identifies an account, not a trusted UI process.

## Required authentication commit

The only successful authentication commit must be one SQLite BEGIN IMMEDIATE transaction. No network, UI, filesystem, process launch, or other external side effect may occur while this transaction is open.

Before entering the transaction, the verifier must have returned a successful, non-serializable, process-local verification result tied to the exact server-side ceremony. The coordinator must retain the durable challenge binding captured when the ceremony began. Neither result may be reconstructed from browser JSON or IPC fields.

Within the transaction, re-read and validate all mutable durable state. Do not trust pre-transaction reads as authoritative.

### Preconditions

- The challenge exists, is for authentication, is unconsumed, and has not expired according to a single trusted clock sample.
- Challenge digest, request ID, session ID, principal ID, credential-ID digest, canonical scope digest, and trust epoch all match the coordinator's retained request binding.
- The principal remains active and the credential remains active and belongs to that principal.
- The credential identity and immutable backup-eligibility (BE) value match the registered record.
- The credential state version equals the version used to prepare verification. A mismatch is a stale/concurrent-state conflict; never overwrite newer state.
- User verification (UV) is true. User presence, RP ID, origin, challenge, and signature verification have already succeeded in the adapter.
- Backup state (BS) cannot be true when BE is false. BE is immutable; BS may change only for a backup-eligible credential.
- The request scope is canonicalized by the coordinator and its digest matches the challenge. No client-provided scope string may widen it.
- The approval record, if the operation requires human approval, is valid, current, and bound to this exact request digest and trust epoch.

### Commit mutations

For an allowed authentication, the same transaction must:

1. Atomically consume the challenge using a conditional update (consumed_at IS NULL and all binding columns still matching); require exactly one changed row.
2. Update the credential's counter, BS, opaque verifier state, and state version using a conditional update against the previously read state version; require exactly one changed row.
3. Insert one immutable authorization decision/event tied to the consumed challenge, request, principal, credential, scope, trust epoch, and approval evidence.
4. Insert a grant only when policy permits it. The grant must bind the same request and scope, use a monotonically increasing generation, have a bounded expiry, and be unique for the authorization event/request.
5. Append the corresponding evidence-chain record, linking the previous digest and the canonical payload digest.
6. Commit. A failure at any point rolls back all mutations.

A denial after a cryptographically valid assertion must not create a grant. The coordinator consumes the matching challenge and appends an immutable denial/security decision in the same transaction, without issuing a grant. The denial record includes a bounded reason code and binds to the challenge's stored request/scope/trust values; client-supplied mismatch values are not copied into trusted fields. Stale credential versions, revoked principals/credentials, trust-epoch changes, request/scope mismatch, and counter anomalies are one-shot denials and can never be converted into success by retrying the same ceremony. The migration must add an explicit decision outcome (allow/deny) and bounded denial reason to authorization events; the grant trigger must permit grants only for allow decisions. A denial does not update credential state unless a separately specified rule requires it. Invalid signatures or malformed assertions do not consume a challenge. The adapter must preserve the distinction between a cryptographically verified assertion with UV=false and a cryptographically invalid assertion, so the coordinator can consume and record the former as a denial without authorizing it.

### Counter and backup-state rules

- Preserve the full unsigned 32-bit sign counter.
- If both stored and returned counters are zero, treat the counter as providing no monotonic clone signal; do not invent one.
- If a non-zero counter is expected to advance and the returned value is non-increasing, deny authorization and record a security anomaly. Do not describe that signal as conclusive proof of cloning.
- Never lower a stored counter.
- BE is immutable after registration.
- BS may change only when BE is true; reject BE=0/BS=1.
- Counter and BS changes are committed with the challenge consumption and authorization decision, never in a separate write.

## Typed API and crate-boundary requirements

- Do not expose Connection, Transaction, arbitrary SQL, or a caller-supplied transaction closure.
- Do not add generic issue-grant, consume-challenge, or update-credential IPC operations.
- Do not deserialize a VerifiedAuthentication or equivalent proof object from IPC or browser input.
- Change the backend contract to return an associated, adapter-specific opaque verification type. The concrete RustCrypto adapter (and any future OpenSSL adapter) owns that type's private fields and construction; expose read-only accessors only. It has no serde implementation and no public unchecked constructor. The RP service binds to its selected concrete adapter at compile time rather than accepting verifier implementations from plugins or IPC.
- Keep the coordinator in a private RP-service module. It alone may translate the adapter's opaque result into a narrow durable-store commit command. Rust public visibility is not a security boundary against malicious linked code; the trust boundary is the dedicated RP-service process, its reviewed static dependency graph, and the absence of any IPC operation that accepts commit commands or proof objects.
- The durable store may expose a narrow domain-specific commit method to its trusted RP-service caller, but must not expose Connection, Transaction, arbitrary SQL, a caller-supplied transaction closure, or general-purpose grant issuance. The agent and approval clients receive no database path, database handle, or credential-state bytes.
- Keep the current authorization_enabled=false response until the full chain is implemented and independently reviewed.

## Concurrency, replay, and recovery

- Use BEGIN IMMEDIATE and conditional updates; do not rely on an in-process mutex as the cross-process correctness mechanism.
- Two assertions prepared from the same credential version must not both commit. The first successful version transition wins; the second is a stale-state denial.
- Challenge consumption and grant uniqueness must be enforced by both SQL constraints and coordinator checks.
- Process restart invalidates all in-memory typed ceremony state. An unexpired database challenge without its paired verifier state is not sufficient to finish a ceremony.
- A crash before commit leaves no partial challenge/credential/grant/evidence transition. A crash after commit leaves the complete transaction; it does not prove any external side effect happened.
- Grant revocation, trust-epoch change, and principal/credential revocation must invalidate pending work at the final commit boundary.
- Evidence verification, backup/restore, anti-rollback anchoring, and filesystem/storage power-loss testing remain separate requirements. SQLite integrity check alone does not establish freshness or anti-rollback.

## Trusted approval UI gate

The approval UI must be independently trusted before any human-approval-required grant can be issued.

- The approval UI runs under a distinct, dedicated UID and an enforcing confinement profile on the supported target system.
- Validate the kernel-reported peer security label (for example, AppArmor label via SO_PEERSEC) against an exact allowlist. A UID match alone is insufficient. If the kernel, LSM, socket option, or expected label is unavailable, fail closed.
- The UI must display a service-owned immutable request snapshot: requesting principal, exact action, target, parameters, scope, expiry, and material consequences. The displayed digest must be the digest bound to the challenge and eventual grant.
- Confirmation must be an explicit, foreground user action. No agent request, CLI flag, environment variable, headless mode, automation/plugin callback, or synthetic IPC message may stand in for user confirmation.
- Approval evidence must bind UI identity, request digest, trust epoch, decision, and time. It must be single-use and checked again in the final transaction.
- Polkit authorization or peer UID alone does not prove that the user saw the correct content or that the displayed content was not substituted.
- The approval UI must not receive the user's security-key PIN. The authenticator handles its own PIN/UV interaction.

### Required target-system validation

Before enabling this boundary, test on a real Debian 13 Trixie system with AppArmor enabled and enforcing:

1. Confirm the RP service and approval UI have distinct UIDs and expected AppArmor profiles.
2. Confirm the service reads the exact peer label from the accepted Unix socket using SO_PEERSEC.
3. Confirm the expected label is accepted and a same-UID peer under a different profile is rejected.
4. Confirm an unconfined peer, missing label, unsupported socket option, and profile transition all fail closed.
5. Confirm the label is not inferred from a client-supplied field and cannot be overridden by configuration writable by the agent/UI.
6. Confirm the UI displays the immutable request snapshot and that changing any field invalidates the approval binding.
7. Capture test evidence and exact OS/kernel/AppArmor versions. Do not claim Debian 13 validation from Linux Mint testing.

The local rig currently identified in project notes is Linux Mint 22.3; that is not a substitute for the Debian 13 target-system gate. This test remains blocked until an actual Debian 13 environment is available.

## Implementation sequence and acceptance gates

1. **Schema/API design:** add decision outcome and bounded denial reason to authorization events; define trust-epoch storage and approval-evidence representation; change the backend trait to an associated opaque adapter-specific result type; and bind the RP service to its concrete verifier at compile time.
2. **Store transaction implementation:** add only narrow typed methods; test rollback at every mutation boundary, conditional-update row counts, duplicate/replay, expired challenge, revoked state, scope/trust mismatch, and evidence-chain continuity.
3. **Concurrency tests:** race two valid assertions against one challenge and two challenges against one credential version; exactly one state transition may win where state conflicts.
4. **Coordinator integration:** connect the backend verifier to the transaction coordinator without adding browser ingress or agent-facing issuance operations.
5. **Approval UI prototype:** implement immutable request display and explicit confirmation, then validate peer labels on Debian 13/AppArmor enforcing.
6. **Independent review:** review threat model, code, migrations, failure behavior, and exact-head CI before any authorization capability is enabled.
7. **Deployment and hardware ceremony:** only after all prior gates, test a real YubiKey ceremony in a controlled environment. No production side-effect adapter is part of this milestone.

## Explicit non-goals

This checkpoint does not enable authorization, grant issuance, browser HTTP ingress, registration, credential enrollment, approval confirmation, operation dispatch, or production deployment. It does not assert that a YubiKey has been integrated end-to-end. All these remain disabled until the gates above are completed and reviewed.
