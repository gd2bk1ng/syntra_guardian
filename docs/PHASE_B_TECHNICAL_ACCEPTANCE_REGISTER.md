# Phase B Draft Stack — Technical Acceptance Register

**Review checkpoint:** 2026-12-20
**Repository main:** `f42de70408ce470471cea589b2b1f18c90798f9e`
**Status:** PRELIMINARY ASSISTANT-ASSISTED MAINTAINER REVIEW — NOT INDEPENDENT SECURITY ASSURANCE
**Disposition:** PRs #36–#45 remain OPEN / DRAFT / UNMERGED. No production authorization, agent, or side-effect integration is accepted by this register.

## 1. Scope and evidence boundary

This register records a read-only review of the current GitHub PR heads, changed files, source and design documents for Phase B PRs #36–#45. The review inspected the coordinator prototype (#36–#39), durable authorization ingress plan (#40), canonical authorization document (#41), WebAuthn/approval design and amendments (#42–#43), implementation plan (#44), and SyntraKey foundation/UP-UV assessment (#45).

All ten live PR heads were re-read on 2026-12-20. Each exact head has both Guardian CI jobs passing (stable format/check/test/Clippy and Rust 1.88 MSRV), both CodeQL jobs passing (Rust and Actions), and the third-party license-policy job passing: 50/50 required jobs, with all 10 aggregate CodeQL workflows successful. This confirms automated checks only; it does **not** establish design acceptance, independent second-person review, authenticated human approval, production security, or permission to merge.

This is an assistant-assisted source/design review. It is not an independent security audit, penetration test, formal verification, auditor opinion, or SOC 2 assurance evidence. No PR source/test executable was run as part of this register refresh. The later PR #44/#45 documentation-only rebase operations are recorded separately in §8; they did not alter Guardian runtime or source code.

## 2. Current stack and disposition

| PR | Current head | Current base | Reviewed scope | Disposition |
|---:|---|---|---|---|
| #36 | `9836e61c12f4eca4fca6442c030349cba3fa6d64` | `main` (remote main: `f42de70408ce470471cea589b2b1f18c90798f9e`; PR metadata last reported base OID: `a2622865fdb56a6eda9d36a6aedcd12185c4337c`) | In-memory capability coordinator prototype; module is test-only | Keep draft; B1–B4 and B5 at this head; checked fix added in #38 |
| #37 | `f536131dd74560f577031723491362af4b6d0a81` | #36 at `9836e61...` | Coordinator sequencing, counters, concurrency and evidence ordering | Keep draft; positive hardening, parent acceptance required |
| #38 | `3d37744777a7458ae5b1b5f3bec884ed927f9dfa` | #37 at `f536131...` | Checked settlement arithmetic and conservative unknown outcome | Keep draft; B5 underflow addressed; state bounds remain open |
| #39 | `b6c94ff726ebb3986bc495438cc6e68abe1347f4` | #38 at `3d377...` | One-time in-process authorization-event consumption | Keep draft; authentication and durable replay protection remain open |
| #40 | `9fa16dcc6bf3835c99eda695664d7b571477b515` | #39 at `b6c94...` | Design for authenticated/durable ingress and replay-safe transaction | Keep draft; design only |
| #41 | `cd4a7a96ff6dc176f3225a7143961306941fbb1f` | #40 at `9fa16...` | Canonical authorization model, deterministic encoding and digest | Keep draft; no authenticator or coordinator integration |
| #42 | `343d1472ec33a8c2a08c774a6ea447dea325c026` | #41 at `cd4a...` | WebAuthn approval design | Keep draft; design only |
| #43 | `060bd3502bb4a51c6c01b6376ee34d3a8fc9572d` | #42 at `343d...` | Origin, client-data JSON and duplicate-member security requirements | Keep draft; implementation remains gated |
| #44 | `ccc059b1e413a867c1d9e37185878f3c56b192e9` | #43 at `1f9086e...` | Slice B implementation sequence and B0 preflight; localhost cookie-session consistency correction | Keep draft; B0 not complete |
| #45 | `936d7c5652d1280c0d6e006ab1c1b9e5e7bcf5a5` | #44 at `ccc059b...` | SyntraKey authenticator assessment and UP/UV acceptance matrix; cookie-safe parent-stack rebase | Keep draft; PARTIAL / BLOCKED |

GitHub reports PRs #37–#45 based on the exact immediately preceding PR head; all ten remain OPEN / DRAFT / UNMERGED and GitHub reports them mergeable. PR #36 targets `main`; GitHub reports its head as `9836e61c12f4eca4fca6442c030349cba3fa6d64` and its recorded base OID as `a2622865fdb56a6eda9d36a6aedcd12185c4337c`, while current remote `main` remains `f42de70408ce470471cea589b2b1f18c90798f9e`. From their common ancestor, current `main` is 44 commits ahead and PR #36 is 22 commits ahead. The intervening mainline delta remains 14 documentation paths (930 insertions, 20 deletions), with no changes under `src/`, `Cargo.toml`, `Cargo.lock`, or `.github/`. PRs #44 and #45 have since been sequentially rebased: #44 from old parent `060bd350...` onto verified #43 head `1f9086e...`, then #45 from old parent `7083de3...` onto corrected #44 head `ccc059b...`. Both are documentation-only, directly parent-aligned, pushed with exact leases, and pass their new exact-head hosted workflows. PRs #36–#43 were not rebased or retargeted. This lowers current source-conflict risk but does not accept the prototype or authorize a merge. The roadmap requires file-by-file review before #36 is rebased onto `main`; do not batch-rebase or merge the chain.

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

PR #39 improves grant-issuance attribution: the `grant_issued` event records the caller-supplied authorization event ID and digest. It does not complete operation-level binding. The current reservation still stores grant ID, operation kind, usage counters and state—not the complete `OperationRequest`; `OperationPermit` retains a weak ledger reference, reservation ID and settled flag. Reservation/settlement `EvidenceEvent` records leave authorization-event ID/digest empty and omit the exact operation ID/idempotency key, principal, task, repository identity, base/candidate revisions, path, policy digest/version, resource request and canonical authorization-document digest. A host implementation must bind the same immutable request and digest from verified approval through grant, reservation, permit, adapter receipt and evidence, with versioned mapping/equivalence tests.

### B4 — Do not accept caller-asserted “not started” as proof

`OperationPermit::settle` currently accepts `Settlement::ReleasedNotStarted` from its caller. No independent operation-start proof exists in the prototype. A future adapter must only release a reservation through a host-controlled pre-start cancellation transition or authoritative adapter receipt. Once an external side effect may have started, an uncertain outcome must consume the budget and be reconciled; do not refund based on an agent/model assertion. Exactly-once external effects require operation-specific idempotency and reconciliation, not just a process-local permit.

### B5 — Detect accounting invariant underflow and bound state

At PR #36 and #37, settlement used saturating subtraction. PR #38 (head `3d37744777a7458ae5b1b5f3bec884ed927f9dfa`) replaced this with `checked_sub_usage` and checked per-operation decrement; inconsistent/missing reserved counters poison the ledger and fail closed before evidence/state mutation. The PR #38 tests directly exercise each reserved dimension and missing/zero per-operation counters. **The underflow sub-requirement is addressed in the later stack.** B5 remains open for the separate state-growth issue: grants, reservations, consumed authorization IDs, operation IDs, idempotency keys and the in-memory evidence vector have no lifetime quotas/retention policy. Bounded admission, retention/compaction rules and exhaustion tests are still required before a durable service.

### B6 — Integrate the canonical document without weakening its scope

The canonical v1 document includes host/principal/audience, separate base and candidate repository identities, network egress, secret visibility, max retries, max patch bytes, trust epoch and UTC expiry. The earlier coordinator `AuthorizationRecord`/`GrantScope` model does not represent all those fields and no verified adapter currently consumes the canonical digest. The two validators also differ in accepted repository-name characters and limits (256 vs 255 bytes; the coordinator permits colon/underscore and does not enforce the canonical component edge rules), and their branch-ref limits differ (512 vs 1,024 bytes). Before production, define one versioned mapping; refuse any field/policy the adapter cannot enforce; bind the canonical digest end-to-end; and prove equality of normalized authority through issuance, request validation and evidence. Do not maintain two independent parsers/scope validators with different grammars.

### B7 — Enforce TTL and actual usage at the host boundary

The canonical format rejects zero expiry but does not by itself prove that an expiry is future or within a maximum TTL. The prototype uses a process-monotonic timestamp; the canonical document uses UTC Unix milliseconds. A future host service must validate a maximum TTL against a trusted wall clock and safely establish a monotonic runtime deadline. It must measure actual input/output/patch/retry/execution use at adapters rather than trust caller-supplied usage estimates.

### B8 — Prevent Unicode display spoofing in a future approval UI

**Partial mitigation in the PR #41 follow-up branch (2026-12-23):** the canonical task-summary validator now rejects Unicode controls, the pinned Unicode 17.0.0 Default_Ignorable_Code_Point property (including U+202E, U+2066–U+2069, and U+200B), and U+FFF9–U+FFFB/U+13430–U+13440 format controls before canonical encoding. Regression tests cover the explicit reviewer examples, every pinned range boundary/midpoint, and exact-byte/no-normalization behavior. Accepted text remains digest-bound and unchanged.

**B8 remains PARTIAL / OPEN:** there is no trusted approval UI or renderer. Before UI use, the host must display inert text with directionality isolation and clear separation from verified identity/policy labels, and pass adversarial visual-order tests. This validator is a data-boundary filter, not proof that a future UI renders safely.

### B9 — Reconcile historical parent references

The live GitHub bases for PRs #37–#45 are the exact current predecessor heads shown in §2. Historical SHA references embedded in older checkpoint notes are not themselves live PR base refs and must be labelled as historical when reconciled. The earlier 22-path comparison concerns those historical parent references; it is distinct from the 14-path, documentation-only mainline delta from PR #36's current recorded fork point. Keep the live PR metadata and historical checkpoint references separate. Do not rewrite/rebase the stack out of order.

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
2. Address B1–B4 and remaining B6–B8 before proposing a production adapter. The PR #41 follow-up implements a partial B8 model-boundary filter, but B8 remains open until a trusted inert-text/bidi-isolated renderer and adversarial presentation tests are independently verified. Treat B5 reserved-counter underflow as fixed in PR #38 but keep its unbounded-state requirement open.
3. Complete independent security review and the real Debian 13/browser, physical FIDO2, and any approved SyntraKey ceremonies before closing B0.
4. Reconcile historical parent metadata in a controlled, sequential update; any changed head must receive fresh exact-head required checks.
5. Rebase #36 onto current `main` only after acceptance changes are settled, then rebase each child sequentially from its fixed immediate parent. Do not batch-rebase or merge.
6. Do not describe Phase B as a working human approval system, durable authorization service, production agent, or SOC 2 control.

**This follow-up changed only this acceptance-register document on a separate review branch. No Phase B PR branch, Guardian source, dependency, workflow, existing worktree, or repository setting was changed.**

## 7. Follow-up read-only reconciliation — 2026-12-19

This update refreshes the live head/base ledger in §2 and corrects two findings against the exact source at the current PR heads:

