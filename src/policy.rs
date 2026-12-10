//! Strict host trust configuration and target-policy parsing.
//!
//! This module performs no network access and never interprets policy as code.
//! GitHub object retrieval and provenance verification belong to the host
//! adapter; callers must pass only bytes retrieved from the verified base blob.

use std::{collections::BTreeSet, io::Read, path::Path};

#[cfg(unix)]
use std::{fs::File, os::unix::fs::MetadataExt, path::Component};

use serde::Deserialize;

pub const MAX_TRUST_CONFIG_BYTES: usize = 64 * 1024;
pub const MAX_POLICY_BYTES: usize = 64 * 1024;
pub const MAX_TRUSTED_REPOSITORIES: usize = 256;
pub const MAX_ALLOWED_BASE_REFS: usize = 64;
pub const MAX_REVIEW_REQUIRED_PATHS: usize = 256;
pub const MAX_POLICY_PATH_BYTES: usize = 512;
/// Maximum number of path components in an operator-selected target-policy path.
///
/// The exact-base loader resolves each component with a separate Git tree
/// request. This cap bounds the number of sequential traversal requests.
pub const MAX_POLICY_PATH_COMPONENTS: usize = 16;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawTrustConfig {
    version: u32,
    trusted_repositories: Vec<RawTrustedRepository>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawTrustedRepository {
    repository_id: u64,
    allowed_base_refs: Vec<String>,
    policy_path: String,
    max_policy_bytes: usize,
}

/// Validated operator-owned trust configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrustConfig {
    trusted_repositories: Vec<TrustedRepository>,
}

/// One exact repository/ref trust decision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrustedRepository {
    repository_id: u64,
    allowed_base_refs: Vec<String>,
    policy_path: String,
    max_policy_bytes: usize,
}

impl TrustConfig {
    /// Parse and validate strict version-1 TOML trust configuration.
    pub fn parse(source: &str) -> Result<Self, String> {
        if source.is_empty() || source.len() > MAX_TRUST_CONFIG_BYTES {
            return Err("trust configuration exceeds its parser byte limit".to_owned());
        }
        let raw: RawTrustConfig = toml::from_str(source)
            .map_err(|_| "trust configuration is not valid strict TOML".to_owned())?;
        if raw.version != 1 {
            return Err("unsupported trust configuration version".to_owned());
        }
        if raw.trusted_repositories.is_empty()
            || raw.trusted_repositories.len() > MAX_TRUSTED_REPOSITORIES
        {
            return Err("trust configuration has an invalid repository count".to_owned());
        }

        let mut repository_ids = BTreeSet::new();
        let mut trusted_repositories = Vec::with_capacity(raw.trusted_repositories.len());
        for entry in raw.trusted_repositories {
            if entry.repository_id == 0 || !repository_ids.insert(entry.repository_id) {
                return Err(
                    "trust configuration contains an invalid or duplicate repository ID".to_owned(),
                );
            }
            if entry.allowed_base_refs.is_empty()
                || entry.allowed_base_refs.len() > MAX_ALLOWED_BASE_REFS
            {
                return Err("trusted repository has an invalid base-ref count".to_owned());
            }
            let mut refs = BTreeSet::new();
            for base_ref in &entry.allowed_base_refs {
                if !valid_base_ref(base_ref) || !refs.insert(base_ref.as_str()) {
                    return Err(
                        "trusted repository contains an invalid or duplicate base ref".to_owned(),
                    );
                }
            }
            validate_repository_path(&entry.policy_path)?;
            if entry.policy_path.split('/').count() > MAX_POLICY_PATH_COMPONENTS {
                return Err(
                    "trusted policy path contains too many path components".to_owned(),
                );
            }
            if entry.max_policy_bytes == 0 || entry.max_policy_bytes > MAX_POLICY_BYTES {
                return Err(
                    "trusted repository policy byte limit is outside the allowed range".to_owned(),
                );
            }
            trusted_repositories.push(TrustedRepository {
                repository_id: entry.repository_id,
                allowed_base_refs: entry.allowed_base_refs,
                policy_path: entry.policy_path,
                max_policy_bytes: entry.max_policy_bytes,
            });
        }

        Ok(Self {
            trusted_repositories,
        })
    }

