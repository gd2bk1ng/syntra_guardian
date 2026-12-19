# Phase B: One-Time Maintainer Authorization Consumption

**Status:** Implemented as a test-only, in-memory prototype; exact local verification passed on the current rebased head, with fresh hosted verification pending.
**Parent:** PR #38, `implementation/phase-b-counter-exhaustion-tests`.
**Implementation:** PR #39 candidate, `implementation/phase-b-one-time-authorization`.
**Scope:** `src/agent_capability.rs` under `cfg(test)`; no production capability integration.

## Security objective

A single host-accepted maintainer authorization event may create at most one grant in a coordinator instance. Replaying the same event must not mint a second grant, even if a caller changes the event digest or other grant fields.

This is a prerequisite to—not permission for—integrating real capabilities.

## Enforcement

- The coordinator ledger maintains a host-owned map from authorization event ID to the digest accepted at issuance.
- `HostAuthority::issue` validates the record, then checks the event ID against this consumed-event map while holding the same ledger mutex used for grant creation.
- An already-consumed event ID is rejected with `AuthorizationAlreadyConsumed`, independent of a changed digest.
- Grant-ID and evidence-sequence arithmetic are preflighted before the authorization is consumed.
- The `grant_issued` evidence record carries the authorization event ID and digest; its append must succeed before the event is marked consumed and the grant is inserted.
- A failed evidence append leaves the event unconsumed, allowing a safe retry because no grant was issued.
- Successful consumption, grant creation, and counter updates occur under one process-local critical section. Concurrent attempts for the same event serialize; exactly one may succeed.

## Required negative and concurrency coverage

- Exact authorization replay is denied.
- Reusing an event ID with a different digest is denied.
- Concurrent attempts using the same authorization event create exactly one additional grant.
- Evidence append failure creates no grant and does not consume the event; retry after the sink recovers succeeds once.
- Grant-ID and evidence-sequence exhaustion leave the event unconsumed and create no grant.
- Existing expiry, revocation, scope, operation replay, budget, settlement, evidence-failure, mutex-poisoning, and counter-exhaustion tests remain in place.

## Trust boundary and limitations

The prototype receives `AuthorizationRecord` as trusted host input. It does **not** authenticate a human identity, verify a signed approval, establish that the exact scope was displayed to a maintainer, or prove that a maintainer approved the event. The future host authorization ingress must perform those checks before constructing a trusted record.

Consumption is held only in process memory. It prevents replay during one coordinator instance's lifetime, but it is lost on process termination and does not prevent a previously used event from being replayed after restart. Production integration requires a durable, transactional, host-controlled store that atomically records authorization consumption and grant issuance, with crash recovery and concurrency guarantees across processes/hosts as applicable.

The in-memory evidence log is not durable or tamper-resistant. This work adds no real adapters, persistence, filesystem/process/network/GitHub/model access, credentials, repository writes, commits, pushes, review publication, merges, releases, or deployments. The coordinator remains disconnected from the production CLI and review path. No SOC 2 certification or production security claim is made.

## Acceptance gate

Before any real capability adapter is considered, a later checkpoint must separately specify and verify:

1. Authenticated maintainer authorization ingress, including exact scope presentation and event provenance.
2. Durable atomic one-time consumption with crash-safe idempotency and replay rejection.
3. Adapter-side revalidation of immutable operation scope immediately before each side effect.
4. Explicit revocation, expiry, cancellation, ambiguous-outcome, and remote reconciliation behavior.
5. A durable evidence boundary with defined integrity, access, retention, recovery, and key-custody controls.
6. A sandbox and least-privilege adapter design appropriate to the specific operation.

Passing the present prototype tests does not satisfy these later gates and does not authorize real capabilities.
