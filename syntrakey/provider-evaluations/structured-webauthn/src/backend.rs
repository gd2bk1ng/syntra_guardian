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
        self.insert_ceremony_at(ceremony, Instant::now())
    }

    // Passing the monotonic sample explicitly keeps boundary behavior
    // deterministic in unit tests without exposing a clock in the backend API.
    fn insert_ceremony_at(
        &self,
        ceremony: PendingCeremony,
        now: Instant,
    ) -> Result<CeremonyId, BackendError> {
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
        self.take_ceremony_with_clock(id, Instant::now)
    }

    #[cfg(test)]
    fn take_ceremony_at(
        &self,
        id: CeremonyId,
        now: Instant,
    ) -> Result<PendingCeremony, BackendError> {
        self.take_ceremony_with_clock(id, || now)
    }

    fn take_ceremony_with_clock(
        &self,
        id: CeremonyId,
        clock: impl FnOnce() -> Instant,
    ) -> Result<PendingCeremony, BackendError> {
        let mut ceremonies = self
            .ceremonies
            .lock()
            .map_err(|_| BackendError::BackendUnavailable)?;
        let pending = ceremonies
            .remove(&id)
            .ok_or(BackendError::CeremonyNotFoundOrExpired)?;
        // Sample after locking so mutex contention cannot make the expiry
        // decision use a stale monotonic timestamp.
        if pending.expires_at() <= clock() {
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
    use syntrakey_webauthn_backend_api::UserHandle;

    fn backend() -> StructuredBackend {
        StructuredBackend::new("example.com", "https://example.com")
            .expect("valid RP configuration")
    }

    fn start_test_registration(backend: &StructuredBackend) -> CeremonyStart {
        backend
            .start_registration(RegistrationRequest {
                user_handle: UserHandle([0x42; 16]),
                user_name: "syntra-capacity-test",
                user_display_name: "Syntra Capacity Test",
                exclude_credential_ids: &[],
            })
            .expect("registration ceremony starts")
    }

    fn set_test_expiry(backend: &StructuredBackend, id: CeremonyId, expires_at: Instant) {
        let mut ceremonies = backend.ceremonies.lock().expect("ceremony map lock");
        let pending = ceremonies.get_mut(&id).expect("pending ceremony exists");
        match pending {
            PendingCeremony::Registration {
                expires_at: current,
                ..
            }
            | PendingCeremony::Authentication {
                expires_at: current,
                ..
            } => *current = expires_at,
        }
    }

    #[test]
    fn pending_ceremony_capacity_is_bounded_and_recovers_after_cancellation() {
        let backend = backend();
        let mut first_id = None;

        for _ in 0..MAX_PENDING_CEREMONIES {
            let started = start_test_registration(&backend);
            first_id.get_or_insert(started.ceremony_id);
        }

        assert_eq!(
            backend.ceremonies.lock().expect("ceremony map lock").len(),
            MAX_PENDING_CEREMONIES
        );
        assert!(matches!(
            backend.start_registration(RegistrationRequest {
                user_handle: UserHandle([0x43; 16]),
                user_name: "syntra-over-capacity",
                user_display_name: "Syntra Over Capacity",
                exclude_credential_ids: &[],
            }),
            Err(BackendError::CeremonyCapacityExceeded)
        ));

        backend
            .cancel_ceremony(first_id.expect("first ceremony id"))
            .expect("cancellation frees one slot");
        let recovered = start_test_registration(&backend);
        assert_eq!(
            backend.ceremonies.lock().expect("ceremony map lock").len(),
            MAX_PENDING_CEREMONIES
        );
        assert!(
            backend
                .ceremonies
                .lock()
                .expect("ceremony map lock")
                .contains_key(&recovered.ceremony_id)
        );
    }

    #[test]
    fn ceremony_expiry_is_exact_at_the_300_second_boundary() {
        let backend = backend();
        let clock = Instant::now();
        let before_boundary = start_test_registration(&backend);
        set_test_expiry(
            &backend,
            before_boundary.ceremony_id,
            clock + CEREMONY_LIFETIME,
        );

        assert!(
            backend
                .take_ceremony_at(
                    before_boundary.ceremony_id,
                    clock + Duration::from_secs(299),
                )
                .is_ok()
        );

        let at_boundary = start_test_registration(&backend);
        set_test_expiry(&backend, at_boundary.ceremony_id, clock + CEREMONY_LIFETIME);
        assert!(matches!(
            backend.take_ceremony_at(at_boundary.ceremony_id, clock + CEREMONY_LIFETIME,),
            Err(BackendError::CeremonyNotFoundOrExpired)
        ));
        assert!(
            !backend
                .ceremonies
                .lock()
                .expect("ceremony map lock")
                .contains_key(&at_boundary.ceremony_id)
        );
    }

    #[test]
    fn insertion_prunes_ceremonies_expired_at_the_exact_boundary() {
        let backend = backend();
        let clock = Instant::now();
        let expired = start_test_registration(&backend);
        set_test_expiry(&backend, expired.ceremony_id, clock + CEREMONY_LIFETIME);

        // Obtain a genuine typed pending state, then reinsert it with an
        // explicit monotonic sample at the exact expiry boundary.
        let replacement = start_test_registration(&backend);
        let pending = backend
            .ceremonies
            .lock()
            .expect("ceremony map lock")
            .remove(&replacement.ceremony_id)
            .expect("replacement pending state exists");
        let replacement_id = backend
            .insert_ceremony_at(pending, clock + CEREMONY_LIFETIME)
            .expect("expired entry is pruned before insertion");

        let ceremonies = backend.ceremonies.lock().expect("ceremony map lock");
        assert_eq!(ceremonies.len(), 1);
        assert!(!ceremonies.contains_key(&expired.ceremony_id));
        assert!(ceremonies.contains_key(&replacement_id));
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