    /// Find the exact configured repository ID and fully qualified base ref.
    pub fn trusted_repository(
        &self,
        repository_id: u64,
        base_ref: &str,
    ) -> Result<&TrustedRepository, String> {
        let entry = self
            .trusted_repositories
            .iter()
            .find(|entry| entry.repository_id == repository_id)
            .ok_or_else(|| "repository ID is not present in the trust allowlist".to_owned())?;
        if !entry
            .allowed_base_refs
            .iter()
            .any(|allowed| allowed == base_ref)
        {
            return Err("base ref is not present in the repository trust allowlist".to_owned());
        }
        Ok(entry)
    }
}

impl TrustedRepository {
    pub fn repository_id(&self) -> u64 {
        self.repository_id
    }

    pub fn policy_path(&self) -> &str {
        &self.policy_path
    }

    pub fn max_policy_bytes(&self) -> usize {
        self.max_policy_bytes
    }

    pub fn allows_base_ref(&self, base_ref: &str) -> bool {
        self.allowed_base_refs
            .iter()
            .any(|allowed| allowed == base_ref)
    }
}

/// Version-1 target policy. It can only request human review of exact paths.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct TargetPolicy {
    version: u32,
    review_required_paths: Vec<String>,
}

impl TargetPolicy {
    /// Parse a bounded UTF-8 policy document with the strict version-1 schema.
    pub fn parse(source: &str, max_bytes: usize) -> Result<Self, String> {
        if max_bytes == 0 || max_bytes > MAX_POLICY_BYTES || source.len() > max_bytes {
            return Err("target policy exceeds its configured byte limit".to_owned());
        }
        let policy: Self = toml::from_str(source)
            .map_err(|_| "target policy is not valid strict TOML".to_owned())?;
        if policy.version != 1 {
            return Err("unsupported target policy version".to_owned());
        }
        if policy.review_required_paths.len() > MAX_REVIEW_REQUIRED_PATHS {
            return Err("target policy contains too many review-required paths".to_owned());
        }

        let mut paths = BTreeSet::new();
        for path in &policy.review_required_paths {
            validate_repository_path(path)?;
            if !paths.insert(path.as_str()) {
                return Err("target policy contains duplicate review-required paths".to_owned());
            }
        }
        Ok(policy)
    }

    pub fn review_required_paths(&self) -> &[String] {
        &self.review_required_paths
    }

    pub fn schema_version(&self) -> u32 {
        self.version
    }
}

/// Load the host trust file through a descriptor-relative, no-follow path walk.
///
/// Each parent directory is opened relative to the already-open parent descriptor.
/// Renaming or replacing a pathname after a component is opened cannot redirect
/// subsequent traversal to a different directory.
#[cfg(unix)]
pub fn load_trust_config(path: &Path) -> Result<TrustConfig, String> {
    let file = open_trust_config_file(path)?;
    let mut bytes = Vec::with_capacity(MAX_TRUST_CONFIG_BYTES);
    file.take(MAX_TRUST_CONFIG_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "could not read trust configuration file".to_owned())?;
    if bytes.is_empty() || bytes.len() > MAX_TRUST_CONFIG_BYTES {
        return Err("trust configuration exceeds its file size limit".to_owned());
    }
    let source = std::str::from_utf8(&bytes)
        .map_err(|_| "trust configuration must be valid UTF-8".to_owned())?;
    TrustConfig::parse(source)
}

#[cfg(unix)]
fn open_trust_config_file(path: &Path) -> Result<File, String> {
    use nix::{
        fcntl::{OFlag, openat},
        sys::stat::Mode,
    };

    if !path.is_absolute() || path.file_name().is_none() {
        return Err("trust configuration path must be an absolute file path".to_owned());
    }

    let effective_uid = nix::unistd::Uid::effective().as_raw();
    let mut current =
        File::open("/").map_err(|_| "could not safely open trust configuration root".to_owned())?;
    validate_trust_parent_metadata(
        &current
            .metadata()
            .map_err(|_| "could not inspect trust configuration root".to_owned())?,
        effective_uid,
    )?;

    let parent = path
        .parent()
        .ok_or_else(|| "trust configuration path has no parent directory".to_owned())?;
    for component in parent.components() {
        let Component::Normal(name) = component else {
            if matches!(component, Component::RootDir) {
                continue;
            }
            return Err("trust configuration path contains an invalid component".to_owned());
        };
        let descriptor = openat(
            &current,
            name,
            OFlag::O_RDONLY | OFlag::O_DIRECTORY | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC,
            Mode::empty(),
        )
        .map_err(|_| "could not safely open a trust configuration parent directory".to_owned())?;
        let next = File::from(descriptor);
        let metadata = next
            .metadata()
            .map_err(|_| "could not inspect an opened trust configuration parent".to_owned())?;
        validate_trust_parent_metadata(&metadata, effective_uid)?;
        current = next;
    }

    let file_name = path
        .file_name()
        .ok_or_else(|| "trust configuration path has no file name".to_owned())?;
    let descriptor = openat(
        &current,
        file_name,
        OFlag::O_RDONLY | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC | OFlag::O_NONBLOCK,
        Mode::empty(),
    )
    .map_err(|_| "could not safely open trust configuration file".to_owned())?;
    let file = File::from(descriptor);
    let metadata = file
        .metadata()
        .map_err(|_| "could not inspect opened trust configuration file".to_owned())?;
    if !metadata.is_file() || metadata.uid() != effective_uid {
        return Err(
            "trust configuration must be a regular file owned by the effective user".to_owned(),
        );
    }
    if metadata.mode() & 0o022 != 0 {
        return Err("trust configuration must not be group- or world-writable".to_owned());
    }
    if metadata.len() == 0 || metadata.len() > MAX_TRUST_CONFIG_BYTES as u64 {
        return Err("trust configuration has an invalid file size".to_owned());
    }
    Ok(file)
}

