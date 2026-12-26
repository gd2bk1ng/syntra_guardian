//! RP service configuration and validated deployment-path contract.

use serde::Deserialize;
use std::fs::{self, OpenOptions};
use std::io::{self, Read};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Component, Path, PathBuf};

const CONFIG_MAX_BYTES: u64 = 4_096;
pub const CONFIG_PATH: &str = "/etc/syntra-guardian/rp-service.toml";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeploymentPaths {
    config_file: PathBuf,
    state_dir: PathBuf,
    runtime_dir: PathBuf,
}

impl DeploymentPaths {
    pub fn reference() -> Self {
        Self {
            config_file: PathBuf::from(CONFIG_PATH),
            state_dir: PathBuf::from("/var/lib/syntra-guardian-auth"),
            runtime_dir: PathBuf::from("/run/syntra-guardian-auth"),
        }
    }

    pub fn validate(&self) -> io::Result<()> {
        validate_absolute_path(&self.config_file)?;
        validate_absolute_path(&self.state_dir)?;
        validate_absolute_path(&self.runtime_dir)?;
        if self.config_file.file_name().is_none()
            || self.state_dir.file_name().is_none()
            || self.runtime_dir.file_name().is_none()
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "deployment paths must identify concrete filesystem entries",
            ));
        }
        Ok(())
    }

    pub fn config_file(&self) -> &Path {
        &self.config_file
    }

    pub fn state_dir(&self) -> &Path {
        &self.state_dir
    }

    pub(crate) fn agent_socket(&self) -> PathBuf {
        self.runtime_dir.join("agent.sock")
    }

    pub(crate) fn approval_socket(&self) -> PathBuf {
        self.runtime_dir.join("approval.sock")
    }
}

#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ServiceConfig {
    pub version: u16,
    pub agent_uid: u32,
    pub approval_uid: u32,
}

impl ServiceConfig {
    pub fn validate(&self, service_uid: u32) -> Result<(), ConfigError> {
        if self.version != 1
            || service_uid == 0
            || self.agent_uid == 0
            || self.approval_uid == 0
            || self.agent_uid == self.approval_uid
            || self.agent_uid == service_uid
            || self.approval_uid == service_uid
        {
            return Err(ConfigError::Invalid);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConfigError {
    Invalid,
    UntrustedFile,
    Unavailable,
}

pub fn load_config(path: &Path) -> Result<ServiceConfig, ConfigError> {
    validate_absolute_path(path).map_err(|_| ConfigError::UntrustedFile)?;
    let parent = path.parent().ok_or(ConfigError::UntrustedFile)?;
    let parent_metadata = fs::symlink_metadata(parent).map_err(|_| ConfigError::Unavailable)?;
    if !parent_metadata.file_type().is_dir()
        || parent_metadata.uid() != 0
        || parent_metadata.mode() & 0o022 != 0
        || fs::canonicalize(parent).map_err(|_| ConfigError::UntrustedFile)? != parent
    {
        return Err(ConfigError::UntrustedFile);
    }

    let before = fs::symlink_metadata(path).map_err(|_| ConfigError::Unavailable)?;
    if !before.file_type().is_file()
        || before.uid() != 0
        || before.nlink() != 1
        || before.mode() & 0o022 != 0
        || before.len() > CONFIG_MAX_BYTES
    {
        return Err(ConfigError::UntrustedFile);
    }

    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
        .open(path)
        .map_err(|_| ConfigError::Unavailable)?;
    let after = file.metadata().map_err(|_| ConfigError::Unavailable)?;
    if !after.file_type().is_file()
        || after.uid() != 0
        || after.nlink() != 1
        || after.dev() != before.dev()
        || after.ino() != before.ino()
        || after.mode() & 0o022 != 0
        || after.len() > CONFIG_MAX_BYTES
    {
        return Err(ConfigError::UntrustedFile);
    }

    let mut contents = String::new();
    file.take(CONFIG_MAX_BYTES + 1)
        .read_to_string(&mut contents)
        .map_err(|_| ConfigError::Unavailable)?;
    if contents.len() as u64 > CONFIG_MAX_BYTES {
        return Err(ConfigError::UntrustedFile);
    }
    let config: ServiceConfig = toml::from_str(&contents).map_err(|_| ConfigError::Invalid)?;
    Ok(config)
}

pub(crate) fn validate_absolute_path(path: &Path) -> io::Result<()> {
    if !path.is_absolute()
        || path
            .components()
            .any(|component| matches!(component, Component::ParentDir | Component::CurDir))
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "path must be absolute and normalized",
        ));
    }
    Ok(())
}

/// Start the RP service using its Linux-specific transport adapter.
pub fn run(
    config: ServiceConfig,
    service_uid: u32,
    backend_id: &'static str,
    paths: &DeploymentPaths,
) -> io::Result<()> {
    crate::linux_transport::run(config, service_uid, backend_id, paths)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reference_deployment_paths_are_absolute_and_normalized() {
        let paths = DeploymentPaths::reference();
        assert!(paths.validate().is_ok());
        assert_eq!(
            paths.config_file(),
            Path::new("/etc/syntra-guardian/rp-service.toml")
        );
        assert_eq!(
            paths.state_dir(),
            Path::new("/var/lib/syntra-guardian-auth")
        );
        assert_eq!(
            paths.agent_socket(),
            PathBuf::from("/run/syntra-guardian-auth/agent.sock")
        );
        assert_eq!(
            paths.approval_socket(),
            PathBuf::from("/run/syntra-guardian-auth/approval.sock")
        );
    }

    #[test]
    fn service_and_client_uids_must_be_distinct_non_root_identities() {
        let valid = ServiceConfig {
            version: 1,
            agent_uid: 1001,
            approval_uid: 1002,
        };
        assert!(valid.validate(1003).is_ok());
        assert!(valid.validate(1001).is_err());
        assert!(valid.validate(1002).is_err());
        assert!(valid.validate(0).is_err());
        assert!(
            ServiceConfig {
                version: 1,
                agent_uid: 1001,
                approval_uid: 1001
            }
            .validate(1003)
            .is_err()
        );
    }

    #[test]
    fn config_parser_rejects_duplicate_and_unknown_fields() {
        let duplicate = "version = 1\nagent_uid = 1001\nagent_uid = 1002\napproval_uid = 1003\n";
        let unknown = "version = 1\nagent_uid = 1001\napproval_uid = 1002\napproved = true\n";
        assert!(toml::from_str::<ServiceConfig>(duplicate).is_err());
        assert!(toml::from_str::<ServiceConfig>(unknown).is_err());
    }
}
