//! Reusable, provider-neutral checks for SyntraKey WebAuthn adapters.
//!
//! This crate deliberately depends only on the backend contract, not on a
//! concrete WebAuthn implementation. Provider crates should call these helpers
//! from their own tests so every implementation is checked against the same
//! observable contract.

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde_json::Value;
use syntrakey_webauthn_backend_api::{
    BackendError, CeremonyStart, RegistrationRequest, UserHandle, WebauthnBackend,
};

/// A stable, non-secret explanation of a provider contract violation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContractViolation {
    ChallengeLengthOutOfBounds,
    OptionsJsonInvalid,
    ChallengeMissing,
    ChallengeEncodingInvalid,
    ChallengeMismatch,
    EmptyCeremonyId,
}

/// Check that the browser options carry the exact raw challenge returned by
/// the backend API. No normalization, re-encoding, or digest substitution is
/// accepted at this boundary.
pub fn check_ceremony_start(start: &CeremonyStart) -> Result<(), ContractViolation> {
    let challenge = start.challenge.as_bytes();
    if !(16..=64).contains(&challenge.len()) {
        return Err(ContractViolation::ChallengeLengthOutOfBounds);
    }
    if start.ceremony_id.0.iter().all(|byte| *byte == 0) {
        return Err(ContractViolation::EmptyCeremonyId);
    }

    let options: Value = serde_json::from_slice(&start.options_json)
        .map_err(|_| ContractViolation::OptionsJsonInvalid)?;
    let encoded = options
        .get("publicKey")
        .and_then(|public_key| public_key.get("challenge"))
        .and_then(Value::as_str)
        .ok_or(ContractViolation::ChallengeMissing)?;
    let decoded = URL_SAFE_NO_PAD
        .decode(encoded)
        .map_err(|_| ContractViolation::ChallengeEncodingInvalid)?;

    if decoded.as_slice() != challenge {
        return Err(ContractViolation::ChallengeMismatch);
    }
    Ok(())
}

/// Start a registration ceremony and verify its public challenge contract.
pub fn start_registration_checked<B: WebauthnBackend>(
    backend: &B,
    request: RegistrationRequest<'_>,
) -> Result<CeremonyStart, RegistrationContractError> {
    let start = backend
        .start_registration(request)
        .map_err(RegistrationContractError::Backend)?;
    if let Err(violation) = check_ceremony_start(&start) {
        let _ = backend.cancel_ceremony(start.ceremony_id);
        return Err(RegistrationContractError::Contract(violation));
    }
    Ok(start)
}

/// Verify that cancelling an abandoned ceremony is safe to repeat.
pub fn check_cancel_is_idempotent<B: WebauthnBackend>(
    backend: &B,
    ceremony: &CeremonyStart,
) -> Result<(), BackendError> {
    backend.cancel_ceremony(ceremony.ceremony_id)?;
    backend.cancel_ceremony(ceremony.ceremony_id)
}

/// Verify malformed registration JSON is rejected as untrusted input.
///
/// The helper always cancels the pending ceremony after the assertion so a
/// failed conformance test does not leave test state behind.
pub fn check_malformed_registration_rejected<B: WebauthnBackend>(
    backend: &B,
    ceremony: &CeremonyStart,
) -> Result<(), BackendError> {
    let result = backend.finish_registration(ceremony.ceremony_id, b"{");
    let cleanup = backend.cancel_ceremony(ceremony.ceremony_id);
    cleanup?;
    match result {
        Err(BackendError::InvalidInput) => Ok(()),
        Err(other) => Err(other),
        Ok(_) => Err(BackendError::VerificationFailed),
    }
}


