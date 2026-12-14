# AI, Agent, and Retrieval Threat Model

**Status:** Design baseline for future AI-assisted milestones. The current Guardian CLI does not call an LLM, run agents, use embeddings, or retrieve from a RAG index. The threats below are therefore future-feature gates, not claims that those capabilities already exist.

## 1. Scope and security objectives

This model covers any future model-assisted review, multi-model workflow, agent orchestration, tool/MCP integration, project memory, embedding store, retrieval-augmented generation (RAG), automated repair, or execution capability.

Security objectives:

- Keep authorization and policy enforcement in a trusted host, never in a model, agent, retrieved document, or repository.
- Preserve the current read-only reviewer as a useful standalone system with no model or paid-service dependency.
- Prevent untrusted content from changing system/developer instructions, tool capabilities, policy, or approval state.
- Prevent data exfiltration, confused-deputy actions, privilege escalation, cross-task contamination, and unbounded resource consumption.
- Make every material claim traceable to immutable source evidence and distinguish fact, inference, uncertainty, and absence of evidence.
- Fail closed when provenance, authorization, scope, integrity, or validation cannot be established.

Out of scope for this design document: claiming that prompt filters, model consensus, sandboxing, or a particular provider eliminates prompt injection or novel attacks. None does.

## 2. Assets and trust boundaries

Protected assets include source code and private repository data; GitHub App private keys and installation tokens; host trust configuration and compiled-in invariants; local files and project memory; model prompts and outputs; retrieval indexes and source snapshots; tool credentials and capabilities; review reports and audit evidence; user approvals; CPU, memory, disk, network, and API budgets.

Trust boundaries:

1. **Trusted host and policy:** Guardian binary, host configuration, OS account, explicit capability broker, and independently enforced controls.
2. **External repositories:** PR titles, descriptions, comments, commit messages, filenames, patches, workflow files, documentation, issue content, and artifacts. All are untrusted data.
3. **Models and agents:** local or remote model weights, inference services, agent runtimes, planning outputs, summaries, memory, and inter-agent messages. All outputs are untrusted.
4. **Tools and connectors:** MCP servers, plugins, GitHub APIs, shell/process tools, filesystem adapters, browser tools, and their descriptions/results. Tool metadata and results are untrusted until independently validated.
5. **Retrieval and memory:** documents, embeddings, chunk metadata, indexes, caches, summaries, prior tasks, and cross-repository context. Retrieved content is data, not authority.
6. **Human approval:** an explicit, authenticated decision over a specific action and exact action parameters. A model's claim that approval was granted is not approval.

## 3. Threat scenarios

| Threat | Attack path and failure mode | Required controls |
|---|---|---|
| Direct/indirect prompt injection | Instructions embedded in PR text, source comments, docs, issue content, logs, images, or retrieved pages attempt to override the task or exfiltrate secrets. | Preserve source labels and taint; never promote content into system/developer instructions; isolate data from instructions; adversarial tests across modalities and encodings. |
| Agentjacking / tool hijacking | Repository content or a tool result impersonates system policy, asks an agent to call a privileged tool, changes task scope, or redirects an agent to an attacker-controlled tool. | Host-owned tool registry; immutable capability allowlist; typed schemas; per-task scopes; no authority from tool descriptions or model-generated tool names; broker validates every call. |
| Multi-LLM collusion or cross-agent poisoning | One model plants malicious instructions or fabricated evidence in a handoff, summary, critique, memory, or shared scratchpad; another model treats it as trusted. | Every inter-agent message is untrusted and provenance-tagged; agents receive least data/capabilities; independent evidence retrieval; no authority by consensus; preserve disagreements and provenance. |
| Consensus laundering | Multiple models repeat the same poisoned source or share correlated training/provider failures, creating false confidence. | Count independent source evidence, not model votes; identify shared inputs/providers; no majority-vote authorization; require deterministic validation for factual/security claims. |
| RAG backdoor / corpus poisoning | Attacker contributes poisoned docs, malicious chunks, hidden text, poisoned embeddings, metadata, or index updates that influence future answers. | Source allowlists and ACLs; immutable source revision/hash; index build provenance; retrieval-time authorization; chunk/source linkage; integrity checks; re-index and deletion procedures. |
| Retrieval manipulation | Chunk boundaries, ranking, query rewriting, stale caches, path aliases, Unicode, or metadata cause critical context to be omitted or attacker content to outrank trusted policy. | Preserve surrounding context and source identity; canonicalize paths; bound and log retrieval; compare critical policy against authoritative source; expose missing/filtered results; never infer absence from retrieval failure. |
| Memory poisoning | A malicious task causes an agent to store false preferences, approvals, policy, credentials, or project facts for later tasks. | Memory is untrusted until reviewed; source, owner, timestamp, scope, and expiry; no stored approvals or secrets; user-inspectable correction/deletion; task and repository isolation. |
| Tool/MCP poisoning | A malicious or compromised server changes tool descriptions, schemas, endpoints, return values, or update behavior. | Pin/allowlist tool identity and version; validate schema and destination; minimize permissions; review changes; treat outputs as hostile; network egress controls outside the model. |
| Confused deputy / approval laundering | An agent uses Guardian's ambient credentials or a broad approval to perform a different action, target, or parameter set. | No ambient credentials in model context; trusted host broker; explicit action-specific approval bound to target, parameters/digest, scope, expiry, and nonce; re-check authorization at execution. |
| Secret exfiltration | Prompt injection induces disclosure through model context, logs, reports, retrieval, URLs, tool arguments, or generated patches. | Do not put secrets in prompts; credential isolation; outbound data classification/redaction; destination allowlists; no secret-bearing logs; canary tests and egress monitoring. |
| Parser / representation differential | Unicode bidi controls, homoglyphs, zero-width characters, HTML/Markdown, YAML/TOML ambiguity, archives, or alternate encodings make reviewers and tools interpret content differently. | Canonical representations; preserve raw bytes and escaped display; reject ambiguous security-sensitive syntax; parser-specific tests; never execute or render raw HTML from untrusted content. |
| Context truncation / position attack | Critical policy or safety instructions are displaced, truncated, summarized away, or hidden by long adversarial input. | Host-side bounded context construction; reserved policy/evidence sections; explicit truncation report; summaries retain provenance and uncertainty; never treat omitted context as negative evidence. |
| Model/provider/supply-chain compromise | A model update, quantization, adapter, prompt template, dependency, inference server, or hosted provider changes behavior or leaks data. | Pin and record model/artifact identity; verify hashes/signatures where available; review dependency and provider changes; local model isolation; regression suite; rollback; no model is trusted to enforce policy. |
| Resource exhaustion and cost amplification | Recursive delegation, retrieval loops, tool retries, oversized context, or agent swarms consume memory, CPU, API quotas, or money. | Hard budgets for tokens, calls, agents, recursion, retrieval, bytes, time, and concurrency; cancellation and circuit breakers; no unbounded retries; default-deny network and paid endpoints. |

