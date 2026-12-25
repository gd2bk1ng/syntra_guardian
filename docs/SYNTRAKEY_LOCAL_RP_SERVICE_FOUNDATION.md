# SyntraKey / Guardian Local Relying-Party Service Foundation

**Status:** IN PROGRESS — isolated non-authorizing service foundation  
**Implementation branch:** `implementation/syntrakey-local-rp-service-foundation`  
**Parent:** Guardian PR #120 adapter head `d1f4012e5d93cdd1f3ad0aa73abd6863366c311a`  
**Scope:** Separate Linux service process, local Unix-domain IPC, peer-credential authorization, bounded protocol, and deployment hardening.  
**Explicit non-goals:** No approval UI, browser HTTP listener, WebAuthn ceremony ingress, credential enrollment, durable credential store, capability issuance, grant handles, repository side effects, or production authorization.

## 1. Correct protocol roles

SyntraKey is the FIDO2 / CTAP2 authenticator product. Guardian is the WebAuthn relying party (RP) and host authorization owner. The new process is therefore named the **Guardian local RP service**; it is not the SyntraKey authenticator engine.

The service is a separate executable and OS identity. It does not link into or modify the `guardian review` CLI execution path. The two pinned RP verifier adapters remain isolated by Rust toolchain:

- Rust 1.88.x: `webauthn-rs 0.5.5` / OpenSSL 3.
- Rust 1.89+: `webauthn-rs 0.6.3` / RustCrypto.

The service package is compiled through the same adapter-specific manifests, so the selected process contains one verifier dependency graph, not both.

## 2. Process and trust boundaries

The intended Linux deployment has three distinct non-root identities:

1. `syntra-guardian-auth`: service process; owns its runtime socket directory and all future protected state.
2. Agent UID: may request approval and query service status, but cannot complete approval.
3. Approval-client UID: separate trusted local presentation client; may query status and will later receive a narrowly scoped approval protocol.

Agent and approval-client UIDs must be distinct from one another and from the service UID. Root is not an allowed client identity. The two socket paths are separate:

- `/run/syntra-guardian-auth/agent.sock`
- `/run/syntra-guardian-auth/approval.sock`

Both use Unix-domain sockets only. The service does not create TCP/UDP listeners, enable CORS, accept cookies, or expose a browser endpoint. Every connection is checked using kernel-provided Unix peer credentials (UID) against the channel-specific allowlist. A socket pathname or group membership is not sufficient proof of client identity.

The runtime directory must be service-owned, non-symlinked, and not group/world writable. Socket files are mode `0660`; systemd's set-group-ID runtime directory makes them members of the configured IPC group. Peer UID checks remain mandatory after filesystem access succeeds.

## 3. Current wire protocol

The initial protocol is version 1, one request per connection, with a four-byte big-endian length prefix and a maximum 16 KiB JSON payload. Unknown fields and duplicate fields are rejected. Each accepted connection runs in a worker with a two-second read/write timeout. Worker budgets are independently bounded: eight agent workers and four approval-client workers. Saturating the agent budget cannot consume approval-client worker slots; connections beyond a channel's limit are dropped without spawning another thread. Requests have a fixed version, operation, and optional bounded agent correlation string. Correlation metadata is discarded; it is never a request ID, authorization key, idempotency key, or lookup authority.

Allowed operations today:

| Channel | Operation | Result |
|---|---|---|
| Agent | `status` | Service status, explicitly non-authorizing |
| Agent | `request_approval` | `approval_not_configured`; no state or authority is created |
| Approval client | `status` | Service status, explicitly non-authorizing |
| Approval client | `confirm` or any other operation | `operation_not_supported` |

A mismatched peer UID receives `peer_denied`. Malformed or oversized messages fail closed. The service does not return raw request data or reflect correlation values.

## 4. Explicit authorization-disabled invariant

The process initializes the selected WebAuthn RP adapter with the fixed initial local RP identity (`localhost`) and origin (`http://localhost:8765`) but does not start a browser listener or invoke ceremony methods. Every response carries:

- `mode = non_authorizing`
- `authorization_enabled = false`

No wire operation can register a credential, verify an assertion, consume a challenge, create a grant, or return a capability handle.

This is intentional. The accepted Phase B design requires an approval client that displays the same immutable canonical authorization document, a non-ambient approval-session mechanism, exact origin/Host policy, and durable transaction storage. The existing design labels the HTTP session-token mechanism a candidate requiring focused security review. This implementation does not silently promote that candidate into a production endpoint.

## 5. Trusted configuration

The service reads only `/etc/syntra-guardian/rp-service.toml`. It requires:

- root-owned regular file;
- one hard link;
- no group/world write permission;
- no symlink at the final path;
- bounded size (4 KiB);
- strict TOML fields and version 1;
- two distinct non-root client UIDs, neither equal to the service UID.

The service uses `O_NOFOLLOW`, compares file identity before/after opening, and rejects untrusted configuration. The example file is not a production configuration until package installation replaces the example UIDs and installs it with the required ownership and mode.

## 6. systemd confinement

The supplied unit runs under the dedicated service identity, creates a private runtime directory, restricts address families to `AF_UNIX`, removes ambient capabilities, and applies filesystem, device, kernel, and process hardening. It is a packaging template; account/group creation, ownership, binary installation, and config provisioning must be implemented and tested by the Debian packaging slice before activation.

The unit does not grant device access to `/dev/uhid` and does not implement the CTAP2 authenticator. SyntraKey authenticator transport remains a separate component and approval gate.

## 7. Verification plan and gates

Before any authorizing endpoint is enabled:

1. Complete filesystem-level verification of root-owned config loading in the packaged service environment. Current tests cover strict TOML parsing, duplicate/unknown config fields, UID separation, actual Unix peer credentials, socket mode, protected socket-parent rejection, independent bounded channel budgets, worker-slot release, message framing, size limits, duplicate-field rejection, and fail-closed status.
2. Add a local approval client and a reviewed non-ambient session design. No cookies, CORS, URL tokens, browser persistent storage, or ambient approval credentials.
3. Wire the canonical authorization document and ASCII-safe preview into a trusted presentation path; complete the B8 display-integrity adversarial tests.
4. Integrate the exact 32-byte library challenge with the host challenge binding and full principal/session/request/host/purpose/trust-epoch/document binding.
5. Integrate durable credential storage, revocation, challenge/event consumption, evidence, and grant issuance in one serialized SQLite transaction, using the existing Phase B store work only after its PR dependency chain is accepted.
6. Test process restart, concurrent processes, stale backup/anti-rollback, ambiguous commit, clock rollback, credential replacement, and all negative WebAuthn cases.
7. Run the real browser and physical YubiKey registration/assertion matrix on Debian 13. Existing hardware evidence was collected using a temporary Python RP on Linux Mint 22.3 and is not evidence for this Rust service.
8. Obtain independent security review before any production authorization is enabled.

## 8. Current checkpoint

- Service package and source are isolated from the Guardian reviewer binary.
- The process has separate agent and approval Unix sockets with kernel peer-credential checks and independently bounded worker pools (8 agent / 4 approval connections).
- The service has no network listener and cannot authorize or issue grants.
- The systemd unit and strict root-owned configuration contract are templates, not installed deployment evidence.
- **VERIFIED on service head `93912cd00824c157be55dec8eaa563127a8627d9`:** both backend toolchains pass formatting, check, tests, and Clippy. Each backend reports 7 adapter tests and 13 service tests passing.
- **VERIFIED on the same head:** Guardian CI, Rust 1.88 MSRV, third-party license policy, CodeQL Actions, and aggregate CodeQL passed. Rust CodeQL analysis was still running at the time of this checkpoint.
- Separate backend lockfiles are committed. The temporary lockfile-bootstrap workflow was removed after successful verification.
- Root-owned on-disk configuration acceptance and Debian packaging/systemd deployment remain unverified; this branch contains templates, not an installed service.

No production security claim is made by this foundation.