- **PR #38 / B5:** checked reserved-counter subtraction and adversarial underflow handling are present in the descendant stack. The previous blanket statement that saturating subtraction remains is stale. Bounded state and retention remain unimplemented.
- **PR #39 / B3:** grant-issuance evidence now includes the authorization event ID/digest. Operation reservation/settlement evidence still lacks those fields and the complete immutable operation request. End-to-end request binding remains open.
- **PR #39 / B1–B2:** event-ID consumption is serialized with grant issuance and evidence append inside one in-memory ledger. The record remains caller-supplied and unauthenticated; process restart loses the replay set. This is not cryptographic approval or durable replay protection.
- **B4:** the permit API still accepts caller-selected ReleasedNotStarted; no adapter-start proof or trusted cancellation receipt exists.
- **B6–B8:** canonical-document integration/mapping, one consistent validation grammar, host-enforced TTL and measured usage, and safe rendering/rejection of bidi/format/default-ignorable task-summary characters remain unresolved.
- **B0:** remains PARTIAL / BLOCKED. There is still no completed interactive Debian 13 registration/assertion ceremony, physical-key control ceremony, SyntraKey UHID/CTAP2/ClientPIN ceremony, or independent third-party security review. No dependency or authenticator is selected.

The current-main comparison was made from the exact PR #36 fork base a2622865fdb56a6eda9d36a6aedcd12185c4337c to origin/main at f42de70408ce470471cea589b2b1f18c90798f9e. The delta contains 14 documentation paths and no source, Cargo manifest/lockfile, or GitHub workflow/configuration paths. This is a conflict-risk observation only, not technical acceptance. All ten live PRs remain open drafts and their five required checks plus aggregate CodeQL passed at the exact heads listed in §2.

This is still an assistant-assisted, read-only source/design review. It is not independent security assurance, penetration testing, formal verification, SOC 2 evidence, or authorization to merge or implement. No production code, dependency, runtime, authenticator, credential, permission, or repository setting was changed.

## 8. Follow-up exact-head reconciliation — 2026-12-20

### Live PR identity and hosted verification

- Re-read GitHub metadata for PRs #36–#45. All ten remain **OPEN / DRAFT / UNMERGED**. The exact head/base pairs in §2 match the live PR metadata. PR #36 remains based on its recorded fork-point SHA under `main`; PRs #37–#45 remain a sequential predecessor chain.
- Re-fetched hosted workflow runs for every exact head. All ten aggregate Guardian CI workflows, all ten aggregate CodeQL workflows, and all ten Third-party License Policy workflows completed successfully.
- Inspected job-level results: each Guardian CI run contains successful `Format, check, test, clippy` and `Rust 1.88 MSRV` jobs; each CodeQL run contains successful `CodeQL (rust)` and `CodeQL (actions)` jobs; each license-policy run contains the successful `Deny unapproved licenses and preserve attributions` job. Thus the current ten heads have 50/50 required jobs passing. These checks do not establish design acceptance or independent security assurance.
- PR #44 exact head is `7083de33a674ec92689132df8cbf142cbf1f56cf`, based on PR #43 `1f9086e5227e9e3c35ccb339001f66c5cf19d3cc`. Its parent-stack rebase retained the current PR #43 localhost cookie-session isolation checkpoint and historical PR #44 checkpoints; unique changes remain documentation-only.
- PR #45 exact head is `9857918ce1674d43ea66a0a862b1504710614998`, based on PR #44 `7083de33a674ec92689132df8cbf142cbf1f56cf`. Its 32 prior PR-specific commits were rebased sequentially, followed by a parent-metadata/checkpoint commit. The current parent pointers were updated, historical checkpoints retained, and the outgoing private-machine-identity guard passed. Its CodeQL Rust and Actions jobs, Guardian CI stable and Rust 1.88 jobs, and third-party license policy all passed on this exact head.
- PR #44 and #45 were pushed only after checking their exact previous remote heads; both pushes used exact `--force-with-lease` values and verified remote read-back. Both PRs remain **OPEN / DRAFT / UNMERGED**. No merge, release, implementation, dependency adoption, credential handling, or production integration occurred.

### Next review sequence

1. Preserve the existing PR stack and current branch/worktree checkpoints. Do not reset the stale root checkout or delete any historical evidence worktree.
2. Begin a file-by-file source review of PR #36 from its exact head `9836e61c12f4eca4fca6442c030349cba3fa6d64`, distinguishing test-only prototype code from production-reachable code. Record each file, authority boundary, invariants, findings, evidence, and unresolved questions.
3. Reconcile each finding against PRs #37–#39 and later documents without treating descendant fixes as if they were present in PR #36. In particular, B5's reserved-counter underflow fix is in PR #38; unbounded state, unauthenticated events, operation evidence binding, and caller-asserted not-started settlement remain open.
4. Only after the file-by-file audit and acceptance decisions are complete should PR #36 be rebased onto current `main`; then reevaluate and rebase descendants sequentially, each against its immediately fixed parent, with exact leases and fresh hosted checks.
5. Keep B0 **PARTIAL / BLOCKED** until independent security review and the real Debian 13/browser/authenticator evidence are completed. No SyntraKey or WebAuthn implementation/dependency is authorized by this register.

### Scope and assurance

This December 20 update is an assistant-assisted maintainer reconciliation, not independent security review, penetration testing, formal verification, auditor opinion, or SOC 2 evidence. It updates one acceptance-register document on its separate review branch. No PR #36–#45 branch, Guardian source, dependency, workflow, runtime, authenticator, credential, permission, main branch, or repository setting was changed by this register update.

## 9. PR #36 file-by-file source audit — exact head `9836e61c12f4eca4fca6442c030349cba3fa6d64`

### Files inspected

| File | Review result |
|---|---|
| `src/agent_capability.rs` (1,563 lines) | Reviewed type/state model, host authority, grant issue/revoke, reservation/settlement, evidence append/failure, path/scope validators, budget arithmetic, clock behavior, and all 21 unit tests. Test-only prototype; no real adapter or side-effect execution. Findings below remain acceptance blockers for any production authority. |
| `src/lib.rs` | The only module registration is `#[cfg(test)] mod agent_capability;` at lines 13–16. The module is not compiled into normal production library/CLI builds and exports no public API. No production caller or adapter integration was found in the PR #36 diff. |
| `docs/ROADMAP.md` | The only change adds a link to `DEVELOPMENT_CHECKPOINTS.md` under G9 and explicitly describes it as operator-maintained history, not runtime checkpoint or durable memory. No milestone was falsely marked complete. |
| `docs/DEVELOPMENT_CHECKPOINTS.md` | Reviewed the 107-line append-only checkpoint. It distinguishes manual notes from runtime/audit evidence, records exact source/test and hosted states as dated historical checkpoints, preserves the test-only boundary, and uses the public rig alias rather than a host path/device identifier. The December 14 snapshot is historical and must not override later dated entries. |

The exact PR #36 diff against its recorded base `a2622865fdb56a6eda9d36a6aedcd12185c4337c` contains only the four paths above. GitHub reports PR #36 OPEN / DRAFT / UNMERGED. Its exact-head Guardian CI, Rust 1.88 MSRV, both CodeQL jobs, and third-party license-policy checks are successful. This audit was static source/document review; no new local Rust build or test run was performed because exact-head hosted jobs already pass and prior exact-head local verification is recorded in the checkpoint history.

### Positive controls observed in PR #36

- The prototype is explicitly in-memory and documents that it is not durable and does not defend against a compromised process, same-user code, root, or kernel (`src/agent_capability.rs:1–9`).
- `GrantHandle` is opaque and non-cloneable; `HostAuthority` is crate-internal; `OperationKind`, `GrantScope`, `BudgetLimits`, `AuthorizationRecord`, and `OperationRequest` are typed. The ledger uses one mutex to serialize its state transitions (`:25–83`, `:238–260`, `:185–212`).
- Authorization/request metadata and path allowlists have explicit size/character bounds; path validation rejects traversal, empty components, Windows-invalid/device names, `.git`, and case-folded prefix collisions (`:15–23`, `:707–849`).
- Budget admission uses checked addition before counter mutation and checks total/per-operation/resource dimensions (`:619–705`). Revocation and reservation serialize through the same ledger lock; the concurrency tests cover reservation/revocation ordering and budget oversubscription (`:304–477`, tests at `:1362–1510`).
- A dropped permit attempts conservative `ConsumedOutcomeUnknown` settlement (`:515–529`). Settlement-evidence append failure attempts to consume the outcome, poisons the ledger, and denies subsequent operations; rejected-operation evidence failure also poisons (`:555–579`, `:346–377`, tests at `:1293–1360`).
- The module is isolated behind `#[cfg(test)]` (`src/lib.rs:13–16`). No PR #36 code path executes a file write, process, network call, GitHub action, model request, credential operation, or repository adapter.

### Findings and descendant disposition

1. **B1 — Authorization is not authenticated human approval in PR #36.** `HostAuthority::issue` accepts a caller-constructed `AuthorizationRecord`; `validate_authorization` checks identifier syntax, shape, scope, limits, and future monotonic expiry, but no signature, authenticated principal, fresh challenge, origin, authenticator assertion, trusted display, or human gesture (`src/agent_capability.rs:57–64`, `:262–301`, `:707–736`). PR #36 does not consume or uniquely track authorization event IDs, so the same syntactically valid event can issue multiple grants. PR #39 adds a process-local consumed-event map and records the event digest in `grant_issued` evidence, but the event remains caller-supplied and unauthenticated. **B1 remains open.**
2. **B2 — Replay/state is volatile and unbounded.** The ledger, grants, reservations, consumed operation/idempotency sets, and evidence vector are all process-local collections (`src/agent_capability.rs:168–212`, `:245–260`). There is no durable store, cross-process serialization, restart recovery, rollback protection, admission quota, expiry reclamation, or retention/compaction. Replaying state after process restart is not prevented. PR #39's consumed-event map is also in-memory. **B2 remains open.**
3. **B3 — The operation/evidence chain is incomplete.** `Reservation` stores only grant ID, operation, usage, and state; `EvidenceEvent` stores sequence/kind/grant/reservation/operation/reason, not the immutable request or its task, principal, repository, revisions, path, policy digest, idempotency key, or canonical authorization digest (`src/agent_capability.rs:145–161`). The full `OperationRequest` is validated but not retained on the reservation (`:382–477`, `:851–882`). PR #39 adds authorization-event digest only to grant-issuance evidence; reservation and settlement events still lack operation-level binding. **B3 remains open.**
4. **B4 — “Not started” is caller-asserted.** `OperationPermit::settle` accepts `Settlement::ReleasedNotStarted` directly from its caller; the settlement path refunds reserved counters and does not charge spent usage, with no host-controlled start state, cancellation receipt, or adapter proof (`src/agent_capability.rs:85–90`, `:503–512`, `:531–610`; test at `:1017–1028`). This can make budget available for another request without evidence that an external effect did not start. It is confined to the test prototype today, but is unacceptable for any future adapter. **B4 remains open.**
5. **B5 — Reserved-counter underflow is hidden in PR #36.** `subtract_usage` and `decrement` use saturating subtraction (`src/agent_capability.rs:613–617`, `:646–653`), silently converting missing/undersized reservations into zero. PR #38 replaces this with checked subtraction, preflights settlement accounting, poisons on inconsistent counters, and adds counter-exhaustion/underflow tests. **The underflow sub-requirement is addressed at PR #38 head `3d37744777a7458ae5b1b5f3bec884ed927f9dfa`; bounded state/retention remains open.**
6. **B6 — Scope grammar is not integrated with the canonical authorization document.** PR #36 uses its own repository/ref/path validators (`src/agent_capability.rs:739–849`) and does not consume the canonical document or its digest. The repository-name grammar allows characters/limits that differ from the canonical validator; branch refs are checked using a relative-path grammar rather than a full Git ref validator. The two independent scope definitions require one versioned, tested mapping and rejection of any unrepresented field. **B6 remains open.**
7. **B7 — Resource estimates are caller-supplied, not measured.** `OperationRequest` carries input/output/execution values and `reserve` accounts against those values (`src/agent_capability.rs:66–83`, `:421–427`). No adapter measures actual usage. Authorization checks that expiry is later than the current process-monotonic time but establishes no maximum TTL or canonical-UTC-to-monotonic deadline policy (`:707–736`). **B7 remains open.**
8. **B8 — There is no trusted presentation/UI in PR #36.** The coordinator has no task-summary/display model or renderer. The canonical authorization/UI work is later design-only material; bidi/default-ignorable rendering safety and exact display-to-digest binding remain future acceptance gates. **B8 remains open.**

