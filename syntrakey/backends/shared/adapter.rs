//! Shared high-level WebAuthn adapter implementation.
//!
//! This file is compiled separately against the pinned 0.5.5 and 0.6.3
//! dependency graphs. The library-owned ceremony state remains typed and
//! process-local; it is never accepted from the browser.

use std::collections::{HashMap, hash_map::Entry};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde_json::Value;
use url::{Host, Url};
use uuid::Uuid;
use webauthn_rs::prelude::{
    CredentialID, Passkey, PasskeyAuthentication, PasskeyRegistration, PublicKeyCredential,
    RegisterPublicKeyCredential, Webauthn, WebauthnBuilder,
};

use syntrakey_webauthn_backend_api::{
    BackendError, CeremonyId, CeremonyStart, RegisteredCredential, RegistrationRequest,
    VerifiedAuthentication, WebauthnBackend,
};

const CEREMONY_TTL: Duration = Duration::from_secs(120);
const MAX_PENDING_CEREMONIES: usize = 1_024;
const MAX_RESPONSE_BYTES: usize = 1_048_576;
const MAX_CREDENTIAL_STATE_BYTES: usize = 65_536;
const MAX_CREDENTIAL_ID_BYTES: usize = 1_024;
const MAX_EXCLUDED_CREDENTIALS: usize = 64;
const MAX_NAME_BYTES: usize = 256;

enum PendingCeremony {
    Registration {
        state: PasskeyRegistration,
        expires_at: Instant,
    },
    Authentication {
        state: PasskeyAuthentication,
        credential_id: Vec<u8>,
        expires_at: Instant,
    },
}

/// A concrete WebAuthn relying-party adapter.
///
/// Library ceremony state is deliberately kept server-side in bounded process
/// memory. Production use requires an enforced single-process runtime, same-process
/// start/finish routing, and invalidation of all in-flight ceremonies on restart.
/// Multi-worker deployments require a shared protected state store. In either
/// mode, challenge consumption, revocation, counter updates, and grant issuance
/// must be coordinated atomically by Guardian.
pub struct Backend {
    webauthn: Webauthn,
    backend_id: &'static str,
    ceremonies: Mutex<HashMap<CeremonyId, PendingCeremony>>,
}

impl Backend {
    /// Construct an RP instance from explicitly configured RP ID and origin.
    pub fn new(rp_id: &str, rp_origin: &str) -> Result<Self, BackendError> {
        if rp_id.is_empty() || rp_id.len() > MAX_NAME_BYTES {
            return Err(BackendError::InvalidInput);
        }
        let origin = Url::parse(rp_origin).map_err(|_| BackendError::InvalidInput)?;
        let loopback_http = origin.scheme() == "http"
            && match origin.host() {
                Some(Host::Domain("localhost")) => true,
                Some(Host::Ipv4(address)) => address.is_loopback(),
                Some(Host::Ipv6(address)) => address.is_loopback(),
                _ => false,
            };
        let secure_origin = origin.scheme() == "https" || loopback_http;
        if !secure_origin
            || origin.path() != "/"
            || !origin.username().is_empty()
            || origin.password().is_some()
            || origin.query().is_some()
            || origin.fragment().is_some()
        {
            return Err(BackendError::InvalidInput);
        }
        let builder =
            WebauthnBuilder::new(rp_id, &origin).map_err(|_| BackendError::InvalidInput)?;
        let webauthn = builder.build().map_err(|_| BackendError::InvalidInput)?;

        Ok(Self {
            webauthn,
            backend_id: env!("CARGO_PKG_NAME"),
            ceremonies: Mutex::new(HashMap::new()),
        })
    }

    fn new_ceremony_id() -> CeremonyId {
        let mut bytes = [0_u8; 32];
        bytes[..16].copy_from_slice(Uuid::new_v4().as_bytes());
        bytes[16..].copy_from_slice(Uuid::new_v4().as_bytes());
        CeremonyId(bytes)
    }

    fn validate_text(value: &str) -> bool {
        !value.is_empty() && value.len() <= MAX_NAME_BYTES && !value.chars().any(char::is_control)
    }

    fn credential_id_bytes(credential_id: &CredentialID) -> Vec<u8> {
        <CredentialID as AsRef<[u8]>>::as_ref(credential_id).to_vec()
    }

