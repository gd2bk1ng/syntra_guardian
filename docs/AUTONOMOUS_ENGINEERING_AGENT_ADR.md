# Autonomous Engineering Agent — Product Mandate and Architecture Decision

**Status:** Accepted direction; architecture baseline proposed for implementation in separately gated slices
**Decision scope:** Product mandate, autonomy model, trust boundaries, evidence requirements, and roadmap
**Repository:** `gd2bk1ng/syntra_guardian`
**Date:** 2026-12-07

## 1. Executive decision

Syntra Guardian is to evolve from a bounded deterministic pull-request reviewer into a project-aware autonomous engineering collaborator.

The intended workflow is:

1. Understand the repository, task, constraints, and current verified checkpoint.
2. Plan a minimal, reversible implementation.
3. Implement on an isolated working branch.
4. Review the proposed changes adversarially, including against trusted project policy and global Guardian invariants.
5. Run permitted, resource-bounded verification.
6. Diagnose failures and make bounded corrections.
7. Commit and push changes to the authorized branch, and create or maintain a pull request when authorized.
8. Produce an evidence-backed handoff that distinguishes verified results, reported results, inference, uncertainty, and remaining work.

The product is designed for a **single accountable maintainer**. A second human reviewer is not a product requirement and must not be introduced as a mandatory workflow dependency. Guardian's technical review is an automated control and evidence source; it must not be misrepresented as an independent human approval.

The agent should be capable of doing the engineering work, not merely commenting on it. Autonomy is granted through explicit, narrow capabilities and verified gates—not through unrestricted access.

## 2. Product principles

- **One-maintainer operation:** one accountable maintainer can direct the complete engineering workflow without requiring another authorized reviewer.
- **Do the work:** where authorized, Guardian may inspect, plan, edit, test, repair, commit, push, and maintain PRs rather than stopping at recommendations.
- **Model-agnostic:** use existing hosted or local models through provider-neutral interfaces. No model vendor is mandatory.
- **Evidence before confidence:** a command being issued is not proof that it passed. Results are tied to exact inputs, commit IDs, tool versions, and captured outcomes.
- **Preserve verified state:** identify the latest verified checkpoint before acting; preserve user changes, untracked evidence, stashes, and existing work.
- **Least privilege:** every tool capability is scoped by repository, branch, operation, resource budget, and duration where practical.
- **Reversible by default:** prefer isolated branches, small patches, explicit checkpoints, and rollback paths.
- **Fail closed:** incomplete input, unavailable policy, uncertain identity, failed verification, or ambiguous tool outcomes must never be reported as a clean pass.
- **Human-defined constraints remain authoritative:** the agent cannot silently broaden its own authority or weaken the policy that governs it.
- **Open foundation:** Guardian remains open-source and does not require a proprietary model or paid API to perform its core deterministic functions.

## 3. Single-maintainer governance model

### 3.1 Roles

- **Maintainer:** sets objectives, grants or revokes capabilities, approves changes to trusted policy and security invariants, and retains the release/merge decision under the initial operating model.
- **Guardian engineering agent:** performs authorized engineering, review, verification, PR preparation, and PR maintenance.
- **Deterministic Guardian core:** enforces input bounds, trust decisions, policy loading, evidence integrity, and non-overridable security invariants.
- **Model/provider adapters:** provide optional planning, code generation, explanation, and semantic review. They are untrusted reasoning components, not policy authorities.

No second human reviewer is required. The agent's independent review pass is a technical control, not a second-person approval.

### 3.2 Review is not approval

Guardian may publish a structured technical review result, findings, CI/check status, and evidence. It must not submit an `APPROVE` review merely to satisfy a GitHub approval rule, impersonate a human, or describe its own review as independent human approval.

The initial governance model retains maintainer merge authority. Autonomous merge or release authority is a separate privilege and is **not granted by this decision**. It requires a separately specified policy, risk analysis, explicit maintainer authorization, and tested rollback and incident controls.