### Additional lifecycle and transition observations

- In PR #36, issue/revoke/reserve/settle append an evidence event before all checked counter increments complete. A counter-exhaustion error can therefore occur after an event has been appended but before the corresponding state transition, leaving evidence/state inconsistent; the issue/revoke/reserve/settle code paths at `:262–337`, `:382–477`, and `:531–610` demonstrate this ordering. PR #37 adds counter preflight before appending and PR #38 adds explicit exhaustion tests. This is a historical PR #36 defect, not a claim about the later fixed descendant heads.
- `OperationPermit` holds a `Weak` reference to the ledger, while `HostAuthority` owns the strong `Arc` (`:238–248`, `:497–500`). Because the returned permit is not lifetime-bound to `HostAuthority`, it can outlive that authority; then `settle`/`Drop` cannot upgrade the weak reference. `Drop` also intentionally discards settlement errors (`:515–528`). A future service must explicitly guarantee ledger lifetime through all outstanding permits and make loss/failure observable or fail closed.
- The path validator is deliberately restrictive, but a future repository/Git adapter must validate actual Git object-format/ref semantics and repository identity rather than treating syntactic strings as proof that an object/ref exists or is trusted.

### PR #36 audit disposition

The file-by-file review of the four PR #36 changed files is **COMPLETE** as an assistant-assisted maintainer review. No production-reachable defect was identified in shipped Guardian functionality because the coordinator module is test-only and disconnected. The prototype is useful as a test harness, but it is **NOT ACCEPTED for production authority**. B1–B4 and B6–B8 remain open; B5 underflow was corrected only in descendant PR #38; bounded state and durable replay remain open. Keep PR #36 OPEN / DRAFT / UNMERGED. Do not rebase PR #36 onto current `main` until the maintainer acceptance decisions and file-by-file review are complete; then rebase and retest sequentially with exact leases.

This review is not an independent security audit, penetration test, formal verification, auditor opinion, or SOC 2 evidence. No source, test, dependency, workflow, PR #36 branch, `main` ref, or runtime configuration was modified by this audit. The only change is this acceptance-register record on the separate PR #99 branch.

## 10. PR #37–#39 hardening reconciliation — exact current heads

### PR #37 — evidence ordering and monotonic-counter preflight

- Exact head: `f536131dd74560f577031723491362af4b6d0a81`; exact base: PR #36 `9836e61c12f4eca4fca6442c030349cba3fa6d64`. Changed files: `src/agent_capability.rs`, `docs/PHASE_B_CAPABILITY_TRACEABILITY.md`, and append-only `docs/DEVELOPMENT_CHECKPOINTS.md`.
- `issue`, `revoke`, `reserve`, and settlement now preflight the next sequence/ID before appending evidence or mutating state. `reserve` holds one ledger mutex across the authorization decision and rejection-evidence append, so evidence ordering follows the same serialized decision order.
- Added adversarial tests for forged/unknown/stale-generation handles, mutex poisoning, release/completed/unknown accounting, concurrent rejection evidence ordering, and counter/evidence failure behavior. The traceability matrix maps transitions to code and tests.
- The traceability matrix labels `AuthorizationRecord` as “host-created,” but that is a trust assumption, not an authentication check performed by the coordinator. PR #37 still accepts a crate-internal record after shape validation only. The source still has saturating reserved-counter subtraction/decrement; PR #38 addresses this next.
- PR #37 improves transition ordering and fail-closed behavior, but does not resolve B1, B2, B3, B4, B5 underflow, B6–B8, or durable replay. Its `ReleasedNotStarted` settlement remains caller-selected.

### PR #38 — reserved-counter and settlement atomicity

- Exact head: `3d37744777a7458ae5b1b5f3bec884ed927f9dfa`; exact base: PR #37 `f536131dd74560f577031723491362af4b6d0a81`. Changed files: `src/agent_capability.rs`, `docs/PHASE_B_CAPABILITY_TRACEABILITY.md`, and append-only `docs/DEVELOPMENT_CHECKPOINTS.md`.
- `settle_reservation` now checked-subtracts every aggregate reserved-usage dimension and the per-operation reserved count before evidence append or state mutation. Missing/zero/undersized counters poison the ledger and preserve the reservation/accounting/evidence state instead of silently saturating to zero.
- Normal consumed settlement preflights all spent dimensions and the per-operation spent count before evidence append. If evidence append fails, unknown-outcome spent accounting is separately preflighted; it either commits a conservative consumed-unknown state and poisons, or poisons with the reservation still reserved and no partial accounting/refund.
- Added tests for all four reserved dimensions, missing/zero per-operation reservation counters, spent counter overflow during normal settlement, and overflow on the evidence-failure fallback. The current traceability matrix identifies remaining maximum-value test coverage gaps for some aggregate spent dimensions; these should remain visible rather than assumed covered.
- **B5 reserved-counter underflow is addressed in PR #38.** Its separate unbounded-state/retention requirement is not addressed. PR #38 does not solve B1–B4, B6–B8, durable storage, or operation-level evidence binding.

### PR #39 — process-local one-time authorization-event consumption

- Exact head: `b6c94ff726ebb3986bc495438cc6e68abe1347f4`; exact base: PR #38 `3d37744777a7458ae5b1b5f3bec884ed927f9dfa`. Changed files: `src/agent_capability.rs`, `docs/PHASE_B_CAPABILITY_TRACEABILITY.md`, `docs/PHASE_B_ONE_TIME_AUTHORIZATION.md`, and append-only `docs/DEVELOPMENT_CHECKPOINTS.md`.
- `Ledger::consumed_authorizations` maps authorization event ID to digest. `HostAuthority::issue` checks the event ID under the same mutex as grant creation, preflights identifiers, appends `grant_issued` evidence with event ID/digest, and only then marks the event consumed and inserts the grant. Exact replay and changed-digest/scope replay are denied; concurrent attempts produce one grant; failed evidence append leaves the event unconsumed so retry is possible.
- The new one-time-authorization design note correctly states the limit: the coordinator treats `AuthorizationRecord` as trusted host input. It does not authenticate a human, verify a signed approval, prove scope presentation/approval, or persist consumption across process restarts.
- The consumed-event map is still process-local and unbounded. `event_id`/`event_digest` remain caller-provided strings validated for syntax, not cryptographic provenance. This is replay bookkeeping, not proof of human approval or an authenticated trust boundary. **B1 remains open; B2 remains open.**
- `EvidenceEvent` now has optional authorization-event ID/digest fields, but only `grant_issued` populates them. `operation_reserved` and `operation_settled` still set both to `None`; reservations still do not retain the complete immutable `OperationRequest`. **B3 remains open.** Replay rejections return `AuthorizationAlreadyConsumed` without an append-only denial event; a future audit design should decide how to record bounded replay-denial evidence without exposing secrets.
- PR #39 does not resolve caller-asserted `ReleasedNotStarted` (B4), canonical scope integration (B6), measured resource use/maximum TTL (B7), future UI display integrity (B8), or any durable/production authorization requirement.

### Combined disposition

The source changes #37–#39 improve the correctness of the in-memory test coordinator's serialization, counter handling, settlement accounting, and per-process replay rejection. They do not turn it into a production capability service. Its only registration remains test-gated in PR #36; it has no actual file/process/network/GitHub/model adapters, no authenticated human-approval ingress, no durable or rollback-safe store, and no full request/evidence binding. Keep PRs #36–#39 OPEN / DRAFT / UNMERGED pending file-by-file review and maintainer acceptance. The current ten PR exact-head hosted-check results remain recorded in §8; passing checks are necessary but not security acceptance.

This section is an assistant-assisted source/diff reconciliation, not independent security assurance. No PR #36–#39 source, branch, base ref, or runtime was changed by this register update.

## 11. PR #40 authenticated-ingress architecture review — exact head `9fa16dcc6bf3835c99eda695664d7b571477b515`

### Files and scope inspected

| File | Review result |
|---|---|
| `docs/PHASE_B_AUTH_INGRESS_DURABLE_CONSUMPTION_PLAN.md` (508 lines; 18 H2 sections) | Reviewed trust boundaries, host process architecture, credential bootstrap/recovery, canonical-scope binding, challenge/event lifecycle, SQLite schema/transaction boundary, crash/restart recovery, revocation/time, evidence integrity, backup/anti-rollback, external-effect semantics, test plan, and implementation gates. Architecture only; no implementation permission. |
| `docs/DEVELOPMENT_CHECKPOINTS.md` | Append-only parent/rebase/verification record. Historical PR #40 checkpoints are retained and must not be misread as current exact PR state. |

The PR #40 unique diff is these two documentation paths. It changes no Rust source, tests, dependencies, Cargo manifests/lockfiles, workflow, permission, GitHub setting, credential, runtime behavior, or production adapter. PR #40 remains OPEN / DRAFT / UNMERGED at the exact head above, based on PR #39 `b6c94ff726ebb3986bc495438cc6e68abe1347f4`; exact-head hosted checks pass.

### Positive design controls

- Explicitly distinguishes the PR #39 process-local event-consumption invariant from authenticated approval and restart-safe replay protection. It does not present the prototype as production authorization.
- Separates the untrusted agent, host task coordinator, trusted approval client, maintainer authenticator, dedicated authorization service, capability coordinator, durable store, and evidence verifier. It requires a distinct non-login service identity, restrictive state directory, authenticated IPC peer credentials, and an explicit failure/no-claim path if the host cannot isolate the service from the agent.
- Requires a configured principal, a registered credential, a deliberate gesture, full immutable-scope presentation, and fresh challenge bound to principal/session/purpose/origin/RP/scope digest. It rejects model booleans, unsigned records, agent-managed enrollment/recovery, and silent weaker fallback.
- Defines separate host-generated request/challenge/nonce/event/grant identifiers; agent correlation IDs remain diagnostic-only. Challenge and event consumption are one-use, and one host request ID can create at most one grant across processes/restarts.
- Gives a coherent transactional issuance sequence: verify assertion against a snapshot, begin serialized write, re-read challenge and credential/revocation state, insert uniqueness-constrained event/grant/evidence, consume challenge, commit, then return the opaque handle only after commit. It correctly treats commit ambiguity as a recovery/reconciliation problem rather than blindly retrying.
- Treats SQLite as a proposed single-host low-overhead target, with local-filesystem-only requirements, restrictive service-owned state, WAL/`synchronous=FULL`, bounded busy handling, SQLite-consistent backup, integrity/schema checks, and no multi-host claim. It is not a dependency selection or an active database.
- Separates crash durability from backup anti-rollback, states that a stale valid backup can restore consumed IDs/revocations, and requires an independent anchor or blocked offline rebootstrap that invalidates previous trust state.
- Correctly distinguishes atomic local authorization issuance from exactly-once external side effects; requires operation IDs, idempotency, prepared/dispatched/completed/unknown states, and reconciliation rather than assuming the SQLite transaction can atomically include GitHub/filesystem/process effects.
- Keeps implementation in separate A–E slices with independent acceptance gates and an explicit no-implicit-next-slice rule. This is a strong governance boundary.

