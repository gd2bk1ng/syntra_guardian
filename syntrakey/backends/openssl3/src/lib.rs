//! Compile-time compatibility probe for the Rust 1.88 / OpenSSL 3 verifier line.
//!
//! This crate is not yet the production SyntraKey verifier adapter.

/// Backend selected for the Rust 1.88 compatibility line.
pub const BACKEND_ID: &str = "openssl3";

#[cfg(test)]
mod tests {
    #[test]
    fn identifies_the_legacy_compatibility_backend() {
        assert_eq!(super::BACKEND_ID, "openssl3");
    }
}
