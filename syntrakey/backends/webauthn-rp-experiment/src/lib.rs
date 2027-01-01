#![forbid(unsafe_code)]

//! Isolated API-feasibility probe for the webauthn_rp candidate.
//!
//! This crate is intentionally not wired into the RP service or backend API.
//! It proves only that the pinned candidate can create and parse its typed
//! passkey ceremony types on the project's Rust 1.89 floor.

mod credential_state;

pub use credential_state::{
    AuthenticatedCredential16, CredentialStateError, MAX_CREDENTIAL_STATE_BYTES,
    MAX_STATIC_STATE_BYTES, OwnedCompressedPubKey, OwnedStaticState, RawCredentialState,
    StoredCredentialState, build_authenticated_credential, decode_credential_state,
    encode_raw_credential_state, encode_registered_credential, encode_updated_credential_state,
    parse_raw_credential_state,
};

use webauthn_rp::{
    NonDiscoverableAuthentication16, NonDiscoverableAuthenticationServerState,
    NonDiscoverableCredentialRequestOptions, PublicKeyCredentialCreationOptions, Registration,
    RegistrationServerState,
    bin::Decode,
    request::PublicKeyCredentialDescriptor,
    request::{
        AsciiDomain, Credentials, RpId, UserVerificationRequirement,
        auth::{AllowedCredential, AllowedCredentials},
        register::{Nickname, PublicKeyCredentialUserEntity, UserHandle16, Username},
    },
    response::{AuthTransports, CRED_ID_MAX_LEN, CRED_ID_MIN_LEN, CredentialId},
};

/// Maximum client response size accepted by this bounded experiment.
pub const MAX_RESPONSE_BYTES: usize = 1_048_576;
/// Maximum number of previously registered credential IDs in an exclude list.
pub const MAX_EXCLUDED_CREDENTIALS: usize = 64;

/// Errors surfaced by the feasibility probe. Raw provider errors are not
/// retained or returned to callers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExperimentError {
    InvalidRpId,
    InvalidUserName,
    InvalidDisplayName,
    CeremonyStartFailed,
    SerializationFailed,
    InvalidResponse,
    InvalidChallenge,
}

/// Server-side state for one registration ceremony.
///
/// The type remains provider-specific and process-local. It is deliberately
/// not serialized, exposed through IPC, or stored in SyntraKey's durable DB.
pub type RegistrationState = RegistrationServerState<16>;

/// Server-side state for one non-discoverable authentication ceremony.
pub type AuthenticationState = NonDiscoverableAuthenticationServerState;

/// Apply an ASCII DNS-hostname check before constructing the candidate's
/// RP-ID wrapper. AsciiDomain::try_from alone accepts strings that are not
/// valid DNS names, so it is not used as the validation boundary.
fn valid_dns_name(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 253
        && value.is_ascii()
        && !value.ends_with('.')
        && value.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && label
                    .as_bytes()
                    .first()
                    .is_some_and(u8::is_ascii_alphanumeric)
                && label
                    .as_bytes()
                    .last()
                    .is_some_and(u8::is_ascii_alphanumeric)
                && label
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        })
}

/// Validate a canonical WebAuthn origin. HTTP is permitted only for the
/// literal localhost host; paths, credentials, queries, fragments, and
/// non-canonical serializations are rejected.
pub fn valid_web_origin(value: &str) -> bool {
    let Ok(origin) = url::Url::parse(value) else {
        return false;
    };
    if !origin.username().is_empty()
        || origin.password().is_some()
        || origin.path() != "/"
        || origin.query().is_some()
        || origin.fragment().is_some()
        || origin.origin().ascii_serialization() != value
    {
        return false;
    }
    match origin.scheme() {
        "https" => origin.host_str().is_some(),
        "http" => origin.host_str() == Some("localhost"),
        _ => false,
    }
}