### Remaining design decisions and follow-on corrections

- The PR #40 initial version recommends WebAuthn but does not freeze the exact crate/version, supported browser matrix, origin/RP ID, listener port, final transport/session-proof mechanism, parser implementation, or algorithm allowlist. It describes required user verification but does not yet supply the complete testable UP/UV adapter oracle. These remain B0 decisions, not implied approvals.
- The initial design does not fully specify extensible `CollectedClientData` parsing, duplicate-member rejection, exact raw-byte signature input preservation, or the `crossOrigin`/`topOrigin` policy. PR #43's later amendments make these explicit for both registration and assertion.
- The initial localhost browser session transport was not yet shown to resist same-host cross-port cookie leakage. PR #43 subsequently prohibits cookie-based approval-session authentication and treats its non-ambient Authorization-header token as a candidate only; if it cannot be proven safe, the HTTP approval surface must remain disabled/non-authorizing.
- The design's process/IPC architecture is directionally correct but still requires exact Linux peer-credential, socket ownership/mode, bootstrap helper, privilege transition, and supported service/agent identity evidence in the implementation plan. PR #44 later enumerates these unresolved values; no host ceremony has proved them.
- Registration attestation policy and UP/UV evidence semantics require further specification. PR #45 later clarifies that attestation `none` does not authenticate registration flag claims and that each approval-time assertion must prove signed UP=1 and UV=1 after signature verification.
- The database logical schema and transaction ordering are design contracts, not tested SQL. Migration semantics, uniqueness constraints, cross-process fault injection, storage-full/corruption behavior, commit durability, key custody, trusted-time source/tolerance, and anti-rollback/rebootstrap operations remain unverified. No SQLite crate, service, credential store, or key store has been added.
- The canonical document has an exact digest requirement, but PR #40 itself does not implement a frozen document type or renderer. PR #41 adds canonical bytes/digest data-only; later approval design requires one immutable validated instance to be displayed and bound through challenge and assertion. That invariant must be enforced by the future host integration.

### PR #40 disposition

**Design review: substantially specified; implementation readiness: BLOCKED on B0 evidence and decisions.** The plan gives a defensible high-level architecture and honest recovery/external-side-effect boundaries. It does not establish an operational approval service, choose a WebAuthn crate/configuration, verify browser/physical-key ceremonies, or authorize SQLite/IPC/credential handling. Keep PR #40 OPEN / DRAFT / UNMERGED. No source/runtime or PR-stack mutation was part of this review.

## 12. PR #41 canonical authorization model audit — exact head `fbc9441bb1bad2f7bd69bdff3b94c2b8853de6d1`

### Files inspected

| File | Review result |
|---|---|
| `src/authorization_document.rs` (1,087 lines) | Reviewed typed schema, all validation routines, canonical TLV encoding, SHA-256 digest, lifecycle transition predicates, fixed vector, and nine targeted test functions. |
| `src/lib.rs` | Private module registration at lines 13–15. It is not gated by `cfg(test)`, so this private data-model code is compiled in ordinary builds; it is not `pub`, exported as a public API, or wired to CLI/authentication/approval/grant/execution paths. `agent_capability` remains separately gated by `cfg(test)`. |
| `docs/PHASE_B_CANONICAL_AUTHORIZATION.md` (226 lines) | Reviewed field semantics, path/network/secret/budget rules, encoding table, presentation contract, state vocabulary, fixed test vector, included adversarial tests, and explicit assurance limits. |
| `docs/DEVELOPMENT_CHECKPOINTS.md` | Append-only rebase and local-verification history. Earlier test counts/SHAs remain historical; the final December 19 exact source/test head was `cd4a7a96ff6dc176f3225a7143961306941fbb1f`. |

The current PR #41 exact head is `fbc9441...`, based on PR #40 `9fa16dcc...`; its source/test implementation is inherited from the verified source head `cd4a7a96...` with documentation-only commits thereafter. The unique PR patch is those four paths. It changes no Cargo manifest/lockfile, dependency, runtime adapter, UI, authenticator, credential, persistence, workflow, permission, or repository setting.

### Positive model and validation controls

- The type contains host request/principal/host/audience, purpose/task/subject, separate numeric and textual base/candidate repository identities, base/candidate commits and refs, a closed operation set, exact allowed paths, integer budgets, network-egress and secret-visibility enums, trusted policy identity/digest, UTC expiry, and trust epoch.
- Canonical encoding is explicitly domain-separated, schema-versioned TLV with ascending unique tags, fixed-width big-endian integers, u32 length/count prefixes, exact UTF-8 bytes, and sorted set/map members. The 25 authority fields are covered, including task summary and the trusted policy digest.
- SHA-256 is computed over the canonical bytes; digest output has fixed 32-byte raw and 64-character lowercase-hex forms. Tests pin the exact 763-byte fixture and SHA-256 `947bfb42f9c38d155287bd78866d0e65ac1bb12fd0940fe23f101406b19bba53`.
- Validation bounds identifiers and task-summary bytes; requires non-zero repository IDs, exact ASCII `owner/repository` identities, lowercase 40/64-hex object IDs, conservative `refs/heads/` refs, non-empty closed operations, exact per-operation budget coverage, overflow-safe budget sums, and patch bytes no greater than output bytes.
- Path validation applies the coordinator's restrictive ASCII namespace: 256 paths, 128 KiB total, 512 bytes/path, 32 components, 128 bytes/component, no traversal/empty components, `.git`, Windows-invalid/device names, trailing dot/space, or case-folded prefix collisions. Empty paths mean no path authority, not unrestricted access.
- Network egress is closed to Denied or 1–256 exact lowercase DNS names; wildcard, scheme, port, trailing dot, IP literals, and malformed labels are rejected. The schema's documentation says the intended transport is HTTPS/TCP 443, while correctly noting the data type itself does not enforce a network boundary.
- Secret visibility is a closed enum (`None`, `MetadataOnly`); v1 cannot authorize secret values or secret-reference access. UTC expiry is kept distinct from process-monotonic time. Trust-epoch advancement rejects zero/wrap.
- Pure state-transition predicates reject skips/replays/terminal-state revival for principal, credential, challenge, authorization-event, and grant vocabularies. These are not persisted or enforced transitions; the document says so.
- The source has nine test functions covering deterministic bytes/digest, field mutation, set ordering, malformed values, portable paths, budget validation, policy identity, state transitions, and trust-epoch overflow. These are data-model tests, not end-to-end authorization tests.

### Findings and integration gates

1. **Display spoofing remains unresolved (B8).** `validate_text()` rejects whitespace-only summaries, over-4-KiB text, and Unicode control characters, but it does not reject all Unicode format/default-ignorable characters. Bidi overrides/isolates and zero-width characters may remain. The schema document correctly marks this as an open presentation-integrity gate and requires a trusted renderer to visibly escape/reject U+202E, U+2066–U+2069, and U+200B while preserving the same underlying bytes/digest. No renderer exists and the finding is not closed.
2. **The type is not frozen at the Rust type boundary.** `AuthorizationDocument` derives `Clone` and exposes `pub` fields within the crate. Any crate module holding a mutable instance can change fields and recompute its digest. The schema says “immutable,” but the struct itself is a mutable data carrier, not a validated/frozen wrapper. Before integration, the host must freeze a validated instance (or use a private frozen wrapper/owned canonical bytes+digest) and guarantee that presentation, challenge, assertion verification, grant, and evidence all use the same instance and digest. PR #42/#43 state this requirement but do not implement it.
3. **Expiry validation is intentionally incomplete.** `validate()` rejects zero UTC expiry but does not prove it is future, bound maximum TTL, or map UTC expiry to a monotonic running deadline. PR #40 says the host must enforce expiry/time; B7 remains open until a trusted time and max-TTL policy are implemented/tested.
4. **No actual scope enforcement exists.** Network allowlists, secret visibility, path sets, operation types, budgets, repo IDs/refs, and policy digest are encoded and validated only. There is no adapter that applies filesystem descriptor-relative safety, network allowlist enforcement, actual resource measurement, repository/ref identity checks, secret visibility, or operation charging. These are not effective capabilities in PR #41.
5. **Repository and reference strings are syntactic metadata.** Numeric IDs and names must later be fetched from a trusted GitHub/base snapshot and compared; a well-formed name/ID or commit hash string does not prove the repository exists, the commit is related, the branch is protected, or the policy is trusted. The host adapter must verify source provenance and bind the trusted policy object/content hash.
6. **Cross-language and schema evolution assurance is not yet established.** The fixed vector and explicit envelope are useful, but only Rust tests are present. Any future other-language UI/service/agent must implement the same byte contract with independent test vectors and reject unknown/duplicate/ambiguous encodings. Version migration must never reinterpret v1 bytes.
7. **Private module is compiled normally but disconnected.** `mod authorization_document` is private and not registered under `cfg(test)`; the module's methods/types remain crate-private and no production call site was found in the PR #41 diff. This is not an authorization boundary or public API, but future developers must not mistake “compiled” for “integrated.”

### PR #41 disposition

**Canonical data-model slice: locally/hosted verified; production authorization: NOT IMPLEMENTED.** The deterministic byte/digest model is a sound foundation with strong explicit constraints and fixed-vector tests. B8 and the frozen-instance requirement remain open, and all enforcement/integration remains absent. Keep PR #41 OPEN / DRAFT / UNMERGED pending the complete stacked review and separate B0 authorization gates. The PR #41 source and `main` were not modified by this audit; this review changed only the separate PR #99 acceptance register.

## 13. PR #42 authenticator/approval design audit — exact head `39e60b101085f859a1e1e55a83a82e8261123d3b`

### Files and scope

- Reviewed `docs/PHASE_B_SLICE_B_AUTHENTICATOR_APPROVAL_DESIGN.md` (319 lines, 16 H2 sections) and the PR #42 append-only checkpoint file. The PR's unique change is documentation-only; it adds no source, tests, dependencies, credentials, workflows, service, IPC, UI package, runtime behavior, or permissions.
- The design binds one configured maintainer principal (with multiple credentials allowed) to a trusted host-installed approval client, WebAuthn registration/assertion, a host-generated one-use challenge, and the exact Slice A document digest. It requires an explicit human gesture and distinguishes credential proof, host document binding, and human approval.
- It explicitly makes the Slice B result crate-private host-verified evidence, not a grant or capability; challenges and credential lifecycle are process-local for tests only. SQLite, durable consumption, grant issuance, operation adapters, and repository effects are later gates.

