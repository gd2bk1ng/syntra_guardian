# Phase B Draft Stack — Technical Acceptance Register

**Review checkpoint:** 2026-12-19
**Repository main:** `c6b697ec07625507fbe9bc13d77848b8d3920efa`
**Status:** PRELIMINARY ASSISTANT-ASSISTED MAINTAINER REVIEW — NOT INDEPENDENT SECURITY ASSURANCE
**Disposition:** PRs #36–#45 remain OPEN / DRAFT / UNMERGED. No production authorization, agent, or side-effect integration is accepted by this register.

## 1. Scope and evidence boundary

This register records a read-only review of the current GitHub PR heads, changed files, source and design documents for Phase B PRs #36–#45. The review inspected the coordinator prototype (#36–#39), durable authorization ingress plan (#40), canonical authorization document (#41), WebAuthn/approval design and amendments (#42–#43), implementation plan (#44), and SyntraKey foundation/UP-UV assessment (#45).

All ten PRs have five required exact-head checks completed successfully: Guardian CI (format/check/test/Clippy), Rust 1.88 MSRV, CodeQL Rust, CodeQL Actions, and Third-party License Policy — 50/50 required contexts at the readback. This confirms those revisions passed the repository's automated checks. It does **not** establish design acceptance, independent second-person review, authenticated human approval, production security, or permission to merge.

This is an assistant-assisted source/design review. It is not an independent security audit, penetration test, formal verification, auditor opinion, or SOC 2 assurance evidence. No code execution or mutation of these draft branches was performed during the review.

## 2. Current stack and disposition

| PR | Current head | Current base | Reviewed scope | Disposition |
|---:|---|---|---|---|
| #36 | `9836e61c12f4eca4fca6442c030349cba3fa6d64` | `main`; historical fork/base SHA `a2622865fdb56a6eda9d36a6aedcd12185c4337c` (current main at review: `c6b697ec07625507fbe9bc13d77848b8d3920efa`) | In-memory capability coordinator prototype; module is test-only | Keep draft; blockers B1–B5 |
| #37 | `f536131dd74560f577031723491362af4b6d0a81` | #36 at its head | Coordinator sequencing, counters, concurrency and evidence ordering | Keep draft; positive hardening, parent acceptance required |
| #38 | `b910a75a32c83611af9cf3d7c2fdd31b1296aefc` | #37 at its head | Settlement overflow preflight and conservative unknown outcome | Keep draft; retain B5 accounting-invariant hardening |
| #39 | `78bda8c253bbadb3d5701d52df761550989fb035` | #38 at its head | One-time authorization-event consumption | Keep draft; process-local replay protection only |
| #40 | `2dbdd11868df3d13fa91a34c0d1f02515ea4f197` | #39 at its head | Design for authenticated/durable ingress and replay-safe transaction | Keep draft; design only |
| #41 | `0742f35df1709ad08a3be0874cf5bcc3ed40986f` | #40 at its head | Canonical authorization model, deterministic encoding and digest | Keep draft; no authenticator or coordinator integration |
| #42 | `b05cda0c6acc195e9093594dea359bbfa8a3add5` | #41 at its head | WebAuthn approval design | Keep draft; design only |
| #43 | `4e653522da4ec33317f1ef706c8e87c6a4fd26cc` | #42 at its head | Origin, client-data JSON and duplicate-member security requirements | Keep draft; implementation remains gated |
| #44 | `7193531d9e457f547e4dfd33b656cdfd2fe0e353` | #43 at its head | Slice B implementation sequence and B0 preflight | Keep draft; B0 not complete |
| #45 | `51c50936fe3684422331556879858cb6a5fe231c` | #44 at its head | SyntraKey authenticator assessment and UP/UV acceptance matrix | Keep draft; PARTIAL / BLOCKED |

GitHub currently reports the intended predecessor chain for all ten PRs. No merge, rebase, branch deletion, force push, or close is part of this review. The oldest PR #36 is based on an earlier `main` checkpoint. An isolated temporary Git comparison from that base to current `main` found 13 intervening paths, all under `docs/`; no source, Cargo manifest/lockfile, build, or workflow path changed in that specific interval. This suggests low code-conflict risk, but does not remove the need for an exact-base rebase and fresh checks before eventual acceptance.