    fn credential_id_matches(credential_id: &CredentialID, expected: &[u8]) -> bool {
        <CredentialID as AsRef<[u8]>>::as_ref(credential_id) == expected
    }

    fn extract_challenge(options_json: &[u8]) -> Result<[u8; 32], BackendError> {
        let value: Value =
            serde_json::from_slice(options_json).map_err(|_| BackendError::BackendUnavailable)?;
        let encoded = value
            .get("publicKey")
            .and_then(|public_key| public_key.get("challenge"))
            .and_then(Value::as_str)
            .ok_or(BackendError::BackendUnavailable)?;
        let decoded = URL_SAFE_NO_PAD
            .decode(encoded)
            .map_err(|_| BackendError::BackendUnavailable)?;
        decoded
            .try_into()
            .map_err(|_| BackendError::BackendUnavailable)
    }

    fn make_start(
        options_json: Vec<u8>,
        ceremony_id: CeremonyId,
    ) -> Result<CeremonyStart, BackendError> {
        if options_json.len() > MAX_RESPONSE_BYTES {
            return Err(BackendError::BackendUnavailable);
        }
        let challenge = Self::extract_challenge(&options_json)?;
        Ok(CeremonyStart {
            options_json,
            challenge,
            ceremony_id,
        })
    }

    fn insert_ceremony(
        &self,
        ceremony_id: CeremonyId,
        pending: PendingCeremony,
    ) -> Result<(), BackendError> {
        let mut ceremonies = self
            .ceremonies
            .lock()
            .map_err(|_| BackendError::BackendUnavailable)?;
        let now = Instant::now();
        ceremonies.retain(|_, item| match item {
            PendingCeremony::Registration { expires_at, .. }
            | PendingCeremony::Authentication { expires_at, .. } => *expires_at > now,
        });
        if ceremonies.len() >= MAX_PENDING_CEREMONIES {
            return Err(BackendError::CeremonyCapacityExceeded);
        }
        match ceremonies.entry(ceremony_id) {
            Entry::Vacant(entry) => {
                entry.insert(pending);
                Ok(())
            }
            Entry::Occupied(_) => Err(BackendError::CeremonyCapacityExceeded),
        }
    }
}

