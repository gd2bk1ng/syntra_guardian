# Phase B Slice A: Canonical Authorization Document

**Status:** Slice A implementation proposal; isolated data model only
**Parent:** PR #40, `9fa16dcc6bf3835c99eda695664d7b571477b515`
**Implementation branch:** `implementation/phase-b-canonical-authorization-document`
**Schema:** Authorization document v1
**Assurance boundary:** Deterministic validation, encoding, digest, and state-transition vocabulary. Not an authenticator, approval service, grant issuer, durable store, or production security boundary.

## 1. Purpose and non-goals

The canonical document is the single immutable value that a future host approval surface presents and that later challenge, authorization-event, grant, and evidence records must bind to. The digest is computed from the complete typed document, never from a display string or a partial subset.

This slice intentionally does not:
- authenticate a maintainer or verify WebAuthn;
- create or consume challenges or authorization events;
- issue, persist, look up, or revoke grants;
- implement SQLite, IPC, an approval UI, or durable evidence;
- connect to filesystem, process, network, GitHub, model, or deployment adapters;
- expose a public library API or CLI flag.

The module is private to the crate and is not wired into an authorization or execution path. The existing test-only capability prototype remains unchanged.

## 2. Typed document v1

The private Rust model is `AuthorizationDocument` in `src/authorization_document.rs`. It contains:

| Field | Type / meaning | Validation and authority semantics |
|---|---|---|
| `request_id` | Host-generated request token | Stable for one frozen host task; agent input must never select it |
| `principal_id` | Host-configured maintainer principal token | Stable principal identifier, not a username or model claim |
| `host_id` | Host identity token | Binds approval to the intended host |
| `coordinator_audience` | Opaque coordinator audience token | Binds intended service; not parsed as a URI |
| `purpose` | Closed enum | `ReviewSimulation=1`, `EngineeringTask=2` |
| `task_id` | Host task token | Stable host-side task identity |
| task_summary | UTF-8 display text | Non-empty, at most 4 KiB; Unicode control characters, Unicode 17.0.0 Default_Ignorable_Code_Point, and additional U+FFF9–U+FFFB/U+13430–U+13440 format controls are rejected before encoding; accepted bytes remain exact and digest-bound |
| `subject_id` | Subject token | Identifies the work subject |
| `base_repository` | Numeric ID and exact `owner/repository` name | Non-zero ID; exact ASCII identity for the trusted base repository |
| `candidate_repository` | Numeric ID and exact `owner/repository` name | Non-zero ID; independently binds candidate source, including a fork |
| `base_commit`, `candidate_commit` | Commit identifiers | Exactly 40 or 64 lowercase hexadecimal characters |
| `base_ref`, `candidate_ref` | Full refs for the respective repositories | Each must begin `refs/heads/`; conservative ASCII Git-ref subset |
| `operations` | Non-empty ordered set of closed operation enum | Codes 1–4; no wildcard or unknown operation |
| `allowed_paths` | Ordered set of exact repository-relative paths | Empty means no path access; never means unrestricted |
| `budgets` | Integer-only resource ceilings | Aggregate/per-operation calls, input/output bytes, execution units, retries, patch bytes |
| `network_egress` | Closed enum | Denied, or exact lowercase DNS allowlist; no wildcard, port, or URL |
| `secret_visibility` | Closed enum | None=0, MetadataOnly=1; v1 cannot authorize secret values or explicit secret references |
| `trusted_policy` | Base-repository identity, non-zero schema version, raw 32-byte SHA-256 | Must match the base repository exactly |
| `expires_at_utc_ms` | Non-zero UTC Unix milliseconds | Durable wall-clock representation; never a process-monotonic timestamp |
| `trust_epoch` | Non-zero u64 | Binds authorization to the host trust generation |

All accepted strings are stored and encoded as exact UTF-8 bytes. No implicit Unicode normalization, case folding, trimming, or default substitution occurs. The task summary is included in the digest so the exact accepted untrusted summary shown to the maintainer cannot be silently replaced after approval. The summary validator rejects Unicode controls and the pinned Unicode 17.0.0 default-ignorable/format-control policy below; it does not rewrite accepted text. A future UI must still render the summary as inert text, never as markup, and must keep it visibly separate from host-verified identity/policy fields.

### 2.1 Identifiers and repository metadata

Identifier tokens are non-empty, at most 128 bytes, and limited to ASCII letters, digits, `-`, `_`, `.`, `:`, `/`, and `@`. Leading/trailing slash and repeated slash are rejected. The host is responsible for generating and authenticating host-only identifiers.

Each repository identity has a non-zero numeric ID and a name containing exactly two non-empty ASCII components separated by one slash. The base and candidate identities are independent; a fork candidate must not be mistaken for the base repository. Commit IDs are lowercase hexadecimal only; uppercase hex is rejected rather than normalized.

