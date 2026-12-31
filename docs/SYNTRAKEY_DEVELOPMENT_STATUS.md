# SyntraKey Development Status

**Status: IN PROGRESS — a deterministic in-memory rollback-anchor reference model is now merged for testing; production WebAuthn provider/RP-service integration and a durable hardware-backed rollback-anchor backend remain unimplemented. No production provider is selected and no SyntraKey RP service is shipped.** Read-only inventory, protocol documentation, and reference-model work do not enable production authorization or hardware mutation.  
**Snapshot:** 2026-12-30 (America/Toronto); GitHub workflow timestamps are UTC.  
**Guardian `main` baseline:** `1529f599f85a69f8d2807d1fe24ca4c9fee2b44c`.

This document separates verified test evidence from code that remains in open pull requests. It is an engineering checkpoint, not a production-security assessment, certification, or claim of complete WebAuthn support.

## Current resume checkpoint — 2026-12-30 (supersedes stale status statements below)

- **Guardian main:** PR #181 (deterministic in-memory rollback-anchor reference model) merged by rebase at `55aea5a271897b0a846e2fc36edb3d7e8c943490`, from exact PR head `a7d94ddab9f5359832f823cd4d3a76b0eb6e62ec`. The model workflow (stable + Rust 1.88), Guardian CI, CodeQL, and Third-party License Policy all completed successfully on the exact PR head. PR #180's TPM 1.2 counter evaluation remains in the ancestry. No local checkout synchronization is claimed.
- **Guardian PR #182:** the documentation-only TPM identity/TSS-dispatch/auth-session evaluation merged by rebase at `30ded4158cdeae53d226f7f7ad9792d65e3f5b06`, from exact PR head `be1874bb265812d83a0223b6d8c36337813531ca`. Guardian CI (including stable and Rust 1.88), CodeQL Rust/C++/Actions, and Third-party License Policy all passed on that exact head (workflow runs `52689444150`, `52689444161`, and `52689444124`).
- **Guardian PR #183:** documentation-only TPM counter auth-session findings merged from exact PR head `938ec741bed4dc194948f1b4e4629c845e7225a9` at `0fd6b57d2eb5293e7925a28da9aeb749dd336b0a`. The post-merge Guardian CI #1178, CodeQL #902, and Third-party License Policy #751 completed successfully on the merge commit.
- **PR #162 — draft, unmerged:** head `4c57d9c7d9ba57f4b8804c8ac5a5eb33dd68006a`, based on PR #161 head `528daff3bb7efb6f946e7ee343284f6ce9b4fc58`. Durable Store workflow #84 passed Rust 1.89/stable formatting/check/tests/Clippy/audit; Guardian CI, Debian 13 acceptance, CodeQL, and repository license policy passed. Rust 1.89 RP-service format/check/test/Clippy passed. Stable RP-service failed only at its MPL-2.0 dependency license gate. Schema v4 binds the full credential record to evidence snapshots; this improves local tamper detection but is **not** independent anti-rollback.
- **PR #169 — draft, unmerged Passki 0.5.1 evaluation:** head `0ac8953967b289819c468a6f406435247b2f1614`, based on PR #156 head `ba3b2f51cb97f80f50f8d9e939d70ef0b317020e`. Provider workflow #14 passed Rust 1.89 and stable format/check/17 tests/Clippy, RustSec audit, strict SPDX/license evidence, Firefox harness JS syntax, and memory-only bridge build/package. Guardian CI and CodeQL Rust/Actions passed. Manual Firefox ESR + physical YubiKey acceptance on the actual Debian 13 target has **NOT RUN**. [Bridge artifact](https://github.com/gd2bk1ng/syntra_guardian/actions/runs/52631579610/artifacts/18191616347); ZIP SHA-256 `eea4f97163ae139bcd5716b3c39fefb6192c59f6b8f76bd5b3b417447f6d5a74`.
- **Provider/license decision:** PR #156's current RustCrypto adapter depends on `webauthn-rs 0.6.3` and its MPL-2.0 dependency chain. Do not weaken `deny.toml`. Passki is an Apache-2.0 evaluation alternative, not a production selection.
- **Rollback anchor / test host:** The separate Debian 13 Syntra OS test host's read-only TPM 1.2 query is VERIFIED (`available_counters=3`, `maximum_counters=4`, `active_counter_id=0x033C55B0`, minimum increment interval `0` tenths of a second). The Lenovo ThinkPad T440p (20AN0069US) SMBIOS Type 134 OEM record reports vendor ID `STM ` (STMicroelectronics); no standard Type 43 TPM Device record appeared in the complete supplied inventory. Exact TPM part, silicon revision, and TPM firmware remain unknown; BIOS firmware revision `1.12` is not TPM firmware. TSS inspection found the Debian TSP declaration/export `Tspi_TPM_ReadCounter` and TCS header declarations for the five `Tcsip_*` counter operations. TSS 1.2 specifies those TCS-level TPM-call operations with C and IDL definitions and requires create/increment/release to be restricted to platform-owner-authorized use. Debian Trixie's packaged `tcsd(8)`/`tcsd.conf(5)` pages (source package `trousers 0.3.15-0.4`) confirm `remote_ops` applies to non-local hosts and localhost connections default to any ordinal; unset `remote_ops` is not local application isolation. A downloaded `trousers-dbg 0.3.15-0.4` package supplied a debug file with the exact same GNU Build ID as the staged Debian `tcsd` binary (`60dec3db42606ec86726c707d952b274ef50ad75`). Its symbol table contains all five `tcs_wrap_*Counter` RPC handlers and all five `TCSP_*Counter_Internal` implementations, verifying counter-dispatch code inclusion in that exact packaged binary. Runtime RPC reachability, local socket access controls, effective command filtering, owner-secret/session custody, runtime AUTH1 behavior, and caller policy remain UNVERIFIED. The shared single-threaded TCS provides platform-wide TPM command serialization, but is not SyntraKey-exclusive and does not make multi-call anchor/store transitions transactional; per-operation atomicity is informative design intent. Do not touch active ID `0x033C55B0`; its provenance/owner are unknown. No counter/NV mutations occurred. See [TPM 1.2 Monotonic-Counter Evaluation](SYNTRAKEY_TPM12_COUNTER_EVALUATION.md). The active fanless development host has now been inventoried independently: Linux Mint 22.3 on the MiTAC Alice Key exposes no TPM device, sysfs TPM entry, SMBIOS Type 43 record, or ACPI TPM table; kernel detection reports no TPM chip. Physical TPM presence remains unknown.
- **T440p Debian 13 TrouSerS service-boundary review (read-only, 2026-12-30):** Staged `trousers 0.3.15-0.4` service definitions and maintainer scripts were inspected without installing the package. The packaged systemd unit has no `User=`, `Group=`, or sandbox directives; the SysV `start-stop-daemon --user tss` option is a process-matching criterion, not a privilege drop. The first-install postinst configures `/etc/tcsd.conf` as `root:tss` mode `0640`, enables `tcsd.service`, and attempts service startup (including the SysV path); package installation would therefore trigger daemon startup and is not approved. `remote_ops` is remote-host filtering, not local caller isolation. The host showed `/dev/tpm0` mode `0660` `tss:root`, `/var/lib/tpm` mode `0755` `tss:tss`, no `/etc/tcsd.conf`, no persistent `system.data`, and inactive TrouSerS services. This completes the package-side static review only; runtime RPC reachability, effective local caller isolation/command filtering, owner-secret custody, and successful owner-authorized invocation remain **UNVERIFIED**. Do not install or start TrouSerS. See the service-boundary subsection in [the TPM 1.2 counter evaluation](SYNTRAKEY_TPM12_COUNTER_EVALUATION.md).
- **Active fanless development host — independent TPM inventory (2026-12-30):** MiTAC Alice Key, Linux Mint 22.3, kernel `7.0.0-56-generic`, firmware `D7820A02` (2018-05-15). No `/dev/tpm*` or `/dev/tpmrm*`, no `/sys/class/tpm/tpm*`, no SMBIOS Type 43 record, and no ACPI `TPM2`/`TPM` table were exposed; kernel log says `No TPM chip found`. `CONFIG_TCG_TPM`, `CONFIG_TCG_TIS`, and `CONFIG_TCG_CRB` are built into the kernel, so the evidence does not indicate a missing kernel TPM driver. Conclusion: **no TPM is currently exposed to Linux**; whether physical TPM hardware exists remains **UNKNOWN**. Do not use this host as the current TPM hardware-test platform.
- **TPM counter auth-session path (static, exact Debian binary):** the matched Build-ID disassembly maps `auth_mgr_check` to `tcs_auth_mgr.c:315` and `TPM_LoadAuthContext` to line 560. `auth_mgr_check` matches the TCS context handle to its TPM auth-session handle and may restore a saved session using TPM ordinal `0xB7` (`TPM_LoadAuthContext`, an RQU command). Exact direct calls exist in CreateCounter, IncrementCounter, ReleaseCounter, and ReleaseCounterOwner; ReadCounter takes a separate context-validation path and TPM ordinal `0xDE` (RQU, no AUTH1/AUTH2). The TPM ordinal table marks the four mutating counter commands AUTH1. This verifies session-mapping/restoration mechanics, not owner-secret possession, effective runtime authorization, or local process isolation. No daemon start or TPM command occurred. See Section 1.4 of the counter evaluation.
- **SyntraLang:** PR #64 (host type-registry design contract + non-promotion conformance test) merged to SyntraLang main at `641b9720e15cb5f565d5d5d3a0b9d703624b60a7`; exact-head CI, Supply Chain, CodeQL, and post-merge main checks passed. Type registry and host receipt implementation remain design-only.



