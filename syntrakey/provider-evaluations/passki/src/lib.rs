//! Isolated Passki 0.5.1 implementation of SyntraKey's provider-neutral API.
//!
//! This adapter is evaluation-only. Provider-owned ceremony state remains
//! typed and process-local; the serialized credential envelope is experimental
//! and must not be used as a production persistence or IPC contract.

use std::{
    collections::HashMap,
    net::IpAddr,
    sync::Mutex,
    time::{Duration, Instant},
};

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use passki::{
    AttestationConveyancePreference, AuthenticationChallenge, AuthenticationCredential,
    AuthenticationOptions, AuthenticationState, Passki, RegistrationChallenge,
    RegistrationCredential, RegistrationOptions, RegistrationState, ResidentKeyRequirement,
    StoredPasskey, UserVerificationRequirement,
};
use serde::{Deserialize, Serialize};
#[cfg(test)]
use serde_json::Value;
use syntrakey_webauthn_backend_api::{
    AuthenticationVerification, BackendError, CeremonyId, CeremonyStart, ChallengeBytes,
    RegisteredCredential, RegistrationRequest, WebauthnBackend,
};
use url::Url;
use uuid::Uuid;

const ENVELOPE_VERSION: u8 = 1;
const MAX_CREDENTIAL_STATE_BYTES: usize = 64 * 1024;
const MAX_RESPONSE_JSON_BYTES: usize = 1024 * 1024;
const MAX_OPTIONS_JSON_BYTES: usize = 1024 * 1024;
const MAX_PENDING_CEREMONIES: usize = 1024;
const MAX_CREDENTIAL_ID_BYTES: usize = 1024;
const MAX_EXCLUDED_CREDENTIALS: usize = 64;
const MAX_USER_TEXT_BYTES: usize = 256;
const CEREMONY_LIFETIME: Duration = Duration::from_secs(300);
const REGISTRATION_TIMEOUT_MS: u64 = 300_000;
const AUTHENTICATION_TIMEOUT_MS: u64 = 300_000;
const CANDIDATE_COSE_ES256: i32 = -7;

#[derive(Serialize, Deserialize)]
struct CredentialEnvelope {
    version: u8,
    user_handle: [u8; 16],
    passkey: StoredPasskey,
}

