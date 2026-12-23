# Slice B Required User Verification (UP/UV) Acceptance Matrix

**Status:** Proposed security acceptance contract; design-only; no implementation or dependency approval.
**Parent plan:** `docs/PHASE_B_SLICE_B_IMPLEMENTATION_PLAN.md`
**Evidence basis:** Read-only source review of the isolated `webauthn-rs 0.5.5` candidate on 2026-12-16.
**Decision boundary:** This matrix defines required outcomes. It does not select a library, authenticator, browser, transport, or production configuration.

## 1. Security invariant

Every assertion that can produce a Slice B `VerifiedAuthorization` must demonstrate both flags in authenticator data covered by the assertion signature:

- **UP (User Presence):** the signed authenticator data has the User Present flag set.
- **UV (User Verification):** the signed authenticator data has the User Verified flag set.

For assertions, both flags must be checked by the server after verifying the assertion signature. A browser response field, UI message, callback, authenticator label, transport type, or client-supplied boolean is not evidence of either flag.

For registration, the RP must inspect the returned attestation object's authenticator data and enforce the UP/UV bits required by its policy. However, the parent plan specifies attestation conveyance `none`: the WebAuthn None attestation statement is an empty map and supplies no authenticator attestation signature or trust path. Therefore registration UP/UV bits in that response are policy checks on data delivered by the browser, not cryptographically authenticated proof of authenticator behavior or model. Do not describe them as signed/attested, and do not infer hardware identity or provenance from them. Mandatory UV on every subsequent signed assertion remains the decisive approval-time check.

The relying party must request user verification as **Required** and independently reject an assertion unless the verified authenticator data contains both UP and UV. Requesting Required is necessary but is not the sole acceptance check. No `Preferred`, `Discouraged`, presence-only, or silent fallback mode is permitted for this approval path.

Enrollment must request UV as Required and reject a registration response whose returned authenticator data lacks either UP or UV. Because attestation is `none`, this registration-time flag check does not authenticate the authenticator's claims. A credential becomes usable for approval only when a later assertion independently passes signature verification and has both UP and UV. Enrollment without the required request/flags must not create an approval-eligible credential.

## 2. Source-review finding that drives this contract

The read-only review of the exact isolated `webauthn-rs 0.5.5` source found:

- Core assertion verification rejects missing UP.
- Generic passkey authentication requests UV **Required**.
- Security-key convenience authentication requests UV **Preferred** by default. Under that policy, missing UV may be accepted for a credential that was not UV-verified at registration.
- Security-key registration also requests UV **Preferred** by default.
- The opt-in dangerous user-presence-only feature is not enabled in the isolated candidate's default feature set, but must remain prohibited by Guardian policy.

The parent plan's `attestation: none` privacy choice also limits registration assurance: the None attestation statement is empty, so the RP receives no cryptographic authenticator attestation. The RP still checks the registration UP/UV flags as required by WebAuthn policy, but must not treat those flags as attested hardware proof.

Therefore, the security-key convenience helpers cannot be accepted as proof of Guardian's mandatory-UV invariant. A generic passkey API may be evaluated for an external/roaming authenticator, but browser discovery, attachment classification, and actual UV behavior must be demonstrated on supported builds. No API path is approved by this matrix.

## 3. Normative policy

