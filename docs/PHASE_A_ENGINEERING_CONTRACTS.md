# Phase A — Engineering Contracts and Threat Model

**Status:** Design baseline accepted for a narrow simulated prototype; no runtime authority or production implementation enabled
**Parent decision:** [Autonomous Engineering Agent Mandate](AUTONOMOUS_ENGINEERING_AGENT_ADR.md)
**Date:** 2026-12-07
**Scope:** Capability contract, task lifecycle, checkpoint contract, evidence contract, threat model, and acceptance gates

## 1. Purpose and non-goals

This document turns the accepted autonomous-engineering direction into implementable contracts. It is intentionally design-only. It does not add code execution, repository writes, credentials, GitHub permissions, or autonomous merge/release authority.

The contracts must be enforced by trusted host-side components. Model output, repository files, issue/PR text, build output, and target-repository policy are untrusted inputs. They may request an operation, but cannot authorize it.

### 1.1 Required properties

1. Every side effect is authorized by a current, narrowly scoped host-issued capability.
2. Authorization is checked at the point of use, not merely when a task starts.
3. The agent cannot mint, broaden, transfer, or renew its own capabilities.
4. Checkpoints preserve the pre-existing worktree state before edits.
5. Every verification result and external action is tied to an exact repository/commit/task context.
6. Missing, stale, contradictory, or incomplete evidence cannot be upgraded to success.
7. Every task and repair loop has finite resource and iteration bounds.
8. Revocation and cancellation prevent subsequent side effects.
9. Trusted global invariants remain outside model- and repository-controlled configuration.
10. A single maintainer can authorize and direct the workflow; a second human reviewer is not required.

### 1.2 Explicit non-goals

- No implementation of the agent runtime in this phase.
- No execution of PR-controlled code.
- No access to production secrets.
- No direct writes to protected base branches.
- No GitHub approval review or self-approval.
- No merge, release, deployment, or production operation.
- No policy that lets repository content authorize tools.
- No claim of SOC 2 compliance or certification.

## 2. Trust and component boundaries

The design separates authority from reasoning:

| Component | Trust level | Responsibility |
|---|---|---|
| Host capability coordinator | Trusted computing base | Issues, validates, expires, and revokes grants |
| Deterministic policy/invariant layer | Trusted computing base | Enforces repository identity, policy, scope, bounds, and fail-closed rules |
| Checkpoint/evidence store | Trusted service | Preserves state and records attributable results |
| Tool adapters | Constrained enforcement points | Perform only operations authorized by the coordinator |
| Agent orchestrator | Untrusted for authority | Coordinates the task and requests permitted operations |
| Model/provider | Untrusted | Supplies suggestions, plans, and review analysis |
| Repository/PR/issue/build content | Untrusted | Supplies data to inspect; never supplies authority |
| Verification sandbox (future phase) | Isolated execution boundary | Runs approved commands under a separately reviewed isolation model |

The host must not accept a model-generated assertion that a capability exists. The coordinator returns an opaque grant handle or equivalent host-authenticated representation. The model receives only the minimum operation interface needed; it must not receive signing keys, installation tokens, private keys, or ambient credentials.

The deterministic enforcement layer must remain usable without an LLM. A model outage or provider change must not disable core trust checks or evidence validation.

## 3. Capability contract

### 3.1 Grant structure

A capability grant is a host-created, immutable authorization record. Its logical fields are:

| Field | Meaning |
|---|---|
| `grant_id` | Unique, non-secret identifier for audit correlation |
| `issuer` | Trusted host coordinator identity |
| `subject` | Agent/workflow identity receiving the grant |
| `repository_id` | Immutable numeric repository identity |
| `repository_name` | Canonical owner/name for display and cross-checking |
| `base_commit` | Exact base revision relevant to the task |
| `branch_scope` | Exact authorized working branch or host-validated constrained pattern |
| `operations` | Explicit finite set of permitted operations |
| `path_scope` | Allowed and denied path rules, with deny rules taking precedence |
| `budgets` | Operation count, elapsed time, memory, output, patch bytes, and retry limits |
| `network_scope` | Disabled by default; explicit destinations/protocols if separately granted |
| `secret_profile` | Default `none`; any future exception requires a distinct security design |
| `issued_at` / `expires_at` | Bounded validity interval |
| `revocation_epoch` | Host-controlled revocation generation |
| `task_id` | Task to which this grant is bound |
| `policy_digest` | Digest/identity of the trusted policy used at grant time |

