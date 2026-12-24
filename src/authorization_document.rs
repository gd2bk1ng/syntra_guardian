//! Canonical, versioned authorization documents.
//!
//! This module defines data and deterministic encoding only. It does not
//! authenticate a principal, collect approval, issue a challenge, create a
//! grant, persist state, or authorize an operation.

use std::collections::{BTreeMap, BTreeSet};

use ring::digest::{SHA256, digest};

const SCHEMA_VERSION: u16 = 1;
const DOMAIN_SEPARATOR: &[u8] = b"SYNTRA-GUARDIAN-AUTHORIZATION-DOCUMENT\0";
const MAX_IDENTIFIER_BYTES: usize = 128;
const MAX_SUMMARY_BYTES: usize = 4_096;
const MAX_ALLOWED_PATH_BYTES: usize = 128 * 1024;
const MAX_PATH_BYTES: usize = 512;
const MAX_PATH_COMPONENTS: usize = 32;
const MAX_PATH_COMPONENT_BYTES: usize = 128;
const MAX_REPOSITORY_NAME_BYTES: usize = 255;
const MAX_BRANCH_REF_BYTES: usize = 1_024;
const MAX_PATHS: usize = 256;
const MAX_NETWORK_HOSTS: usize = 256;

// Pinned from Unicode 17.0.0 DerivedCoreProperties.txt:
// Default_Ignorable_Code_Point (4,174 code points). This security-sensitive
// display policy is intentionally versioned; update the ranges only with an
// explicit Unicode data-version review and adversarial test update.
//
// https://www.unicode.org/Public/17.0.0/ucd/DerivedCoreProperties.txt
const UNICODE_17_DEFAULT_IGNORABLE_RANGES: &[(u32, u32)] = &[
    (0x00AD, 0x00AD),
    (0x034F, 0x034F),
    (0x061C, 0x061C),
    (0x115F, 0x1160),
    (0x17B4, 0x17B5),
    (0x180B, 0x180F),
    (0x200B, 0x200F),
    (0x202A, 0x202E),
    (0x2060, 0x206F),
    (0x3164, 0x3164),
    (0xFE00, 0xFE0F),
    (0xFEFF, 0xFEFF),
    (0xFFA0, 0xFFA0),
    (0xFFF0, 0xFFF8),
    (0x1BCA0, 0x1BCA3),
    (0x1D173, 0x1D17A),
    (0xE0000, 0xE0FFF),
];

// These are the Unicode 17.0 General_Category=Cf code points not already
// covered by the pinned Default_Ignorable_Code_Point ranges above. Even when
// a character has a meaningful glyph, its format semantics can alter the
// surrounding display; untrusted authorization summaries render it as a
// visible U+ token instead of allowing it to affect layout.
const UNICODE_17_EXTRA_FORMAT_CONTROL_RANGES: &[(u32, u32)] = &[
    (0x0600, 0x0605),   // Arabic number signs and markers.
    (0x06DD, 0x06DD),   // Arabic end of ayah.
    (0x070F, 0x070F),   // Syriac abbreviation mark.
    (0x0890, 0x0891),   // Arabic pound and piaster marks above.
    (0x08E2, 0x08E2),   // Arabic disputed end of ayah.
    (0xFFF9, 0xFFFB),   // Interlinear annotation controls.
    (0x110BD, 0x110BD), // Kaithi number sign.
    (0x110CD, 0x110CD), // Kaithi number sign above.
    (0x13430, 0x1343F), // Egyptian hieroglyph format controls.
];

/// The only operation vocabulary represented by this authorization schema.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[repr(u16)]
pub(crate) enum AuthorizedOperation {
    InspectSnapshot = 1,
    EvaluatePolicy = 2,
    RunVerificationSimulation = 3,
    PreparePatchSimulation = 4,
}

impl AuthorizedOperation {
    const ALL: [Self; 4] = [
        Self::InspectSnapshot,
        Self::EvaluatePolicy,
        Self::RunVerificationSimulation,
        Self::PreparePatchSimulation,
    ];

    fn code(self) -> u16 {
        self as u16
    }
}

/// Why the host is requesting an authorization ceremony.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u16)]
pub(crate) enum AuthorizationPurpose {
    ReviewSimulation = 1,
    EngineeringTask = 2,
}

/// Network egress is either disabled or restricted to exact DNS names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum NetworkEgress {
    Denied,
    AllowListed(BTreeSet<String>),
}

/// The maximum class of secret material visible to the authorized operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u16)]
pub(crate) enum SecretVisibility {
    None = 0,
    MetadataOnly = 1,
}

/// Immutable resource ceilings included in the authorization digest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AuthorizationBudgets {
    pub total_operations: u64,
    pub per_operation: std::collections::BTreeMap<AuthorizedOperation, u64>,
    pub input_bytes: u64,
    pub output_bytes: u64,
    pub execution_units: u64,
    pub max_retries: u32,
    pub max_patch_bytes: u64,
}

/// Exact identity of a repository participating in the task.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RepositoryIdentity {
    pub repository_id: u64,
    pub repository_name: String,
}

/// Identity and exact-byte digest of the trusted base policy used for this task.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TrustedPolicyIdentity {
    pub repository_id: u64,
    pub repository_name: String,
    pub version: u32,
    pub sha256: [u8; 32],
}

