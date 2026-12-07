//! Minimal, read-only GitHub App installation authentication.
//!
//! The private key is loaded from a local file and never accepted through an
//! environment variable, command-line argument, or repository file.

use std::{
    env,
    fs::{File, OpenOptions},
    io::Read,
    path::Path,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

#[cfg(not(unix))]
use std::fs;

use jsonwebtoken::{Algorithm, EncodingKey, Header, encode};
use serde::{Deserialize, Serialize};
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use zeroize::Zeroizing;

const API_VERSION: &str = "2022-11-28";
const MAX_PRIVATE_KEY_BYTES: u64 = 16 * 1024;
const MAX_RESPONSE_BYTES: u64 = 64 * 1024;
const USER_AGENT: &str = "syntra-guardian/0.2 (read-only GitHub App client)";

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

/// Open and validate the key through the opened file handle.
///
/// On Unix, O_NOFOLLOW prevents the final path component from being replaced
/// with a symlink between validation and opening. The metadata checks are
/// performed on the opened descriptor, not on a prior path lookup.
fn open_private_key_file(path: &Path) -> Result<File, String> {
    #[cfg(unix)]
    let file = {
        use std::os::unix::fs::OpenOptionsExt;
        OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC | libc::O_NONBLOCK)
            .open(path)
            .map_err(|_| "could not safely open GitHub App private-key file".to_owned())?
    };

    // Non-Unix fallback: reject symlinks before opening and validate the
    // opened handle afterward. This is not claimed to provide Unix O_NOFOLLOW
    // race resistance on platforms without an equivalent safe std API.
    #[cfg(not(unix))]
    let file = {
        let before = fs::symlink_metadata(path)
            .map_err(|_| "could not inspect GitHub App private-key file".to_owned())?;
        if !before.file_type().is_file() {
            return Err("GitHub App private key must be a regular, non-symlink file".to_owned());
        }
        let opened = OpenOptions::new()
            .read(true)
            .open(path)
            .map_err(|_| "could not open GitHub App private-key file".to_owned())?;
        let after = opened
            .metadata()
            .map_err(|_| "could not inspect opened GitHub App private-key file".to_owned())?;
        if !after.is_file() || before.len() != after.len() {
            return Err("GitHub App private-key file changed while being opened".to_owned());
        }
        opened
    };

    let metadata = file
        .metadata()
        .map_err(|_| "could not inspect opened GitHub App private-key file".to_owned())?;
    if !metadata.is_file() {
        return Err("GitHub App private key must be a regular file".to_owned());
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if metadata.permissions().mode() & 0o077 != 0 {
            return Err(
                "GitHub App private-key file permissions are too broad; run chmod 600 on it"
                    .to_owned(),
            );
        }
    }

    if metadata.len() == 0 || metadata.len() > MAX_PRIVATE_KEY_BYTES {
        return Err("GitHub App private-key file has an invalid size".to_owned());
    }

    Ok(file)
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

    for required in ["metadata", "contents", "pull_requests"] {
        if permissions.get(required).map(String::as_str) != Some("read") {
            return Err(format!(
                "GitHub installation token is missing {required}: read"
            ));
        }
    }

    Ok(())
}

fn installation_token_request_body(repository: &str) -> String {
    serde_json::json!({
        "repositories": [repository],
        "permissions": {
            "contents": "read",
            "pull_requests": "read"
        }
    })
    .to_string()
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
    let body = installation_token_request_body(repository);

    let agent = ureq::AgentBuilder::new()
        .redirects(0)
        .timeout_connect(std::time::Duration::from_secs(10))
        .timeout(std::time::Duration::from_secs(30))
        .build();
    let authorization = Zeroizing::new(format!("Bearer {jwt}"));
    let response = agent
        .post(&url)
        .set("User-Agent", USER_AGENT)
        .set("Accept", "application/vnd.github+json")
        .set("Content-Type", "application/json")
        .set("X-GitHub-Api-Version", API_VERSION)
        .set("Authorization", authorization.as_str())
        .send_string(&body)
        .map_err(|error| match error {
            ureq::Error::Status(code, _) => {
                format!("GitHub rejected the App installation-token request (HTTP {code})")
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
    use super::{
        MAX_PRIVATE_KEY_BYTES, config_from_values, parse_installation_token_response,
        read_private_key, validate_token_expiry, validate_token_permissions,
    };
    use std::{
        fs::{self, OpenOptions},
        io::Write,
        path::{Path, PathBuf},
        sync::atomic::{AtomicU64, Ordering},
    };
    use time::{OffsetDateTime, format_description::well_known::Rfc3339};

    static NEXT_TEMP_ID: AtomicU64 = AtomicU64::new(0);

    fn temporary_path(label: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "syntra-guardian-{label}-{}-{}",
            std::process::id(),
            NEXT_TEMP_ID.fetch_add(1, Ordering::Relaxed)
        ))
    }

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
    fn installation_token_request_is_scoped_to_read_only_repository_permissions() {
        let body: serde_json::Value =
            serde_json::from_str(&installation_token_request_body("example/project")).unwrap();
        assert_eq!(body["repositories"], serde_json::json!(["example/project"]));
        assert_eq!(body["permissions"]["contents"], "read");
        assert_eq!(body["permissions"]["pull_requests"], "read");
        assert_eq!(body["permissions"].as_object().unwrap().len(), 2);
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
    fn token_permissions_require_metadata_read() {
        let permissions = std::collections::BTreeMap::from([
            ("contents".to_owned(), "read".to_owned()),
            ("pull_requests".to_owned(), "read".to_owned()),
        ]);
        let error = validate_token_permissions(&permissions).unwrap_err();
        assert!(error.contains("metadata: read"));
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