enum PendingCeremony {
    Registration {
        state: RegistrationState,
        user_handle: [u8; 16],
        expires_at: Instant,
    },
    Authentication {
        state: AuthenticationState,
        credential_id: Vec<u8>,
        user_handle: [u8; 16],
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

/// Private proof object returned after Passki has verified an assertion.
pub struct PasskiAuthenticationResult {
    credential_id: Vec<u8>,
    updated_credential_state: Vec<u8>,
    user_verified: bool,
    backup_eligible: bool,
    backup_state: bool,
    sign_count: u32,
}

impl AuthenticationVerification for PasskiAuthenticationResult {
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

/// Passki-backed WebAuthn provider candidate. Its interface is the same stable
/// contract used by the isolated RustCrypto and structured-webauthn adapters.
pub struct PasskiBackend {
    relying_party: Passki,
    ceremonies: Mutex<HashMap<CeremonyId, PendingCeremony>>,
}

impl PasskiBackend {
    pub fn new(
        rp_id: impl Into<String>,
        rp_origin: impl Into<String>,
    ) -> Result<Self, BackendError> {
        let (rp_id, rp_origin) = validate_relying_party(&rp_id.into(), &rp_origin.into())?;
        let origins = [rp_origin.as_str()];
        let relying_party = Passki::new(&rp_id, &origins, "SyntraKey");

        Ok(Self {
            relying_party,
            ceremonies: Mutex::new(HashMap::new()),
        })
    }

    fn insert_ceremony(&self, pending: PendingCeremony) -> Result<CeremonyId, BackendError> {
        let now = Instant::now();
        let mut ceremonies = self
            .ceremonies
            .lock()
            .map_err(|_| BackendError::BackendUnavailable)?;
        ceremonies.retain(|_, value| value.expires_at() > now);
        if ceremonies.len() >= MAX_PENDING_CEREMONIES {
            return Err(BackendError::CeremonyCapacityExceeded);
        }

        for _ in 0..4 {
            let mut bytes = [0_u8; 32];
            bytes[..16].copy_from_slice(Uuid::new_v4().as_bytes());
            bytes[16..].copy_from_slice(Uuid::new_v4().as_bytes());
            let id = CeremonyId(bytes);
            if let std::collections::hash_map::Entry::Vacant(entry) = ceremonies.entry(id) {
                entry.insert(pending);
                return Ok(id);
            }
        }
        Err(BackendError::BackendUnavailable)
    }

    /// Consume a ceremony exactly once before any cryptographic verification.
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

    fn registration_start(
        &self,
        mut challenge: RegistrationChallenge,
        state: RegistrationState,
        user_handle: [u8; 16],
    ) -> Result<CeremonyStart, BackendError> {
        challenge
            .pub_key_cred_params
            .retain(|parameter| parameter.alg == CANDIDATE_COSE_ES256);
        if challenge.pub_key_cred_params.is_empty() {
            return Err(BackendError::BackendUnavailable);
        }
        let raw_challenge = decode_challenge(&challenge.challenge)?;
        let options_json = serde_json::to_vec(&serde_json::json!({ "publicKey": challenge }))
            .map_err(|_| BackendError::BackendUnavailable)?;
        if options_json.len() > MAX_OPTIONS_JSON_BYTES {
            return Err(BackendError::BackendUnavailable);
        }
        let ceremony_id = self.insert_ceremony(PendingCeremony::Registration {
            state,
            user_handle,
            expires_at: Instant::now() + CEREMONY_LIFETIME,
        })?;
        Ok(CeremonyStart {
            options_json,
            challenge: ChallengeBytes::new(raw_challenge)
                .map_err(|_| BackendError::BackendUnavailable)?,
            ceremony_id,
        })
    }

    fn authentication_start(
        &self,
        challenge: AuthenticationChallenge,
        state: AuthenticationState,
        credential_id: Vec<u8>,
        user_handle: [u8; 16],
    ) -> Result<CeremonyStart, BackendError> {
        let raw_challenge = decode_challenge(&challenge.challenge)?;
        let options_json = serde_json::to_vec(&serde_json::json!({ "publicKey": challenge }))
            .map_err(|_| BackendError::BackendUnavailable)?;
        if options_json.len() > MAX_OPTIONS_JSON_BYTES {
            return Err(BackendError::BackendUnavailable);
        }
        let ceremony_id = self.insert_ceremony(PendingCeremony::Authentication {
            state,
            credential_id,
            user_handle,
            expires_at: Instant::now() + CEREMONY_LIFETIME,
        })?;
        Ok(CeremonyStart {
            options_json,
            challenge: ChallengeBytes::new(raw_challenge)
                .map_err(|_| BackendError::BackendUnavailable)?,
            ceremony_id,
        })
    }

    fn decode_envelope(bytes: &[u8]) -> Result<CredentialEnvelope, BackendError> {
        if bytes.is_empty() || bytes.len() > MAX_CREDENTIAL_STATE_BYTES {
            return Err(BackendError::CredentialStateInvalid);
        }
        let envelope: CredentialEnvelope =
            serde_json::from_slice(bytes).map_err(|_| BackendError::CredentialStateInvalid)?;
        if envelope.version != ENVELOPE_VERSION
            || envelope.passkey.algorithm != CANDIDATE_COSE_ES256
            || !(16..=MAX_CREDENTIAL_ID_BYTES).contains(&envelope.passkey.credential_id.len())
        {
            return Err(BackendError::CredentialStateInvalid);
        }
        Ok(envelope)
    }

    fn encode_envelope(envelope: &CredentialEnvelope) -> Result<Vec<u8>, BackendError> {
        let bytes = serde_json::to_vec(envelope).map_err(|_| BackendError::BackendUnavailable)?;
        if bytes.len() > MAX_CREDENTIAL_STATE_BYTES {
            return Err(BackendError::BackendUnavailable);
        }
        Ok(bytes)
    }
}

impl WebauthnBackend for PasskiBackend {
    type AuthenticationResult = PasskiAuthenticationResult;

    fn backend_id(&self) -> &'static str {
        "passki/0.5.1"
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

        let mut excluded = Vec::with_capacity(request.exclude_credential_ids.len());
        for credential_id in request.exclude_credential_ids {
            validate_credential_id(credential_id)?;
            let mut passkey = StoredPasskey::default();
            passkey.credential_id = credential_id.clone();
            excluded.push(passkey);
        }

        let mut options = RegistrationOptions::default();
        options.timeout = REGISTRATION_TIMEOUT_MS;
        options.attestation = AttestationConveyancePreference::None;
        options.resident_key = ResidentKeyRequirement::Required;
        options.user_verification = UserVerificationRequirement::Required;
        if !excluded.is_empty() {
            options.exclude_credentials = Some(&excluded);
        }

        let (challenge, state) = self
            .relying_party
            .start_passkey_registration(
                &request.user_handle.0,
                request.user_name,
                request.user_display_name,
                options,
            )
            .map_err(|_| BackendError::BackendUnavailable)?;
        self.registration_start(challenge, state, request.user_handle.0)
    }

    fn finish_registration(
        &self,
        ceremony_id: CeremonyId,
        response_json: &[u8],
    ) -> Result<RegisteredCredential, BackendError> {
        if response_json.is_empty() || response_json.len() > MAX_RESPONSE_JSON_BYTES {
            return Err(BackendError::InvalidInput);
        }
        // A finish call consumes its server-side handle before parsing untrusted input.
        let pending = self.take_ceremony(ceremony_id)?;
        let (state, user_handle) = match pending {
            PendingCeremony::Registration {
                state, user_handle, ..
            } => (state, user_handle),
            PendingCeremony::Authentication { .. } => {
                return Err(BackendError::VerificationFailed);
            }
        };

        let response: RegistrationCredential =
            serde_json::from_slice(response_json).map_err(|_| BackendError::InvalidInput)?;
        let passkey = self
            .relying_party
            .finish_passkey_registration(&response, &state)
            .map_err(|_| BackendError::VerificationFailed)?;
        if passkey.algorithm != CANDIDATE_COSE_ES256 {
            return Err(BackendError::VerificationFailed);
        }
        validate_credential_id(&passkey.credential_id)
            .map_err(|_| BackendError::VerificationFailed)?;
        let envelope = CredentialEnvelope {
            version: ENVELOPE_VERSION,
            user_handle,
            passkey,
        };
        let credential_state = Self::encode_envelope(&envelope)?;
        Ok(RegisteredCredential {
            credential_id: envelope.passkey.credential_id.clone(),
            credential_state,
        })
    }

    fn start_authentication(&self, credential_state: &[u8]) -> Result<CeremonyStart, BackendError> {
        let envelope = Self::decode_envelope(credential_state)?;
        let mut options = AuthenticationOptions::default();
        options.timeout = AUTHENTICATION_TIMEOUT_MS;
        options.user_verification = UserVerificationRequirement::Required;

        let passkeys = [envelope.passkey.clone()];
        let (challenge, state) = self
            .relying_party
            .start_passkey_authentication(&passkeys, options)
            .map_err(|_| BackendError::BackendUnavailable)?;
        self.authentication_start(
            challenge,
            state,
            envelope.passkey.credential_id,
            envelope.user_handle,
        )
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

        // Consume the server-side ceremony before parsing or verifying untrusted response data.
        // A malformed or invalid assertion must not leave a retryable challenge behind.
        let pending = self.take_ceremony(ceremony_id)?;
        let (state, expected_credential_id, expected_user_handle) = match pending {
            PendingCeremony::Authentication {
                state,
                credential_id,
                user_handle,
                ..
            } => (state, credential_id, user_handle),
            PendingCeremony::Registration { .. } => {
                return Err(BackendError::VerificationFailed);
            }
        };

        let mut envelope = Self::decode_envelope(credential_state)?;
        if expected_credential_id != envelope.passkey.credential_id {
            return Err(BackendError::CredentialStateInvalid);
        }

        let response: AuthenticationCredential =
            serde_json::from_slice(response_json).map_err(|_| BackendError::InvalidInput)?;
        let response_id = URL_SAFE_NO_PAD
            .decode(response.raw_id.as_bytes())
            .map_err(|_| BackendError::InvalidInput)?;
        if response_id != expected_credential_id {
            return Err(BackendError::VerificationFailed);
        }

        let result = self
            .relying_party
            .finish_passkey_authentication(&response, &state, &envelope.passkey)
            .map_err(|_| BackendError::VerificationFailed)?;
        if result.credential_id != expected_credential_id
            || result
                .user_handle
                .as_deref()
                .is_some_and(|handle| handle != expected_user_handle)
            || !result.user_verified
            || result.be != envelope.passkey.be
            || (result.bs && !result.be)
        {
            return Err(BackendError::VerificationFailed);
        }

        envelope.passkey.counter = result.counter;
        envelope.passkey.be = result.be;
        envelope.passkey.bs = result.bs;
        let updated_credential_state = Self::encode_envelope(&envelope)?;
        Ok(PasskiAuthenticationResult {
            credential_id: result.credential_id,
            updated_credential_state,
            user_verified: result.user_verified,
            backup_eligible: result.be,
            backup_state: result.bs,
            sign_count: result.counter,
        })
    }

    fn cancel_ceremony(&self, ceremony_id: CeremonyId) -> Result<(), BackendError> {
        self.ceremonies
            .lock()
            .map_err(|_| BackendError::BackendUnavailable)?
            .remove(&ceremony_id);
        Ok(())
    }
}

fn validate_relying_party(rp_id: &str, rp_origin: &str) -> Result<(String, String), BackendError> {
    if rp_id.is_empty() || rp_id.len() > 253 {
        return Err(BackendError::InvalidInput);
    }
    let rp_url = Url::parse(&format!("https://{rp_id}")).map_err(|_| BackendError::InvalidInput)?;
    let normalized_rp_id = rp_url
        .host_str()
        .ok_or(BackendError::InvalidInput)?
        .to_string();
    if normalized_rp_id != rp_id || rp_url.path() != "/" || rp_url.port().is_some() {
        return Err(BackendError::InvalidInput);
    }

    let parsed_origin = Url::parse(rp_origin).map_err(|_| BackendError::InvalidInput)?;
    if parsed_origin.path() != "/"
        || !parsed_origin.username().is_empty()
        || parsed_origin.password().is_some()
        || parsed_origin.query().is_some()
        || parsed_origin.fragment().is_some()
    {
        return Err(BackendError::InvalidInput);
    }
    let host = parsed_origin.host_str().ok_or(BackendError::InvalidInput)?;
    if host.parse::<IpAddr>().is_ok() {
        return Err(BackendError::InvalidInput);
    }
    let local_http = parsed_origin.scheme() == "http" && host == "localhost";
    if parsed_origin.scheme() != "https" && !local_http {
        return Err(BackendError::InvalidInput);
    }
    if host != normalized_rp_id && !host.ends_with(&format!(".{normalized_rp_id}")) {
        return Err(BackendError::InvalidInput);
    }

    Ok((
        normalized_rp_id,
        parsed_origin.origin().ascii_serialization(),
    ))
}

fn decode_challenge(encoded: &str) -> Result<Vec<u8>, BackendError> {
    let bytes = URL_SAFE_NO_PAD
        .decode(encoded.as_bytes())
        .map_err(|_| BackendError::BackendUnavailable)?;
    if !(16..=64).contains(&bytes.len()) {
        return Err(BackendError::BackendUnavailable);
    }
    Ok(bytes)
}

fn validate_text(value: &str) -> Result<(), BackendError> {
    if value.is_empty() || value.len() > MAX_USER_TEXT_BYTES || value.chars().any(char::is_control)
    {
        return Err(BackendError::InvalidInput);
    }
    Ok(())
}

fn validate_credential_id(credential_id: &[u8]) -> Result<(), BackendError> {
    if !(16..=MAX_CREDENTIAL_ID_BYTES).contains(&credential_id.len()) {
        return Err(BackendError::InvalidInput);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use syntrakey_webauthn_backend_api::UserHandle;
    use syntrakey_webauthn_provider_conformance::{
        check_cancel_is_idempotent, check_malformed_registration_rejected,
        start_registration_checked,
    };

    fn backend() -> PasskiBackend {
        PasskiBackend::new("localhost", "http://localhost:8765").expect("valid local RP")
    }

    fn registration_start(backend: &PasskiBackend) -> CeremonyStart {
        start_registration_checked(
            backend,
            RegistrationRequest {
                user_handle: UserHandle([0x42; 16]),
                user_name: "syntra-user",
                user_display_name: "Syntra User",
                exclude_credential_ids: &[],
            },
        )
        .expect("registration ceremony starts")
    }

    #[test]
    fn identifies_the_pinned_passki_provider() {
        assert_eq!(backend().backend_id(), "passki/0.5.1");
    }

    #[test]
    fn validates_origin_and_rp_id_binding() {
        assert!(PasskiBackend::new("example.com", "https://evil.example").is_err());
        assert!(PasskiBackend::new("example.com", "http://example.com").is_err());
        assert!(PasskiBackend::new("127.0.0.1", "http://127.0.0.1").is_err());
        assert!(PasskiBackend::new("localhost", "http://localhost:8765").is_ok());
    }

    #[test]
    fn exposes_exact_challenge_and_restricts_registration_policy() {
        let backend = backend();
        let start = registration_start(&backend);
        let value: Value = serde_json::from_slice(&start.options_json).expect("valid options");
        let public_key = value.get("publicKey").expect("publicKey options");
        assert_eq!(
            public_key["authenticatorSelection"]["residentKey"],
            "required"
        );
        assert_eq!(
            public_key["authenticatorSelection"]["userVerification"],
            "required"
        );
        assert_eq!(public_key["attestation"], "none");
        assert_eq!(public_key["pubKeyCredParams"].as_array().unwrap().len(), 1);
        assert_eq!(
            public_key["pubKeyCredParams"][0]["alg"],
            CANDIDATE_COSE_ES256
        );
        let encoded = public_key["challenge"].as_str().expect("challenge string");
        assert_eq!(
            decode_challenge(encoded).unwrap(),
            start.challenge.as_bytes()
        );
        check_cancel_is_idempotent(&backend, &start).expect("cancellation repeats safely");
    }

    #[test]
    fn malformed_registration_is_rejected_and_state_can_be_cancelled() {
        let backend = backend();
        let start = registration_start(&backend);
        check_malformed_registration_rejected(&backend, &start)
            .expect("malformed browser JSON is rejected");
    }

    #[test]
    fn expired_registration_state_is_removed() {
        let backend = backend();
        let start = registration_start(&backend);
        {
            let mut ceremonies = backend.ceremonies.lock().expect("ceremony map lock");
            match ceremonies
                .get_mut(&start.ceremony_id)
                .expect("pending ceremony")
            {
                PendingCeremony::Registration { expires_at, .. }
                | PendingCeremony::Authentication { expires_at, .. } => {
                    *expires_at = Instant::now() - Duration::from_secs(1);
                }
            }
        }
        assert!(matches!(
            backend.take_ceremony(start.ceremony_id),
            Err(BackendError::CeremonyNotFoundOrExpired)
        ));
        assert!(
            !backend
                .ceremonies
                .lock()
                .expect("ceremony map lock")
                .contains_key(&start.ceremony_id)
        );
    }

    #[test]
    fn captured_yubikey_5_registration_fixture_is_accepted() {
        let backend = PasskiBackend::new("localhost", "http://localhost:5000").expect("fixture RP");
        // The captured YubiKey 5 fixture carries UP and UV flags, so it
        // exercises the same required-user-verification policy as the adapter.
        let fixture: Value = serde_json::from_str(include_str!(
            "../testdata/captured/registration_yubikey_5_packed.json"
        ))
        .expect("captured fixture parses");
        let fixture_challenge = URL_SAFE_NO_PAD
            .decode(
                fixture["challenge"]
                    .as_str()
                    .expect("fixture challenge exists"),
            )
            .expect("fixture challenge is base64url");

        let mut start = start_registration_checked(
            &backend,
            RegistrationRequest {
                user_handle: UserHandle([0x42; 16]),
                user_name: "fixture-user",
                user_display_name: "Fixture User",
                exclude_credential_ids: &[],
            },
        )
        .expect("registration ceremony starts");

        // Preserve the captured clientDataJSON exactly: the packed attestation
        // signature covers its hash, including this original challenge.
        let mut options: Value =
            serde_json::from_slice(&start.options_json).expect("registration options");
        options["publicKey"]["challenge"] =
            serde_json::json!(URL_SAFE_NO_PAD.encode(&fixture_challenge));
        start.options_json = serde_json::to_vec(&options).expect("options serialize");
        start.challenge =
            ChallengeBytes::new(fixture_challenge.clone()).expect("captured challenge is bounded");
        {
            let mut ceremonies = backend.ceremonies.lock().expect("ceremony map lock");
            match ceremonies
                .get_mut(&start.ceremony_id)
                .expect("pending registration")
            {
                PendingCeremony::Registration { state, .. } => {
                    state.challenge = fixture_challenge;
                }
                PendingCeremony::Authentication { .. } => {
                    panic!("expected pending registration");
                }
            }
        }

        let credential = fixture.get("credential").expect("credential object");
        let expected_id = URL_SAFE_NO_PAD
            .decode(
                credential["rawId"]
                    .as_str()
                    .expect("rawId exists in fixture"),
            )
            .expect("credential id is base64url");
        let response = serde_json::to_vec(credential).expect("credential serializes");
        let registered = backend
            .finish_registration(start.ceremony_id, &response)
            .expect("Passki verifies captured YubiKey attestation");
        assert_eq!(registered.credential_id, expected_id);

        let envelope = PasskiBackend::decode_envelope(&registered.credential_state)
            .expect("registered credential envelope");
        assert_eq!(envelope.passkey.algorithm, CANDIDATE_COSE_ES256);
        assert_eq!(envelope.user_handle, [0x42; 16]);
    }

    fn es256_test_credential_state(
        counter: u32,
    ) -> (Vec<u8>, p256::ecdsa::SigningKey, Vec<u8>) {
        es256_test_credential_state_with_backup(counter, false, false)
    }

    fn es256_test_credential_state_with_backup(
        counter: u32,
        backup_eligible: bool,
        backup_state: bool,
    ) -> (Vec<u8>, p256::ecdsa::SigningKey, Vec<u8>) {
        let signing_key =
            p256::ecdsa::SigningKey::from_slice(&[7_u8; 32]).expect("deterministic P-256 test key");
        let encoded_point = signing_key.verifying_key().to_sec1_point(false);
        let mut cose_key = Vec::new();
        let key = ciborium::Value::Map(vec![
            (
                ciborium::Value::Integer(1.into()),
                ciborium::Value::Integer(2.into()),
            ),
            (
                ciborium::Value::Integer(3.into()),
                ciborium::Value::Integer((-7).into()),
            ),
            (
                ciborium::Value::Integer((-1).into()),
                ciborium::Value::Integer(1.into()),
            ),
            (
                ciborium::Value::Integer((-2).into()),
                ciborium::Value::Bytes(encoded_point.x().expect("x coordinate").to_vec()),
            ),
            (
                ciborium::Value::Integer((-3).into()),
                ciborium::Value::Bytes(encoded_point.y().expect("y coordinate").to_vec()),
            ),
        ]);
        ciborium::into_writer(&key, &mut cose_key).expect("COSE key encodes");

        let credential_id = vec![0x23; 32];
        let mut passkey = StoredPasskey::default();
        passkey.credential_id = credential_id.clone();
        passkey.public_key = cose_key;
        passkey.counter = counter;
        passkey.algorithm = CANDIDATE_COSE_ES256;
        passkey.be = backup_eligible;
        passkey.bs = backup_state;
        let envelope = CredentialEnvelope {
            version: ENVELOPE_VERSION,
            user_handle: [0x42; 16],
            passkey,
        };
        (
            PasskiBackend::encode_envelope(&envelope).expect("test envelope encodes"),
            signing_key,
            credential_id,
        )
    }

    fn signed_es256_assertion(
        challenge: &[u8],
        signing_key: &p256::ecdsa::SigningKey,
        credential_id: &[u8],
        counter: u32,
        flags: u8,
        forge_signature: bool,
    ) -> Vec<u8> {
        signed_es256_assertion_with_binding(SignedAssertionInput {
            challenge,
            signing_key,
            credential_id,
            counter,
            flags,
            forge_signature,
            rp_id: "localhost",
            origin: "http://localhost:5000",
        })
    }

    struct SignedAssertionInput<'a> {
        challenge: &'a [u8],
        signing_key: &'a p256::ecdsa::SigningKey,
        credential_id: &'a [u8],
        counter: u32,
        flags: u8,
        forge_signature: bool,
        rp_id: &'a str,
        origin: &'a str,
    }

    fn signed_es256_assertion_with_binding(input: SignedAssertionInput<'_>) -> Vec<u8> {
        use p256::ecdsa::signature::Signer;
        use sha2::{Digest, Sha256};

        let mut authenticator_data = Sha256::digest(input.rp_id.as_bytes()).to_vec();
        authenticator_data.push(input.flags);
        authenticator_data.extend_from_slice(&input.counter.to_be_bytes());

        let client_data = serde_json::to_vec(&serde_json::json!({
            "type": "webauthn.get",
            "challenge": URL_SAFE_NO_PAD.encode(input.challenge),
            "origin": input.origin,
            "crossOrigin": false
        }))
        .expect("client data serializes");

        let mut signed_data = authenticator_data.clone();
        signed_data.extend_from_slice(&Sha256::digest(&client_data));
        let signature: p256::ecdsa::Signature = input.signing_key.sign(&signed_data);
        let mut signature_bytes = signature.to_der().as_bytes().to_vec();
        if input.forge_signature {
            let last = signature_bytes.len() - 1;
            signature_bytes[last] ^= 0x01;
        }

        serde_json::to_vec(&serde_json::json!({
            "id": URL_SAFE_NO_PAD.encode(input.credential_id),
            "rawId": URL_SAFE_NO_PAD.encode(input.credential_id),
            "type": "public-key",
            "response": {
                "clientDataJSON": URL_SAFE_NO_PAD.encode(client_data),
                "authenticatorData": URL_SAFE_NO_PAD.encode(authenticator_data),
                "signature": URL_SAFE_NO_PAD.encode(signature_bytes),
                "userHandle": URL_SAFE_NO_PAD.encode([0x42; 16])
            },
            "clientExtensionResults": {}
        }))
        .expect("authentication response serializes")
    }

    #[test]
    fn verifies_signed_es256_assertion_with_required_user_verification() {
        let backend = PasskiBackend::new("localhost", "http://localhost:5000").expect("test RP");
        let (credential_state, signing_key, credential_id) = es256_test_credential_state(0);
        let start = backend
            .start_authentication(&credential_state)
            .expect("authentication challenge starts");
        let response = signed_es256_assertion(
            start.challenge.as_bytes(),
            &signing_key,
            &credential_id,
            1,
            0x01 | 0x04,
            false,
        );

        let verified = backend
            .finish_authentication(start.ceremony_id, &credential_state, &response)
            .expect("valid ES256 signature and UV flag verify");
        assert!(verified.user_verified());
        assert_eq!(verified.sign_count(), 1);
        let updated = PasskiBackend::decode_envelope(verified.updated_credential_state())
            .expect("updated envelope");
        assert_eq!(updated.passkey.counter, 1);
    }

    #[test]
    fn rejects_assertions_missing_user_presence_or_verification() {
        for flags in [0x04, 0x01] {
            let backend =
                PasskiBackend::new("localhost", "http://localhost:5000").expect("test RP");
            let (credential_state, signing_key, credential_id) =
                es256_test_credential_state(0);
            let start = backend
                .start_authentication(&credential_state)
                .expect("authentication challenge starts");
            let response = signed_es256_assertion(
                start.challenge.as_bytes(),
                &signing_key,
                &credential_id,
                1,
                flags,
                false,
            );
            assert!(matches!(
                backend.finish_authentication(start.ceremony_id, &credential_state, &response),
                Err(BackendError::VerificationFailed)
            ));
        }
    }

    #[test]
    fn rejects_assertion_with_wrong_origin() {
        let backend =
            PasskiBackend::new("localhost", "http://localhost:5000").expect("test RP");
        let (credential_state, signing_key, credential_id) =
            es256_test_credential_state(0);
        let start = backend
            .start_authentication(&credential_state)
            .expect("authentication challenge starts");
        let response = signed_es256_assertion_with_binding(SignedAssertionInput {
            challenge: start.challenge.as_bytes(),
            signing_key: &signing_key,
            credential_id: &credential_id,
            counter: 1,
            flags: 0x01 | 0x04,
            forge_signature: false,
            rp_id: "localhost",
            origin: "https://attacker.example",
        });
        assert!(matches!(
            backend.finish_authentication(start.ceremony_id, &credential_state, &response),
            Err(BackendError::VerificationFailed)
        ));
    }

    #[test]
    fn rejects_assertion_with_wrong_rp_id_hash() {
        let backend =
            PasskiBackend::new("localhost", "http://localhost:5000").expect("test RP");
        let (credential_state, signing_key, credential_id) =
            es256_test_credential_state(0);
        let start = backend
            .start_authentication(&credential_state)
            .expect("authentication challenge starts");
        let response = signed_es256_assertion_with_binding(SignedAssertionInput {
            challenge: start.challenge.as_bytes(),
            signing_key: &signing_key,
            credential_id: &credential_id,
            counter: 1,
            flags: 0x01 | 0x04,
            forge_signature: false,
            rp_id: "attacker.example",
            origin: "http://localhost:5000",
        });
        assert!(matches!(
            backend.finish_authentication(start.ceremony_id, &credential_state, &response),
            Err(BackendError::VerificationFailed)
        ));
    }

    #[test]
    fn rejects_assertion_with_wrong_challenge() {
        let backend =
            PasskiBackend::new("localhost", "http://localhost:5000").expect("test RP");
        let (credential_state, signing_key, credential_id) =
            es256_test_credential_state(0);
        let start = backend
            .start_authentication(&credential_state)
            .expect("authentication challenge starts");
        let response = signed_es256_assertion(
            &[0x77; 32],
            &signing_key,
            &credential_id,
            1,
            0x01 | 0x04,
            false,
        );
        assert!(matches!(
            backend.finish_authentication(start.ceremony_id, &credential_state, &response),
            Err(BackendError::VerificationFailed)
        ));
    }

    #[test]
    fn rejects_assertion_counter_rollback() {
        let backend =
            PasskiBackend::new("localhost", "http://localhost:5000").expect("test RP");
        let (credential_state, signing_key, credential_id) =
            es256_test_credential_state(5);
        let start = backend
            .start_authentication(&credential_state)
            .expect("authentication challenge starts");
        let response = signed_es256_assertion(
            start.challenge.as_bytes(),
            &signing_key,
            &credential_id,
            4,
            0x01 | 0x04,
            false,
        );
        assert!(matches!(
            backend.finish_authentication(start.ceremony_id, &credential_state, &response),
            Err(BackendError::VerificationFailed)
        ));
    }

    #[test]
    fn preserves_backup_eligibility_and_updates_backup_state() {
        let backend =
            PasskiBackend::new("localhost", "http://localhost:5000").expect("test RP");
        let (credential_state, signing_key, credential_id) =
            es256_test_credential_state_with_backup(0, true, false);
        let start = backend
            .start_authentication(&credential_state)
            .expect("authentication challenge starts");
        let response = signed_es256_assertion(
            start.challenge.as_bytes(),
            &signing_key,
            &credential_id,
            1,
            0x01 | 0x04 | 0x08 | 0x10,
            false,
        );
        let verified = backend
            .finish_authentication(start.ceremony_id, &credential_state, &response)
            .expect("valid backed-up passkey assertion verifies");
        assert!(verified.backup_eligible());
        assert!(verified.backup_state());
    }

    #[test]
    fn rejects_backup_eligibility_change() {
        let backend =
            PasskiBackend::new("localhost", "http://localhost:5000").expect("test RP");
        let (credential_state, signing_key, credential_id) =
            es256_test_credential_state_with_backup(0, false, false);
        let start = backend
            .start_authentication(&credential_state)
            .expect("authentication challenge starts");
        let response = signed_es256_assertion(
            start.challenge.as_bytes(),
            &signing_key,
            &credential_id,
            1,
            0x01 | 0x04 | 0x08 | 0x10,
            false,
        );
        assert!(matches!(
            backend.finish_authentication(start.ceremony_id, &credential_state, &response),
            Err(BackendError::VerificationFailed)
        ));
    }

    #[test]
    fn forged_es256_signature_is_rejected_and_cannot_be_retried() {
        let backend = PasskiBackend::new("localhost", "http://localhost:5000").expect("test RP");
        let (credential_state, signing_key, credential_id) = es256_test_credential_state(0);
        let start = backend
            .start_authentication(&credential_state)
            .expect("authentication challenge starts");
        let forged = signed_es256_assertion(
            start.challenge.as_bytes(),
            &signing_key,
            &credential_id,
            1,
            0x01 | 0x04,
            true,
        );

        assert!(matches!(
            backend.finish_authentication(start.ceremony_id, &credential_state, &forged),
            Err(BackendError::VerificationFailed)
        ));
        let valid_retry = signed_es256_assertion(
            start.challenge.as_bytes(),
            &signing_key,
            &credential_id,
            1,
            0x01 | 0x04,
            false,
        );
        assert!(matches!(
            backend.finish_authentication(start.ceremony_id, &credential_state, &valid_retry),
            Err(BackendError::CeremonyNotFoundOrExpired)
        ));
    }

    #[test]
    fn concurrent_es256_assertion_attempts_consume_one_ceremony_once() {
        use std::sync::{Arc, Barrier};
        use std::thread;

        let backend =
            Arc::new(PasskiBackend::new("localhost", "http://localhost:5000").expect("test RP"));
        let (credential_state, signing_key, credential_id) = es256_test_credential_state(0);
        let start = backend
            .start_authentication(&credential_state)
            .expect("authentication challenge starts");
        let response = signed_es256_assertion(
            start.challenge.as_bytes(),
            &signing_key,
            &credential_id,
            1,
            0x01 | 0x04,
            false,
        );
        let barrier = Arc::new(Barrier::new(2));

        let handles = (0..2)
            .map(|_| {
                let backend = Arc::clone(&backend);
                let barrier = Arc::clone(&barrier);
                let credential_state = credential_state.clone();
                let response = response.clone();
                let ceremony_id = start.ceremony_id;
                thread::spawn(move || {
                    barrier.wait();
                    backend.finish_authentication(ceremony_id, &credential_state, &response)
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
                .filter(|result| matches!(result, Err(BackendError::CeremonyNotFoundOrExpired)))
                .count(),
            1
        );
    }

    #[test]
    fn malformed_and_oversized_credential_envelopes_fail_closed() {
        assert!(matches!(
            PasskiBackend::decode_envelope(b"{"),
            Err(BackendError::CredentialStateInvalid)
        ));
        assert!(matches!(
            PasskiBackend::decode_envelope(&vec![0; MAX_CREDENTIAL_STATE_BYTES + 1]),
            Err(BackendError::CredentialStateInvalid)
        ));

        let mut unsupported_passkey = StoredPasskey::default();
        unsupported_passkey.credential_id = vec![0x23; 32];
        unsupported_passkey.algorithm = -8;
        let unsupported = CredentialEnvelope {
            version: ENVELOPE_VERSION,
            user_handle: [0x42; 16],
            passkey: unsupported_passkey,
        };
        let unsupported =
            PasskiBackend::encode_envelope(&unsupported).expect("test envelope encodes");
        assert!(matches!(
            PasskiBackend::decode_envelope(&unsupported),
            Err(BackendError::CredentialStateInvalid)
        ));
    }
}
