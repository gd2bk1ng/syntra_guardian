use syntra_guardian::{
    CheckResult, CheckStatus, EvaluationReport, PolicyOrigin, PolicyProvenance, ProvenanceError,
};

#[test]
fn trusted_base_revision_with_sha1_identifier_is_accepted_as_metadata() {
    let provenance = PolicyProvenance {
        commit: "a".repeat(40),
        origin: PolicyOrigin::BaseRevision,
    };

    assert_eq!(provenance.validate(), Ok(()));
}

#[test]
fn trusted_base_revision_with_sha256_identifier_is_accepted_as_metadata() {
    let provenance = PolicyProvenance {
        commit: "b".repeat(64),
        origin: PolicyOrigin::BaseRevision,
    };

    assert_eq!(provenance.validate(), Ok(()));
}

#[test]
fn pull_request_cannot_supply_its_own_approval_policy() {
    let provenance = PolicyProvenance {
        commit: "c".repeat(40),
        origin: PolicyOrigin::PullRequest,
    };

    assert_eq!(
        provenance.validate(),
        Err(ProvenanceError::UntrustedOrigin)
    );
}

#[test]
fn malformed_commit_identifier_is_rejected() {
    let provenance = PolicyProvenance {
        commit: "not-a-commit".to_owned(),
        origin: PolicyOrigin::BaseRevision,
    };

    assert_eq!(
        provenance.validate(),
        Err(ProvenanceError::InvalidCommitIdentifier)
    );
}

#[test]
fn report_is_incomplete_when_any_check_was_not_evaluated() {
    let report = EvaluationReport {
        policy: Ok(PolicyProvenance {
            commit: "d".repeat(40),
            origin: PolicyOrigin::BaseRevision,
        }),
        checks: vec![CheckResult {
            check_id: "example".to_owned(),
            status: CheckStatus::NotEvaluated,
            summary: "Not run".to_owned(),
        }],
        findings: Vec::new(),
    };

    assert!(!report.is_complete());
}

#[test]
fn report_is_complete_only_with_valid_policy_and_completed_checks() {
    let report = EvaluationReport {
        policy: Ok(PolicyProvenance {
            commit: "e".repeat(40),
            origin: PolicyOrigin::BaseRevision,
        }),
        checks: vec![CheckResult {
            check_id: "example".to_owned(),
            status: CheckStatus::Passed,
            summary: "Passed".to_owned(),
        }],
        findings: Vec::new(),
    };

    assert!(report.is_complete());
}
