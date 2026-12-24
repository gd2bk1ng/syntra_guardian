# Phase B B8: Isolated ASCII Approval Preview

**Status:** Draft implementation; not an approval surface  
**Parent:** PR #41 at exact head e48154407e5ad8321ae326c197203714f3a5ad6c  
**Module:** src/approval_presentation.rs  
**Boundary:** Private, pure-data preview; no approval, credential, persistence, or operation authority

## Purpose

The canonical authorization document is security-sensitive structured data. A future maintainer-facing surface must not let untrusted task text visually alter or impersonate trusted identity and scope labels.

This draft adds a deterministic plain-text preview that is ASCII-only. It is deliberately more conservative than rendering ordinary Unicode directly: every non-ASCII scalar becomes a visible code-point escape. Quotes and backslashes are escaped, and angle brackets and ampersands are escaped so the output cannot contain markup delimiters. Control characters are escaped, although the current canonical document validator rejects them before rendering.

The renderer reads the validated typed document directly. It does not parse display text, rebuild the authorization document, or alter canonical bytes.

## Presentation contract

The output uses a fixed host-owned sequence of sections:

1. An explicit preview-only/non-authorizing banner.
2. Host-generated request, principal, host, and coordinator identity.
3. Purpose, task ID, and the task summary, visibly labelled UNTRUSTED and ASCII-ESCAPED.
4. Separate trusted-base and candidate/review-subject repository IDs and exact names.
5. Complete base/candidate commit IDs and refs.
6. Every authorized operation.
7. The complete exact allowed-path set, with stable indices.
8. Aggregate and per-operation budgets, including input/output, execution, retry, and patch limits.
9. Network egress state and every exact DNS allowlist entry.
10. Secret visibility, trusted policy identity/version/digest, UTC expiry milliseconds, and trust epoch.
11. Schema version, canonical byte length, and the SHA-256 digest of the unchanged canonical document.
12. An explicit closing statement that no approval or authorization occurred.

Text values are quoted and escaped one Unicode scalar at a time. Wrapping occurs only between complete escaped scalars; values are never truncated. The output contains no non-ASCII code points, terminal escape sequences, HTML angle-bracket delimiters, or ampersands. The renderer does not use ANSI color, terminal hyperlinks, markup, or interactive controls.

The renderer fails closed when canonical validation or encoding fails. It does not provide a partial preview for an invalid document.

## Threat boundary and non-goals

- The preview is not an approval action, signature, challenge, authorization event, grant, or proof of user presence/verification.
- The renderer is not registered as a public crate API and is not wired into CLI, browser, desktop, approval, persistence, or operation paths.
- A preview does not establish that repository identities, principal, host, audience, expiry, or policy were authenticated by an external trusted adapter.
- The renderer does not close B0, authorize SyntraKey, or authorize production integration.
- A future graphical approval surface must still use text-only rendering (never HTML interpretation), explicit directional isolation at the UI boundary, a layout that separates untrusted summary from host-owned scope, and target-surface adversarial tests. It must fail closed if the complete scope cannot be displayed.
- No claim is made that ASCII output is a FIDO/WebAuthn ceremony, independent security review, accessibility review, or certification.

## Adversarial test coverage added

The module tests cover:
- stable ordering and presence of the major authority-bearing sections;
- ASCII-only output and absence of ANSI/terminal control sequences;
- rejected bidi override, bidi isolate, and zero-width input before rendering;
- visible escaping of multilingual text, emoji, and markup-like strings;
- quoted content that attempts to resemble another trusted field;
- full rendering of a maximum-sized task summary without truncation or splitting an escape token;
- preservation of canonical bytes and digest across rendering;
- fixed preview-only and non-authorizing banners.

Hosted exact-head CI, Rust 1.88 MSRV, CodeQL, license and advisory checks must pass before this draft is considered implementation-verified. Independent review must inspect both the renderer and its tests.

## B8 disposition

**B8 remains PARTIAL / OPEN.** This is an isolated textual preview, not an integrated trusted approval surface. Do not connect it to approval or authorization until the target presentation boundary and its adversarial tests are independently verified.