Branch refs use a deliberately conservative ASCII subset: full `refs/heads/` prefix, no empty components, `..`, `//`, `@{`, leading-dot components, trailing dot, `.lock` suffixes, or characters outside letters, digits, `-`, `_`, `.`, and `/`.

### 2.2 Path semantics

Paths are exact, case-sensitive, repository-relative POSIX-style strings, using the same restrictive lexical namespace as the Phase B capability-coordinator prototype. They must be ASCII and:
- are limited to 256 entries and 128 KiB of aggregate path bytes;
- cannot exceed 512 bytes per path, 32 components per path, or 128 bytes per component;
- cannot be absolute or contain empty, `.` or `..` components;
- cannot have components ending in dot/space, contain backslash, colon, control bytes, or Windows-invalid `<>:"|?*` characters;
- cannot contain a Windows device-name stem (`CON`, `PRN`, `AUX`, `NUL`, `CONIN$`, `CONOUT$`, `COM1`–`COM9`, or `LPT1`–`LPT9`), including when followed by an extension;
- cannot contain a `.git` component, in any ASCII case;
- cannot contain case-insensitive collisions at any component prefix (for example, `Src/lib.rs` and `src/tests.rs` are rejected together).

Interior spaces are allowed; trailing spaces are not. This intentionally rejects Unicode paths instead of choosing a Unicode normalization rule that could make visually similar path strings ambiguous. The empty set grants no path access. There is no wildcard syntax. These are lexical checks only; a future filesystem adapter still requires descriptor-relative path resolution and symlink/mount/race protections.

### 2.3 Budgets

Budgets use integers only. The per-operation map must contain exactly one entry for every authorized operation and no others. Its keys are enum values and therefore have a canonical order. The checked sum of per-operation limits cannot exceed `total_operations`. Operation counts, input/output bytes, execution units, retries, and patch bytes are aggregate ceilings across the whole grant. `max_patch_bytes` cannot exceed `output_bytes`. Arithmetic overflow is invalid input. Execution units are a host-accounted abstract counter, not a wall-clock guarantee; a future adapter must define and display its charging rule before production use. Schema v1 has no per-operation wall-clock or memory ceiling; the UTC expiry is an authorization deadline, not an execution timeout. Any future untrusted-code execution capability must add and enforce those limits before it is authorized.

### 2.4 Network and secret policy

Network egress is either denied or an allowlist of 1–256 exact DNS names for HTTPS over TCP port 443 only. Names must be lowercase ASCII DNS labels, with no wildcard, scheme, port, trailing dot, IPv4/IPv6 literal, or empty label. IPv4 literals are explicitly rejected by the validator; IPv6 literals cannot satisfy the DNS-label grammar. The schema does not itself enforce egress; a future adapter must enforce the same value at the actual network boundary.

Secret visibility is a closed enum and is digest-bound. `None` permits no secret metadata or values; `MetadataOnly` permits non-secret metadata but no secret values. Schema v1 cannot represent explicit secret-reference access because it carries no exact reference identifiers; that capability requires a future schema version that binds every reference. This is a declared maximum, not evidence that any secret-handling control is already implemented.

## 3. Canonical binary encoding

### 3.1 Primitive rules

- Integer byte order: unsigned big-endian.
- `u16`, `u32`, and `u64` have fixed widths.
- A length-prefixed byte string is `u32 byte_length || exact_bytes`.
- A TLV field is `u16 tag || u32 payload_length || payload`.
- Field tags occur exactly once, in ascending numeric order.
- No optional fields, unknown fields, duplicate fields, implicit defaults, floats, or alternate encodings exist in v1.
- Text is exact UTF-8. No normalization or case folding.
- Sets are encoded in their defined sorted order: enum numeric code for operations, bytewise UTF-8/ASCII order for paths and DNS names, and enum numeric code for budget-map keys.

### 3.2 Document envelope

The canonical byte sequence begins with:

```text
ASCII("SYNTRA-GUARDIAN-AUTHORIZATION-DOCUMENT") || 0x00 || u16_be(1)
```

It is followed by the 25 TLV fields below. Field 1 repeats the schema version as a two-byte payload, making the version explicit inside the typed field sequence as well as the domain envelope.

