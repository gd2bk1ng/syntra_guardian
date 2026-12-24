//! Syntra Guardian's foundational domain types.
//!
//! This crate does not execute pull-request code or enforce host security
//! controls. GitHub data is treated as untrusted input and review results are
//! advisory evidence for a human maintainer.

pub mod policy;
pub mod policy_evaluation;
pub mod policy_loader;
pub mod report_v2;
pub mod review;

// Process-local challenge lifecycle primitive: deliberately not wired into
// WebAuthn ingress, authorization, CLI, or durable grant issuance.
#[allow(dead_code)]
mod syntrakey_challenge;

// Canonical authorization model: deliberately not wired into authorization or CLI paths.
#[allow(dead_code)]
mod authorization_document;

// Test-only prototype: intentionally absent from production builds and CLI paths.
#[cfg(test)]
#[allow(dead_code)]
mod agent_capability;

/// The origin claimed for a policy revision.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PolicyOrigin {
    /// A policy revision selected from the trusted base revision.
    BaseRevision,
    /// A policy revision supplied by the pull request under review.
    PullRequest,
}

/// Provenance metadata for the policy revision used in an evaluation.
///
/// A valid commit identifier and BaseRevision origin are necessary metadata,
/// but do not independently prove that the base branch is protected or trusted.
/// The GitHub host adapter must establish that fact.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolicyProvenance {
    pub commit: String,
    pub origin: PolicyOrigin,
}

impl PolicyProvenance {
    /// Validate identifier shape and reject policy sourced from the reviewed PR.
    pub fn validate(&self) -> Result<(), ProvenanceError> {
        if self.origin == PolicyOrigin::PullRequest {
            return Err(ProvenanceError::UntrustedOrigin);
        }
        let valid_length = matches!(self.commit.len(), 40 | 64);
        let valid_hex = self.commit.bytes().all(|byte| byte.is_ascii_hexdigit());
        if !valid_length || !valid_hex {
            return Err(ProvenanceError::InvalidCommitIdentifier);
        }
        Ok(())
    }
}

/// Errors found while validating policy provenance metadata.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProvenanceError {
    UntrustedOrigin,
    InvalidCommitIdentifier,
}

/// Overall state of one deterministic check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckStatus {
    Passed,
    Failed,
    NotEvaluated,
}

/// Severity assigned to a review finding.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FindingSeverity {
    Informational,
    Warning,
    Error,
}

/// A concise, evidence-oriented review finding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub rule_id: String,
    pub severity: FindingSeverity,
    pub title: String,
    pub detail: String,
}

/// Result of one named check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckResult {
    pub check_id: String,
    pub status: CheckStatus,
    pub summary: String,
}

/// A report keeps check outcomes separate from findings and provenance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvaluationReport {
    pub policy: Result<PolicyProvenance, ProvenanceError>,
    pub checks: Vec<CheckResult>,
    pub findings: Vec<Finding>,
}

impl EvaluationReport {
    /// A report is complete only when policy provenance validates and no check
    /// remains unevaluated.
    pub fn is_complete(&self) -> bool {
        self.policy
            .as_ref()
            .is_ok_and(|policy| policy.validate().is_ok())
            && self
                .checks
                .iter()
                .all(|check| check.status != CheckStatus::NotEvaluated)
    }
}
