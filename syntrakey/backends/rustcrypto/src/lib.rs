//! Rust 1.89+ RustCrypto WebAuthn adapter using the pinned 0.6.3 verifier.
pub use syntrakey_webauthn_backend_api as api;

#[path = "../../shared/adapter.rs"]
mod adapter;

pub use adapter::{Backend, VerifiedAuthentication};

/// Backend selected for the Rust 1.89+ compatibility line.
pub const BACKEND_ID: &str = "rustcrypto";

#[cfg(test)]
mod tests {
    use super::*;
    use api::WebauthnBackend;

    #[test]
    fn identifies_the_modern_compatibility_backend() {
        assert_eq!(BACKEND_ID, "rustcrypto");
        assert_eq!(
            Backend::new("localhost", "http://localhost:8765")
                .unwrap()
                .backend_id(),
            "syntrakey-webauthn-backend-rustcrypto"
        );
    }
}
