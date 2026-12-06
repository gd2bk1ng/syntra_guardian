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
fn schema_v1_pre_g3_fixture_remains_frozen_as_historical_evidence() {
    let fixture = include_str!("fixtures/g3_schema_v1_baseline.json").trim_end();
    let parsed: serde_json::Value =
        serde_json::from_str(fixture).expect("historical schema-v1 fixture is valid JSON");
    assert_eq!(parsed["schema_version"], 1);
    assert_eq!(parsed["title"], "G3 baseline fixture");
    assert_eq!(
        parsed["checks"]
            .as_array()
            .expect("checks are an array")
            .len(),
        6
    );
    assert!(
        fixture.starts_with("{\\n  \\"schema_version\\": 1,"),
        "the historical fixture's original bytes and field ordering must remain unchanged"
    );
    assert_eq!(parsed["checks"][4]["status"], "passed");
    assert_eq!(
        parsed["checks"][5]["status"],
        "passed",
        "the historical fixture records the pre-G3 API rule behavior"
    );
}
