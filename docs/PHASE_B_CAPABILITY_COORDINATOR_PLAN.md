# Phase B Prototype Plan: Host-Side Capability Coordinator

**Status:** Proposed design; no runtime implementation or authority granted.
**Parent:** Phase A engineering contracts, PR #34 (merged).
**Baseline:** Guardian `main` at `fd5add933a629312aec7d0fa0219f859e4fa680e` (2026-12-14), after Phase A PR #34 merged. G2 trusted-base, read-only App, object-format, and G2-P2 hardening work is already on main; this plan does not depend on unmerged G2 branches.
**Decision owner:** Single accountable maintainer.
**Scope:** A deterministic, in-process authorization coordinator exercised only through simulated operations and adversarial tests.

## 1. Purpose and non-goals

The first executable prototype should prove that Guardian can enforce host-issued authority independently of an agent or model. It is a small security kernel for authorization decisions, not an autonomous coding agent.

It must demonstrate:
- unforgeable-in-process grant references and host-only grant issuance;
- exact task, repository, revision, branch, operation, and path scope;
- atomic concurrent budget reservation and conservative settlement;
- expiry and revocation checked at every operation boundary;
- replay and duplicate-operation rejection;
- attributable, ordered decision evidence;
- fail-closed behavior for stale, ambiguous, or malformed requests.

It must not:
- read or write the repository filesystem;
- execute commands, build scripts, tests, or PR-controlled code;
- make network requests or call GitHub;
- load credentials, secrets, or model-provider data;
- invoke a model or accept model-authored authority;
- create commits, push branches, publish reviews/comments, merge, release, or deploy;
- persist grants across process restarts;
- change the existing review engine or schema-v1 output.

The prototype is not a sandbox, durable audit system, production capability service, or security certification.

## 2. Proposed module boundary

Add a self-contained library module, tentatively `src/agent_capability/`, only after this plan is approved. Keep the existing deterministic review path independent.

Suggested internal separation:

- `model.rs`: closed operation vocabulary, immutable scope types, budget types, status enums.
- `coordinator.rs`: host-owned grant registry, authorization, reservation, settlement, expiry, revocation.
- `ledger.rs`: synchronized state and atomic budget accounting.
- `evidence.rs`: typed event records and an append-only sink interface.
- `tests.rs`: unit and adversarial concurrency tests.

No new dependency is required for the first prototype. Prefer the Rust standard library and safe Rust. Do not add `unsafe`.

The coordinator owns all mutable authorization state. Agent-facing code receives only an opaque, non-serializable handle/reference and narrowly scoped operation permits. Grant fields, issuer credentials, revocation state, and budget counters are never exposed as mutable agent data. A handle is not authority by itself: every request is resolved against the host registry and revalidated.

## 3. Trust and authorization model

### 3.1 Principals

Represent separately:
- **Maintainer:** the accountable human who explicitly authorizes a bounded task.
- **Host issuer:** trusted Guardian host code that validates the authorization event and issues the grant.
- **Agent subject:** the process/component requesting an operation; it cannot issue or enlarge grants.
- **Coordinator:** the enforcement point that validates and reserves each operation.
- **Operation adapter:** the eventual component that performs a permitted effect. In this prototype it is a deterministic simulator only.

The maintainer authorization event must identify the task, exact proposed scope, budget, expiry, and policy version shown to the maintainer. The host records the authorization event and its digest before issuing a grant. A model response, plan, tool call, or generated text is never authorization.

The prototype has no interactive approval UI. Unit tests may construct internal host authorization fixtures, but no public test-only API or production CLI switch may mint authority.

### 3.2 Grant contents

A host-issued grant binds immutable values:
- unique grant ID and grant generation;
- task ID and agent subject ID;
- numeric repository ID and canonical repository name;
- exact base commit and candidate commit;
- exact branch/ref;
- closed set of operation kinds;
- explicit path scope, where applicable;
- finite operation and resource budgets;
- monotonic expiry deadline;
- host policy digest/version;
- authorization-event ID/digest;
- revocation epoch at issuance.

