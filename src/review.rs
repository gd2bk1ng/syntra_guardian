//! Deterministic, read-only pull-request review primitives.
//!
//! GitHub patches are untrusted data. This module never executes their
//! contents. Checks are conservative and report their limitations.

use crate::FindingSeverity;
use serde::{Deserialize, Serialize};

pub const MAX_FILES: usize = 1_000;
pub const MAX_PATCH_BYTES: usize = 2 * 1024 * 1024;

/// Why the host adapter stopped collecting the complete changed-file list.
#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum InputCollectionStopReason {
    PageLimitReached,
    PatchByteLimitReached,
    FileCountLimitReached,
    ResponseByteLimitReached,
}

/// Tracks the combined patch-byte budget while retaining only accepted files.
#[derive(Debug, Default)]
pub struct PatchByteBudget {
    retained_bytes: usize,
    stop_reason: Option<InputCollectionStopReason>,
}

impl PatchByteBudget {
    /// Accept a patch when it fits. Missing patches consume no byte budget.
    pub fn try_include(&mut self, patch: Option<&str>) -> bool {
        if self.stop_reason.is_some() {
            return false;
        }
        let Some(patch) = patch else {
            return true;
        };
        let Some(next_total) = self.retained_bytes.checked_add(patch.len()) else {
            self.stop_reason = Some(InputCollectionStopReason::PatchByteLimitReached);
            return false;
        };
        if next_total > MAX_PATCH_BYTES {
            self.stop_reason = Some(InputCollectionStopReason::PatchByteLimitReached);
            return false;
        }
        self.retained_bytes = next_total;
        true
    }

    pub fn retained_bytes(&self) -> usize {
        self.retained_bytes
    }

    pub fn stop_reason(&self) -> Option<InputCollectionStopReason> {
        self.stop_reason
    }
}

/// Metadata and bounded file changes fetched from GitHub's read-only API.
#[derive(Debug, Clone, Deserialize)]
pub struct PullRequestSnapshot {
    pub title: String,
    pub html_url: String,
    pub state: String,
    pub draft: bool,
    pub base_sha: String,
    pub head_sha: String,
    pub files: Vec<ChangedFile>,
    pub files_complete: bool,
    /// Explicit reason when host-side pagination or patch budgeting stopped collection.
    #[serde(default)]
    pub collection_stop_reason: Option<InputCollectionStopReason>,
}

/// One changed file. A missing patch is not silently treated as an empty diff.
#[derive(Debug, Clone, Deserialize)]
pub struct ChangedFile {
    pub filename: String,
    pub status: String,
    pub additions: u64,
    pub deletions: u64,
    pub patch: Option<String>,
}

/// Return added workflow diff lines that match the bounded privilege heuristic.
///
/// Context lines are read only to determine whether added permission keys are
/// inside a permissions mapping or an event key is inside the root `on:` map.
/// This is deliberately not a YAML parser; unsupported layouts remain a blind spot.
pub(crate) fn workflow_added_line_matches(patch: &str) -> Vec<String> {
    let mut matches = Vec::new();
    let mut permissions_indent: Option<usize> = None;
    let mut on_indent: Option<usize> = None;

    for line in patch.lines() {
        if line.starts_with("@@") {
            permissions_indent = None;
            on_indent = None;
            continue;
        }

        let (added, content) = if let Some(content) = line.strip_prefix('+') {
            if line.starts_with("+++") {
                continue;
            }
            (true, content)
        } else if let Some(content) = line.strip_prefix(' ') {
            (false, content)
        } else {
            continue;
        };

        let content = strip_yaml_comment(content);
        let trimmed = content.trim_start();
        if trimmed.is_empty() {
            continue;
        }
        let indent = content.len() - trimmed.len();

        if permissions_indent.is_some_and(|parent| indent <= parent) {
            permissions_indent = None;
        }
        if on_indent.is_some_and(|parent| indent <= parent) {
            on_indent = None;
        }

        if let Some((key, value)) = trimmed.split_once(':') {
            let key = normalize_yaml_key(key.trim());
            if key == "on" && indent == 0 {
                on_indent = Some(indent);
                if added && contains_event_name(value, "pull_request_target") {
                    matches.push(line.trim().to_owned());
                }
            } else if added
                && on_indent.is_some_and(|parent| indent > parent)
                && key == "pull_request_target"
            {
                matches.push(line.trim().to_owned());
            }

            if key == "permissions" {
                permissions_indent = Some(indent);
                if added && contains_write_permission(value) {
                    matches.push(line.trim().to_owned());
                }
            } else if added
                && permissions_indent.is_some_and(|parent| indent > parent)
                && is_permission_key(key)
                && is_write_scalar(value)
            {
                matches.push(line.trim().to_owned());
            }
        }
    }

    matches.sort();
    matches.dedup();
    matches
}

