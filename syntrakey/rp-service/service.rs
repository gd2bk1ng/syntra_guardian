//! Local-only, non-authorizing RP service process boundary.
//!
//! This foundation deliberately exposes no WebAuthn ceremony or grant operation.
//! It establishes peer-credential-checked Unix sockets and a bounded, versioned
//! protocol. The service reports authorization as disabled until the reviewed
//! approval ingress and durable transaction store are integrated.

use std::fs::{self, OpenOptions, Permissions};
use std::io::{self, Read, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Component, Path, PathBuf};
use std::thread;
use std::time::Duration;

use nix::sys::socket::{getsockopt, sockopt::PeerCredentials};
use serde::{Deserialize, Serialize};

pub const CONFIG_PATH: &str = "/etc/syntra-guardian/rp-service.toml";
const CONFIG_MAX_BYTES: u64 = 4_096;
const MAX_FRAME_BYTES: usize = 16 * 1024;
const IO_TIMEOUT: Duration = Duration::from_secs(2);
const POLL_INTERVAL: Duration = Duration::from_millis(10);
const MAX_AGENT_CONNECTIONS: usize = 8;
const MAX_APPROVAL_CONNECTIONS: usize = 4;

/// Immutable reference deployment paths for the Linux RP service.
///
/// There are intentionally no environment-variable or command-line overrides:
/// deployment-specific paths require a separately reviewed configuration contract.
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

    fn agent_socket(&self) -> PathBuf {
        self.runtime_dir.join("agent.sock")
    }

    fn approval_socket(&self) -> PathBuf {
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

fn validate_absolute_path(path: &Path) -> io::Result<()> {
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Channel {
    Agent,
    Approval,
}

#[derive(Debug, Clone, Copy)]
struct PeerPolicy {
    agent_uid: u32,
    approval_uid: u32,
}

impl PeerPolicy {
    fn permits(self, channel: Channel, peer_uid: u32) -> bool {
        match channel {
            Channel::Agent => peer_uid == self.agent_uid,
            Channel::Approval => peer_uid == self.approval_uid,
        }
    }
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct WireRequest {
    version: u16,
    operation: String,
    #[serde(default)]
    agent_correlation_id: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
struct WireResponse {
    version: u16,
    status: String,
    mode: String,
    authorization_enabled: bool,
    backend_id: String,
}

impl WireResponse {
    fn new(status: &'static str, backend_id: &'static str) -> Self {
        Self {
            version: 1,
            status: status.to_owned(),
            mode: "non_authorizing".to_owned(),
            authorization_enabled: false,
            backend_id: backend_id.to_owned(),
        }
    }
}

struct BoundSocket {
    listener: UnixListener,
    path: PathBuf,
}

impl Drop for BoundSocket {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

fn bind_socket(path: &Path, service_uid: u32) -> io::Result<BoundSocket> {
    validate_absolute_path(path)?;
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "socket parent is required"))?;
    let metadata = fs::symlink_metadata(parent)?;
    if !metadata.file_type().is_dir()
        || metadata.uid() != service_uid
        || metadata.mode() & 0o022 != 0
        || fs::canonicalize(parent)? != parent
    {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "socket parent is not a protected service-owned directory",
        ));
    }
    if fs::symlink_metadata(path).is_ok() {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "socket path already exists; stale paths require operator inspection",
        ));
    }

    let listener = UnixListener::bind(path)?;
    if let Err(error) = fs::set_permissions(path, Permissions::from_mode(0o660)) {
        drop(listener);
        let _ = fs::remove_file(path);
        return Err(error);
    }
    listener.set_nonblocking(true)?;
    Ok(BoundSocket {
        listener,
        path: path.to_path_buf(),
    })
}