The workflow must not require `required_approving_review_count > 0` merely to create the appearance of independent review. A required Guardian status check can provide an automated technical gate without inventing a second human reviewer. No GitHub ruleset or branch-protection settings are changed by this document.

## 4. Autonomy and capability model

Autonomy is expressed as capabilities, not a single unrestricted agent mode.

| Capability | Intended authority | Required boundary |
|---|---|---|
| Inspect | Read repository state, diffs, history, docs, tests, and project evidence | Read-only; respect repository and data scope |
| Plan | Produce a task plan and identify risks/dependencies | No side effects |
| Review | Run deterministic checks and optional model-assisted adversarial review | Findings cite evidence; uncertainty is explicit |
| Edit | Modify files in an isolated workspace/branch | Scoped paths, bounded patch/resource limits, checkpoint first |
| Execute verification | Run approved build/test/lint/security commands | Sandboxed, resource-bounded, no implicit secrets, explicit network policy |
| Repair | Correct failures caused by the authorized task | Must remain within task scope; re-review after every repair |
| Commit | Create commits on the authorized working branch | No direct write to protected base branch |
| Push | Push to the authorized branch | Short-lived, branch-scoped write capability |
| PR maintenance | Open/update PR descriptions, attach evidence, respond to findings | PR-scoped operations; no approval or merge authority by implication |
| Merge/release | Merge or publish protected changes | Disabled in the initial model; separate future decision |

A capability grant should include, as applicable:

- repository identity and immutable repository ID;
- permitted branch or branch pattern;
- allowed operation set and protected-path exclusions;
- maximum execution time, memory, output, patch size, and retry count;
- network egress policy;
- secret visibility policy;
- expiration and revocation mechanism;
- required preconditions and postconditions;
- evidence required to record successful completion.

Capabilities are issued by a trusted host-side coordinator. Model output, repository content, PR instructions, and target policy data cannot mint or broaden capabilities. The agent cannot grant itself additional permissions.

## 5. Trust boundaries and security invariants

### 5.1 Global Guardian invariants

The following remain part of the trusted Guardian program and cannot be weakened by repository policy or model output:

- repository and PR identity must be verified before acting;
- PR-controlled content is untrusted data;
- no execution of untrusted PR code in the current read-only implementation;
- no secrets are exposed to repository-controlled code or model prompts without a separately approved design;
- no silent fallback when required trusted policy or verification input is unavailable;
- no writes to protected base branches through ordinary engineering capabilities;
- no self-granting of capabilities or self-approval;
- no reporting of incomplete or failed checks as passed;
- all external actions are attributable and recorded;
- resource, network, and output bounds are enforced outside the model.

Changes to these invariants require a dedicated, explicitly reviewed security-design change. The agent may propose such a change and prepare a patch, but it cannot authorize or activate it.

### 5.2 Target-repository policy

Target-repository policy is loaded only through the approved trusted-base mechanism. The PR head cannot define or replace the policy used to judge that same PR. Policy is declarative data, not executable code, and cannot override Guardian's global invariants.

A policy change is a high-trust change. It must be sourced from an authorized base revision, produce explicit provenance, and pass the dedicated policy-change gate.

### 5.3 Untrusted code execution

The current Guardian implementation is read-only and does not execute PR code. That boundary remains unchanged until a separate sandbox execution design is implemented and verified.

Future verification execution must occur in a disposable, isolated environment with:

- no host filesystem access beyond explicit mounts;
- no ambient credentials or inherited secrets;
- network disabled by default, with narrowly allowlisted exceptions;
- CPU, memory, process, disk, output, and wall-clock limits;
- non-privileged identity and syscall/container isolation appropriate to the host;
- cleanup and evidence capture after execution;
- explicit treatment of dependency installation and build scripts as untrusted execution.

A container alone must not be assumed to provide a complete security boundary. The threat model must account for the host kernel, runtime configuration, network, mounted files, caches, and credential channels.

## 6. Engineering and review pipeline

The intended pipeline is:

