# B8 static authorization-presentation renderer foundation

**Status:** Prototype foundation only — B8 remains **PARTIAL / OPEN**.

## Purpose and scope

This slice adds a crate-private, pure Rust renderer that projects the existing immutable Slice A authorization document into a standalone static HTML presentation. It is not an approval client, HTTP server, WebAuthn verifier, session store, authorization decision, or grant path. It has no buttons, forms, JavaScript, external links, remote assets, event handlers, network access, or side effects.

The renderer borrows the validated document, computes its canonical bytes and digest before rendering, emits a separate presentation representation, then recomputes both and rejects if the immutable snapshot changed. It never edits, normalizes, strips, rewrites, or replaces the canonical document.

## B8 rendering rules

- All document-controlled values are emitted only as text, escaped for HTML metacharacters and wrapped in direction-isolated bdi elements. Trusted labels are separate static markup.
- Unicode controls and the pinned Unicode 17 Default_Ignorable/extra-format ranges are rendered as visible U+ tokens by the defensive escape helper. The canonical document validator independently rejects the forbidden controls in task_summary, so the full renderer fails closed on a document containing them.
- The output includes every authority-bearing field: host/task identity, full repository identities, commits and refs, operations, exact paths, every aggregate and per-operation budget, complete egress policy, secret visibility, trusted policy identity/version/digest, schema version, expiry, trust epoch, and the full canonical digest.
- Empty path scope is explicitly shown as no path access, never as unrestricted.
- The page contains no truncation/clamping/collapse rules. Long text wraps; all list items and budgets are emitted.
- No user/repository-controlled value is placed in an HTML element name, attribute, CSS, URL, or script context.

## Verification added

Unit tests cover complete field presence and byte/digest preservation, HTML/script injection as inert text, visible escaping plus fail-closed canonical validation of U+202E, a maximum-length summary with no truncation/collapse CSS, and empty-path semantics.

## Remaining B8 acceptance gates

This module does **not** close B8. The following still require completion before any approval UI can consume the document or the service can become authorizing:

1. Package and serve this output through the selected host-installed client with immutable/update-integrity guarantees; set response headers for CSP (including frame-ancestors none), X-Content-Type-Options nosniff, no-store, no-referrer, and exact origin/host enforcement. The HTML meta CSP is defense-in-depth, not a substitute for response headers.
2. Establish the exact supported Debian 13 and Firefox/Chromium builds under B0.
3. Run browser-level DOM and visual-order tests in each supported browser for U+202E, U+2066–U+2069, U+200B, HTML/script strings, mixed RTL/LTR text next to trusted labels, extreme string lengths, every path/budget row, zoom/responsive layouts, and accessible keyboard/screen-reader order.
4. Prove with rendered browser output that trusted labels cannot be visually reordered/concealed and no field is clipped, hidden, collapsed-only, or truncated.
5. Compare canonical bytes and digest before and after the actual browser presentation boundary; verify they remain byte-identical.
6. Keep the UI disconnected from authentication/approval/verified-result creation until its presentation tests and the separate B0/service gates pass.

Until every gate passes, B8 stays **PARTIAL / OPEN**, PR #41 remains held, and no production authorization or approval UI integration is implied.