## 3. Positive implementation/design observations

### Coordinator prototype (#36–#39)

- PR #36 registers `agent_capability` only under `#[cfg(test)]`; it is absent from normal production builds and is not connected to the CLI or real side-effect adapters.
- The prototype uses opaque non-cloneable grant handles, bounded input/path metadata, closed operation types, exact scope and expiry checks, budget reservation, idempotency/replay sets, and mutex-serialized decisions.
- PR #37 improves linearized decision/evidence ordering and preflights monotonic counters before mutation. Its concurrency and adversarial tests are useful.
- PR #38 preflights spent counters before settlement writes. When evidence append fails, it conservatively accounts for an unknown outcome and poisons the in-memory ledger rather than refunding potentially used authority.
- PR #39 serializes event consumption with grant creation and evidence append. Tests exercise concurrent reuse of the same event ID.

### Canonical authorization model (#41)

- The model uses a versioned, domain-separated TLV encoding, fixed-width big-endian integers, deterministic ordered sets/maps, exact UTF-8 bytes, and a fixed digest vector.
- It bounds the path namespace and rejects traversal, `.git`, Windows device-name stems, invalid characters and case-fold prefix collisions.
- It binds the complete typed document into SHA-256, including task summary, principal/host/audience, source revisions, operations, path set, budgets, network/secret policy, trust epoch and expiry.
- The module is **private but compiled in normal builds** (`mod authorization_document` is not gated by `#[cfg(test)]`). It is not a public API and is not wired into an authentication, grant-issuance, or execution path. The separate coordinator prototype in PR #36 remains test-only.
- The digest is not a signature, assertion, authenticated identity, or evidence that a human saw or approved the displayed document.

### Durable/WebAuthn design (#40–#45)

- PR #40 correctly separates cryptographic assertion verification from the serialized durable write transaction, requires a unique request ID, and makes challenge consumption, event insertion, grant creation and evidence append atomic.
- Its restore design correctly recognizes that a valid old backup can roll back replay/revocation state. Without an independent monotonic anchor, recovery must use an explicit offline rebootstrap and invalidate old grants/challenges/credentials.
- PR #42 requires a fresh challenge, exact origin/RP binding, signature verification and both user-presence and user-verification flags.
- PR #43 correctly requires duplicate-key-aware JSON parsing, exact origin equality, strict type checks for `crossOrigin`, rejection of `topOrigin` for the initial top-level client, and signature verification over exact original client-data bytes.
- PR #45 correctly distinguishes registration flags under `attestation: none` from signed assertion UP/UV proof. It does not select a device, library or production path.

## 4. Acceptance blockers

These are requirements before any production adapter, approval service, agent capability or consequential action is considered. They do not imply an exploitable defect in the currently shipped read-only Guardian CLI.

### B1 — Authenticate the authorization event and prove human approval

The coordinator's `AuthorizationRecord.event_id` and `event_digest` are plain strings. `HostAuthority::issue` checks syntax and process-local reuse; it does not verify a signature, WebAuthn assertion, principal, fresh challenge, origin, trusted display, or authenticator state. A caller constructing an `AuthorizationRecord` is not proof of maintainer approval. A future host-only verification boundary must produce an unforgeable verified-authorization value bound to the exact canonical document digest, principal, challenge/session, audience, trust epoch and credential status. The agent/model must never mint that value.

### B2 — Make replay protection durable, bounded and rollback-aware

The grants, reservations, consumed-event map, operation/idempotency sets and evidence log are volatile in-memory collections. Process restart discards replay and revocation history; the collections have no lifetime quota/retention policy. Production acceptance requires a durable transactional store, database uniqueness constraints, atomic issuance/consumption/evidence, crash-injection tests, cross-process concurrency, disk-full/corruption handling, backup/restore validation, independent anti-rollback or mandatory offline rebootstrap, and safe tombstone-compaction rules.

### B3 — Bind the full immutable operation request through the evidence chain

