//! Rust 1.88 / OpenSSL 3 WebAuthn adapter using the pinned 0.5.5 verifier.
pub use syntrakey_webauthn_backend_api as api;

#[path = "../../shared/adapter.rs"]
mod adapter;

pub use adapter::{Backend, VerifiedAuthentication};

/// Backend selected for the Rust 1.88 compatibility line.
pub const BACKEND_ID: &str = "openssl3";

#[cfg(test)]
mod tests {
    use super::*;
    use api::WebauthnBackend;

    #[test]
    fn identifies_the_legacy_compatibility_backend() {
        assert_eq!(BACKEND_ID, "openssl3");
        assert_eq!(
            Backend::new("localhost", "http://localhost:8765")
                .unwrap()
                .backend_id(),
            "syntrakey-webauthn-backend-openssl3"
        );
    }
}
