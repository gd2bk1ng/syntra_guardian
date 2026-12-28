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