pub fn run(
    config: ServiceConfig,
    service_uid: u32,
    backend_id: &'static str,
    paths: &DeploymentPaths,
) -> io::Result<()> {
    config
        .validate(service_uid)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "invalid peer policy"))?;
    paths.validate()?;
    let agent = bind_socket(&paths.agent_socket(), service_uid)?;
    let approval = bind_socket(&paths.approval_socket(), service_uid)?;
    let policy = PeerPolicy {
        agent_uid: config.agent_uid,
        approval_uid: config.approval_uid,
    };
    // Each channel has an independent bounded worker budget. Agent traffic
    // cannot consume approval-client worker slots.
    let agent_active = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let approval_active = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));

    loop {
        let mut accepted = false;
        if let Some(stream) = accept_one(&agent.listener)? {
            accepted = true;
            spawn_connection(
                stream,
                Channel::Agent,
                policy,
                backend_id,
                std::sync::Arc::clone(&agent_active),
                MAX_AGENT_CONNECTIONS,
            );
        }
        if let Some(stream) = accept_one(&approval.listener)? {
            accepted = true;
            spawn_connection(
                stream,
                Channel::Approval,
                policy,
                backend_id,
                std::sync::Arc::clone(&approval_active),
                MAX_APPROVAL_CONNECTIONS,
            );
        }
        if !accepted {
            thread::sleep(POLL_INTERVAL);
        }
    }
}

struct ConnectionGuard(std::sync::Arc<std::sync::atomic::AtomicUsize>);

impl Drop for ConnectionGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, std::sync::atomic::Ordering::Release);
    }
}

fn try_acquire_slot(active: &std::sync::atomic::AtomicUsize, limit: usize) -> bool {
    let mut current = active.load(std::sync::atomic::Ordering::Acquire);
    loop {
        if current >= limit {
            return false;
        }
        match active.compare_exchange_weak(
            current,
            current + 1,
            std::sync::atomic::Ordering::AcqRel,
            std::sync::atomic::Ordering::Acquire,
        ) {
            Ok(_) => return true,
            Err(observed) => current = observed,
        }
    }
}

fn spawn_connection(
    stream: UnixStream,
    channel: Channel,
    policy: PeerPolicy,
    backend_id: &'static str,
    active: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    limit: usize,
) {
    if !try_acquire_slot(&active, limit) {
        // The per-channel budget is full. Drop this connection without
        // affecting the other channel's independent worker budget.
        drop(stream);
        return;
    }

    let worker_counter = std::sync::Arc::clone(&active);
    let worker = thread::Builder::new()
        .name(match channel {
            Channel::Agent => "syntra-rp-agent".to_owned(),
            Channel::Approval => "syntra-rp-approval".to_owned(),
        })
        .spawn(move || {
            let _guard = ConnectionGuard(worker_counter);
            let _ = handle_connection(stream, channel, policy, backend_id);
        });

    if worker.is_err() {
        active.fetch_sub(1, std::sync::atomic::Ordering::Release);
    }
}

fn accept_one(listener: &UnixListener) -> io::Result<Option<UnixStream>> {
    match listener.accept() {
        Ok((stream, _)) => Ok(Some(stream)),
        Err(error) if error.kind() == io::ErrorKind::WouldBlock => Ok(None),
        Err(error) => Err(error),
    }
}

fn handle_connection(
    mut stream: UnixStream,
    channel: Channel,
    policy: PeerPolicy,
    backend_id: &'static str,
) -> io::Result<()> {
    stream.set_read_timeout(Some(IO_TIMEOUT))?;
    stream.set_write_timeout(Some(IO_TIMEOUT))?;
    let credentials = getsockopt(&stream, PeerCredentials).map_err(|_| {
        io::Error::new(
            io::ErrorKind::PermissionDenied,
            "peer credentials unavailable",
        )
    })?;
    let peer_uid = credentials.uid();
    if !policy.permits(channel, peer_uid) {
        return write_response(&mut stream, WireResponse::new("peer_denied", backend_id));
    }

    let request = match read_request(&mut stream) {
        Ok(request) => request,
        Err(_) => {
            return write_response(
                &mut stream,
                WireResponse::new("invalid_request", backend_id),
            );
        }
    };
    let response = process_request(channel, request, backend_id);
    write_response(&mut stream, response)
}

fn read_request(stream: &mut UnixStream) -> io::Result<WireRequest> {
    let mut length = [0_u8; 4];
    stream.read_exact(&mut length)?;
    let length = u32::from_be_bytes(length) as usize;
    if length == 0 || length > MAX_FRAME_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "request frame outside bounds",
        ));
    }
    let mut payload = vec![0_u8; length];
    stream.read_exact(&mut payload)?;
    serde_json::from_slice(&payload)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "invalid request encoding"))
}

