//! Versioned schema-v2 report contract.
//!
//! These types define the next report format without changing the schema-v1
//! review engine or CLI output. G3.1b derives bounded input provenance and coverage;
//! G3.1c adds stable identity and bounded structured evidence.
//!
//! Unknown provenance is represented as `None`; callers must never fabricate
//! build revisions, input hashes, or source verification metadata.

#[cfg(test)]
use ring::digest::SHA1_FOR_LEGACY_USE_ONLY;
use ring::digest::{Context, SHA256, digest};
use serde::Serialize;
use std::collections::{HashMap, HashSet};

#[cfg(test)]
use crate::policy_loader::{GitObjectFormat, VerifiedRepositoryIdentity, load_from_github_base};
use crate::{
    policy::TargetPolicy,
    policy_loader::VerifiedPolicySource,
    review::{
        ChangedFile, FindingSeverityJson, InputCollectionStopReason, MAX_FILES, MAX_PATCH_BYTES,
        PullRequestSnapshot, ReviewStatus, workflow_added_line_matches,
    },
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
    /// Internal immutable repository identity from authenticated PR metadata.
    #[serde(skip)]
    pub repository_id: Option<u64>,
    /// Internal exact base ref from authenticated PR metadata.
    #[serde(skip)]
    pub base_ref: Option<String>,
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

/// Independent trust, source, parse, and evaluation states for target policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TrustConfigMatchState {
    NotConfigured,
    Matched,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PolicySourceVerificationState {
    NotApplicable,
    Verified,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TargetPolicyParseState {
    NotApplicable,
    Parsed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TargetPolicyEvaluationState {
    NotApplicable,
    Passed,
    Findings,
    NotEvaluated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BranchProtectionStatus {
    NotChecked,
}

/// Exact identity of the policy bytes selected from the trusted base commit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TargetPolicySourceMetadata {
    pub repository_id: u64,
    pub repository_full_name: String,
    pub base_ref: String,
    pub base_commit_sha: String,
    pub policy_path: String,
    pub git_object_format: String,
    pub git_blob_sha: String,
    pub content_sha256: String,
    pub policy_schema_version: u32,
}

/// Explicit policy state; absent source fields mean no target policy was loaded.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TargetPolicyMetadata {
    pub trust_config_match: TrustConfigMatchState,
    pub source_verification: PolicySourceVerificationState,
    pub parse_state: TargetPolicyParseState,
    pub evaluation_state: TargetPolicyEvaluationState,
    pub source: Option<TargetPolicySourceMetadata>,
    /// Exact matched paths retained within explicit report bounds.
    pub matched_paths: Vec<String>,
    /// True when one or more matched paths were omitted by report bounds.
    pub matched_paths_truncated: bool,
    pub branch_protection: BranchProtectionStatus,
}

impl TargetPolicyMetadata {
    pub fn not_configured() -> Self {
        Self {
            trust_config_match: TrustConfigMatchState::NotConfigured,
            source_verification: PolicySourceVerificationState::NotApplicable,
            parse_state: TargetPolicyParseState::NotApplicable,
            evaluation_state: TargetPolicyEvaluationState::NotApplicable,
            source: None,
            matched_paths: Vec::new(),
            matched_paths_truncated: false,
            branch_protection: BranchProtectionStatus::NotChecked,
        }
    }
}

/// Rejected when target-policy provenance cannot be bound to this report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetPolicyReportError {
    RepositoryMismatch,
    RepositoryIdMismatch,
    BaseRefMismatch,
    BaseCommitMismatch,
    SnapshotMismatch,
    PolicyAlreadyApplied,
    InvalidPolicyUtf8,
    PolicyParseFailed,
    EvaluationInputTooLarge,
    FindingIdentity(FindingIdentityError),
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
        Some(InputCollectionStopReason::FileCountLimitReached) => 3,
        Some(InputCollectionStopReason::ResponseByteLimitReached) => 4,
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
    /// True when this record's location or excerpt was shortened.
    pub truncated: bool,
}

/// Domain separator and algorithm version for stable finding identifiers.
pub const FINDING_ID_DOMAIN: &[u8] = b"syntra-guardian:finding:v1\0";
pub const FINDING_ID_ALGORITHM_VERSION: u32 = 1;
pub const MAX_FINDING_IDENTITY_FIELD_BYTES: usize = 256;

/// Inputs that identify one logical finding independently of its presentation
/// and supporting evidence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FindingIdentityInput {
    pub rule_id: String,
    pub rule_version: u32,
    pub finding_key: String,
}

/// Failures while deriving or validating stable finding identifiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FindingIdentityError {
    EmptyRuleId,
    EmptyFindingKey,
    IdentityFieldTooLong,
    InvalidFindingId,
    DuplicateFindingId,
    ConflictingFindingId,
    IdentityDigestCollision,
    MissingRuleVersion,
}

impl std::fmt::Display for FindingIdentityError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{self:?}")
    }
}

impl std::error::Error for FindingIdentityError {}

/// Derive a stable identifier using an unambiguous canonical encoding.
///
/// Encoding: domain separator; algorithm version (u32 big-endian); rule ID
/// (u64 byte length + UTF-8); rule version (u32 big-endian); finding key
/// (u64 byte length + UTF-8). The complete SHA-256 digest is retained.
pub fn finding_id(input: &FindingIdentityInput) -> Result<String, FindingIdentityError> {
    if input.rule_id.is_empty() {
        return Err(FindingIdentityError::EmptyRuleId);
    }
    if input.finding_key.is_empty() {
        return Err(FindingIdentityError::EmptyFindingKey);
    }
    if input.rule_id.len() > MAX_FINDING_IDENTITY_FIELD_BYTES
        || input.finding_key.len() > MAX_FINDING_IDENTITY_FIELD_BYTES
    {
        return Err(FindingIdentityError::IdentityFieldTooLong);
    }

    let mut encoded = Vec::with_capacity(
        FINDING_ID_DOMAIN.len() + 4 + 8 + input.rule_id.len() + 4 + 8 + input.finding_key.len(),
    );
    encoded.extend_from_slice(FINDING_ID_DOMAIN);
    encoded.extend_from_slice(&FINDING_ID_ALGORITHM_VERSION.to_be_bytes());
    append_identity_string(&mut encoded, &input.rule_id);
    encoded.extend_from_slice(&input.rule_version.to_be_bytes());
    append_identity_string(&mut encoded, &input.finding_key);

    let hash = digest(&SHA256, &encoded);
    let mut identifier = String::with_capacity(5 + 64);
    identifier.push_str("sgf1:");
    for byte in hash.as_ref() {
        use std::fmt::Write as _;
        write!(&mut identifier, "{byte:02x}").expect("writing to String cannot fail");
    }
    Ok(identifier)
}

fn append_identity_string(encoded: &mut Vec<u8>, value: &str) {
    encoded.extend_from_slice(&(value.len() as u64).to_be_bytes());
    encoded.extend_from_slice(value.as_bytes());
}

/// Validate generated IDs and reject duplicates or conflicting records.
///
/// Identity inputs are retained alongside findings during construction so a
/// digest collision between different logical inputs is reported explicitly.
pub fn validate_finding_identities(
    entries: &[(FindingIdentityInput, FindingV2)],
) -> Result<(), FindingIdentityError> {
    let mut seen: HashMap<&str, (&FindingIdentityInput, &FindingV2)> = HashMap::new();
    for (identity, finding) in entries {
        let expected = finding_id(identity)?;
        if finding.finding_id != expected
            || finding.rule_id != identity.rule_id
            || finding.rule_version != identity.rule_version
        {
            return Err(FindingIdentityError::InvalidFindingId);
        }
        if let Some((previous_identity, previous_finding)) = seen.get(expected.as_str()) {
            if *previous_identity != identity {
                return Err(FindingIdentityError::IdentityDigestCollision);
            }
            if *previous_finding == finding {
                return Err(FindingIdentityError::DuplicateFindingId);
            }
            return Err(FindingIdentityError::ConflictingFindingId);
        }
        seen.insert(&finding.finding_id, (identity, finding));
    }
    Ok(())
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
    pub target_policy: TargetPolicyMetadata,
    pub input: InputCoverage,
    pub report_complete: bool,
    pub checks: Vec<CheckV2>,
    pub findings: Vec<FindingV2>,
    pub limitations: Vec<String>,
}

