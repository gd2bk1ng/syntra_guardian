# SyntraKey Development Status

**Status: IN PROGRESS — CANDIDATE WORK ONLY; NOT MERGED TO `main` AND NOT SHIPPED.**  
**Snapshot:** 2026-12-28 (America/Toronto); GitHub workflow timestamps are UTC.  
**Guardian `main` baseline at latest checkpoint:** `6d495a26a2cab0b99d0c639b2651987d34a0947f`.

This document separates verified test evidence from code that remains in open pull requests. It is an engineering checkpoint, not a production-security assessment, certification, or claim of complete WebAuthn support.

## What is on `main`

Syntra Guardian's shipped `main` implementation remains the bounded, deterministic, read-only GitHub pull-request reviewer described in the root README. The current SyntraKey WebAuthn provider, RP-service, durable-store, and hardware-acceptance work described below remains in open draft pull requests. It is not part of the merged product baseline.

The current Guardian documentation/dependency baseline includes PR #160 (the independent locked `libc` 0.2.191 to 0.2.192 update), PR #163 (hardware/security/environment checkpoint), PR #164 (full open-PR ancestry and provider comparison), PR #165 (external rollback-anchor protocol design), and PR #166 (reproduced exact-lock `webauthn_rp` RustSec blocker). PR #163 merged as `b418b3db1413ec98304f930e9ea97b2f5a5d1756`; PR #164 as `2922ff480bd05eaf6609685e2da5da16223b4154`; PR #165 as `8de3a3463a154375ebe2d8ad80081fbd29212e24`; PR #166 as `b6ec7313e3effcb08d43129a527b2e7120854525`. Exact-head and post-merge CI, MSRV, license, and CodeQL checks passed. These were dependency/documentation changes only; they did not merge SyntraKey implementation.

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

The following PRs are open draft work, not merged capabilities. The PRs in this table are the latest provider/conformance acceptance tail of a much larger, still-open prerequisite tree. Their linear dependency order is exact for this tail; see the ancestry section below before rebasing or merging. A green downstream head does not make an unmerged ancestor safe to bypass.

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

### Provider candidate comparison — all evaluation-only

The provider options have different independent blockers. A successful isolated evaluation is not a production provider selection.