1. Configure registration creation options with `authenticatorSelection.userVerification: "required"` and assertion request options with `userVerification: "required"`. These are distinct WebAuthn option locations. The RP must independently reject an assertion unless the verified authenticator data contains both UP and UV. Requesting Required is necessary but is not the sole acceptance check.
2. Configure the selected server-side WebAuthn verifier to require UV. Do not rely solely on browser request options.
3. During registration, require the returned attestation object's authenticator data to report UP=1 and UV=1; this Guardian enrollment flow must not use conditional mediation, which changes the WebAuthn registration UP check. Document that `attestation: none` does not cryptographically authenticate those registration flags. During every assertion, after verifying the signature, require UP=1 and UV=1 in the signed authenticator data.
4. Record in host-owned credential state that the RP requested Required and observed UV=1 in the registration response. Mark this as a browser-delivered registration policy result under `attestation: none`, not as cryptographic authenticator attestation. Credentials whose records do not show the required request and observed flag are ineligible until replaced/re-enrolled through the approved local-console workflow.
5. Require UV on every assertion, even when a credential was enrolled with UV. Historical enrollment state never permits a UV-less approval.
6. Reject missing, malformed, contradictory, or untrusted verification state. Never infer UV from a successful PIN dialog, UI prompt, device name, transport, or an authenticator's claimed capability.
7. Do not enable presence-only or weakened-UV features. Treat a library default change, configuration drift, feature change, or dependency upgrade as a security-sensitive review event.
8. Keep UP and UV separate: a software interaction or button/touch event does not prove PIN/biometric verification, and successful PIN verification does not by itself prove a physical touch.
9. Do not claim the exact verification method (PIN, biometric, local OS unlock) unless the authenticator and protocol provide trustworthy evidence and that claim is independently reviewed. The RP's required assurance here is the verified UV flag, not an unsupported method-specific claim.
10. No successful ceremony alone issues a capability or grant. Existing Slice B non-authority and Slice C/D boundaries remain unchanged.

## 4. Required acceptance matrix

| ID | Phase / condition | Test stimulus | Required result |
|---|---|---|---|
| UV-REG-01 | Registration request | Inspect generated creation options | `authenticatorSelection.userVerification` is exactly `required`; no fallback |
| UV-REG-02 | Registration success | Registration response's attestation-object authenticator data reports UP=1 and UV=1; UV was requested as Required | Registration policy checks pass; no authenticator attestation or hardware provenance is inferred; credential still needs a successful signed UV assertion before approval |
| UV-REG-03 | Registration missing UV | Registration response's attestation-object authenticator data has UV=0 | Reject; do not activate or persist an approval-eligible credential |
| UV-REG-04 | Registration missing UP | Registration response's attestation-object authenticator data has UP=0 | Reject; no credential activation |
| UV-REG-05 | Registration legacy state | Existing credential record does not show that UV was requested as Required and UV=1 was observed in registration authenticator data | Treat as ineligible; require local-console replacement/re-enrollment; do not represent the stored flag as attestation proof |
| UV-AUTH-01 | Assertion request | Inspect generated request options | `PublicKeyCredentialRequestOptions.userVerification` is exactly `required`; no downgrade |
| UV-AUTH-02 | Assertion success | Valid fresh assertion, signature and challenge checks pass, UP=1 and UV=1 | May produce the crate-private verified result only after all other Slice B checks pass |
| UV-AUTH-03 | Assertion missing UV | Valid signature/challenge but UV=0 | Reject; no verified result, no authorization side effect |
| UV-AUTH-04 | Assertion missing UP | Valid signature/challenge but UP=0 | Reject; no verified result |
| UV-AUTH-05 | Historical UV absent | Credential was registered without UV, then returns UV=0 | Reject; no grandfathering |
| UV-AUTH-06 | Historical UV present | Credential was registered with UV but assertion returns UV=0 | Reject; registration UV does not waive assertion UV |
| UV-AUTH-07 | Client/server disagreement | Client-facing object or test adapter claims UV=true while signed authenticator data has UV=0 | Reject based only on verified authenticator data |
| UV-AUTH-08 | Wrong credential / principal | Credential is inactive, revoked, or mapped to another principal | Reject regardless of UP/UV flags |
| UV-AUTH-09 | Replay / stale challenge | Validly formed UP=1, UV=1 assertion reuses expired, consumed, or wrong-document challenge | Reject; UP/UV do not override challenge binding |
| UV-LIB-01 | Library policy | Candidate API or wrapper resolves to Preferred/Discouraged | Fail configuration/adapter test; path is not eligible |
| UV-LIB-02 | Dangerous feature | Presence-only/UV-weakening feature is enabled directly or transitively | Fail dependency/configuration gate |
| UV-LIB-03 | Upgrade regression | Dependency/API/default-feature update changes UV policy or acceptance behavior | Block until matrix reruns and review approves |
| UV-LIB-04 | Verified-result UV exposure | Successful verifier result reports UV=false or does not expose an authenticator-derived UV result after signature verification | Adapter rejects; no verified result or state transition |
| UV-LIB-05 | Credential ID uniqueness | Registration attempts to reuse a credential ID already stored for any principal | Reject before activation; host-owned uniqueness check is mandatory |
| UV-SK-00 | Candidate-key read-only discovery | Proposed candidate Yubico Security Key C NFC: enumerate with fido2-token -L and inspect device information with fido2-token -I DEVICE | Record sanitized model/capability information only; no PIN, configuration, credential, or reset operation; manufacturer specifications are not local test evidence |
| UV-SK-01 | Physical roaming key | Proposed candidate Yubico Security Key C NFC (or USB-A Security Key NFC variant) on an exact supported browser/RP build; complete registration and assertion with required UV | First approve exact model/connector; verify actual CTAP getInfo capabilities; after separately approved PIN/credential setup, record exact versions and signature-verified UP=1/UV=1; not yet validated for this project |
| UV-SK-02 | SyntraKey UHID roaming device | Exact supported browser discovers external/roaming device and completes CTAP2 registration/assertion | Accept only if real ceremony proves UP=1 and UV=1; no platform attachment claim |
| UV-SK-03 | SyntraKey PIN/UV failure | Wrong PIN, exhausted retries, cancelled PIN prompt, unavailable verification, timeout, or device reset | No assertion accepted; no fallback to UP-only |
| UV-SK-04 | SyntraKey false UV | Device implementation attempts to set UV without completing its defined, verified CTAP2 UV operation | Device conformance test fails; no approval |
| UV-SK-05 | SyntraKey false UP | Device synthesizes presence without the separately specified real user-presence interaction | Device conformance test fails; no claim of physical touch |
| UV-BR-01 | Browser interoperability | Exact Debian 13 browser build + exact authenticator + configured origin/RP ID | Real interactive registration and assertion must pass; API availability alone is insufficient |
| UV-BR-02 | Browser cancellation | User cancels either ceremony or browser reports no UV-capable authenticator | Fail closed; no fallback or verified result |
| UV-STATE-01 | Policy/config drift | Required-UV configuration absent, malformed, or inconsistent between options and verifier | Service remains non-authorizing / startup fails closed |
| UV-STATE-02 | Concurrency / revocation | Assertion races credential revocation or challenge consumption | Existing serialized state rules hold; at most one verified result, and revoked credential cannot win |

