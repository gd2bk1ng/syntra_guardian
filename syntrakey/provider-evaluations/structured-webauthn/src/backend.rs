//! Isolated structured-webauthn provider adapter evaluation.
//!
//! This module is deliberately not linked into the SyntraKey RP service.
//! Provider-owned ceremony types never cross the backend API. The opaque
//! credential envelope is versioned, bounded, and private to this candidate.

use std::{
    collections::HashMap,
    net::IpAddr,
    sync::Mutex,
    time::{Duration, Instant},
};

use data_encoding::BASE64URL_NOPAD;
use serde_json::Value;
use structured_webauthn::{
    AuthenticatedCredential16, CredentialCreationOptions16, NonDiscoverableAuthentication16,
    NonDiscoverableAuthenticationServerState, RegisteredCredential, Registration,
    RegistrationServerState16,
    bin::{Decode, Encode},
    request::{
        Credentials, PublicKeyCredentialDescriptor, RpId, UserVerificationRequirement,
        auth::{
            AllowedCredentials, AuthenticationVerificationOptions,
            NonDiscoverableCredentialRequestOptions, SignatureCounterEnforcement,
        },
        register::{
            CoseAlgorithmIdentifier, CoseAlgorithmIdentifiers, PublicKeyCredentialUserEntity16,
            RegistrationVerificationOptions, UserHandle16,
        },
    },
    response::{
        AuthTransports, Backup, CRED_ID_MAX_LEN, CRED_ID_MIN_LEN, CredentialId,
        auth::AuthenticatorData,
        register::{CompressedPubKey, DynamicState, StaticStateCompressed},
    },
};
use syntrakey_webauthn_backend_api::{
    AuthenticationVerification, BackendError, CeremonyId, CeremonyStart, ChallengeBytes,
    RegisteredCredential as ApiCredential, RegistrationRequest, WebauthnBackend,
};
use url::{Host, Url};
use uuid::Uuid;

const CREDENTIAL_MAGIC: &[u8; 4] = b"SWA1";
const MAX_CREDENTIAL_STATE_BYTES: usize = 64 * 1024;
const MAX_STATIC_STATE_BYTES: usize = 8 * 1024;
const MAX_RESPONSE_JSON_BYTES: usize = 1024 * 1024;
const MAX_OPTIONS_JSON_BYTES: usize = 1024 * 1024;
const MAX_EXCLUDED_CREDENTIALS: usize = 64;
const MAX_PENDING_CEREMONIES: usize = 1024;
const CEREMONY_LIFETIME: Duration = Duration::from_secs(300);
const MAX_USER_NAME_BYTES: usize = 256;

// Keep the first candidate deliberately narrow. structured-webauthn's
// convenience passkey builder defaults to every algorithm it supports,
// including ML-DSA. SyntraKey does not silently inherit that wider surface.
const CANDIDATE_ALGORITHMS: CoseAlgorithmIdentifiers = CoseAlgorithmIdentifiers::ALL
    .remove(CoseAlgorithmIdentifier::Mldsa87)
    .remove(CoseAlgorithmIdentifier::Mldsa65)
    .remove(CoseAlgorithmIdentifier::Mldsa44)
    .remove(CoseAlgorithmIdentifier::Eddsa)
    .remove(CoseAlgorithmIdentifier::Es384)
    .remove(CoseAlgorithmIdentifier::Rs256);

enum PendingCeremony {
    Registration {
        state: RegistrationServerState16,
        expires_at: Instant,
    },
    Authentication {
        state: NonDiscoverableAuthenticationServerState,
        credential_id: Vec<u8>,
        expires_at: Instant,
    },
}

impl PendingCeremony {
    fn expires_at(&self) -> Instant {
        match self {
            Self::Registration { expires_at, .. } | Self::Authentication { expires_at, .. } => {
                *expires_at
            }
        }
    }
}

/// Configuration is validated once; the RP id is reconstructed for each
/// ceremony so no provider-specific borrowed value escapes a call.
pub struct StructuredBackend {
    rp_id: String,
    rp_origin: String,
    ceremonies: Mutex<HashMap<CeremonyId, PendingCeremony>>,
}

/// Adapter-owned result. Fields and constructor remain private to this crate.
pub struct StructuredAuthenticationResult {
    credential_id: Vec<u8>,
    updated_credential_state: Vec<u8>,
    user_verified: bool,
    backup_eligible: bool,
    backup_state: bool,
    sign_count: u32,
}

impl AuthenticationVerification for StructuredAuthenticationResult {
    fn credential_id(&self) -> &[u8] {
        &self.credential_id
    }

    fn updated_credential_state(&self) -> &[u8] {
        &self.updated_credential_state
    }

    fn user_verified(&self) -> bool {
        self.user_verified
    }

    fn backup_eligible(&self) -> bool {
        self.backup_eligible
    }

    fn backup_state(&self) -> bool {
        self.backup_state
    }

    fn sign_count(&self) -> u32 {
        self.sign_count
    }
}

struct CredentialEnvelope {
    credential_id: Vec<u8>,
    user_handle: [u8; 16],
    transports: AuthTransports,
    static_state: StaticStateCompressed,
    static_state_bytes: Vec<u8>,
    dynamic_state: DynamicState,
}

impl StructuredBackend {
    pub fn new(
        rp_id: impl Into<String>,
        rp_origin: impl Into<String>,
    ) -> Result<Self, BackendError> {
        let rp_id = rp_id.into();
        let rp_origin = normalize_origin(&rp_origin.into())?;
        let parsed_rp_id = parse_rp_id(&rp_id)?;
        let origin = Url::parse(&rp_origin).map_err(|_| BackendError::InvalidInput)?;
        let host = origin.host_str().ok_or(BackendError::InvalidInput)?;
        if host.parse::<IpAddr>().is_ok() {
            return Err(BackendError::InvalidInput);
        }
        let rp_text = parsed_rp_id.as_ref();
        let rp_matches_origin = host == rp_text || host.ends_with(&format!(".{rp_text}"));
        if !rp_matches_origin {
            return Err(BackendError::InvalidInput);
        }

        Ok(Self {
            rp_id,
            rp_origin,
            ceremonies: Mutex::new(HashMap::new()),
        })
    }

