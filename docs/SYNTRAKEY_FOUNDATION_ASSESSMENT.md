# SyntraKey Foundation Assessment

**Assessment date:** 2026-12-08
**Evidence refresh:** 2026-12-22
**Status:** Read-only technical and licence assessment; documentation-only
**Parent checkpoint:** Guardian PR #44, head `e2dbde2224774801dd8a8e3c002bc4e581ab6bca`
**Decision:** Formalize SyntraKey as a separate reusable component; no implementation library or dependency is approved
**Implementation authority:** Not granted

## 1. Executive finding

SyntraKey is a reusable Syntra security component intended to provide a standards-compatible FIDO2 authenticator to Linux browsers and applications. The same component could serve Syntra Guardian, Syntra OS, and other applications without making any one application the owner of credential private keys or authenticator policy.

The correct engineering role is a **FIDO2 / CTAP2 authenticator**, not a WebAuthn relying party and not a browser. On Linux, a promising integration is a separate Rust service that exposes a virtual FIDO HID device through the kernel UHID interface at /dev/uhid. A browser then uses its ordinary WebAuthn API and existing CTAP HID client path. This avoids a custom browser extension or a browser fork.

The comparison found no candidate that is currently approved as a safe, complete, licence-cleared production foundation:

- soft-fido2 is the closest functional fit because it already implements Linux UHID virtual-device transport, CTAP2 ClientPIN, authenticator logic, callbacks, and an external credential-key-provider interface. It is AGPL-3.0, has testing-first positioning, has important example/default behaviours that must not be reused, and has not been independently security-assessed in this review.
- 1Password's passkey-rs is dual-licensed MIT / Apache-2.0 and provides a software CTAP2 authenticator with pluggable credential storage and user validation. It does not currently provide a Linux UHID virtual-device transport or CTAP2 ClientPIN support; its Linux HIDRAW support is for communicating with physical USB authenticators.

**Recommendation:** Validate one dedicated physical FIDO2 security key as the first control authenticator on the target Debian 13/browser matrix; do not use a random USB storage drive and do not copy key material onto removable storage. The physical authenticator must itself support CTAP2 and the required user-verification method (for example, its own PIN/ClientPIN flow), and must pass real registration and assertion tests. The maintainer has selected the Yubico Security Key C NFC as the intended physical control model; purchase remains the maintainer's decision, and the selection is not evidence of compatibility or approval of any implementation. Treat soft-fido2 as the strongest functional reference and a possible isolated virtual-authenticator prototype candidate, not as an approved production dependency. Treat passkey-rs as a useful permissively licensed API/design reference, not as a drop-in SyntraKey transport foundation. A separate SyntraKey Virtual may later expose CTAP2 over Linux UHID for deterministic development and testing, but it is software-backed, is not equivalent to a hardware security key, and remains separately gated by licensing, true UP/UV, storage, isolation, and browser interoperability. Do not write custom cryptography or CTAP protocol code merely to avoid an upstream licence decision. Keep the integration boundary open until those choices and evidence are approved.

## 2. Correct protocol and product boundaries

### 2.1 Roles

| Role | Syntra component | Responsibility |
|---|---|---|
| WebAuthn relying party (RP) | Syntra Guardian authorization service | Creates unpredictable challenges, fixes the RP ID and origin, associates the challenge with the immutable authorization-document digest, verifies the returned assertion, consumes the challenge, and decides whether authorization evidence is valid |
| WebAuthn client | Firefox initially; other browsers after testing | Exposes the standard browser WebAuthn API, enforces origin/RP scoping, and communicates with the authenticator through the operating system |
| FIDO2 authenticator | SyntraKey | Implements CTAP2 authenticator operations, protects credential signing keys, performs genuine user verification and user-presence checks, and returns protocol-conformant responses |
| Host integration | Syntra OS / Linux service packaging | Owns service lifecycle, narrow device access, local management UI/IPC, updates, and platform policy |

Guardian's relying-party implementation and SyntraKey's authenticator implementation are different protocol roles. The reviewed webauthn-rs candidate is a server-side RP library; it is not the SyntraKey authenticator engine. passkey-rs and soft-fido2 implement authenticator-side functionality and do not replace Guardian's RP verification.

### 2.2 Intended Linux path

