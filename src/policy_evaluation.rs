//! Deterministic evaluation of the deliberately narrow target-policy v1 schema.
//!
//! Policy values are data only. This module cannot change Guardian invariants,
//! transport behavior, capabilities, or execution permissions.

use crate::{policy::TargetPolicy, review::PullRequestSnapshot};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PolicyEvaluationStatus {
    Passed,
    Findings,
    NotEvaluated,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TargetPolicyEvaluation {
    pub status: PolicyEvaluationStatus,
    pub matched_paths: Vec<String>,
    pub summary: String,
    pub reason: Option<String>,
}

/// Match exact changed-file paths only; no globbing, prefix matching, or
/// interpretation of policy-supplied strings is performed.
pub fn evaluate_target_policy(
    policy: &TargetPolicy,
    snapshot: &PullRequestSnapshot,
) -> TargetPolicyEvaluation {
    let mut matched_paths = policy
        .review_required_paths()
        .iter()
        .filter(|required| {
            snapshot
                .files
                .iter()
                .any(|file| file.filename.as_str() == required.as_str())
        })
        .cloned()
        .collect::<Vec<_>>();
    matched_paths.sort();
    matched_paths.dedup();

    if !matched_paths.is_empty() {
        let summary = format!(
            "{} configured review-required path(s) changed; human review is requested.",
            matched_paths.len()
        );
        return TargetPolicyEvaluation {
            status: PolicyEvaluationStatus::Findings,
            matched_paths,
            summary,
            reason: None,
        };
    }

    if snapshot.files_complete {
        TargetPolicyEvaluation {
            status: PolicyEvaluationStatus::Passed,
            matched_paths,
            summary: "Complete changed-file listing contains no configured review-required paths."
                .to_owned(),
            reason: None,
        }
    } else {
        TargetPolicyEvaluation {
            status: PolicyEvaluationStatus::NotEvaluated,
            matched_paths,
            summary: "Policy evaluation was not completed because the changed-file listing is incomplete."
                .to_owned(),
            reason: Some(
                "No configured path was observed, but the incomplete listing cannot establish absence."
                    .to_owned(),
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::review::{ChangedFile, InputCollectionStopReason};

    fn snapshot(paths: &[&str], complete: bool) -> PullRequestSnapshot {
        PullRequestSnapshot {
            title: "fixture".to_owned(),
            html_url: "https://github.com/example/project/pull/1".to_owned(),
            state: "open".to_owned(),
            draft: false,
            base_sha: "a".repeat(40),
            head_sha: "b".repeat(40),
            files: paths
                .iter()
                .map(|path| ChangedFile {
                    filename: (*path).to_owned(),
                    status: "modified".to_owned(),
                    additions: 1,
                    deletions: 0,
                    patch: Some("+change".to_owned()),
                })
                .collect(),
            files_complete: complete,
            collection_stop_reason: if complete {
                None
            } else {
                Some(InputCollectionStopReason::PageLimitReached)
            },
        }
    }

    fn policy(paths: &[&str]) -> TargetPolicy {
        let source = format!(
            "version = 1\nreview_required_paths = [{}]",
            paths
                .iter()
                .map(|path| format!("{path:?}"))
                .collect::<Vec<_>>()
                .join(", ")
        );
        TargetPolicy::parse(&source, 64 * 1024).unwrap()
    }

    #[test]
    fn exact_path_match_requests_human_review() {
        let result =
            evaluate_target_policy(&policy(&["src/auth.rs"]), &snapshot(&["src/auth.rs"], true));
        assert_eq!(result.status, PolicyEvaluationStatus::Findings);
        assert_eq!(result.matched_paths, vec!["src/auth.rs"]);
    }

    #[test]
    fn path_prefix_is_not_a_match() {
        let result = evaluate_target_policy(
            &policy(&["src/auth.rs"]),
            &snapshot(&["src/auth.rs.bak"], true),
        );
        assert_eq!(result.status, PolicyEvaluationStatus::Passed);
        assert!(result.matched_paths.is_empty());
    }

    #[test]
    fn incomplete_listing_without_observed_match_is_not_evaluated() {
        let result =
            evaluate_target_policy(&policy(&["src/auth.rs"]), &snapshot(&["README.md"], false));
        assert_eq!(result.status, PolicyEvaluationStatus::NotEvaluated);
        assert!(result.reason.is_some());
    }

    #[test]
    fn observed_match_remains_a_finding_with_incomplete_listing() {
        let result = evaluate_target_policy(
            &policy(&["src/auth.rs"]),
            &snapshot(&["src/auth.rs"], false),
        );
        assert_eq!(result.status, PolicyEvaluationStatus::Findings);
        assert_eq!(result.matched_paths, vec!["src/auth.rs"]);
    }

    #[test]
    fn duplicate_matches_are_reported_once_in_deterministic_order() {
        let result = evaluate_target_policy(
            &policy(&["z.rs", "a.rs"]),
            &snapshot(&["z.rs", "a.rs", "z.rs"], true),
        );
        assert_eq!(result.matched_paths, vec!["a.rs", "z.rs"]);
    }
}
