# SyntraKey Passki 0.5.1 — Firefox + physical YubiKey acceptance

Status: **manual hardware gate — not yet executed**.

This test-only harness runs the isolated Passki 0.5.1 adapter behind a small
JSON-line bridge. Firefox uses its native WebAuthn APIs against a loopback-only
HTTP page at `http://localhost:8765`. It does not use a virtual authenticator,
Chromium DevTools, the production RP service, or persistent candidate state.

## What the test verifies

- Firefox creates a resident credential through the Passki candidate.
- The provider verifies the returned browser registration response.
- Firefox performs authentication against the candidate's matching server-side ceremony.
- The browser assertion carries UP and UV; the candidate reports verified UV.
- The same assertion is rejected for an unrelated challenge and then accepted for its matching challenge.
- Replay after successful completion is rejected.

The candidate requests ES256, resident credentials, UV Required, and no attestation. This test does not establish device model or hardware identity from AAGUID or attestation metadata.

## Safety and state

The bridge binds to `127.0.0.1:8765`, checks the exact `Host` and `Origin` on POST routes, caps request bodies, sets no-store/security headers, and exposes only the test routes. Candidate credential state and ceremony state are retained in process memory only. They are not persisted or sent to the RP service. Stopping the process discards the in-memory copy; the physical credential remains stored on the YubiKey.

Create a separate resident test credential. The bridge supplies the user name `syntrakey-passki-physical-evaluation` and display name **SyntraKey Passki Physical Evaluation**; look for that label in the authenticator/browser prompt. Do not delete any existing credential as part of this test. A low-level `fido2-cred` credential from another test cannot be adopted because its server-side challenge/ceremony state was not created by this provider.

The page never asks for or records the authenticator PIN. Enter it only in Firefox's local authenticator prompt if asked, and touch the YubiKey when prompted. Never place the PIN in a shell command, page field, log, or chat message.

## Run on the Debian 13 / Syntra OS test machine

Download the `syntrakey-passki-physical-bridge` Actions artifact from the exact PR check run, extract it, and verify the included checksum:

    sha256sum --check syntrakey-passki-physical-bridge.sha256

Install/use Firefox ESR and Node.js 20 or newer. No Rust toolchain or npm package is required on the hardware test machine. From this directory:

    HARNESS_BIN=/absolute/path/to/syntrakey-passki-physical-bridge node physical-firefox.mjs

The script creates a temporary Firefox profile and opens the local page. Complete registration and authentication interactively. Close Firefox and stop the terminal process when finished.

## Evidence boundary

A successful run is evidence for the exact Passki build, physical key, browser, and OS exercised. CI can build and syntax-check the harness, but it cannot claim a physical YubiKey result.

This is not FIDO certification, independent security review, cross-browser diversity, durable credential migration, anti-rollback verification, production RP-service acceptance, or approval to select Passki as the production provider. The Passki candidate remains isolated until all code, licensing, hardware, migration, durability, and security-review gates pass.