/// Complete immutable document to be presented for maintainer approval.
///
/// Strings are encoded exactly as their UTF-8 bytes; no Unicode normalization
/// or case folding is performed. Path and DNS fields have stricter ASCII
/// canonical forms. The approval UI must render every authority-bearing field
/// from this value and must not reconstruct scope from display text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AuthorizationDocument {
    pub request_id: String,
    pub principal_id: String,
    pub host_id: String,
    pub coordinator_audience: String,
    pub purpose: AuthorizationPurpose,
    pub task_id: String,
    pub task_summary: String,
    pub subject_id: String,
    pub base_repository: RepositoryIdentity,
    pub candidate_repository: RepositoryIdentity,
    pub base_commit: String,
    pub candidate_commit: String,
    pub base_ref: String,
    pub candidate_ref: String,
    pub operations: BTreeSet<AuthorizedOperation>,
    pub allowed_paths: BTreeSet<String>,
    pub budgets: AuthorizationBudgets,
    pub network_egress: NetworkEgress,
    pub secret_visibility: SecretVisibility,
    pub trusted_policy: TrustedPolicyIdentity,
    /// UTC Unix time in milliseconds. Never a process-monotonic timestamp.
    pub expires_at_utc_ms: u64,
    pub trust_epoch: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DocumentError {
    InvalidIdentifier,
    InvalidText,
    InvalidRepository,
    InvalidCommit,
    InvalidBranchRef,
    InvalidPath,
    TooManyPaths,
    InvalidOperations,
    InvalidBudgets,
    InvalidNetworkPolicy,
    InvalidPolicyIdentity,
    InvalidExpiry,
    InvalidTrustEpoch,
    EncodingOverflow,
}

impl AuthorizationDocument {
    /// Validate all authority-bearing fields before they can be encoded.
    pub(crate) fn validate(&self) -> Result<(), DocumentError> {
        for value in [
            &self.request_id,
            &self.principal_id,
            &self.host_id,
            &self.coordinator_audience,
            &self.task_id,
            &self.subject_id,
        ] {
            validate_identifier(value)?;
        }
        validate_text(&self.task_summary)?;
        validate_repository_identity(&self.base_repository)?;
        validate_repository_identity(&self.candidate_repository)?;
        validate_commit(&self.base_commit)?;
        validate_commit(&self.candidate_commit)?;
        validate_branch_ref(&self.base_ref)?;
        validate_branch_ref(&self.candidate_ref)?;
        if self.operations.is_empty()
            || self
                .operations
                .iter()
                .any(|operation| !AuthorizedOperation::ALL.contains(operation))
        {
            return Err(DocumentError::InvalidOperations);
        }
        validate_allowed_paths(&self.allowed_paths)?;
        validate_budgets(&self.budgets, &self.operations)?;

        if let NetworkEgress::AllowListed(hosts) = &self.network_egress {
            if hosts.is_empty() || hosts.len() > MAX_NETWORK_HOSTS {
                return Err(DocumentError::InvalidNetworkPolicy);
            }
            for host in hosts {
                validate_dns_name(host)?;
            }
        }

        validate_repository_name(&self.trusted_policy.repository_name)?;
        if self.trusted_policy.repository_id != self.base_repository.repository_id
            || self.trusted_policy.repository_name != self.base_repository.repository_name
            || self.trusted_policy.version == 0
        {
            return Err(DocumentError::InvalidPolicyIdentity);
        }
        if self.expires_at_utc_ms == 0 {
            return Err(DocumentError::InvalidExpiry);
        }
        if self.trust_epoch == 0 {
            return Err(DocumentError::InvalidTrustEpoch);
        }
        Ok(())
    }