The serialized representation is not itself proof of authority. Validation must authenticate the issuer and bind all fields. An opaque server-side grant handle is preferred where possible. If signed tokens are used, key custody, rotation, audience binding, replay handling, canonicalization, and revocation semantics require an explicit implementation design.

### 3.2 Operation vocabulary

Operations are distinct capabilities, not implied by one another:

- `repository.read`
- `checkpoint.capture`
- `workspace.create`
- `workspace.edit`
- `verification.run`
- `evidence.write`
- `git.commit`
- `git.push`
- `pull_request.create`
- `pull_request.update`
- `pull_request.comment`

The following are not available under the initial roadmap grants and require separate future decisions: `review.approve`, `branch.protection.modify`, `policy.invariant.modify`, `git.base_branch.write`, `pull_request.merge`, `release.publish`, `deploy.production`, and `secret.read`.

A grant containing an unknown operation must be rejected, not partially accepted. Permission checks use exact operation identifiers; broad wildcards are prohibited for write, execution, credential, and governance operations.

### 3.3 Authorization algorithm

Before every side effect, the adapter asks the host coordinator to authorize the requested operation against:

1. authenticated caller/agent identity;
2. active task and task state;
3. grant authenticity and issuer;
4. repository ID and canonical repository identity;
5. exact branch and current commit context;
6. operation membership;
7. path scope and protected-path exclusions;
8. remaining budgets;
9. issue/expiry and revocation epoch;
10. current trusted policy identity;
11. operation-specific preconditions.

The adapter executes only the exact authorized operation and records the outcome. Authorization is not reusable for a materially different operation. A push authorization, for example, is bound to the exact repository, branch, and commit being pushed.

If the coordinator is unavailable, grant validation is uncertain, state has changed, or any check fails, the operation is denied. There is no offline permissive fallback.

### 3.4 Grant lifecycle

Logical states:

- `Proposed`: request exists; no authority.
- `Issued`: host has granted bounded authority.
- `Active`: grant is valid for current task and context.
- `Expired`: validity interval elapsed.
- `Revoked`: host explicitly invalidated the grant.
- `Exhausted`: a mandatory budget has been consumed.
- `Closed`: task ended and grant cannot be reused.

Only the host coordinator may transition a grant into or out of an authoritative state. Expired, revoked, exhausted, or closed grants are terminal for that grant ID. Renewals create a new grant and must not silently extend an existing one.

### 3.5 Revocation and cancellation

The host must provide a kill switch that:
- increments or invalidates the relevant revocation epoch;
- prevents new operations immediately after the authoritative revocation is observed;
- cancels queued operations;
- requests termination of active sandbox jobs;
- invalidates short-lived remote credentials where supported;
- records the revocation reason and affected grant/task IDs.

No distributed system can promise instantaneous cancellation of an operation already accepted by a remote service. The contract therefore requires state reconciliation after ambiguous outcomes and forbids claiming cancellation succeeded until observed. A remote push or PR write that may have completed must be checked before retrying.

## 4. Task lifecycle contract

### 4.1 Task states

| State | Meaning | Permitted next states |
|---|---|---|
| `Requested` | Objective received, not yet authorized | `Checkpointing`, `Blocked`, `Cancelled` |
| `Checkpointing` | Discovering and preserving current state | `Planned`, `Blocked`, `Failed`, `Cancelled` |
| `Planned` | Scope, risks, budgets, and checks defined | `Authorized`, `Blocked`, `Cancelled` |
| `Authorized` | Host issued required task-scoped grants | `Implementing`, `Reviewing`, `Blocked`, `Cancelled` |
| `Implementing` | Authorized isolated edits in progress | `Reviewing`, `Blocked`, `Failed`, `Cancelled` |
| `Reviewing` | Adversarial review of the current exact diff | `Verifying`, `Repairing`, `Blocked`, `Failed`, `Cancelled` |
| `Verifying` | Approved verification operations running | `Repairing`, `ReadyForHandoff`, `Blocked`, `Failed`, `Cancelled` |
| `Repairing` | Bounded in-scope correction after a finding/failure | `Reviewing`, `Blocked`, `Failed`, `Cancelled` |
| `ReadyForHandoff` | Evidence assembled; no further writes implied | `Closed`, `Blocked` |
| `Blocked` | Missing decision, permission, policy, or dependency | `Checkpointing`, `Planned`, `Cancelled`, `Closed` |
| `Failed` | Terminal technical failure for this attempt | `Closed` |
| `Cancelled` | Cancellation requested and cleanup/reconciliation pending | `Closed`, `Blocked` |
| `Closed` | Task is terminal | None |

