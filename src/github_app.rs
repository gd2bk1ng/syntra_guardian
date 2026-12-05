//! Minimal, read-only GitHub App installation authentication.
//!
//! The private key is loaded from a local file and never accepted through an
//! environment variable, command-line argument, or repository file.

use std::{
    env,
    fs::{self, File},
    io::Read,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

use jsonwebtoken::{encode, Algorithm, EncodingKey, Header};
use serde::{Deserialize, Serialize};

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
) -> Result<Option<String>, String> {
    let Some(config) = load_config()? else {
        return Ok(None);
    };

    let private_key = read_private_key(&config.private_key_path)?;
    let signing_key = EncodingKey::from_rsa_pem(&private_key)
        .map_err(|_| "GitHub App private key is not a valid RSA PEM key".to_owned())?;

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
    let mut header = Header::new(Algorithm::RS256);
    header.typ = Some("JWT".to_owned());
    let jwt = encode(&header, &claims, &signing_key)
        .map_err(|_| "could not sign GitHub App authentication JWT".to_owned())?;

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
            "GitHub App authentication requires all three SYNTRA_GITHUB_APP_* variables"
                .to_owned(),
        );
    }

    let installation_id = installation_id
        .as_deref()
        .and_then(|value| value.trim().parse::<u64>().ok())
        .filter(|value| *value > 0)
        .ok_or_else(|| "SYNTRA_GITHUB_APP_INSTALLATION_ID must be a positive integer".to_owned())?;

    Ok(Some(AppConfig {
        client_id: client_id.expect("validated complete configuration").trim().to_owned(),
        installation_id,
        private_key_path: PathBuf::from(
            private_key_path.expect("validated complete configuration").trim(),
        ),
    }))
}

fn read_private_key(path: &std::path::Path) -> Result<Vec<u8>, String> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|_| "could not inspect GitHub App private-key file".to_owned())?;
    if !metadata.file_type().is_file() {
        return Err("GitHub App private key must be a regular, non-symlink file".to_owned());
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

    let file = File::open(path)
        .map_err(|_| "could not open GitHub App private-key file".to_owned())?;
    let mut contents = Vec::with_capacity(metadata.len() as usize);
    file.take(MAX_PRIVATE_KEY_BYTES + 1)
        .read_to_end(&mut contents)
        .map_err(|_| "could not read GitHub App private-key file".to_owned())?;
    if contents.is_empty() || contents.len() as u64 > MAX_PRIVATE_KEY_BYTES {
        return Err("GitHub App private-key file has an invalid size".to_owned());
    }
    Ok(contents)
}

fn request_installation_token(
    config: &AppConfig,
    repository: &str,
    jwt: &str,
) -> Result<String, String> {
    let url = format!(
        "https://api.github.com/app/installations/{}/access_tokens",
        config.installation_id
    );
    let body = serde_json::json!({
        "repositories": [repository],
        "permissions": {
            "contents": "read",
            "pull_requests": "read"
        }
    })
    .to_string();

    let agent = ureq::AgentBuilder::new()
        .timeout_connect(std::time::Duration::from_secs(10))
        .timeout_read(std::time::Duration::from_secs(20))
        .timeout_write(std::time::Duration::from_secs(10))
        .build();
    let response = agent
        .post(&url)
        .set("User-Agent", USER_AGENT)
        .set("Accept", "application/vnd.github+json")
        .set("Content-Type", "application/json")
        .set("X-GitHub-Api-Version", API_VERSION)
        .set("Authorization", &format!("Bearer {jwt}"))
        .send_string(&body)
        .map_err(|error| match error {
            ureq::Error::Status(code, _) => {
                format!("GitHub rejected the App installation-token request (HTTP {code})")
            }
            ureq::Error::Transport(_) => {
                "GitHub App installation-token request failed at the transport layer".to_owned()
            }
        })?;

    let mut response_body = Vec::new();
    response
        .into_reader()
        .take(MAX_RESPONSE_BYTES + 1)
        .read_to_end(&mut response_body)
        .map_err(|_| "could not read GitHub installation-token response".to_owned())?;
    if response_body.len() as u64 > MAX_RESPONSE_BYTES {
        return Err("GitHub installation-token response exceeded its size limit".to_owned());
    }

    let token_response: InstallationTokenResponse = serde_json::from_slice(&response_body)
        .map_err(|_| "GitHub returned an invalid installation-token response".to_owned())?;
    if token_response.token.trim().is_empty()
        || token_response.token.trim() != token_response.token
        || token_response.expires_at.trim().is_empty()
    {
        return Err("GitHub returned an incomplete installation-token response".to_owned());
    }

    for (permission, access) in &token_response.permissions {
        if !matches!(permission.as_str(), "metadata" | "contents" | "pull_requests")
            || access != "read"
        {
            return Err(
                "GitHub installation token contains permissions outside the read-only allowlist"
                    .to_owned(),
            );
        }
    }
    if token_response.permissions.get("contents").map(String::as_str) != Some("read")
        || token_response
            .permissions
            .get("pull_requests")
            .map(String::as_str)
            != Some("read")
    {
        return Err("GitHub installation token is missing required read permissions".to_owned());
    }

    Ok(token_response.token)
}

#[cfg(test)]
mod tests {
    use super::config_from_values;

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
}