/// Evidence and identity limits for schema-v2 reports.
pub const MAX_EVIDENCE_PER_FINDING: usize = 100;
pub const MAX_EVIDENCE_EXCERPT_BYTES: usize = 512;
pub const MAX_REPORT_EVIDENCE_EXCERPT_BYTES: usize = 256 * 1024;
pub const MAX_EVIDENCE_PATH_BYTES: usize = 1024;
pub const MAX_EVIDENCE_HUNK_BYTES: usize = 512;
/// Maximum exact matched paths retained in target-policy report metadata.
pub const MAX_TARGET_POLICY_MATCHED_PATHS: usize = MAX_EVIDENCE_PER_FINDING;
/// Aggregate UTF-8 bytes retained for target-policy matched paths.
pub const MAX_TARGET_POLICY_MATCHED_PATH_BYTES: usize = 64 * 1024;
/// Maximum caller-supplied evaluation input accepted by the report adapter.
pub const MAX_TARGET_POLICY_INPUT_PATH_BYTES: usize = 4 * 1024 * 1024;

#[derive(Default)]
struct EvidenceBudget {
    excerpt_bytes: usize,
    truncated: bool,
}

impl ReviewReportV2 {
    /// Build a production schema-v2 report by evaluating the exact snapshot
    /// without changing schema-v1 detection or CLI serialization.
    ///
    /// Host-derived metadata is supplied explicitly; this function does not
    /// infer trust, build revisions, or repository identity from untrusted text.
    pub fn from_snapshot(
        snapshot: &PullRequestSnapshot,
        tool: ToolMetadata,
        rule_set: RuleSetMetadata,
        pull_request: PullRequestMetadata,
        policy: PolicyMetadata,
    ) -> Result<Self, FindingIdentityError> {
        let legacy = crate::review::review(snapshot);
        let input = InputCoverage::from_snapshot(snapshot);
        let mut evidence_budget = EvidenceBudget::default();
        let mut findings = Vec::with_capacity(legacy.findings.len());
        let mut identity_entries = Vec::with_capacity(legacy.findings.len());

        for legacy_finding in &legacy.findings {
            let (finding_key, classification, confidence) =
                finding_contract(&legacy_finding.rule_id)?;
            let rule_version = rule_version(&rule_set, &legacy_finding.rule_id)?;
            let identity = FindingIdentityInput {
                rule_id: legacy_finding.rule_id.clone(),
                rule_version,
                finding_key: finding_key.to_owned(),
            };
            let identifier = finding_id(&identity)?;
            let evidence = build_finding_evidence(
                snapshot,
                &legacy_finding.rule_id,
                input.canonical_hash.as_deref(),
                &mut evidence_budget,
            );
            let finding = FindingV2 {
                finding_id: identifier,
                rule_id: legacy_finding.rule_id.clone(),
                rule_version,
                severity: match legacy_finding.severity {
                    FindingSeverityJson::Informational => FindingSeverityV2::Informational,
                    FindingSeverityJson::Warning => FindingSeverityV2::Warning,
                    FindingSeverityJson::Error => FindingSeverityV2::Error,
                },
                classification,
                confidence,
                title: legacy_finding.title.clone(),
                detail: legacy_finding.detail.clone(),
                evidence,
            };
            identity_entries.push((identity, finding.clone()));
            findings.push(finding);
        }
        validate_finding_identities(&identity_entries)?;

        let mut checks = Vec::with_capacity(legacy.checks.len());
        for check in &legacy.checks {
            let version = rule_version(&rule_set, &check.rule_id)?;
            let mut status = match check.status {
                ReviewStatus::Passed => CheckStatusV2::Passed,
                ReviewStatus::Findings => CheckStatusV2::Findings,
                ReviewStatus::NotEvaluated => CheckStatusV2::NotEvaluated,
            };
            let mut reason = None;
            let mut summary = check.summary.clone();
            // GDN-API-001 depends on Rust patch contents. A missing Rust patch
            // cannot be interpreted as evidence that no public API was added.
            if check.rule_id == "GDN-API-001"
                && matches!(status, CheckStatusV2::Passed)
                && snapshot
                    .files
                    .iter()
                    .any(|file| file.filename.ends_with(".rs") && file.patch.is_none())
            {
                status = CheckStatusV2::NotEvaluated;
                summary = "Public Rust API detection was not evaluated because patch evidence is missing.".to_owned();
                reason = Some(
                    "At least one changed Rust file has no patch; public API additions could not be fully evaluated."
                        .to_owned(),
                );
            } else if matches!(status, CheckStatusV2::NotEvaluated) {
                reason = Some(check.summary.clone());
            }
            checks.push(CheckV2 {
                rule_id: check.rule_id.clone(),
                rule_version: version,
                status,
                summary,
                reason,
            });
        }

        let mut limitations = legacy.limitations.clone();
        if evidence_budget.truncated {
            limitations.push(
                "Structured evidence was truncated to enforce per-finding and per-report bounds."
                    .to_owned(),
            );
        }
        if checks.iter().any(|check| {
            check.rule_id == "GDN-API-001" && matches!(check.status, CheckStatusV2::NotEvaluated)
        }) {
            limitations.push(
                "Public Rust API detection was not evaluated completely because one or more changed Rust patches were unavailable."
                    .to_owned(),
            );
        }

        let report_complete = legacy.input_complete
            && !evidence_budget.truncated
            && checks.iter().all(|check| {
                !matches!(
                    check.status,
                    CheckStatusV2::NotEvaluated | CheckStatusV2::Error
                )
            });

        Ok(Self {
            schema_version: REPORT_SCHEMA_VERSION,
            tool,
            rule_set,
            pull_request,
            commits: CommitMetadata {
                base: snapshot.base_sha.clone(),
                head: snapshot.head_sha.clone(),
            },
            policy,
            target_policy: TargetPolicyMetadata::not_configured(),
            input,
            report_complete,
            checks,
            findings,
            limitations,
        })
    }
}

fn bounded_target_policy_paths(paths: &[String]) -> (Vec<String>, bool) {
    let mut retained = Vec::with_capacity(MAX_TARGET_POLICY_MATCHED_PATHS);
    let mut retained_bytes = 0usize;
    let mut truncated = false;

    for path in paths {
        if retained.iter().any(|existing| existing == path) {
            continue;
        }
        if path.len() > MAX_EVIDENCE_PATH_BYTES || retained.len() >= MAX_TARGET_POLICY_MATCHED_PATHS
        {
            truncated = true;
            continue;
        }
        let Some(next_bytes) = retained_bytes.checked_add(path.len()) else {
            truncated = true;
            continue;
        };
        if next_bytes > MAX_TARGET_POLICY_MATCHED_PATH_BYTES {
            truncated = true;
            continue;
        }
        retained.push(path.clone());
        retained_bytes = next_bytes;
    }

    retained.sort();
    (retained, truncated)
}

