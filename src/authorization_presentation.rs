//! Static, read-only HTML presentation for the canonical authorization document.
//!
//! This is a pure renderer foundation. It does not serve HTTP, approve,
//! authenticate, create challenges, issue grants, or perform side effects.
//! Document-controlled values are escaped into text and direction-isolated.

use crate::authorization_document::{
    AuthorizationDocument, AuthorizationPurpose, AuthorizedOperation, DocumentError, NetworkEgress,
    SecretVisibility, is_display_unsafe_format_character,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PresentationError {
    InvalidDocument(DocumentError),
    CanonicalSnapshotChanged,
}

/// Render the complete immutable scope as a standalone static HTML page.
pub(crate) fn render_authorization_document(
    document: &AuthorizationDocument,
) -> Result<String, PresentationError> {
    document
        .validate()
        .map_err(PresentationError::InvalidDocument)?;
    let canonical_before = document
        .canonical_bytes()
        .map_err(PresentationError::InvalidDocument)?;
    let digest_before = document
        .digest()
        .map_err(PresentationError::InvalidDocument)?;
    let digest_hex = document
        .digest_hex()
        .map_err(PresentationError::InvalidDocument)?;

    let mut html = String::with_capacity(16 * 1024);
    html.push_str(
        r#"<!doctype html>
<html lang="en" dir="ltr">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="referrer" content="no-referrer">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; img-src 'none'; font-src 'none'; connect-src 'none'; object-src 'none'; base-uri 'none'; form-action 'none'">
<title>Guardian authorization scope</title>
<style>
:root { color-scheme: light dark; font-family: system-ui, sans-serif; }
body { margin: 0; padding: 1.25rem; line-height: 1.5; }
main { margin-inline: auto; max-width: 76rem; }
header, section { margin-block: 1.5rem; }
h1, h2 { line-height: 1.2; }
h1 { font-size: clamp(1.7rem, 4vw, 2.4rem); }
h2 { font-size: 1.25rem; border-block-end: 1px solid #888; padding-block-end: .45rem; }
.notice { border: 2px solid currentColor; padding: .85rem; font-weight: 600; }
.field-list { margin: 0; }
.field { display: grid; grid-template-columns: minmax(12rem, 1fr) minmax(0, 2.2fr); gap: .35rem 1rem; padding: .55rem .25rem; border-block-end: 1px solid #888; }
dt { font-weight: 650; }
dd { margin: 0; min-width: 0; }
.value, .complete-list { white-space: pre-wrap; overflow-wrap: anywhere; }
.complete-list { margin: .35rem 0; padding-inline-start: 1.5rem; }
.complete-list li { padding-block: .12rem; }
bdi { unicode-bidi: isolate; }
.summary-value { font-size: 1.05rem; }
.muted { opacity: .82; }
@media (max-width: 46rem) {
  body { padding: .75rem; }
  .field { grid-template-columns: minmax(0, 1fr); gap: .15rem; }
}
</style>
</head>
<body>
<main>
<header>
<p class="muted">SYNTRA GUARDIAN · READ-ONLY SCOPE PREVIEW</p>
<h1>Authorization scope</h1>
<p class="notice">Review-only presentation. This page does not approve, authenticate, issue a grant, or authorize an operation.</p>
</header>
"#,
    );

    html.push_str("<section aria-labelledby=\"document-metadata\"><h2 id=\"document-metadata\">Document metadata</h2><dl class=\"field-list\">");
    append_field(&mut html, "Request ID", &document.request_id);
    append_field(&mut html, "Principal ID", &document.principal_id);
    append_field(&mut html, "Host ID", &document.host_id);
    append_field(
        &mut html,
        "Coordinator audience",
        &document.coordinator_audience,
    );
    append_field(&mut html, "Purpose", purpose_name(document.purpose));
    append_field(&mut html, "Task ID", &document.task_id);
    append_field(&mut html, "Subject ID", &document.subject_id);
    append_number_field(&mut html, "Schema version", 1_u16);
    append_number_field(&mut html, "Trust epoch", document.trust_epoch);
    append_number_field(
        &mut html,
        "Absolute expiry (UTC Unix milliseconds)",
        document.expires_at_utc_ms,
    );
    html.push_str("</dl></section>");

    html.push_str("<section aria-labelledby=\"task-summary\"><h2 id=\"task-summary\">Task summary · untrusted text</h2><p class=\"summary-value value\">");
    append_bdi(&mut html, &document.task_summary, "auto");
    html.push_str("</p></section>");

    html.push_str("<section aria-labelledby=\"repository-scope\"><h2 id=\"repository-scope\">Repository scope · untrusted repository data</h2><dl class=\"field-list\">");
    append_number_field(
        &mut html,
        "Base repository ID",
        document.base_repository.repository_id,
    );
    append_field(
        &mut html,
        "Base repository name",
        &document.base_repository.repository_name,
    );
    append_field(&mut html, "Base commit", &document.base_commit);
    append_field(&mut html, "Base ref", &document.base_ref);
    append_number_field(
        &mut html,
        "Candidate repository ID",
        document.candidate_repository.repository_id,
    );
    append_field(
        &mut html,
        "Candidate repository name",
        &document.candidate_repository.repository_name,
    );
    append_field(&mut html, "Candidate commit", &document.candidate_commit);
    append_field(&mut html, "Candidate ref", &document.candidate_ref);
    html.push_str("</dl></section>");

    html.push_str("<section aria-labelledby=\"operations\"><h2 id=\"operations\">Authorized operations</h2><ul class=\"complete-list\">");
    for operation in &document.operations {
        html.push_str("<li>");
        append_bdi(&mut html, operation_name(*operation), "auto");
        html.push_str("</li>");
    }
    html.push_str("</ul></section>");

    html.push_str("<section aria-labelledby=\"paths\"><h2 id=\"paths\">Exact allowed paths</h2>");
    if document.allowed_paths.is_empty() {
        html.push_str(
            "<p>No paths are authorized. An empty path set does not mean unrestricted access.</p>",
        );
    } else {
        html.push_str("<ul class=\"complete-list\">");
        for path in &document.allowed_paths {
            html.push_str("<li>");
            append_bdi(&mut html, path, "ltr");
            html.push_str("</li>");
        }
        html.push_str("</ul>");
    }
    html.push_str("</section>");

    html.push_str("<section aria-labelledby=\"budgets\"><h2 id=\"budgets\">Resource budgets · complete limits</h2><dl class=\"field-list\">");
    append_number_field(
        &mut html,
        "Aggregate operation limit",
        document.budgets.total_operations,
    );
    for (operation, limit) in &document.budgets.per_operation {
        let label = format!("{} per-operation limit", operation_name(*operation));
        append_number_field(&mut html, &label, *limit);
    }
    append_number_field(&mut html, "Input bytes", document.budgets.input_bytes);
    append_number_field(&mut html, "Output bytes", document.budgets.output_bytes);
    append_number_field(
        &mut html,
        "Execution units",
        document.budgets.execution_units,
    );
    append_number_field(&mut html, "Maximum retries", document.budgets.max_retries);
    append_number_field(
        &mut html,
        "Maximum patch bytes",
        document.budgets.max_patch_bytes,
    );
    html.push_str("</dl></section>");

    html.push_str("<section aria-labelledby=\"network\"><h2 id=\"network\">Network egress</h2>");
    match &document.network_egress {
        NetworkEgress::Denied => html.push_str("<p>Denied. No network egress is authorized.</p>"),
        NetworkEgress::AllowListed(hosts) => {
            html.push_str("<p>Allow-listed exact DNS names:</p><ul class=\"complete-list\">");
            for host in hosts {
                html.push_str("<li>");
                append_bdi(&mut html, host, "ltr");
                html.push_str("</li>");
            }
            html.push_str("</ul>");
        }
    }
    html.push_str("</section>");

    html.push_str("<section aria-labelledby=\"secret-policy\"><h2 id=\"secret-policy\">Secret visibility</h2><dl class=\"field-list\">");
    append_field(
        &mut html,
        "Maximum secret visibility",
        secret_visibility_name(document.secret_visibility),
    );
    html.push_str("</dl></section>");

    html.push_str("<section aria-labelledby=\"trusted-policy\"><h2 id=\"trusted-policy\">Trusted base-policy identity</h2><dl class=\"field-list\">");
    append_number_field(
        &mut html,
        "Policy repository ID",
        document.trusted_policy.repository_id,
    );
    append_field(
        &mut html,
        "Policy repository name",
        &document.trusted_policy.repository_name,
    );
    append_number_field(
        &mut html,
        "Policy schema version",
        document.trusted_policy.version,
    );
    append_field(
        &mut html,
        "Policy SHA-256",
        &hex_bytes(&document.trusted_policy.sha256),
    );
    html.push_str("</dl></section>");

    html.push_str("<section aria-labelledby=\"integrity\"><h2 id=\"integrity\">Canonical document digest</h2><dl class=\"field-list\">");
    append_number_field(&mut html, "Canonical schema version", 1_u16);
    append_field(&mut html, "Canonical SHA-256 digest", &digest_hex);
    html.push_str("</dl></section>");

    html.push_str(
        r#"<footer>
<p class="notice">This approval scope does not authorize merge, release, or deployment.</p>
<p class="muted">All fields are shown in full. Task and repository-controlled values are inert text and direction-isolated from trusted labels. The SHA-256 digest is a content identifier, not a signature or proof of document origin. No approval action is provided by this renderer.</p>
</footer>
</main>
</body>
</html>
"#,
    );

    let canonical_after = document
        .canonical_bytes()
        .map_err(PresentationError::InvalidDocument)?;
    let digest_after = document
        .digest()
        .map_err(PresentationError::InvalidDocument)?;
    if canonical_before != canonical_after || digest_before != digest_after {
        return Err(PresentationError::CanonicalSnapshotChanged);
    }
    Ok(html)
}

fn append_field(html: &mut String, label: &str, value: &str) {
    html.push_str("<div class=\"field\"><dt>");
    html.push_str(label);
    html.push_str("</dt><dd class=\"value\">");
    append_bdi(html, value, "auto");
    html.push_str("</dd></div>");
}

fn append_number_field<T: std::fmt::Display>(html: &mut String, label: &str, value: T) {
    append_field(html, label, &value.to_string());
}

fn append_bdi(html: &mut String, value: &str, direction: &str) {
    html.push_str("<bdi dir=\"");
    html.push_str(direction);
    html.push_str("\">");
    html.push_str(&escape_untrusted_text(value));
    html.push_str("</bdi>");
}

/// Escape HTML metacharacters and make layout-affecting format characters visible.
fn escape_untrusted_text(value: &str) -> String {
    let mut output = String::with_capacity(value.len());
    for character in value.chars() {
        if character.is_control() || is_display_unsafe_format_character(character) {
            output.push_str(&format!("⟪U+{:04X}⟫", character as u32));
            continue;
        }
        match character {
            '&' => output.push_str("&amp;"),
            '<' => output.push_str("&lt;"),
            '>' => output.push_str("&gt;"),
            '"' => output.push_str("&quot;"),
            '\'' => output.push_str("&#39;"),
            other => output.push(other),
        }
    }
    output
}

fn purpose_name(purpose: AuthorizationPurpose) -> &'static str {
    match purpose {
        AuthorizationPurpose::ReviewSimulation => "Review simulation",
        AuthorizationPurpose::EngineeringTask => "Engineering task",
    }
}

fn operation_name(operation: AuthorizedOperation) -> &'static str {
    match operation {
        AuthorizedOperation::InspectSnapshot => "Inspect snapshot",
        AuthorizedOperation::EvaluatePolicy => "Evaluate policy",
        AuthorizedOperation::RunVerificationSimulation => "Run verification simulation",
        AuthorizedOperation::PreparePatchSimulation => "Prepare patch simulation",
    }
}

fn secret_visibility_name(visibility: SecretVisibility) -> &'static str {
    match visibility {
        SecretVisibility::None => "None",
        SecretVisibility::MetadataOnly => "Metadata only",
    }
}

