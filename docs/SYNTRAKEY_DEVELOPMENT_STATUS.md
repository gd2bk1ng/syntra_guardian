# SyntraKey Development Status

**Status: IN PROGRESS — CANDIDATE WORK ONLY; NOT MERGED TO `main` AND NOT SHIPPED.**  
**Snapshot:** 2026-12-28 (America/Toronto); GitHub workflow timestamps are UTC.  
**Guardian `main` baseline:** `7b1da563e982882f03ad2336f3199bb7a287757d`.

This document separates verified test evidence from code that remains in open pull requests. It is an engineering checkpoint, not a production-security assessment, certification, or claim of complete WebAuthn support.

## What is on `main`

Syntra Guardian's shipped `main` implementation remains the bounded, deterministic, read-only GitHub pull-request reviewer described in the root README. The current SyntraKey WebAuthn provider, RP-service, durable-store, and hardware-acceptance work described below remains in open draft pull requests. It is not part of the merged product baseline.

The only merge made during this checkpoint was the independent dependency update PR #160. It changed the locked `libc` version from 0.2.191 to 0.2.192 and landed at `7b1da563e982882f03ad2336f3199bb7a287757d`. Its exact-head Guardian CI, Debian 13 installation lifecycle, RustSec, third-party license-policy, and CodeQL workflows completed successfully. This merge did not include SyntraKey implementation code.

## Verified hardware and browser evidence

The maintainer completed the isolated physical Firefox ESR + YubiKey acceptance procedure on the Debian 13 Syntra OS test machine. The recorded outcome was:

`PHYSICAL FIREFOX + YUBIKEY PROVIDER ACCEPTANCE: PASS`

The observed test covered native browser registration and authentication ceremonies through the isolated candidate bridge, authenticator User Presence and User Verification (UP+UV), provider-side signature verification, the expected relying-party/origin/challenge bindings, wrong-challenge rejection, replay rejection, and a signature counter value of 3.

Important scope limits:

- The physical test used a Yubico Security Key 5C NFC and Firefox ESR against the isolated candidate bridge. It does not establish that a production SyntraKey RP service has been selected or deployed.
- Chromium coverage uses a virtual CTAP2 authenticator. It is software conformance evidence, **not** physical Chrome/YubiKey acceptance.
- This is not FIDO certification, an independent cryptographic review, or proof of production readiness.
- The dedicated test credential remains on the authenticator. The key only needs to be connected when performing a ceremony; it does not need to remain plugged in between uses.

## Open SyntraKey pull-request stack

The following PRs are open draft work, not merged capabilities. The PRs form a dependency chain; a green downstream head does not make its unmerged base safe to bypass.

| PR | Scope | Exact-head CI readback | State |
|---|---|---|---|
| #154 | `structured-webauthn` compatibility/security spike | Four recorded workflows successful | Open / draft |
| #155 | Provider-neutral WebAuthn conformance harness | Provider Conformance, Guardian CI, CodeQL, and license policy successful | Open / draft; based on #154 |
| #156 | Isolated `webauthn-rs` provider adapter | Four workflows successful; RP-service workflow fails on stable job at its license gate | Open / draft; based on #155 |
| #157 | `structured-webauthn` backend-adapter evaluation | Four recorded workflows successful | Open / draft; based on #156 |
| #158 | Chromium virtual-authenticator conformance | Four recorded workflows successful | Open / draft; based on #157 |
| #159 | Concurrent ceremony isolation, capacity, and expiry tests | Five recorded workflows successful | Open / draft; based on #158 |
| #161 | Firefox physical YubiKey acceptance harness | Four recorded workflows successful; physical acceptance is a separate manual test | Open / draft; based on #159 |
| #162 | Verify durable-store integrity and evidence chain before returning a handle | Five of six workflows successful; RP-service stable job fails at its license gate | Open / draft; based on #161 |

PR #160 is intentionally excluded from this stack: it was an independent dependency-only change merged directly to `main`.

### License-policy blocker — do not waive

PR #156 introduces the `webauthn-rs` 0.6.3 dependency path, which includes `webauthn-rs-proto` 0.6.3 declaring `MPL-2.0`. The dedicated RP-service license check rejects that expression because it is not in the project's approved license allowlist. The same inherited dependency causes the stable RP-service license step to fail on PR #162.

On PR #162 exact head `6cc7a8b1df835bb02219c23cbce6f8ba604cca14`, the failed job was `Rust stable RP service`, step `Enforce RP-service dependency license policy`. The Rust 1.89 RP-service job and the other five PR #162 workflows succeeded. Formatting, check, tests, and Clippy in the stable job were skipped after the license gate failed.

The separate repository-wide Third-party License Policy workflow passing does not override this RP-service-specific dependency-graph gate. **Do not add MPL-2.0 to the allowlist or create a broad exception merely to turn CI green.** Resolve the provider/license decision first, then re-evaluate the dependency stack and exact-head checks.

