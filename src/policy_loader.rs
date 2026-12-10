//! Exact-base Git object retrieval for trusted target policy.
//!
//! The caller supplies the host-controlled trust decision and a bounded JSON
//! transport. This module never follows refs, URLs, or paths supplied by the
//! target policy or pull-request head.

use base64::{Engine as _, engine::general_purpose::STANDARD};
use ring::digest::{Context, SHA1_FOR_LEGACY_USE_ONLY, SHA256, digest};
use serde::Deserialize;
use serde_json::Value;

use crate::policy::{MAX_POLICY_BYTES, MAX_POLICY_PATH_COMPONENTS, TrustedRepository};

const MAX_ENCODED_BLOB_OVERHEAD: usize = 4096;

/// Git object format reported by GitHub's repository hash-algorithm endpoint.
/// Object-ID length is validated against this explicit value, never used to
/// infer the repository's hash algorithm.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GitObjectFormat {
    Sha1,
    Sha256,
}

impl GitObjectFormat {
    pub fn parse(value: &str) -> Result<Self, String> {
        match value {
            "sha1" => Ok(Self::Sha1),
            "sha256" => Ok(Self::Sha256),
            _ => Err("GitHub returned an unsupported repository hash algorithm".to_owned()),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Sha1 => "sha1",
            Self::Sha256 => "sha256",
        }
    }

    fn object_id_length(self) -> usize {
        match self {
            Self::Sha1 => 40,
            Self::Sha256 => 64,
        }
    }
}

/// Canonical repository identity bound to a trusted numeric GitHub repository ID.
///
/// Construct this only from the canonical `repository.id` and `repository.full_name`
/// fields returned in trusted GitHub pull-request metadata. This validates their
/// binding to the host allowlist; it does not itself perform network authentication.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedRepositoryIdentity {
    repository_id: u64,
    full_name: String,
}

impl VerifiedRepositoryIdentity {
    pub fn from_pull_request_metadata(
        metadata_repository_id: u64,
        metadata_repository_full_name: &str,
        trusted_repository: &TrustedRepository,
    ) -> Result<Self, String> {
        validate_repository_full_name(metadata_repository_full_name)?;
        if metadata_repository_id == 0
            || metadata_repository_id != trusted_repository.repository_id()
        {
            return Err(
                "pull request repository ID does not match the trusted repository".to_owned(),
            );
        }
        Ok(Self {
            repository_id: metadata_repository_id,
            full_name: metadata_repository_full_name.to_owned(),
        })
    }

    pub fn repository_id(&self) -> u64 {
        self.repository_id
    }