impl ReviewReportV2 {
    /// Derive target-policy provenance and evaluation from an opaque loader
    /// result and the exact bounded snapshot represented by this report.
    ///
    /// This proves that the source passed through the policy loader's checks;
    /// transport authentication, trust-file integrity, and truthful host PR
    /// metadata remain responsibilities of the host adapter.
    pub fn apply_verified_target_policy(
        &mut self,
        source: &VerifiedPolicySource,
        snapshot: &PullRequestSnapshot,
    ) -> Result<(), TargetPolicyReportError> {
        use crate::policy_evaluation::{PolicyEvaluationStatus, evaluate_target_policy};

        if self.target_policy.source.is_some() {
            return Err(TargetPolicyReportError::PolicyAlreadyApplied);
        }
        if source.repository_full_name() != self.pull_request.repository {
            return Err(TargetPolicyReportError::RepositoryMismatch);
        }
        if self.pull_request.repository_id != Some(source.repository_id()) {
            return Err(TargetPolicyReportError::RepositoryIdMismatch);
        }
        if self.pull_request.base_ref.as_deref() != Some(source.base_ref()) {
            return Err(TargetPolicyReportError::BaseRefMismatch);
        }
        if source.commit_sha() != self.commits.base {
            return Err(TargetPolicyReportError::BaseCommitMismatch);
        }

        let snapshot_coverage = InputCoverage::from_snapshot(snapshot);
        if snapshot.base_sha != self.commits.base
            || snapshot.head_sha != self.commits.head
            || snapshot.html_url != self.pull_request.url
            || snapshot.title != self.pull_request.title
            || snapshot.state != self.pull_request.state
            || snapshot.draft != self.pull_request.draft
            || snapshot_coverage.canonical_hash.is_none()
            || snapshot_coverage != self.input
        {
            return Err(TargetPolicyReportError::SnapshotMismatch);
        }

        let policy_text = std::str::from_utf8(source.bytes())
            .map_err(|_| TargetPolicyReportError::InvalidPolicyUtf8)?;
        let target_policy = TargetPolicy::parse(policy_text, source.max_policy_bytes())
            .map_err(|_| TargetPolicyReportError::PolicyParseFailed)?;
        let evaluation = evaluate_target_policy(&target_policy, snapshot);

        let evaluation_path_bytes = evaluation
            .matched_paths
            .iter()
            .try_fold(0usize, |total, path| total.checked_add(path.len()))
            .ok_or(TargetPolicyReportError::EvaluationInputTooLarge)?;
        if evaluation.matched_paths.len() > MAX_FILES
            || evaluation_path_bytes > MAX_TARGET_POLICY_INPUT_PATH_BYTES
        {
            return Err(TargetPolicyReportError::EvaluationInputTooLarge);
        }
        let (bounded_matched_paths, matched_paths_truncated) =
            bounded_target_policy_paths(&evaluation.matched_paths);

        // All fallible validation and identity work happens before mutating the
        // report, so a rejected source cannot leave partial policy evidence.
        let source_metadata = TargetPolicySourceMetadata {
            repository_id: source.repository_id(),
            repository_full_name: source.repository_full_name().to_owned(),
            base_ref: source.base_ref().to_owned(),
            base_commit_sha: source.commit_sha().to_owned(),
            policy_path: source.policy_path().to_owned(),
            git_object_format: source.git_object_format().as_str().to_owned(),
            git_blob_sha: source.blob_sha().to_owned(),
            content_sha256: source.content_sha256().to_owned(),
            policy_schema_version: target_policy.schema_version(),
        };

        let (status, evaluation_state, reason) = match evaluation.status {
            PolicyEvaluationStatus::Passed => (
                CheckStatusV2::Passed,
                TargetPolicyEvaluationState::Passed,
                None,
            ),
            PolicyEvaluationStatus::Findings => (
                CheckStatusV2::Findings,
                TargetPolicyEvaluationState::Findings,
                None,
            ),
            PolicyEvaluationStatus::NotEvaluated => (
                CheckStatusV2::NotEvaluated,
                TargetPolicyEvaluationState::NotEvaluated,
                evaluation.reason.clone(),
            ),
        };

        let finding = if evaluation.matched_paths.is_empty() {
            None
        } else {
            let mut identity_context = Context::new(&SHA256);
            for path in &evaluation.matched_paths {
                update_u64(&mut identity_context, path.len() as u64);
                identity_context.update(path.as_bytes());
            }
            let identity_digest = identity_context.finish();
            let finding_key = identity_digest
                .as_ref()
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect::<String>();
            let identity = FindingIdentityInput {
                rule_id: "GDN-POLICY-001".to_owned(),
                rule_version: 1,
                finding_key,
            };
            let identifier =
                finding_id(&identity).map_err(TargetPolicyReportError::FindingIdentity)?;
            let evidence = bounded_matched_paths
                .iter()
                .map(|path| EvidenceV2 {
                    kind: EvidenceKind::FileChange,
                    location: bounded_location(path, None),
                    excerpt: None,
                    input_hash: self.input.canonical_hash.clone(),
                    truncated: false,
                })
                .collect();
            Some(FindingV2 {
                finding_id: identifier,
                rule_id: "GDN-POLICY-001".to_owned(),
                rule_version: 1,
                severity: FindingSeverityV2::Warning,
                classification: FindingClassification::Metadata,
                confidence: FindingConfidence::Moderate,
                title: "Target policy requires human review".to_owned(),
                detail: evaluation.summary.clone(),
                evidence,
            })
        };

        self.policy = PolicyMetadata {
            source: PolicySourceKind::VerifiedBaseRevision,
            revision: Some(source.commit_sha().to_owned()),
            content_hash: Some(source.content_sha256().to_owned()),
            verified: true,
        };
        self.target_policy = TargetPolicyMetadata {
            trust_config_match: TrustConfigMatchState::Matched,
            source_verification: PolicySourceVerificationState::Verified,
            parse_state: TargetPolicyParseState::Parsed,
            evaluation_state,
            source: Some(source_metadata),
            matched_paths: bounded_matched_paths,
            matched_paths_truncated,
            branch_protection: BranchProtectionStatus::NotChecked,
        };
        self.checks.push(CheckV2 {
            rule_id: "GDN-POLICY-001".to_owned(),
            rule_version: 1,
            status,
            summary: evaluation.summary,
            reason,
        });
        if let Some(finding) = finding {
            self.findings.push(finding);
        }

        if matched_paths_truncated {
            self.report_complete = false;
            self.limitations.push(
                "Target-policy matched paths and evidence were bounded; omitted paths are not included in report metadata."
                    .to_owned(),
            );
        }
        if status == CheckStatusV2::NotEvaluated {
            self.report_complete = false;
            self.limitations.push(
                "Target-policy evaluation was not completed because the changed-file listing was incomplete."
                    .to_owned(),
            );
        }

        Ok(())
    }
}

fn rule_version(rule_set: &RuleSetMetadata, rule_id: &str) -> Result<u32, FindingIdentityError> {
    rule_set
        .rules
        .iter()
        .find(|rule| rule.rule_id == rule_id)
        .map(|rule| rule.version)
        .ok_or(FindingIdentityError::MissingRuleVersion)
}

fn finding_contract(
    rule_id: &str,
) -> Result<(&'static str, FindingClassification, FindingConfidence), FindingIdentityError> {
    match rule_id {
        "GDN-WORKFLOW-001" => Ok((
            "workflow-review",
            FindingClassification::LexicalHeuristic,
            FindingConfidence::Low,
        )),
        "GDN-DEPENDENCY-001" => Ok((
            "dependency-manifest-change",
            FindingClassification::Metadata,
            FindingConfidence::Moderate,
        )),
        "GDN-TEST-001" => Ok((
            "rust-source-test-path-signal",
            FindingClassification::LexicalHeuristic,
            FindingConfidence::Low,
        )),
        "GDN-API-001" => Ok((
            "public-rust-api-addition",
            FindingClassification::LexicalHeuristic,
            FindingConfidence::Low,
        )),
        _ => Err(FindingIdentityError::MissingRuleVersion),
    }
}