No wildcard operation, repository, branch, or path scope is permitted in the prototype. No capability to modify Guardian's own global invariants can be represented.


### 3.4 Bounded, portable path namespace

The simulated prototype does not need full operating-system path support. To make comparisons deterministic and avoid ambiguous aliases before any later adapter is designed, version 1 uses this deliberately restrictive lexical namespace:

- At most 256 allowed paths per grant; each path is 1–512 ASCII bytes, at most 32 components, and each component is 1–128 bytes.
- Components are separated only by `/`. Reject absolute paths, empty components, `.`/`..`, trailing dot/space, backslash, colon, NUL/control bytes, and Windows-invalid `<>:"|?*` characters.
- Reject Windows device-name stems (case-insensitive `CON`, `PRN`, `AUX`, `NUL`, `CONIN$`, `CONOUT$`, `COM1`–`COM9`, and `LPT1`–`LPT9`) and any `.git` component (case-insensitive).
- Reject non-ASCII path bytes in this prototype. This avoids Unicode normalization and confusable-character ambiguity; it is an explicit v1 limitation, not a claim that Unicode paths are inherently unsafe.
- The allowed-path set must not contain case-insensitive collisions at any component prefix. For example, `Src/lib.rs` and `src/tests.rs` are ambiguous on case-insensitive filesystems and are rejected together.
- An operation request must use the exact path spelling present in the grant. No case folding or normalization is performed at request time.

These are lexical checks only. They do not establish filesystem safety, symlink safety, mount confinement, or race resistance. No path is opened or written by this prototype. A future workspace adapter requires a separate OS-specific, descriptor-relative path-resolution design and acceptance tests.

### 3.3 Closed operation vocabulary

Begin with simulated, non-side-effecting operation kinds only:
- `InspectSnapshot`
- `EvaluatePolicy`
- `RunVerificationSimulation`
- `PreparePatchSimulation`

These names describe authorization test cases, not implemented capabilities. Do not include generic `Shell`, `Network`, `FilesystemWrite`, `GitPush`, `ReviewPublish`, `Merge`, `Release`, or `Deploy` operations. Adding a new operation kind requires a separate threat analysis, adapter contract, budget model, and explicit approval.

## 4. Authorization and operation lifecycle

For each request, the coordinator performs one atomic validation-and-reservation transaction under the ledger lock:

1. Resolve the opaque grant reference in the host-owned registry.
2. Verify grant is active, unexpired using a monotonic clock, and not revoked.
3. Match subject, task, repository ID/name, branch, base/candidate commits, policy digest, operation kind, and path scope exactly.
4. Validate the path against the prototype's deliberately narrow portable-path grammar, then require an exact allowlist match. Reject absolute paths, parent traversal, empty/dot components, platform separator ambiguity, case-fold collisions, non-ASCII/normalization-ambiguous paths, Windows device names/invalid characters, `.git` components, and overlong paths. No filesystem path is opened by this prototype.
5. Check request idempotency key and reject replay/duplicate operation IDs.
6. Atomically reserve all applicable budget dimensions before returning a permit.
7. Append an authorization/reservation evidence event.
8. Return a non-cloneable operation permit bound to the exact immutable request and reservation.

The lock protects validation and reservation, not execution. The simulated adapter runs outside the lock. Settlement reacquires the ledger lock and can occur only once for that reservation.

Reservation states:
- `Reserved`: budget is held; no adapter outcome recorded yet.
- `ReleasedNotStarted`: adapter proves it did not begin; reservation can be released.
- `ConsumedCompleted`: operation completed; reserved budget is settled as consumed.
- `ConsumedOutcomeUnknown`: operation may have taken effect or its result is ambiguous; budget remains consumed and no automatic retry is permitted.

A dropped permit, panic, process interruption, or ambiguous adapter response must never silently refund a reservation. For the prototype, an unclosed permit is conservatively settled as outcome unknown when the coordinator can observe its drop. Process termination loses in-memory state and is explicitly outside durability guarantees; restart must not reconstruct or reuse old grants.

### 4.1 Revocation and races

