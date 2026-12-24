# SyntraKey Dual WebAuthn Backend Strategy

Status: **Isolated dependency probes and compiler-aware build dispatch implemented; production adapter integration remains incomplete.** This document does not claim that either WebAuthn verifier is integrated into the production request path.

## Goal

Preserve Guardian's Rust 1.88 MSRV while enabling the newer RustCrypto-backed WebAuthn verifier on Rust 1.89 and newer.

| Detected compiler | Backend family | Verifier line | Native prerequisite |
|---|---|---|---|
| Rust 1.88.x | OpenSSL | `webauthn-rs 0.5.5` | OpenSSL 3 development libraries |
| Rust 1.89+ | RustCrypto | `webauthn-rs 0.6.3` | No OpenSSL dependency from this verifier line |
| Below 1.88 | Unsupported | None | Build fails closed |

The selection is based on the compiler that will actually compile the selected backend, not on the newest toolchain installed on the machine.

## Cargo constraint and package boundary

Cargo resolves a package's dependency graph before compiling its Rust source. A `build.rs` script cannot safely choose between incompatible dependency versions after that resolution has occurred. Cargo features also do not provide a general mechanism for choosing a dependency version based on the active compiler.

Therefore the production integration must use **separate backend package manifests**, each with exactly one pinned `webauthn-rs` line. They must not be added as optional dependencies to the same root manifest if doing so causes Cargo to resolve both lines for the same package graph.

The shared SyntraKey verifier contract and policy belong in a backend-neutral interface. The backend adapters implement that interface. A small launcher detects the active compiler and invokes Cargo with exactly one backend manifest. Both adapters must feed the same normalized registration/assertion result into the same policy checks.

The current Guardian package remains at `rust-version = "1.88"`. The RustCrypto adapter is only built with Rust 1.89 or newer. This avoids silently raising the global MSRV.

## Selection rules

The selector:
- reads the version from the configured `RUSTC` executable (or `rustc` when unset);
- accepts stable Rust 1.88.x for the OpenSSL 3 backend;
- selects RustCrypto for stable Rust 1.89 and later;
- rejects compilers older than 1.88 and rejects unrecognized version output;
- does not silently fall back when OpenSSL 3 is missing;
- reports the selected backend and required verifier line for audit logs.

The selector is a build-time decision. The build wrapper dispatches Cargo to one isolated compatibility package manifest. A compiled executable does not dynamically change cryptographic backend when another Rust toolchain is installed.

## Security invariants shared by both adapters

Backend choice must not change:
- challenge generation, expiry, binding, and one-time consumption;
- RP ID and origin validation;
- signature verification and accepted algorithm policy;
- user-presence and user-verification requirements;
- credential lifecycle, revocation, trust epoch, and authorization-document checks;
- attestation policy and metadata trust configuration;
- error handling, audit events, or fail-closed behavior.

The prior physical YubiKey test verified a real registration and assertion with UP/UV and signature/RP/origin/challenge checks, but did not validate manufacturer attestation. That remains a separate policy gate; neither adapter may imply attestation trust unless explicitly configured and verified.

The two compatibility packages currently pin only their direct `webauthn-rs` version and expose a small identity marker. They are dependency-graph probes, not production verifier adapters. Separate lockfiles are not yet committed, so transitive dependency reproducibility remains an open gate before production use.\n\n## Validation plan

1. Unit-test compiler parsing and backend selection with fake compiler executables.
2. CI-test selector outcomes for Rust 1.87 (reject), 1.88 (OpenSSL), 1.89 (RustCrypto), and a later stable compiler (RustCrypto).
3. Build and test the OpenSSL adapter with Rust 1.88 and OpenSSL 3 installed.
4. Build and test the RustCrypto adapter with Rust 1.89+.
5. Run the same backend contract tests against both adapters.
6. Verify dependency trees independently and prove the OpenSSL adapter is absent from the RustCrypto graph and vice versa.
7. Only then connect the selected adapter to the production WebAuthn handler.

## Current checkpoint

- Guardian global MSRV remains Rust 1.88.
- Existing challenge-state prototype remains isolated and is not a production WebAuthn handler.
- This branch introduces the selector prototype and design contract only.
- No WebAuthn dependency has been added to Guardian's root Cargo manifest.
- No PR is merged by this checkpoint.
