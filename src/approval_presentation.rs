//! Conservative, non-authorizing presentation of a canonical authorization document.
//!
//! This renderer emits plain ASCII only. Non-ASCII Unicode scalars become
//! visible code-point escapes. Markup delimiters, quotes, backslashes, and
//! controls are escaped. Untrusted text therefore cannot introduce bidi
//! controls, markup, terminal control sequences, or extra physical lines.
//!
//! This is a preview renderer only. It is not connected to approval, challenge
//! consumption, credential verification, grant issuance, persistence, or an
//! operation adapter. A graphical approval surface needs separate review.

use crate::authorization_document::{
    AuthorizationDocument, AuthorizationPurpose, AuthorizedOperation, DocumentError, NetworkEgress,
    SecretVisibility,
};

const MAX_RENDER_LINE_COLUMNS: usize = 100;

/// Render every authority-bearing field in a fixed order without truncation.
///
/// The document is validated and canonicalized before any presentation is
/// produced. The returned preview is ASCII-only and includes the canonical
/// digest without changing the signed bytes.
pub(crate) fn render_ascii_preview(
    document: &AuthorizationDocument,
) -> Result<String, DocumentError> {
    let canonical_bytes = document.canonical_bytes()?;
    let digest = document.digest()?;

    let mut output = String::new();
    output.push_str("SYNTRA GUARDIAN - AUTHORIZATION REQUEST PREVIEW v1\n");
    output.push_str("STATUS: PREVIEW ONLY; THIS OUTPUT DOES NOT AUTHORIZE ANY ACTION\n");
    output.push_str("FORMAT: ASCII ONLY; NON-ASCII VALUES USE VISIBLE CODE-POINT ESCAPES\n");
    output.push_str("SCOPE: THIS DOES NOT APPROVE A MERGE, RELEASE, OR DEPLOYMENT\n\n");

    append_text_field(
        &mut output,
        "REQUEST ID [HOST-GENERATED]",
        &document.request_id,
    );
    append_text_field(
        &mut output,
        "PRINCIPAL ID [HOST-CONFIGURED]",
        &document.principal_id,
    );
    append_text_field(&mut output, "HOST ID [HOST-SCOPED]", &document.host_id);
    append_text_field(
        &mut output,
        "COORDINATOR AUDIENCE [HOST-SCOPED]",
        &document.coordinator_audience,
    );
    append_scalar_field(
        &mut output,
        "PURPOSE",
        match document.purpose {
            AuthorizationPurpose::ReviewSimulation => "REVIEW_SIMULATION",
            AuthorizationPurpose::EngineeringTask => "ENGINEERING_TASK",
        },
    );
    append_text_field(&mut output, "TASK ID [HOST-GENERATED]", &document.task_id);
    append_text_field(
        &mut output,
        "TASK SUMMARY [UNTRUSTED; ASCII-ESCAPED]",
        &document.task_summary,
    );
    append_text_field(
        &mut output,
        "SUBJECT ID [HOST-SCOPED]",
        &document.subject_id,
    );

    append_scalar_field(
        &mut output,
        "BASE REPOSITORY ID [TRUSTED BASE]",
        &document.base_repository.repository_id.to_string(),
    );
    append_text_field(
        &mut output,
        "BASE REPOSITORY NAME [TRUSTED BASE]",
        &document.base_repository.repository_name,
    );
    append_scalar_field(
        &mut output,
        "CANDIDATE REPOSITORY ID [REVIEW SUBJECT]",
        &document.candidate_repository.repository_id.to_string(),
    );
    append_text_field(
        &mut output,
        "CANDIDATE REPOSITORY NAME [REVIEW SUBJECT]",
        &document.candidate_repository.repository_name,
    );
    append_text_field(&mut output, "BASE COMMIT [EXACT]", &document.base_commit);
    append_text_field(
        &mut output,
        "CANDIDATE COMMIT [EXACT]",
        &document.candidate_commit,
    );
    append_text_field(&mut output, "BASE REF [EXACT]", &document.base_ref);
    append_text_field(
        &mut output,
        "CANDIDATE REF [EXACT]",
        &document.candidate_ref,
    );

    append_scalar_field(
        &mut output,
        "AUTHORIZED OPERATION COUNT",
        &document.operations.len().to_string(),
    );
    for operation in &document.operations {
        append_scalar_field(
            &mut output,
            "AUTHORIZED OPERATION",
            operation_name(*operation),
        );
    }

    append_scalar_field(
        &mut output,
        "ALLOWED PATH COUNT",
        &document.allowed_paths.len().to_string(),
    );
    for (index, path) in document.allowed_paths.iter().enumerate() {
        let label = format!("ALLOWED PATH [{index:04}] [EXACT]");
        append_text_field(&mut output, &label, path);
    }

    append_scalar_field(
        &mut output,
        "BUDGET TOTAL OPERATIONS",
        &document.budgets.total_operations.to_string(),
    );
    for (operation, limit) in &document.budgets.per_operation {
        let label = format!("BUDGET PER OPERATION [{}]", operation_name(*operation));
        append_scalar_field(&mut output, &label, &limit.to_string());
    }
    append_scalar_field(
        &mut output,
        "BUDGET INPUT BYTES",
        &document.budgets.input_bytes.to_string(),
    );
    append_scalar_field(
        &mut output,
        "BUDGET OUTPUT BYTES",
        &document.budgets.output_bytes.to_string(),
    );
    append_scalar_field(
        &mut output,
        "BUDGET EXECUTION UNITS",
        &document.budgets.execution_units.to_string(),
    );
    append_scalar_field(
        &mut output,
        "BUDGET MAX RETRIES",
        &document.budgets.max_retries.to_string(),
    );
    append_scalar_field(
        &mut output,
        "BUDGET MAX PATCH BYTES",
        &document.budgets.max_patch_bytes.to_string(),
    );

    match &document.network_egress {
        NetworkEgress::Denied => {
            append_scalar_field(&mut output, "NETWORK EGRESS", "DENIED");
            append_scalar_field(&mut output, "NETWORK ALLOWLIST COUNT", "0");
        }
        NetworkEgress::AllowListed(hosts) => {
            append_scalar_field(&mut output, "NETWORK EGRESS", "ALLOWLISTED HTTPS/TCP/443");
            append_scalar_field(
                &mut output,
                "NETWORK ALLOWLIST COUNT",
                &hosts.len().to_string(),
            );
            for (index, host) in hosts.iter().enumerate() {
                let label = format!("NETWORK ALLOWLIST [{index:04}] [EXACT DNS NAME]");
                append_text_field(&mut output, &label, host);
            }
        }
    }

    append_scalar_field(
        &mut output,
        "SECRET VISIBILITY",
        match document.secret_visibility {
            SecretVisibility::None => "NONE",
            SecretVisibility::MetadataOnly => "METADATA_ONLY",
        },
    );
    append_scalar_field(
        &mut output,
        "TRUSTED POLICY REPOSITORY ID",
        &document.trusted_policy.repository_id.to_string(),
    );
    append_text_field(
        &mut output,
        "TRUSTED POLICY REPOSITORY NAME",
        &document.trusted_policy.repository_name,
    );
    append_scalar_field(
        &mut output,
        "TRUSTED POLICY VERSION",
        &document.trusted_policy.version.to_string(),
    );
    append_scalar_field(
        &mut output,
        "TRUSTED POLICY SHA256",
        &hex_digest(&document.trusted_policy.sha256),
    );
    append_scalar_field(
        &mut output,
        "EXPIRY UTC UNIX MILLISECONDS",
        &document.expires_at_utc_ms.to_string(),
    );
    append_scalar_field(
        &mut output,
        "TRUST EPOCH",
        &document.trust_epoch.to_string(),
    );
    append_scalar_field(&mut output, "CANONICAL SCHEMA VERSION", "1");
    append_scalar_field(
        &mut output,
        "CANONICAL BYTE LENGTH",
        &canonical_bytes.len().to_string(),
    );
    append_scalar_field(
        &mut output,
        "CANONICAL DOCUMENT SHA256",
        &hex_digest(&digest),
    );
    output.push_str("\nEND OF PREVIEW - NO APPROVAL OR AUTHORIZATION WAS PERFORMED\n");

    debug_assert!(output.is_ascii());
    Ok(output)
}

