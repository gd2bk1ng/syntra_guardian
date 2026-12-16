# Syntra Guardian — Product Vision and Trust Strategy

**Status:** Maintainer-approved product direction; capabilities in this document are planned unless explicitly identified as implemented in the current README and roadmap.

## 1. Product promise

Syntra Guardian is being developed toward an open, local-first security, authorization, and software-governance platform.

Its central promise is:

> Here is the evidence. Here is the policy. Here is the authorization. Verify it yourself.

Guardian should not ask developers or auditors to trust an AI-generated conclusion. It should make consequential software decisions explainable, bounded, attributable, and independently verifiable.

The product should help an individual maintainer, an open-source project, a small engineering team, and a larger organization answer:

- What exact change or action was evaluated?
- Which inputs were actually available, and what was missing?
- Which tools, versions, configurations, and policies were used?
- What evidence supports each finding and decision?
- Who or what made the decision, under which authority?
- Was the required human authorization valid for this exact action?
- Has the source, policy, evidence, credential, or authorization changed or been revoked since evaluation?
- Can another party independently verify the record without trusting Guardian's user interface or an AI model?

This is a long-term product direction, not a claim that the current CLI already provides these capabilities.

## 2. Product principles

1. **Evidence before confidence.** Every material finding and decision must be traceable to bounded source evidence and explicit limitations.
2. **Verification over assertion.** A report saying "passed" is not proof by itself. Preserve enough provenance and evidence for an independent verifier to check the claim.
3. **Policy is deterministic and host-enforced.** Models, repository content, retrieved documents, tools, and agent messages cannot create or expand authority.
4. **Authentication is not conversational.** A model or chat message cannot authenticate a person or substitute for a cryptographic approval ceremony.
5. **Approval is transaction-specific.** Bind authorization to the exact action, target, parameters or digest, scope, expiry, and one-time challenge. Any material change invalidates it.
6. **Fail closed, disclose incompleteness.** Missing inputs, failed checks, ambiguous provenance, expired authorization, and exhausted budgets must never be represented as a clean pass.
7. **Local-first and provider-neutral.** Core review, policy, evidence, and verification must remain useful without paid model APIs or mandatory hosted infrastructure.
8. **Least privilege and separation of duties.** Inspection, policy administration, authentication, approval, execution, publication, and merge authority remain distinct capabilities.
9. **Human control at consequential boundaries.** No silent approval, automatic merge, permission escalation, publication, or destructive action.
10. **Measure outcomes.** Optimize for useful findings, reduced review effort, reliable enforcement, reproducibility, and low operational cost—not feature count or automation volume.
11. **Preserve continuity.** Decisions, exact checkpoints, verification evidence, open risks, and failures must be durable and inspectable.
12. **Security claims require evidence.** Independent review, reproducible tests, operational records, and transparent residual risks are prerequisites for strong security or compliance claims.

## 3. Signature concept: Guardian Trust Graph

The Guardian Trust Graph is the proposed user-visible and machine-verifiable explanation of how a software change moves from source to a consequential decision.

A graph may connect:

- **Subject:** repository identity, pull request or change request, exact base/head commits, tree and diff identities.
- **Inputs:** changed files, patches, dependency manifests, configuration, test results, and explicit missing or unavailable inputs.
- **Evaluations:** deterministic rules, independent scanners, test runners, policy engines, and their exact versions and configurations.
- **Findings:** stable identifiers, severity/classification, evidence locations, rule identity, confidence semantics, and limitations.
- **Policy:** policy identity and version, authoritative source, revision, content digest, and evaluation outcome.
- **Decision:** pass, fail, needs-review, not-evaluated, incomplete, or another explicitly defined state with machine-readable reasons.
- **Identity and authorization:** authenticated actor, credential assurance, action scope, target, parameters/digest, challenge/nonce, expiry, and revocation state.
- **Action and artifact:** the exact permitted action, execution result, resulting commit or artifact, and its provenance.

Typed, directed relationships should explain facts such as 'derived_from', 'evaluated_by', 'governed_by', 'supports', 'authorized_by', 'invalidated_by', and 'produced'. The graph must preserve source identity and content integrity through every transformation.

### Required properties

- Every node has a stable type, schema version, identity, provenance, and content-integrity reference where applicable.
- Every edge has a defined meaning and validated endpoints; unknown or malformed relationships are rejected or explicitly marked unsupported.
- The graph distinguishes facts, inferences, recommendations, human decisions, and missing evidence.
- A finding cannot be silently removed by a model, scanner, or dashboard. Suppression or disposition is an explicit, attributable event governed by policy.
- A later commit, changed policy, changed tool/configuration, revoked credential, expired approval, or changed action parameters must not inherit an earlier decision as if nothing changed.
- Completeness is explicit. Absence of a node or edge is not proof that a check passed.
- Verification must not depend on trusting the dashboard, a model, or the party presenting the graph.
- Tamper-evidence must be described precisely. Hashes and signatures can reveal changes only relative to a trusted reference, key, or anchor; they do not make records magically immutable or prove that the original input was truthful.
- Signing, key custody, rotation, revocation, timestamping, canonical serialization, and external anchoring require dedicated design and independent review before any cryptographic assurance claim.