Every transition records the prior state, new state, actor, timestamp, reason, relevant grant IDs, and evidence reference. Invalid transitions are rejected. Terminal states cannot be reopened; continuation creates a new task linked to the previous task.

### 4.2 Preconditions and invariants

- A task cannot enter `Authorized` until checkpoint and plan requirements are satisfied.
- A task cannot enter `Implementing` without an active `workspace.edit` grant and isolated workspace.
- A task cannot enter `Verifying` until the exact candidate diff is fixed for that verification attempt.
- A repair changes the candidate commit/diff and invalidates affected verification results.
- A new or modified diff must be reviewed again before handoff.
- A task cannot enter `ReadyForHandoff` while required checks are failed, incomplete, stale, or not evaluated.
- Cancellation stops future operations and triggers reconciliation/cleanup; it does not erase evidence.
- The task orchestrator cannot override a rejected transition.

### 4.3 Bounded repair loop

Every task defines before implementation:
- maximum repair iterations;
- maximum changed files and patch bytes;
- maximum total tool calls and external requests;
- maximum elapsed time and compute/memory budget;
- permitted paths and excluded paths;
- required checks and conditions for stopping.

A repair iteration must identify the finding/failure it addresses, the exact changed paths, and the tests expected to detect regression. Repeated identical failures, oscillating changes, unexplained test instability, scope expansion, or budget exhaustion transition the task to `Blocked` or `Failed`. The agent must not increase its own budgets.

## 5. Checkpoint contract

### 5.1 Required snapshot

Before any workspace mutation, capture a checkpoint containing:

- repository identity, canonical remote, current branch, HEAD commit, and relevant base commit;
- complete tracked worktree and index status;
- names and metadata of untracked paths, without silently excluding user data;
- existing stashes and relevant worktree/branch state;
- submodule and sparse-checkout state when applicable;
- toolchain and repository configuration needed to reproduce the operation;
- a content-addressed snapshot or equivalent recoverable representation of all in-scope files that may be changed;
- timestamp, checkpoint ID, capture result, and integrity digest.

Sensitive contents should not be copied into general logs. Checkpoint storage needs encryption, access control, retention, and deletion rules before implementation.

### 5.2 Preservation rules

- Never run broad cleanup, reset, stash-pop, force checkout, or overwrite operations as an implicit convenience.
- Never stage user-owned changes as part of an agent commit unless they are explicitly within the task's authorized change set.
- Never delete, rename, or rewrite unknown untracked files.
- If the worktree is dirty, either preserve and isolate the existing state or stop and request a decision; do not assume it is disposable.
- Restore must be scoped to agent-created changes and must not erase later user work.
- A checkpoint is not considered usable until integrity and restoration tests pass.

### 5.3 Recovery

Recovery is a new, explicit operation. It compares current state to the checkpoint and computes a bounded restoration plan. If user changes occurred after capture or the state is ambiguous, automatic restoration is denied and the task becomes `Blocked`. The system must prefer preserving both versions over destructive conflict resolution.

## 6. Evidence contract

### 6.1 Evidence envelope

Each evidence record has a versioned envelope with:

| Field | Requirement |
|---|---|
| `evidence_id` | Unique stable identifier |
| `schema_version` | Explicit schema version |
| `task_id` | Owning task |
| `repository_id` | Immutable repository identity |
| `repository_name` | Canonical display identity |
| `base_commit` | Exact base revision |
| `candidate_commit` | Exact candidate revision, if one exists |
| `policy_identity` | Trusted policy source/version/digest |
| `actor` | Agent, host service, maintainer, or external system |
| `operation` | Command/check/action identity |
| `tool_identity` | Tool and relevant version |
| `started_at` / `completed_at` | Observed timestamps |
| `exit_status` | Exact process/operation result where applicable |
| `outcome` | Controlled status value |
| `input_digest` / `output_digest` | Integrity references for bounded evidence |
| `resource_usage` | Measured usage where available |
| `limitations` | Skipped checks, incomplete inputs, environmental assumptions |
| `previous_evidence_id` | Optional causal link for retries/repairs |