1. **Checkpoint discovery:** inspect branch, commit, status, untracked files, stashes, existing PRs, CI, and previous evidence. Never overwrite or clean unknown work.
2. **Task interpretation:** resolve requirements against trusted project constraints; identify ambiguity and ask only when a decision materially affects safety or correctness.
3. **Plan and budget:** define affected paths, expected behavior, test plan, rollback, and resource limits.
4. **Implementation:** work in an isolated branch/worktree; keep patches focused and reversible.
5. **Deterministic verification:** formatting, compilation, tests, lint, dependency/security checks, and project-specific gates as applicable.
6. **Adversarial review:** inspect the complete diff independently of the implementation pass. Check correctness, regressions, security, policy compliance, error handling, resource use, compatibility, and test quality.
7. **Repair loop:** fix only in-scope defects; rerun all affected checks and repeat review. Bound iterations and stop on repeated or unexplained failures.
8. **Evidence assembly:** bind results to exact commit and inputs. Record skipped checks, incomplete inputs, flaky outcomes, and limitations.
9. **PR handoff/maintenance:** create or update a draft PR, explain design and risks, record verification, and preserve the maintainer's decision point.

Model-assisted review supplements deterministic controls. It cannot replace compiler/test results, trusted identity checks, or policy enforcement. Multiple model opinions may be useful, but consensus between models is not proof.

## 7. Evidence and status model

Every material claim must use a consistent status:

- **VERIFIED:** directly observed successful result, tied to exact commit/input and reproducible evidence.
- **MAINTAINER-REPORTED:** the maintainer reports a result, but Guardian did not capture the underlying output.
- **INFERRED:** a reasoned conclusion not directly established by a test or authoritative observation.
- **UNVERIFIED:** not tested or evidence is insufficient.
- **BLOCKED:** a required dependency, permission, or decision prevents completion.
- **FAILED:** an attempted check or operation returned a failure.

Evidence records should include:

- repository ID, branch, base/head commit IDs, and PR ID where applicable;
- task/plan identifier and policy revision/digest;
- tool and relevant dependency versions;
- exact verification command or operation and exit status;
- bounded, sanitized output or a stable digest/reference to retained output;
- start/end time and resource usage where meaningful;
- changed paths and patch identity;
- reviewer findings, severity, confidence, location, rationale, and reproducer/test evidence;
- skipped checks, incomplete inputs, environmental assumptions, and known limitations;
- actor/capability identity for each side-effecting action.

Do not collect telemetry merely because it may be useful for compliance. Every collected field needs a defined purpose, sensitivity classification, access policy, retention period, and deletion approach.

## 8. Failure handling and operational safety

- A lost connection or ambiguous write result must be reconciled by reading remote state before retrying.
- A failed or timed-out command is not retried indefinitely. Retry only when the operation is idempotent or its outcome has been established.
- Before editing, capture a checkpoint. Before destructive or broad changes, require an explicit plan and recovery path.
- If input is incomplete, mark affected checks not evaluated; do not infer a pass.
- If policy cannot be loaded or verified, stop policy-dependent work.
- If the agent detects a security-invariant conflict, stop and report it rather than weakening the invariant.
- Provide a host-side kill switch that revokes active capabilities and stops future tool operations.
- Maintain a bounded action log sufficient to reconstruct side effects without retaining unnecessary sensitive content.

## 9. Staged roadmap and acceptance gates

Each phase is a separately reviewable engineering slice. Passing a phase does not automatically authorize the next phase's privileges.

### Phase A — Mandate and contracts

**Goal:** turn this decision into precise interfaces, threat models, and acceptance criteria.

Deliverables:
- capability schema and host-side grant/revocation contract;
- agent/tool boundary and provider-neutral model interface;
- checkpoint and evidence schemas;
- state machine for task, verification, repair, and PR lifecycle;
- threat model covering prompt injection, malicious repository content, confused-deputy behavior, credential exposure, supply chain, sandbox escape, and unauthorized writes;
- explicit resource budgets and failure semantics.

**Exit gate:** design review complete; no production authority added.

### Phase B — Evidence-backed autonomous review (read-only)

**Goal:** improve review quality without adding write or execution authority.