/// Construct a domain RP ID. Web deployments should use RpId::Domain.
fn domain_rp_id(value: &str) -> Result<RpId, ExperimentError> {
    if !valid_dns_name(value) {
        return Err(ExperimentError::InvalidRpId);
    }
    match url::Host::parse(value) {
        Ok(url::Host::Domain(host)) if host == value => {}
        _ => return Err(ExperimentError::InvalidRpId),
    }
    let domain =
        AsciiDomain::try_from(value.to_owned()).map_err(|_| ExperimentError::InvalidRpId)?;
    Ok(RpId::Domain(domain))
}
/// Convert a bounded stored credential ID into the provider's descriptor
/// representation. The experiment has no stored transport metadata yet, so it
/// uses an empty transport hint set; a real adapter must persist transports.
fn credential_descriptor(
    credential_id: &[u8],
) -> Result<PublicKeyCredentialDescriptor<Vec<u8>>, ExperimentError> {
    if !(CRED_ID_MIN_LEN..=CRED_ID_MAX_LEN).contains(&credential_id.len()) {
        return Err(ExperimentError::InvalidResponse);
    }
    let id = CredentialId::<Vec<u8>>::decode(credential_id.to_vec())
        .map_err(|_| ExperimentError::InvalidResponse)?;
    let transports = AuthTransports::decode(0).map_err(|_| ExperimentError::InvalidResponse)?;
    Ok(PublicKeyCredentialDescriptor { id, transports })
}

/// Start a passkey registration ceremony for an existing 16-byte SyntraKey
/// user handle. The candidate's passkey helper requires user verification.
pub fn start_registration(
    rp_id: &str,
    user_handle: [u8; 16],
    user_name: &str,
    display_name: &str,
    exclude_credential_ids: &[Vec<u8>],
) -> Result<(Vec<u8>, RegistrationState), ExperimentError> {
    if exclude_credential_ids.len() > MAX_EXCLUDED_CREDENTIALS {
        return Err(ExperimentError::InvalidResponse);
    }
    let rp_id = domain_rp_id(rp_id)?;
    let user_handle =
        UserHandle16::decode(user_handle).expect("a fixed-size user handle is structurally valid");
    let name: Username<'_> = user_name
        .try_into()
        .map_err(|_| ExperimentError::InvalidUserName)?;
    let display_name: Nickname<'_> = display_name
        .try_into()
        .map_err(|_| ExperimentError::InvalidDisplayName)?;

    let user = PublicKeyCredentialUserEntity {
        name,
        id: &user_handle,
        display_name: Some(display_name),
    };
    let excluded = exclude_credential_ids
        .iter()
        .map(|id| credential_descriptor(id))
        .collect::<Result<Vec<_>, _>>()?;
    let options = PublicKeyCredentialCreationOptions::passkey(&rp_id, user, excluded);
    let (server_state, client_state) = options
        .start_ceremony()
        .map_err(|_| ExperimentError::CeremonyStartFailed)?;
    let client_json =
        serde_json::to_vec(&client_state).map_err(|_| ExperimentError::SerializationFailed)?;

    Ok((client_json, server_state))
}

/// Start a non-discoverable authentication ceremony for one stored
/// credential. This mirrors the existing adapter's allowCredentials flow;
/// the candidate's second-factor helper defaults to discouraged UV, so this
/// function explicitly overrides it to required before starting the ceremony.
pub fn start_authentication(
    rp_id: &str,
    credential_id: &[u8],
) -> Result<(Vec<u8>, AuthenticationState), ExperimentError> {
    let rp_id = domain_rp_id(rp_id)?;
    let descriptor = credential_descriptor(credential_id)?;
    let mut credentials = AllowedCredentials::with_capacity(1);
    if !credentials.push(AllowedCredential::from(descriptor)) {
        return Err(ExperimentError::InvalidResponse);
    }
    let mut options = NonDiscoverableCredentialRequestOptions::second_factor(&rp_id, credentials)
        .map_err(|_| ExperimentError::CeremonyStartFailed)?;
    options.options().user_verification = UserVerificationRequirement::Required;
    let (server_state, client_state) = options
        .start_ceremony()
        .map_err(|_| ExperimentError::CeremonyStartFailed)?;
    let client_json =
        serde_json::to_vec(&client_state).map_err(|_| ExperimentError::SerializationFailed)?;

    Ok((client_json, server_state))
}