impl WebauthnBackend for Backend {
    fn backend_id(&self) -> &'static str {
        self.backend_id
    }

    fn start_registration(
        &self,
        request: RegistrationRequest<'_>,
    ) -> Result<CeremonyStart, BackendError> {
        if !Self::validate_text(request.user_name)
            || !Self::validate_text(request.user_display_name)
            || request.exclude_credential_ids.len() > MAX_EXCLUDED_CREDENTIALS
            || request
                .exclude_credential_ids
                .iter()
                .any(|id| id.is_empty() || id.len() > MAX_CREDENTIAL_ID_BYTES)
        {
            return Err(BackendError::InvalidInput);
        }

        let excluded: Vec<CredentialID> = request
            .exclude_credential_ids
            .iter()
            .map(|id| CredentialID::from(id.as_slice()))
            .collect();
        let exclude_credentials = if excluded.is_empty() {
            None
        } else {
            Some(excluded)
        };

        let user_id = Uuid::from_bytes(request.user_handle.0);
        let (options, state) = self
            .webauthn
            .start_passkey_registration(
                user_id,
                request.user_name,
                request.user_display_name,
                exclude_credentials,
            )
            .map_err(|_| BackendError::BackendUnavailable)?;

        let options_json =
            serde_json::to_vec(&options).map_err(|_| BackendError::BackendUnavailable)?;
        let ceremony_id = Self::new_ceremony_id();
        let start = Self::make_start(options_json, ceremony_id)?;
        self.insert_ceremony(
            ceremony_id,
            PendingCeremony::Registration {
                state,
                expires_at: Instant::now() + CEREMONY_TTL,
            },
        )?;
        Ok(start)
    }

    fn finish_registration(
        &self,
        ceremony_id: CeremonyId,
        response_json: &[u8],
    ) -> Result<RegisteredCredential, BackendError> {
        if response_json.is_empty() || response_json.len() > MAX_RESPONSE_BYTES {
            return Err(BackendError::InvalidInput);
        }
        let response: RegisterPublicKeyCredential =
            serde_json::from_slice(response_json).map_err(|_| BackendError::InvalidInput)?;

        let mut ceremonies = self
            .ceremonies
            .lock()
            .map_err(|_| BackendError::BackendUnavailable)?;
        let pending = ceremonies
            .get(&ceremony_id)
            .ok_or(BackendError::CeremonyNotFoundOrExpired)?;
        let (state, expires_at) = match pending {
            PendingCeremony::Registration { state, expires_at } => (state, expires_at),
            PendingCeremony::Authentication { .. } => {
                return Err(BackendError::VerificationFailed);
            }
        };
        if *expires_at <= Instant::now() {
            let _ = ceremonies.remove(&ceremony_id);
            return Err(BackendError::CeremonyNotFoundOrExpired);
        }

        // Keep the map lock through verification so concurrent finish calls
        // cannot both complete the same successful ceremony.
        let passkey = self
            .webauthn
            .finish_passkey_registration(&response, state)
            .map_err(|_| BackendError::VerificationFailed)?;
        let _ = ceremonies.remove(&ceremony_id);
        let credential_id = Self::credential_id_bytes(passkey.cred_id());
        if credential_id.is_empty() || credential_id.len() > MAX_CREDENTIAL_ID_BYTES {
            return Err(BackendError::VerificationFailed);
        }
        let credential_state =
            serde_json::to_vec(&passkey).map_err(|_| BackendError::BackendUnavailable)?;
        if credential_state.len() > MAX_CREDENTIAL_STATE_BYTES {
            return Err(BackendError::BackendUnavailable);
        }
        Ok(RegisteredCredential {
            credential_id,
            credential_state,
        })
    }

    fn start_authentication(&self, credential_state: &[u8]) -> Result<CeremonyStart, BackendError> {
        if credential_state.is_empty() || credential_state.len() > MAX_CREDENTIAL_STATE_BYTES {
            return Err(BackendError::InvalidInput);
        }
        let passkey: Passkey = serde_json::from_slice(credential_state)
            .map_err(|_| BackendError::CredentialStateInvalid)?;
        let credential_id = Self::credential_id_bytes(passkey.cred_id());
        if credential_id.is_empty() || credential_id.len() > MAX_CREDENTIAL_ID_BYTES {
            return Err(BackendError::CredentialStateInvalid);
        }

        let (options, state) = self
            .webauthn
            .start_passkey_authentication(std::slice::from_ref(&passkey))
            .map_err(|_| BackendError::BackendUnavailable)?;
        let options_json =
            serde_json::to_vec(&options).map_err(|_| BackendError::BackendUnavailable)?;
        let ceremony_id = Self::new_ceremony_id();
        let start = Self::make_start(options_json, ceremony_id)?;
        self.insert_ceremony(
            ceremony_id,
            PendingCeremony::Authentication {
                state,
                credential_id,
                expires_at: Instant::now() + CEREMONY_TTL,
            },
        )?;
        Ok(start)
    }

    fn finish_authentication(
        &self,
        ceremony_id: CeremonyId,
        credential_state: &[u8],
        response_json: &[u8],
    ) -> Result<VerifiedAuthentication, BackendError> {
        if credential_state.is_empty()
            || credential_state.len() > MAX_CREDENTIAL_STATE_BYTES
            || response_json.is_empty()
            || response_json.len() > MAX_RESPONSE_BYTES
        {
            return Err(BackendError::InvalidInput);
        }
        let mut passkey: Passkey = serde_json::from_slice(credential_state)
            .map_err(|_| BackendError::CredentialStateInvalid)?;
        let response: PublicKeyCredential =
            serde_json::from_slice(response_json).map_err(|_| BackendError::InvalidInput)?;

        let mut ceremonies = self
            .ceremonies
            .lock()
            .map_err(|_| BackendError::BackendUnavailable)?;
        let pending = ceremonies
            .get(&ceremony_id)
            .ok_or(BackendError::CeremonyNotFoundOrExpired)?;
        let (state, expected_credential_id, expires_at) = match pending {
            PendingCeremony::Authentication {
                state,
                credential_id,
                expires_at,
            } => (state, credential_id, expires_at),
            PendingCeremony::Registration { .. } => {
                return Err(BackendError::VerificationFailed);
            }
        };
        if *expires_at <= Instant::now() {
            let _ = ceremonies.remove(&ceremony_id);
            return Err(BackendError::CeremonyNotFoundOrExpired);
        }
        if !Self::credential_id_matches(passkey.cred_id(), expected_credential_id.as_slice()) {
            return Err(BackendError::CredentialStateInvalid);
        }

        // The state lock serializes successful completion of this ceremony.
        let result = self
            .webauthn
            .finish_passkey_authentication(&response, state)
            .map_err(|_| BackendError::VerificationFailed)?;
        if !Self::credential_id_matches(result.cred_id(), expected_credential_id.as_slice()) {
            return Err(BackendError::VerificationFailed);
        }

        // A cryptographically valid response consumes the ceremony even if
        // Guardian's mandatory UV policy rejects its result.
        let _ = ceremonies.remove(&ceremony_id);
        if !result.user_verified() {
            return Err(BackendError::VerificationFailed);
        }
        if passkey.update_credential(&result).is_none() {
            return Err(BackendError::CredentialStateInvalid);
        }
        let updated_credential_state =
            serde_json::to_vec(&passkey).map_err(|_| BackendError::BackendUnavailable)?;
        if updated_credential_state.len() > MAX_CREDENTIAL_STATE_BYTES {
            return Err(BackendError::BackendUnavailable);
        }

        Ok(VerifiedAuthentication {
            credential_id: Self::credential_id_bytes(result.cred_id()),
            updated_credential_state,
            user_verified: result.user_verified(),
            backup_eligible: result.backup_eligible(),
            backup_state: result.backup_state(),
            sign_count: result.counter(),
        })
    }

    fn cancel_ceremony(&self, ceremony_id: CeremonyId) -> Result<(), BackendError> {
        let _ = self
            .ceremonies
            .lock()
            .map_err(|_| BackendError::BackendUnavailable)?
            .remove(&ceremony_id);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use syntrakey_webauthn_backend_api::{RegistrationRequest, UserHandle};

    fn backend() -> Backend {
        Backend::new("localhost", "http://localhost:8765")
            .expect("valid localhost RP configuration")
    }

    #[test]
    fn registration_options_contain_the_exact_32_byte_challenge() {
        let backend = backend();
        let start = backend
            .start_registration(RegistrationRequest {
                user_handle: UserHandle([3; 16]),
                user_name: "syntra-test",
                user_display_name: "Syntra Test",
                exclude_credential_ids: &[],
            })
            .expect("registration ceremony starts");

        assert_eq!(start.challenge.len(), 32);
        let value: Value = serde_json::from_slice(&start.options_json).unwrap();
        let encoded = value["publicKey"]["challenge"].as_str().unwrap();
        assert_eq!(URL_SAFE_NO_PAD.decode(encoded).unwrap(), start.challenge);
        assert_ne!(start.ceremony_id, CeremonyId([0; 32]));
    }

    #[test]
    fn synthetic_authenticator_completes_registration_and_repeated_assertions() {
        use webauthn_authenticator_rs::prelude::{
            CreationChallengeResponse, RequestChallengeResponse, Url, WebauthnAuthenticator,
        };
        use webauthn_authenticator_rs::softpasskey::SoftPasskey;

        let backend = backend();
        // This test-only fixture signs realistic protocol messages and sets the
        // UV bit synthetically. It does not simulate genuine PIN/touch security.
        let mut authenticator = SoftPasskey::new(true);
        let origin = Url::parse("http://localhost:8765").unwrap();

        let registration_start = backend
            .start_registration(RegistrationRequest {
                user_handle: UserHandle([7; 16]),
                user_name: "syntra-protocol-test",
                user_display_name: "Syntra Protocol Test",
                exclude_credential_ids: &[],
            })
            .unwrap();
        let creation_options: CreationChallengeResponse =
            serde_json::from_slice(&registration_start.options_json).unwrap();
        let registration_response = authenticator
            .do_registration(origin.clone(), creation_options)
            .expect("software authenticator creates a signed registration response");
        let registration_json = serde_json::to_vec(&registration_response).unwrap();
        let registered = backend
            .finish_registration(registration_start.ceremony_id, &registration_json)
            .expect("RP verifies the signed registration response");

        let first_start = backend
            .start_authentication(&registered.credential_state)
            .expect("first authentication starts");
        let first_options: RequestChallengeResponse =
            serde_json::from_slice(&first_start.options_json).unwrap();
        let first_response = authenticator
            .do_authentication(origin.clone(), first_options)
            .expect("software authenticator creates a signed assertion");
        let first_json = serde_json::to_vec(&first_response).unwrap();
        let first_verified = backend
            .finish_authentication(
                first_start.ceremony_id,
                &registered.credential_state,
                &first_json,
            )
            .expect("RP verifies the first assertion");

        assert!(first_verified.user_verified);
        assert_eq!(first_verified.credential_id, registered.credential_id);
        assert!(first_verified.sign_count > 0);
        assert!(!first_verified.backup_eligible);
        assert!(!first_verified.backup_state);

        let second_start = backend
            .start_authentication(&first_verified.updated_credential_state)
            .expect("second authentication starts from updated credential state");
        let second_options: RequestChallengeResponse =
            serde_json::from_slice(&second_start.options_json).unwrap();
        let second_response = authenticator
            .do_authentication(origin, second_options)
            .expect("software authenticator creates a second signed assertion");
        let second_json = serde_json::to_vec(&second_response).unwrap();
        let second_verified = backend
            .finish_authentication(
                second_start.ceremony_id,
                &first_verified.updated_credential_state,
                &second_json,
            )
            .expect("RP verifies the second assertion");

        assert!(second_verified.user_verified);
        assert!(second_verified.sign_count > first_verified.sign_count);
    }

    #[test]
    fn cancel_discards_the_paired_server_side_registration_state() {
        let backend = backend();
        let start = backend
            .start_registration(RegistrationRequest {
                user_handle: UserHandle([4; 16]),
                user_name: "syntra-test",
                user_display_name: "Syntra Test",
                exclude_credential_ids: &[],
            })
            .expect("registration ceremony starts");

        backend.cancel_ceremony(start.ceremony_id).unwrap();
        let ceremonies = backend.ceremonies.lock().unwrap();
        assert!(!ceremonies.contains_key(&start.ceremony_id));
    }

    #[test]
    fn registration_rejects_control_characters_and_oversized_names() {
        let backend = backend();
        let control = backend.start_registration(RegistrationRequest {
            user_handle: UserHandle([5; 16]),
            user_name: "bad\nname",
            user_display_name: "Syntra Test",
            exclude_credential_ids: &[],
        });
        assert!(matches!(control, Err(BackendError::InvalidInput)));

        let long_name = "x".repeat(MAX_NAME_BYTES + 1);
        let oversized = backend.start_registration(RegistrationRequest {
            user_handle: UserHandle([6; 16]),
            user_name: &long_name,
            user_display_name: "Syntra Test",
            exclude_credential_ids: &[],
        });
        assert!(matches!(oversized, Err(BackendError::InvalidInput)));
    }

    #[test]
    fn rejects_insecure_remote_and_non_origin_urls() {
        assert!(Backend::new("example.com", "http://example.com").is_err());
        assert!(Backend::new("localhost", "http://localhost:8765/path").is_err());
        assert!(Backend::new("localhost", "http://localhost:8765").is_ok());
        assert!(Backend::new("example.com", "https://example.com").is_ok());
    }

    #[test]
    fn challenge_extraction_rejects_non_256_bit_values() {
        let options = br#"{"publicKey":{"challenge":"AQID"}} "#;
        assert_eq!(
            Backend::extract_challenge(options),
            Err(BackendError::BackendUnavailable)
        );
    }

    #[test]
    fn malformed_or_oversized_credential_state_fails_closed() {
        let backend = backend();
        assert!(matches!(
            backend.start_authentication(b"not-json"),
            Err(BackendError::CredentialStateInvalid)
        ));
        assert!(matches!(
            backend.start_authentication(&vec![0; MAX_CREDENTIAL_STATE_BYTES + 1]),
            Err(BackendError::InvalidInput)
        ));
    }
}
