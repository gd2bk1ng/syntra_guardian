//! Isolated compatibility evaluation for structured-webauthn 0.1.1.
//!
//! This package is not linked into the RP service and does not read/write
//! Guardian credentials. It tests the candidate API and exact challenge
//! extraction against SyntraKey's provider-neutral type.

use data_encoding::BASE64URL_NOPAD;
use serde_json::Value;
use structured_webauthn::{
    CredentialCreationOptions64, RegistrationServerState64,
    request::{
        RpId,
        register::{PublicKeyCredentialUserEntity64, UserHandle64},
    },
};
use syntrakey_webauthn_backend_api::ChallengeBytes;

pub const CANDIDATE_CRATE: &str = "structured-webauthn";
pub const CANDIDATE_VERSION: &str = "0.1.1";
pub const CANDIDATE_MSRV: &str = "1.99";

pub struct StartedRegistration {
    options_json: Vec<u8>,
    challenge: ChallengeBytes,
    server_state: RegistrationServerState64,
}

impl StartedRegistration {
    pub fn options_json(&self) -> &[u8] {
        &self.options_json
    }

    pub fn challenge(&self) -> &[u8] {
        self.challenge.as_bytes()
    }

    pub fn server_state(self) -> RegistrationServerState64 {
        self.server_state
    }
}

/// Start a passkey registration using a blank user display identity.
/// Production code must supply the actual principal-bound user entity and
/// the full credential exclusion list, never this minimal evaluation fixture.
pub fn start_passkey_registration() -> Result<StartedRegistration, String> {
    let rp_id = RpId::from_static_domain("syntra.example")
        .ok_or_else(|| "candidate RP ID could not be constructed".to_owned())?;
    let user_id = UserHandle64::new();
    let (server_state, client_state) = CredentialCreationOptions64::passkey(
        &rp_id,
        PublicKeyCredentialUserEntity64 {
            id: &user_id,
            name: "",
            display_name: "",
        },
        Vec::new(),
    )
    .start_ceremony()
    .map_err(|_| "candidate passkey ceremony could not be started".to_owned())?;

    let options_json = serde_json::to_vec(&client_state)
        .map_err(|_| "candidate options serialization failed".to_owned())?;
    let value: Value = serde_json::from_slice(&options_json)
        .map_err(|_| "candidate options were not valid JSON".to_owned())?;
    let public_key = value.get("publicKey").unwrap_or(&value);
    let encoded = public_key
        .get("challenge")
        .and_then(Value::as_str)
        .ok_or_else(|| "candidate options omitted the challenge".to_owned())?;
    let raw = BASE64URL_NOPAD
        .decode(encoded.as_bytes())
        .map_err(|_| "candidate challenge was not base64url".to_owned())?;
    let challenge = ChallengeBytes::new(raw)
        .map_err(|_| "candidate challenge fell outside SyntraKey bounds".to_owned())?;

    Ok(StartedRegistration {
        options_json,
        challenge,
        server_state,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn candidate_starts_a_bounded_challenge_and_preserves_exact_json_bytes() {
        let started = start_passkey_registration().expect("candidate registration starts");
        assert!((16..=64).contains(&started.challenge().len()));

        let value: Value = serde_json::from_slice(started.options_json()).expect("options JSON");
        let public_key = value.get("publicKey").unwrap_or(&value);
        let encoded = public_key["challenge"]
            .as_str()
            .expect("challenge is encoded as a string");
        assert_eq!(
            BASE64URL_NOPAD
                .decode(encoded.as_bytes())
                .expect("base64url"),
            started.challenge()
        );

        // The opaque verifier state is private to this module and move-only.
        let server_state = started.server_state();
        let _consumed = server_state;
    }

    #[test]
    fn candidate_identity_and_msrv_are_explicit() {
        assert_eq!(CANDIDATE_CRATE, "structured-webauthn");
        assert_eq!(CANDIDATE_VERSION, "0.1.1");
        assert_eq!(CANDIDATE_MSRV, "1.99");
    }
}
