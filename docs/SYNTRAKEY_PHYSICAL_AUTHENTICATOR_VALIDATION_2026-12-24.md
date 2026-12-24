# SyntraKey Physical Authenticator Validation — 2026-12-24

**Status:** Evidence-only hardware and verifier checkpoint; no production implementation approval  
**Architecture parent:** `architecture/syntrakey-foundation-b0-amendment`  
**Related contract:** [Required UP/UV acceptance matrix](SYNTRAKEY_REQUIRED_UV_ACCEPTANCE_MATRIX.md)  
**Host:** Linux Mint 22.3, x86_64 (not Debian 13)  
**Authenticator:** YubiKey 5C NFC, USB VID:PID `1050:0407`, firmware `5.8.0` (from prior read-only interrogation)  
**Browser ceremony:** Chromium / Google Chrome, localhost RP

## 1. Executive result

A dedicated local WebAuthn relying-party test service completed a real registration and assertion ceremony with the physical YubiKey 5C NFC.

The user completed the security-key PIN prompt and physical touch. The test service reported:

- Registration: **REGISTRATION VERIFIED** — credential accepted; UP and UV flags observed; credential held only in the service process.
- Authentication: **AUTHENTICATION VERIFIED** — signature, RP ID, origin, challenge, UP and UV verified; the one-time challenge state was consumed.

The service was bound to `127.0.0.1:8765`, used RP ID `localhost`, and accepted only origin `http://localhost:8765`. No production relying party, account, or service was involved.

This is positive physical-key/browser interoperability evidence on this Linux Mint host. It does **not** close the Debian 13, NFC, virtual UHID, SyntraKey authenticator implementation, or independent security-review gates.

## 2. Registration and authentication evidence

| Acceptance point | Result | Scope |
|---|---|---|
| USB device discovery | PASS | Yubico VID:PID `1050:0407` appeared as a FIDO-capable key |
| Browser selected external authenticator | PASS | Chromium presented a security-key PIN prompt after cross-platform attachment was requested |
| PIN and physical touch | PASS | User completed the key PIN prompt and touched the key |
| Registration response | PASS | FIDO2 server accepted the registration response and observed UP + UV |
| Assertion signature | PASS | FIDO2 server verified the assertion signature against the registered credential public key |
| RP ID and origin | PASS | Exact configured RP ID hash and exact origin verifier accepted |
| Challenge binding | PASS | Returned challenge matched the server-issued challenge |
| UP and UV on assertion | PASS | Both flags were present and accepted under required user verification |
| One-time completion state | PASS | Completion removed the corresponding state token before verification; subsequent use of that token is rejected by the handler's state lookup |
| NFC | NOT TESTED | USB transport was used |
| Debian 13 | NOT TESTED | Host was Linux Mint 22.3 |

The credential was retained only in the test server's process memory. The server was stopped after evidence capture, discarding the in-memory credential. No existing YubiKey credentials were reset or removed.

## 3. Attestation limitation

The test service used the Python `fido2` 1.1.2 library's default attestation behavior, which ignores attestation verification. Therefore:

- Registration proves that the browser supplied a parseable registration response and that the server's registration verifier accepted the RP ID hash, origin, challenge, UP flag, and required UV flag.
- This does **not** establish a manufacturer attestation trust chain, authenticator model attestation, FIDO certification, or hardware provenance cryptographically.
- The PIN/touch interaction and device identity are recorded as observed test context, not as an independently validated attestation statement.

This distinction is especially important because the registration UP/UV flags are not cryptographically authenticated when attestation is ignored. By contrast, assertion authenticator data is covered by the verified assertion signature.

## 4. Isolated negative-test results

A separate, hardware-independent Python harness was run using Python 3.12, `python-fido2 1.1.2`, and an ephemeral locally generated P-256 key. It used no USB device, network connection, production credential, or persistent private key.

**Result: 10/10 tests passed.**