fn normalize_yaml_key(key: &str) -> &str {
    key.trim_matches(['"', '\''])
}

fn contains_event_name(value: &str, event: &str) -> bool {
    value
        .split(|character: char| {
            character.is_ascii_whitespace() || matches!(character, '[' | ']' | ',' | '"' | '\'')
        })
        .any(|token| token == event)
}

fn strip_yaml_comment(line: &str) -> &str {
    line.find('#')
        .filter(|index| {
            *index == 0
                || line[..*index]
                    .chars()
                    .next_back()
                    .is_some_and(char::is_whitespace)
        })
        .map_or(line, |index| &line[..index])
}

fn contains_write_permission(value: &str) -> bool {
    let value = value.trim();
    if is_write_scalar(value) {
        return true;
    }
    value
        .split([',', '{', '}'])
        .filter_map(|part| part.split_once(':').map(|(_, value)| value))
        .any(is_write_scalar)
}

fn is_permission_key(key: &str) -> bool {
    !key.is_empty()
        && key
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '-')
}

fn is_write_scalar(value: &str) -> bool {
    let value = value.trim().trim_matches(|character: char| {
        character == ','
            || character == '{'
            || character == '}'
            || character == '"'
            || character == 39 as char
    });
    matches!(value, "write" | "write-all")
}

/// Machine-readable result of deterministic review.
#[derive(Debug, Clone, Serialize)]
pub struct ReviewReport {
    pub schema_version: u32,
    pub pull_request: String,
    pub title: String,
    pub base_sha: String,
    pub head_sha: String,
    pub state: String,
    pub draft: bool,
    pub policy_source: String,
    pub analysis_scope: String,
    pub files_inspected: usize,
    pub input_complete: bool,
    pub checks: Vec<ReviewCheck>,
    pub findings: Vec<ReviewFinding>,
    pub limitations: Vec<String>,
}

/// Status for an individual review rule.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ReviewStatus {
    Passed,
    Findings,
    NotEvaluated,
}

/// One deterministic check and its outcome.
#[derive(Debug, Clone, Serialize)]
pub struct ReviewCheck {
    pub rule_id: String,
    pub status: ReviewStatus,
    pub summary: String,
}

/// Evidence attached to a finding.
#[derive(Debug, Clone, Serialize)]
pub struct ReviewFinding {
    pub rule_id: String,
    pub severity: FindingSeverityJson,
    pub title: String,
    pub detail: String,
    pub evidence: Vec<String>,
}

/// JSON-friendly severity representation.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FindingSeverityJson {
    Informational,
    Warning,
    Error,
}

impl From<FindingSeverity> for FindingSeverityJson {
    fn from(value: FindingSeverity) -> Self {
        match value {
            FindingSeverity::Informational => Self::Informational,
            FindingSeverity::Warning => Self::Warning,
            FindingSeverity::Error => Self::Error,
        }
    }
}

