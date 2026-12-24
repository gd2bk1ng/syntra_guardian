# B0 Execution Runbook: Debian 13 and Physical FIDO2 Control Ceremony

**Status:** Preparation only; no ceremony completed  
**Parent:** PR #45, exact base head \`e2d8f9d34d6d39c497ac84ac3f82c61dec635075\`  
**Target:** Debian 13 Trixie, exact supported browser build, dedicated physical FIDO2 authenticator  
**Security state:** B0 remains PARTIAL / BLOCKED

## 1. Purpose and strict boundary

This runbook turns the existing Required User Verification (UP/UV) acceptance matrix into an operator-ready evidence procedure. It does not select or install a WebAuthn dependency, change a device, create credentials, configure a key, modify host permissions, or complete a security ceremony.

The first run is read-only discovery. A real registration/assertion ceremony must be separately scheduled and performed by the maintainer on the target Debian 13 machine with the selected physical authenticator available. The current evidence record says that this ceremony has not been completed.

**Never do any of the following as part of discovery or evidence preparation:**
- request, display, copy, transmit, store, or commit a FIDO PIN, password, recovery code, private key, or credential secret;
- reset, wipe, configure, set/change a PIN, change retry counters, enroll credentials, or delete credentials;
- run device-mutating commands such as \`fido2-token -C\` (change PIN), \`-D\` (delete credentials or authenticator data), \`-R\` (reset authenticator), or \`-S\` (set PIN/options or enroll authenticator features);
- use \`sudo\`, \`chmod\`, \`chown\`, \`usermod\`, custom udev rules, \`modprobe\`, or permission changes without a separate reviewed operator procedure;
- claim that a device is present, supported, UP/UV-capable, or compatible based only on manufacturer specifications, API availability, a device name, a PIN prompt, or a successful UI interaction.

An ordinary USB storage drive is not a FIDO2 authenticator and must never be used as one.

## 2. Freeze the environment before interpreting results

Create one evidence record per exact machine/browser/authenticator combination. Do not generalize results between machines or browser builds.

Record these fields before ceremony:
- Debian release and point release from \`/etc/os-release\`; architecture and kernel.
- Exact Debian package versions and package origins for \`fido2-tools\`, \`libfido2\`, browser, and any browser integration package.
- Exact browser name, version, package origin, and profile type. Use a clean, dedicated test profile, not the maintainer's everyday profile.
- Exact RP service build, listening address, port, HTTPS/localhost setup, RP ID, and allowed origin. Port is part of the origin but not the RP ID.
- Exact Rust toolchain and the candidate RP library version only if/when a separate B0 decision approves an evaluation. The existing \`webauthn-rs 0.5.5\` review is candidate-only, not a dependency selection.
- Exact lockfile hash, feature set, audit database date/revision, and license result for any subsequently approved dependency evaluation.
- Exact authenticator make/model/firmware, transport used, CTAP version and advertised capability fields as observed locally. Do not publish serial numbers or unique device identifiers.

Debian 13 Trixie is the target. The currently recorded development machine is Linux Mint 22.3, so results from that host cannot satisfy the Debian 13 acceptance gate.

## 3. Read-only host and device discovery

Run from an ordinary user shell. Save sanitized output in the private evidence directory. Redact user names, host names, serial numbers, unique device paths, and other identifying data before attaching any evidence to GitHub.

Suggested read-only commands:

\`\`\`sh
cat /etc/os-release
uname -a
dpkg-query -W -f='\${Package} \${Version}\\n' fido2-tools libfido2-1
fido2-token -V
fido2-token -L
find /dev -maxdepth 1 -name 'hidraw*' -printf '%m %u:%g %p\\n'
lsusb -nn
\`\`\`

Only when \`fido2-token -L\` reports a device, use the exact device path returned by the tool for read-only information inspection:

\`\`\`sh
fido2-token -I /dev/hidrawN
\`\`\`

Replace the example path with the exact enumerated path. Do not guess device paths. \`-L\` lists authenticators found by the OS and \`-I\` retrieves device information; neither is a credential ceremony. The Debian Trixie \`fido2-token(1)\` reference distinguishes read-only \`-L\` and bare \`-I\` operations from PIN change (\`-C\`), credential/data deletion (\`-D\`), reset (\`-R\`), and settings/enrollment (\`-S\`) operations. Only the read-only forms above are permitted in this procedure.

If no device is listed, record **BLOCKED — no authenticator enumerated**. Do not attempt to change permissions or load kernel modules to force discovery. A separate operator investigation can be planned if required.

## 4. Browser and RP preflight

For each browser independently (Firefox first; Chromium only as a separate comparison):
1. Record exact browser binary, version, package origin, and clean test profile identifier.
2. Start only the reviewed local test RP service. Record exact origin, RP ID, port, TLS/localhost arrangement, and service build hash.
3. Confirm the browser reports a secure context and exposes the WebAuthn API. This is a preflight only, not proof of authenticator discovery or ceremony success.
4. Confirm the RP service's configured allowed origin and RP ID exactly match the browser origin and the intended deployment policy.
5. Record browser device-discovery outcome before requesting any credential operation.
6. Stop on origin/RP mismatch, browser error, unsupported build, missing authenticator, or any unclear prompt.

Use a new isolated test profile and a non-production relying-party identity. Do not use a production account, production credential, production origin, or real project secret.

## 5. Normative Required UP/UV contract

Keep User Presence (UP) and User Verification (UV) separate:
- UP is the authenticator-data flag indicating a user-presence test was performed.
- UV is the authenticator-data flag indicating a user-verification test was performed.
- A PIN prompt, user-interface prompt, device name, touch, or successful browser dialog does not independently establish both flags.
- The relying party must request \`userVerification: "required"\` for registration and assertion and must reject any downgraded or missing policy.
- After successful assertion signature verification, require signed authenticator data with UP=1 and UV=1. No presence-only or silent fallback is allowed.
- Registration with attestation conveyance \`none\` does not provide cryptographic authenticator attestation. Record registration UP/UV as browser-delivered policy evidence, not proof of hardware identity/provenance. Every later assertion must still independently pass signed UP/UV checks.

The detailed normative cases remain in \`docs/SYNTRAKEY_REQUIRED_UV_ACCEPTANCE_MATRIX.md\`. This runbook supplements that matrix and does not weaken it.

## 6. Registration ceremony evidence

Only after a separate maintainer-approved test session and a dedicated physical key is present:
1. Record the exact browser/RP/key tuple and the read-only discovery evidence reference.
2. The RP must generate a fresh unpredictable challenge and request registration with \`authenticatorSelection.userVerification\` exactly \`required\`. Do not enable conditional mediation or fallback.
3. Have the maintainer interact with the browser and authenticator locally. The PIN, if required by the device, must be entered directly into the trusted local browser/OS prompt. It must never be shared with the assistant or written to logs.
4. Inspect the registration result through the RP's verified implementation. Require the expected origin, RP ID hash, challenge, credential structure, and returned authenticator data. Require UP=1 and UV=1 for the enrollment policy record.
5. Because attestation is \`none\`, do not infer model, hardware provenance, or attested behavior from those registration flags.
6. Do not activate an approval-eligible credential merely because registration returned success. The credential must subsequently pass a fresh signed assertion with UP=1 and UV=1 and every other B0 check.
7. Record only test ID, expected/observed boolean flags, sanitized result, exact software versions, and evidence digest. Never record PINs, private key material, complete raw assertions, or full credential secrets.

If the safe high-level RP API does not expose enough verified information to enforce this contract, stop. Do not bypass it with handwritten WebAuthn cryptography.

## 7. Assertion ceremony evidence

For each assertion:
1. RP creates a fresh one-use challenge bound server-side to the exact canonical authorization-document digest, principal, and session.
2. RP request options serialize \`userVerification: "required"\` exactly.
3. Browser origin, RP ID hash, challenge, credential ID/state, user handle/principal mapping, and signature are checked by the selected high-level verifier.
4. Only after successful signature verification, require UP=1 and UV=1 from authenticator data. Missing or false values reject the assertion.
5. A valid assertion for another document, principal, origin, RP ID, or stale/consumed challenge must still fail.
6. No successful ceremony by itself issues a grant or performs an operation; those are separate authorization and transactional-storage gates.

Capture sanitized verifier outcomes and test IDs only. Do not commit raw client data, authenticator data, assertion signatures, complete credential IDs, or any secret-bearing browser trace.

## 8. Required negative tests

Run unit/integration tests for malformed inputs and protocol validation separately from the physical ceremony. A physical-key success does not replace negative testing.

| Test ID | Condition | Required result |
|---|---|---|
| UV-REG-01 | Registration options | \`userVerification\` is exactly \`required\`; no fallback |
| UV-REG-03 | Registration response UV=0 | Reject; no approval-eligible credential |
| UV-REG-04 | Registration response UP=0 | Reject |
| UV-AUTH-01 | Assertion options | \`userVerification\` is exactly \`required\` |
| UV-AUTH-03 | Correct signature/challenge but UV=0 | Reject; no verified result |
| UV-AUTH-04 | Correct signature/challenge but UP=0 | Reject |
| UV-AUTH-05/06 | Historical registration UV does not match current assertion | Reject; no grandfathering |
| UV-AUTH-07 | Client-facing object claims UV=true but verified authenticator data is false | Reject |
| UV-AUTH-08 | Wrong, inactive, or revoked credential/principal | Reject |
| UV-AUTH-09 | Stale, replayed, consumed, or wrong-document challenge | Reject |
| UV-LIB-01/02 | Library policy is Preferred/Discouraged or weakening feature is enabled | Fail configuration gate |
| UV-BR-02 | Browser/user cancels or no UV-capable authenticator is available | Fail closed |
| UV-STATE-01 | Required-UV configuration is absent or inconsistent | Startup/operation remains non-authorizing |
| UV-STATE-02 | Assertion races revocation or challenge consumption | At most one valid transition; revoked credential cannot win |

Also preserve parser tests for duplicate keys, unknown fields, malformed structures, size limits, original-byte preservation, and fail-closed rejection before any parser consumes untrusted bytes.

## 9. Evidence record template

Create a separate private record for each browser and transport. Use only sanitized identifiers.

| Field | Value |
|---|---|
| Test record ID | |
| Date/time with timezone | |
| Debian release / architecture / kernel | |
| fido2-tools / libfido2 package versions | |
| Browser name / exact version / package origin | |
| RP build hash / origin / RP ID / port | |
| Authenticator make / model / firmware / CTAP version | |
| Transport (USB/NFC) | |
| Device enumeration result | PASS / FAIL / BLOCKED / NOT RUN |
| Read-only capability inspection | PASS / FAIL / BLOCKED / NOT RUN |
| Registration options Required | PASS / FAIL / BLOCKED / NOT RUN |
| Registration UP / UV result | PASS / FAIL / BLOCKED / NOT RUN |
| Signed assertion verification | PASS / FAIL / BLOCKED / NOT RUN |
| Assertion UP / UV result | PASS / FAIL / BLOCKED / NOT RUN |
| Negative test results | |
| Evidence files and SHA-256 | |
| Reviewer and review status | |
| Deviations / failures / stop reason | |

A result is **PASS** only when the exact test was executed and evidence supports the expected outcome. Use **NOT RUN** for unexecuted tests and **BLOCKED** for missing hardware, platform, permissions, or other prerequisites. Do not use assumed, inferred, or manufacturer-stated capabilities as observed results.

## 10. Stop conditions and B0 exit criteria

Stop immediately on unexpected device state, any PIN/credential prompt during read-only discovery, unclear origin/RP ID, UV downgrade, unexplained browser behavior, signature or challenge mismatch, parser ambiguity, evidence leak, or request for host permission changes.

B0 cannot be closed until all of the following have evidence:
- the exact Debian 13 Trixie platform and browser versions are frozen and tested;
- a dedicated physical FIDO2 key is enumerated and its actual capabilities are inspected;
- real registration and assertion ceremonies complete on the exact supported browser/RP build;
- Required UV is serialized and verified on registration/assertion, and every signed approval assertion proves UP=1 and UV=1;
- negative tests fail closed;
- the selected RP dependency and exact feature/dependency graph pass MSRV, advisory, and license checks after a separate decision;
- an independent third-party security review is completed and findings are resolved;
- all evidence is sanitized, reproducible, and reviewed.

No virtual authenticator, software-generated UP, headless WebAuthn API probe, Linux Mint result, or manufacturer specification can substitute for the physical Debian 13 control ceremony.

## 11. References

- Debian Trixie \`fido2-token(1)\` command reference: https://manpages.debian.org/trixie/fido2-tools/fido2-token.1.en.html
- W3C Web Authentication Level 3 Recommendation: https://www.w3.org/TR/2026/REC-webauthn-3-20260825/
- MDN Secure Contexts overview (WebAuthn is restricted to secure contexts): https://developer.mozilla.org/en-US/docs/Web/Security/Secure_Contexts
- Project's normative matrix: \`docs/SYNTRAKEY_REQUIRED_UV_ACCEPTANCE_MATRIX.md\`
- Project's independent-review handoff: \`docs/B0_SECURITY_REVIEW_PACKAGE.md\`

## Current disposition

**B0 remains PARTIAL / BLOCKED.** This document is a preparation artifact only. No physical key was accessed, no PIN or credential was handled, no permission or system setting was changed, no dependency was selected, and no ceremony or independent review is claimed complete.