### Positive controls and constraints

- Separates agent, host task coordinator, document builder, approval client, WebAuthn adapter, authorization ingress, and later durable store. Requires a dedicated service identity separate from the agent, host-controlled IPC/bootstrap, and no agent control over enrollment, recovery, challenge, credential, principal, or approval completion.
- Requires top-level non-embedded local origin, exact configured origin/RP checks, Host and Origin validation, loopback-only listener, restrictive CSP, inert rendering, no remote/repository-provided UI assets, and no agent IPC approval completion.
- Specifies WebAuthn registration/assertion validation, exact challenge, credential/principal mapping, UP/UV, userHandle semantics, attestation-none limitations, allowed algorithms, backup flags, and counter semantics. It does not claim physical-device identity from WebAuthn alone.
- Explicitly prohibits cookie-based session authentication on localhost; the short-lived non-ambient Authorization-header proof is an unselected candidate. If its browser-memory/session lifecycle and cross-origin protections cannot be demonstrated, the HTTP approval surface remains disabled/non-authorizing.
- Requires a complete untruncated display of authority-bearing fields, explicit confirmation, inert task/repository content, and bidi/invisible-character presentation tests for U+202E, U+2066–U+2069, and U+200B. It correctly states that a digest does not prove what the person saw.
- Defines local-console bootstrap, credential addition/replacement, lost-credential recovery, revocation races, bounded attempts/resources, sanitized failures, a fake store, and acceptance matrices. It does not authorize a source implementation.

### Remaining gates

- Exact browser and Debian 13 compatibility, origin/RP/port, service audience, WebAuthn crate/version, COSE algorithm allowlist, bootstrap IPC primitive, UI package/update integrity, and fake/durable store contracts remain unresolved.
- No actual interactive registration/assertion, physical FIDO2-key ceremony, UP/UV integration, supported browser matrix, or real service identity/IPC boundary has been demonstrated. The design is not implementation-ready without the separate B0 evidence and approval gate.
- The type-level “immutable document” requirement cannot be presumed satisfied by Slice A's mutable crate-private data carrier; the future integration must freeze one validated instance/digest as recorded in §12.

**Disposition:** design review useful and substantially specified, but implementation remains **BLOCKED**. PR #42 remains OPEN / DRAFT / UNMERGED; no code or configuration was changed.

## 14. PR #43 WebAuthn security amendments audit — exact head `1f9086e5227e9e3c35ccb339001f66c5cf19d3cc`

### Reviewed requirements

- Reviewed `docs/PHASE_B_SLICE_B_DESIGN_REVIEW_AMENDMENTS.md` (200 lines, 10 H2 sections) and its append-only checkpoint. The PR is documentation-only.
- Applies identical `CollectedClientData` requirements to `webauthn.create` and `webauthn.get`: standards-compatible parsing; unknown members and arbitrary order accepted; duplicate member names rejected (recommended at every nesting depth); bounded bytes/depth; malformed UTF-8/JSON, wrong types, trailing data, bad challenge encoding, or wrong ceremony rejected; exact original signed JSON bytes preserved and passed to signature verification without reserialization.
- Requires exact configured client-data origin including scheme/host/port, `crossOrigin` absent or boolean false only, and rejection of any `topOrigin` member in the initial non-embedded client. The same-origin HTTP `Host`/`Origin` checks complement but do not replace WebAuthn client-data origin validation.
- Explicitly documents cookie-port leakage on shared localhost; the service must neither set nor accept cookies as approval-session credentials. A short-lived non-ambient Authorization-header proof is only a candidate, must remain in trusted-page memory, bind principal/request/document/challenge/host/expiry, avoid URL/referrer/persistent-storage/log exposure, disable CORS, require exact Origin/Host, and be revoked/rotated safely. Failure to prove this keeps the HTTP surface disabled/non-authorizing.
- States the assurance boundary accurately: WebAuthn proves control of a registered credential for a challenge; the host binds that challenge to the canonical digest; a separate explicit gesture and trusted display represent the human-approval step. WebAuthn does not sign the full document or prove comprehension.
- Locks the initial model to one accountable principal with multiple credentials; quorum/delegation/second-person approval require a new threat model.
- Enumerates eight B0 planning decisions and a broad adversarial matrix. None of the design text selects the WebAuthn crate, final origin/port, session token, algorithm list, IPC implementation, UI packaging, or storage contract.

### Disposition and limits

The amendments materially strengthen the specification but remain a design/review gate. No duplicate-key parser, authenticator, approval service, session-proof mechanism, UI, credential store, or test implementation is present in the PR. Those remain B0/implementation evidence requirements. Keep PR #43 OPEN / DRAFT / UNMERGED and do not infer production security from passing documentation CI.

## 15. PR #44 localhost cookie-session consistency correction — exact head `ccc059b1e413a867c1d9e37185878f3c56b192e9`

- The sequential audit found a stale sentence in PR #44 §4.2 recommending secure session-cookie attributes, which could be read as allowing cookie-based approval-session authentication. That conflicted with PR #43's explicit localhost cookie-port-isolation rule.
- PR #44 was corrected to say the service MUST NOT set or accept HTTP cookies as approval-session credentials or other security-sensitive session boundaries on shared localhost, regardless of cookie attributes. The non-ambient Authorization-header token remains a candidate only, with explicit security review/adversarial-test requirements and a disabled/non-authorizing fallback if safe operation cannot be proven.
- The correction is documentation-only. At the initial §15 checkpoint Guardian CI and Third-party License Policy had passed while CodeQL Rust was still running; all three workflows subsequently passed on this exact head, as recorded in §17. PR #44 remains OPEN / DRAFT / UNMERGED.
- At the time of this §15 checkpoint PR #45 still pointed to the previous PR #44 head `7083de3...`; the corrected sequential rebase onto `ccc059b...` and fresh exact-head checks are now recorded in §17.

## 16. PR #45 SyntraKey and UP/UV B0 assessment — prior exact head `9857918ce1674d43ea66a0a862b1504710614998`

- PR #45 comprises the B0 security-review handoff, Slice B implementation-plan amendment, SyntraKey foundation assessment, UP/UV acceptance matrix, and append-only checkpoints. It is documentation/evidence only; no SyntraKey source, package, service, key provider, UHID configuration, or prototype is added.
- Guardian remains the WebAuthn relying party; the browser is the WebAuthn client; SyntraKey would be a separate FIDO2/CTAP2 authenticator. The proposed Linux UHID virtual device is not proven to work and must be classified as external/roaming, not a platform authenticator.
- `soft-fido2` is the closest functional UHID/CTAP2 ClientPIN reference, but its AGPL-3.0 licensing and testing-first/assurance constraints make it unapproved. `passkey-rs` is permissively licensed but the reviewed Linux transport is HIDRAW client-side, not UHID virtual-device service, and lacks the needed CTAP2 ClientPIN service path.
- Guardian's RP candidate is separate: `webauthn-rs` 0.6.3 declares Rust 1.89/MPL-2.0 and is incompatible with Guardian's Rust 1.88 MSRV; 0.5.5 declares Rust 1.88/MPL-2.0 and remains evaluation-only. Neither crate is selected or approved.
- UP/UV policy requires `userVerification=Required` in both registration and assertion and verifies signed UP=1/UV=1 on assertions after signature verification. Attestation `none` supplies no attestation signature/trust path; registration flags are not authenticated proof of authenticator behavior or model. API-level serialized Required-option tests remain missing.
- B0 remains **PARTIAL / BLOCKED**: no independent external security review, no production parser integration, no interactive Debian 13 browser ceremony, no physical FIDO2 control ceremony, no SyntraKey UHID/CTAP2/ClientPIN browser ceremony, no production credential lifecycle, and no final BE/BS policy decision. The strict duplicate-key parser and fuzz/Miri harness remain isolated outside Guardian; full Miri suite did not complete.
- The reviewer handoff package is locally prepared but not shared. Its source/evidence artifacts need independent review; no private host profiles, credentials, or operational secrets are to be shared.
- At the time of this §16 checkpoint, PR #45 still had prior head `9857918...` on old base `7083de3...`. That historical state is superseded by the completed sequential rebase and exact-head verification in §17.

This is an assistant-assisted maintainer review, not independent security assurance, FIDO certification, penetration testing, or SOC 2 evidence. No B0 implementation/dependency/credential/SyntraKey adoption is authorized.

## 17. Final exact-head and parent-stack verification — 2026-12-20

### Current live PR identities

| PR | Exact head | Exact base | State |
|---:|---|---|---|
| #36 | `9836e61c12f4eca4fca6442c030349cba3fa6d64` | `main` at fork-point/base OID `a2622865fdb56a6eda9d36a6aedcd12185c4337c` | OPEN / DRAFT |
| #37 | `f536131dd74560f577031723491362af4b6d0a81` | #36 `9836e61...` | OPEN / DRAFT |
| #38 | `3d37744777a7458ae5b1b5f3bec884ed927f9dfa` | #37 `f536131...` | OPEN / DRAFT |
| #39 | `b6c94ff726ebb3986bc495438cc6e68abe1347f4` | #38 `3d377...` | OPEN / DRAFT |
| #40 | `9fa16dcc6bf3835c99eda695664d7b571477b515` | #39 `b6c94...` | OPEN / DRAFT |
| #41 | `fbc9441bb1bad2f7bd69bdff3b94c2b8853de6d1` | #40 `9fa16...` | OPEN / DRAFT |
| #42 | `39e60b101085f859a1e1e55a83a82e8261123d3b` | #41 `fbc9441...` | OPEN / DRAFT |
| #43 | `1f9086e5227e9e3c35ccb339001f66c5cf19d3cc` | #42 `39e60b1...` | OPEN / DRAFT |
| #44 | `ccc059b1e413a867c1d9e37185878f3c56b192e9` | #43 `1f9086e...` | OPEN / DRAFT |
| #45 | `936d7c5652d1280c0d6e006ab1c1b9e5e7bcf5a5` | #44 `ccc059b...` | OPEN / DRAFT |

All ten PRs remain **UNMERGED**. PR #36 still targets `main` from its existing fork point; PR #37–#45 form the exact immediate-parent chain shown above. No PR was marked ready, merged, closed, deleted, or retargeted.

### Exact-head hosted verification

Every current Phase B head listed above has the five underlying required jobs passing: Guardian stable format/check/test/Clippy, Guardian Rust 1.88 MSRV, CodeQL Rust, CodeQL Actions, and Third-party License Policy — 50/50 jobs across ten exact heads. For the newest parent corrections:

- PR #44 exact head `ccc059b1e413a867c1d9e37185878f3c56b192e9`: Guardian CI **PASS**, Rust 1.88 MSRV **PASS**, CodeQL Rust **PASS**, CodeQL Actions **PASS**, Third-party License Policy **PASS**.
- PR #45 exact head `936d7c5652d1280c0d6e006ab1c1b9e5e7bcf5a5`: Guardian CI stable **PASS**, Rust 1.88 MSRV **PASS**, CodeQL Rust **PASS**, CodeQL Actions **PASS**, Third-party License Policy **PASS**.