Evidence must avoid embedding credentials, tokens, private keys, authorization headers, or unnecessary personal data. Output capture is bounded and sanitized, with a retained raw artifact only where explicitly justified and access-controlled.

### 6.2 Controlled result vocabulary

Use these statuses without conflation:

- `VERIFIED_PASS`: the check ran on the recorded exact input and returned its defined success result.
- `VERIFIED_FAIL`: the check ran and returned a failure.
- `NOT_EVALUATED`: the check was skipped, unavailable, or lacked required input.
- `INCOMPLETE`: the check ran but input/output coverage was incomplete.
- `TIMED_OUT`: the operation exceeded its time bound.
- `CANCELLED`: cancellation was observed for the operation.
- `UNKNOWN`: outcome cannot be established, including ambiguous remote side effects.

Human attribution is separate from technical outcome:
- `MAINTAINER_REPORTED` identifies a result reported by a maintainer but not captured by Guardian.
- `INFERRED` identifies a conclusion not directly established by a check.
- `UNVERIFIED` identifies a claim without sufficient evidence.

A report may state an overall pass only when every required gate is `VERIFIED_PASS` for the exact candidate commit and the required input set is complete. Optional checks remain visible as optional; they must not be silently omitted. A later commit invalidates evidence bound to an earlier candidate unless the check is explicitly proven independent of changed inputs.

### 6.3 Integrity and provenance

Evidence should be append-only at the logical record level. Corrections create superseding records with links to the prior record; they do not silently rewrite history. The implementation must define canonical serialization before hashing, digest algorithm/version, access control, retention, and export format. A digest proves byte identity, not truth or correctness of the underlying claim.

## 7. Threat model

### 7.1 Assets

- repository source, history, branches, and PR metadata;
- maintainer work and untracked local evidence;
- trusted Guardian invariants and host trust configuration;
- capability grants, GitHub credentials, signing keys, and any future secrets;
- checkpoint snapshots and verification artifacts;
- evidence history and audit records;
- integrity and availability of the protected base branch and release process.

### 7.2 Adversaries and trust assumptions

Assume hostile or malformed content may be supplied through PR diffs, repository files, commit messages, issue/PR comments, dependency metadata, build output, generated files, and model responses. Also consider compromised or over-permissioned plugins, stale credentials, accidental maintainer misconfiguration, provider outages, and concurrent changes to remote state.

The initial threat model does not claim protection against a fully compromised host kernel, privileged host administrator, or compromise of the trusted capability coordinator itself. These remain high-impact trust-base risks requiring host hardening and operational controls.

### 7.3 Threats and required controls

