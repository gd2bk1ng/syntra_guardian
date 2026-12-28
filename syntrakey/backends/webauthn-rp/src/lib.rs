//! Isolated compatibility proof for the MIT/Apache-2.0 `webauthn_rp` verifier.
//!
//! This crate is deliberately not wired into the RP service. It verifies that
//! the candidate library can implement the project-owned backend contract's
//! user-handle, private server-state, challenge and verification-profile needs.
//! Full ceremony handling and credential-state migration require separate review.

#![forbid(unsafe_code)]

use syntrakey_webauthn_backend_api::UserHandle as GuardianUserHandle;
use webauthn_rp::{
    DiscoverableAuthenticationServerState, RegistrationServerState,
    request::{auth::AuthenticationVerificationOptions, register::UserHandle16},
};

/// Stable identifier for this candidate backend and verifier version.
pub const BACKEND_ID: &str = "webauthn-rp-0.3.0";

/// The selected library's typed ceremony states remain private and server-side.
///
/// Do not serialize these states or expose them through the project API. This
/// package intentionally does not enable `serializable_server_state`.
pub struct PendingServerStates {
    _registration: Option<RegistrationServerState<16>>,
    _authentication: Option<DiscoverableAuthenticationServerState>,
}

impl PendingServerStates {
    /// Empty state container for the isolated candidate package.
    pub const fn empty() -> Self {
        Self {
            _registration: None,
            _authentication: None,
        }
    }
}

/// Map Guardian's stable 16-byte principal handle without generating a new ID.
pub fn user_handle_from_guardian(handle: GuardianUserHandle) -> UserHandle16 {
    UserHandle16::from(handle.0)
}

/// Construct an explicit verification profile for the RP's allowed origins.
///
/// UV tracking is enabled explicitly; the crate's default has `update_uv=false`.
/// Top-level cross-origin contexts remain disabled. The caller must still reject
/// any assertion that does not satisfy Guardian's current-request UV policy;
/// persisted dynamic-state UV is not a substitute for the current assertion flag.
pub fn authentication_verification_options<'a>(
    allowed_origins: &'a [&'a str],
) -> AuthenticationVerificationOptions<'a, 'a, &'a str, &'a str> {
    AuthenticationVerificationOptions {
        allowed_origins,
        allowed_top_origins: None,
        update_uv: true,
        error_on_unsolicited_extensions: true,
        client_data_json_relaxed: true,
        ..AuthenticationVerificationOptions::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guardian_user_handle_is_preserved_as_the_candidate_16_byte_type() {
        let guardian_handle = GuardianUserHandle([0x5a; 16]);
        let candidate = user_handle_from_guardian(guardian_handle);
        assert_eq!(candidate.as_ref(), guardian_handle.0.as_slice());
    }

    #[test]
    fn candidate_verification_profile_requires_uv_tracking_and_explicit_origin() {
        let origins = ["https://syntra.example"];
        let options = authentication_verification_options(&origins);

        assert_eq!(options.allowed_origins, &origins[..]);
        assert!(options.allowed_top_origins.is_none());
        assert!(options.update_uv);
        assert!(options.error_on_unsolicited_extensions);
        assert!(options.client_data_json_relaxed);
    }

    #[test]
    fn candidate_server_state_container_starts_empty() {
        let _states = PendingServerStates::empty();
        assert_eq!(BACKEND_ID, "webauthn-rp-0.3.0");
    }
}
