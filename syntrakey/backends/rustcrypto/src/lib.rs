//! Compile-time compatibility probe for the Rust 1.89+ / RustCrypto verifier line.
//!
//! This crate is not yet the production SyntraKey verifier adapter.

/// Backend selected for the Rust 1.89+ compatibility line.
pub const BACKEND_ID: &str = "rustcrypto";

#[cfg(test)]
mod tests {
    #[test]
    fn identifies_the_modern_compatibility_backend() {
        assert_eq!(super::BACKEND_ID, "rustcrypto");
    }
}
