//! Isolated compatibility evaluation for structured-webauthn 0.1.1.
//!
//! The candidate implements the backend-neutral contract in a private
//! evaluation module. It is not linked into the SyntraKey RP service and
//! cannot issue grants or authorize side effects.

pub mod backend;

pub use backend::{StructuredAuthenticationResult, StructuredBackend};

pub const CANDIDATE_CRATE: &str = "structured-webauthn";
pub const CANDIDATE_VERSION: &str = "0.1.1";
pub const CANDIDATE_MSRV: &str = "1.99";

#[cfg(test)]
mod tests {
    use super::*;
    use syntrakey_webauthn_backend_api::{
        BackendError, RegistrationRequest, UserHandle, WebauthnBackend,
    };
    use syntrakey_webauthn_provider_conformance::{
        check_cancellation_is_idempotent, check_malformed_registration_is_rejected,
        check_registration_challenge_contract,
    };

    fn backend() -> StructuredBackend {
        StructuredBackend::new("syntra.example", "https://syntra.example")
            .expect("valid RP configuration")
    }

    #[test]
    fn candidate_identity_and_msrv_are_explicit() {
        assert_eq!(CANDIDATE_CRATE, "structured-webauthn");
        assert_eq!(CANDIDATE_VERSION, "0.1.1");
        assert_eq!(CANDIDATE_MSRV, "1.99");
    }

    #[test]
    fn shared_conformance_checks_accept_registration_start() {
        let backend = backend();
        check_registration_challenge_contract(
            &backend,
            RegistrationRequest {
                user_handle: UserHandle([0x21; 16]),
                user_name: "syntra-evaluation",
                user_display_name: "Syntra Evaluation",
                exclude_credential_ids: &[],
            },
        )
        .expect("registration challenge contract");
    }

    #[test]
    fn shared_conformance_checks_require_malformed_registration_rejection() {
        let backend = backend();
        check_malformed_registration_is_rejected(
            &backend,
            RegistrationRequest {
                user_handle: UserHandle([0x22; 16]),
                user_name: "syntra-evaluation",
                user_display_name: "Syntra Evaluation",
                exclude_credential_ids: &[],
            },
        )
        .expect("malformed registration rejection");
    }

    #[test]
    fn shared_conformance_checks_idempotent_cancellation() {
        let backend = backend();
        check_cancellation_is_idempotent(
            &backend,
            RegistrationRequest {
                user_handle: UserHandle([0x23; 16]),
                user_name: "syntra-evaluation",
                user_display_name: "Syntra Evaluation",
                exclude_credential_ids: &[],
            },
        )
        .expect("idempotent cancellation");
    }

    #[test]
    fn wrong_ceremony_type_is_rejected() {
        let backend = backend();
        let start = backend
            .start_registration(RegistrationRequest {
                user_handle: UserHandle([0x24; 16]),
                user_name: "syntra-evaluation",
                user_display_name: "Syntra Evaluation",
                exclude_credential_ids: &[],
            })
            .expect("registration starts");
        assert!(matches!(
            backend.finish_authentication(start.ceremony_id, b"", b"{}"),
            Err(BackendError::InvalidInput)
        ));
    }
}
