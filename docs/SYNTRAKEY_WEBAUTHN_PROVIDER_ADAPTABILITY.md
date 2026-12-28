# SyntraKey WebAuthn Provider Adaptability

Status: **architecture contract / design-only**. The provider-neutral backend API already exists, but the current adapter implementation still directly imports `webauthn-rs`. A provider replacement has not yet been implemented or verified.

## Objective

SyntraKey owns a stable, library-neutral WebAuthn contract. Upstream relying-party libraries are replaceable providers behind that contract.

Initial replacement candidate:
- `webauthn_rp 0.3.0`, declared MSRV Rust 1.86 and MIT OR Apache-2.0.

Future candidate:
- `structured-webauthn`, currently version 0.1.1, declared MSRV Rust 1.99 and Apache-2.0. Its upstream project says it originated from `webauthn_rp` but is now independently developed. It is pre-1.0 and its README says the MSRV may track stable Rust frequently.

These are current metadata snapshots, not permanent promises. Re-evaluate each exact release's manifest, dependency graph, feature flags, license files/notices, security advisories, supported targets, and release activity when considering adoption.

The purpose is not to commit SyntraKey to either library. The purpose is to ensure a later change in Rust MSRV, WebAuthn implementation quality, maintenance, security, licensing, or platform support does not force changes throughout Guardian or SyntraKey.

## Existing seam and remaining coupling

`syntrakey/backend-api` already defines a useful provider-neutral surface:

- `WebauthnBackend` for starting and finishing registration/authentication and cancelling ceremonies;
- `CeremonyId`, `UserHandle`, `CeremonyStart`, and `RegistrationRequest`;
- `RegisteredCredential` for the verified registration output;
- `AuthenticationVerification` as a read-only abstraction over an adapter-owned verification result;
- `BackendError` for generic, fail-closed error categories.

The public contract intentionally avoids upstream library types. Adapter-owned verification result fields remain private, are not cloneable or deserializable, and are only consumed by the private RP-service coordinator.

However, `syntrakey/backends/shared/adapter.rs` currently imports `webauthn_rs::prelude` types directly and compiles the same source against the two pinned `webauthn-rs` dependency lines. Therefore the host-facing API is library-neutral, but the implementation adapter itself is still tied to one upstream library family.

The replacement design must retain the existing public seam while moving library-specific state and conversions into separate provider-owned crates. Shared code may contain policy-neutral utilities only; it must not import a concrete provider's types.

## Target architecture

```text
Guardian / private RP-service coordinator
                 |
                 v
       syntrakey-backend-api
       stable internal contract
                 |
        compile-time binding
          /             \
         v               v
  provider-webauthn-rp   provider-structured-webauthn
  isolated manifest     isolated manifest
  isolated lockfile     isolated lockfile
  upstream types stay  upstream types stay
  inside this crate    inside this crate
```

The provider crates implement the same `WebauthnBackend` contract. The RP service must not import upstream library types, serialize provider-specific ceremony types, or branch its policy based on the chosen library.

Provider selection is a build-time decision. Do not dynamically load an arbitrary library or switch verifier implementations at runtime. The compiler selected for the actual build determines which providers are eligible; a separate versioned SyntraKey provider policy selects the preferred provider among eligible, verified candidates.

Rust version is an eligibility constraint, not a security verdict and not the sole selection criterion. A provider is not selected merely because its declared MSRV is satisfied.

## Compiler and provider compatibility policy

Each provider has its own Cargo manifest, lockfile, declared `rust-version`, feature set, and CI matrix. This is necessary because Cargo resolves each dependency graph before compiling the crate; a runtime selector or `build.rs` cannot reliably repair an incompatible resolved graph after the fact.

The build pipeline must:

1. Identify the exact Rust compiler that will build the final RP-service binary. Never select based only on the newest toolchain installed on the host.
2. Determine the provider candidates whose declared MSRV and dependency graph are compatible with that compiler.
3. Reject nightly, prerelease, unknown, or unsupported compiler output unless that exact toolchain is explicitly added to the supported policy.
4. Apply the explicit SyntraKey provider policy among eligible candidates. Prefer a candidate only after security, maintenance, compatibility, license, and functional gates pass.
5. Build the selected provider in its isolated package and include the selected provider identity in build and audit metadata.
6. Fail closed if no approved provider is compatible. Do not silently fall back to a weaker, unreviewed, or differently licensed implementation.

Current candidate metadata (must be checked again before implementation):

| Provider | Current package version | Declared MSRV | Declared license | Current decision |
|---|---:|---:|---|---|
| `webauthn_rp` | 0.3.0 | 1.86.0 | MIT OR Apache-2.0 | First candidate for isolated evaluation; not yet adopted |
| `structured-webauthn` | 0.1.1 | 1.99.0 | Apache-2.0 | Future candidate; do not adopt until maturity and security gates pass |

The `structured-webauthn` release's declared Rust 1.99 requirement is specific to version 0.1.1. Its own MSRV policy says it can track stable Rust; never hard-code 1.99 as a permanent compatibility boundary.

## Credential-state compatibility is a separate migration problem

The current durable-store schema persists opaque `credential_state` bytes but does not record a provider identity or provider-state format version alongside those bytes. These bytes must not be assumed to be portable between different RP libraries.

