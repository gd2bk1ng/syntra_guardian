# SyntraKey WebAuthn challenge bytes contract

Status: **provider API contract implemented; coordinator binding remains pending**.

## Provider boundary

The backend-neutral API carries the exact raw WebAuthn challenge using `ChallengeBytes`:

- minimum: 16 bytes (128 bits);
- maximum: 64 bytes (local resource bound);
- exact bytes are decoded from the provider-generated browser options;
- no padding, truncation, normalization, re-generation, or digest substitution is allowed;
- the paired typed provider state remains private to the server-side adapter.

The 16-byte minimum follows the WebAuthn cryptographic-challenge guidance: challenges must be randomly generated in a trusted RP environment, the response value must match what was generated, and challenges should contain at least 16 bytes of entropy. A provider can therefore use 16, 32, or another value inside the local 16–64 byte bound. This avoids binding the internal API to one provider's raw challenge width.

## Durable binding

The durable-store schema continues to require a 32-byte `challenge_digest`. The future private RP-service coordinator must:

1. receive `ChallengeBytes` from the selected provider;
2. compute SHA-256 over the exact raw challenge bytes;
3. bind that 32-byte digest to the principal, credential, request, session, purpose, scope, trust epoch, and authorization-document digest;
4. retain the provider's typed server-side ceremony state and the exact raw challenge for verification;
5. on completion, let the provider verifier enforce exact raw challenge equality against its paired state and independently verify that any coordinator-side clientData challenge parsing maps to the same stored digest;
6. consume the ceremony and durable challenge exactly once, including when the cryptographic assertion is valid but Guardian policy later denies it.

The durable digest is a canonical binding value. It is not sent to the authenticator as a replacement challenge, and hashing does not increase the raw challenge's entropy.

## Tests

- API type accepts 16, 32, and 64 bytes and rejects 15 and 65.
- Each provider extracts the exact raw challenge from its serialized options and returns it without mutation.
- A provider contract test compares browser option bytes to the returned `ChallengeBytes`.
- Coordinator integration tests must prove that SHA-256 of the exact challenge bytes equals the durable `challenge_digest` and that changed, replayed, or substituted client challenge bytes fail closed.
- Existing and candidate providers must pass the same test matrix.

## Current implementation boundary

The `ChallengeBytes` type, shared adapter extraction and tests, and the isolated `webauthn_rp` probe are being verified in stacked draft PRs. The RP-service coordinator is not yet implemented. No production ingress, credential enrollment, grants, authorization or side-effect dispatch is enabled by this contract.