Revocation increments a host-owned epoch and marks the grant revoked under the same synchronization boundary used for reservation. Requests beginning after revocation must fail. A request already reserved before revocation is considered in-flight; this prototype does not claim revocation can undo an already-authorized operation. The simulator must expose this boundary in tests.

For future real side effects, the adapter must revalidate immediately before acting and use remote conditional updates/compare-and-swap where supported. The prototype cannot establish that remote race guarantee because it performs no remote operation.

### 4.2 Expiry

Use an injected monotonic clock abstraction for deterministic tests. Wall-clock timestamps may be recorded as descriptive evidence metadata but must not decide grant validity. Expiry is checked during issuance and every authorization/reservation.

## 5. Atomic budgets

Budgets are host-defined finite counters, not agent-adjustable values. Initial dimensions:
- total authorized operations;
- per-operation-kind count;
- total simulated input bytes;
- total simulated output/patch bytes;
- cumulative simulated execution units.

A reservation checks and increments every applicable dimension atomically. Concurrent requests cannot observe the same remaining capacity and oversubscribe it. Settlement consumes reserved units; a proven not-started operation releases them. Unknown outcomes consume them conservatively.

No API allows an agent to increase, reset, or transfer budget. Renewal creates a new grant after a new maintainer authorization event; it does not mutate the old grant.

## 6. Evidence contract

The prototype emits typed events for:
- authorization request accepted/rejected;
- grant issued;
- operation reservation accepted/rejected;
- operation settled (not started, completed, or unknown);
- grant revoked, expired, exhausted, or closed.

Each event binds task, grant, subject, repository ID, branch, base/candidate commits, operation ID/kind, scope digest, policy digest/version, authorization-event reference, monotonic sequence number, event time metadata, budget reservation/settlement, and stable reason code.

Never record secret values, private keys, access tokens, Authorization headers, or raw secret-bearing environment values. Sanitize rejected input; do not echo untrusted payloads into evidence.

The first prototype uses an in-memory sink to test event semantics and ordering only. This is **not** tamper-resistant or durable audit evidence. Grant and request fields, identifiers, and the path namespace must be bounded before allocation/iteration. Before any production claim, a separate storage design must enforce append-only writes, authenticated event origin, integrity protection, concurrency ordering, key custody/rotation where signatures are used, retention, access control, backup, and recovery.

## 7. Failure semantics

All unknown, stale, malformed, out-of-scope, over-budget, revoked, expired, replayed, or internally inconsistent requests fail closed with stable reason codes. No fallback to broader authority is permitted.

A failure to append required authorization evidence must prevent permit issuance. A failure to append a required settlement event must conservatively transition the reservation to `ConsumedOutcomeUnknown`, consume its reserved budget (never refund it), poison the ledger, and deny every subsequent capability operation (grant issuance, revocation, reservation, and settlement) from that coordinator instance even when the accounting ledger otherwise appears internally consistent, because the required evidence stream is incomplete. The in-memory prototype has no reconciliation or recovery path; the poisoned instance remains unusable for its lifetime. A process restart creates a fresh empty instance and does not restore old grants or authorization-consumption state. Any production recovery path requires a separate durable, transactional reconciliation design and acceptance checkpoint.

Do not conflate:
- authorization decision;
- operation execution result;
- budget settlement;
- review finding status;
- task readiness or maintainer acceptance.

Passing coordinator tests does not mean a task is safe to merge.

## 8. Adversarial verification plan

The prototype is not accepted on happy-path tests alone. Required negative and concurrency tests include:

### Grant integrity and scope
- Agent cannot construct, clone, serialize, modify, or self-issue a valid grant handle.
- Unknown, forged, stale-generation, cross-task, cross-subject, cross-repository, cross-branch, base-commit-mismatch, candidate-mismatch, and policy-digest-mismatch references are denied.
- Operation not in the closed grant set is denied.
- Path absolute, traversal, empty, dot, separator-confused, case/normalization-ambiguous, non-ASCII, overlong, Windows-reserved, `.git`, and out-of-scope requests are denied; case-fold collisions in any allowed-path prefix reject the grant.
- No wildcard silently broadens a scope.