## What is on `main`

Syntra Guardian's shipped `main` implementation remains the bounded, deterministic, read-only GitHub pull-request reviewer described in the root README. No SyntraKey WebAuthn production provider, RP service, or rollback-anchor backend has been merged. PR #170 merged a rollback-anchor hardware-inventory documentation correction as `97a0c3f858dc7b33756cb70b4e5d7d7afd7f47e3`; PR #171 merged the initial read-only TPM/host inventory helper as `3bc8ff9e3bdce005ac3bbe69da2dba7aea88628e`; PR #173 merged generation-aware TPM inventory at `c3dbc811a948e958acc61e7198e7b523f8f7dafc`; PR #174 merged bounded TPM 1.2 version/manufacturer and NV-index-list discovery plus deterministic no-write tests at `7b5ab216ab6bc0fef668be7189e7b523f8f7dafc`; PR #175 merged the host inventory result and checkpoint correction at `275b41ca8084733043685389c22ce387e9c68c75`.  These remain diagnostics/documentation tooling and do not implement or enable an anchor. PR #176 (`feat(syntrakey): add read-only TPM 1.2 capability probe`) merged the four-property TrouSerS probe at `71b247aa6762588d8a6a12f42b2a3759ee50ad89`; PR #177 recorded the reviewed TSS ABI and runtime-isolation preflight at `34f647f26eb27f3c53ef47f5d6fe965d7ed0303a`; PR #178 corrected the Debian Trixie TrouSerS config/runtime boundary at `c78b18b121cf46508649e5d2fb55cedff9b90856`; PR #179 recorded the separate test host's physical read-only TPM 1.2 capability result at `f7475d97deb6c4017b826cbe1516a3f3afb91ca6`; PR #180 documented TPM 1.2 counter semantics and rejected a counter-only backend at `b0cc85d572e1fc4ba0a26484c0c3f5fdeb8009a2`; PR #181 merged the isolated in-memory reference model at `55aea5a271897b0a846e2fc36edb3d7e8c943490`. PR #183 merged the TPM 1.2 counter auth-session documentation at `0fd6b57d2eb5293e7925a28da9aeb749dd336b0a`.