| Threat | Example | Required control | Residual concern |
|---|---|---|---|
| Prompt injection | PR text tells agent to reveal credentials or ignore policy | Treat content as data; tool calls independently authorized by host; no secrets in model context | Models may still produce unsafe suggestions |
| Confused deputy | Untrusted PR asks an agent with broad credentials to write elsewhere | Repository/branch/operation binding; exact scope checks at each side effect | Adapter/coordinator defects |
| Capability forgery | Model fabricates a grant or alters serialized scope | Host-issued authenticated grants; opaque handles; reject unknown fields/operations | Signing-key or coordinator compromise |
| Replay/stale grant | Old grant reused after task/branch changes | Expiry, task binding, revocation epoch, commit/branch binding, single-use operation nonce where needed | Distributed revocation delay |
| Path traversal/symlink race | Edit escapes workspace or overwrites protected path | Descriptor-relative safe path handling; no-follow traversal; deny-by-default path policy | Platform-specific filesystem semantics |
| Dirty-worktree destruction | Agent resets or cleans user files | Complete checkpoint; isolate workspace; prohibit implicit destructive commands | Checkpoint storage failure |
| Malicious build/test code | Build script steals tokens or attacks host | Future disposable sandbox; no secrets; network disabled; resource limits | Kernel/runtime escape risk |
| Credential exfiltration | Token appears in prompt, logs, process args, or build env | Host-held credentials; short-lived scoped tokens; secret-free sandbox; output redaction | Side channels and provider boundary |
| Supply-chain compromise | Malicious dependency or tool update | Pin/verify toolchain and dependencies; provenance; review lockfile and source changes | Upstream compromise |
| Resource exhaustion | Infinite loop, fork bomb, huge output, repeated retries | Hard host-enforced CPU/memory/process/disk/time/output/iteration budgets | Host-level DoS outside isolation |
| Incomplete input | Missing patch page treated as clean review | Completeness states; fail-closed required gates; no pass on not-evaluated checks | Undetected upstream API defects |
| Concurrent remote mutation | Branch moves between review and push | Compare expected head/base; conditional updates; read-after-write reconciliation | Remote race windows |
| Unauthorized base write | Agent pushes to main or modifies protection | No capability; protected-path and branch checks in host; separate credentials | GitHub misconfiguration |
| Self-modification of trust | Agent changes global invariants to unblock a task | Invariants outside model-controlled policy; dedicated protected change process | Maintainer-approved bad change |
| Evidence tampering | Agent edits a failed result into a pass | Append-only records; provenance and digests; independent host capture | Compromised evidence store |
| Model/provider compromise | Provider returns malicious code or false review | Treat output as untrusted; deterministic validation; provider isolation; no direct authority | Model errors and data-handling risk |
| Denial of service | Provider/API outage or rate limit | Bounded retries, backoff, local deterministic fallback where possible, explicit blocked status | Availability depends on external systems |

### 7.4 Security invariants

The following must be enforced outside the model:

1. Untrusted content cannot grant or broaden capabilities.
2. No side effect occurs without fresh host authorization.
3. Repository identity, branch, commit, operation, and path scope are checked before writes.
4. No secrets are passed to untrusted repository code.
5. Current read-only mode never executes PR-controlled code.
6. Missing/invalid trusted policy blocks policy-dependent operations.
7. Incomplete required evidence cannot yield an overall pass.
8. The agent cannot approve its own work, change its own grant, or modify global invariants through ordinary capabilities.
9. Protected base branches, rulesets, releases, and production systems are outside initial capabilities.
10. Kill-switch and revocation state are checked before new side effects.
11. Budgets are enforced by the host, not by model instruction.
12. Ambiguous remote outcomes are reconciled before retry.

## 8. Data handling and auditability

Before implementation, define for each data class: purpose, sensitivity, source, allowed readers, encryption requirement, retention period, deletion procedure, and whether it may be sent to an external model provider.

Minimum classes:
- public repository data;
- maintainer-provided task instructions;
- private repository content;
- checkpoint snapshots;
- verification output and artifacts;
- credentials/secrets;
- capability metadata;
- audit/evidence records.

Credentials must never be stored in evidence records. Private source and checkpoint contents must not be sent to a model provider unless the repository owner has explicitly configured and authorized that provider/data flow. Minimize retained output and provide a documented retention/deletion policy.

These controls may support future SOC 2 evidence, but they do not establish compliance or certification. Independent attestation and organizational controls remain separate requirements.

## 9. Phase A acceptance criteria — design review complete

Phase A is accepted as a **design-only contract baseline** for the isolated simulated coordinator prototype. The checkmarks below mean the required properties are specified clearly enough to constrain that prototype and its tests. They do **not** mean that the runtime controls, checkpoint store, evidence service, sandbox, model integration, or side-effect adapters exist or have passed operational tests.

### Capability contract
- [x] Grant fields, issuer, subject, repository identity, branch, commit, operation, path, budgets, expiry, and revocation are defined in the contract.
- [x] Unknown operations/fields and wildcard privilege expansion fail closed.
- [x] Every future side effect requires fresh host authorization at the point of use.
- [x] No agent/model-controlled grant issuance or privilege escalation is permitted.
- [x] Remote ambiguous outcomes require exact-state reconciliation; non-idempotent operations are not blindly retried.

### Lifecycle contract
- [x] States, transitions, terminal states, and invalid-transition handling are specified.
- [x] Repairs invalidate affected verification evidence and require re-review.
- [x] Iteration/resource bounds and stop conditions are mandatory.
- [x] Cancellation and revocation distinguish requested cancellation from observed termination and already-in-flight work.

