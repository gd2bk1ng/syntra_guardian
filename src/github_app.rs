//! Minimal, read-only GitHub App installation authentication.
//!
//! The private key is loaded from a local file and never accepted through an
//! environment variable, command-line argument, or repository file.

use std::{
    env,
    fs::File,
    io::Read,
    path::Path,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

use jsonwebtoken::{Algorithm, EncodingKey, Header, encode};
use serde::{Deserialize, Serialize};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use zeroize::Zeroizing;

const API_VERSION: &str = "2022-11-28";
const MAX_PRIVATE_KEY_BYTES: u64 = 16 * 1024;
const MAX_RESPONSE_BYTES: u64 = 64 * 1024;
const USER_AGENT: &str = concat!(
    "syntra-guardian/",
    env!("CARGO_PKG_VERSION"),
    " (read-only GitHub App client)"
);

#[derive(Debug)]
struct AppConfig {
    client_id: String,
    installation_id: u64,
    private_key_path: PathBuf,
}

#[derive(Serialize)]
struct JwtClaims<'a> {
    iss: &'a str,
    iat: u64,
    exp: u64,
}

#[derive(Deserialize)]
struct InstallationTokenResponse {
    token: String,
    expires_at: String,
    permissions: std::collections::BTreeMap<String, String>,
}

/// Return a token scoped to the one repository being reviewed.
///
/// None means App authentication is not configured and the caller may use
/// the legacy read-only token fallback or anonymous access.
pub(crate) fn installation_token_for_repository(
    repository: &str,
) -> Result<Option<Zeroizing<String>>, String> {
    let Some(config) = load_config()? else {
        return Ok(None);
    };

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| "system clock is before the Unix epoch".to_owned())?
        .as_secs();
    let claims = JwtClaims {
        iss: &config.client_id,
        iat: now.saturating_sub(60),
        exp: now
            .checked_add(8 * 60)
            .ok_or_else(|| "system clock overflow while creating JWT".to_owned())?,
    };

    // Scope the application-owned PEM and the library's parsed key to signing.
    // jsonwebtoken does not promise zeroization of its internal key representation.
    let jwt = {
        let private_key = read_private_key(&config.private_key_path)?;
        let signing_key = EncodingKey::from_rsa_pem(private_key.as_slice())
            .map_err(|_| "GitHub App private key is not a valid RSA PEM key".to_owned())?;
        let mut header = Header::new(Algorithm::RS256);
        header.typ = Some("JWT".to_owned());
        Zeroizing::new(
            encode(&header, &claims, &signing_key)
                .map_err(|_| "could not sign GitHub App authentication JWT".to_owned())?,
        )
    };

    // The JWT is a short-lived credential; clear its application-owned
    // buffer after the installation-token exchange completes.
    request_installation_token(&config, repository, &jwt).map(Some)
}

fn load_config() -> Result<Option<AppConfig>, String> {
    config_from_values(
        env::var("SYNTRA_GITHUB_APP_CLIENT_ID").ok(),
        env::var("SYNTRA_GITHUB_APP_INSTALLATION_ID").ok(),
        env::var("SYNTRA_GITHUB_APP_PRIVATE_KEY_PATH").ok(),
    )
}

fn config_from_values(
    client_id: Option<String>,
    installation_id: Option<String>,
    private_key_path: Option<String>,
) -> Result<Option<AppConfig>, String> {
    let client_id = client_id.filter(|value| !value.trim().is_empty());
    let installation_id = installation_id.filter(|value| !value.trim().is_empty());
    let private_key_path = private_key_path.filter(|value| !value.trim().is_empty());

    let configured = [
        client_id.is_some(),
        installation_id.is_some(),
        private_key_path.is_some(),
    ];
    let count = configured.iter().filter(|value| **value).count();
    if count == 0 {
        return Ok(None);
    }
    if count != configured.len() {
        return Err(
            "GitHub App authentication requires all three SYNTRA_GITHUB_APP_* variables".to_owned(),
        );
    }

    let installation_id = installation_id
        .as_deref()
        .and_then(|value| value.trim().parse::<u64>().ok())
        .filter(|value| *value > 0)
        .ok_or_else(|| "SYNTRA_GITHUB_APP_INSTALLATION_ID must be a positive integer".to_owned())?;

    Ok(Some(AppConfig {
        client_id: client_id
            .expect("validated complete configuration")
            .trim()
            .to_owned(),
        installation_id,
        private_key_path: PathBuf::from(
            private_key_path
                .expect("validated complete configuration")
                .trim(),
        ),
    }))
}