These are automated repository checks, not independent security assurance or production acceptance.

### Parent rebase and preservation verification

- PR #44's stale cookie-attribute wording was corrected. Its plan explicitly prohibits setting or accepting localhost cookies as approval-session credentials; the non-ambient Authorization-header token remains an unselected candidate, with a disabled/non-authorizing fallback if safe behavior cannot be proven.
- PR #45 was rebased after PR #44's corrected exact-head checks completed. All 33 original PR #45-specific commits were replayed onto #44 `ccc059b...`; a subsequent metadata/checkpoint commit produced final PR #45 head `936d7c5...`, with 34 PR-specific commits and exact merge base `ccc059b...`.
- The only rebase conflicts were documentation conflicts: PR #44 and PR #45 append-only checkpoint entries were both retained; PR #45's shared implementation-plan header was synchronized to the corrected #44 parent. No historical checkpoint entry was deleted.
- PR #45's current parent pointers in the SyntraKey assessment, B0 review package, and embedded Slice B plan all point to #44 `ccc059b...`; the design parent points to #43 `1f9086e...`. Its shared Slice B plan carries the explicit no-cookie rule.
- Both rebases used exact old remote SHA leases and exact remote read-back. The private-machine-identity publication guard passed for both outgoing pushes.
- The review register is current to these exact heads. Its own current branch commit is `164b1b1861b8013ebb036d37c8390f0b054f53fc`; that is the pre-§17 register checkpoint and a fresh exact-head validation is required after this next update.

### Remaining acceptance and next safe sequence

- The file-by-file assistant-assisted audit of PR #36–#45 is complete and recorded in §§9–16. This does not constitute an independent security audit or acceptance of the test-only capability prototype.
- PR #36's coordinator remains test-only. B1–B4 and B6–B8 remain open; PR #38 addresses only the B5 reserved-counter underflow sub-requirement; bounded state, authentication, durable replay, full operation evidence, TTL/actual usage and trusted display remain open.
- B0 remains **PARTIAL / BLOCKED**. Independent third-party security review, production parser integration, API-level Required-option tests, interactive Debian 13 registration/assertion, physical FIDO2 control ceremony, SyntraKey UHID/CTAP2/ClientPIN ceremony, production credential lifecycle, and final BE/BS policy decision remain outstanding.
- Do not rebase PR #36 onto current `main` yet: its acceptance blockers are not resolved. The current mainline divergence is documented in §2; the rebase/descendant update sequence must wait until maintainer acceptance changes are settled, then proceed one PR at a time with exact leases and fresh checks. Do not batch-rebase or merge.
- No source, dependency, lockfile, credential, authenticator, production runtime, GitHub permission, ruleset, or `main` change is authorized by this review register. No SOC 2 certification claim is made.

This final reconciliation remains an assistant-assisted maintainer review. It is not independent security assurance, penetration testing, formal verification, FIDO certification, auditor opinion, or SOC 2 evidence.

## 18. Repository automation and dependency checkpoint — 2026-12-21

This operational checkpoint records repository-maintenance changes separately from the Phase B security-acceptance findings above. It does not change the disposition of PRs #36–#45 or close any B0/B1–B8 gate.

### Guardian mainline and Dependabot

- Guardian PR #100 (`aws-lc-rs` 1.19.0 → 1.20.0) was merged using the repository-permitted **rebase** method at merge commit `0d165214cf953643af1bd1ebb2a83853dbd9`. The repository ruleset permits rebase only; squash is not an allowed merge method. Exact-head Guardian CI, RustSec dependency audit, Debian 13 installation lifecycle, CodeQL, and third-party license policy all passed before merge.
- Dependabot PRs #101 (`github/codeql-action/analyze`) and #103 (`github/codeql-action/init`) independently upgraded one CodeQL action each. Their exact-head CodeQL runs failed with configuration errors because `init` and `analyze` were at different versions in the same workflow. This is an action-version consistency failure, not a reported Rust finding or new CodeQL security alert.
- PR #101 was amended to synchronize both `github/codeql-action/init` and `github/codeql-action/analyze` to the same v4.39.7 commit `536ab0cf61cdc964bbc218ac93b5274e7c297b2c`. New exact head: `d6ef026df3a5b8a1ee182939b169e974546a8d07`. Fresh Guardian CI, CodeQL, and license-policy checks were queued/in progress at this checkpoint; the fix is **UNVERIFIED** until all exact-head checks complete successfully.
- PR #102 (`actions/upload-artifact` 6.0.0 → 7.0.2) was updated onto the post-#100 mainline. New exact head: `ccdaab74df602bd2994a7908ba72fae8337ded59`, base `0d165214cf953643af1bd1ebb2a83853dbd9`. Guardian CI and third-party license policy passed; CodeQL Actions passed and CodeQL Rust remained in progress at this checkpoint. Keep unmerged until all required checks and mergeability are freshly confirmed.
- PR #104 adds a Dependabot group for `github/codeql-action/*` so future `init` and `analyze` updates are proposed together. Exact head: `b85ce687d4105eff5870220ca7a148b8eb9ef443`. Hosted checks were in progress at this checkpoint. This is preventive configuration only, not evidence that the current #101/#103 update has passed.
- PR #103 remains open pending resolution of the synchronized #101 update. Do not merge the independently failing #103 head. After #101 is fully verified and merged, confirm whether #103 has become redundant before closing it as superseded.

### Preserved security and acceptance boundary

- Phase B PRs #36–#45 remain OPEN / DRAFT / UNMERGED. B0 remains **PARTIAL / BLOCKED**; independent security review, parser integration, API-level Required-option tests, Debian 13/browser and physical FIDO2 ceremonies, SyntraKey UHID/CTAP2/ClientPIN evidence, credential lifecycle, and the BE/BS decision remain outstanding.
- No Guardian runtime source, Phase B branch, authenticator dependency, credential, production approval service, side-effect adapter, repository setting, or mainline security rule was changed by this checkpoint.
- Passing repository automation remains distinct from independent security assurance, production authorization, SOC 2 compliance, or acceptance of Phase B.

**Checkpoint disposition:** PR #100 merge is VERIFIED. PR #101 synchronization, PR #102 post-merge verification, and PR #104 preventive Dependabot grouping are IN PROGRESS. PR #103 remains BLOCKED by the mismatched CodeQL action versions until the synchronized update is verified.

## 19. Verified dependency automation closeout — 2026-12-21 (local) / 2026-12-22 (UTC)

This section supersedes the pending/in-progress dependency dispositions recorded in §18. Section 18 is retained as the historical checkpoint captured before hosted verification and merge completion. This follow-up does not change Phase B acceptance.

### Completed mainline changes

- Guardian PR #102 (actions/upload-artifact 6.0.0 → 7.0.2) merged via rebase at 10fc2f35e4492a623ca1cf2bca48a7fc7b25c443. Exact-head Guardian CI, CodeQL Rust/Actions, and third-party license-policy checks passed before merge.
- Guardian PR #101 synchronized github/codeql-action/init and github/codeql-action/analyze to the same v4.39.7 commit 536ab0cf61cdc964bbc218ac93b5274e7c297b2c. Exact-head Guardian CI, Rust 1.88 MSRV, CodeQL Rust/Actions, and third-party license-policy checks passed. PR #101 merged via rebase at eaa1d63255d33582b4279590af26a1298fcc9985.
- Guardian PR #103 was closed as SUPERSEDED, not merged independently. PR #101 supplied the synchronized two-action update that made #103 redundant.
- Guardian PR #104 added a Dependabot group for github/codeql-action/*, keeping future init and analyze version updates together. After rebasing onto the latest mainline, exact-head Guardian CI, CodeQL Rust/Actions, and third-party license-policy checks passed. PR #104 merged via rebase at ca92a3250136018ae7e633e80a4bf4547e414ac8.

### Mainline read-back and post-merge verification