    /// Return the schema-v1 canonical bytes, rejecting invalid or ambiguous input.
    pub(crate) fn canonical_bytes(&self) -> Result<Vec<u8>, DocumentError> {
        self.validate()?;

        let mut output = Vec::new();
        output.extend_from_slice(DOMAIN_SEPARATOR);
        output.extend_from_slice(&SCHEMA_VERSION.to_be_bytes());

        let mut field = Vec::new();
        field.extend_from_slice(&SCHEMA_VERSION.to_be_bytes());
        push_field(&mut output, 1, &field)?;

        push_string_field(&mut output, 2, &self.request_id)?;
        push_string_field(&mut output, 3, &self.principal_id)?;
        push_string_field(&mut output, 4, &self.host_id)?;
        push_string_field(&mut output, 5, &self.coordinator_audience)?;
        push_u16_field(&mut output, 6, self.purpose as u16)?;
        push_string_field(&mut output, 7, &self.task_id)?;
        push_string_field(&mut output, 8, &self.task_summary)?;
        push_string_field(&mut output, 9, &self.subject_id)?;
        push_u64_field(&mut output, 10, self.base_repository.repository_id)?;
        push_string_field(&mut output, 11, &self.base_repository.repository_name)?;
        push_u64_field(&mut output, 12, self.candidate_repository.repository_id)?;
        push_string_field(&mut output, 13, &self.candidate_repository.repository_name)?;
        push_string_field(&mut output, 14, &self.base_commit)?;
        push_string_field(&mut output, 15, &self.candidate_commit)?;
        push_string_field(&mut output, 16, &self.base_ref)?;
        push_string_field(&mut output, 17, &self.candidate_ref)?;

        let mut operations = Vec::new();
        push_count(&mut operations, self.operations.len())?;
        for operation in &self.operations {
            operations.extend_from_slice(&operation.code().to_be_bytes());
        }
        push_field(&mut output, 18, &operations)?;

        let mut paths = Vec::new();
        push_count(&mut paths, self.allowed_paths.len())?;
        for path in &self.allowed_paths {
            push_length_prefixed(&mut paths, path.as_bytes())?;
        }
        push_field(&mut output, 19, &paths)?;

        let mut budgets = Vec::new();
        budgets.extend_from_slice(&self.budgets.total_operations.to_be_bytes());
        push_count(&mut budgets, self.budgets.per_operation.len())?;
        for (operation, limit) in &self.budgets.per_operation {
            budgets.extend_from_slice(&operation.code().to_be_bytes());
            budgets.extend_from_slice(&limit.to_be_bytes());
        }
        budgets.extend_from_slice(&self.budgets.input_bytes.to_be_bytes());
        budgets.extend_from_slice(&self.budgets.output_bytes.to_be_bytes());
        budgets.extend_from_slice(&self.budgets.execution_units.to_be_bytes());
        budgets.extend_from_slice(&self.budgets.max_retries.to_be_bytes());
        budgets.extend_from_slice(&self.budgets.max_patch_bytes.to_be_bytes());
        push_field(&mut output, 20, &budgets)?;

        let mut network = Vec::new();
        match &self.network_egress {
            NetworkEgress::Denied => network.push(0),
            NetworkEgress::AllowListed(hosts) => {
                network.push(1);
                push_count(&mut network, hosts.len())?;
                for host in hosts {
                    push_length_prefixed(&mut network, host.as_bytes())?;
                }
            }
        }
        push_field(&mut output, 21, &network)?;
        push_u16_field(&mut output, 22, self.secret_visibility as u16)?;

        let mut policy = Vec::new();
        policy.extend_from_slice(&self.trusted_policy.repository_id.to_be_bytes());
        push_length_prefixed(&mut policy, self.trusted_policy.repository_name.as_bytes())?;
        policy.extend_from_slice(&self.trusted_policy.version.to_be_bytes());
        policy.extend_from_slice(&self.trusted_policy.sha256);
        push_field(&mut output, 23, &policy)?;

        push_u64_field(&mut output, 24, self.expires_at_utc_ms)?;
        push_u64_field(&mut output, 25, self.trust_epoch)?;
        Ok(output)
    }

    /// SHA-256 over the complete canonical document and a schema-specific domain.
    pub(crate) fn digest(&self) -> Result<[u8; 32], DocumentError> {
        let bytes = self.canonical_bytes()?;
        let result = digest(&SHA256, &bytes);
        let mut output = [0_u8; 32];
        output.copy_from_slice(result.as_ref());
        Ok(output)
    }

    pub(crate) fn digest_hex(&self) -> Result<String, DocumentError> {
        let digest = self.digest()?;
        let mut output = String::with_capacity(64);
        const HEX: &[u8; 16] = b"0123456789abcdef";
        for byte in digest {
            output.push(char::from(HEX[(byte >> 4) as usize]));
            output.push(char::from(HEX[(byte & 0x0f) as usize]));
        }
        Ok(output)
    }
}

fn validate_budgets(
    budgets: &AuthorizationBudgets,
    operations: &BTreeSet<AuthorizedOperation>,
) -> Result<(), DocumentError> {
    if budgets.per_operation.len() != operations.len() {
        return Err(DocumentError::InvalidBudgets);
    }
    let mut total = 0_u64;
    for (operation, limit) in &budgets.per_operation {
        if !operations.contains(operation) {
            return Err(DocumentError::InvalidBudgets);
        }
        total = total
            .checked_add(*limit)
            .ok_or(DocumentError::InvalidBudgets)?;
    }
    if total > budgets.total_operations || budgets.max_patch_bytes > budgets.output_bytes {
        return Err(DocumentError::InvalidBudgets);
    }
    Ok(())
}

fn validate_identifier(value: &str) -> Result<(), DocumentError> {
    if value.is_empty()
        || value.len() > MAX_IDENTIFIER_BYTES
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-_.:/@".contains(&byte))
        || value == "."
        || value == ".."
        || value.starts_with('/')
        || value.ends_with('/')
        || value.contains("//")
    {
        return Err(DocumentError::InvalidIdentifier);
    }
    Ok(())
}

fn is_code_point_in_ranges(value: char, ranges: &[(u32, u32)]) -> bool {
    let code_point = value as u32;
    ranges
        .iter()
        .any(|(start, end)| (*start..=*end).contains(&code_point))
}

pub(crate) fn is_display_unsafe_format_character(value: char) -> bool {
    is_code_point_in_ranges(value, UNICODE_17_DEFAULT_IGNORABLE_RANGES)
        || is_code_point_in_ranges(value, UNICODE_17_EXTRA_FORMAT_CONTROL_RANGES)
}

fn validate_text(value: &str) -> Result<(), DocumentError> {
    if value.trim().is_empty()
        || value.len() > MAX_SUMMARY_BYTES
        || value.chars().any(|character| {
            character.is_control() || is_display_unsafe_format_character(character)
        })
    {
        return Err(DocumentError::InvalidText);
    }
    Ok(())
}

fn validate_repository_identity(identity: &RepositoryIdentity) -> Result<(), DocumentError> {
    if identity.repository_id == 0 {
        return Err(DocumentError::InvalidRepository);
    }
    validate_repository_name(&identity.repository_name)
}

