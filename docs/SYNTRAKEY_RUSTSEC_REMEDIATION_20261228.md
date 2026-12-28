# SyntraKey RustSec dependency remediation — 2026-12-28

Status: **patch candidate and strict audit policy implemented; exact lockfile artifact and final CI verification pending**

## Scope

This work addresses RustSec findings observed in the first audit of the separately resolved SyntraKey RP-service and durable-store graphs. It does not change WebAuthn ceremony policy, credential state, authorization, or production deployment.

## Findings

- `rustix 1.1.2` was reported under `RUSTSEC-2026-0486` for an unsound zero-length xattr-buffer behavior. The durable-store crate is a direct user of rustix for host identity/filesystem operations.
- `chrono 0.4.46` was reported under `RUSTSEC-2026-0543` as unmaintained. It is an optional transitive package through `serde_with` in the current `webauthn-rs` dependency graph, not a direct dependency.

The previous audit used cargo-audit's default warning policy, so it returned success with two allowed warnings. That was not accepted as clean.

## Remediation

1. Pin the durable-store's direct rustix dependency to `=1.1.6`, the fixed version identified by the RustSec advisory.
2. Regenerate the durable-store Cargo.lock with Rust 1.89 in CI, then run formatting, check, tests and strict Clippy with Rust 1.89 and stable. Preserve the generated lockfile artifact for exact review and commit its actual bytes/fingerprint after verification.
3. Add `.cargo/audit.toml` with a strict `deny = ["warnings"]` policy.
4. Ignore only `RUSTSEC-2026-0543`, and only while the RP-service CI feature-tree guard proves that `chrono 0.4` does not enter the active, all-features RP-service graph. If that package becomes active, the guard fails before cargo-audit can apply the narrow ignore.
5. Run cargo-audit separately against both RP-service and durable-store lockfiles.

## License boundary

The same RP-service dependency graph still contains MPL-2.0 packages through `webauthn-rs`. The existing deny-by-default license policy continues to reject them. This remediation does not add an MPL exception or broaden the allowlist. The project-owned WebAuthn adapter contract and a separate MIT/Apache-2.0 replacement-verifier evaluation are tracked independently.

## Verification requirements

- Both Rust 1.89 and stable durable-store fmt/check/test/Clippy pass.
- RP-service lockfile hash check and Rust 1.89 format/check/test/Clippy pass.
- RP-service active feature-tree guard confirms no Chrono package.
- RustSec audits produce no remaining unapproved warnings.
- Existing deny-by-default license policy remains enforced.
- CodeQL Actions and Rust complete at the exact final PR head.

A CI command or generated artifact is not itself proof; only exact-head job outcomes and the committed lockfile/checksum establish verification.