The current reservation stores grant ID, operation kind, usage counters and state—not the complete `OperationRequest`. `OperationPermit` retains a weak ledger reference, reservation ID and settled flag. `EvidenceEvent` omits the exact operation ID/idempotency key, principal, task, repository identity, base/candidate revisions, path, policy digest/version, resource request and canonical authorization-document digest. Future host code must bind the same immutable request and digest to verified approval, grant, reservation, permit, adapter receipt and evidence, with versioned mapping/equivalence tests.

### B4 — Do not accept caller-asserted “not started” as proof

`OperationPermit::settle` currently accepts `Settlement::ReleasedNotStarted` from its caller. No independent operation-start proof exists in the prototype. A future adapter must only release a reservation through a host-controlled pre-start cancellation transition or authoritative adapter receipt. Once an external side effect may have started, an uncertain outcome must consume the budget and be reconciled; do not refund based on an agent/model assertion. Exactly-once external effects require operation-specific idempotency and reconciliation, not just a process-local permit.

### B5 — Detect accounting invariant underflow and bound state

`subtract_usage` and `decrement` still use saturating subtraction. If a reserved counter is missing or too small, the code can silently convert the inconsistency to zero instead of poisoning the ledger. Future hardening should use checked subtraction, fail closed on any underflow/missing entry, and add direct adversarial tests. Add bounded quotas/retention for grants, reservations, operation IDs, idempotency keys and evidence; memory exhaustion must not silently compromise availability or auditability.

### B6 — Integrate the canonical document without weakening its scope

The canonical v1 document includes host/principal/audience, separate base and candidate repository identities, network egress, secret visibility, max retries, max patch bytes, trust epoch and UTC expiry. The earlier coordinator `AuthorizationRecord`/`GrantScope` model does not represent all those fields and no verified adapter currently consumes the canonical digest. Before production, define one versioned mapping; refuse any field/policy the adapter cannot enforce; bind the canonical digest end-to-end; and prove equality of normalized authority through issuance, request validation and evidence. Do not maintain two independent parsers/scope validators with different grammars.

### B7 — Enforce TTL and actual usage at the host boundary

The canonical format rejects zero expiry but does not by itself prove that an expiry is future or within a maximum TTL. The prototype uses a process-monotonic timestamp; the canonical document uses UTC Unix milliseconds. A future host service must validate a maximum TTL against a trusted wall clock and safely establish a monotonic runtime deadline. It must measure actual input/output/patch/retry/execution use at adapters rather than trust caller-supplied usage estimates.

### B8 — Prevent Unicode display spoofing in a future approval UI

The canonical task-summary validator rejects control characters but does not explicitly reject Unicode format/bidirectional override/isolation characters. The digest binds the exact bytes but does not guarantee a faithful visual presentation. Before a trusted approval UI exists, reject those characters or use a demonstrably bidi-isolated/escaped representation, with adversarial rendering tests. Display must never interpret summary content as markup.

### B9 — Reconcile historical parent references

The actual GitHub PR bases currently chain #36–#45 correctly. Some documents embed historical parent SHAs that differ from the current predecessor head. An isolated comparison of each historical/current parent pair found the same 22 changed paths: two workflow additions, a `src/main.rs` generic-error/help update, packaging/license files and documentation; no Cargo manifest or lockfile changed. These are historical checkpoint pins, not the current branch base. Before acceptance, label them explicitly as original/historical parent revisions and separately record each current PR base/head. Do not infer a broken live PR base from stale text, and do not rewrite/rebase the stack out of order.

## 5. Slice B / SyntraKey B0 remains blocked

- PRs #40–#45 contain design and assessment, not a working approval service, authenticator adapter, credential store, SQLite/IPC implementation or production grant path.
- B0 must freeze supported Debian 13 and exact browser builds, localhost secure context, origin/RP ID/port, service audience, WebAuthn library version, Rust MSRV, license, advisory status, parser behavior and algorithm allowlist before any dependency or source change.
- PR #44 explicitly gates implementation on B0 evidence and approval.
- PR #45 remains PARTIAL / BLOCKED: no real Debian 13 browser ceremony, physical FIDO2 key ceremony, SyntraKey UHID/CTAP2 ClientPIN ceremony, or independent security review has been completed. No library or authenticator was selected.

### B0 candidate metadata snapshot — 2026-12-19 (research only; no selection)