fn validate_repository_name(value: &str) -> Result<(), DocumentError> {
    if value.len() > MAX_REPOSITORY_NAME_BYTES || !value.is_ascii() {
        return Err(DocumentError::InvalidRepository);
    }
    let mut parts = value.split('/');
    let owner = parts.next().unwrap_or_default();
    let repository = parts.next().unwrap_or_default();
    let valid_part = |part: &str| {
        !part.is_empty()
            && part != "."
            && part != ".."
            && part
                .as_bytes()
                .first()
                .is_some_and(u8::is_ascii_alphanumeric)
            && part
                .as_bytes()
                .last()
                .is_some_and(u8::is_ascii_alphanumeric)
            && !part.contains("..")
            && part
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"-_.".contains(&byte))
    };
    if parts.next().is_some() || !valid_part(owner) || !valid_part(repository) {
        return Err(DocumentError::InvalidRepository);
    }
    Ok(())
}

fn validate_commit(value: &str) -> Result<(), DocumentError> {
    if !matches!(value.len(), 40 | 64)
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Err(DocumentError::InvalidCommit);
    }
    Ok(())
}

fn validate_branch_ref(value: &str) -> Result<(), DocumentError> {
    if value.len() > MAX_BRANCH_REF_BYTES {
        return Err(DocumentError::InvalidBranchRef);
    }
    let Some(name) = value.strip_prefix("refs/heads/") else {
        return Err(DocumentError::InvalidBranchRef);
    };
    if name.is_empty()
        || name.ends_with('/')
        || name.ends_with('.')
        || name.contains("..")
        || name.contains("@{")
        || name.contains("//")
        || name
            .split('/')
            .any(|part| part.is_empty() || part.starts_with('.') || part.ends_with(".lock"))
        || !name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"-_./".contains(&byte))
    {
        return Err(DocumentError::InvalidBranchRef);
    }
    Ok(())
}

fn validate_allowed_paths(paths: &BTreeSet<String>) -> Result<(), DocumentError> {
    if paths.len() > MAX_PATHS {
        return Err(DocumentError::TooManyPaths);
    }

    let mut total_bytes = 0usize;
    let mut canonical_prefixes = BTreeMap::<String, String>::new();
    for path in paths {
        total_bytes = total_bytes
            .checked_add(path.len())
            .filter(|total| *total <= MAX_ALLOWED_PATH_BYTES)
            .ok_or(DocumentError::TooManyPaths)?;
        validate_path(path)?;

        let mut prefix = String::new();
        for component in path.split('/') {
            if !prefix.is_empty() {
                prefix.push('/');
            }
            prefix.push_str(component);
            let folded = prefix.to_ascii_lowercase();
            match canonical_prefixes.get(&folded) {
                Some(existing) if existing != &prefix => {
                    return Err(DocumentError::InvalidPath);
                }
                Some(_) => {}
                None => {
                    canonical_prefixes.insert(folded, prefix.clone());
                }
            }
        }
    }
    Ok(())
}

fn validate_path(value: &str) -> Result<(), DocumentError> {
    if value.is_empty()
        || value.len() > MAX_PATH_BYTES
        || value.starts_with('/')
        || value.ends_with('/')
        || !value.is_ascii()
    {
        return Err(DocumentError::InvalidPath);
    }

    let mut component_count = 0usize;
    for component in value.split('/') {
        component_count += 1;
        if component_count > MAX_PATH_COMPONENTS
            || component.is_empty()
            || component.len() > MAX_PATH_COMPONENT_BYTES
            || component == "."
            || component == ".."
            || component.ends_with('.')
            || component.ends_with(' ')
            || component.eq_ignore_ascii_case(".git")
            || is_windows_device_name(component)
            || component.bytes().any(|byte| {
                byte <= 0x1f
                    || byte == 0x7f
                    || matches!(byte, b'<' | b'>' | b':' | b'"' | b'\\' | b'|' | b'?' | b'*')
            })
        {
            return Err(DocumentError::InvalidPath);
        }
    }
    Ok(())
}

fn is_windows_device_name(component: &str) -> bool {
    let stem = component.split('.').next().unwrap_or(component);
    if ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"]
        .iter()
        .any(|reserved| stem.eq_ignore_ascii_case(reserved))
    {
        return true;
    }

    let bytes = stem.as_bytes();
    bytes.len() == 4
        && (stem[..3].eq_ignore_ascii_case("COM") || stem[..3].eq_ignore_ascii_case("LPT"))
        && matches!(bytes[3], b'1'..=b'9')
}

fn validate_dns_name(value: &str) -> Result<(), DocumentError> {
    if value.is_empty()
        || value.len() > 253
        || !value.is_ascii()
        || value != value.to_ascii_lowercase()
        || value.parse::<std::net::Ipv4Addr>().is_ok()
    {
        return Err(DocumentError::InvalidNetworkPolicy);
    }
    let labels: Vec<&str> = value.split('.').collect();
    if labels.len() < 2
        || labels.iter().any(|label| {
            label.is_empty()
                || label.len() > 63
                || label.starts_with('-')
                || label.ends_with('-')
                || !label
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
        })
    {
        return Err(DocumentError::InvalidNetworkPolicy);
    }
    Ok(())
}