/// Exercise independent registration starts from synchronized concurrent callers.
///
/// The worker count is deliberately bounded so this reusable check cannot turn
/// into an unbounded resource test on low-memory hosts. Every successful start
/// is checked for exact challenge mapping and unique ceremony/challenge values;
/// all created ceremonies are cancelled before returning.
pub fn check_concurrent_registration_isolation<B: WebauthnBackend>(
    backend: &B,
    workers: usize,
) -> Result<(), BackendError> {
    if !(2..=64).contains(&workers) {
        return Err(BackendError::InvalidInput);
    }

    let results = std::thread::scope(|scope| {
        let barrier = std::sync::Arc::new(std::sync::Barrier::new(workers));
        let handles = (0..workers)
            .map(|index| {
                let barrier = std::sync::Arc::clone(&barrier);
                scope.spawn(move || {
                    let user_name = format!("syntrakey-concurrency-{index}");
                    barrier.wait();
                    backend.start_registration(RegistrationRequest {
                        user_handle: UserHandle([index as u8; 16]),
                        user_name: &user_name,
                        user_display_name: &user_name,
                        exclude_credential_ids: &[],
                    })
                })
            })
            .collect::<Vec<_>>();
        handles
            .into_iter()
            .map(|handle| handle.join())
            .collect::<Vec<_>>()
    });

    let mut ceremonies = Vec::with_capacity(workers);
    let mut valid = true;
    for result in results {
        match result {
            Ok(Ok(start)) => ceremonies.push(start),
            Ok(Err(_)) | Err(_) => valid = false,
        }
    }

    let mut ceremony_ids = std::collections::HashSet::with_capacity(ceremonies.len());
    let mut challenges = std::collections::HashSet::with_capacity(ceremonies.len());
    for ceremony in &ceremonies {
        if check_ceremony_start(ceremony).is_err()
            || !ceremony_ids.insert(ceremony.ceremony_id)
            || !challenges.insert(ceremony.challenge.as_bytes().to_vec())
        {
            valid = false;
        }
    }

    let mut cleanup_ok = true;
    for ceremony in &ceremonies {
        if backend.cancel_ceremony(ceremony.ceremony_id).is_err() {
            cleanup_ok = false;
        }
    }

    if !valid || ceremonies.len() != workers || !cleanup_ok {
        return Err(BackendError::BackendUnavailable);
    }
    Ok(())
}

/// Error from starting and checking a registration ceremony.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegistrationContractError {
    Backend(BackendError),
    Contract(ContractViolation),
}

#[cfg(test)]
mod tests {
    use super::*;
    use syntrakey_webauthn_backend_api::{CeremonyId, ChallengeBytes};

    fn start(challenge: Vec<u8>, encoded: &str) -> CeremonyStart {
        CeremonyStart {
            options_json: format!(r#"{{"publicKey":{{"challenge":"{encoded}"}}}}"#).into_bytes(),
            challenge: ChallengeBytes::new(challenge).unwrap(),
            ceremony_id: CeremonyId([0x5a; 32]),
        }
    }

    #[test]
    fn exact_challenge_is_preserved_at_web_authn_boundary() {
        for length in [16, 32, 64] {
            let raw = vec![0x63; length];
            let encoded = URL_SAFE_NO_PAD.encode(&raw);
            assert_eq!(check_ceremony_start(&start(raw, &encoded)), Ok(()));
        }
    }

    #[test]
    fn challenge_mismatch_is_rejected() {
        let raw = vec![0x11; 32];
        let encoded = URL_SAFE_NO_PAD.encode(vec![0x22; 32]);
        assert_eq!(
            check_ceremony_start(&start(raw, &encoded)),
            Err(ContractViolation::ChallengeMismatch)
        );
    }

    #[test]
    fn malformed_options_and_missing_challenge_are_rejected() {
        let raw = vec![0x11; 32];
        let mut malformed = start(raw.clone(), &URL_SAFE_NO_PAD.encode(&raw));
        malformed.options_json = b"{".to_vec();
        assert_eq!(
            check_ceremony_start(&malformed),
            Err(ContractViolation::OptionsJsonInvalid)
        );

        let mut missing = start(raw.clone(), &URL_SAFE_NO_PAD.encode(&raw));
        missing.options_json = br#"{"publicKey":{}}"#.to_vec();
        assert_eq!(
            check_ceremony_start(&missing),
            Err(ContractViolation::ChallengeMissing)
        );
    }

    #[test]
    fn zero_ceremony_identifier_is_rejected() {
        let raw = vec![0x11; 32];
        let encoded = URL_SAFE_NO_PAD.encode(&raw);
        let mut value = start(raw, &encoded);
        value.ceremony_id = CeremonyId([0; 32]);
        assert_eq!(
            check_ceremony_start(&value),
            Err(ContractViolation::EmptyCeremonyId)
        );
    }
}
