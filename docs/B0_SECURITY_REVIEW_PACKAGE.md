# B0 Security Review Package

**As of:** 2026-12-23
**Status:** Evidence package preparation; independent review NOT YET PERFORMED.
**Rebased parent:** PR #44 exact head `e2dbde2224774801dd8a8e3c002bc4e581ab6bca` (2026-12-23).
**Evidence snapshot date:** cumulative evidence through 2026-12-16 plus read-only host/tooling refresh on 2026-12-22; the 2026-12-23 parent synchronization adds no new platform or authenticator evidence and does not represent an independent security review or a completed authenticator ceremony.
**Decision boundary:** Read-only research and isolated evaluation only. The physical control-key model is selected for planned compatibility testing, but no authenticator implementation/library, dependency, parser integration, credential enrollment, or production integration is selected or approved.

## 1. Purpose

This document is a handoff brief for an independent security reviewer. It consolidates source-level findings and isolated test evidence so the reviewer can challenge the assumptions, reproduce the relevant evaluations, and identify missing controls.

A successful local test, source inspection, CI run, or this document is not an independent security review. The reviewer must receive the exact source/evidence artifacts identified below; summaries alone are insufficient.

## 2. System boundary under review

- **Guardian** is the WebAuthn relying party (RP). It owns challenges, origin/RP validation, credential state, document-digest binding, assertion verification, and the final authorization decision.
- **SyntraKey** would be a separate FIDO2/CTAP2 authenticator. It would not be the RP, browser, or authority issuer.
- **Browser** is the WebAuthn client and transport intermediary.
- The proposed approval flow binds a fresh one-use RP challenge to the exact immutable authorization-document digest. WebAuthn authenticates use of a credential for that challenge; it does not sign the full document or prove what the human saw.
- Slice B's proposed result is host-only verified evidence, not a capability grant. Durable replay protection and grant issuance remain later slices.

The reviewer should assess the complete trust boundary, including the host, browser, trusted approval UI, service identity, IPC, credential store, and any virtual HID device. A compromised host/browser/UI remains a residual risk unless separately mitigated and evidenced.

## 3. Verified source-level findings

### 3.1 Candidate RP library: webauthn-rs 0.5.5

Exact locally reviewed source identities:

- `webauthn-rs-0.5.5/src/lib.rs`: SHA-256 `c5299f99d8c11e4f47848b2b13408f361201065cd7118db6fbcfe8dca46703f9`
- `webauthn-rs-core-0.5.5/src/core.rs`: SHA-256 `1d45b8e9712c2bccd4bcd81adfc0bc44be82816c6cf46f4758f934f175aeebff`
- `webauthn-rs-core-0.5.5/src/interface.rs`: SHA-256 `ff87a37c8393cae69e258c39bb1e0be089140b1c20262fa6772fbb733e67cfdc`

Observed in those exact sources:

- Generic passkey registration requests UV `Required`; its attestation conveyance is `None`, and it does not constrain attachment.
- Generic passkey authentication requests UV `Required`.
- Core registration checks RP ID hash and rejects missing UP and missing UV when the saved registration policy is Required.
- Core assertion verification rejects missing UP and missing UV under Required, verifies the assertion signature, and only then exposes verified authenticator data through the result path.
- `AuthenticationResult::user_verified()`, `backup_eligible()`, and `backup_state()` are public getters over the successfully verified authenticator data. There is no public UP getter; the high-level verifier enforces UP internally.
- Security-key convenience registration and authentication helpers request UV `Preferred` by default. They are not acceptable substitutes for the mandatory-UV approval contract.
- The opt-in `danger-user-presence-only-security-keys` feature is prohibited for Guardian.
- The library's cross-account credential-ID uniqueness check is commented out in the reviewed registration path. Guardian must enforce global credential-ID uniqueness in its host-owned credential store before activation.
- The generic registration helper does not reject synchronized/backup-eligible authenticators by default, and the authentication helper permits a false-to-true BE transition. Guardian's BE/BS policy remains an explicit unresolved decision.
- With attestation conveyance `None`, registration UP/UV flags are browser-delivered policy evidence, not cryptographically attested authenticator proof. Assertions must still prove signed UP=1 and UV=1 after signature verification.

