use syntra_guardian::review::{ChangedFile, PullRequestSnapshot, ReviewStatus, review};

fn snapshot(files: Vec<ChangedFile>) -> PullRequestSnapshot {
    PullRequestSnapshot {
        title: "Example change".to_owned(),
        html_url: "https://github.com/example/project/pull/1".to_owned(),
        state: "open".to_owned(),
        draft: false,
        base_sha: "a".repeat(40),
        head_sha: "b".repeat(40),
        files,
        files_complete: true,
        collection_stop_reason: None,
    }
}

fn file(name: &str, patch: &str) -> ChangedFile {
    ChangedFile {
        filename: name.to_owned(),
        status: "modified".to_owned(),
        additions: 1,
        deletions: 0,
        patch: Some(patch.to_owned()),
    }
}

#[test]
fn ordinary_source_and_test_change_produces_complete_report() {
    let report = review(&snapshot(vec![
        file("src/lib.rs", "@@ -1 +1 @@\n-old\n+new"),
        file("tests/review.rs", "@@ -1 +1 @@\n-old\n+new"),
    ]));
    assert!(report.input_complete);
    assert!(
        report
            .findings
            .iter()
            .all(|finding| finding.rule_id != "GDN-TEST-001")
    );
}

#[test]
fn workflow_permission_escalation_is_reported_with_added_line_evidence() {
    let report = review(&snapshot(vec![file(
        ".github/workflows/ci.yml",
        "@@ -1,2 +1,3 @@\n on: pull_request\n+permissions: write-all",
    )]));
    let finding = report
        .findings
        .iter()
        .find(|finding| finding.rule_id == "GDN-WORKFLOW-001")
        .unwrap();
    assert!(
        finding
            .evidence
            .iter()
            .any(|item| item.contains("write-all"))
    );
}

#[test]
fn dependency_manifest_changes_are_reported() {
    let report = review(&snapshot(vec![file(
        "Cargo.toml",
        "@@ -1 +1 @@\n-old\n+new",
    )]));
    assert!(
        report
            .findings
            .iter()
            .any(|finding| finding.rule_id == "GDN-DEPENDENCY-001")
    );
}

#[test]
fn missing_patch_makes_report_incomplete_and_check_not_evaluated() {
    let mut changed = file("src/lib.rs", "");
    changed.patch = None;
    let report = review(&snapshot(vec![changed]));
    assert!(!report.input_complete);
    assert!(
        report
            .checks
            .iter()
            .any(|check| check.rule_id == "GDN-DIFF-001"
                && matches!(check.status, ReviewStatus::NotEvaluated))
    );
}

#[test]
fn rust_source_without_test_path_is_flagged_as_heuristic() {
    let report = review(&snapshot(vec![file(
        "src/runtime.rs",
        "@@ -1 +1 @@\n-old\n+new",
    )]));
    assert!(
        report
            .findings
            .iter()
            .any(|finding| finding.rule_id == "GDN-TEST-001")
    );
}

#[test]
fn malformed_commit_metadata_prevents_complete_report() {
    let mut input = snapshot(Vec::new());
    input.base_sha = "bad".to_owned();
    let report = review(&input);
    assert!(!report.input_complete);
}
#[test]
fn truncated_github_file_listing_makes_report_incomplete() {
    let mut input = snapshot(Vec::new());
    input.files_complete = false;
    let report = review(&input);
    assert!(!report.input_complete);
    assert!(
        report
            .limitations
            .iter()
            .any(|item| item.contains("truncated"))
    );
}