| Tag | Field | Payload |
|---:|---|---|
| 1 | schema version | u16 |
| 2–5 | request, principal, host, audience | exact UTF-8 bytes |
| 6 | purpose | u16 enum code |
| 7–9 | task ID, summary, subject | exact UTF-8 bytes |
| 10–11 | base repository ID/name | u64 ID, exact length-prefixed name |
| 12–13 | candidate repository ID/name | u64 ID, exact length-prefixed name |
| 14–17 | base commit, candidate commit, base ref, candidate ref | exact UTF-8 bytes |
| 18 | operations | u32 count, then sorted u16 enum codes |
| 19 | paths | u32 count, then sorted length-prefixed path bytes |
| 20 | budgets | u64 total; u32 map count; sorted repeated (u16 operation, u64 limit); u64 input bytes; u64 output bytes; u64 execution units; u32 retries; u64 patch bytes |
| 21 | network egress | byte 0 for denied; or byte 1, u32 count, then sorted length-prefixed DNS names |
| 22 | secret visibility | u16 enum code |
| 23 | trusted policy | u64 base repository ID; length-prefixed base repository name; u32 version; raw 32-byte SHA-256 |
| 24 | expiry | u64 UTC Unix milliseconds |
| 25 | trust epoch | u64 |

Every TLV payload length and collection count is checked for u32 conversion before encoding. The schema has explicit bounds on variable-size input collections and strings.

### 3.3 Digest

The document digest is:

```text
SHA-256(canonical_bytes_v1)
```

The domain separator is part of those bytes. The in-memory representation is exactly 32 raw bytes. Human-readable representation is exactly 64 lowercase hexadecimal characters. Hex is a display format only and must be decoded back to 32 bytes before cryptographic comparison.

The same raw digest must be bound unchanged by a future approval presentation, challenge, verified authorization event, grant, and grant-issued evidence. Those later components are not implemented in Slice A.

## 4. Approval presentation contract

A future trusted approval client must render directly from the validated typed document and display, without truncation or hidden security-relevant sections:
- request ID, task ID, purpose, task summary, principal, host, and coordinator audience;
- numeric base and candidate repository IDs and exact names;
- full base and candidate commit IDs, base ref, and candidate ref;
- every operation and every exact allowed path;
- every aggregate and per-operation budget, retry limit, and patch limit;
- network egress state and complete exact allowlist;
- secret-visibility class;
- trusted policy repository identity, version, and digest;
- expiry timestamp, trust epoch, schema version, and canonical document digest;
- an explicit statement that this authorization does not approve a merge, release, or deployment.

Untrusted summary/task text must be visibly distinguished from host-verified identity and policy metadata and rendered as inert text. If the complete scope cannot be displayed, approval must be blocked. The UI must not rebuild a new document from labels or formatted display text; the typed document and canonical bytes remain the source of truth.

