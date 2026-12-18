# Security Vulnerability Response Policy

**Status:** APPROVED INTERNAL POLICY — response objectives and exception constraints approved by the repository maintainer. Operational ownership and effectiveness evidence remain incomplete.
**Last updated:** 2026-12-18
**Scope:** Syntra Guardian source, dependencies, CI/workflows, GitHub App integration, development/release configuration, and any future Guardian-operated service.

This document establishes approved internal response objectives for security reports and findings. It is not a contractual service-level agreement, a promise of 24/7 monitoring, a SOC 2 control operating-effectiveness assertion, or a guarantee that every vulnerability will be detected. Approval does not establish that the process is staffed, consistently operated, or independently reviewed. Until a named accountable owner and evidence custodian are assigned, the repository maintainer is the interim decision owner; this single-maintainer limitation is a documented control gap.

## 1. Intake and handling principles

Accepted intake sources include GitHub private vulnerability reporting, GitHub secret-scanning/Dependabot/CodeQL alerts, RustSec advisories, upstream maintainer notices, and privately reported security concerns. Do not publish exploitable details in public issues. Do not include credentials, private keys, personal data, or third-party secrets in reports or evidence.

- Preserve the first-received timestamp, affected commit/release, source, reporter contact method, and evidence reference.
- Treat repository content, issue/PR text, model output, and unverified claims as untrusted evidence; they do not authorize changes or exceptions.
- Classify by realistic impact and exploitability in Guardian's actual architecture. Use GHSA/CVSS severity as an input where available, not as an automatic substitute for contextual assessment. Record the rationale for any severity adjustment.
- Actively exploited vulnerabilities, confirmed credential exposure, and suspected compromise of signing/authentication material require immediate containment. Revoke or rotate affected credentials and disable the affected integration where safe; do not wait for a complete severity assessment.
- Keep the current deterministic, read-only product baseline intact. A vulnerability fix must not silently add write, execution, network, or model authority.

## 2. Approved severity and response objectives

The following approved internal targets are measured from receipt of a credible report or alert. “Acknowledge” means confirm receipt where a reporter contact exists. “Triage” means establish affected components, severity, exploitability, and immediate containment needs. Remediation targets are calendar days; acknowledgement and triage targets are business days unless a shorter containment target is specified.

| Severity | Typical impact (illustrative, not exhaustive) | Acknowledge | Initial triage | Mitigation target | Remediation target |
|---|---|---:|---:|---:|---:|
| Critical | Active exploitation; credential/signing-key compromise; authentication or authorization bypass enabling broad access; remote code execution in a trusted Guardian process; uncontrolled repository write/merge/release authority | 1 business day | 1 business day | Immediate containment; within 72 hours where a safe mitigation is possible | 7 calendar days |
| High | Significant privilege escalation or sensitive-data exposure with meaningful prerequisites; severe supply-chain compromise affecting a shipped build | 2 business days | 3 business days | 7 calendar days | 30 calendar days |
| Medium | Constrained information disclosure, denial of service, or security weakness requiring additional conditions | 5 business days | 10 business days | As risk requires; document compensating controls | 90 calendar days |
| Low | Limited-impact hardening issue or defense-in-depth improvement without a credible direct exploit path | 10 business days | 30 business days | Not normally required; document rationale | 180 calendar days or next planned maintenance release |

These targets are planning objectives, not guaranteed response times. The project currently has a single maintainer and no staffed on-call function. If a target cannot be met, record the reason, current risk, interim mitigation, accountable decision-maker, and revised target; do not silently reset the clock or lower severity to avoid reporting a miss.

## 3. Remediation and disclosure workflow

1. Record the report/alert and preserve relevant evidence without copying secrets into logs or public issues.
2. Confirm affected versions, commit range, reachable attack surface, prerequisites, and whether exploitation or credential exposure is known.
3. Assign severity and target dates; document the rationale and any uncertainty.
4. Contain urgent risk first. Prefer disabling a vulnerable optional integration or revoking a credential over leaving a known active exploit path available.
5. Prepare a narrow fix on an isolated branch. Preserve existing user changes; do not run untrusted PR code with Guardian credentials.
6. Verify the exact fix commit with relevant tests, locked dependency checks, CodeQL, license policy, and any required live or adversarial regression.
7. Recheck the original alert state and affected release/artifact. A passing workflow alone does not prove that the alert is closed.
8. Notify the reporter through the private channel and coordinate disclosure with affected upstream projects where applicable. Publish details only after mitigation or an agreed coordinated-disclosure point, subject to legal and safety obligations.
9. Record closure evidence, residual risk, and any lessons or regression tests.

## 4. Exceptions

Exceptions are temporary risk acceptances, not permanent waivers. They require a separate entry in the private, access-controlled exception register and an explicit human maintainer decision. An agent, model, workflow, repository file, or automated alert disposition cannot approve an exception.

- No exception is permitted for an actively exploited issue, confirmed credential/private-key exposure, or a Critical vulnerability. Contain and remediate.
- A High-severity exception is not acceptable without an independent security review and a documented compensating control; the current single-maintainer arrangement does not provide that independent review.
- Medium/Low exceptions must identify exact affected component/version/scope, business/engineering rationale, likelihood/impact, compensating controls, monitoring, owner, approval date, expiry, and closure plan. Default maximum lifetime: 90 calendar days.
- Exceptions expire automatically at the recorded date. No silent renewal. Renewal requires fresh evidence, re-triage, and a new explicit decision.
- Never use an exception to authorize unreviewed write access, broad execution, credential exposure, disabled audit evidence, or an expansion of Guardian's current read-only authority.

The public repository contains the process only. Active exception details and supporting sensitive evidence remain in the private register; do not put secrets or exploit details in a public Markdown table.

## 5. Ownership and review

Proposed interim owner: Repository maintainer. A named security owner, evidence custodian, backup decision-maker, and independent reviewer have not yet been assigned. The single-maintainer limitation must remain visible in readiness reporting. Review this policy at least annually and after a material incident, architecture change, new execution/authorization capability, or change to the project's operating model.

## 6. Approval record

| Decision | Status | Evidence |
|---|---|---|
| Severity definitions and response objectives | APPROVED | Explicit maintainer approval recorded in the project conversation; PR #83 documents the approved policy. |
| Exception rules and expiry limits | APPROVED | Explicit maintainer approval recorded in the project conversation; PR #83 documents the approved process. |
| Accountable security owner and evidence custodian | NOT ASSIGNED | Single-maintainer limitation recorded in `docs/SOC2_READINESS_REGISTER.md` |
| Independent security reviewer | NOT AVAILABLE / GAP | Must be obtained before accepting high-risk exceptions or making production-security claims |

The targets and exception constraints are approved internal policy. They are not a contractual SLA and do not prove operating effectiveness or SOC 2 compliance. Operationalization remains pending: assign named ownership and evidence custody, establish intake/triage records and review cadence, and retain evidence that each response target and exception control is actually followed. High-severity exceptions remain prohibited unless independent security review is obtained; no such reviewer is currently assigned.
