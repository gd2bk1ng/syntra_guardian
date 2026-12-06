//! Versioned schema-v2 report contract.
//!
//! These types define the next report format without changing the schema-v1
//! review engine or CLI output. G3.1b derives bounded input provenance and coverage;
//! G3.1c will define finding identity and production structured evidence.
//!
//! Unknown provenance is represented as `None`; callers must never fabricate
//! build revisions, input hashes, or source verification metadata.

use ring::digest::{Context, SHA256};
use serde::Serialize;

use crate::review::{
    ChangedFile, InputCollectionStopReason, MAX_FILES, MAX_PATCH_BYTES, PullRequestSnapshot,
};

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
    /// File records retained in the bounded snapshot, not an inferred PR total.
    pub files_received: usize,
    pub patches_available: usize,
    pub patches_missing: usize,
    /// UTF-8 bytes in retained patches only.
    pub patch_bytes: usize,
    pub patch_limit_bytes: usize,
    /// Why host-side collection stopped before the full list was obtained.
    pub collection_stop_reason: Option<InputCollectionStopReason>,
    /// Versioned SHA-256 of the exact bounded snapshot; absent outside supported bounds.
    pub canonical_hash: Option<String>,
}

impl InputCoverage {
    /// Derive coverage and provenance from the exact bounded snapshot reviewed.
    pub fn from_snapshot(snapshot: &PullRequestSnapshot) -> Self {
        let patches_available = snapshot
            .files
            .iter()
            .filter(|file| file.patch.is_some())
            .count();
        let patches_missing = snapshot.files.len() - patches_available;
        let patch_bytes = snapshot
            .files
            .iter()
            .filter_map(|file| file.patch.as_ref())
            .fold(0usize, |total, patch| total.saturating_add(patch.len()));

        Self {
            file_list_complete: snapshot.files_complete,
            files_received: snapshot.files.len(),
            patches_available,
            patches_missing,
            patch_bytes,
            patch_limit_bytes: MAX_PATCH_BYTES,
            collection_stop_reason: snapshot.collection_stop_reason,
            canonical_hash: canonical_input_hash(snapshot),
        }
    }
}

/// Hash the exact bounded review input, not an assumed complete PR diff.
///
/// Encoding v1 uses a domain tag, fixed-width big-endian integers, explicit
/// option markers, and length-prefixed UTF-8 strings/patch bytes. File records
/// are sorted by all represented fields so API response ordering is irrelevant.
/// Hashing streams directly into SHA-256; it does not concatenate patch data.
fn canonical_input_hash(snapshot: &PullRequestSnapshot) -> Option<String> {
    if snapshot.files.len() > MAX_FILES {
        return None;
    }
    let patch_bytes = snapshot
        .files
        .iter()
        .filter_map(|file| file.patch.as_ref())
        .try_fold(0usize, |total, patch| total.checked_add(patch.len()))?;
    if patch_bytes > MAX_PATCH_BYTES {
        return None;
    }

    let mut context = Context::new(&SHA256);
    context.update(b"syntra-guardian:review-input:v1\0");
    update_u64(&mut context, MAX_FILES as u64);
    update_u64(&mut context, MAX_PATCH_BYTES as u64);
    update_string(&mut context, &snapshot.title);
    update_string(&mut context, &snapshot.html_url);
    update_string(&mut context, &snapshot.state);
    context.update(&[u8::from(snapshot.draft)]);
    update_string(&mut context, &snapshot.base_sha);
    update_string(&mut context, &snapshot.head_sha);
    context.update(&[u8::from(snapshot.files_complete)]);
    context.update(&[match snapshot.collection_stop_reason {
        None => 0,
        Some(InputCollectionStopReason::PageLimitReached) => 1,
        Some(InputCollectionStopReason::PatchByteLimitReached) => 2,
    }]);

    let mut files: Vec<&ChangedFile> = snapshot.files.iter().collect();
    files.sort_by_key(|file| {
        (
            &file.filename,
            &file.status,
            file.additions,
            file.deletions,
            &file.patch,
        )
    });
    update_u64(&mut context, files.len() as u64);
    for file in files {
        update_string(&mut context, &file.filename);
        update_string(&mut context, &file.status);
        update_u64(&mut context, file.additions);
        update_u64(&mut context, file.deletions);
        match &file.patch {
            None => context.update(&[0]),
            Some(patch) => {
                context.update(&[1]);
                update_bytes(&mut context, patch.as_bytes());
            }
        }
    }

    let digest = context.finish();
    let mut encoded = String::with_capacity(64);
    for byte in digest.as_ref() {
        use std::fmt::Write as _;
        write!(&mut encoded, "{byte:02x}").expect("writing to String cannot fail");
    }
    Some(encoded)
}

fn update_string(context: &mut Context, value: &str) {
    update_bytes(context, value.as_bytes());
}

fn update_bytes(context: &mut Context, value: &[u8]) {
    update_u64(context, value.len() as u64);
    context.update(value);
}