/// Run bounded deterministic checks over a GitHub pull-request snapshot.
pub fn review(snapshot: &PullRequestSnapshot) -> ReviewReport {
    let mut checks = Vec::new();
    let mut findings = Vec::new();
    let mut limitations = Vec::new();

    let metadata_valid = valid_sha(&snapshot.base_sha) && valid_sha(&snapshot.head_sha);
    checks.push(ReviewCheck {
        rule_id: "GDN-META-001".to_owned(),
        status: if metadata_valid {
            ReviewStatus::Passed
        } else {
            ReviewStatus::NotEvaluated
        },
        summary: if metadata_valid {
            "Base and head commit identifiers have valid SHA-1/SHA-256 shapes.".to_owned()
        } else {
            "Commit metadata is missing or malformed; provenance-sensitive checks cannot run."
                .to_owned()
        },
    });
    if !metadata_valid {
        limitations.push("Commit identifiers could not be validated.".to_owned());
    }

    let patch_bytes = snapshot
        .files
        .iter()
        .filter_map(|file| file.patch.as_ref())
        .try_fold(0usize, |total, patch| total.checked_add(patch.len()));
    let patches_complete = snapshot.files_complete
        && snapshot.files.len() <= MAX_FILES
        && snapshot.files.iter().all(|file| file.patch.is_some())
        && patch_bytes.is_some_and(|total| total <= MAX_PATCH_BYTES);
    if !snapshot.files_complete {
        limitations.push(
            "GitHub file listing was truncated or exceeded the configured page bound.".to_owned(),
        );
    }
    if snapshot.files.iter().any(|file| file.patch.is_none()) {
        limitations.push(
            "One or more files have no patch (for example binary, generated, or oversized files)."
                .to_owned(),
        );
    }
    if snapshot.files.len() > MAX_FILES {
        limitations.push("Changed-file count exceeds the 1,000-file review bound.".to_owned());
    }
    if patch_bytes.is_none_or(|total| total > MAX_PATCH_BYTES) {
        limitations.push("Combined patch data exceeds the 2 MiB review bound.".to_owned());
    }
    if !patches_complete {
        limitations.push("Patch coverage is incomplete; checks that require full diff evidence are not complete.".to_owned());
    }
    checks.push(ReviewCheck {
        rule_id: "GDN-DIFF-001".to_owned(),
        status: if patches_complete {
            ReviewStatus::Passed
        } else {
            ReviewStatus::NotEvaluated
        },
        summary: if patches_complete {
            format!(
                "All {} changed-file patches are available within configured bounds.",
                snapshot.files.len()
            )
        } else {
            "Complete patch coverage was not available.".to_owned()
        },
    });

    let workflow_files: Vec<_> = snapshot
        .files
        .iter()
        .filter(|file| file.filename.starts_with(".github/workflows/"))
        .collect();
    let mut workflow_evidence = Vec::new();
    for file in &workflow_files {
        if let Some(patch) = &file.patch {
            workflow_evidence.extend(
                workflow_added_line_matches(patch)
                    .into_iter()
                    .map(|line| format!("{}: {}", file.filename, line)),
            );
        }
    }
    if !workflow_files.is_empty() {
        let suspicious = !workflow_evidence.is_empty();
        findings.push(ReviewFinding {
            rule_id: "GDN-WORKFLOW-001".to_owned(),
            // A lexical signal cannot establish effective permissions or exploitability.
            severity: FindingSeverityJson::Warning,
            title: if suspicious {
                "Potentially privileged workflow pattern (heuristic)".to_owned()
            } else {
                "Workflow changes require maintainer review".to_owned()
            },
            detail: if suspicious {
                "Added workflow lines match a privileged trigger or write-permission pattern. This bounded lexical heuristic is not a YAML parser and cannot establish effective permissions or exploitability.".to_owned()
            } else {
                "A workflow file changed. Review triggers, permissions, action pinning, and untrusted-input handling.".to_owned()
            },
            evidence: if suspicious {
                workflow_evidence
            } else {
                workflow_files.iter().map(|file| file.filename.clone()).collect()
            },
        });
    }
    checks.push(ReviewCheck {
        rule_id: "GDN-WORKFLOW-001".to_owned(),
        status: if !workflow_files.is_empty() {
            ReviewStatus::Findings
        } else if !snapshot.files_complete {
            ReviewStatus::NotEvaluated
        } else {
            ReviewStatus::Passed
        },
        summary: if snapshot.files_complete {
            format!("{} workflow file(s) changed.", workflow_files.len())
        } else {
            format!(
                "{} workflow file(s) observed; file listing incomplete, so additional workflow changes may be absent.",
                workflow_files.len()
            )
        },
    });

    let dependency_files: Vec<_> = snapshot
        .files
        .iter()
        .filter(|file| is_dependency_file(&file.filename))
        .collect();
    if !dependency_files.is_empty() {
        findings.push(ReviewFinding {
            rule_id: "GDN-DEPENDENCY-001".to_owned(),
            severity: FindingSeverityJson::Warning,
            title: "Dependency manifest or lockfile changed".to_owned(),
            detail: "Review new or changed dependencies for provenance, maintenance, licensing, feature flags, and supply-chain risk.".to_owned(),
            evidence: dependency_files.iter().map(|file| file.filename.clone()).collect(),
        });
    }
    checks.push(ReviewCheck {
        rule_id: "GDN-DEPENDENCY-001".to_owned(),
        status: if !dependency_files.is_empty() {
            ReviewStatus::Findings
        } else if !snapshot.files_complete {
            ReviewStatus::NotEvaluated
        } else {
            ReviewStatus::Passed
        },
        summary: if snapshot.files_complete {
            format!("{} dependency file(s) changed.", dependency_files.len())
        } else {
            format!(
                "{} dependency file(s) observed; file listing incomplete, so additional dependency changes may be absent.",
                dependency_files.len()
            )
        },
    });

    let source_files: Vec<_> = snapshot
        .files
        .iter()
        .filter(|file| {
            file.filename.ends_with(".rs")
                && !file.filename.starts_with("tests/")
                && !file.filename.contains("/tests/")
        })
        .collect();
    let test_files: Vec<_> = snapshot
        .files
        .iter()
        .filter(|file| {
            file.filename.starts_with("tests/")
                || file.filename.contains("/tests/")
                || file.filename.ends_with("_test.rs")
                || file.filename.ends_with("_tests.rs")
        })
        .collect();
    if !source_files.is_empty() {
        let (severity, title, detail) = if test_files.is_empty() {
            (
                FindingSeverityJson::Warning,
                "Rust source changed without an obvious test-file change",
                "This path-based heuristic cannot determine whether existing tests cover the change. Confirm regression and adversarial coverage.",
            )
        } else {
            (
                FindingSeverityJson::Informational,
                "Test path changed; source-to-test relationship is unverified",
                "One or more test paths changed, but path presence cannot establish that those tests relate to the changed Rust source or provide adequate regression coverage.",
            )
        };
        let mut evidence: Vec<_> = source_files
            .iter()
            .map(|file| file.filename.clone())
            .collect();
        evidence.extend(test_files.iter().map(|file| file.filename.clone()));
        findings.push(ReviewFinding {
            rule_id: "GDN-TEST-001".to_owned(),
            severity,
            title: title.to_owned(),
            detail: detail.to_owned(),
            evidence,
        });
    }
    checks.push(ReviewCheck {
        rule_id: "GDN-TEST-001".to_owned(),
        status: if source_files.is_empty() {
            if snapshot.files_complete {
                ReviewStatus::Passed
            } else {
                ReviewStatus::NotEvaluated
            }
        } else if test_files.is_empty() {
            ReviewStatus::Findings
        } else {
            ReviewStatus::NotEvaluated
        },
        summary: if source_files.is_empty() && snapshot.files_complete {
            "No Rust source files changed.".to_owned()
        } else if source_files.is_empty() {
            "No Rust source file was observed in the incomplete listing; additional source changes may be absent.".to_owned()
        } else if test_files.is_empty() && snapshot.files_complete {
            "Rust source changed without an obvious test path.".to_owned()
        } else if test_files.is_empty() {
            "Rust source changed without an obvious test path; file listing incomplete, so additional test paths may be absent.".to_owned()
        } else if snapshot.files_complete {
            "Test path(s) changed, but their relationship to changed Rust source cannot be established from paths alone.".to_owned()
        } else {
            "Test path(s) and Rust source were observed, but their relationship is unverified and the file listing is incomplete.".to_owned()
        },
    });

    let api_evidence: Vec<_> = snapshot
        .files
        .iter()
        .filter(|file| file.filename.ends_with(".rs"))
        .filter_map(|file| {
            file.patch
                .as_ref()
                .map(|patch| (file.filename.as_str(), patch))
        })
        .flat_map(|(name, patch)| {
            patch
                .lines()
                .filter(|line| line.starts_with("+pub ") || line.starts_with("+    pub "))
                .map(move |line| format!("{name}: {}", line.trim()))
        })
        .take(50)
        .collect();
    if !api_evidence.is_empty() {
        findings.push(ReviewFinding {
            rule_id: "GDN-API-001".to_owned(),
            severity: FindingSeverityJson::Informational,
            title: "Potential public Rust API addition".to_owned(),
            detail: "New public declarations were detected lexically. Review API stability, naming, documentation, and compatibility; this is not a semantic Rust analysis.".to_owned(),
            evidence: api_evidence.clone(),
        });
    }
    let missing_rust_patches = snapshot
        .files
        .iter()
        .filter(|file| file.filename.ends_with(".rs") && file.patch.is_none())
        .count();
    checks.push(ReviewCheck {
        rule_id: "GDN-API-001".to_owned(),
        status: if !api_evidence.is_empty() {
            ReviewStatus::Findings
        } else if missing_rust_patches > 0 || !snapshot.files_complete {
            ReviewStatus::NotEvaluated
        } else {
            ReviewStatus::Passed
        },
        summary: {
            let mut summary = format!(
                "{} potential public declaration(s) detected.",
                api_evidence.len()
            );
            if missing_rust_patches > 0 {
                summary.push_str(&format!(
                    " {} changed Rust patch(es) unavailable.",
                    missing_rust_patches
                ));
            }
            if !snapshot.files_complete {
                summary
                    .push_str(" File listing incomplete; additional Rust changes may be absent.");
            }
            summary
        },
    });

    if !patches_complete || !metadata_valid {
        limitations.push("A complete report cannot be claimed while required metadata or diff evidence is unavailable.".to_owned());
    }
    ReviewReport {
        schema_version: 1,
        pull_request: snapshot.html_url.clone(),
        title: snapshot.title.clone(),
        base_sha: snapshot.base_sha.clone(),
        head_sha: snapshot.head_sha.clone(),
        state: snapshot.state.clone(),
        draft: snapshot.draft,
        policy_source: "Guardian compiled-in deterministic rules".to_owned(),
        analysis_scope:
            "Bounded lexical checks; not semantic analysis or a complete security audit.".to_owned(),
        files_inspected: snapshot.files.len().min(MAX_FILES),
        input_complete: patches_complete && metadata_valid,
        checks,
        findings,
        limitations,
    }
}