#[cfg(unix)]
fn validate_trust_parent_metadata(
    metadata: &std::fs::Metadata,
    effective_uid: u32,
) -> Result<(), String> {
    if !metadata.is_dir() {
        return Err("trust configuration parent components must be real directories".to_owned());
    }
    if metadata.uid() != 0 && metadata.uid() != effective_uid {
        return Err("trust configuration parent directory has an untrusted owner".to_owned());
    }
    let mode = metadata.mode();
    if mode & 0o022 != 0 && !(metadata.uid() == 0 && mode & 0o1000 != 0) {
        return Err("trust configuration parent directory is writable by other users".to_owned());
    }
    Ok(())
}

#[cfg(not(unix))]
pub fn load_trust_config(_path: &Path) -> Result<TrustConfig, String> {
    Err("trusted policy mode is not supported on this platform yet".to_owned())
}

fn valid_base_ref(value: &str) -> bool {
    let Some(branch) = value.strip_prefix("refs/heads/") else {
        return false;
    };
    if branch.is_empty()
        || branch.starts_with('/')
        || branch.ends_with('/')
        || branch.ends_with('.')
        || branch.contains("..")
        || branch.contains("@{")
        || branch.contains("//")
    {
        return false;
    }
    branch.split('/').all(|component| {
        !component.is_empty()
            && component != "."
            && component != ".."
            && !component.starts_with('.')
            && !component.ends_with(".lock")
            && component.bytes().all(|byte| {
                byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'/')
            })
    })
}

fn validate_repository_path(value: &str) -> Result<(), String> {
    if value.is_empty()
        || value.len() > MAX_POLICY_PATH_BYTES
        || value.trim() != value
        || value.starts_with('/')
        || value.ends_with('/')
        || value.contains('\\')
        || value.chars().any(char::is_control)
        || value
            .chars()
            .any(|character| matches!(character, '*' | '?' | '[' | ']' | '{' | '}'))
    {
        return Err(
            "repository path is empty, oversized, absolute, or contains forbidden characters"
                .to_owned(),
        );
    }
    if value
        .split('/')
        .any(|component| component.is_empty() || component == "." || component == "..")
    {
        return Err("repository path contains an empty or traversal component".to_owned());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering},
    };
    #[cfg(unix)]
    use std::{fs::OpenOptions, io::Write};

    static NEXT_TEMP_ID: AtomicU64 = AtomicU64::new(0);

    const TRUST_CONFIG: &str = r#"
version = 1