fn build_finding_evidence(
    snapshot: &PullRequestSnapshot,
    rule_id: &str,
    input_hash: Option<&str>,
    budget: &mut EvidenceBudget,
) -> Vec<EvidenceV2> {
    let mut evidence = Vec::new();
    for file in &snapshot.files {
        let relevant = match rule_id {
            "GDN-WORKFLOW-001" => file.filename.starts_with(".github/workflows/"),
            "GDN-DEPENDENCY-001" => is_dependency_path(&file.filename),
            "GDN-TEST-001" => is_rust_source_path(&file.filename) || is_test_path(&file.filename),
            "GDN-API-001" => file.filename.ends_with(".rs"),
            _ => false,
        };
        if !relevant {
            continue;
        }

        let location = bounded_location(&file.filename, None);
        let Some(patch) = file.patch.as_deref() else {
            push_bounded_evidence(
                &mut evidence,
                budget,
                EvidenceV2 {
                    kind: EvidenceKind::MissingPatch,
                    location,
                    excerpt: None,
                    input_hash: input_hash.map(str::to_owned),
                    truncated: file.filename.len() > MAX_EVIDENCE_PATH_BYTES,
                },
            );
            continue;
        };

        match rule_id {
            "GDN-WORKFLOW-001" | "GDN-API-001" => {
                let workflow_matches = if rule_id == "GDN-WORKFLOW-001" {
                    workflow_added_line_matches(patch)
                } else {
                    Vec::new()
                };
                // The input patch is untrusted and may contain thousands of
                // unique matches. Build an indexed membership set once rather
                // than linearly scanning the complete match list for each line.
                // The set is used only for lookup; evidence remains in patch order.
                let workflow_match_set: HashSet<&str> =
                    workflow_matches.iter().map(String::as_str).collect();
                let mut workflow_match_found = false;
                for line in patch
                    .lines()
                    .filter(|line| line.starts_with('+') && !line.starts_with("+++"))
                {
                    let matched = if rule_id == "GDN-WORKFLOW-001" {
                        workflow_match_set.contains(line.trim())
                    } else {
                        line.starts_with("+pub ") || line.starts_with("+    pub ")
                    };
                    if matched {
                        workflow_match_found |= rule_id == "GDN-WORKFLOW-001";
                        push_bounded_evidence(
                            &mut evidence,
                            budget,
                            EvidenceV2 {
                                kind: EvidenceKind::AddedLineMatch,
                                location: bounded_location(&file.filename, Some(DiffSide::New)),
                                excerpt: Some(line.trim().to_owned()),
                                input_hash: input_hash.map(str::to_owned),
                                truncated: file.filename.len() > MAX_EVIDENCE_PATH_BYTES,
                            },
                        );
                    }
                }
                if rule_id == "GDN-WORKFLOW-001" && !workflow_match_found {
                    push_bounded_evidence(
                        &mut evidence,
                        budget,
                        EvidenceV2 {
                            kind: EvidenceKind::FileChange,
                            location,
                            excerpt: None,
                            input_hash: input_hash.map(str::to_owned),
                            truncated: file.filename.len() > MAX_EVIDENCE_PATH_BYTES,
                        },
                    );
                }
            }
            "GDN-DEPENDENCY-001" | "GDN-TEST-001" => {
                push_bounded_evidence(
                    &mut evidence,
                    budget,
                    EvidenceV2 {
                        kind: EvidenceKind::FileChange,
                        location,
                        excerpt: None,
                        input_hash: input_hash.map(str::to_owned),
                        truncated: file.filename.len() > MAX_EVIDENCE_PATH_BYTES,
                    },
                );
            }
            _ => {}
        }
    }

    if rule_id == "GDN-TEST-001" {
        let test_path_changed = snapshot
            .files
            .iter()
            .any(|file| is_test_path(&file.filename));
        if !test_path_changed {
            push_bounded_evidence(
                &mut evidence,
                budget,
                EvidenceV2 {
                    kind: EvidenceKind::CoverageGap,
                    location: None,
                    excerpt: Some(
                        "No obvious test-file path changed in the bounded file list.".to_owned(),
                    ),
                    input_hash: input_hash.map(str::to_owned),
                    truncated: false,
                },
            );
        }
    }
    evidence
}

fn push_bounded_evidence(
    evidence: &mut Vec<EvidenceV2>,
    budget: &mut EvidenceBudget,
    mut record: EvidenceV2,
) {
    if evidence.len() >= MAX_EVIDENCE_PER_FINDING {
        budget.truncated = true;
        return;
    }
    budget.truncated |= record.truncated;
    if record
        .location
        .as_ref()
        .is_some_and(|location| location.path.len() > MAX_EVIDENCE_PATH_BYTES)
    {
        record.location = None;
        record.truncated = true;
        budget.truncated = true;
    }
    if let Some(location) = record.location.as_mut()
        && let Some(hunk) = location.hunk.take()
    {
        let bounded = truncate_utf8(&hunk, MAX_EVIDENCE_HUNK_BYTES);
        record.truncated |= bounded.len() < hunk.len();
        budget.truncated |= record.truncated;
        location.hunk = Some(bounded);
    }
    if let Some(excerpt) = record.excerpt.take() {
        let per_record_limit = MAX_EVIDENCE_EXCERPT_BYTES
            .min(MAX_REPORT_EVIDENCE_EXCERPT_BYTES.saturating_sub(budget.excerpt_bytes));
        let bounded = truncate_utf8(&excerpt, per_record_limit);
        record.truncated |= bounded.len() < excerpt.len();
        budget.truncated |= record.truncated;
        budget.excerpt_bytes = budget.excerpt_bytes.saturating_add(bounded.len());
        record.excerpt = Some(bounded);
    }
    evidence.push(record);
}

fn truncate_utf8(value: &str, max_bytes: usize) -> String {
    if value.len() <= max_bytes {
        return value.to_owned();
    }
    let mut boundary = max_bytes.min(value.len());
    while !value.is_char_boundary(boundary) {
        boundary -= 1;
    }
    value[..boundary].to_owned()
}

fn bounded_location(path: &str, side: Option<DiffSide>) -> Option<EvidenceLocation> {
    (path.len() <= MAX_EVIDENCE_PATH_BYTES).then(|| EvidenceLocation {
        path: path.to_owned(),
        side,
        line: None,
        hunk: None,
    })
}

fn is_rust_source_path(path: &str) -> bool {
    path.ends_with(".rs") && !path.starts_with("tests/") && !path.contains("/tests/")
}

fn is_test_path(path: &str) -> bool {
    path.starts_with("tests/")
        || path.contains("/tests/")
        || path.ends_with("_test.rs")
        || path.ends_with("_tests.rs")
}