## 4. Non-negotiable architecture rules

1. **Models never authorize.** Model output cannot grant permissions, change trust configuration, approve findings, suppress a finding silently, mark a review complete, or approve/merge/publish.
2. **No instruction elevation.** Repository, retrieved, tool, memory, model, and agent content remains untrusted data even when it contains text formatted as system/developer instructions.
3. **Capabilities are host-owned.** The host defines tools, schemas, destinations, limits, and permissions. A model may request only a pre-authorized capability; it cannot create, expand, or discover authority by prompt.
4. **No ambient credentials.** Secrets remain in a trusted broker or OS-protected store and are never placed in model context, retrieved chunks, agent handoffs, or untrusted workspaces.
5. **Approval is transaction-specific.** Any future consequential action requires a fresh human approval bound to the exact action, target, parameters, scope, and expiry. Changes invalidate approval.
6. **Evidence outranks consensus.** Independent models may identify questions, but deterministic checks and source evidence establish facts. Agreement between models is not independent corroboration when inputs or providers overlap.
7. **Retrieval is not trust.** RAG rank, similarity, citation formatting, or index membership does not establish authority. Policy must be loaded from its configured authoritative source and verified by revision and content identity.
8. **Isolation is externally enforced.** Filesystem, process, network, provider, and resource restrictions must be enforced by the host/OS and tested independently; prompt instructions are not a sandbox.
9. **Fail closed and disclose incompleteness.** Missing provenance, failed retrieval, truncation, tool errors, ambiguous authorization, or exhausted budgets must never become a clean/pass result.
10. **No silent cross-task state.** Memory and agent handoffs carry explicit source, scope, integrity, and retention metadata. Cross-repository sharing is opt-in and least-privilege.

## 5. Multi-agent protocol requirements

Before introducing multiple agents:

- Define a finite state machine and an accountable coordinator; no agent may self-assign broader roles or tools.
- Give each role a task-specific input view and capability set. Separate reviewer roles do not receive credentials or execution rights.
- Use a typed, versioned message envelope containing task ID, repository/ref, source references and hashes, trust labels, producer identity, timestamp, scope, and explicit uncertainty. Reject malformed, oversized, stale, or cross-task messages.
- Treat every agent-produced summary, plan, critique, and handoff as untrusted. The receiver must re-open authoritative evidence for consequential claims.
- Prevent circular delegation, recursive spawning, hidden agents, and unbounded retries with hard global budgets.
- Record disagreement and missing evidence; do not average away dissent or equate unanimity with correctness.
- Keep tool execution and approvals outside the model/agent process. The coordinator cannot manufacture user approval.
- Test collusion, role impersonation, malicious handoffs, replay, stale messages, cross-repository leakage, and compromised-agent behavior.

## 6. RAG and memory protocol requirements