    fn rp_id(&self) -> Result<RpId, BackendError> {
        parse_rp_id(&self.rp_id)
    }

    fn insert_ceremony(&self, ceremony: PendingCeremony) -> Result<CeremonyId, BackendError> {
        let now = Instant::now();
        let mut ceremonies = self
            .ceremonies
            .lock()
            .map_err(|_| BackendError::BackendUnavailable)?;
        ceremonies.retain(|_, pending| pending.expires_at() > now);
        if ceremonies.len() >= MAX_PENDING_CEREMONIES {
            return Err(BackendError::CeremonyCapacityExceeded);
        }

        let expires_at = now
            .checked_add(CEREMONY_LIFETIME)
            .ok_or(BackendError::BackendUnavailable)?;
        let ceremony = match ceremony {
            PendingCeremony::Registration { state, .. } => {
                PendingCeremony::Registration { state, expires_at }
            }
            PendingCeremony::Authentication {
                state,
                credential_id,
                ..
            } => PendingCeremony::Authentication {
                state,
                credential_id,
                expires_at,
            },
        };

        for _ in 0..4 {
            let mut id = [0_u8; 32];
            id[..16].copy_from_slice(Uuid::new_v4().as_bytes());
            id[16..].copy_from_slice(Uuid::new_v4().as_bytes());
            let id = CeremonyId(id);
            if let std::collections::hash_map::Entry::Vacant(entry) = ceremonies.entry(id) {
                entry.insert(ceremony);
                return Ok(id);
            }
        }
        Err(BackendError::BackendUnavailable)
    }

    /// Ceremony state is removed before cryptographic verification. Thus a
    /// concurrent or replayed finish cannot reuse a pending server state,
    /// including after an invalid response attempt.
    fn take_ceremony(&self, id: CeremonyId) -> Result<PendingCeremony, BackendError> {
        let mut ceremonies = self
            .ceremonies
            .lock()
            .map_err(|_| BackendError::BackendUnavailable)?;
        let pending = ceremonies
            .remove(&id)
            .ok_or(BackendError::CeremonyNotFoundOrExpired)?;
        if pending.expires_at() <= Instant::now() {
            return Err(BackendError::CeremonyNotFoundOrExpired);
        }
        Ok(pending)
    }
}

impl WebauthnBackend for StructuredBackend {
    type AuthenticationResult = StructuredAuthenticationResult;

