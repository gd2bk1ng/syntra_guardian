//! Backend-neutral contract shared by the isolated SyntraKey WebAuthn adapters.
//!
//! This crate intentionally contains no WebAuthn implementation or persistence.
//! Concrete adapter crates retain their version-specific typed ceremony state
//! server-side and implement this interface. The host must bind the exact
//! library-generated challenge to its authorization context before returning
//! options to a browser, then consume that binding only after verification.

/// Opaque identifier for a server-side WebAuthn ceremony.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CeremonyId(pub [u8; 32]);

/// Stable 16-byte user handle supplied by Guardian's identity mapping.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct UserHandle(pub [u8; 16]);

/// Minimum and maximum raw WebAuthn challenge sizes accepted by every backend.
pub const MIN_CHALLENGE_BYTES: usize = 16;
pub const MAX_CHALLENGE_BYTES: usize = 64;

/// Browser-facing options and the exact challenge extracted from those options.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CeremonyStart {
    /// Serialized creation/request options. Never accept this back as trusted state.
    pub options_json: Vec<u8>,
    /// Exact raw challenge bytes represented in options_json, decoded as base64url.
    /// Supported lengths are 16 through 64 bytes; libraries need not use the same
    /// challenge width. The host coordinator must hash these exact bytes before
    /// storing the fixed-width challenge digest in Guardian's durable transaction.
    pub challenge: Vec<u8>,
    /// Opaque handle for the paired typed library state retained server-side.
    pub ceremony_id: CeremonyId,
}

/// Input for starting a registration ceremony.
pub struct RegistrationRequest<'a> {
    pub user_handle: UserHandle,
    pub user_name: &'a str,
    pub user_display_name: &'a str,
    pub exclude_credential_ids: &'a [Vec<u8>],
}

/// Credential returned by a successfully verified registration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegisteredCredential {
    pub credential_id: Vec<u8>,
    /// Opaque serialized high-level library credential; server-side only.
    pub credential_state: Vec<u8>,
}

/// Read-only interface to a concrete adapter's opaque, successfully verified
/// authentication result. Implementations own their result type and must keep
/// its fields private, omit serde support, and expose no unchecked constructor.
/// The RP service must bind a concrete backend at compile time; this trait is
/// not an IPC format or a trust boundary against malicious linked code.
pub trait AuthenticationVerification {
    fn credential_id(&self) -> &[u8];
    fn updated_credential_state(&self) -> &[u8];
    fn user_verified(&self) -> bool;
    fn backup_eligible(&self) -> bool;
    fn backup_state(&self) -> bool;
    fn sign_count(&self) -> u32;
}

/// Fail-closed categories; adapters must not return raw client payloads or secrets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackendError {
    InvalidInput,
    CeremonyNotFoundOrExpired,
    CeremonyCapacityExceeded,
    VerificationFailed,
    CredentialStateInvalid,
    BackendUnavailable,
}

/// Shared interface. Each adapter keeps its concrete 0.5.5/0.6.3 ceremony
/// state private and server-side; client-supplied ceremony IDs are lookup keys
/// only and never substitute for the typed state created by the library.
pub trait WebauthnBackend: Send + Sync {
    /// Concrete adapter-owned proof type. Its constructor and fields remain
    /// private to the selected backend crate and it is never deserialized.
    type AuthenticationResult: AuthenticationVerification;

    /// Stable identifier for audit metadata.
    fn backend_id(&self) -> &'static str;

    /// Start registration with UV Required. The returned challenge must be
    /// extracted from the serialized browser options and match byte-for-byte.
    /// The host coordinator persists only a SHA-256 digest of these raw bytes;
    /// it must not assume every selected library uses a 32-byte challenge.
    fn start_registration(
        &self,
        request: RegistrationRequest<'_>,
    ) -> Result<CeremonyStart, BackendError>;

    /// Verify the browser response using the exact paired server-side state.
    fn finish_registration(
        &self,
        ceremony_id: CeremonyId,
        response_json: &[u8],
    ) -> Result<RegisteredCredential, BackendError>;

    /// Start authentication for one previously stored credential.
    fn start_authentication(&self, credential_state: &[u8]) -> Result<CeremonyStart, BackendError>;

    /// Verify the assertion and return an adapter-owned result for a
    /// cryptographically verified assertion. A result with user_verified=false
    /// is a verified assertion that fails Guardian's UV policy, not a successful
    /// authorization; the coordinator must deny it and may record a one-shot
    /// denial. Invalid signatures and malformed assertions return an error.
    /// Credential counter updates must be committed atomically with challenge
    /// consumption and revocation checks.
    fn finish_authentication(
        &self,
        ceremony_id: CeremonyId,
        credential_state: &[u8],
        response_json: &[u8],
    ) -> Result<Self::AuthenticationResult, BackendError>;

    /// Explicitly discard an abandoned ceremony. Unknown handles are harmless.
    fn cancel_ceremony(&self, ceremony_id: CeremonyId) -> Result<(), BackendError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ceremony_ids_are_opaque_and_equality_comparable() {
        let first = CeremonyId([7; 32]);
        let same = CeremonyId([7; 32]);
        let other = CeremonyId([8; 32]);
        assert_eq!(first, same);
        assert_ne!(first, other);
    }

    #[test]
    fn backend_errors_are_safe_categories() {
        assert_ne!(
            BackendError::VerificationFailed,
            BackendError::BackendUnavailable
        );
    }
}