The current Guardian documentation/dependency baseline includes PR #160 (the independent locked `libc` 0.2.191 to 0.2.192 update), PR #163 (hardware/security/environment checkpoint), PR #164 (full open-PR ancestry and provider comparison), PR #165 (external rollback-anchor protocol design), and PR #166 (reproduced exact-lock `webauthn_rp` RustSec blocker). PR #163 merged as `b418b3db1413ec98304f930e9ea97b2f5a5d1756`; PR #164 as `2922ff480bd05eaf6609685e2da5da16223b4154`; PR #165 as `8de3a3463a154375ebe2d8ad80081fbd29212e24`; PR #166 as `b6ec7313e3effcb08d43129a527b2e7120854525`. Exact-head and post-merge CI, MSRV, license, and CodeQL checks passed. These were dependency/documentation changes only; they did not merge SyntraKey implementation.

## Verified hardware and browser evidence

A prior isolated physical Firefox ESR + YubiKey acceptance was recorded as `PHYSICAL FIREFOX + YUBIKEY PROVIDER ACCEPTANCE: PASS`. The reported hardware was a Yubico Security Key 5C NFC; the observed flow included native browser registration/authentication, UP+UV, provider-side signature verification, RP ID/origin/challenge binding, wrong-challenge rejection, replay rejection, and a counter value of 3. A separate low-level libfido2 registration/authentication test also passed with UP+UV and replay rejection.