fn push_count(output: &mut Vec<u8>, count: usize) -> Result<(), DocumentError> {
    let count = u32::try_from(count).map_err(|_| DocumentError::EncodingOverflow)?;
    output.extend_from_slice(&count.to_be_bytes());
    Ok(())
}

fn push_length_prefixed(output: &mut Vec<u8>, value: &[u8]) -> Result<(), DocumentError> {
    let length = u32::try_from(value.len()).map_err(|_| DocumentError::EncodingOverflow)?;
    output.extend_from_slice(&length.to_be_bytes());
    output.extend_from_slice(value);
    Ok(())
}

fn push_field(output: &mut Vec<u8>, tag: u16, value: &[u8]) -> Result<(), DocumentError> {
    output.extend_from_slice(&tag.to_be_bytes());
    push_length_prefixed(output, value)
}

fn push_string_field(output: &mut Vec<u8>, tag: u16, value: &str) -> Result<(), DocumentError> {
    push_field(output, tag, value.as_bytes())
}

fn push_u16_field(output: &mut Vec<u8>, tag: u16, value: u16) -> Result<(), DocumentError> {
    push_field(output, tag, &value.to_be_bytes())
}

fn push_u64_field(output: &mut Vec<u8>, tag: u16, value: u64) -> Result<(), DocumentError> {
    push_field(output, tag, &value.to_be_bytes())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PrincipalState {
    Unenrolled,
    Active,
    Revoked,
}

impl PrincipalState {
    pub(crate) fn can_transition_to(self, next: Self) -> bool {
        matches!(
            (self, next),
            (Self::Unenrolled, Self::Active) | (Self::Active, Self::Revoked)
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CredentialState {
    PendingRegistration,
    Active,
    Revoked,
}

impl CredentialState {
    pub(crate) fn can_transition_to(self, next: Self) -> bool {
        matches!(
            (self, next),
            (Self::PendingRegistration, Self::Active)
                | (Self::PendingRegistration, Self::Revoked)
                | (Self::Active, Self::Revoked)
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ChallengeState {
    Created,
    AssertionVerified,
    Consumed,
    Expired,
    Invalidated,
}

impl ChallengeState {
    pub(crate) fn can_transition_to(self, next: Self) -> bool {
        matches!(
            (self, next),
            (Self::Created, Self::AssertionVerified)
                | (Self::Created, Self::Expired)
                | (Self::Created, Self::Invalidated)
                | (Self::AssertionVerified, Self::Consumed)
                | (Self::AssertionVerified, Self::Expired)
                | (Self::AssertionVerified, Self::Invalidated)
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AuthorizationEventState {
    Verified,
    Consumed,
}

impl AuthorizationEventState {
    pub(crate) fn can_transition_to(self, next: Self) -> bool {
        matches!((self, next), (Self::Verified, Self::Consumed))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum GrantState {
    Created,
    Active,
    Revoked,
    Expired,
}

impl GrantState {
    pub(crate) fn can_transition_to(self, next: Self) -> bool {
        matches!(
            (self, next),
            (Self::Created, Self::Active)
                | (Self::Created, Self::Revoked)
                | (Self::Created, Self::Expired)
                | (Self::Active, Self::Revoked)
                | (Self::Active, Self::Expired)
        )
    }
}

pub(crate) fn next_trust_epoch(current: u64) -> Option<u64> {
    if current == 0 {
        return None;
    }
    current.checked_add(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> AuthorizationDocument {
        AuthorizationDocument {
            request_id: "req-01".into(),
            principal_id: "maintainer-01".into(),
            host_id: "host-alice-key".into(),
            coordinator_audience: "guardian-host:host-alice-key:coordinator".into(),
            purpose: AuthorizationPurpose::EngineeringTask,
            task_id: "task-01".into(),
            task_summary: "Prepare a bounded engineering change".into(),
            subject_id: "syntra-guardian".into(),
            base_repository: RepositoryIdentity {
                repository_id: 123_456,
                repository_name: "gd2bk1ng/syntra_guardian".into(),
            },
            candidate_repository: RepositoryIdentity {
                repository_id: 654_321,
                repository_name: "gd2bk1ng/syntra_guardian-fork".into(),
            },
            base_commit: "0123456789abcdef0123456789abcdef01234567".into(),
            candidate_commit: "89abcdef0123456789abcdef0123456789abcdef".into(),
            base_ref: "refs/heads/main".into(),
            candidate_ref: "refs/heads/implementation/example".into(),
            operations: BTreeSet::from([
                AuthorizedOperation::InspectSnapshot,
                AuthorizedOperation::EvaluatePolicy,
            ]),
            allowed_paths: BTreeSet::from(["docs/PHASE_B.md".into(), "src/lib.rs".into()]),
            budgets: AuthorizationBudgets {
                total_operations: 5,
                per_operation: std::collections::BTreeMap::from([
                    (AuthorizedOperation::InspectSnapshot, 3),
                    (AuthorizedOperation::EvaluatePolicy, 2),
                ]),
                input_bytes: 65_536,
                output_bytes: 32_768,
                execution_units: 10,
                max_retries: 2,
                max_patch_bytes: 16_384,
            },
            network_egress: NetworkEgress::AllowListed(BTreeSet::from([
                "api.github.com".into(),
                "github.com".into(),
            ])),
            secret_visibility: SecretVisibility::MetadataOnly,
            trusted_policy: TrustedPolicyIdentity {
                repository_id: 123_456,
                repository_name: "gd2bk1ng/syntra_guardian".into(),
                version: 1,
                sha256: [0x5a; 32],
            },
            expires_at_utc_ms: 1_800_000_000_000,
            trust_epoch: 7,
        }
    }

    #[test]
    fn task_summary_rejects_bidi_controls_and_unicode_17_default_ignorables() {
        // Explicit B8 regression values: RLO, bidi isolates, ZWSP, and a
        // non-default-ignorable Unicode 17 format control (U+06DD).
        for code_point in [0x202E, 0x2066, 0x2067, 0x2068, 0x2069, 0x200B, 0x06DD] {
            let character =
                char::from_u32(code_point).expect("reviewed Unicode format-control scalar");
            let mut document = fixture();
            document.task_summary = format!("trusted scope {character} untrusted text");
            assert_eq!(
                document.validate(),
                Err(DocumentError::InvalidText),
                "display control U+{code_point:04X} must be rejected"
            );
            assert_eq!(
                document.canonical_bytes(),
                Err(DocumentError::InvalidText),
                "invalid summary must not reach canonical encoding"
            );
        }

        // Exercise the start, middle, and end of every pinned Unicode 17.0
        // default-ignorable/extra-format range so future edits cannot silently
        // narrow the security boundary.
        for (start, end) in UNICODE_17_DEFAULT_IGNORABLE_RANGES
            .iter()
            .chain(UNICODE_17_EXTRA_FORMAT_CONTROL_RANGES.iter())
        {
            let midpoint = start + (end - start) / 2;
            for code_point in [*start, midpoint, *end] {
                let character = char::from_u32(code_point)
                    .expect("Unicode property range contains scalar values");
                let mut document = fixture();
                document.task_summary = format!("summary{character}suffix");
                assert_eq!(
                    document.validate(),
                    Err(DocumentError::InvalidText),
                    "Unicode 17 format/default-ignorable U+{code_point:04X} must be rejected"
                );
            }
        }
    }

    #[test]
    fn task_summary_preserves_exact_allowed_unicode_bytes_without_normalization() {
        let combining_acute = char::from_u32(0x0301).expect("combining acute accent");
        let decomposed = format!("Review café e{combining_acute}, Ελληνικά, 日本語, and 🚀");
        let precomposed = "Review café é, Ελληνικά, 日本語, and 🚀";
        let mut document = fixture();
        document.task_summary = decomposed.clone();

        assert_eq!(document.validate(), Ok(()));
        let encoded = document
            .canonical_bytes()
            .expect("ordinary Unicode summary remains valid");
        assert!(
            encoded
                .windows(decomposed.len())
                .any(|window| window == decomposed.as_bytes()),
            "canonical encoding must retain the exact accepted UTF-8 bytes"
        );

        let first_digest = document.digest().expect("accepted summary digest");
        let repeated_digest = document.digest().expect("repeat digest");
        assert_eq!(first_digest, repeated_digest);

        document.task_summary = precomposed.to_owned();
        assert_eq!(document.validate(), Ok(()));
        assert_ne!(
            first_digest,
            document.digest().expect("distinct exact-byte digest"),
            "canonical encoding must not normalize visually equivalent text"
        );
    }

    #[test]
    fn canonical_bytes_and_digest_are_deterministic() {
        let document = fixture();
        let first = document.canonical_bytes().expect("canonical bytes");
        let second = document.canonical_bytes().expect("canonical bytes");
        assert_eq!(first, second);
        assert_eq!(first, document.clone().canonical_bytes().expect("clone"));
        assert_eq!(first.len(), 763);
        assert_eq!(
            document.digest_hex().expect("fixed vector digest"),
            "947bfb42f9c38d155287bd78866d0e65ac1bb12fd0940fe23f101406b19bba53"
        );
        assert_eq!(document.digest().expect("digest").len(), 32);
        assert_eq!(document.digest_hex().expect("hex").len(), 64);
        assert!(
            document
                .digest_hex()
                .expect("hex")
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        );
        assert!(first.starts_with(DOMAIN_SEPARATOR));
        assert!(first.ends_with(&7_u64.to_be_bytes()));
    }

    #[test]
    fn every_authority_bearing_field_changes_the_digest() {
        let baseline = fixture().digest().expect("baseline");
        let mut variants = Vec::new();

        macro_rules! changed {
            ($field:ident, $value:expr) => {{
                let mut document = fixture();
                document.$field = $value;
                variants.push(document);
            }};
        }

        changed!(request_id, "req-02".into());
        changed!(principal_id, "maintainer-02".into());
        changed!(host_id, "host-other".into());
        changed!(
            coordinator_audience,
            "guardian-host:other:coordinator".into()
        );
        changed!(purpose, AuthorizationPurpose::ReviewSimulation);
        changed!(task_id, "task-02".into());
        changed!(task_summary, "Different displayed task summary".into());
        changed!(subject_id, "other-subject".into());
        {
            let mut document = fixture();
            document.base_repository.repository_id = 123_457;
            document.trusted_policy.repository_id = 123_457;
            variants.push(document);
        }
        {
            let mut document = fixture();
            document.base_repository.repository_name = "other/repository".into();
            document.trusted_policy.repository_name = "other/repository".into();
            variants.push(document);
        }
        changed!(
            base_commit,
            "1123456789abcdef0123456789abcdef01234567".into()
        );
        {
            let mut document = fixture();
            document.candidate_repository.repository_id = 654_322;
            variants.push(document);
        }
        {
            let mut document = fixture();
            document.candidate_repository.repository_name = "other/repository".into();
            variants.push(document);
        }
        changed!(
            candidate_commit,
            "99abcdef0123456789abcdef0123456789abcdef".into()
        );
        changed!(base_ref, "refs/heads/release".into());
        changed!(candidate_ref, "refs/heads/other".into());
        {
            let mut document = fixture();
            document.operations = BTreeSet::from([AuthorizedOperation::InspectSnapshot]);
            document.budgets.per_operation =
                std::collections::BTreeMap::from([(AuthorizedOperation::InspectSnapshot, 3)]);
            variants.push(document);
        }
        changed!(allowed_paths, BTreeSet::from(["src/main.rs".into()]));
        changed!(
            budgets,
            AuthorizationBudgets {
                total_operations: 4,
                per_operation: std::collections::BTreeMap::from([
                    (AuthorizedOperation::InspectSnapshot, 2),
                    (AuthorizedOperation::EvaluatePolicy, 2),
                ]),
                input_bytes: 65_536,
                output_bytes: 32_768,
                execution_units: 10,
                max_retries: 2,
                max_patch_bytes: 16_384,
            }
        );
        changed!(network_egress, NetworkEgress::Denied);
        changed!(secret_visibility, SecretVisibility::None);
        {
            let mut document = fixture();
            document.trusted_policy.version = 2;
            variants.push(document);
        }
        {
            let mut document = fixture();
            document.trusted_policy.sha256 = [0x5b; 32];
            variants.push(document);
        }
        {
            let mut document = fixture();
            document.budgets.total_operations += 1;
            variants.push(document);
        }
        {
            let mut document = fixture();
            document
                .budgets
                .per_operation
                .insert(AuthorizedOperation::InspectSnapshot, 2);
            variants.push(document);
        }
        {
            let mut document = fixture();
            document.budgets.input_bytes += 1;
            variants.push(document);
        }
        {
            let mut document = fixture();
            document.budgets.output_bytes += 1;
            variants.push(document);
        }
        {
            let mut document = fixture();
            document.budgets.execution_units += 1;
            variants.push(document);
        }
        {
            let mut document = fixture();
            document.budgets.max_retries += 1;
            variants.push(document);
        }
        {
            let mut document = fixture();
            document.budgets.max_patch_bytes += 1;
            variants.push(document);
        }
        {
            let mut document = fixture();
            document.network_egress = NetworkEgress::AllowListed(BTreeSet::from([
                "api.github.com".into(),
                "other.example".into(),
            ]));
            variants.push(document);
        }
        changed!(expires_at_utc_ms, 1_800_000_000_001);
        changed!(trust_epoch, 8);

        assert_eq!(variants.len(), 33);
        for variant in variants {
            assert_ne!(baseline, variant.digest().expect("variant digest"));
        }
    }

    #[test]
    fn set_order_does_not_change_canonical_bytes() {
        let mut left = fixture();
        left.allowed_paths = BTreeSet::from(["a/file".into(), "b/file".into()]);
        left.network_egress =
            NetworkEgress::AllowListed(BTreeSet::from(["a.example".into(), "b.example".into()]));
        let mut right = fixture();
        right.allowed_paths = BTreeSet::from(["b/file".into(), "a/file".into()]);
        right.network_egress =
            NetworkEgress::AllowListed(BTreeSet::from(["b.example".into(), "a.example".into()]));
        assert_eq!(
            left.canonical_bytes().expect("left"),
            right.canonical_bytes().expect("right")
        );

        let mut map_order_a = fixture();
        map_order_a.budgets.per_operation = std::collections::BTreeMap::from([
            (AuthorizedOperation::InspectSnapshot, 3),
            (AuthorizedOperation::EvaluatePolicy, 2),
        ]);
        let mut map_order_b = fixture();
        map_order_b.budgets.per_operation = std::collections::BTreeMap::from([
            (AuthorizedOperation::EvaluatePolicy, 2),
            (AuthorizedOperation::InspectSnapshot, 3),
        ]);
        assert_eq!(
            map_order_a.canonical_bytes().expect("map A"),
            map_order_b.canonical_bytes().expect("map B")
        );
    }

    #[test]
    fn invalid_or_ambiguous_authority_fields_are_rejected() {
        let mut document = fixture();
        document.allowed_paths = BTreeSet::from(["../escape".into()]);
        assert_eq!(document.validate(), Err(DocumentError::InvalidPath));

        let mut document = fixture();
        document.allowed_paths = BTreeSet::from(["src//main.rs".into()]);
        assert_eq!(document.validate(), Err(DocumentError::InvalidPath));

        let mut document = fixture();
        document.allowed_paths = BTreeSet::from(["src\\main.rs".into()]);
        assert_eq!(document.validate(), Err(DocumentError::InvalidPath));

        let mut document = fixture();
        document.allowed_paths = BTreeSet::from(["src/é.rs".into()]);
        assert_eq!(document.validate(), Err(DocumentError::InvalidPath));

        let mut document = fixture();
        document.base_ref = "main".into();
        assert_eq!(document.validate(), Err(DocumentError::InvalidBranchRef));

        let mut document = fixture();
        document.base_commit = document.base_commit.to_uppercase();
        assert_eq!(document.validate(), Err(DocumentError::InvalidCommit));

        let mut document = fixture();
        document.network_egress =
            NetworkEgress::AllowListed(BTreeSet::from(["API.GITHUB.COM".into()]));
        assert_eq!(
            document.validate(),
            Err(DocumentError::InvalidNetworkPolicy)
        );

        let mut document = fixture();
        document.network_egress = NetworkEgress::AllowListed(BTreeSet::from(["192.0.2.1".into()]));
        assert_eq!(
            document.validate(),
            Err(DocumentError::InvalidNetworkPolicy),
            "IPv4 literals are not DNS names"
        );
    }

    #[test]
    fn portable_path_namespace_matches_capability_coordinator() {
        for invalid_path in [
            ".git/config",
            "src/.Git/config",
            "CON.txt",
            "nested/Lpt9.log",
            "component./file",
            "component /file ",
            "bad<name>/file",
            "bad>name/file",
            "bad|name/file",
            r#"bad"name/file"#,
        ] {
            let mut document = fixture();
            document.allowed_paths = BTreeSet::from([invalid_path.into()]);
            assert_eq!(
                document.validate(),
                Err(DocumentError::InvalidPath),
                "path should be rejected: {invalid_path:?}"
            );
        }

        let mut document = fixture();
        document.allowed_paths = BTreeSet::from(["Src/lib.rs".into(), "src/tests.rs".into()]);
        assert_eq!(document.validate(), Err(DocumentError::InvalidPath));

        let mut document = fixture();
        document.allowed_paths = BTreeSet::from(["a".repeat(MAX_PATH_BYTES + 1)]);
        assert_eq!(document.validate(), Err(DocumentError::InvalidPath));

        let mut document = fixture();
        document.allowed_paths = BTreeSet::from(["a".repeat(MAX_PATH_COMPONENT_BYTES + 1)]);
        assert_eq!(document.validate(), Err(DocumentError::InvalidPath));

        let mut document = fixture();
        document.allowed_paths =
            BTreeSet::from([std::iter::repeat_n("a", MAX_PATH_COMPONENTS + 1)
                .collect::<Vec<_>>()
                .join("/")]);
        assert_eq!(document.validate(), Err(DocumentError::InvalidPath));

        let mut document = fixture();
        document.allowed_paths = (0..=MAX_PATHS)
            .map(|index| format!("directory-{index}/file.rs"))
            .collect();
        assert_eq!(document.validate(), Err(DocumentError::TooManyPaths));

        let mut document = fixture();
        document.allowed_paths = BTreeSet::from(["directory with spaces/file.rs".into()]);
        assert_eq!(document.validate(), Ok(()), "interior spaces remain valid");
    }

    #[test]
    fn budget_coverage_and_overflow_are_rejected() {
        let mut document = fixture();
        document
            .budgets
            .per_operation
            .remove(&AuthorizedOperation::EvaluatePolicy);
        assert_eq!(document.validate(), Err(DocumentError::InvalidBudgets));

        let mut document = fixture();
        document.budgets.total_operations = 4;
        assert_eq!(document.validate(), Err(DocumentError::InvalidBudgets));

        let mut document = fixture();
        document
            .budgets
            .per_operation
            .insert(AuthorizedOperation::InspectSnapshot, u64::MAX);
        assert_eq!(document.validate(), Err(DocumentError::InvalidBudgets));

        let mut document = fixture();
        document.budgets.max_patch_bytes = document.budgets.output_bytes + 1;
        assert_eq!(document.validate(), Err(DocumentError::InvalidBudgets));
    }

    #[test]
    fn policy_identity_must_match_the_authorized_repository() {
        let mut document = fixture();
        document.trusted_policy.repository_id += 1;
        assert_eq!(
            document.validate(),
            Err(DocumentError::InvalidPolicyIdentity)
        );
    }

    #[test]
    fn state_machines_reject_skips_replays_and_terminal_state_revival() {
        assert!(PrincipalState::Unenrolled.can_transition_to(PrincipalState::Active));
        assert!(!PrincipalState::Revoked.can_transition_to(PrincipalState::Active));
        assert!(CredentialState::PendingRegistration.can_transition_to(CredentialState::Active));
        assert!(!CredentialState::Revoked.can_transition_to(CredentialState::Active));
        assert!(ChallengeState::Created.can_transition_to(ChallengeState::AssertionVerified));
        assert!(ChallengeState::AssertionVerified.can_transition_to(ChallengeState::Consumed));
        assert!(!ChallengeState::Created.can_transition_to(ChallengeState::Consumed));
        assert!(!ChallengeState::Consumed.can_transition_to(ChallengeState::Consumed));
        assert!(
            AuthorizationEventState::Verified.can_transition_to(AuthorizationEventState::Consumed)
        );
        assert!(
            !AuthorizationEventState::Consumed.can_transition_to(AuthorizationEventState::Verified)
        );
        assert!(GrantState::Created.can_transition_to(GrantState::Active));
        assert!(!GrantState::Revoked.can_transition_to(GrantState::Active));
        assert!(!GrantState::Expired.can_transition_to(GrantState::Revoked));
    }

    #[test]
    fn trust_epoch_advances_once_and_never_wraps() {
        assert_eq!(next_trust_epoch(7), Some(8));
        assert_eq!(next_trust_epoch(0), None);
        assert_eq!(next_trust_epoch(u64::MAX), None);
    }
}