fn hex_bytes(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        output.push(char::from(HEX[(byte >> 4) as usize]));
        output.push(char::from(HEX[(byte & 0x0f) as usize]));
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::authorization_document::{
        AuthorizationBudgets, RepositoryIdentity, TrustedPolicyIdentity,
    };
    use std::collections::{BTreeMap, BTreeSet};

    fn fixture() -> AuthorizationDocument {
        AuthorizationDocument {
            request_id: "req-01".into(),
            principal_id: "maintainer-01".into(),
            host_id: "host-alice-key".into(),
            coordinator_audience: "guardian-host:host-alice-key:coordinator".into(),
            purpose: AuthorizationPurpose::EngineeringTask,
            task_id: "task-01".into(),
            task_summary: "Prepare a bounded engineering change".into(),
            subject_id: "syntra-guardian".into(),
            base_repository: RepositoryIdentity {
                repository_id: 123_456,
                repository_name: "gd2bk1ng/syntra_guardian".into(),
            },
            candidate_repository: RepositoryIdentity {
                repository_id: 654_321,
                repository_name: "gd2bk1ng/syntra_guardian-fork".into(),
            },
            base_commit: "0123456789abcdef0123456789abcdef01234567".into(),
            candidate_commit: "89abcdef0123456789abcdef0123456789abcdef".into(),
            base_ref: "refs/heads/main".into(),
            candidate_ref: "refs/heads/implementation/example".into(),
            operations: BTreeSet::from([
                AuthorizedOperation::InspectSnapshot,
                AuthorizedOperation::EvaluatePolicy,
            ]),
            allowed_paths: BTreeSet::from(["docs/PHASE_B.md".into(), "src/lib.rs".into()]),
            budgets: AuthorizationBudgets {
                total_operations: 5,
                per_operation: BTreeMap::from([
                    (AuthorizedOperation::InspectSnapshot, 3),
                    (AuthorizedOperation::EvaluatePolicy, 2),
                ]),
                input_bytes: 65_536,
                output_bytes: 32_768,
                execution_units: 10,
                max_retries: 2,
                max_patch_bytes: 16_384,
            },
            network_egress: NetworkEgress::AllowListed(BTreeSet::from([
                "api.github.com".into(),
                "github.com".into(),
            ])),
            secret_visibility: SecretVisibility::MetadataOnly,
            trusted_policy: TrustedPolicyIdentity {
                repository_id: 123_456,
                repository_name: "gd2bk1ng/syntra_guardian".into(),
                version: 1,
                sha256: [0x5a; 32],
            },
            expires_at_utc_ms: 1_800_000_000_000,
            trust_epoch: 7,
        }
    }

    #[test]
    fn renderer_displays_every_authority_field_and_preserves_snapshot() {
        let document = fixture();
        let before = document.canonical_bytes().unwrap();
        let digest = document.digest().unwrap();
        let html = render_authorization_document(&document).unwrap();

        for expected in [
            "req-01",
            "maintainer-01",
            "host-alice-key",
            "guardian-host:host-alice-key:coordinator",
            "Engineering task",
            "task-01",
            "Prepare a bounded engineering change",
            "syntra-guardian",
            "123456",
            "gd2bk1ng/syntra_guardian",
            "gd2bk1ng/syntra_guardian-fork",
            "0123456789abcdef0123456789abcdef01234567",
            "89abcdef0123456789abcdef0123456789abcdef",
            "refs/heads/main",
            "refs/heads/implementation/example",
            "Inspect snapshot",
            "Evaluate policy",
            "docs/PHASE_B.md",
            "src/lib.rs",
            "Aggregate operation limit",
            "Input bytes",
            "Output bytes",
            "Execution units",
            "Maximum retries",
            "Maximum patch bytes",
            "api.github.com",
            "github.com",
            "Metadata only",
            "Policy SHA-256",
            "Canonical schema version",
            "Canonical SHA-256 digest",
            "1800000000000",
        ] {
            assert!(
                html.contains(expected),
                "presentation is missing {expected}"
            );
        }

        assert!(html.contains("<bdi dir=\"auto\">"));
        assert!(html.contains("READ-ONLY SCOPE PREVIEW"));
        assert!(html.contains("Document metadata"));
        assert!(html.contains("Canonical document digest"));
        assert!(html.contains("not a signature or proof of document origin"));
        assert!(!html.contains("HOST-VERIFIED"));
        assert!(!html.contains("Host-verified"));
        assert!(html.contains("unicode-bidi: isolate"));
        assert!(html.contains("Trust epoch"));
        assert!(html.contains("This approval scope does not authorize merge"));
        assert!(!html.contains("<script"));
        assert!(!html.contains("<form"));
        assert!(!html.contains("<button"));
        assert!(!html.contains("<a "));
        assert!(!html.contains("src="));
        assert!(!html.contains("href="));
        assert!(!html.contains("line-clamp"));
        assert!(!html.contains("max-height"));
        assert!(!html.contains("overflow: hidden"));
        assert!(!html.contains("<details"));
        assert!(!html.contains("<summary"));
        assert_eq!(document.canonical_bytes().unwrap(), before);
        assert_eq!(document.digest().unwrap(), digest);
    }

    #[test]
    fn html_and_script_payloads_are_rendered_as_inert_text() {
        let mut document = fixture();
        document.task_summary =
            "<script>alert(1)</script><img src=x onerror=alert(1)> & \"quoted\"".into();

        let html = render_authorization_document(&document).unwrap();
        assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"));
        assert!(html.contains("&lt;img src=x onerror=alert(1)&gt;"));
        assert!(html.contains("&amp; &quot;quoted&quot;"));
        assert!(!html.contains("<script>"));
        assert!(!html.contains("<img"));
        assert!(!html.contains("<script"));
    }

    #[test]
    fn bidi_and_default_ignorable_controls_are_visible_or_rejected() {
        let control = char::from_u32(0x202E).unwrap();
        assert_eq!(
            escape_untrusted_text(&format!("left{control}right")),
            "left⟪U+202E⟫right"
        );

        let mut document = fixture();
        document.task_summary = format!("trusted{control}untrusted");
        assert_eq!(
            render_authorization_document(&document),
            Err(PresentationError::InvalidDocument(
                DocumentError::InvalidText
            ))
        );
    }

    #[test]
    fn non_default_ignorable_unicode_17_format_controls_are_visible() {
        for code_point in [
            0x0600, 0x0605, 0x06DD, 0x070F, 0x0890, 0x0891, 0x08E2, 0xFFF9, 0xFFFB, 0x110BD,
            0x110CD, 0x13430, 0x1343F,
        ] {
            let character = char::from_u32(code_point).expect("Unicode 17 format-control scalar");
            let rendered = escape_untrusted_text(&format!("left{character}right"));
            assert_eq!(
                rendered,
                format!("left⟪U+{code_point:04X}⟫right"),
                "format control U+{code_point:04X} must be visible in inert text"
            );
        }
    }

    #[test]
    fn maximum_length_summary_is_not_truncated_or_collapsed() {
        let mut document = fixture();
        document.task_summary = "x".repeat(4_096);
        let html = render_authorization_document(&document).unwrap();
        assert!(html.contains(&format!("<bdi dir=\"auto\">{}</bdi>", "x".repeat(4_096))));
        assert!(!html.contains("line-clamp"));
        assert!(!html.contains("max-height"));
        assert!(!html.contains("text-overflow"));
        assert!(!html.contains("overflow: hidden"));
        assert!(!html.contains("<details"));
    }

    #[test]
    fn empty_path_scope_is_explicitly_not_unrestricted() {
        let mut document = fixture();
        document.allowed_paths.clear();
        let html = render_authorization_document(&document).unwrap();
        assert!(html.contains("No paths are authorized."));
        assert!(html.contains("does not mean unrestricted access"));
    }
}