[[trusted_repositories]]
repository_id = 123456789
allowed_base_refs = ["refs/heads/main"]
policy_path = ".guardian/policy.toml"
max_policy_bytes = 65536
"#;

    fn temporary_path(label: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "syntra-guardian-policy-{label}-{}-{}",
            std::process::id(),
            NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed)
        ))
    }

    #[test]
    fn trust_config_parser_enforces_its_own_input_bound() {
        let oversized = "x".repeat(MAX_TRUST_CONFIG_BYTES + 1);
        assert!(TrustConfig::parse(&oversized).is_err());
        assert!(TrustConfig::parse("").is_err());
    }

    #[test]
    fn trust_config_accepts_exact_repository_and_base_ref() {
        let config = TrustConfig::parse(TRUST_CONFIG).unwrap();
        let entry = config
            .trusted_repository(123456789, "refs/heads/main")
            .unwrap();
        assert_eq!(entry.policy_path(), ".guardian/policy.toml");
        assert_eq!(entry.max_policy_bytes(), MAX_POLICY_BYTES);
    }

    #[test]
    fn trust_config_rejects_unlisted_repository_and_ref() {
        let config = TrustConfig::parse(TRUST_CONFIG).unwrap();
        assert!(
            config
                .trusted_repository(987654321, "refs/heads/main")
                .is_err()
        );
        assert!(
            config
                .trusted_repository(123456789, "refs/heads/release")
                .is_err()
        );
    }

    #[test]
    fn trust_config_rejects_duplicate_repository_entries() {
        let duplicate = format!("{TRUST_CONFIG}\n{TRUST_CONFIG}");
        assert!(TrustConfig::parse(&duplicate).is_err());
    }

    #[test]
    fn trust_config_rejects_unknown_and_duplicate_toml_keys() {
        let unknown = TRUST_CONFIG.replace("version = 1", "version = 1\nunexpected = true");
        assert!(TrustConfig::parse(&unknown).is_err());
        let duplicate = TRUST_CONFIG.replace("version = 1", "version = 1\nversion = 1");
        assert!(TrustConfig::parse(&duplicate).is_err());
    }

    #[test]
    fn trust_config_rejects_invalid_base_refs_and_paths() {
        for invalid_ref in [
            "main",
            "refs/tags/v1",
            "refs/heads/../main",
            "refs/heads/main.lock",
            "refs/heads/a b",
            "refs/heads/a//b",
        ] {
            let source = TRUST_CONFIG.replace("refs/heads/main", invalid_ref);
            assert!(TrustConfig::parse(&source).is_err(), "{invalid_ref}");
        }
        for invalid_path in [
            "../policy.toml",
            "/.guardian/policy.toml",
            ".guardian//policy.toml",
            ".guardian/./policy.toml",
            ".guardian\\policy.toml",
            ".guardian/*.toml",
        ] {
            let source = TRUST_CONFIG.replace(".guardian/policy.toml", invalid_path);
            assert!(TrustConfig::parse(&source).is_err(), "{invalid_path}");
        }
    }

    #[test]
    fn trust_config_bounds_policy_path_component_count() {
        let accepted_path = (0..MAX_POLICY_PATH_COMPONENTS)
            .map(|index| format!("dir{index}"))
            .collect::<Vec<_>>()
            .join("/");
        let accepted_source =
            TRUST_CONFIG.replace(".guardian/policy.toml", &accepted_path);
        let accepted = TrustConfig::parse(&accepted_source).unwrap();
        assert_eq!(
            accepted
                .trusted_repository(123456789, "refs/heads/main")
                .unwrap()
                .policy_path()
                .split('/')
                .count(),
            MAX_POLICY_PATH_COMPONENTS
        );

        let rejected_path = (0..=MAX_POLICY_PATH_COMPONENTS)
            .map(|index| format!("dir{index}"))
            .collect::<Vec<_>>()
            .join("/");
        let rejected_source =
            TRUST_CONFIG.replace(".guardian/policy.toml", &rejected_path);
        let error = TrustConfig::parse(&rejected_source).unwrap_err();
        assert!(error.contains("too many path components"));
    }

    #[test]
    fn target_policy_accepts_exact_paths_and_empty_list() {
        let policy = TargetPolicy::parse(
            "version = 1\nreview_required_paths = [\"src/auth.rs\", \"crates/core.rs\"]",
            MAX_POLICY_BYTES,
        )
        .unwrap();
        assert_eq!(
            policy.review_required_paths(),
            ["src/auth.rs", "crates/core.rs"]
        );
        let empty =
            TargetPolicy::parse("version = 1\nreview_required_paths = []", MAX_POLICY_BYTES)
                .unwrap();
        assert!(empty.review_required_paths().is_empty());
    }

    #[test]
    fn target_policy_rejects_unknown_fields_duplicates_and_invalid_paths() {
        assert!(
            TargetPolicy::parse(
                "version = 1\nreview_required_paths = []\nallow = true",
                MAX_POLICY_BYTES
            )
            .is_err()
        );
        assert!(
            TargetPolicy::parse(
                "version = 1\nversion = 1\nreview_required_paths = []",
                MAX_POLICY_BYTES
            )
            .is_err()
        );
        assert!(
            TargetPolicy::parse(
                "version = 1\nreview_required_paths = [\"src/../secret\"]",
                MAX_POLICY_BYTES
            )
            .is_err()
        );
        assert!(
            TargetPolicy::parse("version = 2\nreview_required_paths = []", MAX_POLICY_BYTES)
                .is_err()
        );
    }

    #[test]
    fn target_policy_rejects_duplicate_paths_and_oversized_input() {
        assert!(
            TargetPolicy::parse(
                "version = 1\nreview_required_paths = [\"src/a.rs\", \"src/a.rs\"]",
                MAX_POLICY_BYTES
            )
            .is_err()
        );
        assert!(TargetPolicy::parse("version = 1\nreview_required_paths = []", 1).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn trust_file_reader_accepts_owned_restricted_file_in_trusted_parent() {
        use std::os::unix::fs::PermissionsExt;
        let path = temporary_path("valid");
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .unwrap();
        file.write_all(TRUST_CONFIG.as_bytes()).unwrap();
        file.set_permissions(fs::Permissions::from_mode(0o600))
            .unwrap();
        drop(file);
        let config = load_trust_config(&path).unwrap();
        assert!(
            config
                .trusted_repository(123456789, "refs/heads/main")
                .is_ok()
        );
        fs::remove_file(path).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn trust_file_reader_rejects_final_component_symlink() {
        use std::os::unix::fs::symlink;
        let target = temporary_path("symlink-target");
        let link = temporary_path("symlink");
        fs::write(&target, TRUST_CONFIG).unwrap();
        symlink(&target, &link).unwrap();
        assert!(load_trust_config(&link).is_err());
        fs::remove_file(link).unwrap();
        fs::remove_file(target).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn trust_file_reader_rejects_symlinked_parent_component() {
        use std::os::unix::fs::{PermissionsExt, symlink};

        let real_parent = temporary_path("real-parent");
        let linked_parent = temporary_path("linked-parent");
        fs::create_dir(&real_parent).unwrap();
        fs::set_permissions(&real_parent, fs::Permissions::from_mode(0o700)).unwrap();
        let target = real_parent.join("trust.toml");
        fs::write(&target, TRUST_CONFIG).unwrap();
        fs::set_permissions(&target, fs::Permissions::from_mode(0o600)).unwrap();
        symlink(&real_parent, &linked_parent).unwrap();

        assert!(load_trust_config(&linked_parent.join("trust.toml")).is_err());

        fs::remove_file(target).unwrap();
        fs::remove_file(linked_parent).unwrap();
        fs::remove_dir(real_parent).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn opened_trust_file_remains_pinned_after_parent_rename_and_symlink_replacement() {
        use std::io::Read;
        use std::os::unix::fs::{PermissionsExt, symlink};

        let parent = temporary_path("pinned-parent");
        let moved_parent = temporary_path("pinned-parent-moved");
        let attacker_parent = temporary_path("replacement-parent");
        fs::create_dir(&parent).unwrap();
        fs::set_permissions(&parent, fs::Permissions::from_mode(0o700)).unwrap();
        fs::create_dir(&attacker_parent).unwrap();
        fs::set_permissions(&attacker_parent, fs::Permissions::from_mode(0o700)).unwrap();

        let trust_path = parent.join("trust.toml");
        let attacker_path = attacker_parent.join("trust.toml");
        fs::write(&trust_path, TRUST_CONFIG).unwrap();
        fs::set_permissions(&trust_path, fs::Permissions::from_mode(0o600)).unwrap();
        fs::write(&attacker_path, "version = 1\ntrusted_repositories = []").unwrap();
        fs::set_permissions(&attacker_path, fs::Permissions::from_mode(0o600)).unwrap();

        let mut opened = open_trust_config_file(&trust_path).unwrap();
        fs::rename(&parent, &moved_parent).unwrap();
        symlink(&attacker_parent, &parent).unwrap();

        let mut bytes = Vec::new();
        opened.read_to_end(&mut bytes).unwrap();
        assert_eq!(bytes, TRUST_CONFIG.as_bytes());

        fs::remove_file(&parent).unwrap();
        fs::remove_file(moved_parent.join("trust.toml")).unwrap();
        fs::remove_dir(moved_parent).unwrap();
        fs::remove_file(attacker_path).unwrap();
        fs::remove_dir(attacker_parent).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn trust_file_reader_rejects_group_or_world_writable_file() {
        use std::os::unix::fs::PermissionsExt;
        let path = temporary_path("broad-mode");
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .unwrap();
        file.write_all(TRUST_CONFIG.as_bytes()).unwrap();
        file.set_permissions(fs::Permissions::from_mode(0o666))
            .unwrap();
        drop(file);
        assert!(load_trust_config(&path).is_err());
        fs::remove_file(path).unwrap();
    }
}