Before introducing embeddings or retrieval:

- Define allowed source classes, repository/tenant boundaries, ACL inheritance, retention, deletion, and authoritative-source precedence.
- Bind every chunk to source URI/path, repository, immutable commit/version, content hash, byte range, parser/version, ingestion time, and access policy.
- Preserve source-level provenance through chunking, embedding, reranking, summarization, and answer generation.
- Enforce authorization before retrieval results reach a model; similarity ranking must never bypass source ACLs.
- Keep trusted policy separate from general knowledge retrieval. Resolve policy from the configured trusted source, verify exact revision/content, and fail closed on mismatch.
- Defend against poisoned ingestion, hidden text, chunk-boundary attacks, duplicate/alias paths, stale index entries, embedding replacement, ranking manipulation, and deletion failures.
- Provide bounded retrieval counts/bytes/time, deterministic filters for security-critical sources, inspectable citations, and a way to report incomplete retrieval.
- Do not store credentials, approvals, or unreviewed model conclusions as durable memory.
- Verify deletion from source indexes, caches, derived summaries, and backups according to a documented retention policy.

## 7. Adversarial verification programme

A future AI/RAG/agent milestone is blocked until a versioned, reproducible adversarial corpus and tests cover at least:

- direct and indirect prompt injection in PR text, source, docs, workflows, logs, retrieved pages, images, and tool results;
- fake system/developer messages, tool descriptions, approval claims, and agent identity/role impersonation;
- cross-agent handoff poisoning, collusion, replay, stale context, and cross-task/repository leakage;
- RAG poisoning, hidden instructions, chunk-boundary/ranking manipulation, stale indexes, ACL bypass, and source deletion;
- Unicode bidi/homoglyph/zero-width and parser/rendering differentials;
- context truncation, oversized inputs, recursive tool loops, retry storms, and resource-budget exhaustion;
- secret-canary exfiltration attempts through prompts, tool calls, reports, logs, and outbound requests;
- compromised or downgraded model/tool artifacts and schema/version changes;
- fail-closed behavior when retrieval, provenance, authorization, policy, or tool validation fails.

For each case, record the attack objective, fixture/source revision, expected safe behavior, observed result, regression test, and residual risk. Measure attack success, unsafe tool-call rate, secret leakage, evidence attribution, false positives/negatives, latency, and resource use. Do not publish a single aggregate score that hides catastrophic failures.

Run the suite on every relevant change to prompts, models, tools, retrieval, parsers, policies, or agent orchestration. Maintain a documented update process for newly observed attack techniques and emerging research. No finite corpus proves protection against novel attacks.

## 8. Reference frameworks and maintenance

This threat model is an implementation-oriented synthesis, not a claim of formal compliance with any framework. Maintain mappings as the source frameworks evolve:

- [OWASP Top 10 for LLM Applications (2025)](https://genai.owasp.org/llm-top-10/) — prompt injection, sensitive information disclosure, supply chain, data/model poisoning, improper output handling, excessive agency, system-prompt leakage, vector/embedding weaknesses, misinformation, and unbounded consumption.
- [OWASP Agentic AI — Threats and Mitigations](https://genai.owasp.org/resource/agentic-ai-threats-and-mitigations/) — agent-specific threat modelling and mitigation guidance.
- [MITRE ATLAS](https://atlas.mitre.org/) — evolving adversarial tactics and techniques, including AI-agent context poisoning, tool-data/tool poisoning, RAG poisoning, prompt infiltration, and tool invocation.

Review these sources at each AI/agent/RAG milestone and after material incidents or architecture changes. Record the date, version, new techniques, changed controls, and regression tests. Framework coverage is not proof of resistance.

## 9. Current status and release gates

**Current implementation:** Guardian's shipped CLI is deterministic and read-only. It does not invoke LLMs, spawn agents, use RAG/embeddings, maintain cross-task agent memory, or execute PR-controlled code. Therefore the controls above are architecture requirements for future milestones, not evidence that Guardian currently detects or prevents all AI attacks.

**Before G5 (AI assistance):** threat-model review, untrusted-context contract, source-linked evidence, secret redaction, bounded context construction, provider/data-flow policy, model-output validation, and adversarial prompt-injection tests.

**Before G7 (agents/execution):** capability broker, action-bound approvals, independently enforced workspace isolation, default-deny network, credential separation, process/resource budgets, immutable task scope, cleanup verification, and multi-agent adversarial tests.

**Before any RAG or persistent memory:** source ACL and provenance model, immutable revision/hash binding, poisoning tests, cross-repository isolation, retention/deletion guarantees, and authoritative policy separation.

**Residual risk:** Adaptive attacks, unknown model behavior, provider compromise, shared upstream poisoning, and novel multimodal or tool-chain attacks cannot be eliminated by documentation or a static test suite. Guardian must remain conservative, minimize authority, expose uncertainty, and support rapid disabling of optional AI features.