## 5. Library adapter acceptance

Before a relying-party library can be selected:

- Demonstrate the exact safe API calls used for both registration and assertion.
- Demonstrate that the request options are Required and the verifier independently enforces Required.
- For registration, demonstrate that the adapter checks UP/UV in the returned attestation object's authenticator data and accurately represents the `none`-attestation limitation (no authenticator attestation signature/trust path).
- For assertions, require a successful high-level verifier result to expose an authenticator-derived UV value only after signature verification, and explicitly reject false. If raw authenticator data is not exposed, exact source review and regression tests must prove the returned result's semantics. The verifier must also reject missing UP before it can return a verified result.
- Enforce credential-ID uniqueness against the complete host-owned credential store before activation; do not assume the library performs a cross-account uniqueness check.
- Demonstrate that missing UV is rejected for credentials enrolled both with and without UV.
- Demonstrate that no security-key convenience helper silently selects Preferred.
- Demonstrate that no dangerous or presence-only feature is enabled.
- Pin the exact dependency graph and feature set; review transitive features and compile-time configuration.
- Add regression tests that fail if any default, feature, or wrapper change weakens the invariant.

If the safe high-level API cannot satisfy these conditions, stop and reassess the candidate. Do not bypass the safe API or implement WebAuthn cryptography manually.

## 6. SyntraKey authenticator acceptance

SyntraKey remains a separate, unselected component. If a future, separately approved prototype is evaluated:

- Its UP mechanism and UV mechanism must be specified independently.
- CTAP2 ClientPIN or another supported authenticator UV mechanism must complete successfully before UV is asserted.
- Incorrect PIN, retry exhaustion, cancellation, missing verification, and internal errors must not result in UV=1.
- A software-generated presence response must not be described as physical touch.
- The CTAP response flags must reflect the actual verified authenticator state; they must not be set merely because a callback returned success or a UI displayed a prompt.
- Key generation, private-key protection, PIN verification, retry counters, credential metadata, and persistence need their own security review.
- UHID/browser discovery and external/roaming classification must be tested on exact supported Debian/browser builds.
- A physical FIDO2 key is the intended control/fallback path for validation. No physical-key ceremony has yet been completed for this project, so do not describe this path as tested or supported until the exact Debian 13/browser/key combination passes the complete applicable matrix.
- The proposed physical control-key candidate is the Yubico Security Key C NFC; it is not purchased, attached, or validated for this project. Yubico lists FIDO2 Level 2, CTAP 2.1, FIDO U2F, FIDO HID, USB-C and NFC. Yubico documentation states that Security Key Series supports a FIDO2 PIN. Treat these as manufacturer statements, not local test evidence. Confirm the target host has USB-C (or select the USB-A Security Key NFC variant) before purchase; verify any attached device with read-only fido2-token -L and fido2-token -I DEVICE before any credential operation. References: [Security Key C NFC specifications](https://www.yubico.com/ca/product/security-key-c-nfc-by-yubico-black/) and [Yubico FIDO2 PIN support](https://docs.yubico.com/yesdk/users-manual/application-u2f/u2f-pin.html).
- The first phase must not set/change a PIN, reset the authenticator, or create/delete credentials. Any PIN or test-credential write operation requires separate explicit approval, a disposable test RP, and local PIN entry by the maintainer. USB-C is the initial desktop path; NFC is separate and requires compatible reader/client support.

## 7. Evidence required per supported combination

For every claimed supported combination, retain a bounded, sanitized test record containing:

- Debian release and exact package version.
- Browser name, exact version, package origin, and configured origin/RP ID.
- Authenticator make/model or exact SyntraKey build identifier and transport classification.
- Registration and assertion test IDs, expected/observed UP and UV outcomes, and pass/fail result.
- Negative-case results for missing UP, missing UV, cancellation, wrong PIN, and unsupported UV.
- Selected RP library version, enabled features, lockfile identity, and relevant configuration fingerprint.
- Test date, reviewer, and artifact hashes where available.

Do not retain PINs, private keys, raw credential secrets, reusable challenge values, or full authentication payloads in ordinary logs. Evidence must be sufficient to reproduce the result without exposing secrets.

## 8. Release gate and current status

No implementation or candidate is approved by this matrix. Before B0 can close, the project still needs:

- Independent security review of this policy and its test oracle.
- A safe library adapter that demonstrably enforces Required at registration and assertion.
- A physical-key control ceremony and exact Debian 13/browser matrix.
- If SyntraKey remains in scope, real UHID/CTAP2 browser interoperability and verified UP/UV ceremonies.
- All applicable negative tests above, plus the existing Slice B challenge, origin, document-digest, revocation, and non-authority tests.

**Current status: PARTIAL / BLOCKED.** The source-level distinction between Preferred and Required is verified. The parent plan's `attestation: none` setting means registration UP/UV flags are checked but not independently authenticated by an attestation signature; approval-time assertions must still carry signed UP=1 and UV=1. No real registration/assertion, physical-key ceremony, SyntraKey ceremony, Debian 13 browser test, or UP/UV enforcement integration has been performed. No dependency selection, production integration, release, or merge is authorized.

## 9. Normative references

- [W3C Web Authentication Level 3 (W3C Recommendation, 25 August 2026)](https://www.w3.org/TR/2026/REC-webauthn-3-20260825/) — normative baseline: §5.4.4 defines registration authenticator-selection criteria; §5.5 defines assertion request options; §7.1 requires RP checks of UP (except conditional mediation) and UV when required during registration; §7.2 defines assertion UP/UV checks; §8.7 defines the None attestation statement as an empty map with no attestation trust path.
- [W3C Web Authentication Level 4 (First Public Working Draft, 15 September 2026)](https://www.w3.org/TR/2026/WD-webauthn-4-20260915/) — supplemental draft only; it is not the normative baseline.
- [MDN: Authenticator data](https://developer.mozilla.org/en-US/docs/Web/API/Web_Authentication_API/Authenticator_data) — describes the UP and UV flag bits in authenticator data.
- [OWASP Web Security Testing Guide: Passkeys and WebAuthn](https://wstg.owasp.org/latest/08-Authentication/12-Passkeys_and_WebAuthn/) — explains the registration `attestation: none` limitation and contrasts signed assertions.