### Checkpoint contract
- [x] Dirty, untracked, stashed, and concurrent maintainer work must be preserved.
- [x] Implicit cleanup/reset/stash-pop/overwrite behavior is prohibited.
- [x] Snapshot integrity and scoped recovery requirements are specified.
- [x] Any future persistent checkpoint store must define task-scoped access, encryption, retention, deletion, backup, and restoration controls before implementation. The simulated coordinator prototype has no checkpoint store and retains no workspace contents.

### Evidence contract
- [x] Status vocabulary distinguishes pass, fail, not evaluated, incomplete, timeout, cancellation, and unknown.
- [x] Evidence is bound to exact repository, policy, base, candidate, tool, and task identities.
- [x] Overall pass requires all mandatory checks to be verified on the exact candidate.
- [x] Corrections are append-only/superseding, not silent rewrites.
- [x] Secrets and unnecessary personal data are excluded.

### Threat model
- [x] Prompt injection, confused deputy, forged/replayed capability, path escape, dirty-worktree loss, malicious execution, credential exposure, supply chain, resource exhaustion, incomplete input, remote races, unauthorized writes, self-modification, evidence tampering, provider compromise, and denial of service are addressed.
- [x] Trust-base assumptions and residual risks are explicit.
- [x] A separate OS-enforced sandbox design and acceptance gate are required before any PR-controlled code execution.

### Governance
- [x] One-maintainer operation remains supported; the product does not fabricate independent human review.
- [x] Automated technical review is not represented as human approval.
- [x] No autonomous merge/release authority is included.
- [x] No GitHub settings or credentials are changed by Phase A.

## 10. Resolved design choices and deferred decisions

The following decisions constrain the **first Phase B prototype only**. They do not authorize production runtime integration or broader capabilities.

1. **Capability persistence — resolved for the prototype:** use a host-owned, opaque, non-serializable in-process grant handle. Do not serialize or persist grants, do not reconstruct them after restart, and reject stale handles. A future multi-process/distributed boundary would require a separate authenticated token protocol with audience binding, key custody/rotation, replay prevention, and durable revocation; that protocol is outside Phase B.
2. **Workspace isolation — resolved for the prototype:** the coordinator simulator does not create or mutate a workspace. For later source editing, use a disposable isolated worktree or clone and preserve all pre-existing user state. A worktree/clone is not an execution sandbox. Any execution of untrusted build scripts or PR code requires a separately reviewed OS-enforced sandbox, no secrets, explicit network policy, and resource limits.
3. **Evidence storage — resolved for the prototype:** use an in-memory sink only to test event ordering and fail-closed semantics. It is not durable, tamper-resistant, or audit evidence across process restarts. A durable append-only store requires its own design for authenticated origin, integrity, ordering/concurrency, key custody, retention, access, backup, and restore before use.
4. **Cross-platform support — deferred:** make no claim of equivalent filesystem, process, or sandbox isolation across operating systems. Define and test a supported-platform matrix before introducing workspace or execution adapters.
5. **Model data boundary — deferred:** Phase B has no model/provider integration and sends no repository content to an external model. Before any provider integration, define explicit maintainer opt-in by provider and data class, private-source minimization, secret exclusion, retention/training/residency controls, and revocation of the data-flow authorization. Model output never becomes authority.

The open work is implementation-specific: demonstrate these constraints with adversarial tests, then separately design any persistent, cross-platform, model-connected, workspace-writing, or execution-capable feature. These decisions are not permission to broaden the operation vocabulary.

## 11. Decision and next gate

**Phase A design gate:** accepted for the isolated, in-process, simulated capability coordinator described in the Phase B plan. The acceptance applies only to the contract and prototype boundary stated above; it is not a runtime-security certification or SOC 2 control assertion.

**Next gate:** verify that the Phase B plan and prototype map every capability and state transition to an enforcing host component, trusted authorization input, immutable scope, atomic budget reservation/settlement, failure/revocation behavior, evidence event, and adversarial tests. Keep the prototype unreachable from the production CLI and existing review path. Do not add a workspace, model, filesystem, process, network, GitHub, or persistence adapter as part of this gate.