### Bounded input and path namespace
- Oversized grant identifiers, scope strings, path counts, paths, and path components are rejected before grant insertion.
- Non-ASCII paths, Windows-invalid characters/device names, trailing dot/space, and `.git` components are denied.
- Case-fold collisions across full paths or shared directory prefixes reject the grant.
- A request that changes only path case is denied; exact allowlist spelling is required.

### Lifecycle, expiry, and revocation
- Expired grants fail before reservation.
- Revoked grants fail before reservation.
- Revocation racing with requests has a deterministic linearization point: each request is either reserved before revocation or denied after it; no partially updated ledger state.
- Double settlement, settlement by wrong permit, and settlement after closure are denied.
- Dropped/ambiguous permits do not refund budget.
- Old grant handles cannot become valid after renewal or registry generation change.

### Replay and idempotency
- Repeated operation ID is rejected.
- Same idempotency key with different immutable request parameters is rejected.
- A duplicate request cannot obtain a second permit or double-consume/refund a reservation.

### Budget concurrency
- Many threads race for the final operation slot; no more than the granted number are reserved.
- Multiple budget dimensions are reserved atomically; no partial reservation leaks.
- Failed preflight does not change counters.
- Proven not-started settlement releases exactly the reserved amount.
- Completed and unknown outcomes consume exactly the reserved amount.
- Agent cannot raise budget through request parameters or race renewal.

### Evidence and fail-closed behavior
- Every accepted/rejected authorization has a stable reason and event sequence.
- Evidence sink failure prevents permit issuance.
- Evidence ordering remains monotonic under concurrency.
- Secret-like fields and raw untrusted payloads are not emitted.
- Internal lock poisoning or inconsistent ledger state fails closed; no silent recovery that grants authority.

Use deterministic barriers and injected clocks rather than sleep-based race tests. Keep tests local, bounded, and independent of live GitHub, credentials, model APIs, or external services.

## 9. Prototype implementation boundaries

If separately approved after this plan:
1. Implement the module and internal unit tests only.
2. Keep it unreachable from the production CLI and existing review execution path.
3. Do not add filesystem, process, network, Git, or model adapters.
4. Do not add persistent grant storage or credential handling.
5. Do not grant capabilities to an actual agent.
6. Do not alter GitHub App permissions, rulesets, required checks, branch protection, or PR approval policy.
7. Run formatting, check, all tests, and Clippy; add focused concurrency/adversarial tests.
8. Provide a code-to-contract traceability table and negative-test evidence before requesting any subsequent authority.

The first implementation should be small enough to audit. If an interface requires broad generic dispatch, dynamic plugins, ambient environment access, or an unrestricted callback, narrow the design rather than adding a general-purpose escape hatch.

## 10. Acceptance criteria

The prototype design/implementation gate is met only when:
- every public entry point has a documented trust boundary;
- no agent-facing API can mint or expand authority;
- every operation is bound to immutable task/repository/revision/scope inputs;
- authorization and budget reservation are atomic;
- expiry, revocation, replay, and settlement are enforced;
- ambiguous outcomes never cause an automatic retry or budget refund;
- all required adversarial tests pass deterministically;
- evidence failure is fail-closed;
- the module remains disconnected from real side effects and production CLI;
- no existing v1 review behavior or G2 policy branch is modified.

## 11. Explicit limitations and future decisions

This prototype does not prove:
- security against a compromised host process, root, kernel, or same-user process;
- safety of executing untrusted code;
- filesystem path safety in a real workspace;
- remote GitHub compare-and-swap behavior;
- durable/tamper-resistant audit storage;
- correctness under process crash/restart;
- model-provider privacy or prompt-injection resistance in a full agent;
- SOC 2 compliance or independent assurance.

Future decisions remain separate: persistent grant storage, cryptographic handle design across process boundaries, actual isolated workspace execution, OS sandbox selection, model/data egress policy, real GitHub read/write adapters, and any autonomous merge/release authority.

No autonomous merge, release, deployment, or policy-self-modification authority is proposed by this plan.