fn operation_name(operation: AuthorizedOperation) -> &'static str {
    match operation {
        AuthorizedOperation::InspectSnapshot => "INSPECT_SNAPSHOT",
        AuthorizedOperation::EvaluatePolicy => "EVALUATE_POLICY",
        AuthorizedOperation::RunVerificationSimulation => "RUN_VERIFICATION_SIMULATION",
        AuthorizedOperation::PreparePatchSimulation => "PREPARE_PATCH_SIMULATION",
    }
}

fn append_scalar_field(output: &mut String, label: &str, value: &str) {
    output.push_str(label);
    output.push_str(": ");
    output.push_str(value);
    output.push('\n');
}

fn append_text_field(output: &mut String, label: &str, value: &str) {
    output.push_str(label);
    output.push_str(":\n  \"");
    let mut line_columns = 4usize;

    for character in value.chars() {
        let escaped = escape_scalar(character);
        if line_columns + escaped.len() + 1 > MAX_RENDER_LINE_COLUMNS {
            output.push_str("\n    ");
            line_columns = 4;
        }
        output.push_str(&escaped);
        line_columns += escaped.len();
    }

    if line_columns + 1 > MAX_RENDER_LINE_COLUMNS {
        output.push_str("\n    ");
    }
    output.push_str("\"\n");
}