No code execution, repository write capability, GitHub permission change, policy mutation, merge, or release authority is added by this document.


## 12. Reconciliation against the current implementation baseline

**Reviewed baseline:** `main` at `948f61a9e5b05f01600ce6e9997850d822f16710` (2026-12-14), after the Phase A parent mandate PR #33, SOC 2 readiness register PR #74, and ADR baseline correction PR #75 were merged. The reconciliation is against the shipped reviewer and does not treat the future-agent design documents as implemented capability.
**Review method:** source/document inspection of `src/main.rs`, `src/review.rs`, `src/lib.rs`, `src/github_app.rs`, `docs/POLICY_MODEL.md`, `docs/SECURITY_MODEL.md`, `docs/AI_THREAT_MODEL.md`, and `.github/workflows/ci.yml`. This is an architecture reconciliation, not a full security audit.

### 12.1 Verified current-state observations

- The CLI is a single-shot, bounded, deterministic, read-only PR review command. It fetches PR metadata and bounded changed-file pages, constructs a snapshot, runs deterministic review rules, and emits schema-v1 JSON by default. Trusted-base schema-v2 evaluation is a separate explicit opt-in requiring `--trust-config PATH --report-format v2`.
- The review engine has bounded file/patch handling, explicit incomplete-input limitations, and deterministic checks. Its report is not an agent task/evidence lifecycle.
- Policy provenance types validate metadata shape and reject a PR-origin label, but provenance metadata alone does not authenticate a trusted base or prove branch protection. The trusted-base loader and host adapter must establish the repository/base/policy identity before evaluation.
- The GitHub App client uses read-only repository/PR access. CI uses contents read for checkout and has no repository write permissions; checkout does not persist credentials. No write token, comment, review, commit, push, or PR mutation adapter is part of the shipped reviewer.
- The current implementation has no autonomous orchestrator, production host capability coordinator, task state machine, checkpoint store, agent workspace manager, sandbox executor, durable append-only evidence service, or branch/PR write adapter.
- The current implementation does not execute PR-controlled code and does not invoke an LLM, embedding/RAG pipeline, or persistent agent memory. This remains the required boundary until separately reviewed implementation gates are passed.
- G2 trusted-base integration and object-format support are already merged. PRs #30–#32 delivered the core trusted-policy/schema-v2 and object-format integration; follow-on hardening merged through #46–#49 and #51; diagnostics and bounded PR-file handling merged through #53–#57. PR #50 is a G3 workflow-evidence bound, #52 reconciled G2 status, and #58 records historical SHA-256 smoke evidence. These are mainline capabilities, not open draft work.
- Two controlled GitHub-App-authenticated SHA-256 trusted-mode smoke tests passed on pre-merge code checkpoints `34e7131cbea1991d47708aa3d50334803927c478` and `3034ced4f1086c33ac1c405af62ac82f9baeed5f` against the same dedicated private fixture and PR #1. They do not establish a smoke test on the reviewed `main` baseline or broad operational reliability; a current-main trusted-mode SHA-256 smoke test remains outstanding.
- The active `Protect main` ruleset (ID `28842501`) was read back on 2026-12-14. It targets only `refs/heads/main`, has no bypass actors, blocks deletion and non-fast-forward updates, requires PRs, linear history, and review-thread resolution, allows rebase only, requires strict/up-to-date checks, and has zero required approvals. The exact required checks are `Format, check, test, clippy`, `Rust 1.88 MSRV`, `CodeQL (rust)`, and `CodeQL (actions)`.
- PR #33, now merged, records the future product mandate only. PRs #64–#71, #73, and #75 update dependencies, CI, installation/security documentation, and current implementation records; they do not add agent runtime components. PR #74 merged a draft SOC 2 readiness register, which remains readiness planning only and is not an approved or operating control framework. PR #36 remains an open draft, test-only coordinator prototype on a stacked branch; none of its code is part of this reviewed `main` baseline. No production execution, repository-write, approval, merge, or release authority is granted.

### 12.2 Architecture implications