The `structured-webauthn` 0.1.1 candidate is Apache-2.0 and reports Rust 1.99 MSRV in its evaluation branch. It remains evaluation-only: no production provider has been selected, and its dependency, API, security, and compatibility review must remain separate from the stable provider-neutral adapter contract.

## Durable-store and security boundaries

PR #162 moves SQLite structural-integrity and complete local evidence-chain verification into the durable-store open/initialize boundary. Its branch includes a tamper/reopen regression test and documents that local chain validation does not establish freshness. This change is not merged to `main`.

The source audit identified the following residual limits:

- **Independent anti-rollback is absent (high-severity production blocker).** The local evidence chain uses unkeyed SHA-256. It can detect internal edits and chain discontinuities, but it cannot prove freshness against a valid older database replacement or valid suffix truncation without an independent trusted checkpoint.
- **External anchor protocol is design work only.** The next design needs a backend-neutral atomic durable compare-and-advance contract, explicit pending/committed state, readback, idempotent crash reconciliation, fail-closed startup, and an offline recovery/rebootstrap procedure. The SQLite transaction and an external anchor cannot be assumed to commit atomically.
- **TPM suitability is unverified.** A TPM device node is present on the Debian 13 test host, but TPM capabilities were not queried. No TPM backend has been selected. Do not assume the available TPM exposes a suitable durable monotonic or compare-and-advance primitive.
- **Filesystem durability and power-loss behavior are unverified.** WAL and `synchronous=FULL` are configuration choices, not proof of crash consistency on every filesystem, controller, or storage device. Crash/power-loss, backup/restore, anchor-loss, and stale-restore acceptance tests remain outstanding.
- The candidate `SWA1` envelope is an evaluation structure, not an authenticated durable persistence or IPC format. It is not integrated into the store or RP-service.
- The RP service remains non-authorizing. No grant issuance, credential migration, production provider selection, privileged action, or side-effect dispatch is enabled by these PRs.

No production-readiness, rollback-resistance, FIDO-certification, SOC 2, or independent-security-assurance claim is supported by this checkpoint.

## Machine and toolchain inventory

A consolidated read-only inventory was run on both connected machines on 2026-12-28. These are point-in-time host observations, not claims that the repositories are synchronized or that a given build has been run locally.

| Role | Host | OS / kernel | Resources and toolchain | Security hardware observations |
|---|---|---|---|---|
| Development host | `gd2bk1ng-Alice-Key` | Linux Mint 22.3 (Zena), kernel `7.0.0-56-generic`, amd64 | 7.6 GiB RAM; Rust 1.99.1 active; Rust 1.89.0 also installed | No `/dev/tpm*` node appeared in the read-only inventory; `tpm2_getcap` is not installed |
| Syntra OS test host | `syntra` | Debian GNU/Linux 13 (Trixie), kernel `6.12.117+deb13-amd64`, amd64 | 3.7 GiB RAM; Rust/Cargo not installed | `/dev/tpm0` is present; `tpm2_getcap` is not installed, so TPM capabilities remain unknown |

The inventory confirms that the development host is currently Linux Mint 22.3 and the separate Syntra OS test host is Debian 13. Keep those environments distinct. The Debian test host is memory-constrained, so future native verification there should avoid heavyweight builds and should use bounded tests or prebuilt, checksum-verified test artifacts where appropriate.

**Local repository alignment remains UNVERIFIED.** The Git-discovery fragment in the consolidated inventory command had a shell-quoting error. Its checkout paths, HEADs, branch/upstream refs, and dirty-state output are invalid and must not be used to infer that any local repository is clean, present, or synchronized with GitHub. Re-run that inventory with corrected quoting when remote inspection capacity is available; preserve any dirty work before fetching, rebasing, or changing branches.

## Required next steps

1. Resolve the provider and license decision without weakening the approved license policy. Keep the provider-neutral adapter boundary stable.
2. Reconcile and validate the stacked PR bases in dependency order. Require fresh exact-head workflows for every rebased commit; do not merge a green leaf over an unresolved base.
3. Complete a design review for an independent rollback anchor only after the actual Debian test-host TPM capabilities are established. Keep anchor implementation separate until its failure and recovery contract is testable.
4. Add filesystem-specific crash/restart, backup/restore, stale-restore, and anchor-loss tests before treating the durable store as production-safe.
5. Keep physical Chrome/YubiKey acceptance separate from Chromium virtual-authenticator conformance.
6. Re-establish the local Git working-tree and branch checkpoints on both machines before syncing or modifying local repositories.

The safe current state is: physical Firefox/YubiKey candidate acceptance is verified; several isolated test suites pass on their recorded PR heads; the provider/license dependency chain is blocked; independent anti-rollback and storage crash durability remain open; and the SyntraKey work is not shipped on `main`.