/// Open and validate the key through descriptor-relative, no-follow traversal.
///
/// Parent directories are pinned one component at a time so pathname replacement
/// cannot redirect the final open. The final descriptor is checked for ownership,
/// regular-file type, restrictive permissions, and size before it is read.
#[cfg(unix)]
fn open_private_key_file(path: &Path) -> Result<File, String> {
    use nix::{
        fcntl::{OFlag, openat},
        sys::stat::Mode,
    };
    use std::os::unix::fs::MetadataExt;

    if !path.is_absolute() || path.file_name().is_none() {
        return Err("GitHub App private-key path must be absolute".to_owned());
    }

    let effective_uid = nix::unistd::Uid::effective().as_raw();
    let mut current = File::open("/")
        .map_err(|_| "could not safely open GitHub App private-key root".to_owned())?;
    validate_private_key_parent_metadata(
        &current
            .metadata()
            .map_err(|_| "could not inspect GitHub App private-key root".to_owned())?,
        effective_uid,
    )?;

    let parent = path
        .parent()
        .ok_or_else(|| "GitHub App private-key path has no parent directory".to_owned())?;
    for component in parent.components() {
        let std::path::Component::Normal(name) = component else {
            if matches!(component, std::path::Component::RootDir) {
                continue;
            }
            return Err("GitHub App private-key path contains an invalid component".to_owned());
        };
        let descriptor = openat(
            &current,
            name,
            OFlag::O_RDONLY | OFlag::O_DIRECTORY | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC,
            Mode::empty(),
        )
        .map_err(|_| "could not safely open a GitHub App private-key parent".to_owned())?;
        let next = File::from(descriptor);
        let metadata = next
            .metadata()
            .map_err(|_| "could not inspect an opened GitHub App private-key parent".to_owned())?;
        validate_private_key_parent_metadata(&metadata, effective_uid)?;
        current = next;
    }

    let file_name = path
        .file_name()
        .ok_or_else(|| "GitHub App private-key path has no file name".to_owned())?;
    let descriptor = openat(
        &current,
        file_name,
        OFlag::O_RDONLY | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC | OFlag::O_NONBLOCK,
        Mode::empty(),
    )
    .map_err(|_| "could not safely open GitHub App private-key file".to_owned())?;
    let file = File::from(descriptor);
    let metadata = file
        .metadata()
        .map_err(|_| "could not inspect opened GitHub App private-key file".to_owned())?;
    if !metadata.is_file() || metadata.uid() != effective_uid {
        return Err(
            "GitHub App private key must be a regular file owned by the effective user".to_owned(),
        );
    }
    if metadata.mode() & 0o077 != 0 {
        return Err(
            "GitHub App private-key file permissions are too broad; run chmod 600 on it".to_owned(),
        );
    }
    if metadata.len() == 0 || metadata.len() > MAX_PRIVATE_KEY_BYTES {
        return Err("GitHub App private-key file has an invalid size".to_owned());
    }
    Ok(file)
}

#[cfg(unix)]
fn validate_private_key_parent_metadata(
    metadata: &std::fs::Metadata,
    effective_uid: u32,
) -> Result<(), String> {
    use std::os::unix::fs::MetadataExt;

    if !metadata.is_dir() {
        return Err("GitHub App private-key parent components must be real directories".to_owned());
    }
    if metadata.uid() != 0 && metadata.uid() != effective_uid {
        return Err("GitHub App private-key parent has an untrusted owner".to_owned());
    }
    let mode = metadata.mode();
    if mode & 0o022 != 0 && !(metadata.uid() == 0 && mode & 0o1000 != 0) {
        return Err("GitHub App private-key parent is writable by other users".to_owned());
    }
    Ok(())
}

#[cfg(not(unix))]
fn open_private_key_file(_path: &Path) -> Result<File, String> {
    Err("GitHub App authentication is unsupported on this platform until secure handle-relative key loading is available".to_owned())
}

fn read_private_key(path: &Path) -> Result<Zeroizing<Vec<u8>>, String> {
    let file = open_private_key_file(path)?;
    let metadata = file
        .metadata()
        .map_err(|_| "could not inspect opened GitHub App private-key file".to_owned())?;
    let mut contents = Zeroizing::new(Vec::with_capacity(metadata.len() as usize));
    file.take(MAX_PRIVATE_KEY_BYTES + 1)
        .read_to_end(&mut contents)
        .map_err(|_| "could not read GitHub App private-key file".to_owned())?;
    if contents.is_empty() || contents.len() as u64 > MAX_PRIVATE_KEY_BYTES {
        return Err("GitHub App private-key file has an invalid size".to_owned());
    }
    Ok(contents)
}

fn validate_token_expiry(expires_at: &str, now: OffsetDateTime) -> Result<(), String> {
    let expiry = OffsetDateTime::parse(expires_at, &Rfc3339)
        .map_err(|_| "GitHub returned an invalid installation-token expiry timestamp".to_owned())?;
    if expiry <= now {
        return Err("GitHub returned an expired installation token".to_owned());
    }
    Ok(())
}

fn validate_token_permissions(
    permissions: &std::collections::BTreeMap<String, String>,
) -> Result<(), String> {
    for (permission, access) in permissions {
        if !matches!(
            permission.as_str(),
            "metadata" | "contents" | "pull_requests"
        ) || access != "read"
        {
            return Err(
                "GitHub installation token contains permissions outside the required read-only allowlist"
                    .to_owned(),
            );
        }
    }

    for required in ["contents", "pull_requests"] {
        if permissions.get(required).map(String::as_str) != Some("read") {
            return Err(format!(
                "GitHub installation token is missing {required}: read"
            ));
        }
    }

    Ok(())
}