    fn backend_id(&self) -> &'static str {
        "structured-webauthn/0.1.1"
    }

    fn start_registration(
        &self,
        request: RegistrationRequest<'_>,
    ) -> Result<CeremonyStart, BackendError> {
        validate_text(request.user_name)?;
        validate_text(request.user_display_name)?;
        if request.exclude_credential_ids.len() > MAX_EXCLUDED_CREDENTIALS {
            return Err(BackendError::InvalidInput);
        }

        let rp_id = self.rp_id()?;
        let user_handle = UserHandle16::from(request.user_handle.0);
        let mut excluded = Vec::with_capacity(request.exclude_credential_ids.len());
        for raw_id in request.exclude_credential_ids {
            validate_credential_id(raw_id)?;
            let id = CredentialId::try_from(raw_id.clone().into_boxed_slice())
                .map_err(|_| BackendError::InvalidInput)?;
            excluded.push(PublicKeyCredentialDescriptor {
                id,
                transports: AuthTransports::NONE,
            });
        }

        let mut options = CredentialCreationOptions16::passkey(
            &rp_id,
            PublicKeyCredentialUserEntity16 {
                id: &user_handle,
                name: request.user_name,
                display_name: request.user_display_name,
            },
            excluded,
        );
        options.public_key.pub_key_cred_params = CANDIDATE_ALGORITHMS;
        let (server_state, client_state) = options
            .start_ceremony()
            .map_err(|_| BackendError::InvalidInput)?;
        let options_json =
            serde_json::to_vec(&client_state).map_err(|_| BackendError::BackendUnavailable)?;
        if options_json.len() > MAX_OPTIONS_JSON_BYTES {
            return Err(BackendError::BackendUnavailable);
        }
        let challenge = extract_challenge(&options_json)?;
        let ceremony_id = self.insert_ceremony(PendingCeremony::Registration {
            state: server_state,
            expires_at: Instant::now(),
        })?;

        Ok(CeremonyStart {
            options_json,
            challenge,
            ceremony_id,
        })
    }

    fn finish_registration(
        &self,
        ceremony_id: CeremonyId,
        response_json: &[u8],
    ) -> Result<ApiCredential, BackendError> {
        if response_json.is_empty() || response_json.len() > MAX_RESPONSE_JSON_BYTES {
            return Err(BackendError::InvalidInput);
        }
        let response = Registration::from_json_custom(response_json)
            .map_err(|_| BackendError::InvalidInput)?;
        let pending = self.take_ceremony(ceremony_id)?;
        let state = match pending {
            PendingCeremony::Registration { state, .. } => state,
            PendingCeremony::Authentication { .. } => {
                return Err(BackendError::VerificationFailed);
            }
        };

        let rp_id = self.rp_id()?;
        let origins = [self.rp_origin.as_str()];
        let options: RegistrationVerificationOptions<'_, '_, &str, &str> =
            RegistrationVerificationOptions {
                allowed_origins: &origins,
                ..RegistrationVerificationOptions::new()
            };
        let credential = state
            .verify(&rp_id, &response, &options)
            .map_err(|_| BackendError::VerificationFailed)?;
        let credential_id = credential.id().as_ref().to_vec();
        validate_credential_id(&credential_id)?;
        let credential_state = encode_registered_credential(&credential)?;
        Ok(ApiCredential {
            credential_id,
            credential_state,
        })
    }

    fn start_authentication(&self, credential_state: &[u8]) -> Result<CeremonyStart, BackendError> {
        let envelope = decode_credential_envelope(credential_state)?;
        let rp_id = self.rp_id()?;
        let id = CredentialId::try_from(envelope.credential_id.clone().into_boxed_slice())
            .map_err(|_| BackendError::CredentialStateInvalid)?;
        let mut allowed = AllowedCredentials::with_capacity(1);
        if !allowed.push(
            PublicKeyCredentialDescriptor {
                id,
                transports: envelope.transports,
            }
            .into(),
        ) {
            return Err(BackendError::CredentialStateInvalid);
        }

        let mut request = NonDiscoverableCredentialRequestOptions::second_factor(&rp_id, allowed);
        request.options.user_verification = UserVerificationRequirement::Required;
        let (server_state, client_state) = request
            .start_ceremony()
            .map_err(|_| BackendError::BackendUnavailable)?;
        let options_json =
            serde_json::to_vec(&client_state).map_err(|_| BackendError::BackendUnavailable)?;
        if options_json.len() > MAX_OPTIONS_JSON_BYTES {
            return Err(BackendError::BackendUnavailable);
        }
        let challenge = extract_challenge(&options_json)?;
        let ceremony_id = self.insert_ceremony(PendingCeremony::Authentication {
            state: server_state,
            credential_id: envelope.credential_id,
            expires_at: Instant::now(),
        })?;

        Ok(CeremonyStart {
            options_json,
            challenge,
            ceremony_id,
        })
    }

    fn finish_authentication(
        &self,
        ceremony_id: CeremonyId,
        credential_state: &[u8],
        response_json: &[u8],
    ) -> Result<Self::AuthenticationResult, BackendError> {
        if response_json.is_empty() || response_json.len() > MAX_RESPONSE_JSON_BYTES {
            return Err(BackendError::InvalidInput);
        }
        let response = NonDiscoverableAuthentication16::from_json_custom(response_json)
            .map_err(|_| BackendError::InvalidInput)?;
        let envelope = decode_credential_envelope(credential_state)?;
        let pending = self.take_ceremony(ceremony_id)?;
        let (server_state, expected_credential_id) = match pending {
            PendingCeremony::Authentication {
                state,
                credential_id,
                ..
            } => (state, credential_id),
            PendingCeremony::Registration { .. } => {
                return Err(BackendError::VerificationFailed);
            }
        };

        if expected_credential_id != envelope.credential_id
            || response.raw_id().as_ref() != envelope.credential_id.as_slice()
        {
            return Err(BackendError::VerificationFailed);
        }

        let credential_id = CredentialId::try_from(envelope.credential_id.as_slice())
            .map_err(|_| BackendError::CredentialStateInvalid)?;
        let user_handle = UserHandle16::from(envelope.user_handle);
        let mut credential = AuthenticatedCredential16::new(
            credential_id,
            &user_handle,
            envelope.static_state,
            envelope.dynamic_state,
        )
        .map_err(|_| BackendError::CredentialStateInvalid)?;

        let rp_id = self.rp_id()?;
        let origins = [self.rp_origin.as_str()];
        let mut options: AuthenticationVerificationOptions<'_, '_, &str, &str> =
            AuthenticationVerificationOptions::new();
        options.allowed_origins = &origins;
        options.update_uv = true;
        options.sig_counter_enforcement = SignatureCounterEnforcement::Fail;

        server_state
            .verify(&rp_id, &response, &mut credential, &options)
            .map_err(|_| BackendError::VerificationFailed)?;

        // Read flags only after the library has successfully verified the
        // client data, RP ID hash, authenticator data, and signature.
        let authenticator_data =
            AuthenticatorData::try_from(response.response().authenticator_data())
                .map_err(|_| BackendError::VerificationFailed)?;
        let flags = authenticator_data.flags();
        let dynamic_state = credential.dynamic_state();
        let updated_credential_state = encode_credential_envelope(
            &envelope.credential_id,
            &envelope.user_handle,
            envelope.transports,
            &envelope.static_state_bytes,
            dynamic_state,
        )?;

        Ok(StructuredAuthenticationResult {
            credential_id: envelope.credential_id,
            updated_credential_state,
            user_verified: flags.user_verified,
            backup_eligible: !matches!(flags.backup, Backup::NotEligible),
            backup_state: matches!(flags.backup, Backup::Exists),
            sign_count: dynamic_state.sign_count,
        })
    }

    fn cancel_ceremony(&self, ceremony_id: CeremonyId) -> Result<(), BackendError> {
        let mut ceremonies = self
            .ceremonies
            .lock()
            .map_err(|_| BackendError::BackendUnavailable)?;
        ceremonies.remove(&ceremony_id);
        Ok(())
    }
}

fn normalize_origin(value: &str) -> Result<String, BackendError> {
    let parsed = Url::parse(value).map_err(|_| BackendError::InvalidInput)?;
    if parsed.username() != ""
        || parsed.password().is_some()
        || parsed.query().is_some()
        || parsed.fragment().is_some()
        || parsed.path() != "/"
    {
        return Err(BackendError::InvalidInput);
    }

    let is_loopback = match parsed.host() {
        Some(Host::Domain("localhost")) => true,
        Some(Host::Ipv4(address)) => address.is_loopback(),
        Some(Host::Ipv6(address)) => address.is_loopback(),
        _ => false,
    };
    if parsed.scheme() != "https" && !(parsed.scheme() == "http" && is_loopback) {
        return Err(BackendError::InvalidInput);
    }
    Ok(parsed.origin().ascii_serialization())
}

fn parse_rp_id(value: &str) -> Result<RpId, BackendError> {
    let rp_id = RpId::try_from(value.to_owned()).map_err(|_| BackendError::InvalidInput)?;
    if matches!(rp_id, RpId::Domain(_)) {
        Ok(rp_id)
    } else {
        Err(BackendError::InvalidInput)
    }
}

