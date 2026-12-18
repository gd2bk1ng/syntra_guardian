# Security Exception Process

**Status:** APPROVED INTERNAL PROCESS — exception constraints approved by the repository maintainer. Operational ownership and evidence of operation remain incomplete.
**Last updated:** 2026-12-18

This approved document defines the minimum information and decision process for a temporary security exception. The live exception register and supporting evidence are maintained privately and access-controlled; this public file intentionally contains no active vulnerability details.

## Required entry fields

Each exception receives a stable ID (`SECEX-YYYY-NNN`) and records:

- exact finding/advisory/alert identifier and source;
- affected repository, component, version, commit, artifact, and deployment scope;
- severity, exploitability, impact, and rationale;
- reason remediation cannot be completed within the response target;
- compensating controls, monitoring, and residual risk;
- accountable owner and human approver;
- independent reviewer where required;
- approval date, expiry date, and next review date;
- remediation owner, target fix, and closure evidence.

## Decision constraints

- No exception for active exploitation, confirmed credential/private-key exposure, or Critical severity. Contain and remediate.
- A High-severity exception requires independent security review and a compensating control. The current single-maintainer arrangement cannot satisfy this requirement by itself.
- Medium/Low exceptions are time-limited to at most 90 calendar days by default. Renewals require a new review and explicit decision.
- Expired exceptions are overdue, not silently renewed. Disable the affected feature or escalate the risk if the approved expiry passes without remediation.
- No model, agent, CI workflow, repository-controlled instruction, or automated alert action may accept or renew an exception.

## Current register status

No exception entries have been recorded in the private register as of 2026-12-18. This is a register initialization statement, not proof that no vulnerabilities, policy deviations, or operational risks exist. The latest GitHub API readback found zero open secret-scanning, Dependabot, and code-scanning alerts at that point in time; those counts do not replace ongoing triage or an independent assessment.

The response targets and exception rules have been approved by the repository maintainer. Approval does not approve any individual exception, establish an accountable security owner or evidence custodian, or demonstrate operating effectiveness. No exception may be accepted without the required case-specific human decision and evidence. High-severity exceptions remain blocked until an independent security reviewer is available. See `docs/SECURITY_RESPONSE_POLICY.md` and `docs/SOC2_READINESS_REGISTER.md`.