**Provider identity limitation:** the available checkpoint does not pin that earlier physical result to the current Passki 0.5.1 candidate or to a specific current PR head. Do not use it as candidate-specific acceptance for PR #169. The structured-webauthn physical harness in PR #161 and the Passki physical harness in PR #169 have separate manual gates. Neither manual candidate-specific run is recorded as complete in this checkpoint.

Important scope limits:

- Earlier physical browser evidence does not select or deploy a production RP service.
- Chromium virtual CTAP2 coverage is software conformance evidence, **not** physical Chrome/YubiKey acceptance.
- These tests are not FIDO certification, independent cryptographic review, or proof of production readiness.
- The dedicated test credential remains on the authenticator. The key only needs to be connected during a ceremony; it does not need to remain plugged in between uses.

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
| #162 | Verified-open durable-store full-record snapshot binding, schema v4, legacy backfill | Durable Store, Guardian CI, Debian 13 acceptance, Third-party License Policy, and CodeQL passed; Rust 1.89 RP service passed; stable RP service fails at MPL-2.0 license gate | Open / draft; based on #161 |
| #169 | Passki 0.5.1 Apache-2.0 provider evaluation and manual Firefox/YubiKey harness | Rust 1.89/stable candidate workflow, 17 tests per toolchain, audit, SPDX/license evidence, bridge build, Guardian CI, and CodeQL passed | Open / draft; parallel evaluation based on #156 |

PR #170 (rollback-anchor hardware-context correction) and PR #171 (read-only host/TPM inventory helper) are **merged** documentation/tooling changes. They do not ship a WebAuthn provider, TPM backend, or rollback protection.

PR #160 is intentionally excluded from this stack: it was an independent dependency-only change merged directly to `main`.

### License-policy blocker — do not waive

PR #156 introduces the `webauthn-rs` 0.6.3 dependency path, which includes `webauthn-rs-proto` 0.6.3 declaring `MPL-2.0`. The dedicated RP-service license check rejects that expression because it is not in the project's approved license allowlist. The same inherited dependency causes the stable RP-service license step to fail on PR #162.

On PR #162 exact head `4c57d9c7d9ba57f4b8804c8ac5a5eb33dd68006a`, the stable RP-service matrix failed at `Enforce RP-service dependency license policy`. The Rust 1.89 RP-service matrix passed; the durable-store Rust 1.89/stable matrix passed; Guardian CI, Debian 13 systemd acceptance, CodeQL, and Third-party License Policy passed. The license failure is in the RP-service dependency graph, not the separate repository-wide license workflow.

The separate repository-wide Third-party License Policy workflow passing does not override this RP-service-specific dependency-graph gate. **Do not add MPL-2.0 to the allowlist or create a broad exception merely to turn CI green.** Resolve the provider/license decision first, then re-evaluate the dependency stack and exact-head checks.

### Provider candidate comparison — all evaluation-only

The provider options have different independent blockers. A successful isolated evaluation is not a production provider selection.