These are source observations, not evidence of browser or authenticator behavior. No API-level serialized-options regression test or real ceremony has been completed. The crate remains an evaluation candidate only.

### 3.2 Strict duplicate-key JSON guard — isolated evaluation prototype

The prototype is outside the Guardian repository at:

`~/.syntra-guardian/b0-preflight-20261214/strict-json-validator/`

It is not production code and is not integrated into Guardian or a WebAuthn service. Exact evaluator identities from the recorded Rust 1.88/Miri checkpoint:

- `Cargo.toml`: SHA-256 `cb8bcc8469aa6c0cae571754d2977cd4a232c6d2b59980cbbe8c17d4a1bd7fc4`
- `Cargo.lock`: SHA-256 `6d8e0418ccf17d04dadc7b6cab74fa5e54a6d2e11a824e24e0ff53741e07cbba`
- `src/lib.rs`: SHA-256 `9036bf3aaca0ad8be2aa69653a8fffc1f9028fcecd2127ccc08f78bcba6b2329`
- `tests/webauthn_parser_gate.rs`: SHA-256 `1bfc7a32339ea689e81f4a0f5efa9b0d17def019771d568baf598a5da61469b1`

Pinned evaluation dependencies: `serde = 1.0.230`, `serde_json = 1.0.157`, and `webauthn-rs-proto = 0.5.5`.

Design and bounds:

- Streaming `serde_json::Deserializer` custom Visitor/MapAccess; no intermediate JSON object/map is constructed.
- A per-object set rejects duplicate decoded member names at every object depth, including duplicate unknown keys and equivalent escaped spellings.
- Requires one JSON object at the root and end-of-input after optional whitespace.
- Rejects malformed JSON, invalid roots, trailing data, and duplicate keys.
- Limits: input 65,536 bytes; nested value depth 32; total JSON values 8,192 including root; decoded key length 1,024 UTF-8 bytes.
- It does not normalize Unicode; distinct code-point sequences remain distinct JSON strings.
- It does not modify input bytes. The intended future sequence is validate, then pass the same immutable original byte slice to the WebAuthn parser.

Recorded verification:

- Rust/Cargo 1.88.0: 29 unit tests and 2 parser-gate integration tests passed; formatting, all-targets check, and Clippy with warnings denied passed.
- The parser-gate regression reproduces that the candidate `CollectedClientData` parser accepts a duplicate unknown top-level key; the guard rejects that same input before deserialization.
- A valid unique-key document passes through the guard to the WebAuthn parser using the unchanged original byte slice.
- A deterministic 100,000-case mutation campaign is recorded in the evaluator README.
- Extended coverage-guided libFuzzer campaign: 303 seconds, 4,270,786 executions, 1,258 coverage counters, 4,423 feature edges, no observed crash/timeout/OOM, and zero crash artifacts. The retained corpus contained 1,258 entries after the run. These counters are not source-line coverage and this bounded campaign is not exhaustive.
- The evaluator and fuzz lockfiles were audited against the local RustSec advisory database. The recorded scans found zero known vulnerabilities (45 evaluator dependencies; 57 fuzz dependencies). The database snapshot reported 1,645 advisories but did not record its last-update timestamp.
- Miri default-mode parser-gate integration tests passed 2/2. The full 29-test Miri suite did not complete: the resource-budget stress test ran for about 195 seconds and was stopped to bound compute. An optional symbolic-alignment mode also reported a diagnostic in a memchr x86 SSE2 path; that mode can produce false positives. Do not describe the full Miri suite as passing.

The external reviewer must be given the exact local prototype and fuzz harness artifacts, not only this summary. The artifacts are not currently committed to this repository.

### 3.3 Isolated webauthn-rs 0.5.5 build evaluation

A separate scratch evaluation resolved and pinned webauthn-rs 0.5.5 without changing Guardian's Cargo.toml, Cargo.lock, source, CI, or runtime.

Rust 1.88.0 verification passed for locked all-targets check, Clippy with warnings denied, rustfmt, metadata/lock validation, and cargo audit. The scratch executable had zero tests; this is build-compatibility evidence, not API behavior coverage. The recorded dependency audit found zero known vulnerabilities in that evaluated lockfile. This does not select the crate or establish production readiness.