fn validate_text(value: &str) -> Result<(), BackendError> {
    if value.is_empty() || value.len() > MAX_USER_NAME_BYTES || value.chars().any(char::is_control)
    {
        return Err(BackendError::InvalidInput);
    }
    Ok(())
}

fn validate_credential_id(value: &[u8]) -> Result<(), BackendError> {
    if !(CRED_ID_MIN_LEN..=CRED_ID_MAX_LEN).contains(&value.len()) {
        return Err(BackendError::InvalidInput);
    }
    Ok(())
}

fn extract_challenge(options_json: &[u8]) -> Result<ChallengeBytes, BackendError> {
    let value: Value =
        serde_json::from_slice(options_json).map_err(|_| BackendError::BackendUnavailable)?;
    let public_key = value.get("publicKey").unwrap_or(&value);
    let encoded = public_key
        .get("challenge")
        .and_then(Value::as_str)
        .ok_or(BackendError::BackendUnavailable)?;
    let raw = BASE64URL_NOPAD
        .decode(encoded.as_bytes())
        .map_err(|_| BackendError::BackendUnavailable)?;
    ChallengeBytes::new(raw).map_err(|_| BackendError::BackendUnavailable)
}

fn encode_registered_credential(
    credential: &RegisteredCredential<'_, 16>,
) -> Result<Vec<u8>, BackendError> {
    let credential_id = credential.id();
    let credential_id = credential_id.as_ref();
    let user_handle = *credential.user_id().as_array();
    let static_state = credential
        .static_state()
        .encode()
        .map_err(|_| BackendError::BackendUnavailable)?;
    encode_credential_envelope(
        credential_id,
        &user_handle,
        credential.transports(),
        &static_state,
        credential.dynamic_state(),
    )
    .and_then(|state| {
        if state.len() <= MAX_CREDENTIAL_STATE_BYTES {
            Ok(state)
        } else {
            Err(BackendError::CredentialStateInvalid)
        }
    })
    .map(|mut state| {
        state.shrink_to_fit();
        state
    })
}

fn encode_credential_envelope(
    credential_id: &[u8],
    user_handle: &[u8; 16],
    transports: AuthTransports,
    static_state_bytes: &[u8],
    dynamic_state: DynamicState,
) -> Result<Vec<u8>, BackendError> {
    validate_credential_id(credential_id)?;
    if static_state_bytes.is_empty() || static_state_bytes.len() > MAX_STATIC_STATE_BYTES {
        return Err(BackendError::CredentialStateInvalid);
    }
    let id_len =
        u16::try_from(credential_id.len()).map_err(|_| BackendError::CredentialStateInvalid)?;
    let static_len = u16::try_from(static_state_bytes.len())
        .map_err(|_| BackendError::CredentialStateInvalid)?;
    let transport = transports
        .encode()
        .map_err(|_| BackendError::BackendUnavailable)?;
    let dynamic = dynamic_state
        .encode()
        .map_err(|_| BackendError::BackendUnavailable)?;

    let capacity = 4 + 2 + credential_id.len() + 16 + 1 + 2 + static_state_bytes.len() + 7;
    if capacity > MAX_CREDENTIAL_STATE_BYTES {
        return Err(BackendError::CredentialStateInvalid);
    }

    let mut output = Vec::with_capacity(capacity);
    output.extend_from_slice(CREDENTIAL_MAGIC);
    output.extend_from_slice(&id_len.to_le_bytes());
    output.extend_from_slice(credential_id);
    output.extend_from_slice(user_handle);
    output.push(transport);
    output.extend_from_slice(&static_len.to_le_bytes());
    output.extend_from_slice(static_state_bytes);
    output.extend_from_slice(&dynamic);
    Ok(output)
}

fn decode_credential_envelope(input: &[u8]) -> Result<CredentialEnvelope, BackendError> {
    if input.len() < 4 + 2 + CRED_ID_MIN_LEN + 16 + 1 + 2 + 1 + 7
        || input.len() > MAX_CREDENTIAL_STATE_BYTES
    {
        return Err(BackendError::CredentialStateInvalid);
    }
    let mut rest = input;
    if take(&mut rest, 4)? != CREDENTIAL_MAGIC {
        return Err(BackendError::CredentialStateInvalid);
    }
    let credential_id_len = read_u16(&mut rest)?;
    if !(CRED_ID_MIN_LEN..=CRED_ID_MAX_LEN).contains(&credential_id_len) {
        return Err(BackendError::CredentialStateInvalid);
    }
    let credential_id = take(&mut rest, credential_id_len)?.to_vec();
    let user_handle: [u8; 16] = take(&mut rest, 16)?
        .try_into()
        .map_err(|_| BackendError::CredentialStateInvalid)?;
    let transport = take(&mut rest, 1)?
        .first()
        .copied()
        .ok_or(BackendError::CredentialStateInvalid)?;
    let transports =
        AuthTransports::decode(transport).map_err(|_| BackendError::CredentialStateInvalid)?;
    let static_state_len = read_u16(&mut rest)?;
    if static_state_len == 0 || static_state_len > MAX_STATIC_STATE_BYTES {
        return Err(BackendError::CredentialStateInvalid);
    }
    let static_state_bytes = take(&mut rest, static_state_len)?.to_vec();
    let dynamic_state_bytes: [u8; 7] = take(&mut rest, 7)?
        .try_into()
        .map_err(|_| BackendError::CredentialStateInvalid)?;
    if !rest.is_empty() {
        return Err(BackendError::CredentialStateInvalid);
    }
    let static_state = StaticStateCompressed::decode(static_state_bytes.as_slice())
        .map_err(|_| BackendError::CredentialStateInvalid)?;
    if !matches!(
        &static_state.credential_public_key,
        CompressedPubKey::P256(_)
    ) {
        return Err(BackendError::CredentialStateInvalid);
    }
    let dynamic_state = DynamicState::decode(dynamic_state_bytes)
        .map_err(|_| BackendError::CredentialStateInvalid)?;

    Ok(CredentialEnvelope {
        credential_id,
        user_handle,
        transports,
        static_state,
        static_state_bytes,
        dynamic_state,
    })
}