### The user experience

A developer should be able to select a change and follow its evidence path from the exact commit through checks, findings, policy, approval, and resulting artifact. The interface should make missing evidence, disagreements, incomplete coverage, stale evaluations, invalidated approvals, and unresolved risks conspicuous—not hide them behind a green score.

The Trust Graph is not a decorative visualization or a replacement for the underlying evidence. It is a navigable representation of verifiable records.

## 4. Proof-Carrying Changes

A Proof-Carrying Change is a portable, versioned evidence package accompanying a proposed or completed software change.

The initial record should be able to identify:

- Repository and immutable source revision identities.
- Base/head commits, tree identity, and a digest of the evaluated change.
- Input coverage and explicit omissions.
- Tool names, versions, binary or image identities where available, configuration digests, and invocation boundaries.
- Test and scanner outcomes, raw evidence references or bounded extracts, and artifact digests.
- Policy identity, authoritative provenance, version, digest, and decision.
- Findings, dispositions, exceptions, and responsible actors.
- Whether required human authorization occurred, its scope and assurance level, and whether it remains valid.
- The exact resulting artifact or action, if one occurred.
- Verification instructions, schema version, limitations, and evidence-retention references.

The record must not contain secrets, private keys, reusable tokens, PINs, or unnecessarily sensitive source content. Evidence references must respect repository and tenant access controls.

A verifier should be able to validate record structure, content digests, referenced artifacts, policy provenance, and supported signatures without rerunning every expensive check. Reproduction of checks is a separate capability and must report environmental differences.

A Proof-Carrying Change does **not** prove that the software is free of vulnerabilities, that every relevant test exists, that a scanner is complete, or that a human decision was wise. It proves only the precisely stated claims supported by the record and verifier.

## 5. Policy and authorization platform

Guardian should provide a deterministic governance layer that connects policy decisions to independently authenticated authority.

Long-term capabilities may include:

- Versioned, testable policy bundles with provenance and compatibility rules.
- A policy simulator that evaluates proposed changes against named scenarios before enforcement.
- Explainable decision traces showing the exact rule, inputs, and reason for each outcome.
- Policy regression suites, including positive, negative, boundary, and adversarial cases.
- Explicit assurance profiles for different deployment needs, with documented trade-offs.
- Transaction-bound approvals, challenge consumption, replay resistance, expiry, revocation, and concurrency-safe state transitions.
- Clear separation between recommendation, policy evaluation, human authorization, and execution.
- Optional interoperability with established policy languages and engines where useful; no proprietary replacement should be built without a demonstrated need.

A chat interface may prepare or display an approval request, but Guardian must independently authenticate the person and enforce the authorization. Natural-language statements such as "I approve" are not cryptographic identity proof.

## 6. Security intelligence and ecosystem strategy

Guardian should become a coordinator of trustworthy evidence, not a monolithic reimplementation of every security tool.

Potential integrations include:

- Static analysis and security scanners such as Semgrep and CodeQL.
- Dependency and software-composition analysis, vulnerability databases, and SBOM tooling.
- Test, build, and artifact-provenance systems.
- Existing policy engines such as Open Policy Agent.
- GitHub and other source-control providers.
- Local development tools and MCP clients, including future ChatGPT/Codex integration.

Each integration must have a narrow adapter contract, least-privilege credentials, bounded input/output, versioned evidence, failure semantics, and adversarial tests. Tool output remains untrusted until validated. A scanner's green result must not override missing coverage or another tool's failure.

Guardian should differentiate through the integrity and lifecycle of evidence, the connection between policy and real authorization, local-first operation, transparent limitations, and independent verification—not by claiming that competitors lack capabilities they already provide.

## 7. Competitive ambition and proof

The ambition is to outperform established products in selected, measurable workflows and to provide a stronger integrated trust lifecycle. It is not credible to promise that Guardian will be universally "better" than CodeRabbit, Semgrep, or Open Policy Agent across every feature.

The project should compare against relevant tools using reproducible, version-pinned evaluations and disclose where each product is stronger.

Required evaluation dimensions:

- **Detection quality:** precision, recall, false positives, false negatives, and severity calibration against independently labeled examples.
- **Evidence quality:** traceability, completeness, reproducibility, and independent verification success.
- **Authorization correctness:** rejection of unauthorized, expired, replayed, revoked, mismatched, or out-of-scope actions.
- **Policy correctness:** deterministic outcomes, regression resistance, explainability, and fail-closed behavior.
- **Operational reliability:** timeout, rate-limit, partial-input, malformed-response, concurrency, recovery, and long-running behavior.
- **Privacy and control:** data minimization, local/offline operation, explicit network behavior, and credential isolation.
- **Developer value:** review time, time to resolution, actionable finding rate, duplicate feedback, and maintainer satisfaction.
- **Efficiency:** latency, peak memory, disk use, CPU, network use, and optional model/API cost on documented hardware.

