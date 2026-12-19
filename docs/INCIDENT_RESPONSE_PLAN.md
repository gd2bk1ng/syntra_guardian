# Incident Response Plan

**Status:** DRAFT — PROPOSED FOR MANAGEMENT REVIEW; NOT APPROVED OR YET OPERATIONAL
**Last updated:** 2026-12-18
**System:** Syntra Guardian repository, local CLI, GitHub App integration, development/release workflow, and any future Guardian-operated service explicitly brought into scope.

This document is a proposed procedure for handling suspected or confirmed security incidents. It is not evidence that an incident-response capability is staffed, that alerts are continuously monitored, that a tabletop has been performed, or that notification duties have been legally assessed. It must be approved, assigned, tested, and supported by retained evidence before the corresponding SOC 2 readiness gaps can be closed.

## 1. Operating context and limits

The currently shipped Guardian product is a local, bounded, read-only GitHub pull-request reviewer. It is not a hosted review service and there is no staffed 24/7 incident-response function or on-call rotation. The repository maintainer is the current interim decision-maker, but a single maintainer cannot provide independent oversight or separation of duties.

This plan covers the repository, source and release artifacts, dependencies, GitHub Actions/workflows, GitHub App credentials and installation, local development systems, review reports, and any sensitive information encountered while reviewing repositories. A future hosted service, agent, model, retrieval system, persistent memory, execution adapter, or write capability requires a new scope and threat assessment before it is operated.

The approved internal vulnerability response targets are in [SECURITY_RESPONSE_POLICY.md](SECURITY_RESPONSE_POLICY.md). They are planning objectives, not a contractual SLA or a 24/7 guarantee. The exception restrictions in [SECURITY_EXCEPTION_PROCESS.md](SECURITY_EXCEPTION_PROCESS.md) remain binding: no exception for active exploitation, confirmed credential/private-key exposure, or Critical severity; High-severity exceptions require independent review, which the current single-maintainer arrangement cannot provide.

## 2. What activates this plan

Start incident triage when credible evidence indicates actual or suspected:

- exposure, theft, misuse, or unauthorized access involving a GitHub App private key, installation token, GitHub credential, signing key, or other privileged secret;
- compromise of a GitHub account, repository, branch protection/ruleset, Actions workflow, release artifact, build environment, dependency, or update/distribution path;
- unauthorized source, workflow, policy, release, or repository-setting changes;
- unauthorized disclosure, alteration, destruction, or loss of confidential information, source snapshots, reports, or operational evidence;
- compromise or suspected compromise of a developer machine used to access Guardian or its credentials;
- a security weakness that is actively exploited or plausibly exposes Guardian users, maintainers, repositories, or downstream consumers.

A vulnerability report is not automatically a confirmed incident. Record the report, assess whether the event meets the incident criteria, and retain the reason for the classification. Do not delay containment where active exploitation or credential exposure is credible.

## 3. Roles and authority

The following are roles to be assigned by management; this plan does not assign people by implication.

| Role | Responsibility | Current assignment |
|---|---|---|
| Management / system owner | Approve scope, resources, external notifications, risk decisions, and this plan | NOT ASSIGNED |
| Incident commander | Own incident coordination, severity, priorities, status, and closure recommendation | NOT FORMALLY ASSIGNED; repository maintainer is interim decision-maker |
| Technical lead | Investigate affected commits, systems, credentials, workflows, dependencies, and recovery | NOT FORMALLY ASSIGNED |
| Evidence custodian | Preserve, hash, restrict, and track incident evidence and access | NOT ASSIGNED |
| Communications / privacy / legal liaison | Coordinate reporter, affected-party, platform, insurer, regulator, and legal communications as applicable | NOT ASSIGNED |
| Independent security reviewer | Review material decisions and fixes where independence is required | NOT AVAILABLE |