fn take<'a>(input: &mut &'a [u8], length: usize) -> Result<&'a [u8], BackendError> {
    let (prefix, suffix) = input
        .split_at_checked(length)
        .ok_or(BackendError::CredentialStateInvalid)?;
    *input = suffix;
    Ok(prefix)
}

fn read_u16(input: &mut &[u8]) -> Result<usize, BackendError> {
    let bytes: [u8; 2] = take(input, 2)?
        .try_into()
        .map_err(|_| BackendError::CredentialStateInvalid)?;
    Ok(usize::from(u16::from_le_bytes(bytes)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use data_encoding::HEXLOWER;
    use p256::ecdsa::{Signature as P256Signature, SigningKey, signature::Signer as _};
    use sha2::{Digest as _, Sha256};
    use syntrakey_webauthn_backend_api::UserHandle;

    // W3C WebAuthn Level 3 ES256 "none" attestation test vector, also used
    // by structured-webauthn's own response parser tests. This key is public
    // conformance test material only and MUST NOT be used outside tests.
    const TEST_PRIVATE_KEY_HEX: &str =
        "6e68e7a58484a3264f66b77f5d6dc5bc36a47085b615c9727ab334e8c369c2ee";
    const TEST_CREDENTIAL_ID_HEX: &str =
        "f91f391db4c9b2fde0ea70189cba3fb63f579ba6122b33ad94ff3ec330084be4";
    const TEST_ATTESTATION_OBJECT_HEX: &str = concat!(
        "a363666d74646e6f6e656761747453746d74a068617574684461746158a4",
        "bfabc37432958b063360d3ad6461c9c4735ae7f8edd46592a5e0f01452b2e4b5",
        "59000000008446ccb9ab1db374750b2367ff6f3a1f0020",
        "f91f391db4c9b2fde0ea70189cba3fb63f579ba6122b33ad94ff3ec330084be4",
        "a5010203262001215820afefa16f97ca9b2d23eb86ccb64098d20db90856062eb249c33a9b672f26df61",
        "225820930a56b87a2fca66334b03458abf879717c12cc68ed73290af2e2664796b9220"
    );

    fn test_backend() -> StructuredBackend {
        StructuredBackend::new("example.org", "https://example.org")
            .expect("valid test RP configuration")
    }

    fn test_signing_key() -> SigningKey {
        let private_key = HEXLOWER
            .decode(TEST_PRIVATE_KEY_HEX.as_bytes())
            .expect("valid W3C test vector key");
        SigningKey::from_slice(&private_key).expect("valid P-256 test key")
    }

    fn test_credential_id() -> Vec<u8> {
        HEXLOWER
            .decode(TEST_CREDENTIAL_ID_HEX.as_bytes())
            .expect("valid W3C test vector credential ID")
    }

    fn registration_response_with_origin(
        challenge: &[u8],
        unsupported_algorithm: bool,
        origin: &str,
    ) -> Vec<u8> {
        let mut attestation = HEXLOWER
            .decode(TEST_ATTESTATION_OBJECT_HEX.as_bytes())
            .expect("valid W3C none-attestation vector");
        let rp_id_hash = Sha256::digest(b"example.org");
        let rp_hash_offset = attestation
            .windows(rp_id_hash.len())
            .position(|window| window == rp_id_hash.as_slice())
            .expect("RP ID hash in authenticator data");

        // The passkey creation options require user verification. The W3C
        // vector has UP/BE/BS/AT; add UV while preserving all other fields.
        attestation[rp_hash_offset + 32] |= 0x04;

        if unsupported_algorithm {
            // The COSE key in the vector is P-256/ES256 (alg=-7, CBOR 0x26).
            // Replace only the algorithm identifier with EdDSA (alg=-8).
            let cose_key_prefix = [0xa5, 0x01, 0x02, 0x03, 0x26];
            let alg_offset = attestation
                .windows(cose_key_prefix.len())
                .position(|window| window == cose_key_prefix)
                .expect("COSE ES256 key in W3C vector")
                + 4;
            attestation[alg_offset] = 0x27;
        }

        let client_data_json = serde_json::to_vec(&serde_json::json!({
            "type": "webauthn.create",
            "challenge": BASE64URL_NOPAD.encode(challenge),
            "origin": origin,
            "crossOrigin": false
        }))
        .expect("registration client data JSON");

        serde_json::to_vec(&serde_json::json!({
            "attestationObject": BASE64URL_NOPAD.encode(&attestation),
            "authenticatorAttachment": "platform",
            "clientDataJSON": BASE64URL_NOPAD.encode(&client_data_json),
            "clientExtensionResults": {},
            "transports": ["internal"],
            "type": "public-key"
        }))
        .expect("registration response JSON")
    }

    fn registration_response(challenge: &[u8], unsupported_algorithm: bool) -> Vec<u8> {
        registration_response_with_origin(challenge, unsupported_algorithm, "https://example.org")
    }

    fn push_cbor_bytes(output: &mut Vec<u8>, value: &[u8]) {
        match value.len() {
            0..=23 => output.push(0x40 | value.len() as u8),
            24..=255 => {
                output.push(0x58);
                output.push(value.len() as u8);
            }
            _ => panic!("test CBOR byte string exceeds one-byte length encoding"),
        }
        output.extend_from_slice(value);
    }

    fn packed_registration_response(challenge: &[u8]) -> Vec<u8> {
        let client_data_json = serde_json::to_vec(&serde_json::json!({
            "type": "webauthn.create",
            "challenge": BASE64URL_NOPAD.encode(challenge),
            "origin": "https://example.org",
            "crossOrigin": false
        }))
        .expect("packed registration client data JSON");

        let rp_id_hash = Sha256::digest(b"example.org");
        let credential_id = test_credential_id();
        let signing_key = test_signing_key();
        // These coordinates are the public half of TEST_PRIVATE_KEY_HEX in
        // the same upstream W3C vector; structured-webauthn's own vector test
        // asserts this key pair matches.
        let x = HEXLOWER
            .decode(b"afefa16f97ca9b2d23eb86ccb64098d20db90856062eb249c33a9b672f26df61")
            .expect("W3C test-vector P-256 x coordinate");
        let y = HEXLOWER
            .decode(b"930a56b87a2fca66334b03458abf879717c12cc68ed73290af2e2664796b9220")
            .expect("W3C test-vector P-256 y coordinate");

        // WebAuthn authenticator data: RP ID hash, UP+UV+AT flags, zero
        // initial counter, a test AAGUID, credential ID, and ES256 COSE key.
        let mut authenticator_data = Vec::with_capacity(160);
        authenticator_data.extend_from_slice(&rp_id_hash);
        authenticator_data.push(0x45); // UP | UV | AT
        authenticator_data.extend_from_slice(&0u32.to_be_bytes());
        authenticator_data.extend_from_slice(&[
            0x84, 0x46, 0xcc, 0xb9, 0xab, 0x1d, 0xb3, 0x74, 0x75, 0x0b, 0x23, 0x67, 0xff, 0x6f,
            0x3a, 0x1f,
        ]);
        authenticator_data.extend_from_slice(&(credential_id.len() as u16).to_be_bytes());
        authenticator_data.extend_from_slice(&credential_id);

        // COSE_Key map: {1:2 (EC2), 3:-7 (ES256), -1:1 (P-256),
        // -2:x, -3:y}.
        authenticator_data
            .extend_from_slice(&[0xa5, 0x01, 0x02, 0x03, 0x26, 0x20, 0x01, 0x21, 0x58, 0x20]);
        authenticator_data.extend_from_slice(&x);
        authenticator_data.extend_from_slice(&[0x22, 0x58, 0x20]);
        authenticator_data.extend_from_slice(&y);

        // Packed self-attestation signs authenticatorData || SHA256(clientDataJSON)
        // with the credential key and embeds the DER ES256 signature in attStmt.
        let mut signed_data = authenticator_data.clone();
        signed_data.extend_from_slice(&Sha256::digest(&client_data_json));
        let signature: P256Signature = signing_key.sign(&signed_data);
        let signature_der = signature.to_der();

        let mut attestation_object = Vec::with_capacity(280);
        attestation_object.extend_from_slice(&[
            0xa3, // map(3)
            0x63, b'f', b'm', b't', 0x66, b'p', b'a', b'c', b'k', b'e', b'd', 0x67, b'a', b't',
            b't', b'S', b't', b'm', b't', 0xa2, // attStmt map(2)
            0x63, b'a', b'l', b'g', 0x26, // alg: -7 (ES256)
            0x63, b's', b'i', b'g',
        ]);
        push_cbor_bytes(&mut attestation_object, signature_der.as_bytes());
        attestation_object
            .extend_from_slice(&[0x68, b'a', b'u', b't', b'h', b'D', b'a', b't', b'a']);
        push_cbor_bytes(&mut attestation_object, &authenticator_data);

        serde_json::to_vec(&serde_json::json!({
            "attestationObject": BASE64URL_NOPAD.encode(&attestation_object),
            "authenticatorAttachment": "platform",
            "clientDataJSON": BASE64URL_NOPAD.encode(&client_data_json),
            "clientExtensionResults": {},
            "transports": ["internal"],
            "type": "public-key"
        }))
        .expect("packed registration response JSON")
    }

    fn authentication_response(
        challenge: &[u8],
        origin: &str,
        sign_count: u32,
        flags: u8,
        corrupt_signature: bool,
    ) -> Vec<u8> {
        authentication_response_with_rp_id(
            challenge,
            origin,
            "example.org",
            sign_count,
            flags,
            corrupt_signature,
        )
    }

    fn authentication_response_with_rp_id(
        challenge: &[u8],
        origin: &str,
        rp_id: &str,
        sign_count: u32,
        flags: u8,
        corrupt_signature: bool,
    ) -> Vec<u8> {
        let client_data_json = serde_json::to_vec(&serde_json::json!({
            "type": "webauthn.get",
            "challenge": BASE64URL_NOPAD.encode(challenge),
            "origin": origin,
            "crossOrigin": false
        }))
        .expect("authentication client data JSON");

        let mut authenticator_data = Vec::with_capacity(37);
        authenticator_data.extend_from_slice(&Sha256::digest(rp_id.as_bytes()));
        authenticator_data.push(flags);
        authenticator_data.extend_from_slice(&sign_count.to_be_bytes());

        let mut signed_data = authenticator_data.clone();
        signed_data.extend_from_slice(&Sha256::digest(&client_data_json));
        let signature: p256::ecdsa::Signature = test_signing_key().sign(&signed_data);
        let mut signature_der = signature.to_der().as_bytes().to_vec();
        if corrupt_signature {
            let last = signature_der.len() - 1;
            signature_der[last] ^= 0x01;
        }

        serde_json::to_vec(&serde_json::json!({
            "authenticatorAttachment": "platform",
            "authenticatorData": BASE64URL_NOPAD.encode(&authenticator_data),
            "clientDataJSON": BASE64URL_NOPAD.encode(&client_data_json),
            "clientExtensionResults": {},
            "id": BASE64URL_NOPAD.encode(&test_credential_id()),
            "signature": BASE64URL_NOPAD.encode(&signature_der),
            "type": "public-key",
            "userHandle": null
        }))
        .expect("authentication response JSON")
    }

    fn start_test_registration(backend: &StructuredBackend) -> CeremonyStart {
        backend
            .start_registration(RegistrationRequest {
                user_handle: UserHandle([7; 16]),
                user_name: "structured-webauthn-test",
                user_display_name: "Structured WebAuthn Test",
                exclude_credential_ids: &[],
            })
            .expect("registration starts")
    }

    fn finish_test_registration(backend: &StructuredBackend) -> ApiCredential {
        let started = start_test_registration(backend);
        let response = registration_response(started.challenge.as_bytes(), false);
        Registration::from_json_custom(&response)
            .expect("W3C registration response parses through candidate library");
        backend
            .finish_registration(started.ceremony_id, &response)
            .expect("valid signed-compatible none-attestation registration")
    }

    fn backend() -> StructuredBackend {
        StructuredBackend::new("example.com", "https://example.com")
            .expect("valid RP configuration")
    }

    #[test]
    fn candidate_implements_the_provider_contract() {
        let backend = backend();
        assert_eq!(backend.backend_id(), "structured-webauthn/0.1.1");
    }

    #[test]
    fn rejects_insecure_non_loopback_origin() {
        assert!(StructuredBackend::new("example.com", "http://example.com").is_err());
    }

    #[test]
    fn rejects_ip_address_rp_ids() {
        assert!(StructuredBackend::new("127.0.0.1", "http://127.0.0.1").is_err());
        assert!(StructuredBackend::new("::1", "http://[::1]").is_err());
    }

    #[test]
    fn rejects_rp_id_outside_origin_domain() {
        assert!(StructuredBackend::new("other.example", "https://example.com").is_err());
    }

    #[test]
    fn rejects_malformed_and_trailing_credential_envelopes() {
        assert!(matches!(
            decode_credential_envelope(b"not a credential"),
            Err(BackendError::CredentialStateInvalid)
        ));
        let mut malformed = vec![0_u8; 4 + 2 + 16 + 16 + 1 + 2 + 1 + 7];
        malformed[..4].copy_from_slice(CREDENTIAL_MAGIC);
        assert!(matches!(
            decode_credential_envelope(&malformed),
            Err(BackendError::CredentialStateInvalid)
        ));
    }

    #[test]
    fn rejects_wrong_origin_during_registration() {
        let backend = test_backend();
        let started = start_test_registration(&backend);
        let response = registration_response_with_origin(
            started.challenge.as_bytes(),
            false,
            "https://attacker.example",
        );

        assert!(matches!(
            backend.finish_registration(started.ceremony_id, &response),
            Err(BackendError::VerificationFailed)
        ));
    }

    #[test]
    fn verifies_packed_es256_self_attestation_registration() {
        let backend = test_backend();
        let started = start_test_registration(&backend);
        let response = packed_registration_response(started.challenge.as_bytes());
        let credential = backend
            .finish_registration(started.ceremony_id, &response)
            .expect("valid packed ES256 self-attestation registration");
        assert_eq!(credential.credential_id, test_credential_id());
    }

    #[test]
    fn verifies_full_es256_registration_and_signed_authentication() {
        let backend = test_backend();
        let credential = finish_test_registration(&backend);
        assert_eq!(credential.credential_id, test_credential_id());

        let started = backend
            .start_authentication(&credential.credential_state)
            .expect("authentication starts");
        let response = authentication_response(
            started.challenge.as_bytes(),
            "https://example.org",
            1,
            0x1d, // UP + UV + BE + BS
            false,
        );
        let result = backend
            .finish_authentication(started.ceremony_id, &credential.credential_state, &response)
            .expect("valid ES256 assertion verifies");

        assert!(result.user_verified);
        assert!(result.backup_eligible);
        assert!(result.backup_state);
        assert_eq!(result.sign_count, 1);

        // Counter rollback is rejected after the updated dynamic state is
        // returned and used for the next ceremony.
        let second = backend
            .start_authentication(&result.updated_credential_state)
            .expect("second authentication starts");
        let replayed_counter = authentication_response(
            second.challenge.as_bytes(),
            "https://example.org",
            1,
            0x1d,
            false,
        );
        assert!(matches!(
            backend.finish_authentication(
                second.ceremony_id,
                &result.updated_credential_state,
                &replayed_counter,
            ),
            Err(BackendError::VerificationFailed)
        ));
    }

    #[test]
    fn rejects_unsupported_registration_algorithm() {
        let backend = test_backend();
        let started = start_test_registration(&backend);
        let response = registration_response(started.challenge.as_bytes(), true);
        assert!(matches!(
            backend.finish_registration(started.ceremony_id, &response),
            Err(BackendError::VerificationFailed)
        ));
    }

    #[test]
    fn rejects_wrong_origin_and_corrupt_assertion_signature() {
        let backend = test_backend();
        let credential = finish_test_registration(&backend);

        let wrong_origin = backend
            .start_authentication(&credential.credential_state)
            .expect("authentication starts");
        let wrong_origin_response = authentication_response(
            wrong_origin.challenge.as_bytes(),
            "https://attacker.example",
            1,
            0x1d,
            false,
        );
        assert!(matches!(
            backend.finish_authentication(
                wrong_origin.ceremony_id,
                &credential.credential_state,
                &wrong_origin_response,
            ),
            Err(BackendError::VerificationFailed)
        ));

        let bad_signature = backend
            .start_authentication(&credential.credential_state)
            .expect("authentication starts again");
        let bad_signature_response = authentication_response(
            bad_signature.challenge.as_bytes(),
            "https://example.org",
            1,
            0x1d,
            true,
        );
        assert!(matches!(
            backend.finish_authentication(
                bad_signature.ceremony_id,
                &credential.credential_state,
                &bad_signature_response,
            ),
            Err(BackendError::VerificationFailed)
        ));
    }

    #[test]
    fn rejects_wrong_rp_id_hash_and_missing_user_presence() {
        let backend = test_backend();
        let credential = finish_test_registration(&backend);

        let wrong_rp_id = backend
            .start_authentication(&credential.credential_state)
            .expect("authentication starts");
        let wrong_rp_id_response = authentication_response_with_rp_id(
            wrong_rp_id.challenge.as_bytes(),
            "https://example.org",
            "attacker.example",
            1,
            0x1d,
            false,
        );
        assert!(matches!(
            backend.finish_authentication(
                wrong_rp_id.ceremony_id,
                &credential.credential_state,
                &wrong_rp_id_response,
            ),
            Err(BackendError::VerificationFailed)
        ));

        let missing_up = backend
            .start_authentication(&credential.credential_state)
            .expect("authentication starts again");
        let missing_up_response = authentication_response(
            missing_up.challenge.as_bytes(),
            "https://example.org",
            1,
            0x1c, // UV + BE + BS, but no UP
            false,
        );
        assert!(matches!(
            backend.finish_authentication(
                missing_up.ceremony_id,
                &credential.credential_state,
                &missing_up_response,
            ),
            Err(BackendError::VerificationFailed)
        ));
    }

    #[test]
    fn rejects_missing_user_verification_and_wrong_challenge() {
        let backend = test_backend();
        let credential = finish_test_registration(&backend);

        let missing_uv = backend
            .start_authentication(&credential.credential_state)
            .expect("authentication starts");
        let no_uv_response = authentication_response(
            missing_uv.challenge.as_bytes(),
            "https://example.org",
            1,
            0x19, // UP + BE + BS; no UV
            false,
        );
        assert!(matches!(
            backend.finish_authentication(
                missing_uv.ceremony_id,
                &credential.credential_state,
                &no_uv_response,
            ),
            Err(BackendError::VerificationFailed)
        ));

        let wrong_challenge = backend
            .start_authentication(&credential.credential_state)
            .expect("authentication starts again");
        let mut altered_challenge = wrong_challenge.challenge.as_bytes().to_vec();
        altered_challenge[0] ^= 0x01;
        let wrong_challenge_response =
            authentication_response(&altered_challenge, "https://example.org", 1, 0x1d, false);
        assert!(matches!(
            backend.finish_authentication(
                wrong_challenge.ceremony_id,
                &credential.credential_state,
                &wrong_challenge_response,
            ),
            Err(BackendError::VerificationFailed)
        ));
    }

    #[test]
    fn rejected_assertion_consumes_ceremony_and_cannot_be_retried() {
        let backend = test_backend();
        let credential = finish_test_registration(&backend);
        let started = backend
            .start_authentication(&credential.credential_state)
            .expect("authentication starts");

        let rejected = authentication_response(
            started.challenge.as_bytes(),
            "https://example.org",
            1,
            0x1d,
            true,
        );
        assert!(matches!(
            backend.finish_authentication(
                started.ceremony_id,
                &credential.credential_state,
                &rejected,
            ),
            Err(BackendError::VerificationFailed)
        ));

        let retry = authentication_response(
            started.challenge.as_bytes(),
            "https://example.org",
            1,
            0x1d,
            false,
        );
        assert!(matches!(
            backend.finish_authentication(
                started.ceremony_id,
                &credential.credential_state,
                &retry,
            ),
            Err(BackendError::CeremonyNotFoundOrExpired)
        ));
    }

    #[test]
    fn concurrent_finish_calls_can_consume_one_authentication_once() {
        use std::sync::{Arc, Barrier};

        let backend = Arc::new(test_backend());
        let credential = finish_test_registration(&backend);
        let started = backend
            .start_authentication(&credential.credential_state)
            .expect("authentication starts");
        let response = authentication_response(
            started.challenge.as_bytes(),
            "https://example.org",
            1,
            0x1d,
            false,
        );
        let barrier = Arc::new(Barrier::new(2));

        let handles = (0..2)
            .map(|_| {
                let backend = Arc::clone(&backend);
                let barrier = Arc::clone(&barrier);
                let credential_state = credential.credential_state.clone();
                let response = response.clone();
                let ceremony_id = started.ceremony_id;
                std::thread::spawn(move || {
                    barrier.wait();
                    backend.finish_authentication(
                        ceremony_id,
                        &credential_state,
                        &response,
                    )
                })
            })
            .collect::<Vec<_>>();

        let results = handles
            .into_iter()
            .map(|handle| handle.join().expect("authentication worker"))
            .collect::<Vec<_>>();

        assert_eq!(results.iter().filter(|result| result.is_ok()).count(), 1);
        assert_eq!(
            results
                .iter()
                .filter(|result| matches!(
                    result,
                    Err(BackendError::CeremonyNotFoundOrExpired)
                ))
                .count(),
            1
        );
    }

    #[test]
    fn expired_pending_ceremony_is_rejected_and_removed() {
        let backend = backend();
        let started = start_test_registration(&backend);
        {
            let mut ceremonies = backend.ceremonies.lock().expect("ceremony lock");
            match ceremonies
                .get_mut(&started.ceremony_id)
                .expect("pending registration")
            {
                PendingCeremony::Registration { expires_at, .. } => {
                    *expires_at = Instant::now() - Duration::from_secs(1);
                }
                PendingCeremony::Authentication { .. } => {
                    panic!("expected registration ceremony");
                }
            }
        }

        assert!(matches!(
            backend.take_ceremony(started.ceremony_id),
            Err(BackendError::CeremonyNotFoundOrExpired)
        ));
        assert!(!backend
            .ceremonies
            .lock()
            .expect("ceremony lock")
            .contains_key(&started.ceremony_id));
    }

    #[test]
    fn malformed_registration_response_remains_cancellable() {
        let backend = backend();
        let started = backend
            .start_registration(RegistrationRequest {
                user_handle: UserHandle([7; 16]),
                user_name: "syntra-test",
                user_display_name: "Syntra Test",
                exclude_credential_ids: &[],
            })
            .expect("registration starts");
        assert_eq!(started.challenge.as_bytes().len(), 16);
        assert!(matches!(
            backend.finish_registration(started.ceremony_id, b"{"),
            Err(BackendError::InvalidInput)
        ));
        // Malformed JSON is rejected before the paired library state is
        // removed; cancellation stays safe and idempotent.
        backend
            .cancel_ceremony(started.ceremony_id)
            .expect("cancel");
        backend
            .cancel_ceremony(started.ceremony_id)
            .expect("cancel again");
    }
}
