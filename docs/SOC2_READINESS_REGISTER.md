# SOC 2 Readiness — Operating Control Register (Draft)

**Status:** DRAFT — internal readiness planning only. This document is not a SOC 2 report, audit opinion, certification, legal opinion, or assertion that any control has operated effectively over an examination period.

**System:** Syntra Guardian project and any future service or distribution operation that management elects to include in a SOC examination. The in-scope entity, system boundary, service commitments, locations, personnel, data, and subservice organizations have not yet been formally approved.

**Last reconciled:** 2026-12-19 (PRs #91–#94 merged: draft incident-response plan and tabletop scenarios; report-blind real-PR evaluation protocol; bounded live API observations; and current-main branch inventory. Also records the private preliminary source/workflow SPDX snapshot and its explicit release limitations). Evidence references must be refreshed when the relevant configuration or implementation changes.

## 1. Purpose and scope decision

This register separates repository and software-engineering evidence from organization-level operating controls. A passing build, GitHub ruleset, CodeQL run, or dependency inventory is evidence for a narrow technical activity; it does not establish that the organization's controls are suitably designed or operated consistently over time.

Before mapping this register to formal criteria, management must define the entity and system to be examined. The current shipped Guardian product is a local, bounded, read-only CLI that calls GitHub APIs when explicitly invoked. It is not currently a hosted review service and does not contain an LLM, RAG service, agent runtime, or persistent agent memory. A future hosted service, managed review operation, SaaS dashboard, agent, or data-processing feature would change the system boundary and risk assessment. The GitHub repository, GitHub Actions, GitHub App, dependency ecosystem, developer machines, credential handling, release/distribution process, and any third-party service relied upon must be considered when deciding what belongs in scope.

The AICPA describes SOC as a suite of CPA assurance offerings concerning system-level controls at service organizations and entity-level controls at other organizations. Its published 2017 Trust Services Criteria resource has revised points of focus from 2022 and covers Security, Availability, Processing Integrity, Confidentiality, and Privacy. The AICPA's SOC resources page also lists a **proposed 2027** Trust Services Criteria and Description Criteria exposure draft dated November 16, 2026. Therefore, this draft intentionally does not hard-code official criterion numbers or claim that a particular criteria version or set of categories applies. Confirm the scope, applicable criteria, and engagement period with a qualified independent CPA before relying on this register for an examination.

References:

- [AICPA — 2017 Trust Services Criteria (with Revised Points of Focus — 2022)](https://www.aicpa-cima.com/resources/download/2017-trust-services-criteria-with-revised-points-of-focus-2022)
- [AICPA — System and Organization Controls: SOC Suite of Services](https://www.aicpa-cima.com/resources/landing/system-and-organization-controls-soc-suite-of-services/)

## 2. Status definitions

Use these labels consistently:

- **VERIFIED (narrow evidence):** the specific technical or process fact stated is supported by a dated artifact. This is not an auditor's conclusion about suitability or operating effectiveness.
- **PARTIAL:** a technical component exists, but ownership, policy, operation cadence, evidence, independent review, or verification is missing.
- **GAP:** no implemented control or sufficient evidence is currently recorded.
- **NOT ASSESSED:** scope or applicability has not been determined.
- **NOT APPLICABLE:** use only after management documents and approves the rationale; do not use as a shortcut for an unassessed item.

A control must not be marked VERIFIED solely because a policy document exists. Record design, implementation, owner, operation, exceptions, remediation, and dated evidence separately.

## 3. Draft operating control register

Owner is shown as a **role**, not an assigned individual. Until management formally assigns responsibility, “Repository maintainer” is a proposed interim owner only. A single maintainer is not independent oversight and creates a segregation-of-duties limitation that must be addressed or explicitly accepted in the scope and risk assessment.

| ID | Control objective and minimum operating activity | Proposed owner | Proposed cadence / trigger | Current status | Evidence needed / known gap |
|---|---|---|---|---|---|
| SCOPE-01 | Maintain an approved system description: entity, services, users, trust boundaries, data flows, production/development environments, locations, service commitments, exclusions, and subservice organizations. | Management / system owner | At initial scope; annually; on material service or architecture change | NOT ASSESSED | No approved system description or SOC scope decision. Confirm whether the current local CLI/distribution operation is a service-organization system and define any future hosted-service boundary separately. |
| GOV-01 | Approve security, acceptable-use, access, change, incident, data-handling, retention, vendor, and continuity policies with accountable owners. | Management | Annual review; after material change or incident | GAP | No approved policy suite or policy-approval/effective-date register is recorded. A proposed incident-response plan is drafted in `docs/INCIDENT_RESPONSE_PLAN.md`, but it is explicitly unapproved and does not close this gap. |
| GOV-02 | Assign control owners, decision authority, escalation paths, and an independent oversight/review mechanism. | Management | On role changes; quarterly review of ownership | PARTIAL | A single repository maintainer currently performs development and merge operations. No independent control owner or reviewer is evidenced. |
| RISK-01 | Maintain an organization-level risk register covering assets, threats, likelihood/impact, treatment, residual risk, accountable owners, and acceptance decisions. | Risk owner / management | At least annually; on material change, incident, or new capability | PARTIAL | Product threat-model documents exist, including future AI/agent/RAG risks, but they are not a complete enterprise risk register and do not document management risk acceptance. |
| IAM-01 | Provision unique named identities; require MFA where supported; grant least privilege; promptly revoke access on departure or role change; prohibit shared credentials. | Access administrator | On join/change/leave; quarterly access review | PARTIAL | `Protect main` is active with no bypass actors. Repository collaborator/team access, organization access, MFA enforcement, and all connected-app scopes still require an evidence-backed review. |
| IAM-02 | Review GitHub members, collaborators, teams, App installations, repository selections, tokens, and local administrator access; remove unnecessary access. | Access administrator | Quarterly and after personnel changes | GAP | No dated access-review register or signed review record exists. |
| IAM-03 | Store private keys and secrets in approved restricted locations; limit access; rotate and revoke on exposure or role change; never commit, log, or paste secrets into reports/chat. | Credential custodian | On creation/rotation; after incident; quarterly inventory | PARTIAL | The local Guardian config directory and App key were observed with restrictive permissions (directory `0700`, key `0600`). A documented rotation/revocation procedure, access list, and evidence of periodic review are not yet recorded. Never put secret values in this register. |
| SDLC-01 | Route changes to protected branches through pull requests; prohibit force pushes/deletion; require linear history and resolved review conversations. | Repository maintainer | Every change; quarterly ruleset verification | VERIFIED (narrow evidence) | `Protect main` ruleset `28842501` was API-read-back verified on 2026-12-16: active on `main`, no bypass actors, deletion/force-push protection, PR required, linear history, conversation resolution, rebase-only merge, strict status checks, and five required contexts (Guardian CI, Rust 1.88 MSRV, CodeQL Rust, CodeQL Actions, and third-party license policy). Zero approvals are configured for the current single-maintainer model; independent review remains a gap. |
| SDLC-02 | Run required CI, MSRV, and CodeQL checks on each proposed main-branch change; block merge until required contexts pass; retain exact commit/run evidence. | CI owner / repository maintainer | Every PR and material workflow change | VERIFIED (narrow evidence) | `Format, check, test, clippy`, `Rust 1.88 MSRV`, `CodeQL (rust)`, `CodeQL (actions)`, and `Deny unapproved licenses and preserve attributions` are required. On main commit `bf32f03f1494cfb1488a1dd48f1df3acc59608b3` after PR #80, all five required checks (Guardian CI format/check/test/Clippy, Rust 1.88 MSRV, CodeQL Rust, CodeQL Actions, and third-party license policy) completed successfully. The PR-head checks had all passed before merge. The original cleartext-logging CodeQL alert was not dismissed or suppressed; its individual alert closure state remains unverified. This does not prove all code defects are found. |
| SDLC-03 | Perform documented change risk review, test impact analysis, reviewer assignment, approval/exception handling, and rollback planning for material changes. | Engineering owner | Every material change | PARTIAL | PR-based change control and automated tests exist. Independent human approval is zero and rollback/release approval procedures are not documented. Define compensating controls before any Type 2 period. |
| VULN-01 | Monitor dependency and code-scanning advisories; assign severity; triage, remediate, document exceptions, and verify fixes within approved response targets. | Security owner | Continuous intake; at least weekly triage; on disclosure | PARTIAL | RustSec audit, Dependabot updates, and CodeQL workflows exist. The maintainer confirmed in the GitHub UI on 2026-12-16 that private vulnerability reporting, the dependency graph, Dependabot alerts and security updates were enabled; grouped security updates were OFF in the 2026-12-16 Advanced Security screenshot. Push protection was enabled. The connected read-only interface cannot independently read those feature flags or alert records; secret-scanning alerts were shown as Enabled in the maintainer-provided GitHub Security overview screenshot on 2026-12-16; secret-scanning alert inventory and triage remain unverified. PR #80 remediated the cleartext error logging pattern with a fixed top-level stderr message, but formal alert-state closure still requires direct alert-level verification. Approved internal severity/response objectives and exception constraints are documented in `docs/SECURITY_RESPONSE_POLICY.md` and `docs/SECURITY_EXCEPTION_PROCESS.md`. The private exception register was initialized empty; this does not prove no risks exist. Named security ownership, evidence custody, operating history, and independent review remain gaps. The targets are not a contractual SLA. |
| VULN-02 | Track vulnerabilities and security incidents to closure with severity, affected versions/assets, decision, fix commit, retest, and customer/regulatory assessment where applicable. | Security / incident owner | Per finding or incident | GAP | An owner-only local incident-register index was initialized on 2026-12-18 with restrictive permissions and no entries. It is unapproved, empty, and does not establish that no incidents occurred; no central vulnerability register, accountable owner, triage operation, or closure-evidence process is yet demonstrated. |
| INC-01 | Maintain an incident-response plan covering intake, severity, containment, investigation, communications, evidence preservation, recovery, and post-incident review. | Incident commander / management | Annual review; after incident or material service change | GAP | `docs/INCIDENT_RESPONSE_PLAN.md` is a proposed draft only. It has not been approved or exercised; named incident leadership, contact tree, notification decision process, evidence-retention approval, and an operational incident log remain incomplete. |
| INC-02 | Exercise incident response, including a credential exposure and a compromised dependency/workflow scenario; record findings and remediation. | Incident commander | At least annually; after major plan change | GAP | No tabletop exercise has been conducted. The unapproved draft plan now describes both a GitHub App private-key exposure scenario and a compromised dependency/GitHub Actions workflow scenario, with expected decisions and evidence. Listing scenarios in a plan is not exercise evidence; both tracks must be conducted and recorded before this control can be assessed as operating. |
| OPS-01 | Retain security-relevant operational evidence: ruleset snapshots, access reviews, CI run IDs/commit SHAs, CodeQL and RustSec results, exceptions, and incident records. Restrict access and define retention. | Operations / evidence custodian | Continuous collection; quarterly evidence review | PARTIAL | Git history and GitHub Actions records exist, but no approved evidence-retention schedule, controlled evidence repository, or periodic completeness review is documented. |
| BCP-01 | Define backup, recovery, and continuity requirements for source, configuration, evidence, signing materials, and required service dependencies; test restoration. | Operations owner | Backup schedule; restore test at least annually | GAP | No approved backup/recovery plan, recovery objectives, restoration test, or documented protected backup of critical evidence is recorded. Never treat a Git remote alone as proof of recoverability. |
| DATA-01 | Classify source code, customer/user content, reports, credentials, logs, and personal information; document where each is stored, transmitted, and accessed. | Data owner / privacy owner | At scope definition; on new data type or integration | NOT ASSESSED | Guardian is local-first, but repositories and PRs may still contain sensitive or personal information. A formal data inventory/classification and data-flow record is absent. |
| DATA-02 | Define retention, deletion, secure disposal, backup expiry, and legal-hold handling for source snapshots, reports, evidence, logs, and credentials. | Data owner / operations | Annual review; at termination or deletion request | GAP | No approved retention/deletion schedule or disposal evidence process is recorded. |
| PRIV-01 | Determine whether personal information is collected or processed in the in-scope service; document purpose, minimization, access, retention, disclosures, and applicable obligations. | Privacy owner / management | At scope definition; on new processing | NOT ASSESSED | No formal privacy applicability assessment or data-subject request process is recorded. Do not assume “local-first” means personal data is never encountered. |
| TPRM-01 | Maintain a vendor/subservice inventory and assess security, availability, confidentiality, processing, contractual commitments, access, and material changes. | Vendor owner / management | Before onboarding; annually; on material change | GAP | GitHub, Actions, CodeQL, RustSec, crates.io, build/toolchain providers, and any future service provider should be scoped. No approved vendor inventory or due-diligence record is present. |
| TPRM-02 | Maintain a complete dependency and license inventory; evaluate license expressions; approve a policy; automate policy enforcement and exceptions. | Engineering / legal owner | Every dependency change; quarterly review | PARTIAL | Maintainer-approved permissive-first policy is documented in `docs/THIRD_PARTY_LICENSE_POLICY.md`: six global SPDX identifiers, one exact `webpki-roots 1.0.12` CDLA exception, and MIT selection for `r-efi 6.0.0`. `deny.toml`, cargo-about generation, and non-standard attribution collection are merged to `main` in PR #78 (merge commit `979b8f164b834d9eb75a7407c788fc460b0efb4c`). All seven exact-head PR checks and all six returned post-merge check runs completed SUCCESS. The exact `Deny unapproved licenses and preserve attributions` context is now included in the required `Protect main` checks, verified by API read-back on 2026-12-16. Human source/notice review remains required; this is not legal advice. |
| REL-01 | Control production releases: authorized release approval, reproducible build inputs, SBOM, dependency/license inventory, artifact checksums, signing, provenance/attestation, distribution channel, and rollback/withdrawal. | Release owner | Every release | GAP | No tag/release has been authorized or created. A private preliminary SPDX 2.3 source/workflow dependency snapshot exists for source checkpoint `3d070586dabaf93eb0602b2f69710f7b1e3f1266`, with 110 packages and SHA-256 source/archive checksums; it passes the upstream SPDX 2.3 JSON Schema using Ajv 8.20.0 (schema SHA-256 `239208b7ac287b3cf5d9a9af23f9d69863971102a5e1587a27a398b43490b89b`, zero errors). This is format validation only, not a release-binary SBOM. No release signature, build provenance, independent/legal review, release approval, artifact-specific checksums, or rollback procedure exists. These remain open release gates. |
| COMP-01 | Maintain competence and security-awareness evidence for personnel with privileged development, release, or operational access. | Management / people owner | On onboarding; periodic refresh; role change | GAP | No formal role-based training or competence record is maintained. |

## 3.1 Current security evidence refresh — 2026-12-19

The following narrow API readbacks supplement, but do not replace, the control register above:

- Open secret-scanning alerts: **0**.
- Open Dependabot alerts: **0**.
- Open code-scanning alerts: **0**.
- GitHub Actions default workflow token permission: **read**.
- `can_approve_pull_request_reviews`: **false**.

These are point-in-time observations from the connected GitHub API on 2026-12-18. They do not establish alert-detection coverage, timely historical triage, secure operation of every workflow, or control effectiveness over an examination period. UI-only security settings remain operator-confirmed from maintainer-provided screenshots dated 2026-12-16; durable owner-visible evidence and periodic review remain required.

Additional G3.4 evidence read back through 2026-12-19: PRs #91, #92, #93, and #94 are merged, and their required pre-merge and post-merge workflows passed. The PRs are documentation-only and do not evidence incident-response operation, independent review, or release authorization. A bounded live API observation recorded sanitized generic handling of a public 404 and successful changed-file listing for a 347-file public PR; patch coverage remained incomplete and the diff-dependent rule was not evaluated. This is not rate-limit, timeout, malformed-payload, or transient-recovery evidence. See `docs/G3_4_LIVE_API_OBSERVATIONS_2026-12-19.md`.

A private preliminary SPDX 2.3 source/workflow SBOM candidate was generated against source checkpoint `3d070586dabaf93eb0602b2f69710f7b1e3f1266`; it contains 110 source/workflow packages with SHA-256 archive checksums. It **passes the upstream SPDX 2.3 JSON Schema** from the SPDX `v2.3` tag (schema SHA-256 `239208b7ac287b3cf5d9a9af23f9d69863971102a5e1587a27a398b43490b89b`) using the already-cached Ajv 8.20.0 validator, with zero schema errors. The schema and private validation report are preserved locally with restrictive permissions. This establishes format conformance only: it is not an SBOM for a release binary, is not publicly attached to a release, and has no signature, build provenance attestation, independent review, or legal notice review. Later Guardian changes through PR #94 were documentation-only; the candidate remains preliminary evidence and does not close REL-01.

The vulnerability response targets and exception constraints in `docs/SECURITY_RESPONSE_POLICY.md` and `docs/SECURITY_EXCEPTION_PROCESS.md` were explicitly approved by the repository maintainer (recorded in PR #83 and its approval discussion). This is approval of the internal policy only: it is not a contractual SLA or evidence of operating effectiveness. A private owner-only exception register was initialized with no entries; an empty register is not evidence that no risks or deviations exist. Named security ownership, evidence custody, consistent operation, and independent review remain open gaps.

The current single-maintainer limitation remains. No independent security reviewer or separate control owner is evidenced. The register remains **SOC 2 readiness work in progress**, not an audit, report, or certification.

## 4. Evidence handling standard (proposed)

For each operating control, retain an evidence record with:

1. Control ID and objective.
2. Named accountable owner and evidence custodian.
3. Period covered, event date, and review date.
4. Source artifact, immutable URL or repository path, and exact commit/run/configuration ID.
5. Evidence integrity hash where practical.
6. Reviewer, exception, remediation action, and closure evidence.
7. Access classification and retention/disposal date.

Do not store private keys, access tokens, customer source snapshots, or raw secrets in the register. Prefer references and cryptographic hashes to sensitive artifact contents. Define a retention schedule and access boundary before using this as audit evidence.

## 5. Initial priority sequence

These are proposed readiness activities, not completed controls or committed deadlines:

1. **Scope and ownership:** decide the entity/system boundary, services and commitments, applicable trust-services categories, control owners, evidence custodian, and independent review arrangements.
2. **Access and change management:** verify all repository/organization/App access; record a dated access review; retain the exact ruleset; decide how independent review will be achieved while the project has one maintainer.
3. **Vulnerability and incident operations:** approve severity definitions and remediation targets; create a finding/incident register; approve an incident plan and perform a tabletop exercise.
4. **Data and third parties:** document data flows, classification, retention, vendor/subservice inventory, and a license-approval policy.
5. **Continuity and releases:** define backup/recovery objectives and test restoration; define release authorization, SBOM, checksums, signing, and provenance before the first distribution release.
6. **Independent readiness review:** have a qualified CPA or appropriate assurance adviser confirm scope and applicable criteria before claiming readiness for a SOC examination.

## 6. Decisions required before this register can be approved

- Which legal entity and service/system are in scope, and is the current local CLI/source-distribution operation part of that system?
- Which Trust Services Categories and service commitments are relevant?
- Who is the formally accountable control owner, evidence custodian, security/incident lead, and independent reviewer?
- How will independent review and segregation of duties be achieved with a single maintainer?
- What severity definitions and remediation targets should apply to vulnerabilities and incidents?
- Which data classifications, retention periods, backup objectives, and recovery objectives should be approved?
- Which vendors/subservice organizations are in scope, and what due diligence is required?
- Which third-party license expressions are permitted, and who approves exceptions?
- What examination type and period, if any, should be discussed with an independent CPA?

Until those decisions are documented and the controls are implemented and operated with retained evidence, the project should describe this only as **SOC 2 readiness work in progress**. It must not claim SOC 2 compliance, certification, or an assurance report.