    pub fn full_name(&self) -> &str {
        &self.full_name
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedPolicySource {
    repository_id: u64,
    repository_full_name: String,
    base_ref: String,
    commit_sha: String,
    policy_path: String,
    max_policy_bytes: usize,
    blob_sha: String,
    git_object_format: GitObjectFormat,
    content_sha256: String,
    bytes: Vec<u8>,
}

impl VerifiedPolicySource {
    pub fn repository_id(&self) -> u64 {
        self.repository_id
    }
    pub fn repository_full_name(&self) -> &str {
        &self.repository_full_name
    }
    pub fn base_ref(&self) -> &str {
        &self.base_ref
    }
    pub fn max_policy_bytes(&self) -> usize {
        self.max_policy_bytes
    }
    pub fn commit_sha(&self) -> &str {
        &self.commit_sha
    }
    pub fn policy_path(&self) -> &str {
        &self.policy_path
    }
    pub fn blob_sha(&self) -> &str {
        &self.blob_sha
    }
    pub fn git_object_format(&self) -> GitObjectFormat {
        self.git_object_format
    }
    pub fn content_sha256(&self) -> &str {
        &self.content_sha256
    }
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}

#[derive(Debug, Deserialize)]
struct CommitObject {
    sha: String,
    tree: GitObjectReference,
}

#[derive(Debug, Deserialize)]
struct GitObjectReference {
    sha: String,
}

#[derive(Debug, Deserialize)]
struct TreeObject {
    sha: String,
    truncated: bool,
    tree: Vec<TreeEntry>,
}

#[derive(Debug, Deserialize)]
struct TreeEntry {
    path: String,
    mode: String,
    #[serde(rename = "type")]
    object_type: String,
    sha: String,
    size: Option<u64>,
}

#[derive(Debug, Deserialize)]
struct BlobObject {
    sha: String,
    size: u64,
    encoding: String,
    content: String,
}

/// Retrieve one policy blob from the exact PR base commit.
///
/// The supplied fetch_json callback must perform bounded HTTPS GET requests
/// with redirects disabled, finite timeouts, and no response-body disclosure.
/// It receives only URLs constructed here from validated repository and Git
/// object identifiers.
pub fn load_from_github_base<F>(
    repository_identity: &VerifiedRepositoryIdentity,
    trusted_repository: &TrustedRepository,
    base_ref: &str,
    object_format: GitObjectFormat,
    base_sha: &str,
    mut fetch_json: F,
) -> Result<VerifiedPolicySource, String>
where
    F: FnMut(&str) -> Result<Value, String>,
{
    if repository_identity.repository_id != trusted_repository.repository_id() {
        return Err(
            "verified repository identity does not match the trusted repository".to_owned(),
        );
    }
    validate_repository_full_name(repository_identity.full_name())?;
    if !valid_object_id(base_sha, object_format) {
        return Err("pull request base commit identifier is malformed".to_owned());
    }
    if !trusted_repository.allows_base_ref(base_ref) {
        return Err("base ref is not allowed by the selected trusted repository entry".to_owned());
    }
    let max_bytes = trusted_repository.max_policy_bytes();
    if max_bytes == 0 || max_bytes > MAX_POLICY_BYTES {
        return Err("trusted policy byte limit is outside the compiled-in bound".to_owned());
    }

    // Resolve each configured path component through one Git tree request.
    // Check the traversal bound before the first network request, even though
    // TrustConfig already enforces the same invariant at its public boundary.
    let components: Vec<_> = trusted_repository.policy_path().split('/').collect();
    if components.len() > MAX_POLICY_PATH_COMPONENTS
        || components.iter().any(|component| component.is_empty())
    {
        return Err("trusted policy path exceeds its component-count bound".to_owned());
    }

    let base_url = format!(
        "https://api.github.com/repos/{}/git",
        repository_identity.full_name()
    );
    let commit_url = format!("{base_url}/commits/{base_sha}");
    let commit: CommitObject = decode_response(fetch_json(&commit_url)?)?;
    if commit.sha != base_sha || !valid_object_id(&commit.tree.sha, object_format) {
        return Err("GitHub commit response does not match the requested base revision".to_owned());
    }

    let mut tree_sha = commit.tree.sha;
    let mut final_blob: Option<(String, u64)> = None;

    for (index, component) in components.iter().enumerate() {
        let tree_url = format!("{base_url}/trees/{tree_sha}");
        let tree: TreeObject = decode_response(fetch_json(&tree_url)?)?;
        if tree.sha != tree_sha || tree.truncated {
            return Err("GitHub returned a mismatched or truncated policy tree".to_owned());
        }

        let mut matching = tree.tree.iter().filter(|entry| entry.path == *component);
        let entry = matching
            .next()
            .ok_or_else(|| "configured policy path does not exist at the base commit".to_owned())?;
        if matching.next().is_some() {
            return Err("Git tree contains ambiguous duplicate policy path entries".to_owned());
        }
        if !valid_object_id(&entry.sha, object_format) {
            return Err("Git tree contains a malformed policy object identifier".to_owned());
        }

        let is_final = index + 1 == components.len();
        if is_final {
            if entry.object_type != "blob" || !matches!(entry.mode.as_str(), "100644" | "100755") {
                return Err("configured policy path is not a regular Git blob".to_owned());
            }
            let size = entry
                .size
                .ok_or_else(|| "Git tree policy blob is missing its size".to_owned())?;
            if size == 0 || size > max_bytes as u64 {
                return Err("configured policy blob exceeds its trusted byte limit".to_owned());
            }
            final_blob = Some((entry.sha.clone(), size));
        } else {
            if entry.object_type != "tree" || entry.mode != "040000" {
                return Err(
                    "configured policy path contains a non-directory tree component".to_owned(),
                );
            }
            tree_sha = entry.sha.clone();
        }
    }

    let (blob_sha, expected_size) =
        final_blob.ok_or_else(|| "configured policy path did not resolve to a blob".to_owned())?;
    let blob_url = format!("{base_url}/blobs/{blob_sha}");
    let blob: BlobObject = decode_response(fetch_json(&blob_url)?)?;
    if blob.sha != blob_sha || blob.encoding != "base64" || blob.size != expected_size {
        return Err(
            "GitHub policy blob identity, encoding, or size does not match its tree entry"
                .to_owned(),
        );
    }
    let encoded_limit = max_bytes
        .saturating_mul(2)
        .saturating_add(MAX_ENCODED_BLOB_OVERHEAD);
    if blob.content.len() > encoded_limit {
        return Err("encoded GitHub policy blob exceeds its response bound".to_owned());
    }
    let compact: Vec<u8> = blob
        .content
        .bytes()
        .filter(|byte| !byte.is_ascii_whitespace())
        .collect();
    let bytes = STANDARD
        .decode(compact)
        .map_err(|_| "GitHub policy blob is not valid base64".to_owned())?;
    if bytes.len() != expected_size as usize || bytes.len() > max_bytes {
        return Err(
            "decoded GitHub policy blob size does not match its trusted tree entry".to_owned(),
        );
    }
    if !git_blob_object_id_matches(&bytes, &blob_sha, object_format) {
        return Err(
            "decoded GitHub policy content does not match its Git blob object ID".to_owned(),
        );
    }

    let hash = digest(&SHA256, &bytes);
    let content_sha256 = hash
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();

    Ok(VerifiedPolicySource {
        repository_id: repository_identity.repository_id(),
        repository_full_name: repository_identity.full_name().to_owned(),
        base_ref: base_ref.to_owned(),
        commit_sha: base_sha.to_owned(),
        policy_path: trusted_repository.policy_path().to_owned(),
        max_policy_bytes: trusted_repository.max_policy_bytes(),
        blob_sha,
        git_object_format: object_format,
        content_sha256,
        bytes,
    })
}

fn git_blob_object_id_matches(
    bytes: &[u8],
    expected_sha: &str,
    object_format: GitObjectFormat,
) -> bool {
    if !valid_object_id(expected_sha, object_format) {
        return false;
    }
    let algorithm = match object_format {
        GitObjectFormat::Sha1 => &SHA1_FOR_LEGACY_USE_ONLY,
        GitObjectFormat::Sha256 => &SHA256,
    };
    let header = format!("blob {}\0", bytes.len());
    let mut context = Context::new(algorithm);
    context.update(header.as_bytes());
    context.update(bytes);
    let actual = context.finish();
    let mut actual_hex = String::with_capacity(actual.as_ref().len() * 2);
    for byte in actual.as_ref() {
        use std::fmt::Write as _;
        let _ = write!(&mut actual_hex, "{byte:02x}");
    }
    actual_hex == expected_sha
}

fn decode_response<T: for<'de> Deserialize<'de>>(value: Value) -> Result<T, String> {
    serde_json::from_value(value)
        .map_err(|_| "GitHub returned a malformed Git object response".to_owned())
}

fn valid_object_id(value: &str, object_format: GitObjectFormat) -> bool {
    value.len() == object_format.object_id_length()
        && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn validate_repository_full_name(value: &str) -> Result<(), String> {
    let Some((owner, repository)) = value.split_once('/') else {
        return Err("repository must be in OWNER/REPOSITORY form".to_owned());
    };
    let valid_component = |component: &str| {
        !component.is_empty()
            && component != "."
            && component != ".."
            && component
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
    };
    if !valid_component(owner) || !valid_component(repository) || repository.contains('/') {
        return Err("repository name contains invalid components".to_owned());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::policy::TrustConfig;
    use serde_json::json;
    use std::collections::VecDeque;

    const BASE_SHA: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
    const ROOT_TREE_SHA: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    const POLICY_TREE_SHA: &str = "cccccccccccccccccccccccccccccccccccccccc";
    const POLICY: &[u8] = b"version = 1\nreview_required_paths = []";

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

    fn trusted_repository() -> TrustedRepository {
        let config = TrustConfig::parse(
            r#"
version = 1
[[trusted_repositories]]
repository_id = 123456789
allowed_base_refs = ["refs/heads/main"]
policy_path = ".guardian/policy.toml"
max_policy_bytes = 65536
"#,
        )
        .unwrap();
        config
            .trusted_repository(123456789, "refs/heads/main")
            .unwrap()
            .clone()
    }

    fn repository_identity() -> VerifiedRepositoryIdentity {
        let trusted = trusted_repository();
        VerifiedRepositoryIdentity::from_pull_request_metadata(
            123456789,
            "example/project",
            &trusted,
        )
        .unwrap()
    }

    fn valid_responses() -> VecDeque<(String, Value)> {
        let blob_sha = git_blob_object_id_for_test(POLICY, GitObjectFormat::Sha1);
        VecDeque::from([
            (
                format!("https://api.github.com/repos/example/project/git/commits/{BASE_SHA}"),
                json!({"sha": BASE_SHA, "tree": {"sha": ROOT_TREE_SHA}}),
            ),
            (
                format!("https://api.github.com/repos/example/project/git/trees/{ROOT_TREE_SHA}"),
                json!({
                    "sha": ROOT_TREE_SHA,
                    "truncated": false,
                    "tree": [{
                        "path": ".guardian",
                        "mode": "040000",
                        "type": "tree",
                        "sha": POLICY_TREE_SHA
                    }]
                }),
            ),
            (
                format!("https://api.github.com/repos/example/project/git/trees/{POLICY_TREE_SHA}"),
                json!({
                    "sha": POLICY_TREE_SHA,
                    "truncated": false,
                    "tree": [{
                        "path": "policy.toml",
                        "mode": "100644",
                        "type": "blob",
                        "sha": blob_sha,
                        "size": POLICY.len()
                    }]
                }),
            ),
            (
                format!("https://api.github.com/repos/example/project/git/blobs/{blob_sha}"),
                json!({
                    "sha": blob_sha,
                    "size": POLICY.len(),
                    "encoding": "base64",
                    "content": STANDARD.encode(POLICY)
                }),
            ),
        ])
    }

    fn load_with(responses: VecDeque<(String, Value)>) -> Result<VerifiedPolicySource, String> {
        load_with_format(responses, GitObjectFormat::Sha1, BASE_SHA)
    }

    fn load_with_format(
        responses: VecDeque<(String, Value)>,
        object_format: GitObjectFormat,
        base_sha: &str,
    ) -> Result<VerifiedPolicySource, String> {
        let mut responses = responses;
        load_from_github_base(
            &repository_identity(),
            &trusted_repository(),
            "refs/heads/main",
            object_format,
            base_sha,
            |url| {
                let (expected, value) = responses
                    .pop_front()
                    .ok_or_else(|| "unexpected request".to_owned())?;
                assert_eq!(url, expected);
                Ok(value)
            },
        )
    }

    #[test]
    fn loads_only_the_exact_base_commit_tree_and_regular_blob() {
        let source = load_with(valid_responses()).unwrap();
        assert_eq!(source.repository_id(), 123456789);
        assert_eq!(source.base_ref(), "refs/heads/main");
        assert_eq!(source.commit_sha(), BASE_SHA);
        assert_eq!(source.policy_path(), ".guardian/policy.toml");
        assert_eq!(
            source.blob_sha(),
            git_blob_object_id_for_test(POLICY, GitObjectFormat::Sha1)
        );
        assert_eq!(source.bytes(), POLICY);
        assert_eq!(
            source.content_sha256(),
            "bc98e04090eb70c47499164c3fa7cb897b329c430eb7b1b04a0dfd0e84bcbc2c"
        );
    }

    fn valid_sha256_responses(base_sha: &str) -> VecDeque<(String, Value)> {
        let root_tree_sha = "b".repeat(64);
        let policy_tree_sha = "c".repeat(64);
        let blob_sha = git_blob_object_id_for_test(POLICY, GitObjectFormat::Sha256);
        VecDeque::from([
            (
                format!("https://api.github.com/repos/example/project/git/commits/{base_sha}"),
                json!({"sha": base_sha, "tree": {"sha": root_tree_sha}}),
            ),
            (
                format!("https://api.github.com/repos/example/project/git/trees/{root_tree_sha}"),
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
                format!("https://api.github.com/repos/example/project/git/trees/{policy_tree_sha}"),
                json!({
                    "sha": policy_tree_sha,
                    "truncated": false,
                    "tree": [{
                        "path": "policy.toml",
                        "mode": "100644",
                        "type": "blob",
                        "sha": blob_sha,
                        "size": POLICY.len()
                    }]
                }),
            ),
            (
                format!("https://api.github.com/repos/example/project/git/blobs/{blob_sha}"),
                json!({
                    "sha": blob_sha,
                    "size": POLICY.len(),
                    "encoding": "base64",
                    "content": STANDARD.encode(POLICY)
                }),
            ),
        ])
    }

    #[test]
    fn loads_exact_base_policy_from_sha256_repository_format() {
        let base_sha = "a".repeat(64);
        let source = load_with_format(
            valid_sha256_responses(&base_sha),
            GitObjectFormat::Sha256,
            &base_sha,
        )
        .unwrap();
        assert_eq!(source.git_object_format(), GitObjectFormat::Sha256);
        assert_eq!(source.blob_sha().len(), 64);
        assert_eq!(source.bytes(), POLICY);
    }

    #[test]
    fn repository_object_format_is_explicit_and_unknown_values_fail_closed() {
        assert_eq!(
            GitObjectFormat::parse("sha1").unwrap(),
            GitObjectFormat::Sha1
        );
        assert_eq!(
            GitObjectFormat::parse("sha256").unwrap(),
            GitObjectFormat::Sha256
        );
        assert!(GitObjectFormat::parse("sha512").is_err());

        assert!(
            load_from_github_base(
                &repository_identity(),
                &trusted_repository(),
                "refs/heads/main",
                GitObjectFormat::Sha256,
                BASE_SHA,
                |_| Err("transport must not be called".to_owned()),
            )
            .is_err()
        );
    }

    #[test]
    fn rejects_commit_response_that_does_not_match_requested_base_sha() {
        let mut responses = valid_responses();
        responses[0].1["sha"] = json!("eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee");
        assert!(load_with(responses).is_err());
    }

    #[test]
    fn rejects_truncated_or_mismatched_tree_responses() {
        let mut truncated = valid_responses();
        truncated[1].1["truncated"] = json!(true);
        assert!(load_with(truncated).is_err());

        let mut mismatched = valid_responses();
        mismatched[1].1["sha"] = json!("eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee");
        assert!(load_with(mismatched).is_err());
    }

    #[test]
    fn rejects_duplicate_tree_entries_and_missing_paths() {
        let mut duplicate = valid_responses();
        let first = duplicate[1].1["tree"][0].clone();
        duplicate[1].1["tree"].as_array_mut().unwrap().push(first);
        assert!(load_with(duplicate).is_err());

        let mut missing = valid_responses();
        missing[1].1["tree"] = json!([]);
        assert!(load_with(missing).is_err());
    }

    #[test]
    fn rejects_symlinks_submodules_and_non_regular_final_entries() {
        for (mode, object_type) in [
            ("120000", "blob"),
            ("160000", "commit"),
            ("040000", "tree"),
            ("100664", "blob"),
        ] {
            let mut responses = valid_responses();
            responses[2].1["tree"][0]["mode"] = json!(mode);
            responses[2].1["tree"][0]["type"] = json!(object_type);
            assert!(load_with(responses).is_err(), "{mode} {object_type}");
        }
    }

    #[test]
    fn rejects_content_that_does_not_match_the_git_blob_object_id() {
        let mut responses = valid_responses();
        let tampered = b"version = 1\nreview_required_paths = [\"x\"]";
        responses[3].1["content"] = json!(STANDARD.encode(tampered));
        assert!(load_with(responses).is_err());
    }

    #[test]
    fn verifies_sha256_git_blob_object_ids() {
        let bytes = b"version = 1\nreview_required_paths = []";
        let expected = git_blob_object_id_for_test(bytes, GitObjectFormat::Sha256);
        assert!(git_blob_object_id_matches(
            bytes,
            &expected,
            GitObjectFormat::Sha256
        ));
        assert!(!git_blob_object_id_matches(
            bytes,
            &"a".repeat(40),
            GitObjectFormat::Sha256
        ));
    }

    #[test]
    fn rejects_blob_identity_encoding_and_size_mismatches() {
        let mut wrong_sha = valid_responses();
        wrong_sha[3].1["sha"] = json!("eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee");
        assert!(load_with(wrong_sha).is_err());

        let mut wrong_encoding = valid_responses();
        wrong_encoding[3].1["encoding"] = json!("utf-8");
        assert!(load_with(wrong_encoding).is_err());

        let mut wrong_size = valid_responses();
        wrong_size[3].1["size"] = json!(POLICY.len() + 1);
        assert!(load_with(wrong_size).is_err());
    }

    #[test]
    fn rejects_invalid_base64_and_oversized_blob_metadata() {
        let mut invalid_base64 = valid_responses();
        invalid_base64[3].1["content"] = json!("not base64!");
        assert!(load_with(invalid_base64).is_err());

        let mut oversized = valid_responses();
        oversized[2].1["tree"][0]["size"] = json!(65537);
        assert!(load_with(oversized).is_err());
    }

    #[test]
    fn repository_identity_requires_matching_numeric_id_and_canonical_name() {
        let trusted = trusted_repository();
        assert!(
            VerifiedRepositoryIdentity::from_pull_request_metadata(
                987654321,
                "example/project",
                &trusted,
            )
            .is_err()
        );
        assert!(
            VerifiedRepositoryIdentity::from_pull_request_metadata(
                123456789,
                "example/../project",
                &trusted,
            )
            .is_err()
        );

        let identity = VerifiedRepositoryIdentity::from_pull_request_metadata(
            123456789,
            "example/project",
            &trusted,
        )
        .unwrap();
        assert_eq!(identity.repository_id(), 123456789);
        assert_eq!(identity.full_name(), "example/project");
    }

    #[test]
    fn loader_rejects_identity_bound_to_a_different_trusted_entry() {
        let trusted = trusted_repository();
        let other = TrustConfig::parse(
            r#"
version = 1
[[trusted_repositories]]
repository_id = 987654321
allowed_base_refs = ["refs/heads/main"]
policy_path = ".guardian/policy.toml"
max_policy_bytes = 65536
"#,
        )
        .unwrap()
        .trusted_repository(987654321, "refs/heads/main")
        .unwrap()
        .clone();
        assert!(
            load_from_github_base(
                &repository_identity(),
                &other,
                "refs/heads/main",
                GitObjectFormat::Sha1,
                BASE_SHA,
                |_| Err("transport must not be called".to_owned()),
            )
            .is_err()
        );
        assert_eq!(trusted.repository_id(), 123456789);
    }

    #[test]
    fn rejects_unqualified_refs() {
        assert!(
            load_from_github_base(
                &repository_identity(),
                &trusted_repository(),
                "main",
                GitObjectFormat::Sha1,
                BASE_SHA,
                |_| Err("should not fetch".to_owned())
            )
            .is_err()
        );
        assert!(
            load_from_github_base(
                &repository_identity(),
                &trusted_repository(),
                "refs/heads/main",
                GitObjectFormat::Sha1,
                BASE_SHA,
                |_| Err("should not fetch".to_owned())
            )
            .is_err()
        );
    }
}
