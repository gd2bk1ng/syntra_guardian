//! Versioned schema-v2 report contract.
//!
//! These types define the next report format without changing the schema-v1
//! review engine or CLI output. G3.1b/c will populate the provenance, coverage,
//! finding identity, and evidence fields from validated review inputs.
//!
//! Unknown provenance is represented as `None`; callers must never fabricate
//! build revisions, input hashes, or source verification metadata.

use serde::Serialize;

/// Current serialized report schema version.
pub const REPORT_SCHEMA_VERSION: u32 = 2;

/// Tool identity recorded with a report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ToolMetadata {
    pub name: String,
    pub package_version: String,
    /// Source revision embedded at build time, if genuinely available.
    pub build_revision: Option<String>,
}

/// Identity and version of the deterministic rule set.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RuleSetMetadata {
    pub id: String,
    pub version: u32,
    pub rules: Vec<RuleVersion>,
}

/// Version of one stable rule identifier.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RuleVersion {
    pub rule_id: String,
    pub version: u32,
}

/// Pull-request identity and descriptive metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PullRequestMetadata {
    pub repository: String,
    pub number: u64,
    pub url: String,
    pub title: String,
    pub state: String,
    pub draft: bool,
}

/// Base and head commit identifiers supplied by the host adapter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CommitMetadata {
    pub base: String,
    pub head: String,
}

/// Origin category for the policy used by an evaluation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PolicySourceKind {
    CompiledIn,
    VerifiedBaseRevision,
    ExternalVerified,
}

/// Policy provenance. Verification fields are populated only after the host
/// adapter has actually verified the source; a commit/hash alone is not proof.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PolicyMetadata {
    pub source: PolicySourceKind,
    pub revision: Option<String>,
    pub content_hash: Option<String>,
    pub verified: bool,
}

/// Summary of the bounded input actually available to the reviewer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InputCoverage {
    pub file_list_complete: bool,
    pub files_received: usize,
    pub patches_available: usize,
    pub patches_missing: usize,
    pub patch_bytes: usize,
    pub patch_limit_bytes: usize,
    /// Hash of a documented canonical input representation; absent until
    /// G3.1b defines and computes that representation.
    pub canonical_hash: Option<String>,
}

/// Outcome of one rule evaluation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckStatusV2 {
    Passed,
    Findings,
    NotEvaluated,
    Error,
}

/// One rule's result, including why it could not be evaluated.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CheckV2 {
    pub rule_id: String,
    pub rule_version: u32,
    pub status: CheckStatusV2,
    pub summary: String,
    pub reason: Option<String>,
}

/// Broad method category. This describes the method used, not its correctness.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FindingClassification {
    Metadata,
    LexicalHeuristic,
    SyntaxAware,
    Semantic,
    Coverage,
}

/// Qualitative confidence only; these values are not calibrated probabilities.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FindingConfidence {
    Low,
    Moderate,
    High,
}

/// Side of a unified diff to which evidence refers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DiffSide {
    Old,
    New,
}

/// Kind of observation represented by an evidence record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceKind {
    FileChange,
    AddedLineMatch,
    RemovedLineMatch,
    MissingPatch,
    MetadataValue,
    CoverageGap,
}

/// Structured location. Unknown line or hunk positions remain absent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EvidenceLocation {
    pub path: String,
    pub side: Option<DiffSide>,
    pub line: Option<u64>,
    pub hunk: Option<String>,
}

/// One bounded, traceable piece of evidence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EvidenceV2 {
    pub kind: EvidenceKind,
    pub location: Option<EvidenceLocation>,
    pub excerpt: Option<String>,
    /// Hash reference to the canonical input that contains this evidence.
    pub input_hash: Option<String>,
}

/// A finding with stable identity separated from presentation fields.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FindingV2 {
    pub finding_id: String,
    pub rule_id: String,
    pub rule_version: u32,
    pub severity: FindingSeverityV2,
    pub classification: FindingClassification,
    pub confidence: FindingConfidence,
    pub title: String,
    pub detail: String,
    pub evidence: Vec<EvidenceV2>,
}

/// JSON-friendly finding severity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FindingSeverityV2 {
    Informational,
    Warning,
    Error,
}

/// Schema-v2 deterministic review report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReviewReportV2 {
    pub schema_version: u32,
    pub tool: ToolMetadata,
    pub rule_set: RuleSetMetadata,
    pub pull_request: PullRequestMetadata,
    pub commits: CommitMetadata,
    pub policy: PolicyMetadata,
    pub input: InputCoverage,
    pub report_complete: bool,
    pub checks: Vec<CheckV2>,
    pub findings: Vec<FindingV2>,
    pub limitations: Vec<String>,
}

impl ReviewReportV2 {
    /// Construct a report while fixing the schema version to the contract value.
    pub fn new(
        tool: ToolMetadata,
        rule_set: RuleSetMetadata,
        pull_request: PullRequestMetadata,
        commits: CommitMetadata,
        policy: PolicyMetadata,
        input: InputCoverage,
        report_complete: bool,
        checks: Vec<CheckV2>,
        findings: Vec<FindingV2>,
        limitations: Vec<String>,
    ) -> Self {
        Self {
            schema_version: REPORT_SCHEMA_VERSION,
            tool,
            rule_set,
            pull_request,
            commits,
            policy,
            input,
            report_complete,
            checks,
            findings,
            limitations,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_serialization_is_explicit_and_snake_case() {
        assert_eq!(
            serde_json::to_string(&CheckStatusV2::NotEvaluated).unwrap(),
            "\"not_evaluated\""
        );
        assert_eq!(
            serde_json::to_string(&CheckStatusV2::Error).unwrap(),
            "\"error\""
        );
    }

    #[test]
    fn unknown_provenance_serializes_as_null_not_a_fabricated_value() {
        let policy = PolicyMetadata {
            source: PolicySourceKind::CompiledIn,
            revision: None,
            content_hash: None,
            verified: false,
        };
        let value = serde_json::to_value(policy).unwrap();
        assert!(value["revision"].is_null());
        assert!(value["content_hash"].is_null());
        assert_eq!(value["verified"], false);
    }

    #[test]
    fn report_constructor_sets_schema_version_two() {
        let report = ReviewReportV2::new(
            ToolMetadata {
                name: "syntra-guardian".to_owned(),
                package_version: "0.1.0".to_owned(),
                build_revision: None,
            },
            RuleSetMetadata {
                id: "guardian-default".to_owned(),
                version: 1,
                rules: Vec::new(),
            },
            PullRequestMetadata {
                repository: "example/project".to_owned(),
                number: 42,
                url: "https://github.com/example/project/pull/42".to_owned(),
                title: "Fixture".to_owned(),
                state: "open".to_owned(),
                draft: false,
            },
            CommitMetadata {
                base: "a".repeat(40),
                head: "b".repeat(40),
            },
            PolicyMetadata {
                source: PolicySourceKind::CompiledIn,
                revision: None,
                content_hash: None,
                verified: false,
            },
            InputCoverage {
                file_list_complete: true,
                files_received: 0,
                patches_available: 0,
                patches_missing: 0,
                patch_bytes: 0,
                patch_limit_bytes: 2 * 1024 * 1024,
                canonical_hash: None,
            },
            false,
            Vec::new(),
            Vec::new(),
            Vec::new(),
        );
        assert_eq!(report.schema_version, 2);
        let first = serde_json::to_string(&report).unwrap();
        let second = serde_json::to_string(&report).unwrap();
        assert_eq!(first, second);
    }
}