Evaluation must use a versioned corpus, independent labels, documented methodology, pinned tool versions, and retained raw results. Synthetic fixtures are useful for regression testing but do not substitute for representative real-world evaluation. Do not publish superiority claims from cherry-picked examples or incomparable configurations.

## 8. Independent assurance and transparency

Guardian must not self-certify its security. The project should progressively establish:

1. Maintained architecture, data-flow, trust-boundary, and threat-model documentation.
2. Security requirements mapped to concrete controls and test identifiers.
3. Adversarial tests for parsers, policy, authorization, provenance, integrations, and failure handling.
4. Reproducible dependency, license, SBOM, build, and release evidence.
5. Independent architecture and threat-model review before high-risk implementation.
6. Independent cryptographic and authentication review before relying on those mechanisms for production authority.
7. External code review and penetration testing before production-grade security claims.
8. Public vulnerability disclosure and response processes, incident exercises, and tracked remediation.
9. SOC 2 readiness work with defined scope, accountable control owners, operating evidence, independent assessment, and CPA examination where applicable.

SOC 2 readiness documentation is not a SOC 2 audit, report, or certification. Passing CI, a dependency audit, a fuzzing campaign, or a scoped review does not establish overall product security.

Publish review scope, reviewer independence, exact reviewed revision, findings disposition, exclusions, residual risks, and retest evidence to the extent safe and contractually permitted.

## 9. Delivery sequence

The existing roadmap remains authoritative for current implementation status and near-term gates. The product direction should be delivered incrementally:

1. **Finish the current foundation.** Preserve and reconcile the existing G3.4 operational closeout and Phase B/Slice B approval-ingress work. Close blockers with exact evidence; do not batch-merge the stacked draft PR chain or bypass independent review.
2. **Prove the trust model.** Independently review the authorization, UP/UV, challenge-consumption, policy, and evidence contracts before selecting or integrating security-sensitive dependencies or production behavior.
3. **Define the Trust Graph and Proof-Carrying Change schemas.** Begin with a read-only, deterministic model over evidence already produced by Guardian. Define canonicalization, provenance, completeness, invalidation, compatibility, and verification semantics before designing a polished UI.
4. **Build the local read-only dashboard.** Render existing reports and the Trust Graph without adding a listening service, telemetry, remote hosting, or model dependency in the first slice.
5. **Expand deterministic security intelligence.** Add high-value analysis and external evidence adapters with measured quality and bounded resource use.
6. **Add policy simulation and integrations.** Preserve deterministic host enforcement and explicit authority boundaries.
7. **Introduce optional AI assistance.** AI may prioritize, explain, and propose; it cannot establish facts without evidence or authorize actions.
8. **Expand controlled automation and the ecosystem.** Repair, execution, multi-agent workflows, and external integrations each require separate threat models, capability scopes, approval gates, and independent validation.

The sequence may be adjusted only through documented evidence and an explicit maintainer decision. A feature's visual impact does not justify moving it ahead of its security prerequisites.

## 10. Non-goals and prohibited shortcuts

- No claim of universal superiority over competitors without comparable evidence.
- No claim that a clean report, model consensus, green dashboard, or signed record means software is secure.
- No AI, plugin, MCP server, or integration may become an authentication or authorization authority.
- No mandatory paid model API, hosted control plane, telemetry, or cloud account for core use.
- No automatic merge, approval, publication, permission escalation, or destructive action.
- No custom cryptography or bespoke authentication protocol when a maintained, reviewed standard implementation is available.
- No security-sensitive dependency adoption before license, maintenance, API, MSRV, threat-model, and independent-review gates.
- No production-grade, compliance, certification, or sandbox guarantee without the applicable independent evidence.
- No hiding incomplete checks, unresolved findings, disagreements, revocations, or residual risk behind a single score.

## 11. Current implementation boundary

The current main branch remains the bounded, deterministic, read-only GitHub pull-request reviewer described in README.md. It includes explicit trusted-base policy evaluation, schema-v2 evidence and input-coverage reporting, and scoped read-only GitHub App authentication. It does not yet implement the Trust Graph, Proof-Carrying Changes, the dashboard, broad SAST, AI/agent execution, or cryptographic approval ingress.

The Phase B/Slice B and SyntraKey architecture work remains a separately gated, open draft workstream. Its documented contracts and isolated preflight experiments are not production implementation or independent security approval. The current security policy remains authoritative: Guardian has not undergone a full independent security audit and must not be presented as a production security certification.

This document records the approved direction. It does not independently authorize a dependency, production integration, permission change, release, or merge.