The metadata review separates three roles that must not be conflated: (1) Guardian as WebAuthn relying party (RP/server), (2) a client application that talks to an external physical FIDO2 key over CTAP2, and (3) a software authenticator core/virtual device that may expose UHID. A crate in one role does not substitute for the others.

| Candidate and version inspected | MSRV / license metadata | Role and relevant features | Limitations for this project |
|---|---|---|---|
| [webauthn-rs 0.5.5](https://docs.rs/crate/webauthn-rs/0.5.5/source/Cargo.toml) | Rust 1.88; MPL-2.0. | RP/server-side WebAuthn framework. | Not an authenticator or UHID transport. The upstream workspace at 0.6.2 declares Rust 1.89; crates.io currently lists 0.6.3, whose exact release manifest/MSRV must be confirmed before selection. Do not assume the newer line fits the 1.88 baseline. |
| [webauthn-authenticator-rs 0.5.5](https://docs.rs/crate/webauthn-authenticator-rs/0.5.5/source/Cargo.toml) | Rust 1.88; MPL-2.0. | Authenticator **client**: the library describes itself as the client half, driving external FIDO/CTAP2 keys. It documents CTAP2 2.0/2.1-pre/2.1 and USB HID, NFC, Bluetooth/caBLE and platform transports. | Pre-1.0/alpha quality; maintainers state it is not FIDO certified and lacks a thorough security review. CTAP2/USB features pull in OpenSSL. It is not a software authenticator core and does not replace Guardian's RP verifier. |
| [passkey-rs 0.6.0](https://github.com/1Password/passkey-rs/releases/tag/passkey-v0.6.0) | Workspace Rust 1.87; MIT OR Apache-2.0; edition 2024. | Includes [passkey-authenticator](https://docs.rs/passkey-authenticator/0.6.0/passkey_authenticator/) with a basic CTAP2 authenticator core and storage/user-interaction traits; separate client and transport crates. | The inspected [passkey-transports 0.2.0 Linux path](https://docs.rs/crate/passkey-transports/0.2.0) documents HIDRAW client transport for talking to external USB authenticators, not a Linux UHID virtual-device transport. Physical key and trusted user-interaction behavior still need project-specific verification. |
| [soft-fido2 0.22.0](https://crates.io/crates/soft-fido2) | Rust 1.91; GNU AGPL-3.0. | Software FIDO2 authenticator and client core; CTAP2.0/2.1, ClientPIN, USB HID and Linux UHID virtual-device transport. | Exceeds Guardian's Rust 1.88 MSRV and introduces AGPL-3.0 obligations. It cannot be added under the current MSRV without an explicit toolchain-policy change and dependency/license approval. |

This comparison is registry/repository metadata and documentation review only. It is not a source audit, compatibility test, license legal opinion, FIDO certification, or endorsement. Exact transitive dependency graph, advisories, reproducibility, platform packages, algorithm support and license-policy result must be checked for the exact release and selected feature set. No package was added, and no candidate was selected.

**Decision still required before B0 can pass:** confirm whether SyntraKey must (a) operate as a client of a physical USB/NFC/BLE FIDO2 key, (b) provide a software authenticator exposed to the browser over UHID, or (c) support both as separately isolated roles. The RP verifier, authenticator core and transport must then be selected and tested independently. A generic “WebAuthn library” choice is not a complete architecture decision.

- Require UV=Required at registration and every signed assertion, then independently verify signed UP=1 and UV=1 after signature verification. Do not infer hardware provenance or attestation from an `attestation: none` registration response.

## 6. Decision and next sequence

1. Keep PRs #36–#45 OPEN / DRAFT / UNMERGED. Their passing checks are necessary but not sufficient.
2. Address B1–B8 in the prototype/design or in a reviewed follow-on before proposing a production adapter.
3. Clarify historical parent metadata in a controlled, sequential update; any changed head must receive fresh exact-head required checks.
4. Rebase #36 onto current `main` only after its acceptance changes are settled. Then rebase each child #37–#45 sequentially only when its immediate parent head is fixed; do not update multiple stack heads concurrently.
5. Do not describe Phase B as a working human approval system, durable authorization service, production agent, or SOC 2 control.

**No Phase B branch, PR, source file, dependency, workflow, existing worktree, or repository setting was changed by this review.**