Changing the compiled provider can therefore make existing credential state unreadable even when the underlying WebAuthn credential ID and public key are logically compatible. A compiler/provider selection change must never silently reinterpret stored bytes using a different library.

Before switching providers with already enrolled credentials, design and implement an explicit versioned credential-state envelope, at minimum binding:

- stable provider identifier;
- provider credential-state format identifier/version;
- opaque provider-specific state bytes;
- an integrity binding to the credential identity and the owning principal.

The exact persistence schema and evidence-chain migration require a separate review. Do not add a provider tag casually to the current schema or change its canonical evidence payload without a migration/anti-rollback plan.

A provider migration must choose one of the following explicit strategies:

1. **Verified conversion:** import/export a canonical credential representation using a reviewed conversion path, preserving credential ID, public key, sign counter, BE/BS state, and all applicable metadata. Prove equivalence with adversarial tests.
2. **Controlled dual-provider transition:** keep the old provider available for credentials tagged to it while new credentials use the new provider. This must be an explicit, bounded build/deployment policy with no runtime provider guessing. The migration must define what happens when the old provider is removed.
3. **Re-enrollment:** revoke/retire old credential records and require fresh passkey enrollment when safe conversion is impossible. Make the user-visible recovery and account-access consequences explicit.

No migration may reset counters, discard backup eligibility/state, reactivate revoked credentials, bypass a trust epoch, or change credential ownership. A database backup or hash chain alone does not prove freshness; the independent anti-rollback anchor and recovery requirements remain mandatory.

## Provider contract tests

Every provider must pass the same backend-neutral contract suite. Provider-specific tests supplement, but never replace, the common suite.

Required positive and negative cases include:

- registration options, exact challenge extraction and byte-for-byte challenge binding;
- valid registration and malformed registration response;
- authentication options for exactly the expected credential;
- valid assertion and invalid signature;
- wrong RP ID, wrong origin, wrong challenge, and credential substitution;
- user-presence and mandatory user-verification behavior;
- sign-counter handling and the precise result mapping for zero/non-increasing counters;
- backup eligibility (BE) and backup state (BS), including invalid BS without BE;
- expired, reused, cancelled, and concurrently completed ceremonies;
- malformed, oversized, duplicate, and unknown response fields;
- credential-state tampering, provider-format mismatch, and cross-provider state rejection;
- stable error categories with no raw response, credential, or secret leakage;
- equivalent security outcomes across all approved providers.

Tests must prove that a cryptographically valid assertion consumes its ceremony even if a later Guardian policy decision denies it. The adapter must not issue grants, mutate authorization policy, or dispatch side effects.

## Adoption gates for any new provider

A candidate is eligible for implementation only after review of:

1. exact release/source commit, maintenance and release history;
2. WebAuthn specification coverage and documented security design;
3. cryptographic algorithm support and dependency graph;
4. Rust MSRV and all-target builds on the required compiler versions;
5. RustSec advisories, license compatibility, attribution and NOTICE obligations;
6. supported CPU/OS targets and native build requirements;
7. independent or upstream security review evidence where available;
8. full common contract tests and provider-specific adversarial tests;
9. credential-state migration and rollback/recovery plan;
10. reproducible isolated lockfile, CI evidence, and a documented rollback path.

A provider must not be enabled for production ingress or credential enrollment merely because its crate compiles.

## Incremental implementation sequence

1. Preserve `syntrakey/backend-api` as the only host-facing provider contract. Review any required additions in a separate API change.
2. Implement an isolated `webauthn_rp` provider crate and lockfile. Keep all `webauthn_rp` types, state, and serialization inside that crate.
3. Add the common contract test suite and run it against both the existing adapter and the candidate provider. The current adapter remains the behavioral oracle until differences are reconciled.
4. Compare exact security behavior, state formats, Rust MSRV, dependency advisories, licenses, and build portability. Do not weaken the common contract to accommodate a provider.
5. Only after parity and migration gates pass, select the provider for a new build policy while retaining a tested rollback path.
6. Evaluate `structured-webauthn` independently when its release maturity, MSRV, security posture, and operational evidence meet the same requirements. Do not treat it as a drop-in replacement just because it originated from `webauthn_rp`.
7. Keep Guardian's durable-store, coordinator, RP-service IPC protocol, approval gates, evidence model, and authorization policy unchanged by provider-specific implementation details.

## Current verified state and limitations

- The provider-neutral `backend-api` traits and opaque verification result boundary already exist.
- The current shared adapter still imports `webauthn_rs` directly and is not yet a provider-neutral implementation.
- The existing WebAuthn adapter has not been replaced by `webauthn_rp` or `structured-webauthn`.
- No provider-state envelope or cross-provider credential-state migration exists in the durable store.
- The current durable store does not record a provider ID or provider-state format version for credential bytes.
- The current `webauthn-rs` dependency graph has a license-policy conflict under the repository's present deny-by-default policy; the replacement candidate must pass the same policy and its own attribution review.
- The current RP service remains non-authorizing. There is no browser ingress, production credential enrollment, grant issuance, approval confirmation, or side-effect dispatch.
- This document is an architecture contract, not proof that either candidate has passed SyntraKey's tests or independent security review.