**Display-integrity gate for task summary text (model-boundary mitigation, 2026-12-23):** validate_text() now rejects Unicode control characters, every code point in the Unicode 17.0.0 Default_Ignorable_Code_Point property, and two additional format-control ranges excluded from that property: U+FFF9–U+FFFB (interlinear annotation controls) and U+13430–U+13440 (Egyptian hieroglyph format controls). The pinned default-ignorable table is derived from the official [Unicode 17.0.0 DerivedCoreProperties.txt](https://www.unicode.org/Public/17.0.0/ucd/DerivedCoreProperties.txt) and is versioned in source. It includes bidi controls U+061C, U+200B–U+200F, U+202A–U+202E, and U+2060–U+206F, including U+202E and U+2066–U+2069, as well as variation selectors and other default-ignorable format characters.

The model rejects those values before canonical encoding/digesting; it does not escape or normalize them. Ordinary multilingual text and combining marks remain accepted. Tests cover U+202E, U+2066–U+2069, U+200B, and the start/middle/end of every pinned range, plus exact-byte retention and digest distinction for precomposed/decomposed Unicode. The policy is intentionally strict for this security-sensitive field: it also rejects U+200C/U+200D (ZWNJ/ZWJ) and variation selectors, so some script shaping and emoji presentation sequences are not accepted in task summaries. Do not loosen this policy without a Unicode-version review, adversarial tests, and independent security review.

**This is not full B8 closure.** The data model still does not render or sanitize text for a UI. Before any approval UI consumes this type, it must render the accepted summary as inert text, isolate its directionality, visually separate it from host-verified fields, and block approval if the entire scope cannot be displayed unambiguously. Presentation tests must prove that the summary cannot visually reorder trusted labels and that display escaping (if ever used) does not alter canonical bytes/digest. No approval UI or renderer is implemented in Slice A.

**B8 traceability and merge boundary:** This is the canonical-document handoff for B8 in PHASE_B_TECHNICAL_ACCEPTANCE_REGISTER.md (Unicode display spoofing). The follow-up PR #41 branch implements model-boundary rejection for the Unicode 17.0.0 default-ignorable property plus the two additional format-control ranges described above. This is a partial mitigation only. The Slice B approval design remains responsible for the actual host-owned presentation boundary; the corresponding design is tracked as docs/PHASE_B_SLICE_B_AUTHENTICATOR_APPROVAL_DESIGN.md in descendant PR #42. It must require inert-text rendering, bidi isolation, visual separation from trusted labels, and adversarial presentation tests. Until that renderer and tests are independently verified, B8 remains PARTIAL / OPEN and no approval UI may consume this type.

## 5. State-machine vocabulary

The module defines pure legal-transition predicates only. They do not store state or perform authentication, persistence, or authorization.

| Object | States | Legal transitions |
|---|---|---|
| Principal | Unenrolled, Active, Revoked | Unenrolled→Active; Active→Revoked |
| Credential | PendingRegistration, Active, Revoked | PendingRegistration→Active/Revoked; Active→Revoked |
| Challenge | Created, AssertionVerified, Consumed, Expired, Invalidated | Created→AssertionVerified/Expired/Invalidated; AssertionVerified→Consumed/Expired/Invalidated |
| Authorization event | Verified, Consumed | Verified→Consumed |
| Grant | Created, Active, Revoked, Expired | Created→Active/Revoked/Expired; Active→Revoked/Expired |
| Trust epoch | Non-zero u64 | Host recovery may advance exactly by one; zero and overflow are rejected |

Terminal states cannot be revived. In particular, a challenge cannot skip assertion verification and move directly to Consumed, a consumed event cannot become Verified again, and revoked/expired grants cannot return to Active. Challenge consumption and durable grant issuance remain a later transactional-storage concern.

## 6. Fixed schema-v1 test vector

The source tests use a fixed fixture with these key values:

- request `req-01`, principal `maintainer-01`, host `host-alice-key`;
- audience `guardian-host:host-alice-key:coordinator`;
- purpose `EngineeringTask`, task `task-01`, summary `Prepare a bounded engineering change`;
- base repository ID `123456`, repository `gd2bk1ng/syntra_guardian`;
- candidate repository ID `654321`, repository `gd2bk1ng/syntra_guardian-fork`;
- base `0123456789abcdef0123456789abcdef01234567`;
- candidate `89abcdef0123456789abcdef0123456789abcdef`;
- base ref `refs/heads/main`, candidate ref `refs/heads/implementation/example`;
- operations `InspectSnapshot` and `EvaluatePolicy`;
- paths `docs/PHASE_B.md` and `src/lib.rs`;
- total operations 5; per-operation limits 3 and 2; input 65,536; output 32,768; execution 10; retries 2; patch 16,384;
- network allowlist `api.github.com`, `github.com`; secret visibility `MetadataOnly`;
- base policy version 1, policy digest bytes `0x5a` repeated 32 times;
- expiry `1800000000000` UTC milliseconds; trust epoch 7.

Expected canonical byte length: **763 bytes**. Expected SHA-256:

```text
947bfb42f9c38d155287bd78866d0e65ac1bb12fd0940fe23f101406b19bba53
```

The test pins both byte length and digest. The canonical encoding algorithm and field table above make the vector independently reproducible. Any intentional schema change requires a new schema version and new test vectors; v1 bytes must not be silently reinterpreted.

## 7. Adversarial verification included

The module tests cover:
- deterministic canonical bytes and a fixed digest vector;
- digest changes for each top-level authority-bearing field and individual budget/policy/network subfields;
- order independence for paths, DNS allowlists, operations, and budget maps;
- rejection of traversal, repeated separators, backslashes, Unicode paths, invalid refs, uppercase commit IDs, and noncanonical DNS names;
- exact per-operation budget coverage, aggregate overcommit, arithmetic overflow, and patch/output inconsistency;
- trusted-policy repository mismatch;
- illegal state skips, replay, terminal-state revival, zero trust epoch, and epoch overflow.

The tests use no network, credentials, real repository operations, paid model APIs, or filesystem writes.

## 8. Traceability and remaining gates

| Contract | Implementation | Test evidence | Not yet proven |
|---|---|---|---|
| Complete immutable scope | `AuthorizationDocument` with separate base/candidate repository identities and refs | field mutation digest test | A host coordinator actually freezes the input |
| Deterministic versioned bytes | `canonical_bytes` | fixed vector and order tests | Cross-language implementation conformance |
| Domain-separated SHA-256 | `digest` | fixed digest vector | Challenge/authenticator integration |
| Strict canonical validation | `validate` and field validators | adversarial invalid-input tests | OS path or network adapter enforcement |
| Lifecycle vocabulary | state enums and transition predicates | transition tests | Durable state transitions and concurrency |
| Trust epoch progression | `next_trust_epoch` | zero/overflow tests | Anti-rollback storage or hardware anchor |

The next independent phase is Slice B (authenticator registration and approval ingress), which requires its own design and approval. Slice A does not authorize Slice B, SQLite, production integration, or any real side effect.

## 9. Assurance limitations

This code is a private, pure data model. It is not a production authorization control, a cryptographic approval ceremony, a durable audit system, an isolation boundary, a formal verification result, or SOC 2 certification. The digest proves only that two parties computed the same digest over the same canonical bytes; it does not prove who approved those bytes or whether a maintainer saw them.
