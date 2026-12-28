# SyntraKey `webauthn_rp` adapter compatibility proof

Status: **isolated compile/test spike; not a complete WebAuthn adapter**

This package is an intentionally isolated proof that `webauthn_rp 0.3.0` can sit behind SyntraKey's project-owned backend API without changing Guardian's global Rust 1.88 MSRV.

## Verified in this slice

- Separate Cargo package, isolated workspace and pinned `webauthn_rp = 0.3.0` dependency.
- Rust 1.89 package target. The package does not raise Guardian's global MSRV.
- Guardian's existing 16-byte user handle maps directly to `webauthn_rp::request::register::UserHandle16`.
- Candidate registration and authentication server-state types are represented as private fields in a server-side state container.
- The candidate verification profile explicitly sets `update_uv = true`, an exact allowed-origin list, `allowed_top_origins = None`, strict unsolicited-extension handling and relaxed WebAuthn client JSON parsing. The upstream `custom` feature is also required to construct a user handle from Guardian's existing 16 bytes; it is not used to construct verified credentials or ceremony results.
- The crate does not enable `serializable_server_state`; ceremony server states remain process-local and typed.
- CI compiles and tests this package under Rust 1.89 and stable.

## Deliberate exclusions

This is not yet an implementation of the complete `WebauthnBackend` trait. It does not start or finish registration/authentication ceremonies, persist credentials, adapt the verifier's 16-byte challenge encoding, map BE/BS/counters into durable store records, handle challenge replay/expiry, or connect to RP-service ingress.

The `update_uv` option only enables the verifier to update its dynamic-state UV field. Because that field is persistent/sticky, Guardian must still enforce current-assertion UV explicitly in a later full adapter. The current package test verifies the option profile, not a signed assertion.

The package's credential serialization format is not committed and is not interchangeable with the existing `webauthn-rs` JSON credential state. Cross-backend migration or user re-enrollment must be separately designed and tested.

## Compatibility direction

- Keep Guardian core at Rust 1.88.
- Use the project-owned backend API as the stable boundary.
- Select `webauthn_rp` for compatible Rust builds only after the full adapter passes shared conformance tests, exact MSRV/stable CI, RustSec, license and independent review.
- Keep `structured-webauthn` as a separate future adapter target once its API, maturity and Rust 1.99+ toolchain requirement are suitable.
- Never silently change backend at runtime or fall back to an older implementation on a build error.

## Upstream references

- Package release, version, dependencies and license: https://docs.rs/crate/webauthn_rp/0.3.0
- `UserHandle16`: https://docs.rs/webauthn_rp/0.3.0/webauthn_rp/request/register/type.UserHandle16.html
- Typed server state and challenge pairing: https://docs.rs/webauthn_rp/0.3.0/webauthn_rp/struct.DiscoverableAuthenticationServerState.html
- Authentication verification options and UV/origin behavior: https://docs.rs/webauthn_rp/0.3.0/webauthn_rp/request/auth/struct.AuthenticationVerificationOptions.html