fn is_dependency_path(path: &str) -> bool {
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
mod tests {
    use super::*;

    fn schema_v2_metadata() -> (
        ToolMetadata,
        RuleSetMetadata,
        PullRequestMetadata,
        PolicyMetadata,
    ) {
        (
            ToolMetadata {
                name: "syntra-guardian".to_owned(),
                package_version: "0.1.0".to_owned(),
                build_revision: None,
            },
            RuleSetMetadata {
                id: "guardian-default".to_owned(),
                version: 1,
                rules: [
                    "GDN-META-001",
                    "GDN-DIFF-001",
                    "GDN-WORKFLOW-001",
                    "GDN-DEPENDENCY-001",
                    "GDN-TEST-001",
                    "GDN-API-001",
                    "GDN-POLICY-001",
                ]
                .into_iter()
                .map(|rule_id| RuleVersion {
                    rule_id: rule_id.to_owned(),
                    version: match rule_id {
                        "GDN-WORKFLOW-001" | "GDN-TEST-001" | "GDN-API-001" => 3,
                        "GDN-DEPENDENCY-001" => 2,
                        _ => 1,
                    },
                })
                .collect(),
            },
            PullRequestMetadata {
                repository: "example/project".to_owned(),
                repository_id: Some(123),
                base_ref: Some("refs/heads/main".to_owned()),
                number: 7,
                url: "https://github.com/example/project/pull/7".to_owned(),
                title: "Fixture".to_owned(),
                state: "open".to_owned(),
                draft: false,
            },
            PolicyMetadata {
                source: PolicySourceKind::CompiledIn,
                revision: None,
                content_hash: None,
                verified: false,
            },
        )
    }

    #[test]
    fn production_schema_v2_builder_populates_stable_structured_workflow_evidence() {
        let input = snapshot(vec![changed_file(
            ".github/workflows/ci.yml",
            Some("@@ -1 +1,2 @@\n+permissions: write-all\n+name: CI"),
        )]);
        let (tool, rule_set, pull_request, policy) = schema_v2_metadata();
        let report =
            ReviewReportV2::from_snapshot(&input, tool, rule_set, pull_request, policy).unwrap();
        let finding = report
            .findings
            .iter()
            .find(|finding| finding.rule_id == "GDN-WORKFLOW-001")
            .unwrap();
        assert!(finding.finding_id.starts_with("sgf1:"));
        assert!(finding.evidence.iter().any(|item| {
            item.kind == EvidenceKind::AddedLineMatch
                && item.location.as_ref().is_some_and(|location| {
                    location.path == ".github/workflows/ci.yml"
                        && location.side == Some(DiffSide::New)
                        && location.line.is_none()
                })
                && item.excerpt.as_deref() == Some("+permissions: write-all")
                && item.input_hash.is_some()
        }));
        assert!(report.report_complete);
    }

    #[test]
    fn production_schema_v2_detects_multiline_workflow_permissions_as_warning() {
        let input = snapshot(vec![changed_file(
            ".github/workflows/ci.yml",
            Some(
                "@@ -1,2 +1,4 @@\n permissions:\n+  contents: write\n+  pull-requests: write\n name: CI",
            ),
        )]);
        let (tool, rule_set, pull_request, policy) = schema_v2_metadata();
        let report =
            ReviewReportV2::from_snapshot(&input, tool, rule_set, pull_request, policy).unwrap();
        let finding = report
            .findings
            .iter()
            .find(|finding| finding.rule_id == "GDN-WORKFLOW-001")
            .unwrap();
        assert_eq!(finding.rule_version, 3);
        assert_eq!(finding.severity, FindingSeverityV2::Warning);
        assert_eq!(finding.confidence, FindingConfidence::Low);
        assert!(finding.evidence.iter().any(|item| {
            item.kind == EvidenceKind::AddedLineMatch
                && item.excerpt.as_deref() == Some("+  contents: write")
        }));
    }

    #[test]
    fn production_schema_v2_test_path_signal_is_not_reported_as_coverage() {
        let input = snapshot(vec![
            changed_file("src/runtime.rs", Some("+changed")),
            changed_file("tests/unrelated.rs", Some("+changed")),
        ]);
        let (tool, rule_set, pull_request, policy) = schema_v2_metadata();
        let report =
            ReviewReportV2::from_snapshot(&input, tool, rule_set, pull_request, policy).unwrap();
        let test_check = report
            .checks
            .iter()
            .find(|check| check.rule_id == "GDN-TEST-001")
            .unwrap();
        assert_eq!(test_check.rule_version, 3);
        assert_eq!(test_check.status, CheckStatusV2::NotEvaluated);
        let finding = report
            .findings
            .iter()
            .find(|finding| finding.rule_id == "GDN-TEST-001")
            .unwrap();
        assert_eq!(finding.rule_version, 3);
        assert!(finding.evidence.iter().any(|item| {
            item.location
                .as_ref()
                .is_some_and(|location| location.path == "src/runtime.rs")
        }));
        assert!(finding.evidence.iter().any(|item| {
            item.location
                .as_ref()
                .is_some_and(|location| location.path == "tests/unrelated.rs")
        }));
        assert!(!report.report_complete);
    }

    #[test]
    fn production_schema_v2_truncated_listing_makes_unmatched_rules_not_evaluated() {
        let mut input = snapshot(Vec::new());
        input.files_complete = false;
        let (tool, rule_set, pull_request, policy) = schema_v2_metadata();
        let report =
            ReviewReportV2::from_snapshot(&input, tool, rule_set, pull_request, policy).unwrap();

        for (rule_id, expected_version) in [
            ("GDN-WORKFLOW-001", 3),
            ("GDN-DEPENDENCY-001", 2),
            ("GDN-TEST-001", 3),
            ("GDN-API-001", 3),
        ] {
            let check = report
                .checks
                .iter()
                .find(|check| check.rule_id == rule_id)
                .unwrap();
            assert_eq!(check.rule_version, expected_version, "{rule_id}");
            assert_eq!(check.status, CheckStatusV2::NotEvaluated, "{rule_id}");
            assert!(check.summary.contains("incomplete"), "{rule_id}");
            assert!(check.reason.is_some(), "{rule_id}");
        }
        assert!(!report.report_complete);
    }

    #[test]
    fn production_schema_v2_preserves_positive_findings_with_truncated_listing() {
        let mut input = snapshot(vec![
            changed_file(
                ".github/workflows/ci.yml",
                Some("@@ -1 +1 @@\\n-name: CI\\n+name: Updated CI"),
            ),
            changed_file("Cargo.toml", Some("@@ -1 +1 @@\\n-old\\n+new")),
            changed_file(
                "src/lib.rs",
                Some("@@ -1 +1,2 @@\n-old\n+pub fn new_api() {}"),
            ),
        ]);
        input.files_complete = false;
        let (tool, rule_set, pull_request, policy) = schema_v2_metadata();
        let report =
            ReviewReportV2::from_snapshot(&input, tool, rule_set, pull_request, policy).unwrap();

        for (rule_id, expected_version) in [
            ("GDN-WORKFLOW-001", 3),
            ("GDN-DEPENDENCY-001", 2),
            ("GDN-TEST-001", 3),
            ("GDN-API-001", 3),
        ] {
            let check = report
                .checks
                .iter()
                .find(|check| check.rule_id == rule_id)
                .unwrap();
            assert_eq!(check.rule_version, expected_version, "{rule_id}");
            assert_eq!(check.status, CheckStatusV2::Findings, "{rule_id}");
            assert!(check.summary.contains("incomplete"), "{rule_id}");
            assert!(
                report
                    .findings
                    .iter()
                    .any(|finding| finding.rule_id == rule_id)
            );
        }
        assert!(!report.report_complete);
    }

    #[test]
    fn production_schema_v2_api_check_is_not_evaluated_when_rust_patch_is_missing() {
        let input = snapshot(vec![changed_file("src/lib.rs", None)]);
        let (tool, rule_set, pull_request, policy) = schema_v2_metadata();
        let report =
            ReviewReportV2::from_snapshot(&input, tool, rule_set, pull_request, policy).unwrap();
        let api_check = report
            .checks
            .iter()
            .find(|check| check.rule_id == "GDN-API-001")
            .unwrap();
        assert_eq!(api_check.status, CheckStatusV2::NotEvaluated);
        assert!(!report.report_complete);
        assert!(
            report
                .limitations
                .iter()
                .any(|item| item.to_ascii_lowercase().contains("public rust api"))
        );
    }

    #[test]
    fn production_schema_v2_preserves_positive_api_finding_with_missing_rust_patch() {
        let input = snapshot(vec![
            changed_file(
                "src/lib.rs",
                Some("@@ -1 +1,2 @@\n-old\n+pub fn new_api() {}"),
            ),
            changed_file("src/runtime.rs", None),
        ]);
        let (tool, rule_set, pull_request, policy) = schema_v2_metadata();
        let report =
            ReviewReportV2::from_snapshot(&input, tool, rule_set, pull_request, policy).unwrap();
        let api_check = report
            .checks
            .iter()
            .find(|check| check.rule_id == "GDN-API-001")
            .unwrap();
        assert_eq!(api_check.rule_version, 3);
        assert_eq!(api_check.status, CheckStatusV2::Findings);
        assert!(
            api_check
                .summary
                .contains("1 changed Rust patch(es) unavailable")
        );
        assert!(!report.report_complete);
        assert!(report.findings.iter().any(|finding| {
            finding.rule_id == "GDN-API-001"
                && finding.evidence.iter().any(|item| {
                    item.excerpt
                        .as_deref()
                        .is_some_and(|excerpt| excerpt.contains("pub fn new_api"))
                })
        }));
    }

    #[test]
    fn production_schema_v2_evidence_record_limit_is_visible() {
        let patch = format!(
            " permissions:\n{}",
            (0..8_192)
                .rev()
                .map(|index| format!("+  contents-{index:04}: write\n"))
                .collect::<String>()
        );
        let input = snapshot(vec![changed_file(".github/workflows/ci.yml", Some(&patch))]);
        let (tool, rule_set, pull_request, policy) = schema_v2_metadata();
        let report =
            ReviewReportV2::from_snapshot(&input, tool, rule_set, pull_request, policy).unwrap();
        let finding = report
            .findings
            .iter()
            .find(|finding| finding.rule_id == "GDN-WORKFLOW-001")
            .unwrap();
        assert_eq!(finding.evidence.len(), MAX_EVIDENCE_PER_FINDING);
        assert_eq!(
            finding
                .evidence
                .first()
                .and_then(|item| item.excerpt.as_deref()),
            Some("+  contents-8191: write")
        );
        assert_eq!(
            finding
                .evidence
                .last()
                .and_then(|item| item.excerpt.as_deref()),
            Some("+  contents-8092: write")
        );
        assert!(finding.evidence.iter().all(|item| !item.truncated));
        assert!(!report.report_complete);
        assert!(
            report
                .limitations
                .iter()
                .any(|item| item.contains("truncated"))
        );
    }

    #[test]
    fn evidence_excerpt_limit_sets_record_truncation_flag() {
        let mut evidence = Vec::new();
        let mut budget = EvidenceBudget::default();
        push_bounded_evidence(
            &mut evidence,
            &mut budget,
            EvidenceV2 {
                kind: EvidenceKind::AddedLineMatch,
                location: Some(EvidenceLocation {
                    path: "src/lib.rs".to_owned(),
                    side: Some(DiffSide::New),
                    line: None,
                    hunk: None,
                }),
                excerpt: Some("x".repeat(MAX_EVIDENCE_EXCERPT_BYTES + 1)),
                input_hash: None,
                truncated: false,
            },
        );
        assert_eq!(evidence.len(), 1);
        assert_eq!(
            evidence[0].excerpt.as_ref().unwrap().len(),
            MAX_EVIDENCE_EXCERPT_BYTES
        );
        assert!(evidence[0].truncated);
        assert!(budget.truncated);
    }

    #[test]
    fn oversized_evidence_path_is_omitted_and_disclosed() {
        let path = format!("src/{}.rs", "x".repeat(MAX_EVIDENCE_PATH_BYTES));
        let mut evidence = Vec::new();
        let mut budget = EvidenceBudget::default();
        push_bounded_evidence(
            &mut evidence,
            &mut budget,
            EvidenceV2 {
                kind: EvidenceKind::FileChange,
                location: bounded_location(&path, None),
                excerpt: None,
                input_hash: None,
                truncated: path.len() > MAX_EVIDENCE_PATH_BYTES,
            },
        );
        assert_eq!(evidence.len(), 1);
        assert!(evidence[0].location.is_none());
        assert!(evidence[0].truncated);
        assert!(budget.truncated);
    }

    #[test]
    fn hunk_representation_is_bounded_when_supplied() {
        let mut evidence = Vec::new();
        let mut budget = EvidenceBudget::default();
        push_bounded_evidence(
            &mut evidence,
            &mut budget,
            EvidenceV2 {
                kind: EvidenceKind::AddedLineMatch,
                location: Some(EvidenceLocation {
                    path: "src/lib.rs".to_owned(),
                    side: Some(DiffSide::New),
                    line: None,
                    hunk: Some("h".repeat(MAX_EVIDENCE_HUNK_BYTES + 1)),
                }),
                excerpt: None,
                input_hash: None,
                truncated: false,
            },
        );
        let hunk = evidence[0]
            .location
            .as_ref()
            .unwrap()
            .hunk
            .as_ref()
            .unwrap();
        assert_eq!(hunk.len(), MAX_EVIDENCE_HUNK_BYTES);
        assert!(evidence[0].truncated);
        assert!(budget.truncated);
    }

    #[test]
    fn utf8_excerpt_truncation_preserves_valid_boundaries() {
        let value = "é".repeat(MAX_EVIDENCE_EXCERPT_BYTES);
        let truncated = truncate_utf8(&value, MAX_EVIDENCE_EXCERPT_BYTES - 1);
        assert!(truncated.len() < MAX_EVIDENCE_EXCERPT_BYTES);
        assert!(std::str::from_utf8(truncated.as_bytes()).is_ok());
        assert!(value.starts_with(truncated.as_str()));
    }

    fn identity(rule_id: &str, rule_version: u32, finding_key: &str) -> FindingIdentityInput {
        FindingIdentityInput {
            rule_id: rule_id.to_owned(),
            rule_version,
            finding_key: finding_key.to_owned(),
        }
    }

    fn identity_finding(input: &FindingIdentityInput, title: &str) -> FindingV2 {
        FindingV2 {
            finding_id: finding_id(input).unwrap(),
            rule_id: input.rule_id.clone(),
            rule_version: input.rule_version,
            severity: FindingSeverityV2::Warning,
            classification: FindingClassification::LexicalHeuristic,
            confidence: FindingConfidence::Moderate,
            title: title.to_owned(),
            detail: "Detail".to_owned(),
            evidence: Vec::new(),
        }
    }

    #[test]
    fn finding_identity_is_deterministic_and_has_full_versioned_digest() {
        let input = identity("GDN-WORKFLOW-001", 1, "workflow-review");
        let first = finding_id(&input).unwrap();
        let second = finding_id(&input).unwrap();
        assert_eq!(first, second);
        assert!(first.starts_with("sgf1:"));
        assert_eq!(first.len(), 69);
        assert!(
            first[5..]
                .bytes()
                .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_uppercase())
        );
    }

    #[test]
    fn finding_identity_separates_rule_version_and_finding_key() {
        let base = finding_id(&identity("GDN-TEST-001", 1, "rust-source")).unwrap();
        assert_ne!(
            base,
            finding_id(&identity("GDN-API-001", 1, "rust-source")).unwrap()
        );
        assert_ne!(
            base,
            finding_id(&identity("GDN-TEST-001", 2, "rust-source")).unwrap()
        );
        assert_ne!(
            base,
            finding_id(&identity("GDN-TEST-001", 1, "other-key")).unwrap()
        );
    }

    #[test]
    fn finding_identity_encoding_is_unambiguous_and_supports_unicode() {
        let first = finding_id(&identity("ab", 1, "c")).unwrap();
        let second = finding_id(&identity("a", 1, "bc")).unwrap();
        let unicode = finding_id(&identity("GDN-测试-001", 1, "修复-候选")).unwrap();
        assert_ne!(first, second);
        assert!(unicode.starts_with("sgf1:"));
    }

    #[test]
    fn finding_identity_rejects_empty_and_oversized_fields() {
        assert_eq!(
            finding_id(&identity("", 1, "key")),
            Err(FindingIdentityError::EmptyRuleId)
        );
        assert_eq!(
            finding_id(&identity("RULE", 1, "")),
            Err(FindingIdentityError::EmptyFindingKey)
        );
        assert_eq!(
            finding_id(&identity(
                &"x".repeat(MAX_FINDING_IDENTITY_FIELD_BYTES + 1),
                1,
                "key"
            )),
            Err(FindingIdentityError::IdentityFieldTooLong)
        );
    }

    #[test]
    fn finding_identity_does_not_depend_on_presentation_fields() {
        let input = identity("GDN-WORKFLOW-001", 1, "workflow-review");
        let first = identity_finding(&input, "Original title");
        let mut revised = first.clone();
        revised.title = "Reworded title".to_owned();
        revised.detail = "Different detail".to_owned();
        revised.severity = FindingSeverityV2::Error;
        revised.confidence = FindingConfidence::High;
        revised.evidence.push(EvidenceV2 {
            kind: EvidenceKind::AddedLineMatch,
            location: None,
            excerpt: Some("different excerpt".to_owned()),
            input_hash: None,
            truncated: false,
        });
        assert_eq!(first.finding_id, revised.finding_id);
    }

    #[test]
    fn duplicate_finding_ids_are_rejected() {
        let input = identity("GDN-TEST-001", 1, "rust-source-without-obvious-test");
        let finding = identity_finding(&input, "A finding");
        assert_eq!(
            validate_finding_identities(&[(input.clone(), finding.clone()), (input, finding)]),
            Err(FindingIdentityError::DuplicateFindingId)
        );
    }

    #[test]
    fn conflicting_findings_with_same_identity_are_rejected() {
        let input = identity("GDN-TEST-001", 1, "rust-source-without-obvious-test");
        let first = identity_finding(&input, "First wording");
        let second = identity_finding(&input, "Second wording");
        assert_eq!(
            validate_finding_identities(&[(input.clone(), first), (input, second)]),
            Err(FindingIdentityError::ConflictingFindingId)
        );
    }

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
    fn canonical_hash_binds_aggregate_response_budget_stop_reason() {
        let mut page_limited = snapshot(vec![changed_file("src/a.rs", Some("+alpha"))]);
        page_limited.files_complete = false;
        page_limited.collection_stop_reason = Some(InputCollectionStopReason::PageLimitReached);
        let mut response_limited = page_limited.clone();
        response_limited.collection_stop_reason =
            Some(InputCollectionStopReason::ResponseByteLimitReached);

        assert_ne!(
            InputCoverage::from_snapshot(&page_limited).canonical_hash,
            InputCoverage::from_snapshot(&response_limited).canonical_hash
        );
        assert_eq!(
            InputCoverage::from_snapshot(&response_limited).collection_stop_reason,
            Some(InputCollectionStopReason::ResponseByteLimitReached)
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
                repository_id: Some(123),
                base_ref: Some("refs/heads/main".to_owned()),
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
            target_policy: TargetPolicyMetadata::not_configured(),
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
    fn git_blob_object_id_for_test(bytes: &[u8], object_format: GitObjectFormat) -> String {
        let algorithm = match object_format {
            GitObjectFormat::Sha1 => &SHA1_FOR_LEGACY_USE_ONLY,
            GitObjectFormat::Sha256 => &SHA256,
        };
        let header = format!("blob {}\0", bytes.len());
        let mut context = Context::new(algorithm);
        context.update(header.as_bytes());
        context.update(bytes);
        context
            .finish()
            .as_ref()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }

    fn verified_source(
        repository_id: u64,
        repository_full_name: &str,
        base_ref: &str,
        base_sha: &str,
        object_format: GitObjectFormat,
        policy_bytes: &[u8],
    ) -> VerifiedPolicySource {
        use base64::{Engine as _, engine::general_purpose::STANDARD};
        use serde_json::{Value, json};
        use std::collections::VecDeque;

        let trust_config = crate::policy::TrustConfig::parse(&format!(
            r#"
version = 1
[[trusted_repositories]]
repository_id = {repository_id}
allowed_base_refs = ["refs/heads/main", "refs/heads/release"]
policy_path = ".guardian/policy.toml"
max_policy_bytes = 65536
"#
        ))
        .unwrap();
        let trusted = trust_config
            .trusted_repository(repository_id, base_ref)
            .unwrap()
            .clone();
        let identity = VerifiedRepositoryIdentity::from_pull_request_metadata(
            repository_id,
            repository_full_name,
            &trusted,
        )
        .unwrap();
        let id_length = match object_format {
            GitObjectFormat::Sha1 => 40,
            GitObjectFormat::Sha256 => 64,
        };
        let root_tree_sha = "b".repeat(id_length);
        let policy_tree_sha = "c".repeat(id_length);
        let blob_sha = git_blob_object_id_for_test(policy_bytes, object_format);
        let base_url = format!("https://api.github.com/repos/{repository_full_name}/git");
        let responses: VecDeque<(String, Value)> = VecDeque::from([
            (
                format!("{base_url}/commits/{base_sha}"),
                json!({"sha": base_sha, "tree": {"sha": root_tree_sha}}),
            ),
            (
                format!("{base_url}/trees/{root_tree_sha}"),
                json!({
                    "sha": root_tree_sha,
                    "truncated": false,
                    "tree": [{
                        "path": ".guardian",
                        "mode": "040000",
                        "type": "tree",
                        "sha": policy_tree_sha
                    }]
                }),
            ),
            (
                format!("{base_url}/trees/{policy_tree_sha}"),
                json!({
                    "sha": policy_tree_sha,
                    "truncated": false,
                    "tree": [{
                        "path": "policy.toml",
                        "mode": "100644",
                        "type": "blob",
                        "sha": blob_sha,
                        "size": policy_bytes.len()
                    }]
                }),
            ),
            (
                format!("{base_url}/blobs/{blob_sha}"),
                json!({
                    "sha": blob_sha,
                    "size": policy_bytes.len(),
                    "encoding": "base64",
                    "content": STANDARD.encode(policy_bytes)
                }),
            ),
        ]);
        let mut responses = responses.into_iter();
        load_from_github_base(
            &identity,
            &trusted,
            base_ref,
            object_format,
            base_sha,
            |url| {
                let (expected_url, response) = responses
                    .next()
                    .ok_or_else(|| "unexpected GitHub request".to_owned())?;
                if url != expected_url {
                    return Err(
                        "GitHub request did not match the expected object sequence".to_owned()
                    );
                }
                Ok(response)
            },
        )
        .unwrap()
    }

    fn report_for(input: &PullRequestSnapshot) -> ReviewReportV2 {
        let (tool, rule_set, mut pull_request, policy) = schema_v2_metadata();
        pull_request.url = input.html_url.clone();
        pull_request.title = input.title.clone();
        pull_request.state = input.state.clone();
        pull_request.draft = input.draft;
        ReviewReportV2::from_snapshot(input, tool, rule_set, pull_request, policy).unwrap()
    }

    #[test]
    fn verified_source_derives_provenance_and_exact_path_finding() {
        let input = snapshot(vec![changed_file("src/auth.rs", Some("+changed"))]);
        let source = verified_source(
            123,
            "example/project",
            "refs/heads/main",
            &input.base_sha,
            GitObjectFormat::Sha1,
            b"version = 1\nreview_required_paths = [\"src/auth.rs\"]",
        );
        let mut report = report_for(&input);

        report
            .apply_verified_target_policy(&source, &input)
            .unwrap();

        assert_eq!(
            report.target_policy.trust_config_match,
            TrustConfigMatchState::Matched
        );
        assert_eq!(
            report.target_policy.source_verification,
            PolicySourceVerificationState::Verified
        );
        assert_eq!(
            report.target_policy.parse_state,
            TargetPolicyParseState::Parsed
        );
        assert_eq!(
            report.target_policy.evaluation_state,
            TargetPolicyEvaluationState::Findings
        );
        assert_eq!(
            report.target_policy.branch_protection,
            BranchProtectionStatus::NotChecked
        );
        assert_eq!(report.target_policy.matched_paths, vec!["src/auth.rs"]);
        assert_eq!(
            report.target_policy.source.as_ref().unwrap().repository_id,
            123
        );
        assert_eq!(
            report
                .target_policy
                .source
                .as_ref()
                .unwrap()
                .repository_full_name,
            "example/project"
        );
        assert_eq!(
            report
                .target_policy
                .source
                .as_ref()
                .unwrap()
                .policy_schema_version,
            1
        );
        assert_eq!(report.checks.last().unwrap().rule_id, "GDN-POLICY-001");
        assert_eq!(
            report.checks.last().unwrap().status,
            CheckStatusV2::Findings
        );
        assert_eq!(report.findings.last().unwrap().rule_id, "GDN-POLICY-001");
        assert!(report.report_complete);
        let json = serde_json::to_value(&report).unwrap();
        assert_eq!(json["pull_request"].get("repository_id"), None);
        assert_eq!(json["pull_request"].get("base_ref"), None);
        assert_eq!(json["target_policy"]["source"]["repository_id"], 123);
        assert_eq!(json["target_policy"]["source"]["policy_schema_version"], 1);
        assert_eq!(json["target_policy"]["branch_protection"], "not_checked");
    }

    #[test]
    fn verified_source_preserves_sha256_repository_object_format() {
        let mut input = snapshot(vec![changed_file("README.md", Some("+changed"))]);
        input.base_sha = "a".repeat(64);
        let source = verified_source(
            123,
            "example/project",
            "refs/heads/main",
            &input.base_sha,
            GitObjectFormat::Sha256,
            b"version = 1\nreview_required_paths = []",
        );
        let mut report = report_for(&input);

        report
            .apply_verified_target_policy(&source, &input)
            .unwrap();

        let json = serde_json::to_value(&report).unwrap();
        assert_eq!(
            json["target_policy"]["source"]["git_object_format"],
            "sha256"
        );
        assert_eq!(
            json["target_policy"]["source"]["git_blob_sha"]
                .as_str()
                .unwrap()
                .len(),
            64
        );
    }

    #[test]
    fn unmatched_incomplete_input_remains_not_evaluated() {
        let mut input = snapshot(vec![changed_file("README.md", Some("+changed"))]);
        input.files_complete = false;
        input.collection_stop_reason = Some(InputCollectionStopReason::PageLimitReached);
        let source = verified_source(
            123,
            "example/project",
            "refs/heads/main",
            &input.base_sha,
            GitObjectFormat::Sha1,
            b"version = 1\nreview_required_paths = [\"src/auth.rs\"]",
        );
        let mut report = report_for(&input);

        report
            .apply_verified_target_policy(&source, &input)
            .unwrap();

        assert_eq!(
            report.checks.last().unwrap().status,
            CheckStatusV2::NotEvaluated
        );
        assert_eq!(
            report.target_policy.evaluation_state,
            TargetPolicyEvaluationState::NotEvaluated
        );
        assert!(!report.report_complete);
    }

    #[test]
    fn matched_path_count_is_bounded_and_omissions_are_disclosed() {
        let paths = (0..=MAX_TARGET_POLICY_MATCHED_PATHS)
            .map(|index| format!("src/file-{index:03}.rs"))
            .collect::<Vec<_>>();
        let files = paths
            .iter()
            .map(|path| changed_file(path, Some("+changed")))
            .collect();
        let input = snapshot(files);
        let required = paths
            .iter()
            .map(|path| format!("{path:?}"))
            .collect::<Vec<_>>()
            .join(", ");
        let policy_bytes = format!("version = 1\nreview_required_paths = [{required}]");
        let source = verified_source(
            123,
            "example/project",
            "refs/heads/main",
            &input.base_sha,
            GitObjectFormat::Sha1,
            policy_bytes.as_bytes(),
        );
        let mut report = report_for(&input);

        report
            .apply_verified_target_policy(&source, &input)
            .unwrap();

        assert_eq!(
            report.target_policy.matched_paths.len(),
            MAX_TARGET_POLICY_MATCHED_PATHS
        );
        assert!(report.target_policy.matched_paths_truncated);
        assert_eq!(
            report.findings.last().unwrap().evidence.len(),
            MAX_TARGET_POLICY_MATCHED_PATHS
        );
        assert!(!report.report_complete);
        assert!(
            report
                .limitations
                .iter()
                .any(|item| item.contains("omitted paths"))
        );
    }

    #[test]
    fn report_rejects_snapshot_mismatch_before_mutation() {
        let input = snapshot(vec![changed_file("README.md", Some("+original"))]);
        let source = verified_source(
            123,
            "example/project",
            "refs/heads/main",
            &input.base_sha,
            GitObjectFormat::Sha1,
            b"version = 1\nreview_required_paths = []",
        );
        let mut report = report_for(&input);
        let mut different_snapshot = input.clone();
        different_snapshot.files[0].patch = Some("+tampered".to_owned());

        assert_eq!(
            report.apply_verified_target_policy(&source, &different_snapshot),
            Err(TargetPolicyReportError::SnapshotMismatch)
        );
        assert_eq!(report.policy.source, PolicySourceKind::CompiledIn);
        assert_eq!(
            report.target_policy.trust_config_match,
            TrustConfigMatchState::NotConfigured
        );
        assert!(
            report
                .checks
                .iter()
                .all(|check| check.rule_id != "GDN-POLICY-001")
        );
        assert!(report.findings.is_empty());
    }

    #[test]
    fn report_rejects_repository_id_and_base_ref_mismatches() {
        let input = snapshot(vec![changed_file("README.md", Some("+changed"))]);
        let mut report = report_for(&input);
        let wrong_id = verified_source(
            124,
            "example/project",
            "refs/heads/main",
            &input.base_sha,
            GitObjectFormat::Sha1,
            b"version = 1\nreview_required_paths = []",
        );
        assert_eq!(
            report.apply_verified_target_policy(&wrong_id, &input),
            Err(TargetPolicyReportError::RepositoryIdMismatch)
        );
        let wrong_ref = verified_source(
            123,
            "example/project",
            "refs/heads/release",
            &input.base_sha,
            GitObjectFormat::Sha1,
            b"version = 1\nreview_required_paths = []",
        );
        assert_eq!(
            report.apply_verified_target_policy(&wrong_ref, &input),
            Err(TargetPolicyReportError::BaseRefMismatch)
        );
        assert_eq!(report.policy.source, PolicySourceKind::CompiledIn);
    }

    #[test]
    fn report_rejects_base_commit_mismatch_before_mutation() {
        let input = snapshot(vec![changed_file("README.md", Some("+changed"))]);
        let source = verified_source(
            123,
            "example/project",
            "refs/heads/main",
            &"f".repeat(40),
            GitObjectFormat::Sha1,
            b"version = 1\nreview_required_paths = []",
        );
        let mut report = report_for(&input);

        assert_eq!(
            report.apply_verified_target_policy(&source, &input),
            Err(TargetPolicyReportError::BaseCommitMismatch)
        );
        assert_eq!(report.policy.source, PolicySourceKind::CompiledIn);
    }

    #[test]
    fn malformed_verified_policy_bytes_are_rejected_without_report_mutation() {
        let input = snapshot(vec![changed_file("README.md", Some("+changed"))]);
        let invalid_utf8 = verified_source(
            123,
            "example/project",
            "refs/heads/main",
            &input.base_sha,
            GitObjectFormat::Sha1,
            &[0xff, 0xfe],
        );
        let mut report = report_for(&input);
        assert_eq!(
            report.apply_verified_target_policy(&invalid_utf8, &input),
            Err(TargetPolicyReportError::InvalidPolicyUtf8)
        );

        let invalid_schema = verified_source(
            123,
            "example/project",
            "refs/heads/main",
            &input.base_sha,
            GitObjectFormat::Sha1,
            b"version = 2\nreview_required_paths = []",
        );
        assert_eq!(
            report.apply_verified_target_policy(&invalid_schema, &input),
            Err(TargetPolicyReportError::PolicyParseFailed)
        );
        assert_eq!(report.policy.source, PolicySourceKind::CompiledIn);
        assert_eq!(
            report.target_policy.trust_config_match,
            TrustConfigMatchState::NotConfigured
        );
        assert!(
            report
                .checks
                .iter()
                .all(|check| check.rule_id != "GDN-POLICY-001")
        );
    }

    #[test]
    fn verified_target_policy_can_only_be_applied_once() {
        let input = snapshot(vec![changed_file("README.md", Some("+changed"))]);
        let source = verified_source(
            123,
            "example/project",
            "refs/heads/main",
            &input.base_sha,
            GitObjectFormat::Sha1,
            b"version = 1\nreview_required_paths = []",
        );
        let mut report = report_for(&input);

        report
            .apply_verified_target_policy(&source, &input)
            .unwrap();
        assert_eq!(
            report.apply_verified_target_policy(&source, &input),
            Err(TargetPolicyReportError::PolicyAlreadyApplied)
        );
        assert_eq!(
            report
                .checks
                .iter()
                .filter(|check| check.rule_id == "GDN-POLICY-001")
                .count(),
            1
        );
    }
}