fn valid_sha(value: &str) -> bool {
    matches!(value.len(), 40 | 64) && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn is_dependency_file(path: &str) -> bool {
    matches!(
        path,
        "Cargo.toml"
            | "Cargo.lock"
            | "package.json"
            | "package-lock.json"
            | "pnpm-lock.yaml"
            | "yarn.lock"
            | "requirements.txt"
            | "pyproject.toml"
            | "poetry.lock"
            | "Pipfile"
            | "Pipfile.lock"
            | "go.mod"
            | "go.sum"
            | "Gemfile"
            | "Gemfile.lock"
    ) || path.ends_with(".csproj")
        || path.ends_with(".sln")
}

#[cfg(test)]
mod input_collection_tests {
    use super::*;

    #[test]
    fn collection_stop_reasons_serialize_as_snake_case() {
        assert_eq!(
            serde_json::to_string(&InputCollectionStopReason::PageLimitReached).unwrap(),
            "\"page_limit_reached\""
        );
        assert_eq!(
            serde_json::to_string(&InputCollectionStopReason::PatchByteLimitReached).unwrap(),
            "\"patch_byte_limit_reached\""
        );
        assert_eq!(
            serde_json::to_string(&InputCollectionStopReason::ResponseByteLimitReached).unwrap(),
            "\"response_byte_limit_reached\""
        );
    }

    #[test]
    fn patch_budget_accepts_exact_limit_and_rejects_next_byte() {
        let mut budget = PatchByteBudget::default();
        let exact_limit = "x".repeat(MAX_PATCH_BYTES);
        assert!(budget.try_include(Some(&exact_limit)));
        assert_eq!(budget.retained_bytes(), MAX_PATCH_BYTES);
        assert!(!budget.try_include(Some("x")));
        assert_eq!(budget.retained_bytes(), MAX_PATCH_BYTES);
        assert_eq!(
            budget.stop_reason(),
            Some(InputCollectionStopReason::PatchByteLimitReached)
        );
        assert!(!budget.try_include(None));
    }

    #[test]
    fn missing_patch_does_not_consume_patch_byte_budget() {
        let mut budget = PatchByteBudget::default();
        assert!(budget.try_include(None));
        assert!(budget.try_include(Some("abc")));
        assert_eq!(budget.retained_bytes(), 3);
        assert_eq!(budget.stop_reason(), None);
    }
}