1. Guardian creates a fresh WebAuthn challenge only after a host-controlled approval session exists. The challenge is bound in server-side state to the exact immutable authorization-document digest and principal.
2. The host-installed Guardian approval UI renders the complete document and requires the maintainer's explicit approval gesture.
3. Firefox calls the standard WebAuthn API at the configured Guardian origin.
4. The browser's Linux FIDO client discovers SyntraKey as a virtual USB HID authenticator created through Linux UHID and sends CTAP HID / CTAP2 requests.
5. SyntraKey performs its own user-verification and user-presence requirements and signs the standard WebAuthn assertion.
6. Guardian independently checks the original ceremony bytes, exact origin, challenge, RP ID, credential state, required UP/UV flags, signature, and document binding before creating its private verified-evidence value.

The authenticator signs the WebAuthn assertion over authenticator data and the client-data hash. It does **not** sign or independently understand the entire Guardian authorization document. The relying party's one-time challenge-to-document-digest binding is what connects the assertion to the displayed document. The trusted Guardian UI remains responsible for showing the human the complete authority-bearing scope.

### 2.3 Attachment and assurance claims

A UHID virtual USB authenticator must be treated as an external / roaming authenticator, not as a native platform authenticator. It must not advertise the platform flag, claim platform attachment, or require platform attachment in the RP request. Browser-visible attachment and transport values must be verified in real Firefox and Chromium tests; the architecture must not assume that a virtual device is classified identically by every browser.

A software virtual authenticator is not equivalent to a separate tamper-resistant hardware security key. User presence generated by a software prompt is not a physical button press. TPM-backed storage, biometric verification, hardware protection, or FIDO certification must never be claimed unless the exact implementation and hardware path prove those properties. An ordinary USB flash drive or mass-storage stick is not a FIDO2 authenticator and cannot be converted into one by copying a private key or credential file onto it. A dedicated FIDO2 security key is a protocol-capable authenticator: it creates and protects its credential private key internally and exposes the standard CTAP2/WebAuthn interface to the browser.

## 3. Candidate comparison

### 3.1 soft-fido2

Repository: https://github.com/pando85/soft-fido2
Reviewed source commit: 2e73fc48612ad01826e9789c7d1f58a808bdd42d
Reviewed release tag: v0.21.0
Published release evidence: GitHub Releases and docs.rs currently surface v0.17.0 as the latest published release; the v0.21.0 Git tag and source manifest exist, but registry publication and artifact availability must be confirmed before any dependency use.

**Functional fit**

- The project divides code into authenticator, cryptography, CTAP command handling, and transport crates.
- It documents Linux UHID virtual HID support and provides a virtual-authenticator example that creates a browser-visible FIDO security-key-style device.
- Its CTAP implementation includes registration, assertion, ClientPIN, credential management, and selected newer features.
- The authenticator callback surface separates user presence, user verification, credential storage, PIN storage, and platform callbacks.
- CredentialKeyProvider abstracts credential key generation, signing, and deletion. The CTAP core treats provider-owned key material as opaque. This is a useful extension point for a future TPM/HSM provider; no production TPM provider was found in this assessment.
- The example and current source demonstrate an actual technical route from /dev/uhid through CTAPHID framing into CTAP2 authenticator commands.

**Critical restrictions and risks**

- The actual LICENSE file identifies GNU AGPL version 3. The repository's README badge/text has a GPL-3.0 wording inconsistency; the LICENSE file is the controlling text to review. Syntra Guardian is MIT-licensed. Do not embed, link, copy, or distribute combined work on the assumption that a separate process automatically resolves AGPL obligations. That question requires a deliberate licensing decision and legal review before distribution.
- The v0.21.0 workspace declares Rust 1.91 MSRV. Guardian currently declares Rust 1.88. A separate binary can have its own build toolchain, but build reproducibility and Debian 13 packaging must be planned rather than silently raising Guardian's MSRV.
- The public release page and docs.rs surfaced v0.17.0 while the v0.21.0 tag and source manifest exist. Any future build must pin an exact reviewed tag/commit and confirm the exact crate/source artifact; never depend on an unpinned branch.
- The README describes the project as testing-first. Its virtual-authenticator example stores credentials in memory and automatically approves user-presence and user-verification callbacks. Those callbacks are demonstration shortcuts and are categorically prohibited in SyntraKey.
- The current AuthenticatorConfig defaults are not production defaults for SyntraKey: always-UV is not enabled by default, the minimum PIN length defaults to four, resident keys are forced by a testing-oriented default, and the credential-wrapping key defaults to None; if non-resident credentials are enabled without an explicitly persisted key, the runtime-generated wrapping key will not survive restart. A production configuration would need explicit reviewed overrides, persistence, recovery, rate limiting, and tests.
- The published SECURITY_AUDIT.md is a project-maintained security review, not evidence of an independently commissioned audit or FIDO certification. The repository's README itself describes testing/development positioning. The audit and current source must be re-reviewed at the exact pinned revision; no security assurance is inferred from the existence of the document.
- Its Linux UHID transport contains a narrow unsafe kernel-ABI boundary. Guardian currently forbids unsafe Rust at the crate level. Keeping the authenticator in a separate process/package avoids relaxing Guardian's unsafe-code policy; the UHID code still requires independent review and testing.
- The external key-provider abstraction is only an interface. It does not prove TPM protection. A TPM provider, persistent key references/blobs, provisioning, sealing, migration, and hardware-unavailable behaviour would all be separate implementation and validation work.

