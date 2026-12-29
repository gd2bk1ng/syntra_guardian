# Chromium virtual authenticator conformance

This test-only harness drives Chromium's DevTools Protocol virtual CTAP2
authenticator through the browser's native WebAuthn API. The Rust bridge keeps
the candidate provider instance alive and retains typed server ceremony state;
the browser creates the credentials and generates the corresponding
attestation/assertion responses.

The negative cases alter only bytes in genuine browser responses, or submit an
unchanged genuine assertion against a different pending challenge. No
hand-constructed credential, private key, attestation, or signed assertion is
used.

The CI run covers:

- Real browser registration with the candidate's ES256-only options.
- Rejection of malformed attestation data.
- Registration and authentication origin enforcement using a second backend
  configured with a deliberately different origin.
- Invalid assertion signature rejection and one-time challenge consumption.
- Challenge-to-ceremony binding using a valid signed assertion against the
  wrong pending challenge, followed by acceptance against its own challenge.
- Replay rejection after successful completion.
- Concurrent finish race: two synchronized Rust workers submit the same unchanged
  browser-signed assertion for one ceremony; exactly one must verify and the
  other must receive `CeremonyNotFoundOrExpired`.
- Credential-envelope tampering rejection.
- User-verification behavior, including preservation of a verified result's
  UV=false flag for the Guardian coordinator to deny.
- Backup eligibility and backup-state reporting, including a BS transition.
- Signature-counter monotonicity and fail-closed counter regression.

Run from the repository root after building the test bridge:

    cargo +1.99.0 generate-lockfile --manifest-path syntrakey/provider-evaluations/structured-webauthn/Cargo.toml
    CARGO_TARGET_DIR=/tmp/syntrakey-browser-target cargo +1.99.0 build --locked --manifest-path syntrakey/provider-evaluations/structured-webauthn/Cargo.toml --features browser-harness --bin syntrakey-webauthn-browser-harness
    HARNESS_BIN=/tmp/syntrakey-browser-target/debug/syntrakey-webauthn-browser-harness CHROME_BIN="$(command -v google-chrome)" node syntrakey/provider-evaluations/structured-webauthn/tests/browser-harness/virtual-authenticator.mjs

The test uses a software virtual authenticator, not a physical security key
and not a FIDO certification environment. Native YubiKey acceptance,
cross-platform physical-device diversity, concurrency stress, provider
migration, durable credential migration, restart/recovery, broader concurrency stress, and independent security review remain separate gates.


## Native Firefox physical YubiKey acceptance

`physical-firefox.mjs` is a separate, manual acceptance path for a real
FIDO2 authenticator on a local Debian/Linux desktop. It serves the adjacent
`physical-firefox.html` and `physical-firefox.js` files only on
`127.0.0.1:8765`, starts the test-only Rust bridge, and launches Firefox ESR
with a temporary isolated profile. The page calls the browser's native
`navigator.credentials.create()` and `navigator.credentials.get()` APIs.
There is no virtual authenticator, Chromium CDP, external network endpoint,
or production RP service in this path.

The candidate provider state and pending ceremonies exist only in the Rust
bridge process memory. Stopping the runner discards that state. The WebAuthn
credential created for this provider evaluation is resident on the physical
authenticator and is not automatically deleted when the runner stops.

**Important:** a raw credential created separately with `fido2-cred` is not a
candidate-provider credential. Its challenge and ceremony state were not
created by this provider, so it cannot be imported into this test. Use a
separate, clearly named evaluation credential on the key. Do not remove any
existing credential as part of this test.

The page performs these checks:

- Candidate-provider registration using Firefox's genuine browser attestation.
- Candidate-provider authentication with user verification required.
- The physical assertion's authenticator-data UP and UV flags.
- The candidate verifier's `user_verified` result.
- Rejection of the unchanged signed assertion against a second, unrelated
  challenge, followed by acceptance against its own challenge.
- Rejection of replay after successful authentication.

Run from this directory after obtaining the test bridge executable:

    HARNESS_BIN=/absolute/path/to/syntrakey-webauthn-browser-harness node physical-firefox.mjs

The evaluation workflow publishes the Linux bridge as the
`syntrakey-firefox-physical-bridge-<commit-sha>` Actions artifact for seven
days, together with a SHA-256 checksum. Verify the checksum before running
the binary on the Syntra OS test machine. Node.js 20 or newer and Firefox ESR
are sufficient; no Rust toolchain or additional npm package is needed there.

The physical flow is interactive. The user must approve each registration or
authentication request in Firefox, enter the existing PIN only in Firefox's
local authenticator prompt if asked, and touch the YubiKey when it indicates.
Never put the PIN in this page, the shell command, a log, or a chat message.

This manual run is evidence for the exact physical key, browser, OS, and
candidate-provider build tested. It is not FIDO certification, an independent
security review, production RP-service acceptance, durable credential
migration, anti-rollback verification, or approval to activate the provider.