fn escape_scalar(character: char) -> String {
    match character {
        '\\' => String::from("\\\\"),
        '"' => String::from("\\\""),
        '<' => String::from("\\u{3C}"),
        '>' => String::from("\\u{3E}"),
        '&' => String::from("\\u{26}"),
        ' '..='~' => character.to_string(),
        _ => format!("\\u{{{:X}}}", character as u32),
    }
}

fn hex_digest(digest: &[u8; 32]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut output = String::with_capacity(64);
    for byte in digest {
        output.push(char::from(HEX[(byte >> 4) as usize]));
        output.push(char::from(HEX[(byte & 0x0f) as usize]));
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::authorization_document::{
        AuthorizationBudgets, NetworkEgress, RepositoryIdentity, TrustedPolicyIdentity,
    };
    use std::collections::{BTreeMap, BTreeSet};

    fn fixture() -> AuthorizationDocument {
        let operations = BTreeSet::from([
            AuthorizedOperation::InspectSnapshot,
            AuthorizedOperation::EvaluatePolicy,
        ]);
        AuthorizationDocument {
            request_id: "request-01".into(),
            principal_id: "maintainer-01".into(),
            host_id: "host-local-01".into(),
            coordinator_audience: "guardian-host:local:coordinator".into(),
            purpose: AuthorizationPurpose::EngineeringTask,
            task_id: "task-01".into(),
            task_summary: "Review the candidate change".into(),
            subject_id: "subject-01".into(),
            base_repository: RepositoryIdentity {
                repository_id: 147_461_464,
                repository_name: "gd2bk1ng/syntra_guardian".into(),
            },
            candidate_repository: RepositoryIdentity {
                repository_id: 147_461_464,
                repository_name: "gd2bk1ng/syntra_guardian".into(),
            },
            base_commit: "0123456789abcdef0123456789abcdef01234567".into(),
            candidate_commit: "1123456789abcdef0123456789abcdef01234567".into(),
            base_ref: "refs/heads/main".into(),
            candidate_ref: "refs/heads/topic".into(),
            operations: operations.clone(),
            allowed_paths: BTreeSet::from(["docs/security.md".into(), "src/lib.rs".into()]),
            budgets: AuthorizationBudgets {
                total_operations: 7,
                per_operation: BTreeMap::from([
                    (AuthorizedOperation::InspectSnapshot, 3),
                    (AuthorizedOperation::EvaluatePolicy, 4),
                ]),
                input_bytes: 65_536,
                output_bytes: 32_768,
                execution_units: 10,
                max_retries: 2,
                max_patch_bytes: 16_384,
            },
            network_egress: NetworkEgress::AllowListed(BTreeSet::from([
                "api.github.com".into(),
                "raw.githubusercontent.com".into(),
            ])),
            secret_visibility: SecretVisibility::MetadataOnly,
            trusted_policy: TrustedPolicyIdentity {
                repository_id: 147_461_464,
                repository_name: "gd2bk1ng/syntra_guardian".into(),
                version: 1,
                sha256: [0x5b; 32],
            },
            expires_at_utc_ms: 1_800_000_000_000,
            trust_epoch: 7,
        }
    }

    #[test]
    fn preview_is_ascii_only_complete_and_non_authorizing() {
        let rendered = render_ascii_preview(&fixture()).expect("valid preview");
        assert!(rendered.is_ascii());
        assert!(rendered.contains("PREVIEW ONLY"));
        assert!(rendered.contains("DOES NOT APPROVE A MERGE, RELEASE, OR DEPLOYMENT"));
        assert!(rendered.contains("END OF PREVIEW - NO APPROVAL OR AUTHORIZATION WAS PERFORMED"));
        assert!(rendered.contains("REQUEST ID [HOST-GENERATED]"));
        assert!(rendered.contains("TASK SUMMARY [UNTRUSTED; ASCII-ESCAPED]"));
        assert!(rendered.contains("BASE REPOSITORY ID [TRUSTED BASE]"));
        assert!(rendered.contains("CANDIDATE REPOSITORY ID [REVIEW SUBJECT]"));
        assert!(rendered.contains("BASE COMMIT [EXACT]"));
        assert!(rendered.contains("CANDIDATE COMMIT [EXACT]"));
        assert!(rendered.contains("ALLOWED PATH [0000] [EXACT]"));
        assert!(rendered.contains("ALLOWED PATH [0001] [EXACT]"));
        assert!(rendered.contains("NETWORK ALLOWLIST [0000] [EXACT DNS NAME]"));
        assert!(rendered.contains("NETWORK ALLOWLIST [0001] [EXACT DNS NAME]"));
        assert!(rendered.contains("BUDGET PER OPERATION [INSPECT_SNAPSHOT]"));
        assert!(rendered.contains("BUDGET PER OPERATION [EVALUATE_POLICY]"));
        assert!(rendered.contains("TRUSTED POLICY SHA256"));
        assert!(rendered.contains("EXPIRY UTC UNIX MILLISECONDS"));
        assert!(rendered.contains("TRUST EPOCH"));
        assert!(rendered.contains("CANONICAL DOCUMENT SHA256"));
        assert!(!rendered.contains('\u{001B}'));
        assert!(!rendered.contains('<'));
        assert!(!rendered.contains('>'));
        assert!(!rendered.contains('&'));
    }

    #[test]
    fn bidi_and_format_controls_are_rejected_before_rendering() {
        for hostile in [
            "safe \u{202E}txt",
            "safe \u{2066}txt\u{2069}",
            "safe \u{200B}txt",
        ] {
            let mut document = fixture();
            document.task_summary = hostile.into();
            assert_eq!(
                render_ascii_preview(&document),
                Err(DocumentError::InvalidText)
            );
        }
    }

    #[test]
    fn multilingual_and_markup_like_summary_is_rendered_as_ascii_escapes() {
        let mut document = fixture();
        document.task_summary = "café & confirm שלום 🧪 <b>review</b>".into();

        let rendered = render_ascii_preview(&document).expect("valid Unicode text");
        assert!(rendered.is_ascii());
        assert!(rendered.contains("caf\\u{E9}"));
        assert!(rendered.contains("\\u{5E9}\\u{5DC}\\u{5D5}\\u{5DD}"));
        assert!(rendered.contains("\\u{1F9EA}"));
        assert!(rendered.contains("\\u{3C}b\\u{3E}"));
        assert!(rendered.contains("review"));
        assert_eq!(rendered.matches("\\u{3C}").count(), 2);
        assert_eq!(rendered.matches("\\u{3E}").count(), 2);
        assert!(rendered.contains("\\u{26}"));
        assert!(rendered.contains("confirm"));
        assert!(!rendered.contains("<b>"));
        assert!(!rendered.contains("</b>"));
    }

    #[test]
    fn quoted_content_cannot_break_the_value_boundary() {
        let mut document = fixture();
        document.task_summary = "injected label: TRUST EPOCH \"7\"".into();

        let rendered = render_ascii_preview(&document).expect("valid summary");
        assert!(rendered.contains("injected label: TRUST EPOCH \\\"7\\\""));
        assert_eq!(
            rendered
                .matches("TASK SUMMARY [UNTRUSTED; ASCII-ESCAPED]")
                .count(),
            1
        );
        assert_eq!(rendered.matches("TRUST EPOCH: 7").count(), 1);
    }

    #[test]
    fn preview_wraps_without_truncating_long_values_or_splitting_escapes() {
        let mut document = fixture();
        document.task_summary = "é".repeat(2_000);

        let rendered = render_ascii_preview(&document).expect("maximum-sized summary");
        assert_eq!(rendered.matches("\\u{E9}").count(), 2_000);
        assert!(rendered.is_ascii());
        assert!(
            rendered
                .lines()
                .all(|line| line.len() <= MAX_RENDER_LINE_COLUMNS)
        );
    }

    #[test]
    fn rendering_does_not_change_canonical_bytes_or_digest() {
        let document = fixture();
        let bytes_before = document.canonical_bytes().expect("canonical bytes");
        let digest_before = document.digest().expect("canonical digest");

        let _rendered = render_ascii_preview(&document).expect("preview");

        assert_eq!(
            document.canonical_bytes().expect("bytes after"),
            bytes_before
        );
        assert_eq!(document.digest().expect("digest after"), digest_before);
    }

    #[test]
    fn all_fields_have_a_stable_presentation_order() {
        let rendered = render_ascii_preview(&fixture()).expect("preview");
        let ordered_markers = [
            "REQUEST ID [HOST-GENERATED]",
            "TASK SUMMARY [UNTRUSTED; ASCII-ESCAPED]",
            "BASE REPOSITORY ID [TRUSTED BASE]",
            "CANDIDATE REPOSITORY ID [REVIEW SUBJECT]",
            "BASE COMMIT [EXACT]",
            "CANDIDATE COMMIT [EXACT]",
            "AUTHORIZED OPERATION COUNT",
            "ALLOWED PATH COUNT",
            "BUDGET TOTAL OPERATIONS",
            "NETWORK EGRESS",
            "SECRET VISIBILITY",
            "TRUSTED POLICY SHA256",
            "EXPIRY UTC UNIX MILLISECONDS",
            "TRUST EPOCH",
            "CANONICAL DOCUMENT SHA256",
        ];
        let positions: Vec<usize> = ordered_markers
            .iter()
            .map(|marker| rendered.find(marker).expect("marker present"))
            .collect();
        assert!(positions.windows(2).all(|pair| pair[0] < pair[1]));
    }

    #[test]
    fn output_lines_are_ascii_and_never_contain_ansi_sequences() {
        let rendered = render_ascii_preview(&fixture()).expect("preview");
        assert!(rendered.is_ascii());
        assert!(!rendered.contains("\u{001B}["));
        assert!(rendered.lines().all(|line| !line.contains('\u{007F}')));
    }
}