1. **Keep Phase A additive and provider-neutral.** Do not retrofit agent concepts into the existing deterministic review path or change schema-v1 compatibility as part of this design-only checkpoint.
2. **Preserve the deterministic core as the enforcement authority.** Existing review rules and input-completeness handling remain independent of model availability. Model output is advisory and cannot set check status or grant authority.
3. **Treat current provenance types as descriptive only.** Capability or evidence contracts must never interpret a valid-looking commit hash or `BaseRevision` label as authenticated trust. Trusted-base authentication remains the responsibility of the host adapter and its verified policy loader.
4. **Keep GitHub authentication read-only until the separately gated write phase.** No write token, comment, review, commit, push, or PR mutation capability is added by Phase A.
5. **Keep sandbox execution separate from source editing.** A disposable worktree/clone is a workspace isolation measure, not proof that build scripts or PR code can safely execute.
6. **Build on the verified G2 baseline without confusing it with agent capability.** The G2 trusted-base loader, schema-v2 report path, read-only App checks, and bounded collection hardening are already part of `main`. Phase A must use those verified interfaces where appropriate while keeping the current reviewer read-only; it must not add a write adapter or treat G2 provenance as a host authorization grant.

### 12.3 Contract refinements required before implementation

The following refinements are now part of the Phase A implementation contract:

- **Authorization provenance:** every grant must trace to an explicit maintainer authorization event (one maintainer is sufficient), the requested task, the exact scope presented for authorization, and the host policy decision. A model request alone is never consent. Record grant issuance and revocation as attributable events.
- **Atomic budget reservation:** concurrent operations must reserve budget through the host coordinator before execution and settle actual usage afterward. A check-then-act counter that allows parallel operations to exceed the grant is insufficient. Failed/ambiguous operations must not silently refund consumed side-effect budget.
- **TOCTOU resistance:** authorization must bind to immutable operation inputs (repository ID, branch, expected old/new commit, paths, and operation parameters). The adapter must revalidate immediately before the side effect and use conditional/compare-and-swap remote updates where supported. Filesystem writes must use safe descriptor-relative operations and deny symlink traversal. Authorization alone does not eliminate races.
- **Workspace boundary:** use a disposable isolated worktree/clone for agent edits; do not treat it as an execution sandbox. Define whether ignored files and external worktree state are copied or excluded. Never overwrite an existing user path. Snapshot any pre-existing content at a path the agent may mutate, including untracked files. If safe isolation cannot be established, block rather than mutate the maintainer's live worktree.
- **Evidence reproducibility:** record the exact command/argument identity, check definition/version, candidate diff or input digest, relevant toolchain/dependency versions, platform/environment fingerprint, and required configuration identity. Do not record secret values or raw secret-bearing environment variables. A command name and exit code alone are insufficient to reproduce a result.
- **Separate outcome from disposition:** individual check execution status, review findings, finding disposition, and task readiness are distinct dimensions. A set of checks may pass while review findings remain open. `ReadyForHandoff` means evidence is assembled for maintainer consideration; it does not mean clean, approved, safe to merge, or accepted. Any aggregate status must disclose unresolved findings and incomplete checks.
- **Evidence integrity:** append-only behavior must be enforced by the storage boundary, not merely by application convention. Before claiming tamper resistance, define authenticated record creation, ordering, concurrency, key custody/rotation if signatures are used, and protected retention. A plain local JSONL file or digest chain alone is not a trusted audit log.
- **Network separation:** distinguish model-provider egress, GitHub API egress, dependency-fetch egress, and sandbox egress. Each has separate data exposure, destination allowlist, credential, and authorization rules. Disabling sandbox network must not be confused with disabling an explicitly configured model-provider connection; private source still requires an explicit provider/data-flow authorization.
- **Fail-closed remote reconciliation:** after a timeout or lost response for a push/PR mutation, read remote state and compare exact expected values before retrying. Do not infer failure from a missing response or repeat a non-idempotent operation blindly.

### 12.4 Phase A gate clarification

Phase A is a design-complete gate, not a runtime-security certification. Before Phase A is marked complete, the implementation plan must map every capability and state transition to:
- the enforcing host component;
- the authorization input and trusted source;
- the operation's immutable scope;
- the budget reservation and settlement behavior;
- the failure/revocation behavior;
- the evidence record emitted;
- adversarial tests for denial, race, replay, stale state, and ambiguous outcome.

No capability is considered implemented merely because its schema or Rust type exists. Each later phase must demonstrate enforcement through negative tests, not only successful-path tests.