/// Extract the exact raw challenge represented in the provider-generated
/// browser options. Both ceremony constructors serialize the challenge at the
/// top level of the WebAuthn options object.
pub fn extract_challenge(options_json: &[u8]) -> Result<Vec<u8>, ExperimentError> {
    if options_json.is_empty() || options_json.len() > MAX_RESPONSE_BYTES {
        return Err(ExperimentError::InvalidChallenge);
    }
    let value: serde_json::Value =
        serde_json::from_slice(options_json).map_err(|_| ExperimentError::InvalidChallenge)?;
    let encoded = value
        .get("challenge")
        .and_then(serde_json::Value::as_str)
        .ok_or(ExperimentError::InvalidChallenge)?;
    let challenge = data_encoding::BASE64URL_NOPAD
        .decode(encoded.as_bytes())
        .map_err(|_| ExperimentError::InvalidChallenge)?;
    if !(16..=64).contains(&challenge.len()) {
        return Err(ExperimentError::InvalidChallenge);
    }
    Ok(challenge)
}

/// Parse a registration response using the candidate's strict custom JSON
/// parser. Size is bounded before the provider parser is called.
pub fn parse_registration_response(response_json: &[u8]) -> Result<Registration, ExperimentError> {
    if response_json.is_empty() || response_json.len() > MAX_RESPONSE_BYTES {
        return Err(ExperimentError::InvalidResponse);
    }
    Registration::from_json_custom(response_json).map_err(|_| ExperimentError::InvalidResponse)
}

/// Parse a non-discoverable assertion using the candidate's strict custom JSON
/// parser and the current SyntraKey credential-ID bounds.
pub fn parse_authentication_response(
    response_json: &[u8],
) -> Result<NonDiscoverableAuthentication16, ExperimentError> {
    if response_json.is_empty() || response_json.len() > MAX_RESPONSE_BYTES {
        return Err(ExperimentError::InvalidResponse);
    }
    NonDiscoverableAuthentication16::from_json_custom(response_json)
        .map_err(|_| ExperimentError::InvalidResponse)
}

#[cfg(test)]
mod tests {
    use super::*;
    use webauthn_rp::request::{
        auth::AuthenticationVerificationOptions, register::RegistrationVerificationOptions,
    };

    #[test]
    fn passkey_registration_options_require_user_verification() {
        let (json, _state) =
            start_registration("localhost", [0x31; 16], "syntra-test", "Syntra Test", &[])
                .expect("valid passkey registration options");
        let value: serde_json::Value =
            serde_json::from_slice(&json).expect("serialized registration options");
        assert_eq!(
            value["authenticatorSelection"]["userVerification"],
            "required"
        );
        assert_eq!(value["rp"]["id"], "localhost");
        assert_eq!(value["user"]["id"], "MTExMTExMTExMTExMTExMQ");
    }

    #[test]
    fn rejects_invalid_credential_ids_and_oversized_exclude_lists() {
        assert!(matches!(
            credential_descriptor(&[]),
            Err(ExperimentError::InvalidResponse)
        ));
        assert!(matches!(
            credential_descriptor(&vec![0; CRED_ID_MAX_LEN + 1]),
            Err(ExperimentError::InvalidResponse)
        ));

        let too_many = vec![vec![0x42; 32]; MAX_EXCLUDED_CREDENTIALS + 1];
        assert!(matches!(
            start_registration(
                "localhost",
                [0x31; 16],
                "syntra-test",
                "Syntra Test",
                &too_many
            ),
            Err(ExperimentError::InvalidResponse)
        ));
    }

