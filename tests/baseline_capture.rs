//! Manual, deterministic capture of the pre-G3 schema-v1 report.
//!
//! Run with:
//! CARGO_BUILD_JOBS=2 cargo test --test baseline_capture -- --ignored --nocapture
//!
//! This test deliberately remains ignored during normal CI. It prints a stable
//! report from an in-memory snapshot; it performs no network or filesystem I/O.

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
    }
}

#[test]
#[ignore = "manual one-time capture of the pre-G3 schema-v1 baseline"]
fn print_deterministic_schema_v1_baseline_report() {
    let snapshot = baseline_snapshot();
    let first = review(&snapshot);
    let second = review(&snapshot);

    let first_json = serde_json::to_string_pretty(&first).expect("report serializes");
    let second_json = serde_json::to_string_pretty(&second).expect("report serializes");

    assert_eq!(first_json, second_json, "identical inputs must serialize identically");
    println!("{first_json}");
}