fn process_request(
    channel: Channel,
    request: WireRequest,
    backend_id: &'static str,
) -> WireResponse {
    if request.version != 1 {
        return WireResponse::new("unsupported_protocol_version", backend_id);
    }
    if request
        .agent_correlation_id
        .as_deref()
        .is_some_and(|value| {
            value.is_empty()
                || value.len() > 128
                || !value.bytes().all(|byte| byte.is_ascii_graphic())
        })
    {
        return WireResponse::new("invalid_request", backend_id);
    }
    match (channel, request.operation.as_str()) {
        (_, "status") => WireResponse::new("ok", backend_id),
        (Channel::Agent, "request_approval") => {
            // Correlation metadata is deliberately discarded. It is never an
            // authorization, idempotency, or lookup identifier.
            WireResponse::new("approval_not_configured", backend_id)
        }
        _ => WireResponse::new("operation_not_supported", backend_id),
    }
}

fn write_response(stream: &mut UnixStream, response: WireResponse) -> io::Result<()> {
    let payload = serde_json::to_vec(&response)
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "response encoding failed"))?;
    if payload.len() > MAX_FRAME_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "response exceeds protocol limit",
        ));
    }
    let length = u32::try_from(payload.len())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "response length overflow"))?;
    stream.write_all(&length.to_be_bytes())?;
    stream.write_all(&payload)?;
    stream.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    const BACKEND: &str = "test-backend";

    fn request(operation: &str) -> WireRequest {
        WireRequest {
            version: 1,
            operation: operation.to_owned(),
            agent_correlation_id: None,
        }
    }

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
    fn agent_request_cannot_enable_or_complete_approval() {
        let response = process_request(Channel::Agent, request("request_approval"), BACKEND);
        assert_eq!(response.status, "approval_not_configured");
        assert!(!response.authorization_enabled);
        assert_eq!(response.mode, "non_authorizing");
    }

    #[test]
    fn approval_channel_has_no_confirmation_operation() {
        let response = process_request(Channel::Approval, request("confirm"), BACKEND);
        assert_eq!(response.status, "operation_not_supported");
        assert!(!response.authorization_enabled);
    }

    #[test]
    fn status_is_explicitly_non_authorizing_on_both_channels() {
        for channel in [Channel::Agent, Channel::Approval] {
            let response = process_request(channel, request("status"), BACKEND);
            assert_eq!(response.status, "ok");
            assert_eq!(response.mode, "non_authorizing");
            assert!(!response.authorization_enabled);
        }
    }

    #[test]
    fn unsupported_protocol_version_fails_closed() {
        let mut input = request("status");
        input.version = 2;
        let response = process_request(Channel::Agent, input, BACKEND);
        assert_eq!(response.status, "unsupported_protocol_version");
        assert!(!response.authorization_enabled);
    }

    #[test]
    fn agent_correlation_metadata_is_bounded_and_never_reflected() {
        let input = WireRequest {
            version: 1,
            operation: "request_approval".to_owned(),
            agent_correlation_id: Some("trace-123".to_owned()),
        };
        let response = process_request(Channel::Agent, input, BACKEND);
        let serialized = serde_json::to_string(&response).unwrap();
        assert_eq!(response.status, "approval_not_configured");
        assert!(!serialized.contains("trace-123"));
    }

    #[test]
    fn malformed_correlation_metadata_is_rejected() {
        let input = WireRequest {
            version: 1,
            operation: "request_approval".to_owned(),
            agent_correlation_id: Some("bad\nvalue".to_owned()),
        };
        assert_eq!(
            process_request(Channel::Agent, input, BACKEND).status,
            "invalid_request"
        );
    }

    #[test]
    fn duplicate_and_unknown_json_fields_are_rejected() {
        let duplicate = br#"{"version":1,"version":1,"operation":"status"}"#;
        let unknown = br#"{"version":1,"operation":"status","approved":true}"#;
        assert!(serde_json::from_slice::<WireRequest>(duplicate).is_err());
        assert!(serde_json::from_slice::<WireRequest>(unknown).is_err());
    }

    #[test]
    fn connection_budgets_are_bounded_and_independent() {
        let agent = std::sync::atomic::AtomicUsize::new(0);
        let approval = std::sync::atomic::AtomicUsize::new(0);

        for _ in 0..MAX_AGENT_CONNECTIONS {
            assert!(try_acquire_slot(&agent, MAX_AGENT_CONNECTIONS));
        }
        assert!(!try_acquire_slot(&agent, MAX_AGENT_CONNECTIONS));

        // Saturating the agent channel must not consume approval capacity.
        assert_eq!(
            agent.load(std::sync::atomic::Ordering::Acquire),
            MAX_AGENT_CONNECTIONS
        );
        assert_eq!(approval.load(std::sync::atomic::Ordering::Acquire), 0);
        assert!(try_acquire_slot(&approval, MAX_APPROVAL_CONNECTIONS));
    }

    #[test]
    fn connection_guard_releases_worker_capacity() {
        let active = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(1));
        {
            let _guard = ConnectionGuard(std::sync::Arc::clone(&active));
            assert_eq!(active.load(std::sync::atomic::Ordering::Acquire), 1);
        }
        assert_eq!(active.load(std::sync::atomic::Ordering::Acquire), 0);
    }

    #[test]
    fn wrong_peer_uid_is_denied() {
        let policy = PeerPolicy {
            agent_uid: 1001,
            approval_uid: 1002,
        };
        assert!(!policy.permits(Channel::Agent, 1002));
        assert!(!policy.permits(Channel::Approval, 1001));
        assert!(policy.permits(Channel::Agent, 1001));
        assert!(policy.permits(Channel::Approval, 1002));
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
                approval_uid: 1001,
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

    #[test]
    fn socket_paths_must_be_absolute_and_parent_protected() {
        let path = Path::new("/tmp/socket.sock");
        assert!(validate_absolute_path(path).is_ok());
        assert!(validate_absolute_path(Path::new("../socket.sock")).is_err());
        assert!(validate_absolute_path(Path::new("/tmp/../socket.sock")).is_err());

        let directory_name =
            String::from("syntra-rp-unprotected-") + &std::process::id().to_string();
        let directory = std::env::temp_dir().join(directory_name);
        fs::create_dir(&directory).unwrap();
        fs::set_permissions(&directory, Permissions::from_mode(0o777)).unwrap();
        let socket_path = directory.join("agent.sock");
        let service_uid = nix::unistd::geteuid().as_raw();
        assert!(bind_socket(&socket_path, service_uid).is_err());
        fs::remove_dir(&directory).unwrap();
    }

    #[test]
    fn unix_socket_enforces_kernel_peer_credentials_and_socket_mode() {
        use std::os::unix::fs::PermissionsExt;

        let directory = std::env::temp_dir().join(format!(
            "syntra-rp-service-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&directory).unwrap();
        fs::set_permissions(&directory, Permissions::from_mode(0o700)).unwrap();
        let socket_path = directory.join("agent.sock");
        let service_uid = nix::unistd::geteuid().as_raw();
        let bound = bind_socket(&socket_path, service_uid).unwrap();
        let socket_metadata = fs::symlink_metadata(&socket_path).unwrap();
        assert_eq!(socket_metadata.mode() & 0o777, 0o660);

        let exchange = |policy: PeerPolicy| {
            let mut client = UnixStream::connect(&socket_path).unwrap();
            let payload = serde_json::to_vec(&request("status")).unwrap();
            client
                .write_all(&(payload.len() as u32).to_be_bytes())
                .unwrap();
            client.write_all(&payload).unwrap();

            let (server, _) = bound.listener.accept().unwrap();
            handle_connection(server, Channel::Agent, policy, BACKEND).unwrap();

            let mut length = [0_u8; 4];
            client.read_exact(&mut length).unwrap();
            let length = u32::from_be_bytes(length) as usize;
            let mut response = vec![0_u8; length];
            client.read_exact(&mut response).unwrap();
            serde_json::from_slice::<WireResponse>(&response).unwrap()
        };

        let accepted = exchange(PeerPolicy {
            agent_uid: service_uid,
            approval_uid: service_uid.saturating_add(1),
        });
        assert_eq!(accepted.status, "ok");

        let denied = exchange(PeerPolicy {
            agent_uid: service_uid.saturating_add(1),
            approval_uid: service_uid.saturating_add(2),
        });
        assert_eq!(denied.status, "peer_denied");

        drop(bound);
        fs::remove_dir(&directory).unwrap();
    }

    #[test]
    fn frame_size_is_bounded_before_payload_allocation() {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&((MAX_FRAME_BYTES as u32) + 1).to_be_bytes());
        let (mut writer, mut reader) = UnixStream::pair().unwrap();
        writer.write_all(&bytes).unwrap();
        drop(writer);
        assert!(read_request(&mut reader).is_err());
    }
}
