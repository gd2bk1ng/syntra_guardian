//! Compile-time compatibility probe for the Rust 1.89+ / RustCrypto verifier line.
//!
//! This crate is not yet the production SyntraKey verifier adapter.

pub use syntrakey_webauthn_backend_api as api;

/// Backend selected for the Rust 1.89+ compatibility line.
pub const BACKEND_ID: &str = "rustcrypto";

#[cfg(test)]
mod tests {
    #[test]
    fn identifies_the_modern_compatibility_backend() {
        assert_eq!(super::BACKEND_ID, "rustcrypto");
    }

    #[test]
    fn links_the_shared_backend_contract() {
        let id = super::api::CeremonyId([8; 32]);
        assert_eq!(id, super::api::CeremonyId([8; 32]));
    }
}