    #[test]
    fn registration_options_include_bounded_excluded_credentials() {
        let excluded = vec![vec![0x24; 32]];
        let (json, _state) = start_registration(
            "localhost",
            [0x31; 16],
            "syntra-test",
            "Syntra Test",
            &excluded,
        )
        .expect("registration with excluded credential");
        let value: serde_json::Value =
            serde_json::from_slice(&json).expect("serialized registration options");
        assert_eq!(
            value["excludeCredentials"][0]["id"],
            data_encoding::BASE64URL_NOPAD.encode(&excluded[0])
        );
        assert_eq!(value["excludeCredentials"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn passkey_authentication_options_require_user_verification() {
        let credential_id = [0x42; 32];
        let (json, _state) = start_authentication("localhost", &credential_id)
            .expect("valid authentication options");
        let value: serde_json::Value =
            serde_json::from_slice(&json).expect("serialized authentication options");
        assert_eq!(value["userVerification"], "required");
        assert_eq!(value["rpId"], "localhost");
        assert_eq!(
            value["allowCredentials"][0]["id"],
            data_encoding::BASE64URL_NOPAD.encode(&credential_id)
        );
        assert_eq!(value["allowCredentials"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn rejects_invalid_rp_ids_and_oversized_responses() {
        for invalid in [
            "bad domain",
            "example.com:443",
            "https://example.com",
            "example.com/path",
            "EXAMPLE.com",
            "bad_domain",
            "-bad.example",
            "bad-.example",
        ] {
            assert!(matches!(
                domain_rp_id(invalid),
                Err(ExperimentError::InvalidRpId)
            ));
        }
        assert!(domain_rp_id("localhost").is_ok());
        assert!(matches!(
            parse_registration_response(&vec![0; MAX_RESPONSE_BYTES + 1]),
            Err(ExperimentError::InvalidResponse)
        ));
        assert!(matches!(
            parse_authentication_response(&[]),
            Err(ExperimentError::InvalidResponse)
        ));
    }

    #[test]
    fn extracts_exact_bounded_challenge_bytes_from_both_option_types() {
        let (registration_json, _registration_state) =
            start_registration("localhost", [0x31; 16], "syntra-test", "Syntra Test", &[])
                .expect("registration ceremony starts");
        let registration_challenge =
            extract_challenge(&registration_json).expect("registration challenge");
        assert_eq!(registration_challenge.len(), 16);

        let credential_id = [0x42; 32];
        let (authentication_json, _authentication_state) =
            start_authentication("localhost", &credential_id)
                .expect("authentication ceremony starts");
        let authentication_challenge =
            extract_challenge(&authentication_json).expect("authentication challenge");
        assert_eq!(authentication_challenge.len(), 16);
        assert_ne!(registration_challenge, authentication_challenge);
    }

    #[test]
    fn rejects_malformed_or_out_of_bounds_challenge_values() {
        let short = format!(
            r#"{{"challenge":"{}"}}"#,
            data_encoding::BASE64URL_NOPAD.encode(&[1; 15])
        );
        let long = format!(
            r#"{{"challenge":"{}"}}"#,
            data_encoding::BASE64URL_NOPAD.encode(&[1; 65])
        );
        let invalid = [
            br#"{"challenge":"not base64!"}"#.to_vec(),
            short.into_bytes(),
            long.into_bytes(),
            br#"{"notChallenge":"AQEBAQEBAQEBAQEBAQEBAQ"}"#.to_vec(),
        ];
        for options in invalid {
            assert!(matches!(
                extract_challenge(&options),
                Err(ExperimentError::InvalidChallenge)
            ));
        }
    }

    #[test]
    fn verification_options_bind_explicit_origins_and_update_uv() {
        let origins = ["http://localhost:8765", "https://syntra.example"];
        let registration = RegistrationVerificationOptions::<&str, &str> {
            allowed_origins: &origins,
            ..Default::default()
        };
        let authentication = AuthenticationVerificationOptions::<&str, &str> {
            allowed_origins: &origins,
            update_uv: true,
            ..Default::default()
        };

        assert_eq!(registration.allowed_origins, origins);
        assert_eq!(authentication.allowed_origins, origins);
        assert!(authentication.update_uv);
    }

    #[test]
    fn accepts_only_canonical_secure_web_origins() {
        for valid in ["http://localhost:8765", "https://syntra.example"] {
            assert!(valid_web_origin(valid), "expected valid origin: {valid}");
        }
        for invalid in [
            "http://example.com",
            "http://127.0.0.1:8765",
            "https://syntra.example/",
            "https://syntra.example/path",
            "https://user:password@syntra.example",
            "https://syntra.example?query=1",
            "https://syntra.example#fragment",
            "ftp://syntra.example",
        ] {
            assert!(
                !valid_web_origin(invalid),
                "expected rejected origin: {invalid}"
            );
        }
    }

    #[test]
    fn keeps_the_user_handle_at_the_existing_sixteen_byte_contract() {
        let handle = UserHandle16::decode([0x5a; 16])
            .expect("a fixed-size user handle is structurally valid");
        assert_eq!(AsRef::<[u8]>::as_ref(&handle), &[0x5a; 16]);
    }
}