In the current single-maintainer arrangement, one person may temporarily perform multiple operational tasks, but this is a control limitation, not independent review. A High-severity exception must not be accepted without an independent security reviewer. Where a required independent reviewer or decision-maker is unavailable, preserve evidence, contain risk, suspend the affected optional capability where safe, and seek appropriate external assistance rather than silently waiving the requirement.

No agent, model, workflow, repository-controlled instruction, or automated alert disposition may declare an incident closed, approve a risk exception, or authorize consequential changes.

## 4. Severity and escalation

Use the severity definitions and response targets in [SECURITY_RESPONSE_POLICY.md](SECURITY_RESPONSE_POLICY.md). Record the rationale, uncertainty, affected assets, exploitability, and known impact. Severity may be revised only with a written reason.

- **Critical / active exploitation / confirmed credential exposure:** initiate immediate safe containment. Do not wait for a complete investigation or a response-target acknowledgement window.
- **High:** prioritize containment and investigation; identify independent review needs before risk acceptance.
- **Medium / Low:** track to the approved internal acknowledgement, triage, mitigation, and remediation targets, with documented monitoring and compensating controls where appropriate.

If the target cannot be met, record the reason, current exposure, interim controls, accountable decision-maker, and revised target. Do not reset clocks or reduce severity solely to avoid a missed target.

## 5. Response procedure

### 5.1 Receive and record

1. Accept reports through the private reporting channel, security alerts, RustSec/upstream notices, CI/CodeQL/Dependabot, or direct maintainer notification.
2. Preserve the received timestamp (UTC), source, affected repository and revision, report or alert reference, and reporter contact route where provided.
3. Create or update a record in the private incident register. Assign a stable identifier such as `INC-YYYY-NNN`.
4. Do not put tokens, private keys, passwords, raw exploit payloads, unnecessary personal data, or confidential third-party material in public issues, source control, CI logs, or the public report.
5. Acknowledge the reporter according to the approved internal response targets when a safe contact route exists.

### 5.2 Triage and scope

Establish, to the extent safely possible:

- what happened or may have happened, when it began, when it was detected, and whether it is ongoing;
- affected repositories, branches, commits, workflows, artifacts, machines, credentials, dependencies, reports, and people;
- confidentiality, integrity, and availability impact, including possible downstream impact;
- whether privileged access, signing, publication, write actions, or customer/user data were involved;
- the likely attack path, prerequisites, evidence quality, and uncertainty;
- the severity and immediate containment options.

Keep observed facts separate from hypotheses. Do not run untrusted pull-request code or attacker-supplied samples on a machine holding Guardian credentials.

### 5.3 Preserve evidence

Before destructive remediation, where doing so does not increase active harm:

- record exact repository, commit, PR, workflow-run, alert, and artifact identifiers;
- preserve relevant GitHub audit/Actions/CodeQL/Dependabot records where available;
- export relevant logs or configuration read-backs through approved owner-controlled mechanisms;
- record collection time, collector, source, access classification, and SHA-256 digest where practical;
- restrict evidence access to the smallest authorized set and maintain an access/change log;
- retain an untouched copy of original evidence and analyze a working copy.

Do not collect more repository content, personal information, or secrets than necessary. Do not copy secret values into the incident register. The project has not yet approved a retention schedule or a controlled evidence repository; this is a readiness gap. Until approved, preserve potentially relevant evidence under restricted access and do not silently delete or alter it.

### 5.4 Contain

Select the narrowest safe containment action that limits ongoing impact. Record who authorized it, when it was applied, expected side effects, and how it will be verified.

Examples, depending on confirmed scope:

- **GitHub App private-key exposure:** treat the key as compromised; use GitHub's supported App-key controls to revoke the exposed key, create a replacement, store it in protected local storage, and verify permissions and repository scope before resuming use. Never paste key material into chat, logs, tickets, or environment-variable values.
- **Installation-token exposure:** stop using the affected token, revoke or invalidate access through supported controls where available, rotate the originating credential if compromise is suspected, and inspect relevant access records.
- **GitHub account or repository compromise:** use GitHub account/repository security controls to remove unauthorized access, revoke sessions or credentials as appropriate, restore intended ruleset/settings, and inspect audit history.
- **Workflow or release compromise:** pause the affected workflow or release path when safe, remove unnecessary write permissions, prevent further publication, preserve run logs/artifacts, and verify the last known-good artifact.
- **Dependency compromise:** identify affected lockfile and release versions, block or remove the affected dependency path where safe, and prepare a reviewed update or mitigation with regression tests.
- **Developer-machine compromise:** isolate the affected machine from sensitive access, preserve relevant evidence, rotate credentials from a known-good environment, and do not restore development access until the machine is rebuilt or independently cleared under an approved procedure.
- **Suspected data disclosure:** restrict further access, preserve relevant access evidence, identify data types and recipients, and escalate promptly for legal/privacy assessment before making notification decisions.

Do not delete branches, logs, artifacts, or accounts merely to make evidence disappear. Do not restore a compromised credential or workflow solely because a build passes.

### 5.5 Eradicate and recover

1. Identify and remove the root cause; use an isolated branch and narrow change.
2. Verify the fix against the exact affected commit/version and add regression tests where appropriate.
3. Run the applicable locked formatting, check, test, Clippy, MSRV, CodeQL, license, and security checks.
4. Re-read relevant repository/App permissions and settings after changes.
5. Rotate or revoke compromised credentials and confirm the old credential is no longer accepted, using a safe supported check.
6. Restore from a known-good source or backup only after scope and integrity are understood. The project currently lacks an approved backup/recovery plan and restoration test; do not assume a Git remote alone is a complete backup.
7. Re-enable an affected integration only after the incident commander records the recovery evidence and the required reviewer/management approvals are available.

### 5.6 Communications and notifications

Use a private channel for security details. Public issues and release notes must not include exploitable detail, credentials, private keys, private repository content, or unnecessary personal information.

The communications/privacy/legal liaison (not yet assigned) should coordinate with management to determine, with qualified legal/privacy advice as appropriate:

- whether a reporter, affected user, repository owner, downstream consumer, platform, insurer, regulator, or other party needs to be notified;
- the applicable contractual, statutory, regulatory, and coordinated-disclosure obligations and deadlines;
- what is known, what remains uncertain, mitigation already applied, and the next update point.

Do not invent notification deadlines or make legal conclusions in the absence of a scoped assessment. Record the decision, decision-maker, rationale, recipient, approved content, date, and delivery evidence in the restricted incident record.

### 5.7 Close and learn

Close an incident only when:

- the scope and impact have been assessed to a documented level of confidence;
- containment and eradication are evidenced;
- recovery has been verified, or an explicit management decision records why recovery is not applicable;
- credential rotation/revocation and alert disposition have been checked where relevant;
- required notifications and reporter updates have been completed or documented as not applicable with rationale;
- residual risk, follow-up owners, target dates, and exceptions are recorded;
- the incident commander and required independent reviewer have completed the closure review.

Complete a post-incident review covering root cause, detection, containment delay, evidence quality, control failures, customer/downstream impact, and corrective actions. Preserve the review and action evidence under the approved retention and access controls once those are established.

## 6. Private incident-register fields

The local owner-only register is an index, not a vault for secret material. Each incident record should include:

- stable incident ID; received, detected, contained, recovered, and closed timestamps (UTC);
- source/report reference and affected repository, commit, component, version, artifact, or environment;
- observed facts, hypotheses, scope, severity, confidence, and impact assessment;
- containment/recovery decisions, authorizer, timestamps, and verification evidence;
- credential rotation/revocation references without secret values;
- evidence references and hashes, access classification, custodian, and access history;
- communications/notification decisions and delivery references;
- accountable owner, independent reviewer where required, residual risk, follow-up actions, due dates, and closure rationale.