## 4. Open decisions and unverified requirements

The following remain open and must not be inferred from the evidence above:

1. **Independent review:** no independent third-party security review has yet been completed.
2. **Dependency selection:** webauthn-rs 0.5.5 remains a candidate only. No production dependency is approved.
3. **BE/BS policy:** accept/reject rules for backup-eligible and backup-state credentials, including BE transitions, are not formally adopted.
4. **API-level tests:** generated registration/assertion options must be tested to prove the serialized UV policy is exactly Required; source inspection alone is insufficient.
5. **Parser integration:** the duplicate-key guard is an isolated prototype, not Guardian code. Its API, placement, ownership, limits, error handling, and exact-byte handoff require independent review and a separately approved integration design.
6. **Debian 13:** the development host is Linux Mint 22.3, not Debian 13 Trixie. The target OS/browser matrix remains untested.
7. **Real WebAuthn ceremonies:** no interactive registration/assertion with a physical FIDO2 key has been completed.
8. **SyntraKey:** no real UHID/CTAP2 browser interoperability, ClientPIN ceremony, or genuine UP/UV authenticator test has been completed. No UHID permissions or kernel settings were changed.
9. **Credential lifecycle:** global uniqueness, revocation, backup flags, counters, recovery, and migration require implementation-level tests.
10. **Trusted presentation and host boundary:** the trusted approval UI, service identity, IPC, bootstrap, packaging, and host-compromise assumptions remain design gates.
11. **Miri:** targeted parser-gate tests passed; full-suite Miri remains incomplete.
12. **Assurance claims:** no SOC 2 audit/report, FIDO certification, hardware-backed assurance, cryptographic immutability, or production security approval is established.

The browser probe on the current Linux Mint host established only localhost secure-context/API availability in headless Firefox and Chrome. It did not invoke `create()` or `get()`, create credentials, or test a key.

## 5. Independent reviewer scope and expected deliverable

The reviewer should independently examine at least:

- WebAuthn Level 3 conformance and the distinction between registration flags under attestation None and signed assertion flags.
- Required UP/UV enforcement in both request construction and server-side verification, including historical credentials and all fallback paths.
- Parser differential risks, duplicate-key handling at all nesting levels, raw-byte preservation, UTF-8/escape handling, resource bounds, recursion, allocation behavior, and fuzz/Miri limitations.
- Challenge freshness, one-time consumption, exact origin/RP ID, session/principal binding, document-digest binding, replay, concurrency, and revocation races.
- Credential-ID uniqueness, BE/BS transitions, signature counters, credential lifecycle, recovery, and migration.
- SyntraKey CTAP2 ClientPIN, actual user verification and user presence, retry/lockout behavior, key protection, persistence, and false-flag resistance.
- Linux UHID unsafe boundary, device permissions, service isolation, IPC, browser discovery, and external/roaming classification.
- Trusted approval UI integrity, complete document presentation, logging/privacy, packaging/update integrity, and residual host/browser compromise risk.

Expected review output:

- Reviewer identity, qualifications, independence/conflict disclosure, date, and exact source/evidence hashes reviewed.
- Findings ranked by severity, each with affected component/source location, threat scenario, reproducible evidence, impact, and recommended remediation.
- Explicit statement of what was not reviewed or could not be reproduced.
- Retest evidence for remediated findings and a residual-risk disposition.
- No blanket statement that the system is "secure"; conclusions must be bounded to the reviewed revision and tested scope.

## 6. Evidence inventory

Primary local evidence root: `~/.syntra-guardian/b0-preflight-20261214/`.

Key records:

- `WEBAUTHN_0_5_5_SAFE_API_PATH_REVIEW.md`
- `WEBAUTHN_0_5_5_UP_UV_REVIEW.md`
- `strict-json-validator/README.md`
- `strict-json-validator/src/lib.rs`
- `strict-json-validator/tests/webauthn_parser_gate.rs`
- `strict-json-validator-final-verification.log`
- `webauthn-parser-gate-rust-1.88-final-verification.log`
- `strict-json-extended-fuzz-run.log`
- `strict-json-extended-fuzz-audit.json`
- `strict-json-extended-post-fuzz-verification-final.log`
- `strict-json-miri-parser-gate-tests.log`
- `webauthn-rs-0.5.5-rust-1.88-final-verification.log`
- `webauthn-rs-0.5.5-rust-1.88-audit.json`

