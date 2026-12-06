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
fn changed_test_path_is_a_signal_not_proof_of_source_coverage() {
    let report = review(&snapshot(vec![
        file("src/runtime.rs", "@@ -1 +1 @@\n-old\n+new"),
        file("tests/unrelated.rs", "@@ -1 +1 @@\n-old\n+new"),
    ]));
    assert!(report.input_complete);
    assert!(report.checks.iter().any(|check| {
        check.rule_id == "GDN-TEST-001"
            && matches!(check.status, ReviewStatus::NotEvaluated)
            && check.summary.contains("cannot be established")
    }));
    let finding = report
        .findings
        .iter()
        .find(|finding| finding.rule_id == "GDN-TEST-001")
        .unwrap();
    assert_eq!(
        finding.title,
        "Test path changed; source-to-test relationship is unverified"
    );
    assert!(finding.evidence.iter().any(|path| path == "src/runtime.rs"));
    assert!(
        finding
            .evidence
            .iter()
            .any(|path| path == "tests/unrelated.rs")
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
    assert!(matches!(
        finding.severity,
        syntra_guardian::review::FindingSeverityJson::Warning
    ));
    assert!(
        finding
            .evidence
            .iter()
            .any(|item| item.contains("write-all"))
    );
}

#[test]
fn workflow_multiline_permission_values_are_detected_from_added_lines() {
    let report = review(&snapshot(vec![file(
        ".github/workflows/ci.yml",
        "@@ -1,2 +1,4 @@\n permissions:\n+  contents: write\n+  pull-requests: write\n name: CI",
    )]));
    let finding = report
        .findings
        .iter()
        .find(|finding| finding.rule_id == "GDN-WORKFLOW-001")
        .unwrap();
    assert!(matches!(
        finding.severity,
        syntra_guardian::review::FindingSeverityJson::Warning
    ));
    assert!(
        finding
            .evidence
            .iter()
            .any(|item| item.contains("+  contents: write"))
    );
    assert!(
        finding
            .evidence
            .iter()
            .any(|item| item.contains("+  pull-requests: write"))
    );
}

#[test]
fn workflow_pull_request_target_event_is_detected_in_on_mapping() {
    let report = review(&snapshot(vec![file(
        ".github/workflows/ci.yml",
        "@@ -1,2 +1,3 @@\n on:\n+  pull_request_target:\n+    types: [opened]",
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
            .any(|item| item.contains("pull_request_target"))
    );
}

#[test]
fn workflow_pull_request_target_text_outside_on_mapping_is_not_privilege_evidence() {
    let report = review(&snapshot(vec![file(
        ".github/workflows/ci.yml",
        "@@ -1,2 +1,4 @@\n jobs:\n   build:\n+    steps:\n+      - run: echo pull_request_target",
    )]));
    let finding = report
        .findings
        .iter()
        .find(|finding| finding.rule_id == "GDN-WORKFLOW-001")
        .unwrap();
    assert_eq!(finding.evidence, vec![".github/workflows/ci.yml"]);
}

#[test]
fn workflow_comment_only_permission_text_is_not_privilege_evidence() {
    let report = review(&snapshot(vec![file(
        ".github/workflows/ci.yml",
        "@@ -1 +1,3 @@\n+# permissions: write-all\n+# pull_request_target: do-not-enable\n+name: CI",
    )]));
    let finding = report
        .findings
        .iter()
        .find(|finding| finding.rule_id == "GDN-WORKFLOW-001")
        .unwrap();
    assert!(matches!(
        finding.severity,
        syntra_guardian::review::FindingSeverityJson::Warning
    ));
    assert_eq!(finding.evidence, vec![".github/workflows/ci.yml"]);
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
fn missing_rust_patch_makes_api_check_not_evaluated() {
    let mut changed = file("src/lib.rs", "");
    changed.patch = None;
    let report = review(&snapshot(vec![changed]));
    assert!(report.checks.iter().any(|check| {
        check.rule_id == "GDN-API-001" && matches!(check.status, ReviewStatus::NotEvaluated)
    }));
}

#[test]
fn positive_api_evidence_is_preserved_when_another_rust_patch_is_missing() {
    let mut unavailable = file("src/runtime.rs", "");
    unavailable.patch = None;
    let report = review(&snapshot(vec![
        file("src/lib.rs", "@@ -1 +1,2 @@\n-old\n+pub fn new_api() {}"),
        unavailable,
    ]));
    assert!(report.findings.iter().any(|finding| {
        finding.rule_id == "GDN-API-001"
            && finding
                .evidence
                .iter()
                .any(|item| item.contains("pub fn new_api"))
    }));
    assert!(report.checks.iter().any(|check| {
        check.rule_id == "GDN-API-001"
            && matches!(check.status, ReviewStatus::Findings)
            && check
                .summary
                .contains("1 changed Rust patch(es) unavailable")
    }));
}

#[test]
fn complete_rust_patch_coverage_can_pass_when_no_public_declaration_is_detected() {
    let report = review(&snapshot(vec![file(
        "src/lib.rs",
        "@@ -1 +1 @@\n-private implementation",
    )]));
    assert!(report.checks.iter().any(|check| {
        check.rule_id == "GDN-API-001" && matches!(check.status, ReviewStatus::Passed)
    }));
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
fn truncated_github_file_listing_prevents_clean_pass_without_positive_evidence() {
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

    for rule_id in [
        "GDN-WORKFLOW-001",
        "GDN-DEPENDENCY-001",
        "GDN-TEST-001",
        "GDN-API-001",
    ] {
        let check = report
            .checks
            .iter()
            .find(|check| check.rule_id == rule_id)
            .unwrap();
        assert!(
            matches!(check.status, ReviewStatus::NotEvaluated),
            "{rule_id}"
        );
        assert!(
            check.summary.contains("incomplete"),
            "{rule_id}: {}",
            check.summary
        );
    }
    assert!(report.findings.iter().all(|finding| {
        ![
            "GDN-WORKFLOW-001",
            "GDN-DEPENDENCY-001",
            "GDN-TEST-001",
            "GDN-API-001",
        ]
        .contains(&finding.rule_id.as_str())
    }));
}

#[test]
fn positive_rule_evidence_is_preserved_when_file_listing_is_truncated() {
    let mut input = snapshot(vec![
        file(
            ".github/workflows/ci.yml",
            "@@ -1 +1,2 @@\\n-name: CI\\n+name: Updated CI",
        ),
        file("Cargo.toml", "@@ -1 +1 @@\\n-old\\n+new"),
        file("src/lib.rs", "@@ -1 +1,2 @@\\n-old\\n+pub fn new_api() {}"),
    ]);
    input.files_complete = false;
    let report = review(&input);
    assert!(!report.input_complete);

    for rule_id in [
        "GDN-WORKFLOW-001",
        "GDN-DEPENDENCY-001",
        "GDN-TEST-001",
        "GDN-API-001",
    ] {
        let check = report
            .checks
            .iter()
            .find(|check| check.rule_id == rule_id)
            .unwrap();
        assert!(matches!(check.status, ReviewStatus::Findings), "{rule_id}");
        assert!(
            check.summary.contains("incomplete"),
            "{rule_id}: {}",
            check.summary
        );
        assert!(
            report
                .findings
                .iter()
                .any(|finding| finding.rule_id == rule_id)
        );
    }
}