Store sensitive evidence separately with least privilege. Do not put tokens, private keys, passwords, raw secrets, or exploit instructions in this index. An empty register is not evidence that no incidents occurred.

## 7. Proposed tabletop exercise — not yet performed

**Exercise format:** one facilitated tabletop with two independent scenario tracks, or two separate sessions. Both tracks must be completed and evidenced to satisfy the draft INC-02 objective. No real credential, production change, malicious dependency, or destructive action is used.

**Participants:** management/system owner, incident commander, technical lead, evidence custodian, communications/privacy/legal liaison, and an independent observer. These roles must be assigned before the exercise; one person acting in several roles does not demonstrate segregation of duties.

### Scenario A — suspected GitHub App private-key exposure

A maintainer receives a credible notice that a GitHub App private key may have been exposed in an artifact or local log. No real key or secret is used during the exercise.

Expected decisions and actions:

1. identify activation and severity; open a restricted incident record;
2. preserve relevant commit, artifact, workflow, and alert evidence without copying key material;
3. decide who revokes the old key, creates and protects a replacement, and verifies the old key is unusable;
4. assess installation/repository scope and whether downstream users or other parties may be affected;
5. document notification decisions and legal/privacy escalation where obligations are uncertain;
6. verify recovery with required checks and record the closure decision.

### Scenario B — compromised dependency or GitHub Actions workflow

A credible upstream notice or workflow alert indicates that a pinned third-party Action or Rust dependency used by Guardian may be compromised. The exercise injects a hypothetical suspicious workflow change or dependency version; no malicious code is run and no production credential is used.

Expected decisions and actions:

1. identify affected workflow files, action commit pins, dependency name/version, lockfile entries, source commit, artifacts, and any affected release or user scope;
2. determine whether a workflow must be paused and whether the workflow token or other permissions should be reduced or revoked;
3. preserve the workflow run, commit, lockfile, advisory, dependency metadata, and artifact evidence before cleanup;
4. decide whether the affected dependency/action can be disabled, removed, or replaced with a verified upstream revision; document any temporary service limitation;
5. inspect whether secrets, tokens, write permissions, build artifacts, or downstream repositories could have been accessed or altered;
6. rotate affected credentials if exposure is plausible, verify release integrity, and ensure no untrusted workflow executes with privileged credentials;
7. validate remediation on a reviewed isolated change with locked tests, MSRV, CodeQL, RustSec, license policy, and any relevant installation/release lifecycle checks;
8. determine reporter, downstream-consumer, platform, and legal/privacy notification decisions and record evidence.

### Exercise evidence and completion criteria

For each scenario, record the exercise date, participants and roles, injects, activation/severity decision, elapsed time, evidence preserved, containment/recovery decisions, communications decisions, missed steps, corrective actions, owners, due dates, and re-test results.

The facilitator must verify that both Scenario A and Scenario B were actually walked through. A plan that merely lists the scenarios is not exercise evidence. Do not mark INC-02 complete until both tracks are conducted, the findings are recorded, and corrective actions are assigned and reviewed.

## 8. Approval and operationalization checklist

This plan remains draft until management has:

- [ ] approved scope and the plan's effective date;
- [ ] assigned named incident commander, technical lead, evidence custodian, communications/privacy/legal liaison, and backup decision-maker;
- [ ] identified an independent reviewer and documented how independence will be maintained;
- [ ] established private intake, escalation, and emergency contact paths;
- [ ] approved evidence access, retention, backup, and secure-disposal requirements;
- [ ] confirmed applicable notification obligations with qualified advice;
- [ ] established an incident and vulnerability register workflow, review cadence, and closure approval;
- [ ] conducted the tabletop, documented results, assigned corrective actions, and re-tested gaps.

Until these steps are completed and operation is evidenced, the incident-response control remains **GAP / NOT OPERATING** for readiness reporting.