fn repository_name_for_installation_token(repository_full_name: &str) -> Result<&str, String> {
    let Some((owner, repository_name)) = repository_full_name.split_once('/') else {
        return Err("GitHub App token scope requires OWNER/REPOSITORY form".to_owned());
    };

    let valid_component = |component: &str| {
        !component.is_empty()
            && component != "."
            && component != ".."
            && component
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
    };

    if !valid_component(owner) || !valid_component(repository_name) || repository_name.contains('/')
    {
        return Err(
            "GitHub App token scope requires a valid OWNER/REPOSITORY identifier".to_owned(),
        );
    }

    Ok(repository_name)
}

fn installation_token_request_body(repository_full_name: &str) -> Result<String, String> {
    // GitHub's installation-token API expects repository names here, not
    // OWNER/REPOSITORY. The installation ID identifies the owning account;
    // authenticated PR metadata is later bound to the trusted numeric repo ID.
    let repository_name = repository_name_for_installation_token(repository_full_name)?;

    Ok(serde_json::json!({
        "repositories": [repository_name],
        "permissions": {
            "contents": "read",
            "pull_requests": "read"
        }
    })
    .to_string())
}

#[derive(Deserialize)]
struct GitHubValidationErrors {
    errors: Option<Vec<GitHubValidationError>>,
}

#[derive(Deserialize)]
struct GitHubValidationError {
    field: Option<String>,
    code: Option<String>,
}

/// Convert GitHub's structured error response into a fixed, non-sensitive
/// diagnostic. Unknown response fields, including message text, are ignored.
fn installation_token_error_detail(status: u16, body: &[u8]) -> &'static str {
    if status == 422 {
        let Ok(value) = serde_json::from_slice::<GitHubValidationErrors>(body) else {
            return "github_error_details_unavailable";
        };
        let Some(errors) = value.errors else {
            return "github_validation_details_missing";
        };
        if errors.is_empty() {
            return "github_validation_details_missing";
        }

        for error in errors {
            match error.field.as_deref() {
                Some("repositories") => return "github_validation_field_repositories",
                Some("repository_ids") => return "github_validation_field_repository_ids",
                Some("permissions") => return "github_validation_field_permissions",
                Some("installation_id") => return "github_validation_field_installation_id",
                _ => {}
            }
            match error.code.as_deref() {
                Some("missing") => return "github_validation_code_missing",
                Some("missing_field") => return "github_validation_code_missing_field",
                Some("invalid") => return "github_validation_code_invalid",
                Some("already_exists") => return "github_validation_code_already_exists",
                Some("unprocessable") => return "github_validation_code_unprocessable",
                Some("custom") => return "github_validation_code_custom",
                _ => {}
            }
        }
        return "github_validation_error_unclassified";
    }

    match status {
        401 => "github_authentication_rejected",
        403 => "github_access_denied",
        404 => "github_resource_not_found",
        _ => "github_error_unclassified",
    }
}

#[derive(Deserialize)]
struct RepositoryInstallationResponse {
    id: u64,
    #[serde(default)]
    permissions: std::collections::BTreeMap<String, String>,
    // Only an explicit JSON null means the installation is unsuspended.
    // Missing or incorrectly typed state must fail closed.
    suspended_at: serde_json::Value,
}

fn validate_repository_installation_response(
    response_body: &[u8],
    expected_installation_id: u64,
) -> Result<(), String> {
    let installation: RepositoryInstallationResponse = serde_json::from_slice(response_body)
        .map_err(|_| "GitHub returned an invalid repository-installation response".to_owned())?;

    if installation.id != expected_installation_id {
        return Err(
            "configured GitHub App installation ID does not match the repository installation"
                .to_owned(),
        );
    }
    match installation.suspended_at {
        serde_json::Value::Null => {}
        serde_json::Value::String(_) => {
            return Err("GitHub App installation is suspended".to_owned());
        }
        _ => {
            return Err("GitHub returned an invalid repository-installation response".to_owned());
        }
    }
    for required in ["contents", "pull_requests"] {
        if installation.permissions.get(required).map(String::as_str) != Some("read") {
            return Err(format!(
                "GitHub App installation does not grant {required}: read"
            ));
        }
    }
    Ok(())
}

/// Verify the configured installation is the one installed on the requested
/// repository before creating an installation token. This is a read-only JWT
/// endpoint and prevents repeated token-creation attempts with mismatched
/// installation or repository configuration.
fn verify_repository_installation(
    agent: &ureq::Agent,
    config: &AppConfig,
    repository: &str,
    authorization: &str,
) -> Result<(), String> {
    let url = format!("https://api.github.com/repos/{repository}/installation");
    let response = agent
        .get(&url)
        .set("User-Agent", USER_AGENT)
        .set("Accept", "application/vnd.github+json")
        .set("X-GitHub-Api-Version", API_VERSION)
        .set("Authorization", authorization)
        .call()
        .map_err(|error| match error {
            ureq::Error::Status(401, _) => {
                "GitHub App JWT was rejected during repository installation lookup".to_owned()
            }
            ureq::Error::Status(403, _) => {
                "GitHub denied repository installation lookup".to_owned()
            }
            ureq::Error::Status(404, _) => {
                "GitHub App is not installed on the requested repository".to_owned()
            }
            ureq::Error::Status(_, _) => {
                "GitHub repository installation lookup was rejected".to_owned()
            }
            ureq::Error::Transport(_) => {
                "GitHub repository installation lookup failed at the transport layer".to_owned()
            }
        })?;

    let mut response_body = Zeroizing::new(Vec::new());
    response
        .into_reader()
        .take(MAX_RESPONSE_BYTES + 1)
        .read_to_end(&mut response_body)
        .map_err(|_| "could not read GitHub repository-installation response".to_owned())?;
    if response_body.len() as u64 > MAX_RESPONSE_BYTES {
        return Err("GitHub repository-installation response exceeded its size limit".to_owned());
    }

    validate_repository_installation_response(&response_body, config.installation_id)
}