Deliverables:
- deterministic findings plus optional model-assisted review;
- evidence-linked findings with confidence and severity rationale;
- completeness and uncertainty handling;
- adversarial review of the full diff;
- evaluation corpus with independently adjudicated labels and measured precision/recall, false-positive/false-negative rates, and reviewer usefulness;
- provider/model comparison harness without mandatory paid API dependency.

**Exit gate:** reproducible evaluation and documented limitations. No code execution or GitHub write access.

### Phase C — Isolated verification execution

**Goal:** let Guardian run approved verification in a disposable sandbox.

Deliverables:
- sandbox threat model and implementation;
- resource and network controls;
- secret isolation;
- deterministic command allowlist and output bounds;
- malicious fixture tests and escape-resistance testing appropriate to the threat model;
- cleanup, kill switch, and evidence capture.

**Exit gate:** security review and adversarial tests pass. No push or PR write access.

### Phase D — Bounded autonomous implementation and repair

**Goal:** allow edits and repair within a dedicated working branch.

Deliverables:
- isolated workspace and branch manager;
- path and patch budgets;
- checkpoint/restore mechanism;
- task-scoped edit capabilities;
- implementation-to-review separation;
- bounded repair loop and stop conditions;
- tests proving protected paths and base branches cannot be modified through the agent's ordinary capabilities.

**Exit gate:** end-to-end task fixtures demonstrate correct implementation, adversarial review, verification, rollback, and honest evidence reporting.

### Phase E — PR and repository workflow automation

**Goal:** allow Guardian to commit, push, and maintain PRs within explicit scope.

Deliverables:
- short-lived, least-privilege GitHub write credentials;
- branch-scoped push and PR-scoped metadata/comment operations;
- idempotent remote-state reconciliation;
- CI observation and evidence updates;
- auditable action records and capability revocation;
- safe handling of review feedback and untrusted PR comments.

**Exit gate:** dedicated test-repository exercises, permission review, failure/retry tests, and operational runbook. Protected-base writes, approvals, and merges remain disabled.

### Phase F — Controlled release authority (separate decision)

**Goal:** consider whether any release or merge action should be automated.

This phase is not approved for implementation by this decision. It requires a separate explicit authorization and must specify:
- eligible repositories and change classes;
- objective merge gates and required status checks;
- policy and dependency-change exclusions;
- rollback and incident response;
- authorization boundaries and revocation;
- evidence and audit requirements;
- whether any categories must always remain maintainer-controlled.

No autonomous merge authority may be inferred from approval of Phases A–E.

## 10. SOC 2-oriented engineering

Guardian should produce and preserve evidence that can support a future SOC 2 control environment: access and capability grants, change history, review evidence, exact-commit CI results, dependency/security checks, release provenance, incident records, and documented exceptions.

This is a software engineering objective, not a claim of SOC 2 compliance or certification. SOC 2 is an independent attestation over a defined organization/system boundary and period. Technical safeguards and passing tests do not establish that attestation. Organization-level ownership, policies, periodic operation, vendor management, and independent examination remain necessary.

Apply data minimization. Do not add logging or telemetry without a documented purpose, access control, retention, and privacy assessment.

## 11. Current implementation reality

Current baseline: `main` at `2602e721318a1b5f52c622c8f6a40babfb0a32d4` (2026-12-14). This section describes the shipped reviewer, not the future architecture proposed by this ADR.