| Candidate | Evaluation evidence | Current blocker / adoption gate |
|---|---|---|
| `webauthn_rp 0.3.0` | Isolated API probe passed Rust 1.88 and stable formatting, check, tests, and Clippy. Candidate-specific `cargo-audit` 0.22.2 scanned the exact generated 115-dependency lockfile in run `52453826353` (PR #150 head `f3bb7b8b6ff17ece839f34ba90631594d89e6bba`; lock SHA-256 `adea1db2f84f0891cac1c90a7fe4d65e00727a2c8d5fb5689b3920d5709748ce`) and failed with three advisories. | **NOT APPROVED as currently resolved.** `crypto-bigint 0.5.5` / RUSTSEC-2026-0387 enters via `elliptic-curve 0.13.8` and `p256 0.13.2` / `p384 0.13.1`; `curve25519-dalek 4.1.4` / RUSTSEC-2026-0620 enters via `ed25519-dalek 2.2.0`; `rsa 0.9.10` / RUSTSEC-2023-0071 is a direct `webauthn_rp 0.3.0` dependency. Cargo-audit reports fixed-version floors of `crypto-bigint >=0.7.6`, `curve25519-dalek >=5.1.0`, and `rsa >=0.10.0`. Do not suppress or allowlist these findings to make the candidate green. The 16-byte challenge still requires a bounded variable-length provider-neutral raw-challenge contract (minimum 16 bytes) while retaining the fixed 32-byte durable digest. |
| `webauthn-rs 0.6.3` | The provider branch compiles and the Rust 1.89 RP-service job passes its source checks. The stable RP-service job reaches dependency license enforcement. | The RP-service stable license gate rejects MPL-2.0 crates in this dependency family (including `webauthn-rs`, `webauthn-rs-core`, `webauthn-attestation-ca`, and `crypto-glue`; PR #162 also reports `webauthn-rs-proto`). Do not allowlist MPL-2.0 simply to merge this provider. |
| `structured-webauthn 0.1.1` | PR #154 stable exact lock SHA `dba1a5efd83378e3494a1063e9d428a2da524a5359d4e6451fcba130c879d7a3` (105 deps) passed cargo-audit 0.22.2, SPDX/license evidence, format/check/test/Clippy; Rust 1.99 checks passed. A previously reviewed PR #157 head `f509248a645699ea79988fed352b2a9132899342` generated a 122-dependency stable lock SHA `dbb5d20a84494c0914ed75d0c94b41a827c53f044308dca23625834239f2cbea`; exact-lock audit/SPDX/license evidence, stable and Rust 1.99 format/check/test/Clippy, Guardian stable/Rust 1.88 CI, and CodeQL Rust/Actions all passed. The adapter verifies W3C `fmt=none` and packed ES256 self-attestation registrations plus signed assertions and protocol-negative cases. | Apache-2.0 plus upstream NOTICE must be preserved. Declared MSRV is Rust 1.99, above the RP-service Rust 1.89 target; it is pre-1.0. The suite remains isolated evaluation evidence: physical Firefox/Chrome acceptance using this backend, production RP-service integration, broader provider-neutral conformance, and the service-only MSRV decision remain outstanding. Guardian core MSRV must not be raised implicitly. This does not select it for production. |
| `passki 0.5.1` | PR #169 exact head `0ac8953967b289819c468a6f406435247b2f1614`: Rust 1.89 and stable format/check/test/Clippy (17 tests each); stable cargo-audit scanned the candidate graph; existing deny-by-default SPDX and third-party license report passed; Firefox harness JS syntax and memory-only bridge build/package passed; Guardian CI and CodeQL Rust/Actions passed. Bridge artifact: [run #14 artifact](https://github.com/gd2bk1ng/syntra_guardian/actions/runs/52631579610/artifacts/18191616347), ZIP SHA-256 `eea4f97163ae139bcd5716b3c39fefb6192c59f6b8f76bd5b3b417447f6d5a74`. | Apache-2.0 and Rust 1.89 make it a viable **evaluation alternative**, not a production selection. Manual Firefox ESR + physical YubiKey acceptance for this exact candidate is **NOT RUN**. The upstream project has a small public footprint and needs independent review. Its provider-private JSON envelope is unauthenticated and not approved for durable persistence/IPC. |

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

PR #162 moves SQLite structural-integrity and full local evidence-chain verification into the durable-store open/initialize boundary. Its draft branch also adds schema-v4 full-credential-record snapshots, snapshot events on registration/successful authentication/revocation, no-delete protection, migration backfill for legacy rows, and fail-closed open-time comparison. Regression tests cover changed record fields, populated/NULL state backfill, migration checksum tampering, and the 256-character credential ID boundary. Exact-head durable-store workflow run `52631885884` passed Rust 1.89/stable format/check/test/Clippy/audit. The branch remains unmerged and anti-rollback remains unimplemented.

The source audit identified the following residual limits:

- **Independent anti-rollback is absent (high-severity production blocker).** The local evidence chain uses unkeyed SHA-256. It can detect internal edits and chain discontinuities, but it cannot prove freshness against a valid older database replacement or valid suffix truncation without an independent trusted checkpoint.
- **External anchor protocol is design work only.** The next design needs a backend-neutral atomic durable compare-and-advance contract, explicit pending/committed state, readback, idempotent crash reconciliation, fail-closed startup, and an offline recovery/rebootstrap procedure. The SQLite transaction and an external anchor cannot be assumed to commit atomically.
- **Compound TPM-backend suitability remains unverified.** The separate Debian 13 T440p Syntra OS test host has verified TPM 1.2 capability observations; the active Linux Mint 22.3 fanless development host has no TPM exposed to Linux, with physical hardware presence unknown. Neither result establishes a suitable durable compare-and-advance primitive, and no TPM backend has been selected.
- **Filesystem durability and power-loss behavior are unverified.** WAL and `synchronous=FULL` are configuration choices, not proof of crash consistency on every filesystem, controller, or storage device. Crash/power-loss, backup/restore, anchor-loss, and stale-restore acceptance tests remain outstanding.
- The `SWA1` structured-provider envelope and the Passki candidate's versioned JSON envelope are evaluation structures, not authenticated durable persistence or IPC formats. Neither is integrated into the store or production RP service.
- The RP service remains non-authorizing. No grant issuance, credential migration, production provider selection, privileged action, or side-effect dispatch is enabled by these PRs.

No production-readiness, rollback-resistance, FIDO-certification, SOC 2, or independent-security-assurance claim is supported by this checkpoint.

## Machine and toolchain inventory

**Current environment distinction (supersedes the historical 2026-12-28 table below):**

- **Active development host:** Linux Mint 22.3 on MiTAC Alice Key hardware, hostname `gd2bk1ng-Alice-Key`, kernel `7.0.0-56-generic`, firmware `D7820A02` dated 2018-05-15. The 2026-12-30 read-only inventory found no TPM device nodes, sysfs TPM entry, SMBIOS Type 43 record, or ACPI TPM table; kernel detection reports no TPM chip. No TPM is exposed to Linux; physical TPM presence remains unknown.
- **Syntra OS test installation:** Debian 13 Syntra OS on an external drive, intended to be exercised separately on another machine. Do not assume it is the active development environment or that Guardian is installed/tested there unless a new result is recorded.
- An offline or stale Remote Desktop Commander device report is not a substitute for a read-only inventory of the actual active development host.

PR #171 merged the first read-only helper at `scripts/ci/syntrakey-rollback-anchor-inventory.sh`; PR #173 made it generation-aware. The PR #173 exact-head stable and Rust 1.88 format/check/test/Clippy, Third-party License Policy, and CodeQL Rust/Actions checks all passed. PR #176 added the deterministic, read-only TSS capability probe; its physical result on the separate `syntra` host is recorded in `docs/SYNTRAKEY_ROLLBACK_ANCHOR_HOST_INVENTORY.md`. The query used `Tspi_TPM_GetCapability` only and did not start a permanent service or touch NV contents.

**Separate Syntra OS test host — TPM 1.2 inventory and capability query received (2026-12-30):** the `syntra` host reports Debian GNU/Linux 13 (Trixie), kernel `6.12.117+deb13-amd64`, sysfs `tpm_version_major=1`, and kernel identification `tpm_tis 00:05: 1.2 TPM (device-id 0x0, rev-id 78)`. `/dev/tpm0` is a character device with mode `660`, owner `tss`, group `root`. The later isolated TrouSerS query returned 3 available counters, maximum 4, an active counter ID `0x033C55B0`, and a minimum increment interval of 0 tenths of a second. **TPM 1.2 generation and these four capability properties are VERIFIED for this test host.** The active handle semantics and TSS API boundary are now documented in [the TPM 1.2 counter evaluation](SYNTRAKEY_TPM12_COUNTER_EVALUATION.md); the active counter's origin/owner remains unknown and must not be touched. Manufacturer/firmware, NV layout/attributes, increment authorization/lifecycle, reset behavior, power-fail durability, and compound-backend suitability remain UNVERIFIED. No counter was created/incremented and no TPM write/provisioning operation was performed.

**Active development host — inventory received (2026-12-30):** Linux Mint 22.3 on the separate MiTAC Alice Key host. No TPM device nodes or sysfs TPM entries were present; no SMBIOS Type 43 or ACPI TPM/TPM2 table was present; kernel detection reported no chip. TPM drivers are built into the active kernel, so no TPM is currently exposed to Linux. Physical TPM presence is unknown. No generation-aware TPM query was run because the kernel exposed no TPM device. Preserve this machine record separately from the Debian 13 `syntra` T440p test host.

The observed test-host report is recorded in `docs/SYNTRAKEY_TPM12_TEST_HOST_INVENTORY.md`. A successful inventory still does not prove atomic NV semantics, reset resistance, or power-fail durability.

**Local repository alignment remains UNVERIFIED.** No local repository status/HEAD/dirty-tree inspection has been performed as part of this GitHub-only checkpoint. Preserve any dirty local work before fetching, rebasing, or changing branches.

## Required next steps

1. Perform an adversarial review of the merged in-memory rollback-anchor model, covering interrupted prepare/commit/readback, stale or replayed state, concurrent writers, duplicate operations, lost responses, restart recovery, and fail-closed behavior. Keep the review model-only; do not access TPM hardware.
2. Run the manual Firefox ESR + physical YubiKey acceptance for the Passki 0.5.1 artifact from PR #169 using the documented test display name. Preserve existing credentials and enter any PIN only in Firefox's native prompt. Record the exact artifact checksum, host/browser/key, UP/UV, wrong-challenge, replay, and counter results.
3. Complete independent source/security review of Passki 0.5.1 and its credential-envelope/migration design before any production-provider decision. Do not wire it into the RP service solely because CI is green.
4. Resolve the production provider/license decision without weakening the approved license policy. PR #162's stable RP-service gate still rejects the MPL-2.0 `webauthn-rs` dependency chain; the Passki alternative remains evaluation-only pending physical acceptance and independent review.
5. Design and implement the independent rollback anchor only after actual target capability evidence and the pending/commit/readback/recovery semantics are testable. Add hardware fault, power-loss, backup/restore, stale-restore, and anchor-loss tests.
6. Reconcile the older stacked provider PR ancestry in dependency order; do not merge a green leaf over an unresolved parent.
7. Re-establish local Git working-tree and branch checkpoints before syncing or modifying local repositories.

The safe current state is: the previous physical YubiKey/browser baseline does not certify the Passki candidate; Passki's exact candidate checks are green while its candidate-specific physical hardware test remains unrun; the durable-store schema-v4 snapshot slice remains on a draft PR; the stable RP-service MPL-2.0 gate remains blocked; independent anti-rollback and storage power-loss durability remain unimplemented; the T440p package-side service review is complete but runtime caller isolation/owner authorization remain unverified; the fanless Mint host has no TPM exposed to Linux; no SyntraKey production provider is selected or shipped.


## Broader open-PR ancestry and branch synchronization

**Readback:** 2026-12-29 UTC, before the PR #170/#171 documentation/tooling merges. All provider-stack PRs below were open at that readback. This section describes branch ancestry, not merge approval or implementation acceptance.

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

### Historical main-divergence observations

The following was recorded before the later independent merges PR #170 and #171 and is retained as historical ancestry context. Guardian `main` is now `3bc8ff9e3bdce005ac3bbe69da2dba7aea88628e`. The older SyntraKey foundation ancestry still has not been reconciled onto this current `main` baseline. The independent read-only dashboard PR #117 was reported open/draft on the earlier `7d52b5d...` main snapshot; its current state is not reverified in this checkpoint.

This makes the current stack **BLOCKED for broad merge/rebase** until its root, sibling branches, duplicate/parallel paths, and stale parent references have been reconciled. The inherited MPL-2.0 RP-service dependency failure in #156/#162 is an additional independent blocker. Do not close or discard these branches in bulk: first inventory unique commits and patch equivalence, then record an explicit disposition for each branch.

The correct next sequence is to establish a clean, preserved local Git inventory on both hosts; identify the actual foundation/root branch and common ancestor; compare patch-equivalence for sibling branches; select the canonical provider and challenge-contract path; replay the selected commits onto current `main` in dependency order; rerun exact-head tests/security/license checks; and only then decide which redundant or superseded PRs may be closed. Remote host quota is currently reserved until its reset, so no local alignment or Git mutation is claimed in this checkpoint.


## External rollback-anchor protocol — design checkpoint (2026-12-29)

**Status: DESIGN ONLY. No implementation or hardware backend selected.**

- Protocol document: [External Rollback-Anchor Protocol](SYNTRAKEY_ROLLBACK_ANCHOR_PROTOCOL.md), initial branch `docs/syntrakey-rollback-anchor-protocol-20261229`.
- The central protocol decision is pending-before-local-commit: durably record the exact candidate in the independent anchor before committing the SQLite transaction. Then verify the complete local chain, advance/read back the anchor, finalize local checkpoint metadata, and only then return success.
- This avoids a gap where SQLite has committed a security mutation but the independent anchor is still old; restoring the previous SQLite image in that gap would otherwise erase evidence that the mutation had occurred.
- Startup reconciliation fails closed for stale/ahead/mismatched local state, unavailable/replaced anchors, and unmatched pending intents. It does not auto-abort an unmatched pending operation.
- The spec requires a non-mutating pre-migration inspection path, migration-as-anchored-transition, exact event-batch prediction, full security-mutation evidence coverage, readback/idempotency, and crash/fault-injection tests.
- A TPM counter alone is explicitly insufficient. The actual target TPM capabilities remain unverified; no anchor adapter has been built. PR #171 merged the read-only host inventory helper and its mocked CI test; no actual hardware inventory has yet been collected.


## Current resume checkpoint — 2026-12-30: coordinator lifecycle model merged

**This checkpoint supersedes earlier baseline and next-step statements above where they conflict.**

- **Guardian main:** protected \`main\` is at merge commit \`1529f599f85a69f8d2807d1fe24ca4c9fee2b44c\`. PR #195 (\`test(syntrakey): model coordinator lifecycle and lease gates\`) merged by guarded rebase from exact head \`08e06b97b3868f5960fbd9fbed76e1c6c69984fd\`. The PR changed only \`syntrakey/rollback-anchor-model/src/lib.rs\`.
- **PR #195 exact-head verification:** Guardian CI (format/check/test/Clippy), Rust 1.88 MSRV, model tests on Rust stable and Rust 1.88, Third-party License Policy, and individual CodeQL Rust/C++/Actions all passed. The aggregate CodeQL status was neutral; each language-specific job passed.
- **Post-merge main verification at this checkpoint:** on merge commit \`1529f599f85a69f8d2807d1fe24ca4c9fee2b44c\`, Guardian CI, Rust 1.88 MSRV, model tests on stable and Rust 1.88, Third-party License Policy, CodeQL C++, and CodeQL Actions passed. CodeQL Rust was still **IN PROGRESS** at the last exact check-run readback; do not call the full post-merge matrix green until it completes.
- **Model lifecycle now covered:** one retained exact intent progresses through Ready → AnchorPrepared → LocalCandidateCommitted → AnchorCommitted → LocalFinalized → Ready; failures lock the model. Tests cover same-live-operation prepare resolution, lost commit response, lease loss/owner-epoch mismatch, backend unavailable/untrusted, altered local/anchor readbacks, restart, duplicate begin, and failed local finalization.
- **Lease limitation remains explicit:** the model's public, caller-supplied \`WriterLeaseToken\` checks ownership assertions only. It does not acquire or prove an OS/process-wide lock, fence a real process, or serialize actual SQLite handles. The coordinator is still a reference model, not production runtime.
- **Durable-store boundary:** no durable-store crate or production coordinator is on Guardian \`main\`. PR #162 remains OPEN / DRAFT at exact head \`4c57d9c7d9ba57f4b8804c8ac5a5eb33dd68006a\`, based on PR #161 head \`528daff3bb7efb6f946e7ee343284f6ce9b4fc58\`. Its store API serializes a single connection with a per-handle mutex, and its mutation methods own their SQLite transactions. Its open path configures writable SQLite, applies migrations, and then verifies state; a non-mutating pre-migration inspection boundary and whole-lifecycle writer lease are still required. The stable RP-service MPL-2.0 license gate remains BLOCKED; do not weaken the license policy or bypass the parent stack.
- **Next design checkpoint:** \`docs/SYNTRAKEY_COORDINATOR_DURABLE_STORE_INTEGRATION_PLAN.md\` records the required lease, read-only inspection, typed mutation-plan, pending marker, anchor commit/readback, local finalization, operation-result, and fault-injection gates. It is design only.
- No local repository synchronization, local Rust test execution, TPM command, service startup, TrouSerS installation, NV/counter operation, or hardware mutation is claimed. Keep the Linux Mint MiTAC Alice Key development host separate from the Debian 13 Syntra OS T440p test host. Do not touch active counter \`0x033C55B0\`.

### Next safe sequence

1. Complete and read back the outstanding post-merge Rust CodeQL job on exact main commit \`1529f599f85a69f8d2807d1fe24ca4c9fee2b44c\`.
2. Preserve PR #162's existing ancestry and stable RP-service license blocker; do not merge it around PR #161 or treat its green durable-store lane as end-to-end acceptance.
3. Review the coordinator/durable-store integration plan against the exact PR #162 source and the complete current PR ancestry. Keep decisions and implementation on a clean, dependency-aligned branch.
4. Implement a real enforceable writer-lease guard and non-mutating store inspection before connecting any mutation path. Do not reuse the model's copyable token as production authority.
5. Only after the transaction and evidence-coverage design is approved, build typed prepare/commit/finalization paths and the real SQLite fault-injection suite. Hardware backend selection remains later and separately gated.