fn request_installation_token(
    config: &AppConfig,
    repository: &str,
    jwt: &str,
) -> Result<Zeroizing<String>, String> {
    let url = format!(
        "https://api.github.com/app/installations/{}/access_tokens",
        config.installation_id
    );
    let body = installation_token_request_body(repository)?;

    let agent = ureq::AgentBuilder::new()
        .redirects(0)
        .timeout_connect(std::time::Duration::from_secs(10))
        .timeout(std::time::Duration::from_secs(30))
        .build();
    let authorization = Zeroizing::new(format!("Bearer {jwt}"));
    verify_repository_installation(&agent, config, repository, authorization.as_str())?;
    let response = agent
        .post(&url)
        .set("User-Agent", USER_AGENT)
        .set("Accept", "application/vnd.github+json")
        .set("Content-Type", "application/json")
        .set("X-GitHub-Api-Version", API_VERSION)
        .set("Authorization", authorization.as_str())
        .send_string(&body)
        .map_err(|error| match error {
            ureq::Error::Status(code, response) => {
                let mut error_body = Zeroizing::new(Vec::new());
                let read_result = response
                    .into_reader()
                    .take(MAX_RESPONSE_BYTES + 1)
                    .read_to_end(&mut error_body);
                let detail = if read_result.is_ok() && error_body.len() as u64 <= MAX_RESPONSE_BYTES
                {
                    installation_token_error_detail(code, &error_body)
                } else {
                    "github_error_details_unavailable"
                };
                format!(
                    "GitHub rejected the App installation-token request (HTTP {code}) [{detail}]"
                )
            }
            ureq::Error::Transport(_) => {
                "GitHub App installation-token request failed at the transport layer".to_owned()
            }
        })?;

    let mut response_body = Zeroizing::new(Vec::new());
    response
        .into_reader()
        .take(MAX_RESPONSE_BYTES + 1)
        .read_to_end(&mut response_body)
        .map_err(|_| "could not read GitHub installation-token response".to_owned())?;
    if response_body.len() as u64 > MAX_RESPONSE_BYTES {
        return Err("GitHub installation-token response exceeded its size limit".to_owned());
    }

    parse_installation_token_response(&response_body, OffsetDateTime::now_utc())
}

/// Parse GitHub's response without interpreting the installation token's
/// representation. GitHub may change token formats and lengths; the token is
/// an opaque credential whose expiry and granted permissions are validated
/// independently.
fn parse_installation_token_response(
    response_body: &[u8],
    now: OffsetDateTime,
) -> Result<Zeroizing<String>, String> {
    let mut token_response: InstallationTokenResponse = serde_json::from_slice(response_body)
        .map_err(|_| "GitHub returned an invalid installation-token response".to_owned())?;
    // Move the credential out of the deserialized response so its only owned
    // application-level copy is protected by Zeroizing.
    let token = Zeroizing::new(std::mem::take(&mut token_response.token));
    if token.trim().is_empty() || token.trim() != token.as_str() {
        return Err("GitHub returned an incomplete installation-token response".to_owned());
    }
    validate_token_expiry(&token_response.expires_at, now)?;
    validate_token_permissions(&token_response.permissions)?;
    Ok(token)
}

#[cfg(test)]
mod tests {
    #[test]
    fn github_app_user_agent_uses_package_version() {
        assert_eq!(
            super::USER_AGENT,
            concat!(
                "syntra-guardian/",
                env!("CARGO_PKG_VERSION"),
                " (read-only GitHub App client)"
            )
        );
    }

    #[cfg(unix)]
    use super::{MAX_PRIVATE_KEY_BYTES, open_private_key_file};
    use super::{
        config_from_values, installation_token_request_body, parse_installation_token_response,
        read_private_key, validate_token_expiry, validate_token_permissions,
    };
    #[cfg(unix)]
    use std::{
        fs::{self, OpenOptions},
        io::{Read, Write},
        path::{Path, PathBuf},
        sync::atomic::{AtomicU64, Ordering},
    };
    use time::{OffsetDateTime, format_description::well_known::Rfc3339};

    #[cfg(unix)]
    static NEXT_TEMP_ID: AtomicU64 = AtomicU64::new(0);