**Assessment:** Best of the two candidates for a Linux virtual-device prototype because the required transport and ClientPIN features are already present. Not approved as the production foundation. AGPL compatibility, exact release artefacts, user interaction, secure persistence, unsafe transport, and independent assurance remain gates.

### 3.2 1Password passkey-rs

Repository: https://github.com/1Password/passkey-rs
Reviewed main-branch commit: d619c62515ed34a62152393e2d341023726b4433
Latest GitHub release surfaced in this review: v0.6.0, dated 2026-10-01.

**Functional fit**

- The project is a set of Rust libraries covering WebAuthn client types and CTAP2 authenticator types.
- The software Authenticator is generic over CredentialStore, UserValidationMethod, and CryptoBackend, allowing application-specific credential storage and user interaction.
- The UserValidationMethod callback can report user presence and user verification and receive UI hints for credential creation and use.
- The workspace uses MIT OR Apache-2.0 licensing, which is materially simpler to evaluate alongside Guardian's MIT licence.
- The current main branch is actively changing; its source manifest and package versions must be checked separately from the latest tagged release.

**Blocking fit gaps for SyntraKey**

- The LinuxAuthenticator module is explicitly a Linux HIDRAW client for talking to physical USB security keys. It is not a UHID virtual authenticator/server transport.
- The current source sets pin_protocols to None, documents that ClientPIN is not yet supported, and returns an unsupported-option error when pin_auth is supplied. A custom UserValidationMethod can provide an in-process user-verification interaction, but this is not equivalent to implementing the CTAP2 ClientPIN protocol expected by external authenticators.
- The Ctap2Api trait is sealed and exposes GetInfo, MakeCredential, and GetAssertion; it is not a pluggable CTAPHID/UHID device-serving framework.
- The current authenticator's attachment_type implementation reports Platform and contains a TODO to vary this with transport. That does not match the intended virtual USB / external-authenticator identity without additional work and tests.
- Building the missing virtual transport, complete command handling, PIN protocol, cancellation and lifecycle behavior, and correct external-device metadata would create a significant new CTAP2 security surface for Syntra to maintain.

**Assessment:** Attractive licensing and reusable API design, but not a direct SyntraKey foundation in its current form. It may provide useful patterns or components after a deeper API/feature review; it does not eliminate the missing virtual transport and ClientPIN work.

## 4. Guardian relying-party library remains a separate decision

The current high-level candidate for Guardian's WebAuthn relying-party role is `webauthn-rs`. On 2026-12-19, the crates.io sparse index listed version 0.6.3 as the latest stable published release (published 2026-12-10). I inspected the exact published 0.6.3 crate archive's normalized manifest: it declares Rust 1.89 and MPL-2.0. Guardian's current required MSRV is Rust 1.88, so 0.6.3 is **not compatible with the current MSRV** and must not be added while that constraint remains unchanged. The high-level safe `webauthn-rs` RP API remains distinct from the lower-level `webauthn-rs-core` protocol API.

The exact published 0.5.5 crate archive declares Rust 1.88 and MPL-2.0, so it remains a compatibility candidate for B0 evaluation only; it is not automatically approved or selected. B0 must compare the complete dependency tree, cryptographic backend, API behavior, advisories, license obligations, parser/raw-byte integration, origin and RP enforcement, and required-UV behavior. If those results do not support 0.5.5, raising Guardian's MSRV to at least 1.89 requires a separate explicit maintainer decision and CI/toolchain update before considering 0.6.3. Do not silently raise the MSRV or add either release. Do not substitute passkey-rs or soft-fido2 for the Guardian RP library; they occupy the authenticator side of the protocol.

### Read-only 0.5.5 safe passkey API path review — candidate only

A source-level review of the exact locally resolved 0.5.5 files found a generic high-level passkey API path that is materially different from the security-key convenience helpers. This is a candidate for further evaluation, not a dependency or API selection:

- `Webauthn::start_passkey_registration` sets `UserVerificationPolicy::Required`, `AttestationConveyancePreference::None`, and no attachment restriction. The core challenge builder serializes the policy into `authenticatorSelection.userVerification`.
- The core registration verifier checks the RP ID hash, rejects missing UP, and rejects missing UV when the saved registration policy is Required. With attestation conveyance None, these registration flags remain browser-delivered policy evidence, not cryptographically authenticated authenticator proof.
- `Webauthn::start_passkey_authentication` sets Required. The core challenge builder serializes that policy into `PublicKeyCredentialRequestOptions.userVerification` and uses non-conditional mediation.
- The core assertion path rejects missing UP and missing UV under Required, verifies the assertion signature, and only then returns authenticator data. `authenticate_credential` constructs `AuthenticationResult` from that successful verified data; its public `user_verified()` getter therefore provides a candidate post-signature UV result for an adapter to require explicitly.
- `AuthenticationResult` has no public UP getter; the high-level core path enforces UP internally. A future adapter must test that UP=0 returns `UserNotPresent` and UV=0 returns `UserNotVerified` with no verified result or state transition.
- The library's cross-account credential-ID uniqueness check is commented out in its registration path. Guardian must enforce global credential-ID uniqueness in its own host-owned store before activation.
- The security-key convenience registration/authentication helpers still request UV Preferred by default and are not acceptable substitutes.

Exact source hashes and line-level observations are retained in the private local review note `WEBAUTHN_0_5_5_SAFE_API_PATH_REVIEW.md`. No API-level serialized-option test, browser ceremony, physical-key test, or UHID test has been run. This source review does not complete independent security review and does not select `webauthn-rs 0.5.5`.

