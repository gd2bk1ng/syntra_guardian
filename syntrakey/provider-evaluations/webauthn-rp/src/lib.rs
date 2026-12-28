//! Isolated compatibility evaluation for the webauthn_rp provider candidate.
//!
//! This package does not implement a production SyntraKey provider and is not
//! linked into the RP service. It pins one exact upstream release so API and
//! security-contract assumptions can be compiled and tested independently.

use data_encoding::BASE64URL_NOPAD;
use serde_json::Value;
use syntrakey_webauthn_backend_api::ChallengeBytes;
use webauthn_rp::{
    PublicKeyCredentialCreationOptions, RegistrationServerState,
    request::{
        AsciiDomain, RpId, auth::AuthenticationVerificationOptions, register::UserHandle16,
    },
};

pub const CANDIDATE_CRATE: &str = "webauthn_rp";
pub const CANDIDATE_VERSION: &str = "0.3.0";
pub const EVALUATION_RP_ID: &str = "syntra.example";

/// A started registration holds the library-owned state privately.
/// The caller can return options and challenge, but cannot construct or
/// replace the state needed to verify a response.
pub struct StartedRegistration {
    options_json: Vec<u8>,
    // The provider's exact 128-bit challenge bytes; do not replace with a digest here.
    challenge: ChallengeBytes,
    server_state: RegistrationServerState<16>,
}

impl StartedRegistration {
    pub fn options_json(&self) -> &[u8] {
        &self.options_json
    }

    pub fn challenge(&self) -> &[u8] {
        self.challenge.as_bytes()
    }

    pub fn server_state(self) -> RegistrationServerState<16> {
        self.server_state
    }
}

/// Start the candidate library's first-passkey registration flow.
/// The production adapter must use the multi-credential passkey builder
/// with the complete existing-credential exclusion list, not this
/// first-credential convenience path.
pub fn start_first_passkey_registration() -> Result<StartedRegistration, String> {
    let rp_id = RpId::Domain(
        AsciiDomain::try_from(EVALUATION_RP_ID.to_owned())
            .map_err(|_| "evaluation RP ID is invalid".to_owned())?,
    );
    let user_id = UserHandle16::new();
    let (server_state, client_state) =
        PublicKeyCredentialCreationOptions::first_passkey_with_blank_user_info(&rp_id, &user_id)
            .start_ceremony()
            .map_err(|_| "candidate registration ceremony creation failed".to_owned())?;

    let options_json = serde_json::to_vec(&client_state)
        .map_err(|_| "candidate registration options could not be serialized".to_owned())?;
    let value: Value = serde_json::from_slice(&options_json)
        .map_err(|_| "candidate registration options were not valid JSON".to_owned())?;
    let public_key = value.get("publicKey").unwrap_or(&value);
    let encoded_challenge = public_key
        .get("challenge")
        .and_then(Value::as_str)
        .ok_or_else(|| "candidate options omitted the challenge".to_owned())?;
    let challenge_bytes = BASE64URL_NOPAD
        .decode(encoded_challenge.as_bytes())
        .map_err(|_| "candidate challenge was not base64url".to_owned())?;
    let challenge = ChallengeBytes::new(challenge_bytes)
        .map_err(|_| "candidate challenge did not meet the bounded entropy policy".to_owned())?;

    Ok(StartedRegistration {
        options_json,
        challenge,
        server_state,
    })
}

/// Build strict authentication verification settings for the configured RP
/// origin. update_uv=true is mandatory so the resulting DynamicState records
/// the authenticator's actual user-verification flag. The caller must inspect
/// that state and deny when it is false; a valid signature is not sufficient.
pub fn strict_authentication_options<'origins>(
    allowed_origins: &'origins [&'origins str],
) -> AuthenticationVerificationOptions<'origins, 'origins, &'origins str, &'origins str> {
    AuthenticationVerificationOptions {
        allowed_origins,
        update_uv: true,
        ..AuthenticationVerificationOptions::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use webauthn_rp::request::TimedCeremony;

    #[test]
    fn candidate_starts_a_bounded_128_bit_challenge_and_requires_uv_for_passkeys() {
        let started = start_first_passkey_registration().expect("candidate registration starts");
        // webauthn_rp 0.3.0 uses a uniformly random 128-bit (16-byte) challenge.
        // This meets the W3C recommendation; the provider-neutral API must not
        // assume that every compliant implementation emits exactly 32 raw bytes.
        assert_eq!(started.challenge().len(), 16);

        let value: Value =
            serde_json::from_slice(started.options_json()).expect("serialized options are JSON");
        let public_key = value.get("publicKey").unwrap_or(&value);
        assert_eq!(
            public_key["authenticatorSelection"]["userVerification"],
            "required"
        );

        assert_eq!(
            BASE64URL_NOPAD
                .decode(
                    public_key["challenge"]
                        .as_str()
                        .expect("challenge is a string")
                        .as_bytes()
                )
                .expect("challenge is base64url"),
            started.challenge()
        );

        // Keep server state move-only and inaccessible to browser-shaped data.
        let server_state = started.server_state();
        assert!(server_state.expiration() > std::time::Instant::now());
    }

    #[test]
    fn candidate_authentication_policy_pins_origin_and_records_uv() {
        let origins = ["https://syntra.example"];
        let options = strict_authentication_options(&origins);
        assert_eq!(options.allowed_origins, &origins);
        assert!(options.update_uv);
        assert!(options.error_on_unsolicited_extensions);
    }

    #[test]
    fn candidate_version_is_explicitly_pinned() {
        assert_eq!(CANDIDATE_CRATE, "webauthn_rp");
        assert_eq!(CANDIDATE_VERSION, "0.3.0");
    }
}