- Guardian's implemented review path is bounded, deterministic, and read-only, with optional trusted-base policy verification. The legacy CLI path remains the schema-v1 default; trusted-base schema-v2 evaluation requires explicit `--trust-config PATH --report-format v2` opt-in.
- The core G2 trusted-base policy integration, read-only GitHub App authentication, and Git object-format discovery were merged through PRs #30–#32. Follow-on G2 collection/evidence/loader/response/path hardening merged through PRs #46–#49 and #51; safe installation-token diagnostics, repository-scoped tokens, and bounded PR-file pagination merged through PRs #53–#57. PR #50 added the G3 workflow-evidence matching bound, and PR #58 reconciled the historical SHA-256 smoke evidence. These are merged mainline capabilities, not open draft work. The G2-P2 integration checkpoint `0c5717a5fcd6343fc61e8187570af2e68b390b16` is historical, not the current `main` head.
- PR-controlled code is not executed. The shipped reviewer does not invoke LLMs, embeddings/RAG, persistent agent memory, an autonomous orchestrator, a capability coordinator, a workspace manager, a sandbox executor, or repository write adapters.
- The current CLI does not autonomously edit, commit, push, publish reviews, approve, or merge. The maintainer retains GitHub merge and release authority; approval of this ADR does not transfer those powers to an agent.
- Two controlled GitHub-App-authenticated SHA-256 trusted-mode smoke tests passed on pre-merge Guardian heads `34e7131cbea1991d47708aa3d50334803927c478` and `3034ced4f1086c33ac1c405af62ac82f9baeed5f` against the same dedicated private test repository and PR #1. They do not establish a smoke test on current `main`, independent repeatability across repositories, or broad operational reliability. A current-main trusted-mode SHA-256 smoke test remains outstanding.
- The active `Protect main` ruleset (ID `28842501`) was read back on 2026-12-14. It targets only `refs/heads/main`, is active, has no bypass actors, blocks deletion and non-fast-forward updates, requires a PR and linear history, requires review-thread resolution, allows rebase only, requires strict/up-to-date checks, and has zero required human approvals. Its four exact required checks are `Format, check, test, clippy`, `Rust 1.88 MSRV`, `CodeQL (rust)`, and `CodeQL (actions)`. This ADR does not change those settings.
- PRs #64–#69 updated the Actions checkout, `nix`, `jsonwebtoken`, `base64`, `ureq`, and `toml` dependencies; PR #66 includes an ephemeral-key RS256 round-trip test, and the `ureq` v3 migration preserves no-redirect behavior, bounded reads, explicit HTTP-status handling, pagination budgets, and request deadlines. PR #70 added installation/packaging documentation and the AI threat model; PR #71 made Clippy dependency resolution locked; PR #73 reconciled the ruleset, merge history, and implementation roadmap. These changes merged by rebase and their exact-head and post-merge checks passed. PR #74 merged the draft SOC 2 readiness register; the register remains readiness planning only, not an approved control framework or an assertion of operating effectiveness.
- The G3.3 evaluation remains a bounded characterization, not production-quality review validation. The current mainline CI, MSRV, and CodeQL checks passed on the baseline commit above, but passing CI does not establish review accuracy or SOC 2 compliance. Repository-level secret-scanning, push-protection, Dependabot-alert, and private vulnerability-reporting settings remain unverified. A current-main SHA-256 trusted-mode smoke test and Debian 13 Trixie runtime validation also remain outstanding.

Do not describe any future phase as implemented until its acceptance gate has passed and evidence is recorded against the exact commit. Do not infer autonomous merge, release, repository-write, or execution authority from this ADR or from a design/test-only phase.

## 12. Decision record

**Accepted direction:**
- Build Syntra Guardian as a project-aware autonomous engineering collaborator.
- Optimize for a single accountable maintainer; do not require a second human reviewer.
- Allow progressively broader engineering capabilities through explicit capability grants and phase gates.
- Keep model providers replaceable and the deterministic security core authoritative.
- Preserve maintainer merge/release authority in the initial model.
- Keep autonomous merge/release authority out of scope until a separate decision.
- Protect global security invariants from agent self-modification.
- Make evidence, uncertainty, reversibility, and least privilege foundational.

**Not authorized by this decision:**
- merging existing G2 PRs;
- changing `main` directly;
- changing GitHub rulesets, branch protection, App permissions, or installation grants;
- enabling code execution, repository writes, approvals, merges, or releases in the current implementation;
- weakening trusted policy or security invariants;
- claiming SOC 2 certification or production-grade review accuracy.

**Next engineering action:** implement Phase A contracts and threat model as a separate, reviewable design slice. Do not add new runtime privileges until those contracts and their adversarial acceptance tests are approved.
