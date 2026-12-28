# SyntraKey RustCrypto WebAuthn backend

Status: **current compile-time-selected backend**.

This provider crate implements the stable `syntrakey-webauthn-backend-api`
contract using the exact `webauthn-rs = 0.6.3` dependency.

## Provider boundary

- Concrete `webauthn_rs` types, credential state, and ceremony state are owned
  by `src/adapter.rs` in this crate.
- Only types from `syntrakey-webauthn-backend-api` cross the adapter boundary.
- The RP service selects this provider at compile time. Provider selection is
  not negotiated at runtime and is not an IPC or persistence format.
- The durable store, RP-service protocol, Guardian integration, and
  authorization policy must not import this crate's implementation types.

A different WebAuthn library must be implemented as a separate provider crate
against the same backend API and must pass the shared provider-conformance
checks. It must not require changes to durable-store schemas, the RP-service
wire contract, or authorization semantics.

## Operational limits

The adapter retains library-owned ceremony state in bounded process memory.
It is not restart- or multi-process-safe by itself. Production use remains
subject to the RP-service coordinator, durable transaction, anti-rollback,
native deployment, and independent security-review gates documented by
SyntraKey. This crate does not issue grants or authorize side effects.