    #[cfg(unix)]
    fn temporary_path(label: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "syntra-guardian-{label}-{}-{}",
            std::process::id(),
            NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed)
        ))
    }

    #[cfg(unix)]
    fn write_private_key_fixture(path: &Path, bytes: &[u8], mode: u32) {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)
            .unwrap();
        file.write_all(bytes).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            file.set_permissions(fs::Permissions::from_mode(mode))
                .unwrap();
        }
        #[cfg(not(unix))]
        let _ = mode;
    }

    fn fixed_time(value: &str) -> OffsetDateTime {
        OffsetDateTime::parse(value, &Rfc3339).unwrap()
    }

    #[test]
    fn app_jwt_rs256_signing_round_trips_with_the_selected_crypto_provider() {
        use aws_lc_rs::{
            encoding::AsDer,
            rsa::{KeyPair, KeySize},
            signature::KeyPair as _,
        };
        use base64::{Engine as _, engine::general_purpose::STANDARD};
        use jsonwebtoken::{DecodingKey, Validation, decode};
        use zeroize::Zeroizing;

        fn test_pem(label: &str, der: &[u8]) -> Zeroizing<String> {
            let encoded = Zeroizing::new(STANDARD.encode(der));
            let mut pem = Zeroizing::new(format!("-----BEGIN {label}-----\n"));
            for line in encoded.as_bytes().chunks(64) {
                pem.push_str(std::str::from_utf8(line).expect("base64 is ASCII"));
                pem.push('\n');
            }
            pem.push_str(&format!("-----END {label}-----\n"));
            pem
        }

        // Generate an ephemeral test key. No private-key fixture is committed
        // or reused for real GitHub App authentication.
        let key_pair =
            KeyPair::generate(KeySize::Rsa2048).expect("ephemeral RSA key generation should work");
        let private_der = key_pair
            .as_der()
            .expect("ephemeral RSA private key should serialize");
        let public_der = key_pair
            .public_key()
            .as_der()
            .expect("ephemeral RSA public key should serialize");
        let private_pem = test_pem("PRIVATE KEY", private_der.as_ref());
        let public_pem = test_pem("PUBLIC KEY", public_der.as_ref());

        let claims = super::JwtClaims {
            iss: "syntra-guardian-test-app",
            iat: 1_800_000_000,
            exp: 1_800_000_480,
        };
        let signing_key = super::EncodingKey::from_rsa_pem(private_pem.as_bytes())
            .expect("ephemeral RSA private PEM should parse");
        let mut header = super::Header::new(super::Algorithm::RS256);
        header.typ = Some("JWT".to_owned());
        let token = super::encode(&header, &claims, &signing_key)
            .expect("RS256 signing should succeed with the selected provider");

        let verification_key = DecodingKey::from_rsa_pem(public_pem.as_bytes())
            .expect("ephemeral RSA public PEM should parse");
        let mut validation = Validation::new(super::Algorithm::RS256);
        validation.validate_exp = false;
        let decoded = decode::<serde_json::Value>(&token, &verification_key, &validation)
            .expect("RS256 signature should verify with the selected provider");

        assert_eq!(decoded.header.alg, super::Algorithm::RS256);
        assert_eq!(decoded.claims["iss"], "syntra-guardian-test-app");
        assert_eq!(decoded.claims["iat"], 1_800_000_000);
        assert_eq!(decoded.claims["exp"], 1_800_000_480);
    }

    #[test]
    fn app_authentication_is_disabled_when_no_values_are_set() {
        assert!(config_from_values(None, None, None).unwrap().is_none());
    }

    #[test]
    fn partial_app_configuration_fails_closed() {
        let error = config_from_values(
            Some("client-id".to_owned()),
            None,
            Some("/secure/key.pem".to_owned()),
        )
        .unwrap_err();
        assert!(error.contains("requires"));
    }

    #[test]
    fn installation_id_must_be_positive() {
        let error = config_from_values(
            Some("client-id".to_owned()),
            Some("0".to_owned()),
            Some("/secure/key.pem".to_owned()),
        )
        .unwrap_err();
        assert!(error.contains("positive integer"));
    }

    #[test]
    fn complete_configuration_is_accepted() {
        let config = config_from_values(
            Some(" client-id ".to_owned()),
            Some("12345".to_owned()),
            Some("/secure/key.pem".to_owned()),
        )
        .unwrap()
        .unwrap();
        assert_eq!(config.client_id, "client-id");
        assert_eq!(config.installation_id, 12345);
        assert_eq!(config.private_key_path.to_string_lossy(), "/secure/key.pem");
    }

    #[cfg(unix)]
    #[test]
    fn private_key_reader_accepts_a_restricted_regular_file() {
        let path = temporary_path("private-key");
        write_private_key_fixture(&path, b"test-key-material", 0o600);
        let contents = read_private_key(&path).unwrap();
        assert_eq!(contents.as_slice(), b"test-key-material");
        fs::remove_file(path).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn private_key_reader_rejects_symlinked_parent_component() {
        use std::os::unix::fs::{PermissionsExt, symlink};

        let real_parent = temporary_path("key-real-parent");
        let linked_parent = temporary_path("key-linked-parent");
        fs::create_dir(&real_parent).unwrap();
        fs::set_permissions(&real_parent, fs::Permissions::from_mode(0o700)).unwrap();
        let target = real_parent.join("private-key.pem");
        write_private_key_fixture(&target, b"test-key-material", 0o600);
        symlink(&real_parent, &linked_parent).unwrap();

        assert!(read_private_key(&linked_parent.join("private-key.pem")).is_err());

        fs::remove_file(target).unwrap();
        fs::remove_file(linked_parent).unwrap();
        fs::remove_dir(real_parent).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn private_key_reader_rejects_group_or_world_writable_parent() {
        use std::os::unix::fs::PermissionsExt;

        let parent = temporary_path("key-writable-parent");
        fs::create_dir(&parent).unwrap();
        fs::set_permissions(&parent, fs::Permissions::from_mode(0o777)).unwrap();
        let path = parent.join("private-key.pem");
        write_private_key_fixture(&path, b"test-key-material", 0o600);

        assert!(read_private_key(&path).is_err());

        fs::remove_file(path).unwrap();
        fs::set_permissions(&parent, fs::Permissions::from_mode(0o700)).unwrap();
        fs::remove_dir(parent).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn opened_private_key_remains_pinned_after_parent_rename_and_symlink_replacement() {
        use std::os::unix::fs::{PermissionsExt, symlink};

        let parent = temporary_path("key-pinned-parent");
        let moved_parent = temporary_path("key-pinned-parent-moved");
        let attacker_parent = temporary_path("key-replacement-parent");
        fs::create_dir(&parent).unwrap();
        fs::set_permissions(&parent, fs::Permissions::from_mode(0o700)).unwrap();
        fs::create_dir(&attacker_parent).unwrap();
        fs::set_permissions(&attacker_parent, fs::Permissions::from_mode(0o700)).unwrap();

        let key_path = parent.join("private-key.pem");
        let attacker_path = attacker_parent.join("private-key.pem");
        write_private_key_fixture(&key_path, b"original-private-key", 0o600);
        write_private_key_fixture(&attacker_path, b"attacker-private-key", 0o600);

        let mut opened = open_private_key_file(&key_path).unwrap();
        fs::rename(&parent, &moved_parent).unwrap();
        symlink(&attacker_parent, &parent).unwrap();

        let mut bytes = Vec::new();
        opened.read_to_end(&mut bytes).unwrap();
        assert_eq!(bytes, b"original-private-key");

        fs::remove_file(&parent).unwrap();
        fs::remove_file(moved_parent.join("private-key.pem")).unwrap();
        fs::remove_dir(moved_parent).unwrap();
        fs::remove_file(attacker_path).unwrap();
        fs::remove_dir(attacker_parent).unwrap();
    }

    #[cfg(not(unix))]
    #[test]
    fn private_key_reader_fails_closed_on_non_unix_platforms() {
        let error = read_private_key(std::path::Path::new("unused-key-path")).unwrap_err();
        assert!(error.contains("unsupported on this platform"));
    }

    #[cfg(unix)]
    #[test]
    fn private_key_reader_rejects_symlinks() {
        use std::os::unix::fs::symlink;
        let target = temporary_path("symlink-target");
        let link = temporary_path("symlink");
        write_private_key_fixture(&target, b"test-key-material", 0o600);
        symlink(&target, &link).unwrap();
        assert!(read_private_key(&link).is_err());
        fs::remove_file(link).unwrap();
        fs::remove_file(target).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn private_key_reader_rejects_broad_permissions() {
        let path = temporary_path("broad-permissions");
        write_private_key_fixture(&path, b"test-key-material", 0o644);
        let error = read_private_key(&path).unwrap_err();
        assert!(error.contains("permissions"));
        fs::remove_file(path).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn private_key_reader_rejects_empty_and_oversized_files() {
        let empty = temporary_path("empty-key");
        write_private_key_fixture(&empty, b"", 0o600);
        assert!(read_private_key(&empty).is_err());
        fs::remove_file(empty).unwrap();

        let oversized = temporary_path("oversized-key");
        let oversized_contents = vec![b'x'; MAX_PRIVATE_KEY_BYTES as usize + 1];
        write_private_key_fixture(&oversized, &oversized_contents, 0o600);
        assert!(read_private_key(&oversized).is_err());
        fs::remove_file(oversized).unwrap();
    }

    fn installation_token_response(token: &str) -> Vec<u8> {
        serde_json::to_vec(&serde_json::json!({
            "token": token,
            "expires_at": "2030-01-01T00:01:00Z",
            "permissions": {
                "metadata": "read",
                "contents": "read",
                "pull_requests": "read"
            }
        }))
        .unwrap()
    }

    #[test]
    fn repository_installation_preflight_accepts_exact_installation_and_required_permissions() {
        let body = serde_json::json!({
            "id": 12345,
            "permissions": {
                "metadata": "read",
                "contents": "read",
                "pull_requests": "read"
            },
            "repository_selection": "selected",
            "suspended_at": null
        });
        assert!(
            super::validate_repository_installation_response(
                &serde_json::to_vec(&body).unwrap(),
                12345
            )
            .is_ok()
        );
    }

    #[test]
    fn repository_installation_preflight_rejects_mismatched_installation_id() {
        let body = serde_json::json!({
            "id": 12346,
            "permissions": {"contents": "read", "pull_requests": "read"},
            "suspended_at": null
        });
        let error = super::validate_repository_installation_response(
            &serde_json::to_vec(&body).unwrap(),
            12345,
        )
        .unwrap_err();
        assert!(error.contains("does not match"));
    }

    #[test]
    fn repository_installation_preflight_rejects_suspended_installation() {
        let body = serde_json::json!({
            "id": 12345,
            "permissions": {"contents": "read", "pull_requests": "read"},
            "suspended_at": "2030-01-01T00:00:00Z"
        });
        let error = super::validate_repository_installation_response(
            &serde_json::to_vec(&body).unwrap(),
            12345,
        )
        .unwrap_err();
        assert!(error.contains("suspended"));
    }

    #[test]
    fn repository_installation_preflight_rejects_missing_required_permissions() {
        let body = serde_json::json!({
            "id": 12345,
            "permissions": {"contents": "read"},
            "suspended_at": null
        });
        let error = super::validate_repository_installation_response(
            &serde_json::to_vec(&body).unwrap(),
            12345,
        )
        .unwrap_err();
        assert!(error.contains("pull_requests: read"));
    }

    #[test]
    fn repository_installation_preflight_rejects_malformed_response() {
        let error =
            super::validate_repository_installation_response(b"not-json", 12345).unwrap_err();
        assert!(error.contains("invalid"));
    }

    #[test]
    fn repository_installation_preflight_rejects_missing_suspension_state() {
        let body = serde_json::json!({
            "id": 12345,
            "permissions": {"contents": "read", "pull_requests": "read"}
        });
        let error = super::validate_repository_installation_response(
            &serde_json::to_vec(&body).unwrap(),
            12345,
        )
        .unwrap_err();
        assert!(error.contains("invalid"));
    }

    #[test]
    fn repository_installation_preflight_rejects_invalid_suspension_state_type() {
        let body = serde_json::json!({
            "id": 12345,
            "permissions": {"contents": "read", "pull_requests": "read"},
            "suspended_at": false
        });
        let error = super::validate_repository_installation_response(
            &serde_json::to_vec(&body).unwrap(),
            12345,
        )
        .unwrap_err();
        assert!(error.contains("invalid"));
    }

    #[test]
    fn installation_token_request_is_scoped_to_repository_name_and_read_only_permissions() {
        let body: serde_json::Value =
            serde_json::from_str(&installation_token_request_body("example/project").unwrap())
                .unwrap();
        assert_eq!(body["repositories"], serde_json::json!(["project"]));
        assert_eq!(body["permissions"]["contents"], "read");
        assert_eq!(body["permissions"]["pull_requests"], "read");
        assert_eq!(body.as_object().unwrap().len(), 2);
        assert_eq!(body["repositories"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn installation_token_error_details_classify_repository_validation_without_echoing_body() {
        let body = br#"{
            "message": "Validation Failed",
            "errors": [{
                "resource": "Installation",
                "field": "repositories",
                "code": "invalid",
                "message": "private repository name must not be exposed"
            }]
        }"#;
        assert_eq!(
            super::installation_token_error_detail(422, body),
            "github_validation_field_repositories"
        );
    }

    #[test]
    fn installation_token_error_details_classify_permission_validation() {
        let body = br#"{
            "message": "Validation Failed",
            "errors": [{"field": "permissions", "code": "invalid"}]
        }"#;
        assert_eq!(
            super::installation_token_error_detail(422, body),
            "github_validation_field_permissions"
        );
    }

    #[test]
    fn installation_token_error_details_classify_code_when_field_is_absent() {
        let body = br#"{
            "message": "Validation Failed",
            "errors": [{
                "resource": "Installation",
                "code": "custom",
                "message": "private repository details must not be exposed"
            }]
        }"#;
        assert_eq!(
            super::installation_token_error_detail(422, body),
            "github_validation_code_custom"
        );
    }

    #[test]
    fn installation_token_error_details_classify_standard_validation_codes() {
        for (code, expected) in [
            ("missing", "github_validation_code_missing"),
            ("missing_field", "github_validation_code_missing_field"),
            ("invalid", "github_validation_code_invalid"),
            ("already_exists", "github_validation_code_already_exists"),
            ("unprocessable", "github_validation_code_unprocessable"),
        ] {
            let body = serde_json::json!({
                "errors": [{"code": code}]
            });
            assert_eq!(
                super::installation_token_error_detail(422, &serde_json::to_vec(&body).unwrap()),
                expected
            );
        }
    }

    #[test]
    fn installation_token_error_details_reject_unknown_or_malformed_payloads() {
        assert_eq!(
            super::installation_token_error_detail(422, br#"not-json"#),
            "github_error_details_unavailable"
        );
        assert_eq!(
            super::installation_token_error_detail(
                422,
                br#"{"message":"Validation Failed","errors":[{"field":"unknown"}]}"#
            ),
            "github_validation_error_unclassified"
        );
        assert_eq!(
            super::installation_token_error_detail(422, br#"{"message":"Validation Failed"}"#),
            "github_validation_details_missing"
        );
        assert_eq!(
            super::installation_token_error_detail(
                422,
                br#"{"message":"Validation Failed","errors":[]}"#
            ),
            "github_validation_details_missing"
        );
        assert_eq!(
            super::installation_token_error_detail(
                401,
                br#"{"message":"private data is ignored"}"#
            ),
            "github_authentication_rejected"
        );
        assert_eq!(
            super::installation_token_error_detail(
                403,
                br#"{"message":"private data is ignored"}"#
            ),
            "github_access_denied"
        );
    }

    #[test]
    fn installation_token_request_rejects_malformed_repository_identifiers() {
        for invalid in [
            "project",
            "/project",
            "example/",
            "example/project/extra",
            "example/.",
            "example/..",
            "example/invalid repository",
        ] {
            assert!(
                installation_token_request_body(invalid).is_err(),
                "accepted malformed repository identifier: {invalid}"
            );
        }
    }

    #[test]
    fn installation_token_response_accepts_classic_opaque_token() {
        let expected = "ghs_classic_short_fixture";
        let body = installation_token_response(expected);
        let token =
            parse_installation_token_response(&body, fixed_time("2030-01-01T00:00:00Z")).unwrap();
        assert_eq!(token.as_str(), expected);
    }

    #[test]
    fn installation_token_response_accepts_long_stateless_opaque_token() {
        // Synthetic JWT-shaped fixture: 520 characters, including the ghs_
        // prefix and two separators. No signature or claims are interpreted.
        let expected = format!(
            "ghs_{}.{}.{}",
            "A".repeat(171),
            "B".repeat(171),
            "C".repeat(172)
        );
        assert_eq!(expected.len(), 520);
        let body = installation_token_response(&expected);
        let token =
            parse_installation_token_response(&body, fixed_time("2030-01-01T00:00:00Z")).unwrap();
        assert_eq!(token.as_str(), expected);
    }

    #[test]
    fn token_permissions_accept_only_required_read_access() {
        let permissions = std::collections::BTreeMap::from([
            ("metadata".to_owned(), "read".to_owned()),
            ("contents".to_owned(), "read".to_owned()),
            ("pull_requests".to_owned(), "read".to_owned()),
        ]);
        assert!(validate_token_permissions(&permissions).is_ok());
    }

    #[test]
    fn token_permissions_reject_write_access() {
        let permissions =
            std::collections::BTreeMap::from([("pull_requests".to_owned(), "write".to_owned())]);
        let error = validate_token_permissions(&permissions).unwrap_err();
        assert!(error.contains("required read-only allowlist"));
    }

    #[test]
    fn token_permissions_reject_unknown_permissions() {
        let permissions = std::collections::BTreeMap::from([
            ("metadata".to_owned(), "read".to_owned()),
            ("contents".to_owned(), "read".to_owned()),
            ("pull_requests".to_owned(), "read".to_owned()),
            ("administration".to_owned(), "read".to_owned()),
        ]);
        assert!(validate_token_permissions(&permissions).is_err());
    }

    #[test]
    fn token_permissions_accept_omitted_implicit_metadata_read() {
        let permissions = std::collections::BTreeMap::from([
            ("contents".to_owned(), "read".to_owned()),
            ("pull_requests".to_owned(), "read".to_owned()),
        ]);
        assert!(validate_token_permissions(&permissions).is_ok());
    }

    #[test]
    fn token_permissions_reject_metadata_write() {
        let permissions = std::collections::BTreeMap::from([
            ("metadata".to_owned(), "write".to_owned()),
            ("contents".to_owned(), "read".to_owned()),
            ("pull_requests".to_owned(), "read".to_owned()),
        ]);
        assert!(validate_token_permissions(&permissions).is_err());
    }

    #[test]
    fn token_permissions_require_pull_requests_read() {
        let permissions = std::collections::BTreeMap::from([
            ("metadata".to_owned(), "read".to_owned()),
            ("contents".to_owned(), "read".to_owned()),
        ]);
        let error = validate_token_permissions(&permissions).unwrap_err();
        assert!(error.contains("pull_requests: read"));
    }

    #[test]
    fn token_permissions_require_contents_read() {
        let permissions = std::collections::BTreeMap::from([
            ("metadata".to_owned(), "read".to_owned()),
            ("pull_requests".to_owned(), "read".to_owned()),
        ]);
        let error = validate_token_permissions(&permissions).unwrap_err();
        assert!(error.contains("contents: read"));
    }

    #[test]
    fn token_permissions_reject_contents_write() {
        let permissions = std::collections::BTreeMap::from([
            ("metadata".to_owned(), "read".to_owned()),
            ("contents".to_owned(), "write".to_owned()),
            ("pull_requests".to_owned(), "read".to_owned()),
        ]);
        assert!(validate_token_permissions(&permissions).is_err());
    }

    #[test]
    fn token_expiry_accepts_a_future_rfc3339_timestamp() {
        let now = fixed_time("2030-01-01T00:00:00Z");
        assert!(validate_token_expiry("2030-01-01T00:01:00Z", now).is_ok());
    }

    #[test]
    fn token_expiry_rejects_an_expired_timestamp() {
        let now = fixed_time("2030-01-01T00:00:00Z");
        let error = validate_token_expiry("2029-12-31T23:59:59Z", now).unwrap_err();
        assert!(error.contains("expired"));
    }

    #[test]
    fn token_expiry_rejects_malformed_timestamps() {
        let now = fixed_time("2030-01-01T00:00:00Z");
        let error = validate_token_expiry("not-a-timestamp", now).unwrap_err();
        assert!(error.contains("invalid"));
    }
}
