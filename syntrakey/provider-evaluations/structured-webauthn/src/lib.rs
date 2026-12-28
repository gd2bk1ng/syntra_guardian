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
        check_cancel_is_idempotent, check_concurrent_registration_isolation,
        check_malformed_registration_rejected, start_registration_checked,
    };

    fn backend() -> StructuredBackend {
        StructuredBackend::new("syntra.example", "https://syntra.example")
            .expect("valid RP configuration")
    }

    fn registration_request() -> RegistrationRequest<'static> {
        RegistrationRequest {
            user_handle: UserHandle([0x21; 16]),
            user_name: "syntra-evaluation",
            user_display_name: "Syntra Evaluation",
            exclude_credential_ids: &[],
        }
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
        let start = start_registration_checked(&backend, registration_request())
            .expect("registration challenge contract");
        let options: serde_json::Value =
            serde_json::from_slice(&start.options_json).expect("registration options JSON");
        let public_key = &options["publicKey"];
        let algorithms = public_key["pubKeyCredParams"]
            .as_array()
            .expect("public-key credential algorithm list");
        assert_eq!(algorithms.len(), 1);
        assert_eq!(algorithms[0]["alg"], -7);
        assert_eq!(
            public_key["authenticatorSelection"]["residentKey"],
            "required"
        );
        assert_eq!(
            public_key["authenticatorSelection"]["userVerification"],
            "required"
        );
        backend.cancel_ceremony(start.ceremony_id).expect("cleanup");
    }

    #[test]
    fn shared_conformance_checks_require_malformed_registration_rejection() {
        let backend = backend();
        let start = start_registration_checked(&backend, registration_request())
            .expect("registration challenge contract");
        check_malformed_registration_rejected(&backend, &start)
            .expect("malformed registration rejection");
    }

    #[test]
    fn shared_conformance_checks_idempotent_cancellation() {
        let backend = backend();
        let start = start_registration_checked(&backend, registration_request())
            .expect("registration challenge contract");
        check_cancel_is_idempotent(&backend, &start).expect("idempotent cancellation");
    }

    #[test]
    fn shared_conformance_checks_concurrent_ceremony_isolation() {
        let backend = backend();
        check_concurrent_registration_isolation(&backend, 32)
            .expect("32 synchronized registration ceremonies remain isolated");
    }

    #[test]
    fn wrong_ceremony_type_is_rejected() {
        let backend = backend();
        let start = backend
            .start_registration(registration_request())
            .expect("registration starts");
        assert!(matches!(
            backend.finish_authentication(start.ceremony_id, b"", b"{}"),
            Err(BackendError::InvalidInput)
        ));
    }
}