| Test | Expected behavior | Result |
|---|---|---|
| Valid synthetic assertion | Accept | PASS |
| Incorrect origin | Reject | PASS |
| Incorrect RP ID hash | Reject | PASS |
| Incorrect challenge | Reject | PASS |
| Missing UP | Reject | PASS |
| Missing UV | Reject | PASS |
| Invalid signature | Reject | PASS |
| Expired one-time state | Reject | PASS |
| Reused one-time state | Reject | PASS |
| Wrong-purpose state token | Reject | PASS |

### Important scope qualification

The seven verifier tests call the installed FIDO2 library's actual `Fido2Server.authenticate_complete()` method using synthetic authenticator/client data and a locally generated ephemeral signing key. They test the library's rejection branches; they do not repeat the physical YubiKey ceremony.

The three state-token tests exercise a standalone executable model of the temporary HTTP handler's 120-second expiry, purpose binding, and consume-once policy. They are **not** integration tests against the stopped HTTP service. The original handler source was separately inspected and showed a 120-second expiry check and state removal on completion. A future maintained implementation should extract this policy into a reusable component and test the actual handler path.

## 5. Attestation, assurance, and architecture boundaries

This checkpoint validates the physical key as an independent reference authenticator for the browser and relying-party test flow. It does not implement SyntraKey.

The architecture's role separation remains unchanged:

- Guardian is the relying party and owns challenge/origin/RP policy and authorization decisions.
- The browser is the WebAuthn client.
- The physical YubiKey is the hardware authenticator used as a control/reference device.
- Future SyntraKey Virtual is a separate software authenticator project and must not claim hardware-backed security merely because it interoperates with the same browser API.

No Guardian authorization flow, production credential store, virtual CTAP2 authenticator, Linux UHID device, service account, device permission, or production key lifecycle was changed.

## 6. Local evidence inventory

The following artifacts were retained on the test host under `/tmp`; they are not committed by this documentation change:

| Artifact | SHA-256 |
|---|---|
| Physical acceptance record | `0bf53209ca787035f8a7b3b1c397a553b973f693c3fcaa73a954b4aaa224a03c` |
| Isolated negative-test harness | `52878a40f977707464deeec4e14a747dce7f74878146137e4771070b23f21fb9` |
| Negative-test output | `64ad4e0ed5a4c51b577d03757f2b5493b3bc5675bc03777035820928f27b627a` |
| Temporary test-server source | `32525b9b8773c90dc7b317cc27fea737bbfea9b3bef82b7d268562dc1bbea449` |

The acceptance record contains no PIN, private key, credential payload, or authenticator secret. The harness uses an ephemeral key generated at runtime and does not persist it.

Because the harness itself is retained locally rather than included in this repository, its source hash is an evidence identifier, not a claim that reviewers can reproduce the run from this commit alone. A future repository-owned test suite should port the cases into the selected maintained test architecture and CI environment.

## 7. Remaining gates

1. **State-handler integration tests:** test expiry, wrong-purpose token, replay, and consume-once behavior against the actual maintained handler implementation, not only a standalone model.
2. **Registration negative tests:** wrong origin, RP ID, challenge, missing UP/UV, malformed attestation object, and invalid credential data.
3. **Attestation policy:** make an explicit policy decision and, if required, implement trust-chain validation and authenticator metadata policy.
4. **Debian 13:** repeat the supported browser and physical-key ceremony on the intended Debian 13 target.
5. **NFC:** perform a separate physical NFC transaction test; USB success does not prove NFC behavior.
6. **Virtual authenticator:** separately prototype and test CTAP2 over Linux UHID, ClientPIN, genuine UP/UV interaction, cancellation, storage, lifecycle, and external/roaming classification.
7. **Independent review:** obtain an independent security review of the selected implementation and threat model.

**Decision:** Record this as a successful physical-authenticator control test and a partial verifier negative-test checkpoint. Keep SyntraKey B0 and production implementation gates open. No dependency, library, cryptographic design, or production integration is selected or approved by this evidence.