- Read-back from Guardian main confirms .github/dependabot.yml includes the github/codeql-action/* group.
- Read-back from Guardian main confirms both github/codeql-action/init and github/codeql-action/analyze use the identical full commit pin 536ab0cf61cdc964bbc218ac93b5274e7c297b2c.
- The post-merge Guardian main push at ca92a3250136018ae7e633e80a4bf4547e414ac8 completed Guardian CI, CodeQL Rust/Actions, and third-party license-policy checks successfully.
- The original CodeQL mismatch described in §18 is therefore RESOLVED ON MAIN. The synchronized update and grouped Dependabot configuration are both merged and verified.

### Phase B acceptance remains unchanged

- Guardian PRs #36–#45 remain OPEN / DRAFT / UNMERGED. PR #99, which carries this acceptance-register update, was subsequently merged; its post-merge status is recorded in §22. B0 remains PARTIAL / BLOCKED.
- Independent security review, production parser integration, API-level Required-option tests, Debian 13/browser and physical FIDO2 ceremonies, SyntraKey UHID/CTAP2/ClientPIN evidence, credential lifecycle, and the final BE/BS decision remain outstanding.
- No Guardian runtime source, Phase B implementation, authenticator dependency, credential, production approval service, side-effect adapter, repository setting, or mainline security rule was changed by PRs #101, #102, or #104.
- Successful CI, CodeQL, MSRV, and dependency-policy checks remain repository automation evidence; they do not constitute independent security assurance, production authorization, SOC 2 compliance, or Phase B acceptance.

Checkpoint disposition: PRs #100, #101, #102, and #104 are MERGED / VERIFIED. PR #103 is CLOSED / SUPERSEDED. CodeQL synchronization and Dependabot grouping are VERIFIED ON MAIN. Phase B remains BLOCKED at B0.

## 20. Local browser / UHID / authenticator preflight — 2026-12-21 (local)

This is an environment-specific preflight only. It is not a Debian 13 acceptance run, an authenticator ceremony, a SyntraKey validation, or evidence that any external device is permanently absent.

### Observed development environment

- The connected development rig reports Linux Mint 22.3 with kernel 7.0.0-44-generic. The Phase B release target remains Debian 13 Trixie; this host is not the target OS.
- Installed browser builds observed locally: Firefox 162.0.1 and Google Chrome 159.0.8154.112. These local builds do not establish support for Debian 13 packaged browsers.
- The FIDO2 command-line tools fido2-token, fido2-assert, fido2-cred, and ykman were not present on PATH during this preflight.
- /dev/uhid exists, but its observed mode and ownership are 0600 root:root. The ordinary development user is not root and does not have direct access. No permissions or udev rules were modified; no privileged helper or authenticator service was installed.
- A limited lsusb product-name filter did not identify a recognizable security-key/FIDO product. Because USB product strings vary, this is not conclusive proof that no compatible authenticator is physically attached; physical authenticator presence remains UNVERIFIED.

### Localhost browser API smoke

A temporary loopback-only HTTP server was started for one headless Chrome check and removed immediately afterwards. Chrome reported:

- window.isSecureContext === true at the localhost origin.
- PublicKeyCredential is present.
- navigator.credentials is present and exposes both create and get.
- PublicKeyCredential.isUserVerifyingPlatformAuthenticatorAvailable() returned false in this headless run.

This establishes only that the tested Chrome build exposes the basic WebAuthn API on localhost. The platform-authenticator query does not enumerate or rule out roaming USB authenticators. No WebAuthn registration, assertion, CTAP2 exchange, ClientPIN verification, UP/UV signed-flag acceptance, UHID device hand-off, or physical authenticator ceremony was performed.

### B0 disposition and next required evidence

- Basic Chrome localhost WebAuthn API exposure: VERIFIED for this specific local build and temporary loopback smoke.
- Debian 13 browser/package compatibility: UNVERIFIED.
- Physical FIDO2 authenticator presence and ceremony: UNVERIFIED / BLOCKED pending a selected, connected device and a controlled test procedure.
- SyntraKey UHID integration and CTAP2 ClientPIN: UNVERIFIED / BLOCKED. The root-only /dev/uhid observation confirms that an unprivileged desktop process cannot simply open the device; any future design must use an explicitly reviewed privileged service boundary.
- No credentials, enrollment records, authorization documents, or production approval state were created or changed by this preflight.

**Checkpoint disposition:** This preflight adds limited browser API evidence but does not close B0. Debian 13, external-authenticator, physical UP/UV, CTAP2 ClientPIN, UHID hand-off, credential lifecycle, independent security review, and BE/BS decision gates remain open.

## 21. Phase B prototype source-boundary audit — 2026-12-21/22

This is a static source audit of the current open Phase B proposal stack, not an independent security assessment or production-acceptance result. Reviewed exact draft heads include PR #36 capability coordinator 9836e61c12f4eca4fca6442c030349cba3fa6d64, PR #39 one-time authorization consumption b6c94ff726ebb3986bc495438cc6e68abe1347f4, and PR #41 canonical authorization document fbc9441bb1bad2f7bd69bdff3b94c2b8853de6d1.

### Verified safety boundary

- In PR #39's src/lib.rs, agent_capability remains declared beneath cfg(test). The capability coordinator prototype is therefore not compiled into production library or CLI builds at this checkpoint.
- PR #41's authorization_document module is private. Its module contract states that it defines data and deterministic encoding only; it does not authenticate a principal, collect approval, issue a challenge, create a grant, persist state, or authorize an operation.
- The one-time consumed-authorization map in PR #39 adds process-local replay rejection for an authorization event ID, including when a replay changes the digest. This is useful prototype coverage but does not establish restart-safe, cross-process, durable replay protection.
- The implementation remains disconnected from production CLI, GitHub, filesystem, shell/process, network, model-provider, and repository-operation adapters. No real side effect or production grant issuance is enabled by these PRs.

### Open requirements before any production integration

1. **Authorization authenticity:** HostAuthority::issue receives a host-created AuthorizationRecord and validates shape, scope, limits, and expiry. That validation is not itself proof of maintainer identity, an authenticated human gesture, WebAuthn verification, or trusted authorization-document acceptance. The production path must require a verifier-owned, unforgeable result bound to the exact canonical document and principal; a caller-supplied event ID/digest must not be treated as that proof.
2. **Durable replay and credential state:** the consumed-authorization map is in-memory. It cannot provide restart-safe or cross-process one-time consumption. The later persistent-state slice must define atomic transactions, uniqueness constraints, crash recovery, anti-rollback, backup/restore, and failure semantics before any production authorization is accepted.
3. **Bounded retention:** the prototype's evidence log is a Vec; grant and reservation registries are HashMaps; operation IDs, idempotency keys, and consumed event identities are retained in ordered maps/sets. No bounded lifetime, rotation, archival, or durable retention contract is established by this prototype. Any future long-lived service must impose explicit resource ceilings and safe archival/rotation semantics; it must not copy these unbounded in-memory collections into a production daemon.
4. **Permit start/settlement contract:** OperationPermit::settle accepts a caller-supplied Settlement, including ReleasedNotStarted; the permit does not independently track a transition into a started state. This is harmless only within the current test-only simulation boundary. Before any side-effect adapter is connected, the trusted host must make "not started" a verifiable state transition that cannot be asserted after an effect begins; unknown outcomes must consume budget and fail closed.
5. **Evidence durability and integrity:** the prototype's evidence events are process-local and in-memory. They do not survive restart and are not a durable or tamper-evident audit record. Production acceptance requires a separate storage/transaction design and independent review.

**Checkpoint disposition:** the existing test-only isolation is VERIFIED by source. The listed gaps remain BLOCKING / UNVERIFIED for production integration. This audit does not authorize removing the test-only gate, adding side-effect adapters, treating canonical document validation as identity verification, or claiming security/compliance acceptance.

## 22. Acceptance-register publication and Phase B stack read-back — 2026-12-22

### Register publication closeout

- PR #99 (the documentation-only acceptance-register update containing §§19–21) was merged into Guardian main at 4259ba0ef044813e6293f5d5d2e18186d7ada3b9.
- The exact post-merge main workflows for that commit completed successfully: Guardian CI, CodeQL, and third-party license policy.
- Sections 20 and 21 are therefore present in current main. They remain limited to observed local preflight evidence and static source-boundary findings; they do not close B0 or authorize Phase B production integration.

### Current Phase B draft stack — exact-head automation read-back

The following open PRs are still intentionally DRAFT. Each exact current head has completed Guardian CI, CodeQL, and third-party license-policy checks successfully:

| PR | Head | Base |
|---|---|---|
| #36 capability coordinator | 9836e61c12f4eca4fca6442c030349cba3fa6d64 | main (base checkpoint a2622865fdb56a6eda9d36a6aedcd12185c4337c; GitHub reports the PR as behind current main) |
| #37 capability invariants | f536131dd74560f577031723491362af4b6d0a81 | PR #36 head |
| #38 counter-exhaustion tests | 3d37744777a7458ae5b1b5f3bec884ed927f9dfa | PR #37 head |
| #39 one-time authorization consumption | b6c94ff726ebb3986bc495438cc6e68abe1347f4 | PR #38 head |
| #40 authenticated/durable authorization design | 9fa16dcc6bf3835c99eda695664d7b571477b515 | PR #39 head |
| #41 canonical authorization document | fbc9441bb1bad2f7bd69bdff3b94c2b8853de6d1 | PR #40 head |
| #42 Slice B approval-ingress design | 39e60b101085f859a1e1e55a83a82e8261123d3b | PR #41 head |
| #43 Slice B design amendments | 1f9086e5227e9e3c35ccb339001f66c5cf19d3cc | PR #42 head |
| #44 Slice B implementation plan | ccc059b1e413a867c1d9e37185878f3c56b192e9 | PR #43 head |
| #45 SyntraKey foundation / B0 assessment | 936d7c5652d1280c0d6e006ab1c1b9e5e7bcf5a5 | PR #44 head |

Passing CI, CodeQL, and dependency policy proves only that the proposed snapshots pass repository automation. It is not independent security approval, hardware evidence, production authorization, nor permission to merge this stacked sequence. In particular, PR #36 must not be merged against its stale base; the stack must be reviewed and rebased sequentially only after explicit maintainer acceptance decisions.

### B0 disposition

- B0 remains PARTIAL / BLOCKED. The connected rig used for the §20 preflight is Linux Mint 22.3, not Debian 13; a basic headless localhost WebAuthn API smoke is not a FIDO2 ceremony.
- No physical authenticator ceremony, CTAP2 ClientPIN verification, signed UP/UV flag check, UHID hand-off, restart-safe credential/replay persistence, independent security review, or final BE/BS decision has been evidenced.
- The test-only isolation and source-boundary restrictions in §21 remain in force. No production side-effect adapter, privileged helper, credential, authorization state, or security boundary was added or changed in this checkpoint.

Checkpoint disposition: PR #99 is MERGED / VERIFIED ON MAIN. Guardian main at 4259ba0 has green CI, CodeQL, and third-party license-policy checks. PRs #36–#45 remain OPEN / DRAFT / STACKED. B0 remains PARTIAL / BLOCKED; no production acceptance is implied.

## 23. Second-pass durable dispatch/revocation linearization review — 2026-12-22

### Finding: reservation was not distinguished clearly enough from permission to dispatch

The cross-slice durable plan already required reservations and revocation to share a serialization boundary, and separately required operation records to move through prepared/dispatched/completed/unknown states. However, it did not define the transaction that changes a prepared reservation into permission to invoke a real external adapter. The sentence that a reservation committed before revocation is "in flight" could be read as permitting an operation reserved earlier to be dispatched after revocation. That is materially ambiguous for real side effects.

This is not a defect in the current shipped product path: the capability coordinator remains a test-only simulated prototype and has no production side-effect adapter. Its reservation permit semantics must not be promoted as a real dispatch authorization contract.

### Design correction

The durable plan now distinguishes:

- **Prepared:** immutable operation request and budget are reserved; no adapter may be invoked and no dispatch permission exists.
- **DispatchStarted:** a one-time, durable pre-dispatch transaction revalidates grant state/generation, expiry, revocation version, trust epoch, request/scope digest, idempotency key, cancellation state, and reservation status; it atomically appends evidence and commits before returning a crate-private one-use dispatch permit.
- **Completed:** a definitive trusted adapter receipt is persisted.
- **ProvenNotStarted:** permitted only when the trusted adapter can establish that the external-effect boundary was not crossed. Agent/caller-selected state, generic error, timeout, or process restart is not proof.
- **OutcomeUnknown:** used after an ambiguous result or crash after dispatch authorization without a definitive receipt; no implicit budget refund or blind retry.

The serialization order between revocation and the Prepared-to-DispatchStarted transaction is the linearization point. If revocation/expiry/cancellation/scope invalidation wins, dispatch is denied and the adapter is not invoked. If dispatch-start commits first, that one attempt is already authorized/in-flight; later revocation blocks future work but cannot retract it. A crash after dispatch-start and before a definitive result is OutcomeUnknown, with explicit remote reconciliation/idempotency requirements.

### Required implementation gates

- Database compare-and-set/conditional update permits one Prepared-to-DispatchStarted transition only, with one unique dispatch-attempt ID and evidence event.
- The adapter receives the one-use permit only after the durable transaction commits; grant/reservation handles alone do not authorize side effects.
- Fault/race tests cover revoke-before-start, start-before-revoke, concurrent start/revoke, duplicate start, stale grant generation, scope/idempotency mismatch, crash after start-before-send, send-before-result, proven-not-started evidence, and idempotent remote reconciliation.
- The current in-memory prototype remains simulation-only. This documentation does not authorize a production adapter, durable store implementation, SQLite dependency, or real side effect.

**Disposition:** design clarification added; implementation and all associated race/fault tests remain **NOT IMPLEMENTED / UNVERIFIED**. No code, dependencies, database, credential, permission, workflow, or runtime behavior changed.


### Second-pass dispatch-permit ownership review — 2026-12-23

The durable dispatch design already called the permit "one-use" and crate-private, but did not explicitly define the Rust ownership properties that make accidental duplication/reuse difficult to express in safe code. Before any production adapter is implemented, the permit must be opaque and non-`Clone`, non-`Copy`, non-`Serialize`, and non-`Deserialize`. The sole host-owned adapter boundary must consume it by value and return only a receipt/outcome, never the permit. Add compile-time/API tests that prove these constraints and prevent reuse after the move.

This is a design/acceptance clarification only. The current coordinator remains a test-only simulation; no production permit type or side-effect adapter is implemented or authorized.



## 24. Slice C durable-store implementation checkpoint — 2026-12-23 (PARTIAL / NOT INTEGRATED)

### Isolation and dependency decision

- Added a standalone host-service package under `phase-b-store/`; it is not a dependency of Guardian's read-only reviewer crate. The reviewer package and root lockfile remain on the existing Rust 1.88 line. The new package declares Rust 1.89 and pins `rusqlite = 0.41.0` with the bundled feature; its lockfile resolves `libsqlite3-sys 0.39.1` and bundled SQLite 3.54.1. Runtime startup also rejects SQLite versions below 3.54.0. This avoids relying on the older system SQLite while keeping the reviewer MSRV unchanged.
- The separate package is an isolated storage component only. Its existence does not make it reachable from the agent, approval path, capability coordinator, or any side-effect adapter.

### Implemented and locally tested

- Versioned STRICT schema v1 and transactional migration with application ID/user version checks. Tables cover metadata/trust epoch/recovery state, principals, authenticator credential records, approval challenges, authorization events, grants, reservations, and immutable evidence events. The schema has FK/uniqueness/budget constraints and triggers for monotonic principal/credential revocation, challenge state, grant identity/revocation, reservation identity/state, and reservation accounting. Authorization events must match a pending challenge's request/principal/scope/current trust epoch and an active credential owned by that principal at the recorded revocation version; challenge consumption requires a matching authorization event in the same transaction. Grant inserts must preserve the exact request/principal/scope/policy digest of their authorization event.
- State-directory/database preflight rejects non-canonical or symlinked directories, unsafe ownership/modes, database symlinks, and pre-existing WAL/SHM/journal symlinks/unsafe files **before SQLite opens the database**. Database creation syncs the file and parent directory. WAL sidecars are rechecked and tightened to mode 0600 when SQLite creates them under a private service directory. The service manager still must provision a dedicated service identity and mode-0700 directory; this crate does not install or configure them.
- SQLite is configured for WAL, `synchronous=FULL`, foreign keys, `trusted_schema=OFF`, and bounded busy timeout. Write operations use IMMEDIATE transactions. Integrity verification uses one read snapshot for quick check, foreign-key check, evidence rows and head comparison. Evidence is domain-separated, length-delimited SHA-256 chained metadata; raw assertions, credentials, tokens and secret values are not accepted as evidence payloads. The history is capped at 100,000 entries and fails closed at capacity.
- Nineteen deterministic unit tests currently pass: schema/migration/reopen and recursive-trigger configuration; private directory/database rejection plus SQLite `NOFOLLOW`; WAL sidecar symlink preflight; bounded busy timeout; SQLite security-floor checks; authorization event/challenge/request/scope/active-credential/principal-version binding; challenge-consumption gating; grant request/principal/scope/policy binding; credential/principal revocation propagation; trust-epoch invalidation; Prepared/DispatchStarted/terminal reservation transitions and atomic budget accounting; revocation versus in-flight preservation; evidence FK/reference checks; append/restart/hash-chain/timestamp verification and tamper detection; SQL uniqueness; real constraint-failure rollback; and concurrent independently opened connection sequencing.
- Final exact-snapshot local verification (2026-12-23): Rust 1.89 format/test/strict Clippy **PASS**; stable format/test/strict Clippy **PASS**; all 19 tests pass on each toolchain. `cargo audit --file phase-b-store/Cargo.lock` **PASS** across 41 locked dependencies, with no advisory failure. `cargo deny --manifest-path phase-b-store/Cargo.toml --config deny.toml check licenses` **PASS**; it reports two unused allowances inherited from the shared root policy, with no denied license. YAML parsing for the dedicated store, security-audit, and license-policy workflows **PASS**; `git diff --check` **PASS**. Hosted checks on the new PR remain mandatory and pending until GitHub reports results.

### Explicit limitations and remaining Slice C acceptance gates

- The hash chain is unkeyed and its head is stored in the same database. It detects accidental corruption or internal inconsistency but is **not** a tamper-proof audit seal against an actor who can rewrite the database and recompute the chain. An independent trusted anchor and anti-rollback/restore design remain Slice E gates.
- Not implemented: WebAuthn assertion/attestation verification, credential enrollment/replacement/revocation APIs, approval UI or privileged IPC, trusted-time observation, atomic grant issuance/lookup/revocation APIs, persisted opaque grant handles, dispatch permits, production adapters, or any external side effect. Schema records for later slices are not an operational authorization service.
- Process-level crash/recovery has targeted child-process tests for abrupt exit inside an uncommitted IMMEDIATE transaction (the row is absent after reopen) and abrupt exit after evidence commit but before acknowledgement (the committed event/head survive reopen and integrity verification). A separate bounded concurrency test launches four OS processes against one initialized store; all append successfully, and the parent verifies strictly sequential evidence sequence numbers, previous-digest links, metadata head, and the full chain after reopening. The four-process test supplements (but does not replace) the independent-connection thread test. It is not sustained/high-contention stress and does not cover every transaction boundary or establish power-loss durability. Controlled SQLite-engine failure simulations now cover `SQLITE_FULL` through a connection-local `max_page_count` limit and `SQLITE_READONLY` through `PRAGMA query_only`. They verify the exact SQLite error boundary, unchanged observable state, and successful reopen/reuse. The `SQLITE_FULL` simulation first performs a successful small principal insert inside the IMMEDIATE transaction, then fails on a second oversized principal insert; the test confirms that the earlier successful DML is rolled back too. The `query_only` simulation enables read-only mode before `append_evidence` begins; SQLite may reject `BEGIN IMMEDIATE` before the transaction callback reaches its first DML statement. It is therefore described as a read-only transaction-entry/write rejection, not proof of a first-DML failure. Neither test claims to prove rollback of an earlier successful DML statement followed by a later failing statement. Still not evidenced: actual OS/filesystem disk-full, read-only-mount, media corruption, physical I/O failure, power-loss durability, backup/restore and stale-snapshot anti-rollback, independent service-user/OS confinement, and migration upgrade from a released schema.
- No database, credentials, service account, permissions, key material, system SQLite, or reviewer runtime were modified on the host. The store has not been integrated or installed.

**Disposition:** Slice C is **IN PROGRESS / PARTIAL**. The isolated storage foundation is implemented and locally tested, but its operational acceptance gates are not all closed. No production-readiness, SOC 2 certification, independent security approval, or authorization to connect real side effects is claimed.



### Controlled SQLite storage-failure simulations — 2026-12-23

- `sqlite_page_limit_failure_rolls_back_and_store_recovers` applies a connection-local `PRAGMA max_page_count` limit at the current page count, successfully inserts one small principal inside the IMMEDIATE transaction, then attempts a second oversized principal insert. SQLite returns the exact `SQLITE_FULL`/DiskFull code; the transaction leaves neither principal row behind and no evidence-head change, proving rollback of the earlier successful DML. The store is reopened without the test-only limit, integrity verification passes, and a subsequent evidence append succeeds.
- `sqlite_query_only_rejection_is_atomic_and_store_recovers` applies `PRAGMA query_only=ON` and attempts an evidence append. SQLite returns the exact `SQLITE_READONLY`/`ReadOnly` code; no evidence event or head update appears. The test removes the test-only setting, closes/reopens the store, verifies integrity, and confirms a subsequent append succeeds.
- These exercise SQLite-level deterministic failure modes. They do **not** simulate an actually full filesystem, a read-only mount, hardware/media failure, power loss, or arbitrary kernel I/O faults. Those remain separate acceptance gates.
- Local exact worktree verification at the combined PR #110 merge tree: Rust 1.89.0 package tests **26 passed, 0 failed**; strict all-target Clippy, formatting check, and `git diff --check` **PASS**. The verification includes the #107 evidence-capacity regression and both #110 deterministic SQLite failure/recovery tests. Hosted stable/Rust 1.89 workflow checks are still required on the published PR head.

## 25. Denied pre-dispatch reservation terminal accounting — 2026-12-23

### Finding: denied Prepared reservations could retain budget indefinitely

The dispatch/revocation design required a pre-dispatch denial to cancel or release a `Prepared` reservation, but the enumerated state machine did not contain a distinct durable cancellation state. `ProvenNotStarted` is reserved for a trusted adapter's proof that an invoked operation did not cross the external-effect boundary; it cannot represent a denial for which the adapter was never called.

### Design correction

- Add `Cancelled` as a distinct, terminal reservation state reachable only from `Prepared` and only before `DispatchStarted`.
- When revocation, expiry, explicit task cancellation, or scope invalidation wins the serialization race, one immediate transaction conditionally changes the reservation from `Prepared` to `Cancelled`, appends a sanitized `reservation_cancelled` evidence event, and releases reserved budget exactly once. Reserved accounting decreases; spent accounting is unchanged.
- The state transition uses a compare-and-set and a single transaction boundary. Duplicate cancellation, late `begin_dispatch`, later settlement, replay, or attempts to reopen/reuse a cancelled reservation cannot release budget again or produce a permit.
- This is not `ProvenNotStarted`: the adapter was never called and therefore supplied no proof. A later operation requires fresh host validation and a new reservation; changed scope or grant authority requires a new approval.
- If the cancellation/evidence/accounting transaction fails, the enclosing state change aborts and the coordinator remains blocked pending reconciliation. No adapter invocation or dispatch permit is allowed on the failed path.

### Required acceptance tests

- Revocation-before-dispatch, expiry-before-dispatch, explicit cancellation, and scope invalidation each produce exactly one `Cancelled` transition and one evidence event with no adapter call.
- Reserved budget is released exactly once and spent budget is unchanged; repeated cancellation or retry cannot double-release.
- A cancelled reservation cannot transition to DispatchStarted, Completed, ProvenNotStarted, or OutcomeUnknown and cannot be reopened or reused.
- A concurrent begin_dispatch/revocation race has only two outcomes: Cancelled with no permit, or DispatchStarted with one permit.
- Injected evidence/accounting failure aborts the state transition and leaves authorization unavailable until recovery/reconciliation.

**Disposition:** documentation/acceptance clarification only. No runtime code, database migration, credential path, adapter, or external side effect is implemented or authorized by this checkpoint.

## 26. Backup/restore/anti-rollback protocol refinement — 2026-12-23 (DESIGN ONLY)

- Added `docs/PHASE_B_BACKUP_RESTORE_ANTIROLLBACK_PROTOCOL.md` as an operational supplement to §12 of the durable-consumption plan. It defines a proposed SQLite Online Backup API snapshot workflow, staged file/manifest integrity checks, externally authenticated anchor metadata, explicit restore ordering, stale-backup rejection, rebootstrap, and crash/failure-state tests.
- Reviewed the pinned `rusqlite 0.41.0` feature gate: online backup requires its optional `backup` feature, which is **not currently enabled** in the isolated store. No manifest/lockfile change was made.
- The protocol treats DB/anchor ordering as a distinct unresolved blocker; an ordinary post-commit anchor write leaves a revocation/consumption rollback window, while anchor-before-DB can leave the anchor ahead. A monotonic prepare/commit/reconciliation state machine is required. Pending/ambiguous transitions must block authorization; the database alone cannot prove freshness.
- No backup/restore API, anchor backend, encryption/signing key, service identity, database mutation, or production recovery operation is implemented. Slice E remains **NOT IMPLEMENTED / UNVERIFIED**. This is not rollback-resistance evidence, independent security approval, or SOC 2 certification.