Source references: [webauthn-rs 0.5.5 high-level API](https://docs.rs/crate/webauthn-rs/0.5.5/source/src/lib.rs), [webauthn-rs-core 0.5.5 verification and challenge builders](https://docs.rs/crate/webauthn-rs-core/0.5.5/source/src/core.rs), and [AuthenticationResult API](https://docs.rs/crate/webauthn-rs-core/0.5.5/source/src/interface.rs).

## 5. SyntraKey architecture recommendation

Formalize SyntraKey as a distinct Rust component with its own repository/package boundary when a separate repository is explicitly approved. It should be reusable by Syntra Guardian and Syntra OS while remaining standards-compatible and independent of any single browser or application.

Target shape:

- A dedicated SyntraKey service owns /dev/uhid and virtual-device lifecycle. The device node must not be made broadly writable for every local user or agent. Access should be limited to the dedicated service identity using host-owned device permissions and a narrow management IPC boundary.
- The service exposes a standard CTAP HID / CTAP2 virtual USB authenticator to browsers. It does not host Guardian's WebAuthn RP endpoints and does not mint Guardian challenges.
- Credential storage and credential signing are separate interfaces. The production storage implementation must be persistent, bounded, integrity-protected, and recoverable without exporting private keys.
- The authenticator requires genuine user verification for Guardian ceremonies. CTAP2 ClientPIN is the leading initial mechanism because soft-fido2 already implements it; PIN length, retry/lockout, PIN state persistence, reset, recovery, and browser PIN-prompt behaviour must be designed and tested. Native OS biometrics may be an additional mechanism only when actually supported by the host and reported accurately.
- User presence must be tied to an explicit, trusted host interaction. Automatic approval, focus-based approval, background approval, agent-triggered approval, and fake UV/UP values are forbidden. A software-generated UP signal must never be marketed as equivalent to physical touch.
- The Guardian approval UI must continue to show the exact immutable authorization document. SyntraKey receives the ordinary CTAP2/RP context; Guardian retains the challenge-to-document digest mapping and final authorization decision.
- A host TPM may later protect signing keys through a CredentialKeyProvider-like boundary. Until a real provider is implemented and tested, use only an explicitly documented software-key assurance level and never claim hardware-backed protection.
- SyntraKey must support a non-Guardian RP policy for broader application use without allowing those applications to bypass Guardian's own RP challenge, origin, document-binding, or authorization rules.
- No browser-specific extension is required. Firefox is the initial target, with Chromium as a comparison target after the exact Linux package and UHID access path are established.

An out-of-process boundary is preferred for reuse and to preserve Guardian's current unsafe-code and dependency policies. Process separation does not itself settle licensing obligations or make an untrusted authenticator safe.

## 6. Required security and compatibility gates

No SyntraKey implementation may begin until a separate implementation approval covers these items:

1. **Foundation and licence:** exact tag/commit, source and crate artefacts, transitive dependency tree, SBOM, licence compatibility, distribution model, upstream maintenance status, and written decision whether AGPL-3.0 is acceptable. Review a permissively licensed alternative before accepting an AGPL dependency or derivative.
2. **Protocol completeness:** CTAP versions/commands, ClientPIN protocol versions, PIN token permissions, credential management, discoverable credentials, getNextAssertion, reset, cancellation, timeouts, message/fragment bounds, CBOR duplicate/ambiguity behavior, and exact authenticator capability advertisement.
3. **User interaction:** real UP and UV semantics, secure PIN collection, retry limits, throttling, lockout and recovery, per-RP context, cancellation, unattended-session behavior, and resistance to automatic or spoofed approval.
4. **Key protection:** key generation, non-exportable or wrapped key storage, zeroization, process memory, persistent wrapping keys, TPM provider feasibility, backup/migration, reset, deletion, and no hardware-backed claims without evidence.
5. **Linux service boundary:** dedicated user/group, /dev/uhid ownership/mode, systemd service sandboxing where appropriate, narrow local management IPC, no agent access to device creation or key-management functions, and safe update/restart behavior.
6. **Browser interoperability:** exact Firefox package/build and Chromium build on Linux Mint 22.3 and Debian 13 Trixie, WebAuthn secure-context probe, authenticator discovery, USB/roaming classification, registration, assertion with required UV, cancellation, RP scoping, multiple credentials, process restart, and physical-security-key fallback.
7. **Adversarial validation:** protocol tests, fuzzing of CTAP HID framing/CBOR and parser boundaries, malformed and duplicate encodings, PIN retry/lockout tests, credential-isolation tests, concurrency, resource exhaustion, service compromise assumptions, and independent security review before production use.
8. **Packaging and support:** Debian 13 package build, minimum supported toolchain, runtime library dependencies, upgrade/rollback, uninstall and credential-data retention, and tested Mint compatibility without treating Mint as the sole supported distribution.

The connected development rig is Linux Mint 22.3 Zena, x86_64, kernel 7.0.0-44-generic, Rust/Cargo 1.99.1, Firefox 162.0 (162.0+linuxmint1), and Google Chrome 159.0.8154.58 (159.0.8154.58-1). A no-secret headless localhost probe confirmed secure-context and WebAuthn API availability in both browsers, but no credential ceremony or authenticator discovery was attempted. The platform-authenticator availability API returned false in headless mode; this does not establish availability in a normal interactive desktop session. /dev/uhid is root:root mode 0600 and the UHID module was not loaded at inspection time. Debian 13 remains the target and has not been tested on this host.

## 7. Decision record

| Decision | Current status |
|---|---|
| SyntraKey is a formal reusable Syntra component objective | Approved by maintainer |
| SyntraKey is an authenticator-side CTAP2 component, separate from Guardian RP | Recommended and documented |
| Linux UHID virtual USB is the first integration path to test | Recommended, not yet verified locally |
| soft-fido2 is the closest functional prototype reference | Assessment complete; prototype use not yet approved |
| soft-fido2 is an approved production dependency | Not approved |
| passkey-rs is a drop-in UHID/ClientPIN solution | Rejected for current feature gap |
| webauthn-rs 0.6.3 is approved for Guardian | Not approved: Rust 1.89 exceeds Guardian MSRV 1.88; 0.5.5 remains an unapproved B0 evaluation candidate |
| TPM-backed credential protection exists | Not established |
| Native biometric integration exists | Not established |
| Browser interoperability on the user's machine is verified | Not verified |
| SyntraKey repository or source code has been created | No |
| Guardian dependencies or source have been changed | No |

**B0 preflight status (2026-12-14): PARTIAL / BLOCKED.** This is a historical snapshot. Exact then-current Mint/browser builds and localhost WebAuthn API exposure were recorded; the isolated webauthn-rs 0.5.5 dependency graph was resolved. Later evidence supersedes its missing-tool and build-blocker details; see the 2026-12-22 refresh below. No Debian 13 matrix, credential ceremony, or browser-to-UHID interoperability test had been completed at that snapshot.

## 8. Primary evidence and source snapshots

The conclusions above are based on the following public source snapshots. Branches and package registries may change; any later implementation must pin and re-review an exact commit/tag.

### soft-fido2

- [Repository and README](https://github.com/pando85/soft-fido2)
- [v0.21.0 tag](https://github.com/pando85/soft-fido2/tree/v0.21.0)
- [v0.17.0 release history](https://github.com/pando85/soft-fido2/releases)
- [docs.rs published crate page](https://docs.rs/crate/soft-fido2/latest)
- [Actual AGPL-3.0 LICENSE](https://github.com/pando85/soft-fido2/blob/v0.21.0/LICENSE)
- [Project SECURITY.md](https://github.com/pando85/soft-fido2/blob/v0.21.0/SECURITY.md)
- [Project SECURITY_AUDIT.md](https://github.com/pando85/soft-fido2/blob/v0.21.0/SECURITY_AUDIT.md)
- [Linux UHID transport source](https://github.com/pando85/soft-fido2/blob/v0.21.0/soft-fido2-transport/src/uhid.rs)
- [Virtual authenticator example](https://github.com/pando85/soft-fido2/blob/v0.21.0/soft-fido2/examples/virtual_authenticator.rs)
- [CredentialKeyProvider source](https://github.com/pando85/soft-fido2/blob/v0.21.0/soft-fido2-ctap/src/key_provider.rs)
- [Authenticator configuration source](https://github.com/pando85/soft-fido2/blob/v0.21.0/soft-fido2-ctap/src/authenticator.rs)
- [User-interaction callback source](https://github.com/pando85/soft-fido2/blob/v0.21.0/soft-fido2-ctap/src/callbacks.rs)

### passkey-rs

- [Repository and README](https://github.com/1Password/passkey-rs)
- [Latest surfaced GitHub release v0.6.0](https://github.com/1Password/passkey-rs/releases/tag/passkey-v0.6.0)
- [MIT licence](https://github.com/1Password/passkey-rs/blob/main/LICENSE-MIT)
- [Apache-2.0 licence](https://github.com/1Password/passkey-rs/blob/main/LICENSE-APACHE)
- [Linux HIDRAW authenticator client](https://github.com/1Password/passkey-rs/blob/d619c62515ed34a62152393e2d341023726b4433/passkey-authenticator/src/linux.rs)
- [CTAP2 API and sealed trait](https://github.com/1Password/passkey-rs/blob/d619c62515ed34a62152393e2d341023726b4433/passkey-authenticator/src/ctap2.rs)
- [User validation interface](https://github.com/1Password/passkey-rs/blob/d619c62515ed34a62152393e2d341023726b4433/passkey-authenticator/src/user_validation.rs)
- [Authenticator getInfo implementation](https://github.com/1Password/passkey-rs/blob/d619c62515ed34a62152393e2d341023726b4433/passkey-authenticator/src/authenticator/get_info.rs)
- [Authenticator makeCredential implementation](https://github.com/1Password/passkey-rs/blob/d619c62515ed34a62152393e2d341023726b4433/passkey-authenticator/src/authenticator/make_credential.rs)
- [Authenticator getAssertion implementation](https://github.com/1Password/passkey-rs/blob/d619c62515ed34a62152393e2d341023726b4433/passkey-authenticator/src/authenticator/get_assertion.rs)

### Guardian relying-party candidate and standards

- [webauthn-rs 0.6.3 documentation](https://docs.rs/webauthn-rs/0.6.3/webauthn_rs/), [normalized manifest](https://docs.rs/crate/webauthn-rs/0.6.3/source/Cargo.toml), and [crates.io version page](https://crates.io/crates/webauthn-rs/0.6.3) — exact published archive declares Rust 1.89/MPL-2.0; not compatible with Guardian current Rust 1.88 MSRV.
- [webauthn-rs 0.5.5 normalized manifest](https://docs.rs/crate/webauthn-rs/0.5.5/source/Cargo.toml) and [crates.io version page](https://crates.io/crates/webauthn-rs/0.5.5) — exact published archive declares Rust 1.88/MPL-2.0; B0 evaluation candidate only, not selected or approved.
- [webauthn-rs-core 0.5.5 dependency metadata](https://docs.rs/crate/webauthn-rs-core/0.5.5) — includes OpenSSL and parser/X.509 dependencies.
- [GHSA-22w3-693w-x895](https://github.com/kanidm/webauthn-rs/security/advisories/GHSA-22w3-693w-x895) — origin-validation suffix issue affecting versions through 0.5.4; fixed in 0.5.5.
- [W3C Web Authentication Level 3](https://www.w3.org/TR/webauthn-3/)
- [FIDO CTAP specifications](https://fidoalliance.org/specifications/)
- [Linux UHID userspace API documentation](https://docs.kernel.org/hid/uhid.html)


## 9. B0 local preflight checkpoint — 2026-12-14

The detailed exact-host, browser, UHID, dependency-resolution, build-blocker, advisory, and evidence-path record is maintained in §18 of docs/PHASE_B_SLICE_B_IMPLEMENTATION_PLAN.md. The key decision remains unchanged: the 0.5.5 relying-party candidate is not approved; 0.6.3 does not meet Guardian's current Rust 1.88 MSRV. The current host is Linux Mint 22.3 rather than the Debian 13 first-release target. Localhost API presence is verified, but no WebAuthn ceremony or authenticator transport has been tested. The full dependency advisory scan and a reproducible Rust 1.88 build remain outstanding. This assessment does not authorize installation, permission changes, dependency adoption, implementation, or production use.


## 10. B0 preflight evidence update — 2026-12-16

**This dated update supersedes the environment/build/audit status statements in §9 only.** Section 9 remains a historical record of the 2026-12-14 checkpoint.

Since that snapshot:

- The isolated webauthn-rs 0.5.5 evaluation was completed with Rust 1.88.0: locked all-targets check, Clippy with warnings denied, rustfmt, metadata/lock validation, and cargo audit passed. The evaluation binary contains no tests; this is build evidence, not API behavior coverage. The audit found zero known vulnerabilities in the evaluated lockfile at scan time.
- The previously missing OpenSSL development headers were installed as one exact host package, `libssl-dev=3.0.13-0ubuntu3.18`; post-install package and pkg-config checks passed. This was a development-host prerequisite, not a Guardian runtime or dependency change.
- An isolated strict duplicate-key JSON guard prototype was created outside the repository. Its 29 unit tests and two parser-gate integration tests passed on Rust 1.88.0; format, check, and Clippy gates passed. The integration test reproduces the candidate parser accepting a duplicate unknown top-level key while the guard rejects it before deserialization, and verifies the valid path passes the original immutable byte slice onward.
- A deterministic 100,000-case mutation campaign and an extended 303-second coverage-guided campaign completed. The latter recorded 4,270,786 executions, 1,258 coverage counters, 4,423 feature edges, no observed crash/timeout/OOM, and zero crash artifacts. This is bounded fuzz evidence, not exhaustive coverage.
- The two targeted parser-gate integration tests passed under Miri. The full 29-test Miri suite remains incomplete because the resource-budget stress test was stopped after about 195 seconds to bound compute.
- The exact 0.5.5 UP/UV source review and its policy implications are recorded in the local review notes and the normative [Required UP/UV Acceptance Matrix](SYNTRAKEY_REQUIRED_UV_ACCEPTANCE_MATRIX.md).

The isolated parser prototype and its fuzz harness are not part of Guardian and have not been integrated. The 0.5.5 candidate remains unselected. The local host remains Linux Mint 22.3, not Debian 13. No interactive WebAuthn ceremony, physical FIDO2 key test, SyntraKey UHID/CTAP2/ClientPIN test, or independent third-party security review has been completed. BE/BS policy remains undecided.

See [B0 Security Review Package](B0_SECURITY_REVIEW_PACKAGE.md) for the consolidated evidence inventory, exact local artifact hashes, limitations, reviewer scope, and next gates.

**B0 remains PARTIAL / BLOCKED.** No dependency selection, Guardian source integration, authenticator implementation, device-permission change, production approval, or release is authorized by this evidence update.


## 11. Physical control authenticator first; SyntraKey Virtual later — 2026-12-22

### Recommended validation order

1. **Physical control key first.** Use a dedicated FIDO2 security key that independently implements CTAP2 and a real user-verification mechanism accepted by the target browser (for example, authenticator-managed PIN/ClientPIN, with the exact protocol/version verified). Confirm user presence and user verification separately. The key generates and retains its credential private key inside the authenticator; Guardian receives only the normal WebAuthn result and verifies the assertion. Do not copy a private key, credential database, or secret file onto an ordinary USB stick.
2. **Freeze the compatibility matrix before purchase or support claims.** Record Debian 13 Trixie, exact browser package/version, RP origin and RP ID, physical key model/firmware, CTAP version, ClientPIN/UV behavior, and the exact registration/assertion/negative tests. A generic USB storage device, Bluetooth adapter, keyboard, mouse, or phone/tablet listing is not evidence of a FIDO authenticator. The maintainer has selected the Yubico Security Key C NFC as the intended physical control model: the manufacturer lists FIDO2 Level 2, CTAP 2.1, FIDO HID, USB-C and NFC, and Yubico's technical documentation confirms FIDO2 PIN support for the Security Key Series. This selection is not local compatibility evidence. USB-C is the initial transport; NFC requires a separate compatible reader/client test. Manufacturer specifications are not local security acceptance; actual `fido2-token -L`/`-I` enumeration and the full real-ceremony matrix remain required. See [Yubico product specifications](https://www.yubico.com/ca/product/security-key-c-nfc-by-yubico-black/) and [FIDO2 PIN documentation](https://docs.yubico.com/yesdk/users-manual/application-u2f/u2f-pin.html).
3. **Virtual authenticator second.** SyntraKey Virtual is a separate software authenticator that may later expose a virtual external/roaming CTAP HID device through Linux UHID. It is suitable first for isolated engineering tests and controlled development. It is not a hardware security key, hardware-backed credential store, or physical touch device. Never claim those assurances from a software prompt or a virtual UP signal.
4. **Keep the roles separate.** Guardian remains the WebAuthn relying party and owns challenges, origins, immutable-document digest binding, and final authorization. The browser is the WebAuthn client. A physical FIDO2 key or SyntraKey Virtual is the authenticator. SyntraKey never becomes Guardian's relying party or grants Guardian authority.

The maintainer has since selected a Yubico Security Key C NFC as the intended physical control key; purchase remains the maintainer's action. This model selection does not authorize SyntraKey implementation or production use. The exact CTAP2 capabilities and UV behavior still require read-only device inspection and a real, separately approved test ceremony. Only after the physical control path is validated should a separately reviewed SyntraKey Virtual prototype be considered; its licence, transport, unsafe UHID boundary, credential protection, ClientPIN, UP/UV, and independent security gates remain open.

### Current local preflight refresh

Read-only recheck on 2026-12-22:

- Host OS: Linux Mint 22.3 Zena; kernel `7.0.0-44-generic`. This is still not Debian 13 Trixie acceptance evidence.
- Firefox `162.0.1`; Google Chrome `159.0.8154.112`.
- `fido2-token`, `fido2-assert`, and `fido2-cred` are now installed at `/usr/bin/`. `ykman` is not installed.
- `fido2-token -L` returned no authenticator entries. USB enumeration showed no recognizable FIDO2 security key; `/dev/hidraw0` and `/dev/hidraw1` exist but are root-owned mode `0600` and are not identified as FIDO authenticators by the FIDO2 enumeration command.
- `/dev/uhid` exists as `root:root` mode `0600`; no permissions, ownership, groups, udev rules, modules, or kernel settings were changed.
- No registration/assertion ceremony, CTAP2 ClientPIN, UP/UV test, authenticator discovery, UHID virtual-device test, or Debian 13 browser test was performed. The newly available command-line tools improve diagnostic capability but do not prove that hardware is connected or that WebAuthn works end to end.

**B0 remains PARTIAL / BLOCKED.** The immediate next physical step is not to select a random USB stick: it is to freeze the target Debian 13/browser/security-key compatibility matrix, then obtain and validate the already selected Yubico Security Key C NFC for CTAP2 operation and required UV on that exact matrix. The selected model is not yet connected, enumerated, or validated for this project. SyntraKey Virtual remains a separate future implementation track, not a substitute for the physical control test.

### Selected physical control model — manufacturer specification only; not yet connected

The maintainer selected the Yubico Security Key C NFC. Yubico lists this exact model as USB-C 2.0, NFC (ISO 14443-3 Type A), FIDO HID, FIDO2 Level 2, CTAP 2.1, FIDO U2F, and 100 FIDO2 passkey slots. The product is FIDO-only: PIV, OpenPGP, OATH, Yubico OTP, and challenge-response are not supported. The product page describes FIDO2 PIN/passkey management through the desktop Yubico Authenticator. See the [official Yubico model specification](https://www.yubico.com/ca/product/security-key-c-nfc-by-yubico-black/).

These are manufacturer-declared properties, not evidence from a device connected to this host. On receipt, the first phase is read-only: fido2-token -L and fido2-token -I DEVICE. Record the actual CTAP versions/options and any advertised ClientPIN/UV protocol. Do not run fido2-token -S, -C, or -R, and do not create/delete credentials during discovery. A PIN setup/change or disposable test credential is a separate action requiring explicit approval; the maintainer enters any PIN locally. Verify actual required UV by a successful signature-verified assertion with UP=1 and UV=1, never by the product label or a PIN prompt alone.

USB-C is the initial desktop transport. NFC needs a compatible reader/client and is a separate acceptance result. A successful Linux Mint test is not Debian 13 Trixie acceptance.