| Candidate | Evaluation evidence | Current blocker / adoption gate |
|---|---|---|
| `webauthn_rp 0.3.0` | Isolated API probe passed Rust 1.88 and stable formatting, check, tests, and Clippy. Candidate-specific `cargo-audit` 0.22.2 scanned the exact generated 115-dependency lockfile in run `52453826353` (PR #150 head `f3bb7b8b6ff17ece839f34ba90631594d89e6bba`; lock SHA-256 `adea1db2f84f0891cac1c90a7fe4d65e00727a2c8d5fb5689b3920d5709748ce`) and failed with three advisories. | **NOT APPROVED as currently resolved.** `crypto-bigint 0.5.5` / RUSTSEC-2026-0387 enters via `elliptic-curve 0.13.8` and `p256 0.13.2` / `p384 0.13.1`; `curve25519-dalek 4.1.4` / RUSTSEC-2026-0620 enters via `ed25519-dalek 2.2.0`; `rsa 0.9.10` / RUSTSEC-2023-0071 is a direct `webauthn_rp 0.3.0` dependency. Cargo-audit reports fixed-version floors of `crypto-bigint >=0.7.6`, `curve25519-dalek >=5.1.0`, and `rsa >=0.10.0`. Do not suppress or allowlist these findings to make the candidate green. The 16-byte challenge still requires a bounded variable-length provider-neutral raw-challenge contract (minimum 16 bytes) while retaining the fixed 32-byte durable digest. |
| `webauthn-rs 0.6.3` | The provider branch compiles and the Rust 1.89 RP-service job passes its source checks. The stable RP-service job reaches dependency license enforcement. | The RP-service stable license gate rejects MPL-2.0 crates in this dependency family (including `webauthn-rs`, `webauthn-rs-core`, `webauthn-attestation-ca`, and `crypto-glue`; PR #162 also reports `webauthn-rs-proto`). Do not allowlist MPL-2.0 simply to merge this provider. |
| `structured-webauthn 0.1.1` | PR #154 stable exact lock SHA `dba1a5efd83378e3494a1063e9d428a2da524a5359d4e6451fcba130c879d7a3` (105 deps) passed cargo-audit 0.22.2, SPDX/license evidence, format/check/test/Clippy; Rust 1.99 checks passed. PR #157 current exact head `f509248a645699ea79988fed352b2a9132899342` generated a 122-dependency stable lock SHA `dbb5d20a84494c0914ed75d0c94b41a827c53f044308dca23625834239f2cbea`; exact-lock audit/SPDX/license evidence, stable and Rust 1.99 format/check/test/Clippy, Guardian stable/Rust 1.88 CI, and CodeQL Rust/Actions all passed. The adapter verifies W3C `fmt=none` and packed ES256 self-attestation registrations plus signed assertions and protocol-negative cases. | Apache-2.0 plus upstream NOTICE must be preserved. Declared MSRV is Rust 1.99, above the RP-service Rust 1.89 target; it is pre-1.0. The suite remains isolated evaluation evidence: physical Firefox/Chrome acceptance using this backend, production RP-service integration, broader provider-neutral conformance, and the service-only MSRV decision remain outstanding. Guardian core MSRV must not be raised implicitly. This does not select it for production. |

The #150 RP-service stable failure is **not evidence that the isolated `webauthn_rp` crate itself is MPL-licensed**: the job audits the RP-service dependency graph inherited from the parent stack and shows the `webauthn-rs` MPL-2.0 chain. Keep the isolated candidate's security audit and the service's inherited license failure as separate findings.

### Exact-lock RustSec audit evidence — `webauthn_rp 0.3.0`

The isolated candidate evaluation workflow #150 was extended to install pinned `cargo-audit 0.22.2` and scan the candidate package's generated lockfile rather than the RP-service/root lockfile. Workflow run `52453826353` on PR head `f3bb7b8b6ff17ece839f34ba90631594d89e6bba` generated a 115-dependency lockfile with SHA-256 `adea1db2f84f0891cac1c90a7fe4d65e00727a2c8d5fb5689b3920d5709748ce`. The lockfile was preserved as artifact `18115019765` (ZIP SHA-256 `2fb1df01513076aee96616aba2113d04dcb5aad1faf3eefebb9e22cbb95e5d31`). The audit failed with:

- `crypto-bigint 0.5.5` — RUSTSEC-2026-0387, multiple timing-variability findings in operations intended to be constant-time; audit fixed-version floor: >=0.7.6. Reverse path: `syntrakey-webauthn-rp-evaluation` -> `webauthn_rp 0.3.0` -> `p256 0.13.2` / `p384 0.13.1` -> `elliptic-curve 0.13.8` -> `crypto-bigint 0.5.5`.
- `curve25519-dalek 4.1.4` — RUSTSEC-2026-0620, AVX-512 scalar-multiplication arithmetic issue; audit fixed-version floor: >=5.1.0. Reverse path: `syntrakey-webauthn-rp-evaluation` -> `webauthn_rp 0.3.0` -> `ed25519-dalek 2.2.0` -> `curve25519-dalek 4.1.4`.
- `rsa 0.9.10` — RUSTSEC-2023-0071, Marvin timing side-channel / potential key recovery (medium severity); audit fixed-version floor: >=0.10.0. Reverse path: `syntrakey-webauthn-rp-evaluation` -> `webauthn_rp 0.3.0` -> `rsa 0.9.10`.

The provider API probe's Rust 1.88/stable formatting, check, tests, and strict Clippy passed before the audit. The audit failure is an independent security blocker. A later PR #150 branch edit adds inverse dependency-tree commands to the workflow, but no fresh run has validated that later step; the reverse paths above were derived from the preserved exact candidate Cargo.lock artifact. PR #150 also remains stale against its prerequisite branch and is not mergeable. Do not select this provider without a clean exact-lock audit under project policy; no advisory was waived.

### Structured candidate exact-lock evidence and version boundary

The isolated `structured-webauthn 0.1.1` candidate has positive candidate-specific supply-chain evidence, distinct from its open MSRV and protocol-integration gates:

- PR #154 workflow run `52207375695`: stable generated lock SHA-256 `dba1a5efd83378e3494a1063e9d428a2da524a5359d4e6451fcba130c879d7a3` (105 crate dependencies). The stable job passed cargo-audit 0.22.2, deny-by-default SPDX policy, third-party license-text generation, formatting, check, tests, and Clippy. Rust 1.99.0 formatting/check/test/Clippy also passed.
- PR #157 workflow run `52213697628`: stable generated lock SHA-256 `c19edafbbb8191a41f5fffdb8a0184ad5f9d4f75a7e398a315530d252cf3d5eb` (121 crate dependencies). The stable job passed exact-lock cargo-audit 0.22.2, SPDX policy, license evidence, formatting, check, tests, and Clippy; Rust 1.99.0 checks and CodeQL passed. The archived exact lockfile contains `pin-project-lite 0.2.19`.
- A log warning for `pin-project-lite 0.2.17` occurred while Cargo installed the `cargo-audit` tool itself, before the candidate audit step; it was not present in the preserved candidate lockfile and is not a candidate dependency finding.
- Docs.rs records `structured-webauthn 0.1.1` as Apache-2.0, Rust 1.99.0, released 2026-11-23, with dependency lines `ed25519-dalek ^3.0.0`, `p256 ^0.14.0`, `p384 ^0.14.0`, `rsa ^0.10`, and `ml-dsa ^0.1.1`.
- Source review of PR #157 confirms the intended algorithm restriction is already implemented: `CANDIDATE_ALGORITHMS` removes ML-DSA-44/65/87, EdDSA, ES384, and RS256; the registration-options test asserts exactly one `pubKeyCredParams` item, ES256 (`alg=-7`); and credential-envelope decode rejects non-P-256 stored public keys.

This makes `structured-webauthn` the stronger **evaluation candidate** from current exact-lock audit evidence, not an approved production provider. Its Rust 1.99 MSRV, pre-1.0 API stability, upstream NOTICE, physical Firefox/Chrome acceptance using this backend, production RP-service integration, and broader provider-neutral conformance remain adoption gates. A service-only MSRV change must be assessed independently; Guardian core MSRV must not be raised implicitly.


### Signed ceremony fixture verification — PR #157 exact head

PR #157 exact head `10edae61ac760afb8433c2184c137c8b3728b9ae` extends the isolated provider tests using the public W3C WebAuthn Level 3 ES256 vectors. The fixed P-256 key material is test-only under `#[cfg(test)]` and must never be reused as a real credential.

- Verifies a W3C `fmt=none` ES256 registration response through the candidate library's flattened custom JSON parser and fresh registration ceremony state.
- Verifies a **packed ES256 self-attestation** registration: the fixture constructs authenticator data with UP+UV+AT, the W3C test AAGUID/credential ID and matching P-256 COSE key, then signs `authenticatorData || SHA256(clientDataJSON)` and embeds the DER signature in a CBOR `fmt=packed`, `alg=-7` attestation statement.
- Verifies a signed ES256 assertion against the fresh challenge and `example.org` RP ID/origin, including UP+UV, backup eligibility/state (`BE`/`BS`), and signature counter; repeated counter reuse is rejected.
- Negative fixtures reject an unsupported EdDSA COSE algorithm (`alg=-8`), wrong origin, corrupted assertion signature, missing user-verification flag, wrong challenge, wrong RP-ID hash in authenticatorData, missing User Presence, and signature-counter reuse.
- Provider workflow run `52466006062` passed stable and Rust 1.99 format/check/test/Clippy; exact-lock cargo-audit 0.22.2, SPDX policy, and third-party license evidence passed against 122 dependencies (lock SHA-256 `dbb5d20a84494c0914ed75d0c94b41a827c53f044308dca23625834239f2cbea`; artifact #18122286788, ZIP digest `sha256:85948d2647a52bdc136fa96b1b14bf5b93948c1f5c60770695dd71676b46d480`). Guardian CI run `52466006039` passed stable and Rust 1.88; license workflow `52466006052` and CodeQL Rust/Actions run `52466006037` passed.

This is isolated provider test evidence, not physical authenticator/browser acceptance, independent security review, or production RP-service acceptance. PR #157 remains draft and unmerged on a stale parent branch. The test-only W3C private key must never be reused outside fixtures.

No provider is currently selected for production. The durable store, RP-service protocol, authorization policy, and credential-state persistence must remain independent of any concrete WebAuthn library.


The `structured-webauthn` 0.1.1 evaluation candidate has positive exact-lock audit and license evidence, but remains evaluation-only. The adapter explicitly narrows the registration algorithm list to ES256 and rejects non-P-256 credential keys. The current PR #157 head also passes packed ES256 self-attestation registration plus W3C `fmt=none` registration and signed-assertion fixtures, with negative algorithm/origin/signature/UV/challenge/counter tests; physical Firefox/Chrome acceptance using this provider remains outstanding.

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


## Broader open-PR ancestry and branch synchronization

**Readback:** 2026-12-29 UTC. All PRs below were still open at the time of inspection. This section describes branch ancestry, not merge approval or implementation acceptance.

The current provider/conformance/physical-acceptance path is not an independent stack beginning at PR #154. Its principal upstream dependency path is:

`#119 → #123 → #124 → #125 → #126 → #129 → #127 → #132 → #133 → #135 → #136 → #137 → #138 → #139 → #140 → #141 → #142 → #143 → #144 → #145 → #147 → #150 → #153 → #154 → #155 → #156 → #157 → #158 → #159 → #161 → #162`

This path begins from the separate branch `architecture/syntrakey-foundation-b0-amendment` (the base reported by PRs #118, #119, and #120), not directly from current `main`. The branch/PR ancestry was read from GitHub PR base/head references; it does not establish that all ancestor changes are independently correct, reviewed, or merge-ready.

Parallel or sibling branches observed in the same tree:

- PR #118 is physical-authenticator documentation on the foundation branch. PR #120 is the dual-WebAuthn-backend architecture on that same base; #121 and #122 extend the #120 path, and #152 is another bounded-challenge branch based on #120.
- PR #128 is a separate atomic-authorization design branch based on #126; PR #129 is the atomic-authentication implementation branch based on #126 and is the parent used by #127.
- PR #131 is a documentation sibling of #132 under #127. PR #134 is a test branch under #133; #135 is the Linux transport branch selected by the main ancestry path.
- PR #146 is a documentation sibling of #147 under #145, and PR #148 extends #146. PR #149 is another provider-architecture document under #147. PR #150 is the provider-compatibility spike under #147; #151 and #153 are separate bounded-challenge descendants of #150, with #153 used by the later #154 path.
- PR #151 was reported non-mergeable at readback. It must not be force-merged or treated as equivalent to #153 without a patch/ancestry comparison.

### Stale-parent observations

Several child PR base snapshots do not match the currently reported head of their named parent branch:

| Child PR | Named parent branch | Child's reported base SHA | Parent PR's current reported head |
|---|---|---|---|
| #149 | PR #147 branch | `185d77988ef01291b30903876edb5f0e7afaad2b` | #147 `5add45530158959cc09eb6818ad68836fdf937bf` |
| #150 | PR #147 branch | `d8941632054c1a8b77c4de685861915bf2e8c608` | #147 `5add45530158959cc09eb6818ad68836fdf937bf` |
| #151 | PR #150 branch | `a5a994df9dc952857f444a715bcc6ecec6b5ed90` | #150 `4807aef32baf020a515722c906e452a79134961a` |
| #153 | PR #150 branch | `a895f6c73e9253c44da93fe5bc424db4f3d180a9` | #150 `4807aef32baf020a515722c906e452a79134961a` |

These differences are concrete rebase/synchronization work, not proof of code defects. Do not assume a child includes the parent's latest commits. Before accepting a child, compare its patch to the intended parent, preserve unique commits, rebase in dependency order, and run fresh exact-head CI. PR #154 currently reports its base at PR #153's current head; the later #154 → #155 → #156 → #157 → #158 → #159 → #161 → #162 tail is internally aligned by the currently reported base/head SHAs.

### Current-main divergence

Guardian `main` advanced from `7d52b5d6119e9beeeeed3bf32d665c5f89a4919b` through the independent PR #160 dependency update (`7b1da563e982882f03ad2336f3199bb7a287757d`) and the documentation merge PR #163 (`b418b3db1413ec98304f930e9ea97b2f5a5d1756`). The older SyntraKey foundation ancestry has not been reconciled onto that current `main` baseline. The independent read-only dashboard PR #117 also remains open/draft and is based on the earlier `7d52b5d...` main snapshot.

This makes the current stack **BLOCKED for broad merge/rebase** until its root, sibling branches, duplicate/parallel paths, and stale parent references have been reconciled. The inherited MPL-2.0 RP-service dependency failure in #156/#162 is an additional independent blocker. Do not close or discard these branches in bulk: first inventory unique commits and patch equivalence, then record an explicit disposition for each branch.

The correct next sequence is to establish a clean, preserved local Git inventory on both hosts; identify the actual foundation/root branch and common ancestor; compare patch-equivalence for sibling branches; select the canonical provider and challenge-contract path; replay the selected commits onto current `main` in dependency order; rerun exact-head tests/security/license checks; and only then decide which redundant or superseded PRs may be closed. Remote host quota is currently reserved until its reset, so no local alignment or Git mutation is claimed in this checkpoint.


## External rollback-anchor protocol — design checkpoint (2026-12-29)

**Status: DESIGN ONLY. No implementation or hardware backend selected.**

- Protocol document: [External Rollback-Anchor Protocol](SYNTRAKEY_ROLLBACK_ANCHOR_PROTOCOL.md), initial branch `docs/syntrakey-rollback-anchor-protocol-20261229`.
- The central protocol decision is pending-before-local-commit: durably record the exact candidate in the independent anchor before committing the SQLite transaction. Then verify the complete local chain, advance/read back the anchor, finalize local checkpoint metadata, and only then return success.
- This avoids a gap where SQLite has committed a security mutation but the independent anchor is still old; restoring the previous SQLite image in that gap would otherwise erase evidence that the mutation had occurred.
- Startup reconciliation fails closed for stale/ahead/mismatched local state, unavailable/replaced anchors, and unmatched pending intents. It does not auto-abort an unmatched pending operation.
- The spec requires a non-mutating pre-migration inspection path, migration-as-anchored-transition, exact event-batch prediction, full security-mutation evidence coverage, readback/idempotency, and crash/fault-injection tests.
- A TPM counter alone is explicitly insufficient. The actual Debian 13 TPM capabilities remain unverified; no anchor adapter has been built.