fn update_u64(context: &mut Context, value: u64) {
    context.update(&value.to_be_bytes());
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
        assert!(!value["verified"].as_bool().unwrap());
    }

    fn snapshot(files: Vec<ChangedFile>) -> PullRequestSnapshot {
        PullRequestSnapshot {
            title: "Input fixture".to_owned(),
            html_url: "https://github.com/example/project/pull/7".to_owned(),
            state: "open".to_owned(),
            draft: false,
            base_sha: "a".repeat(40),
            head_sha: "b".repeat(40),
            files,
            files_complete: true,
            collection_stop_reason: None,
        }
    }

    fn changed_file(path: &str, patch: Option<&str>) -> ChangedFile {
        ChangedFile {
            filename: path.to_owned(),
            status: "modified".to_owned(),
            additions: 1,
            deletions: 0,
            patch: patch.map(str::to_owned),
        }
    }

    #[test]
    fn canonical_input_hash_is_order_independent_and_sensitive_to_content() {
        let original = snapshot(vec![
            changed_file("src/a.rs", Some("+alpha")),
            changed_file("src/b.rs", Some("+beta")),
        ]);
        let mut reordered = original.clone();
        reordered.files.reverse();
        assert_eq!(
            InputCoverage::from_snapshot(&original).canonical_hash,
            InputCoverage::from_snapshot(&reordered).canonical_hash
        );

        let mut incomplete = original.clone();
        incomplete.files_complete = false;
        assert_ne!(
            InputCoverage::from_snapshot(&original).canonical_hash,
            InputCoverage::from_snapshot(&incomplete).canonical_hash
        );

        let mut changed = original.clone();
        changed.files[0].patch = Some("+changed".to_owned());
        assert_ne!(
            InputCoverage::from_snapshot(&original).canonical_hash,
            InputCoverage::from_snapshot(&changed).canonical_hash
        );
    }

    #[test]
    fn canonical_hash_distinguishes_missing_patch_from_empty_patch() {
        let missing = snapshot(vec![changed_file("src/lib.rs", None)]);
        let empty = snapshot(vec![changed_file("src/lib.rs", Some(""))]);
        assert_ne!(
            InputCoverage::from_snapshot(&missing).canonical_hash,
            InputCoverage::from_snapshot(&empty).canonical_hash
        );
    }

    #[test]
    fn input_coverage_counts_missing_patches_and_collection_stop_reason() {
        let mut input = snapshot(vec![
            changed_file("src/lib.rs", Some("+x")),
            changed_file("assets/image.bin", None),
        ]);
        input.files_complete = false;
        input.collection_stop_reason = Some(InputCollectionStopReason::PatchByteLimitReached);

        let coverage = InputCoverage::from_snapshot(&input);
        assert!(!coverage.file_list_complete);
        assert_eq!(coverage.files_received, 2);
        assert_eq!(coverage.patches_available, 1);
        assert_eq!(coverage.patches_missing, 1);
        assert_eq!(coverage.patch_bytes, 2);
        assert_eq!(
            coverage.collection_stop_reason,
            Some(InputCollectionStopReason::PatchByteLimitReached)
        );
        assert_eq!(coverage.canonical_hash.as_ref().map(String::len), Some(64));
    }

    #[test]
    fn canonical_hash_is_absent_when_snapshot_exceeds_patch_budget() {
        let oversized = snapshot(vec![changed_file(
            "src/large.rs",
            Some(&"x".repeat(MAX_PATCH_BYTES + 1)),
        )]);
        let coverage = InputCoverage::from_snapshot(&oversized);
        assert_eq!(coverage.patch_bytes, MAX_PATCH_BYTES + 1);
        assert!(coverage.canonical_hash.is_none());
    }

    #[test]
    fn canonical_hash_is_absent_when_snapshot_exceeds_file_count_bound() {
        let files = (0..=MAX_FILES)
            .map(|index| changed_file(&format!("src/{index}.rs"), None))
            .collect();
        let coverage = InputCoverage::from_snapshot(&snapshot(files));
        assert_eq!(coverage.files_received, MAX_FILES + 1);
        assert!(coverage.canonical_hash.is_none());
    }

    #[test]
    fn report_v2_serialization_is_deterministic_and_uses_schema_two() {
        let report = ReviewReportV2 {
            schema_version: REPORT_SCHEMA_VERSION,
            tool: ToolMetadata {
                name: "syntra-guardian".to_owned(),
                package_version: "0.1.0".to_owned(),
                build_revision: None,
            },
            rule_set: RuleSetMetadata {
                id: "guardian-default".to_owned(),
                version: 1,
                rules: Vec::new(),
            },
            pull_request: PullRequestMetadata {
                repository: "example/project".to_owned(),
                number: 42,
                url: "https://github.com/example/project/pull/42".to_owned(),
                title: "Fixture".to_owned(),
                state: "open".to_owned(),
                draft: false,
            },
            commits: CommitMetadata {
                base: "a".repeat(40),
                head: "b".repeat(40),
            },
            policy: PolicyMetadata {
                source: PolicySourceKind::CompiledIn,
                revision: None,
                content_hash: None,
                verified: false,
            },
            input: InputCoverage {
                file_list_complete: true,
                files_received: 0,
                patches_available: 0,
                patches_missing: 0,
                patch_bytes: 0,
                patch_limit_bytes: 2 * 1024 * 1024,
                collection_stop_reason: None,
                canonical_hash: None,
            },
            report_complete: false,
            checks: Vec::new(),
            findings: Vec::new(),
            limitations: Vec::new(),
        };
        assert_eq!(report.schema_version, 2);
        let first = serde_json::to_string(&report).unwrap();
        let second = serde_json::to_string(&report).unwrap();
        assert_eq!(first, second);
    }
}