The evidence root also contains browser probe artifacts and exact dependency-resolution records. Secret keys and unrelated operational credentials are not part of the reviewer package and must not be shared.

## 7. Current gate and next sequence

**B0 status: PARTIAL / BLOCKED.**

Verified: source-level API observations; isolated bounded parser prototype; Rust 1.88 evaluator checks; bounded mutation and coverage-guided fuzz campaigns; targeted Miri parser-gate tests.

Not verified: independent review; production parser integration; API-level option serialization tests; Debian 13 interactive browser ceremonies; physical FIDO2 control; SyntraKey UHID/CTAP2/ClientPIN ceremonies; production credential lifecycle and durable authorization.

Next safe sequence:

1. Prepare and checksum a sanitized, reproducible artifact bundle for the independent reviewer. Do not include secrets or private credentials.
2. Obtain independent review against the exact source hashes and this acceptance contract.
3. Resolve findings and formally decide BE/BS policy, dependency selection, and platform scope.
4. Add API-level regression tests and a separately approved parser-integration design.
5. Complete Debian 13 browser and physical-key control testing; test SyntraKey only if its separate architecture, licence, and device-access gates are approved.
6. Reassess B0 closure only after all applicable evidence and independent review are complete.

This package is documentation and review preparation only. It does not authorize dependencies, source integration, credential handling, device permissions, production runtime changes, release, or merge.


## 8. Read-only physical-authenticator and tooling refresh — 2026-12-22

- Host remains Linux Mint 22.3 Zena, kernel `7.0.0-44-generic`; Debian 13 Trixie remains the intended target and is not validated on this host.
- Firefox `162.0.1` and Google Chrome `159.0.8154.112` are installed.
- `fido2-token`, `fido2-assert`, and `fido2-cred` are now installed at `/usr/bin/`; `ykman` remains unavailable. `fido2-token -L` enumerated no authenticators.
- USB enumeration found no recognizable FIDO2 security key. `/dev/hidraw0` and `/dev/hidraw1` are root-owned mode `0600` but are not established as FIDO authenticators. `/dev/uhid` remains `root:root` mode `0600`.
- No device permissions, groups, udev rules, kernel modules/settings, credential records, or authenticator state were changed. No registration/assertion, CTAP2 ClientPIN, actual UP/UV, UHID virtual authenticator, or Debian 13 browser test was performed.
- The FIDO2 CLI tools are available now and can support further read-only/controlled diagnostics, but their presence is not evidence that a physical key is attached or that a ceremony succeeds.
- The maintainer selected the Yubico Security Key C NFC as the intended external FIDO2 control key. Yubico's official model specification lists USB-C, NFC, FIDO HID, FIDO2 Level 2, CTAP 2.1, FIDO U2F, and 100 FIDO2 passkey slots; it is FIDO-only and does not provide PIV, OpenPGP, OATH, Yubico OTP, or challenge-response. These are manufacturer-declared properties only; the key has not yet been connected or inspected. See the [official Yubico specification](https://www.yubico.com/ca/product/security-key-c-nfc-by-yubico-black/).
- On receipt, perform read-only enumeration (fido2-token -L) and device information inspection (fido2-token -I DEVICE) first. Do not use -S, -C, or -R, or create/delete credentials during discovery. A PIN change/setup or disposable test credential operation requires separate explicit approval, a dedicated test RP, and local PIN entry by the maintainer. USB-C is the first desktop path; NFC requires a compatible reader/client and is a separate test.
- Validation order recommendation: first obtain/validate a dedicated physical FIDO2 security key with CTAP2 and the required authenticator-controlled UV behavior as the control authenticator; do not use an ordinary USB storage drive or copy private credential material onto one. A SyntraKey Virtual software authenticator over Linux UHID is a separate later development/test track and is not equivalent to the physical control key. No purchase or SyntraKey implementation is approved by this evidence package.
- **B0 remains PARTIAL / BLOCKED.** Independent review, Debian 13/browser matrix, physical-key registration/assertion, signed UP/UV verification, SyntraKey UHID/CTAP2/ClientPIN, and all other release gates remain open.
