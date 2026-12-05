# Syntra Guardian

**An open-source, model-agnostic AI development and governance agent for the Syntra ecosystem.**

Syntra Guardian is intended to become a dependable development partner that can understand project intent, inspect changes, review code, plan work, run approved verification, and assist with implementation under explicit human-defined constraints.

It is designed to support SyntraLang, Syntra Kernel, Syntra OS, and other repositories without requiring those projects to depend on Guardian.

> **SyntraLang defines the policy contract. The trusted host environment supplies authorization and enforcement. Syntra Kernel is one implementation of that trusted host—not a dependency required by SyntraLang.**

## Current status

**Project stage: foundation / implementation not yet verified.**

The first milestone is a read-only pull-request guardian with deterministic policy checks and evidence-backed reports. This repository does not yet provide a working autonomous coding agent, AI reviewer, sandbox, or production security product. Documentation describes intended design, not shipped capability.

## Design principles

- **Human authority:** maintainers retain final approval and merge authority.
- **Read-only first:** initial automation inspects changes; it does not execute pull-request code or modify repositories.
- **Trusted policy baseline:** a pull request cannot change the rules used to approve itself.
- **Least privilege:** minimal GitHub permissions, no secrets exposed to untrusted pull-request code, and no privileged execution of contributor code.
- **Evidence over assertion:** every reported check identifies its inputs, result, and limitations.
- **Model agnostic:** AI providers are optional adapters, not architectural dependencies.
- **Local-first and cost-aware:** deterministic checks first; local/open models where practical; paid services are never required.
- **Bounded autonomy:** future write-capable modes require isolated workspaces, explicit capabilities, resource limits, and auditable approval gates.
- **Independent usefulness:** Guardian can operate without SyntraLang, Syntra Kernel, or Syntra OS.

## Initial roadmap

1. **Read-only Guardian:** deterministic PR inspection, trusted policy loading, structured findings, and adversarial tests.
2. **AI-assisted review:** optional model adapters operating on bounded, sanitized evidence; AI findings remain advisory.
3. **Controlled coding agent:** isolated workspaces, explicit task scope, approved commands, bounded repair loops, and human approval before publishing changes.
4. **Multi-agent development:** independently scoped implementation, testing, security, and documentation roles with review separation.
5. **Syntra developer partner:** reusable integrations across Syntra projects and external repositories.

Each stage must be demonstrated and verified before the next stage is treated as available.

## Architecture direction

The intended system separates:
- **Guardian core:** orchestration, task state, findings, and lifecycle.
- **Policy and trust:** trusted policy sources, rule evaluation, and authorization boundaries.
- **Review:** deterministic analyzers first; optional AI review later.
- **Evidence:** provenance, check results, limitations, and machine-readable reports.
- **Host adapters:** GitHub and, later, local sandbox/execution adapters.

These are logical boundaries, not a commitment to create a large number of crates before the code justifies them.

## Security boundary

The initial GitHub integration must not execute pull-request code with privileged credentials. Policy must come from a trusted base revision or separately protected source, not from the proposed changes being evaluated. If the trusted policy cannot be loaded or verified, Guardian must fail closed and report that it could not evaluate the change.

A passing policy check is not proof that a host enforces operating-system, network, filesystem, provider, or data-residency restrictions. Those controls belong to the trusted host and must be independently verified.

## Development

The project is being bootstrapped. Build and test instructions will be added with the first executable Rust implementation.

See:
- [Roadmap](docs/ROADMAP.md)
- [Architecture](docs/ARCHITECTURE.md)
- [Security model](docs/SECURITY_MODEL.md)
- [Threat model](docs/THREAT_MODEL.md)
- [Policy model](docs/POLICY_MODEL.md)
- [Contributing](CONTRIBUTING.md)
- [Security reporting](SECURITY.md)

## License

MIT. See [LICENSE](LICENSE).
