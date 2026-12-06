//! Deterministic regression fixture for the pre-G3 schema-v1 report.
//!
//! The fixture was captured from this fixed in-memory snapshot before G3
//! implementation. It performs no network or filesystem I/O beyond
//! compile-time inclusion of the checked-in JSON fixture.

use syntra_guardian::review::{ChangedFile, PullRequestSnapshot, review};

fn baseline_snapshot() -> PullRequestSnapshot {
    PullRequestSnapshot {
        title: "G3 baseline fixture".to_owned(),
        html_url: "https://github.com/example/project/pull/42".to_owned(),
        state: "open".to_owned(),
        draft: false,
        base_sha: "a".repeat(40),
        head_sha: "b".repeat(40),
        files: vec![
            ChangedFile {
                filename: "src/lib.rs".to_owned(),
                status: "modified".to_owned(),
                additions: 1,
                deletions: 1,
                patch: Some("@@ -1 +1 @@\n-old_value\n+new_value".to_owned()),
            },
            ChangedFile {
                filename: "tests/review.rs".to_owned(),
                status: "modified".to_owned(),
                additions: 1,
                deletions: 1,
                patch: Some("@@ -1 +1 @@\n-old_assertion\n+new_assertion".to_owned()),
            },
        ],
        files_complete: true,
        collection_stop_reason: None,
    }
}

#[test]
fn schema_v1_report_matches_captured_baseline_fixture() {
    let snapshot = baseline_snapshot();
    let first = review(&snapshot);
    let second = review(&snapshot);

    let first_json = serde_json::to_string_pretty(&first).expect("report serializes");
    let second_json = serde_json::to_string_pretty(&second).expect("report serializes");
    let expected = include_str!("fixtures/g3_schema_v1_baseline.json").trim_end();

    assert_eq!(
        first_json, second_json,
        "identical inputs must serialize identically"
    );
    assert_eq!(
        first_json, expected,
        "schema-v1 output changed; review the intentional baseline update"
    );
}
