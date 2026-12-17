use std::{env, io::Read, path::PathBuf, process, time::Duration};

use serde::Deserialize;
use syntra_guardian::{
    policy::load_trust_config,
    policy_loader::{
        GitObjectFormat, VerifiedPolicySource, VerifiedRepositoryIdentity, load_from_github_base,
    },
    report_v2::{
        PolicyMetadata, PolicySourceKind, PullRequestMetadata, ReviewReportV2, RuleSetMetadata,
        RuleVersion, TargetPolicyReportError, ToolMetadata,
    },
    review::{
        ChangedFile, InputCollectionStopReason, MAX_FILES, PatchByteBudget, PullRequestSnapshot,
        review,
    },
};
use zeroize::Zeroizing;

mod github_app;

const MAX_PAGES: u32 = 10;
const MAX_RESPONSE_BYTES: u64 = 4 * 1024 * 1024;
/// Maximum combined JSON response-body bytes across all changed-file pages.
const MAX_PR_FILE_RESPONSE_BYTES_TOTAL: u64 = 16 * 1024 * 1024;
const MAX_POLICY_COMMIT_RESPONSE_BYTES: u64 = 64 * 1024;
const MAX_POLICY_TREE_RESPONSE_BYTES: u64 = 1024 * 1024;
const MAX_POLICY_BLOB_RESPONSE_BYTES: u64 = 256 * 1024;
const GITHUB_REQUEST_DEADLINE: Duration = Duration::from_secs(30);
const DEFAULT_GITHUB_API_VERSION: &str = "2022-11-28";
const HASH_ALGORITHM_API_VERSION: &str = "2026-03-10";
const MAX_HASH_ALGORITHM_RESPONSE_BYTES: u64 = 16 * 1024;
const USER_AGENT: &str = concat!(
    "syntra-guardian/",
    env!("CARGO_PKG_VERSION"),
    " (read-only PR reviewer)"
);

#[derive(Deserialize)]
struct PullRequestResponse {
    title: String,
    html_url: String,
    state: String,
    draft: bool,
    base: GitRef,
    head: GitRef,
}

#[derive(Deserialize)]
struct RepositoryResponse {
    id: u64,
    full_name: String,
}

#[derive(Deserialize)]
struct RepositoryHashAlgorithmResponse {
    hash_algorithm: String,
}

#[derive(Deserialize)]
struct GitRef {
    #[serde(rename = "ref")]
    reference: String,
    sha: String,
    #[serde(default, rename = "repo")]
    repository: Option<RepositoryResponse>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ReportFormat {
    V1,
    V2,
}

#[derive(Debug)]
struct CliOptions {
    repository: String,
    pull_request_number: u64,
    trust_config_path: Option<PathBuf>,
    report_format: ReportFormat,
}

struct LoadedTargetPolicy {
    source: VerifiedPolicySource,
}

#[derive(Debug, Deserialize)]
struct FileResponse {
    filename: String,
    status: String,
    additions: u64,
    deletions: u64,
    patch: Option<String>,
}

#[derive(Debug)]
struct FileCollection {
    files: Vec<ChangedFile>,
    files_complete: bool,
    stop_reason: Option<InputCollectionStopReason>,
}

#[derive(Debug)]
struct FilePage {
    files: Vec<FileResponse>,
    response_bytes: u64,
}

#[derive(Debug)]
enum FilePageFetchError {
    ResponseByteLimitReached,
    Request(String),
}

#[derive(Debug)]
enum JsonFetchError {
    ResponseTooLarge,
    Other(String),
}

impl JsonFetchError {
    fn into_message(self, url: &str, max_response_bytes: u64) -> String {
        match self {
            Self::ResponseTooLarge if max_response_bytes == MAX_RESPONSE_BYTES => {
                format!("GitHub response exceeded the 4 MiB limit: {url}")
            }
            Self::ResponseTooLarge => {
                "GitHub response exceeded its resource-specific byte limit".to_owned()
            }
            Self::Other(message) => message,
        }
    }
}

const TOP_LEVEL_FAILURE_MESSAGE: &str =
    "guardian: operation failed; details withheld to protect sensitive information";
const CLI_USAGE: &str = "usage: guardian review OWNER/REPOSITORY PULL_REQUEST_NUMBER [--trust-config PATH --report-format v2]";

fn is_help_request(args: &[String]) -> bool {
    (args.len() == 2 && matches!(args[1].as_str(), "-h" | "--help"))
        || (args.len() == 3 && args[1] == "review" && matches!(args[2].as_str(), "-h" | "--help"))
}

fn main() {
    if run().is_err() {
        // Error values can contain response, transport, or credential-adjacent data.
        // Keep the process boundary deliberately non-interpolating: detailed
        // diagnostics remain available to internal classification and tests only.
        eprintln!("{TOP_LEVEL_FAILURE_MESSAGE}");
        process::exit(2);
    }
}

fn parse_cli_args(args: &[String]) -> Result<CliOptions, String> {
    if args.len() < 4 || args[1] != "review" {
        return Err(CLI_USAGE.to_owned());
    }

    let repository = args[2].clone();
    let number: u64 = args[3]
        .parse()
        .map_err(|_| "pull request number must be a positive integer")?;
    if number == 0 {
        return Err("pull request number must be positive".to_owned());
    }

    let mut trust_config_path = None;
    let mut report_format = ReportFormat::V1;
    let mut index = 4;
    while index < args.len() {
        match args[index].as_str() {
            "--trust-config" => {
                if trust_config_path.is_some() || index + 1 >= args.len() {
                    return Err("--trust-config must appear once with a path".to_owned());
                }
                trust_config_path = Some(PathBuf::from(&args[index + 1]));
                index += 2;
            }
            "--report-format" => {
                if report_format != ReportFormat::V1 || index + 1 >= args.len() {
                    return Err(
                        "--report-format must appear once with a supported value".to_owned()
                    );
                }
                if args[index + 1] != "v2" {
                    return Err("only --report-format v2 is supported".to_owned());
                }
                report_format = ReportFormat::V2;
                index += 2;
            }
            unknown => return Err(format!("unknown command-line option: {unknown}")),
        }
    }

    if trust_config_path.is_some() && report_format != ReportFormat::V2 {
        return Err("--trust-config requires explicit --report-format v2".to_owned());
    }

    Ok(CliOptions {
        repository,
        pull_request_number: number,
        trust_config_path,
        report_format,
    })
}

fn select_auth_token(
    app_token: Option<Zeroizing<String>>,
    legacy_token: Option<Zeroizing<String>>,
    require_app: bool,
) -> Result<Option<Zeroizing<String>>, String> {
    if require_app {
        return app_token.map(Some).ok_or_else(|| {
            "GDN-POLICY-AUTH-001: trusted policy mode requires configured GitHub App authentication"
                .to_owned()
        });
    }

    Ok(app_token.or_else(|| {
        legacy_token.filter(|token| !token.trim().is_empty() && token.trim() == token.as_str())
    }))
}

fn trusted_auth_failure_message(error: &str) -> String {
    const HTTP_REJECTION_PREFIX: &str = "GitHub rejected the App installation-token request (HTTP ";

    let detail = if let Some(remainder) = error.strip_prefix(HTTP_REJECTION_PREFIX) {
        let (status, category) = match remainder.split_once(") [") {
            Some((status, category)) => (status, category.strip_suffix(']')),
            None => (remainder.strip_suffix(')').unwrap_or(""), None),
        };
        let valid_status = status.len() == 3
            && status.bytes().all(|byte| byte.is_ascii_digit())
            && status
                .parse::<u16>()
                .is_ok_and(|code| (100..=599).contains(&code));

        if !valid_status {
            "unclassified_authentication_failure".to_owned()
        } else if let Some(category) = category {
            if matches!(
                category,
                "github_validation_field_repositories"
                    | "github_validation_field_repository_ids"
                    | "github_validation_field_permissions"
                    | "github_validation_field_installation_id"
                    | "github_validation_code_missing"
                    | "github_validation_code_missing_field"
                    | "github_validation_code_invalid"
                    | "github_validation_code_already_exists"
                    | "github_validation_code_unprocessable"
                    | "github_validation_code_custom"
                    | "github_validation_details_missing"
                    | "github_validation_error_unclassified"
                    | "github_error_details_unavailable"
                    | "github_authentication_rejected"
                    | "github_access_denied"
                    | "github_resource_not_found"
                    | "github_error_unclassified"
            ) {
                format!("github_http_status={status};{category}")
            } else {
                "unclassified_authentication_failure".to_owned()
            }
        } else {
            format!("github_http_status={status}")
        }
    } else {
        match error {
            "GitHub App authentication requires all three SYNTRA_GITHUB_APP_* variables" => {
                "app_configuration_incomplete"
            }
            "SYNTRA_GITHUB_APP_INSTALLATION_ID must be a positive integer" => {
                "installation_id_invalid"
            }
            "system clock is before the Unix epoch"
            | "system clock overflow while creating JWT" => "system_clock_invalid",
            "GitHub App private key is not a valid RSA PEM key" => "private_key_format_invalid",
            "could not sign GitHub App authentication JWT" => "jwt_signing_failed",
            "GitHub App installation-token request failed at the transport layer" => {
                "installation_token_transport_failed"
            }
            "GitHub App JWT was rejected during repository installation lookup" => {
                "github_app_jwt_rejected"
            }
            "GitHub denied repository installation lookup" => {
                "github_access_denied"
            }
            "GitHub App is not installed on the requested repository" => {
                "app_repository_installation_missing"
            }
            "configured GitHub App installation ID does not match the repository installation" => {
                "app_installation_id_mismatch"
            }
            "GitHub App installation is suspended" => "app_installation_suspended",
            _ if error
                .strip_prefix("GitHub App installation does not grant ")
                .and_then(|value| value.strip_suffix(": read"))
                .is_some_and(|permission| matches!(permission, "contents" | "pull_requests")) =>
            {
                "app_installation_permissions_insufficient"
            }
            "GitHub repository installation lookup was rejected"
            | "GitHub repository installation lookup failed at the transport layer"
            | "could not read GitHub repository-installation response"
            | "GitHub repository-installation response exceeded its size limit"
            | "GitHub returned an invalid repository-installation response" => {
                "repository_installation_preflight_failed"
            }
            "could not read GitHub installation-token response"
            | "GitHub installation-token response exceeded its size limit" => {
                "installation_token_response_unavailable"
            }
            "GitHub returned an invalid installation-token response"
            | "GitHub returned an incomplete installation-token response" => {
                "installation_token_response_invalid"
            }
            "GitHub returned an invalid installation-token expiry timestamp"
            | "GitHub returned an expired installation token" => {
                "installation_token_expiry_invalid"
            }
            "GitHub installation token contains permissions outside the required read-only allowlist" => {
                "installation_token_permissions_rejected"
            }
            _ if error
                .strip_prefix("GitHub installation token is missing ")
                .and_then(|value| value.strip_suffix(": read"))
                .is_some_and(|permission| {
                    matches!(permission, "metadata" | "contents" | "pull_requests")
                }) =>
            {
                "installation_token_permissions_rejected"
            }
            "GitHub App authentication is unsupported on this platform until secure handle-relative key loading is available" => {
                "platform_key_loading_unsupported"
            }
            _ if error.contains("private-key") || error.contains("private key") => {
                "private_key_validation_failed"
            }
            _ => "unclassified_authentication_failure",
        }.to_owned()
    };

    format!("GDN-POLICY-AUTH-002: GitHub authentication could not be established [{detail}]")
}

/// Convert trusted-mode PR-file collection errors to fixed, non-sensitive diagnostics.
/// GitHub URLs, response bodies, parser text, and transport details are never emitted.
fn trusted_input_failure_message(error: &str) -> String {
    let detail = if let Some(remainder) = error.strip_prefix("GitHub API returned HTTP ") {
        let status = remainder
            .split_once(" for ")
            .map(|(status, _)| status)
            .unwrap_or("");
        let valid_status = status.len() == 3
            && status.bytes().all(|byte| byte.is_ascii_digit())
            && status
                .parse::<u16>()
                .is_ok_and(|code| (100..=599).contains(&code));

        if valid_status {
            format!("github_http_status={status}")
        } else {
            "github_file_collection_failed".to_owned()
        }
    } else if error.starts_with("GitHub API transport error: ") {
        "github_transport_failure".to_owned()
    } else if error.starts_with("could not read GitHub response: ") {
        "github_response_read_failure".to_owned()
    } else if error.starts_with("could not parse GitHub response from ") {
        "github_response_invalid_json".to_owned()
    } else if error.starts_with("GitHub response exceeded the 4 MiB limit: ")
        || error == "GitHub response exceeded its resource-specific byte limit"
    {
        "github_response_too_large".to_owned()
    } else {
        "github_file_collection_failed".to_owned()
    };

    format!(
        "GDN-POLICY-INPUT-001: pull request file input could not be collected completely [{detail}]"
    )
}

fn run() -> Result<(), String> {
    let args: Vec<String> = env::args().collect();
    if is_help_request(&args) {
        println!("{CLI_USAGE}");
        return Ok(());
    }
    let options = parse_cli_args(&args)?;
    let repo = &options.repository;
    let Some((owner, name)) = repo.split_once('/') else {
        return Err("repository must be in OWNER/REPOSITORY form".to_owned());
    };
    let valid_component = |part: &str| {
        !part.is_empty()
            && part != "."
            && part != ".."
            && part
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
    };
    if !valid_component(owner) || !valid_component(name) || name.contains('/') {
        return Err("repository must contain valid OWNER and REPOSITORY names".to_owned());
    }

    // Read and validate operator-owned trust configuration before any network
    // access. A supplied but invalid file is never treated as no-policy mode.
    let trust_config = options
        .trust_config_path
        .as_deref()
        .map(|path| {
            load_trust_config(path).map_err(|_| {
                "GDN-POLICY-TRUST-001: trust configuration could not be safely loaded or validated"
                    .to_owned()
            })
        })
        .transpose()?;

    let app_token = match github_app::installation_token_for_repository(repo) {
        Ok(token) => token,
        Err(error) if trust_config.is_some() => {
            return Err(trusted_auth_failure_message(&error));
        }
        Err(error) => return Err(error),
    };
    // Trusted-policy mode requires the permission-validated GitHub App
    // installation token. An arbitrary environment token cannot prove its
    // effective permissions and is never a fallback for policy provenance.
    // The legacy operator-managed token remains available only to ordinary
    // read-only review mode.
    let legacy_token = if trust_config.is_none() {
        env::var("GITHUB_TOKEN").ok().map(Zeroizing::new)
    } else {
        None
    };
    let auth_token = select_auth_token(app_token, legacy_token, trust_config.is_some())?;
    let auth_token_ref = auth_token.as_ref().map(|token| token.as_str());
    if trust_config.is_some() && auth_token_ref.is_none() {
        return Err(
            "GDN-POLICY-AUTH-001: trusted policy mode requires an authenticated GitHub token"
                .to_owned(),
        );
    }

    let base_url = format!(
        "https://api.github.com/repos/{repo}/pulls/{}",
        options.pull_request_number
    );
    let pr: PullRequestResponse = match get_json(&base_url, auth_token_ref) {
        Ok(pr) => pr,
        Err(_) if trust_config.is_some() => {
            return Err(
                "GDN-POLICY-METADATA-001: authenticated pull request metadata could not be verified"
                    .to_owned(),
            );
        }
        Err(error) => return Err(error),
    };
    if pr.state != "open" {
        eprintln!("notice: pull request state is {}", pr.state);
    }

    // Bind policy trust to the canonical repository identity and exact base
    // branch/commit returned by authenticated GitHub PR metadata.
    let canonical_base_ref = format!("refs/heads/{}", pr.base.reference);
    let loaded_policy = if let Some(trust_config) = trust_config.as_ref() {
        let base_repository = pr.base.repository.as_ref().ok_or_else(|| {
            "GDN-POLICY-IDENTITY-001: pull request base repository metadata is missing".to_owned()
        })?;
        if !base_repository.full_name.eq_ignore_ascii_case(repo) {
            return Err(
                "GDN-POLICY-IDENTITY-001: pull request base repository does not match the requested repository"
                    .to_owned(),
            );
        }
        let trusted_repository = trust_config
            .trusted_repository(base_repository.id, &canonical_base_ref)
            .map_err(|_| {
                "GDN-POLICY-TRUST-002: repository ID or exact base ref is not trusted".to_owned()
            })?;
        let identity = VerifiedRepositoryIdentity::from_pull_request_metadata(
            base_repository.id,
            &base_repository.full_name,
            trusted_repository,
        )
        .map_err(|_| {
            "GDN-POLICY-IDENTITY-002: authenticated repository identity failed trust binding"
                .to_owned()
        })?;
        let object_format =
            get_repository_object_format(&identity, auth_token_ref).map_err(|_| {
                "GDN-POLICY-FORMAT-001: repository hash algorithm could not be verified".to_owned()
            })?;
        let source = load_from_github_base(
            &identity,
            trusted_repository,
            &canonical_base_ref,
            object_format,
            &pr.base.sha,
            |url| {
                let limit = policy_response_limit(url)?;
                get_github_json_with_limit(url, auth_token_ref, limit)
            },
        )
        .map_err(|_| {
            "GDN-POLICY-SOURCE-001: exact base policy source could not be verified".to_owned()
        })?;
        Some(LoadedTargetPolicy { source })
    } else {
        None
    };

    let canonical_repository = pr
        .base
        .repository
        .as_ref()
        .map(|repository| repository.full_name.clone())
        .unwrap_or_else(|| repo.to_owned());

    let collection_result = collect_files_with_response_budget(
        MAX_PR_FILE_RESPONSE_BYTES_TOTAL,
        |page, remaining_bytes| {
            let url = format!("{base_url}/files?per_page=100&page={page}");
            fetch_file_page_with_budget(&url, auth_token_ref, remaining_bytes)
        },
    );
    let collection = match collection_result {
        Ok(collection) => collection,
        Err(error) if trust_config.is_some() => {
            return Err(trusted_input_failure_message(&error));
        }
        Err(error) => return Err(error),
    };

    if matches!(
        collection.stop_reason.as_ref(),
        Some(InputCollectionStopReason::PatchByteLimitReached)
    ) {
        eprintln!("notice: stopping at the configured 2 MiB combined patch limit");
    }
    if matches!(
        collection.stop_reason.as_ref(),
        Some(InputCollectionStopReason::ResponseByteLimitReached)
    ) {
        eprintln!("notice: stopping at the configured 16 MiB combined PR file response-body limit");
    }

    let snapshot = PullRequestSnapshot {
        title: pr.title,
        html_url: pr.html_url,
        state: pr.state,
        draft: pr.draft,
        base_sha: pr.base.sha,
        head_sha: pr.head.sha,
        files: collection.files,
        files_complete: collection.files_complete,
        collection_stop_reason: collection.stop_reason,
    };

    match options.report_format {
        ReportFormat::V1 => {
            let report = review(&snapshot);
            println!(
                "{}",
                serde_json::to_string_pretty(&report).map_err(|error| error.to_string())?
            );
            if !report.input_complete {
                return Err(
                    "review input is incomplete; inspect the JSON limitations before relying on findings"
                        .to_owned(),
                );
            }
        }
        ReportFormat::V2 => {
            let mut report = build_schema_v2_report(
                &snapshot,
                canonical_repository,
                pr.base.repository.as_ref().map(|repository| repository.id),
                Some(canonical_base_ref),
                options.pull_request_number,
            )?;
            if let Some(loaded) = loaded_policy {
                report
                    .apply_verified_target_policy(&loaded.source, &snapshot)
                    .map_err(|error| match error {
                        TargetPolicyReportError::InvalidPolicyUtf8 => {
                            "GDN-POLICY-PARSE-001: verified target policy is not valid UTF-8".to_owned()
                        }
                        TargetPolicyReportError::PolicyParseFailed => {
                            "GDN-POLICY-PARSE-002: verified target policy failed strict schema validation".to_owned()
                        }
                        _ => "GDN-POLICY-REPORT-001: target policy report construction failed".to_owned(),
                    })?;
            }
            println!(
                "{}",
                serde_json::to_string_pretty(&report).map_err(|error| error.to_string())?
            );
            if !report.report_complete {
                return Err(
                    "review report is incomplete; inspect the v2 checks and limitations before relying on findings"
                        .to_owned(),
                );
            }
        }
    }
    Ok(())
}

fn build_schema_v2_report(
    snapshot: &PullRequestSnapshot,
    repository: String,
    repository_id: Option<u64>,
    base_ref: Option<String>,
    pull_request_number: u64,
) -> Result<ReviewReportV2, String> {
    let rules = [
        ("GDN-META-001", 1),
        ("GDN-DIFF-001", 1),
        ("GDN-WORKFLOW-001", 3),
        ("GDN-DEPENDENCY-001", 2),
        ("GDN-TEST-001", 3),
        ("GDN-API-001", 3),
        ("GDN-POLICY-001", 1),
    ]
    .into_iter()
    .map(|(rule_id, version)| RuleVersion {
        rule_id: rule_id.to_owned(),
        version,
    })
    .collect();

    ReviewReportV2::from_snapshot(
        snapshot,
        ToolMetadata {
            name: "syntra-guardian".to_owned(),
            package_version: env!("CARGO_PKG_VERSION").to_owned(),
            build_revision: option_env!("GITHUB_SHA").map(str::to_owned),
        },
        RuleSetMetadata {
            id: "guardian-default".to_owned(),
            version: 1,
            rules,
        },
        PullRequestMetadata {
            repository,
            repository_id,
            base_ref,
            number: pull_request_number,
            url: snapshot.html_url.clone(),
            title: snapshot.title.clone(),
            state: snapshot.state.clone(),
            draft: snapshot.draft,
        },
        PolicyMetadata {
            source: PolicySourceKind::CompiledIn,
            revision: None,
            content_hash: None,
            verified: false,
        },
    )
    .map_err(|_| "schema-v2 report construction failed".to_owned())
}

fn get_repository_object_format(
    identity: &VerifiedRepositoryIdentity,
    auth_token: Option<&str>,
) -> Result<GitObjectFormat, String> {
    let url = format!(
        "https://api.github.com/repos/{}/hash-algorithm",
        identity.full_name()
    );
    let response: RepositoryHashAlgorithmResponse = get_github_json_with_version_and_limit(
        &url,
        auth_token,
        MAX_HASH_ALGORITHM_RESPONSE_BYTES,
        HASH_ALGORITHM_API_VERSION,
    )?;
    GitObjectFormat::parse(&response.hash_algorithm)
}

fn policy_response_limit(url: &str) -> Result<u64, String> {
    if url.contains("/git/commits/") {
        Ok(MAX_POLICY_COMMIT_RESPONSE_BYTES)
    } else if url.contains("/git/trees/") {
        Ok(MAX_POLICY_TREE_RESPONSE_BYTES)
    } else if url.contains("/git/blobs/") {
        Ok(MAX_POLICY_BLOB_RESPONSE_BYTES)
    } else {
        Err("policy loader requested an unsupported GitHub API resource".to_owned())
    }
}

/// Compatibility wrapper for collector tests that do not model HTTP bytes.
#[cfg(test)]
fn collect_files<F>(mut fetch_page: F) -> Result<FileCollection, String>
where
    F: FnMut(u32) -> Result<Vec<FileResponse>, String>,
{
    collect_files_with_response_budget(
        MAX_PR_FILE_RESPONSE_BYTES_TOTAL,
        |page, _remaining_bytes| {
            let files = fetch_page(page).map_err(FilePageFetchError::Request)?;
            Ok(FilePage {
                files,
                response_bytes: 0,
            })
        },
    )
}

/// Collect changed files through bounded pagination and a cumulative response-body budget.
///
/// Ordinary request failures reject the entire collection. Reaching the
/// aggregate response-body budget preserves only prior complete pages and
/// marks the snapshot explicitly incomplete.
fn collect_files_with_response_budget<F>(
    max_response_bytes_total: u64,
    mut fetch_page: F,
) -> Result<FileCollection, String>
where
    F: FnMut(u32, u64) -> Result<FilePage, FilePageFetchError>,
{
    if max_response_bytes_total == 0 {
        return Err("aggregate PR file response budget must be nonzero".to_owned());
    }

    let mut files = Vec::new();
    let mut files_complete = false;
    let mut patch_budget = PatchByteBudget::default();
    let mut stop_reason = None;
    let mut response_bytes_used = 0_u64;

    'pages: for page in 1..=MAX_PAGES {
        let remaining_bytes = max_response_bytes_total - response_bytes_used;
        if remaining_bytes == 0 {
            stop_reason = Some(InputCollectionStopReason::ResponseByteLimitReached);
            break;
        }
        let batch = match fetch_page(page, remaining_bytes) {
            Ok(batch) => batch,
            Err(FilePageFetchError::ResponseByteLimitReached) => {
                stop_reason = Some(InputCollectionStopReason::ResponseByteLimitReached);
                break;
            }
            Err(FilePageFetchError::Request(error)) => return Err(error),
        };
        if batch.response_bytes > remaining_bytes {
            stop_reason = Some(InputCollectionStopReason::ResponseByteLimitReached);
            break;
        }
        response_bytes_used = response_bytes_used
            .checked_add(batch.response_bytes)
            .ok_or_else(|| "aggregate PR file response byte accounting overflowed".to_owned())?;

        let count = batch.files.len();
        for file in batch.files {
            if files.len() >= MAX_FILES {
                stop_reason = Some(InputCollectionStopReason::FileCountLimitReached);
                break 'pages;
            }
            if !patch_budget.try_include(file.patch.as_deref()) {
                stop_reason = patch_budget.stop_reason();
                break 'pages;
            }
            files.push(ChangedFile {
                filename: file.filename,
                status: file.status,
                additions: file.additions,
                deletions: file.deletions,
                patch: file.patch,
            });
        }
        if count < 100 {
            files_complete = true;
            break;
        }
    }

    if !files_complete && stop_reason.is_none() {
        stop_reason = Some(InputCollectionStopReason::PageLimitReached);
    }

    Ok(FileCollection {
        files,
        files_complete,
        stop_reason,
    })
}

fn get_json<T: for<'de> Deserialize<'de>>(
    url: &str,
    auth_token: Option<&str>,
) -> Result<T, String> {
    get_json_with_limit(url, auth_token, MAX_RESPONSE_BYTES)
}

fn get_github_json_with_limit<T: for<'de> Deserialize<'de>>(
    url: &str,
    auth_token: Option<&str>,
    max_response_bytes: u64,
) -> Result<T, String> {
    get_github_json_with_version_and_limit(
        url,
        auth_token,
        max_response_bytes,
        DEFAULT_GITHUB_API_VERSION,
    )
}

fn get_github_json_with_version_and_limit<T: for<'de> Deserialize<'de>>(
    url: &str,
    auth_token: Option<&str>,
    max_response_bytes: u64,
    api_version: &str,
) -> Result<T, String> {
    get_github_json_with_version_and_limit_and_size(
        url,
        auth_token,
        max_response_bytes,
        api_version,
    )
    .map(|(value, _)| value)
    .map_err(|error| error.into_message(url, max_response_bytes))
}

/// Validate an API-relative path and query without permitting caller-controlled routing.
fn validate_github_api_path_and_query(path_and_query: &str) -> Result<(), &'static str> {
    let (path, query) = path_and_query
        .split_once('?')
        .map_or((path_and_query, None), |(path, query)| (path, Some(query)));

    if path.is_empty()
        || path.starts_with('/')
        || path.contains('#')
        || path.contains('@')
        || path.contains('\\')
        || path.bytes().any(|byte| byte.is_ascii_control())
    {
        return Err("GitHub API request URL is malformed");
    }

    if let Some(query) = query {
        let segments: Vec<&str> = path.split('/').collect();
        let is_valid_repository_component = |component: &str| {
            !component.is_empty()
                && component != "."
                && component != ".."
                && component
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
        };

        let is_exact_pr_files_route = segments.len() == 6
            && segments[0] == "repos"
            && is_valid_repository_component(segments[1])
            && is_valid_repository_component(segments[2])
            && segments[3] == "pulls"
            && segments[4]
                .parse::<u64>()
                .is_ok_and(|number| number > 0 && number.to_string() == segments[4])
            && segments[5] == "files";
        let is_bounded_pagination_query = query
            .strip_prefix("per_page=100&page=")
            .and_then(|page| page.parse::<u32>().ok().map(|number| (page, number)))
            .is_some_and(|(page, number)| {
                (1..=MAX_PAGES).contains(&number) && number.to_string() == page
            });

        if !is_exact_pr_files_route || !is_bounded_pagination_query {
            return Err("GitHub API request URL is malformed");
        }
    }

    Ok(())
}

fn get_github_json_with_version_and_limit_and_size<T: for<'de> Deserialize<'de>>(
    url: &str,
    auth_token: Option<&str>,
    max_response_bytes: u64,
    api_version: &str,
) -> Result<(T, u64), JsonFetchError> {
    let path = url.strip_prefix("https://api.github.com/").ok_or_else(|| {
        JsonFetchError::Other("GitHub API request must use the exact HTTPS API origin".to_owned())
    })?;
    validate_github_api_path_and_query(path)
        .map_err(|message| JsonFetchError::Other(message.to_owned()))?;
    get_json_with_limit_and_version_and_size(url, auth_token, max_response_bytes, api_version)
}

fn get_json_with_limit<T: for<'de> Deserialize<'de>>(
    url: &str,
    auth_token: Option<&str>,
    max_response_bytes: u64,
) -> Result<T, String> {
    get_json_with_limit_and_version(
        url,
        auth_token,
        max_response_bytes,
        DEFAULT_GITHUB_API_VERSION,
    )
}

fn get_json_with_limit_and_version<T: for<'de> Deserialize<'de>>(
    url: &str,
    auth_token: Option<&str>,
    max_response_bytes: u64,
    api_version: &str,
) -> Result<T, String> {
    get_json_with_limit_and_version_and_size(url, auth_token, max_response_bytes, api_version)
        .map(|(value, _)| value)
        .map_err(|error| error.into_message(url, max_response_bytes))
}

fn get_json_with_limit_and_version_and_size<T: for<'de> Deserialize<'de>>(
    url: &str,
    auth_token: Option<&str>,
    max_response_bytes: u64,
    api_version: &str,
) -> Result<(T, u64), JsonFetchError> {
    get_json_with_timeouts_and_size(
        url,
        auth_token,
        max_response_bytes,
        api_version,
        Duration::from_secs(10),
        GITHUB_REQUEST_DEADLINE,
    )
}

#[cfg(test)]
fn get_json_with_timeouts<T: for<'de> Deserialize<'de>>(
    url: &str,
    auth_token: Option<&str>,
    max_response_bytes: u64,
    api_version: &str,
    connect_timeout: Duration,
    total_timeout: Duration,
) -> Result<T, String> {
    get_json_with_timeouts_and_size(
        url,
        auth_token,
        max_response_bytes,
        api_version,
        connect_timeout,
        total_timeout,
    )
    .map(|(value, _)| value)
    .map_err(|error| error.into_message(url, max_response_bytes))
}

fn get_json_with_timeouts_and_size<T: for<'de> Deserialize<'de>>(
    url: &str,
    auth_token: Option<&str>,
    max_response_bytes: u64,
    api_version: &str,
    connect_timeout: Duration,
    total_timeout: Duration,
) -> Result<(T, u64), JsonFetchError> {
    if max_response_bytes == 0 {
        return Err(JsonFetchError::Other(
            "GitHub response limit must be nonzero".to_owned(),
        ));
    }
    if connect_timeout.is_zero() || total_timeout.is_zero() {
        return Err(JsonFetchError::Other(
            "GitHub request timeouts must be nonzero".to_owned(),
        ));
    }
    let config = ureq::Agent::config_builder()
        .max_redirects(0)
        .http_status_as_error(false)
        .timeout_connect(Some(connect_timeout))
        .timeout_global(Some(total_timeout))
        .build();
    let agent = ureq::Agent::new_with_config(config);
    let mut request = agent
        .get(url)
        .header("User-Agent", USER_AGENT)
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", api_version);
    if let Some(token) = auth_token {
        // Keep the application-owned authorization-header buffer short-lived.
        let authorization = Zeroizing::new(format!("Bearer {token}"));
        request = request.header("Authorization", authorization.as_str());
    }
    let mut response = request
        .call()
        .map_err(|error| JsonFetchError::Other(format!("GitHub API transport error: {error}")))?;
    let status = response.status().as_u16();
    if !(200..300).contains(&status) {
        return Err(JsonFetchError::Other(format!(
            "GitHub API returned HTTP {status} for {url}"
        )));
    }

    // A one-byte sentinel distinguishes an exact-limit body from an oversized
    // one. The sentinel is never parsed or retained in a successful response.
    let read_limit = max_response_bytes.saturating_add(1);
    let mut body = Vec::new();
    response
        .body_mut()
        .as_reader()
        .take(read_limit)
        .read_to_end(&mut body)
        .map_err(|error| {
            JsonFetchError::Other(format!("could not read GitHub response: {error}"))
        })?;
    if body.len() as u64 > max_response_bytes {
        return Err(JsonFetchError::ResponseTooLarge);
    }
    let response_bytes = body.len() as u64;
    let value = serde_json::from_slice(&body).map_err(|error| {
        JsonFetchError::Other(format!(
            "could not parse GitHub response from {url}: {error}"
        ))
    })?;
    Ok((value, response_bytes))
}

fn fetch_file_page_with_budget(
    url: &str,
    auth_token: Option<&str>,
    remaining_bytes: u64,
) -> Result<FilePage, FilePageFetchError> {
    if remaining_bytes == 0 {
        return Err(FilePageFetchError::ResponseByteLimitReached);
    }
    let response_limit = remaining_bytes.min(MAX_RESPONSE_BYTES);
    match get_github_json_with_version_and_limit_and_size::<Vec<FileResponse>>(
        url,
        auth_token,
        response_limit,
        DEFAULT_GITHUB_API_VERSION,
    ) {
        Ok((files, response_bytes)) => Ok(FilePage {
            files,
            response_bytes,
        }),
        Err(JsonFetchError::ResponseTooLarge) if remaining_bytes <= MAX_RESPONSE_BYTES => {
            Err(FilePageFetchError::ResponseByteLimitReached)
        }
        Err(error) => Err(FilePageFetchError::Request(
            error.into_message(url, response_limit),
        )),
    }
}

#[cfg(test)]
mod collection_tests {
    use super::*;

    fn file(index: usize, patch: Option<String>) -> FileResponse {
        FileResponse {
            filename: format!("src/file_{index}.rs"),
            status: "modified".to_owned(),
            additions: 1,
            deletions: 0,
            patch,
        }
    }

    fn files(count: usize) -> Vec<FileResponse> {
        (0..count)
            .map(|index| file(index, Some("+change".to_owned())))
            .collect()
    }

    #[test]
    fn short_page_marks_collection_complete() {
        let collection = collect_files(|page| {
            assert_eq!(page, 1);
            Ok(files(3))
        })
        .unwrap();

        assert_eq!(collection.files.len(), 3);
        assert!(collection.files_complete);
        assert_eq!(collection.stop_reason, None);
    }

    #[test]
    fn full_page_fetches_next_page_before_marking_complete() {
        let mut requested_pages = Vec::new();
        let collection = collect_files(|page| {
            requested_pages.push(page);
            Ok(if page == 1 { files(100) } else { files(2) })
        })
        .unwrap();

        assert_eq!(requested_pages, vec![1, 2]);
        assert_eq!(collection.files.len(), 102);
        assert!(collection.files_complete);
        assert_eq!(collection.stop_reason, None);
    }

    #[test]
    fn ten_full_pages_stop_with_explicit_page_limit() {
        let mut requested_pages = Vec::new();
        let collection = collect_files(|page| {
            requested_pages.push(page);
            Ok(files(100))
        })
        .unwrap();

        assert_eq!(requested_pages, (1..=MAX_PAGES).collect::<Vec<_>>());
        assert_eq!(collection.files.len(), 1_000);
        assert!(!collection.files_complete);
        assert_eq!(
            collection.stop_reason,
            Some(InputCollectionStopReason::PageLimitReached)
        );
    }

    #[test]
    fn aggregate_response_budget_accepts_exact_total_when_final_page_is_short() {
        let collection = collect_files_with_response_budget(10, |page, remaining| {
            assert_eq!(page, 1);
            assert_eq!(remaining, 10);
            Ok(FilePage {
                files: files(2),
                response_bytes: 10,
            })
        })
        .unwrap();

        assert_eq!(collection.files.len(), 2);
        assert!(collection.files_complete);
        assert_eq!(collection.stop_reason, None);
    }

    #[test]
    fn aggregate_response_budget_stops_before_fetching_a_page_after_exact_full_page() {
        let mut requested_pages = Vec::new();
        let collection = collect_files_with_response_budget(10, |page, remaining| {
            requested_pages.push(page);
            assert_eq!(remaining, 10);
            Ok(FilePage {
                files: files(100),
                response_bytes: 10,
            })
        })
        .unwrap();

        assert_eq!(requested_pages, vec![1]);
        assert_eq!(collection.files.len(), 100);
        assert!(!collection.files_complete);
        assert_eq!(
            collection.stop_reason,
            Some(InputCollectionStopReason::ResponseByteLimitReached)
        );
    }

    #[test]
    fn aggregate_response_budget_rejects_oversized_next_page_and_keeps_prior_page() {
        let mut requested_pages = Vec::new();
        let collection = collect_files_with_response_budget(10, |page, remaining| {
            requested_pages.push(page);
            if page == 1 {
                assert_eq!(remaining, 10);
                Ok(FilePage {
                    files: files(100),
                    response_bytes: 6,
                })
            } else {
                assert_eq!(remaining, 4);
                Err(FilePageFetchError::ResponseByteLimitReached)
            }
        })
        .unwrap();

        assert_eq!(requested_pages, vec![1, 2]);
        assert_eq!(collection.files.len(), 100);
        assert!(!collection.files_complete);
        assert_eq!(
            collection.stop_reason,
            Some(InputCollectionStopReason::ResponseByteLimitReached)
        );
    }

    #[test]
    fn aggregate_response_budget_defensively_rejects_overreported_page_bytes() {
        let collection = collect_files_with_response_budget(10, |page, _remaining| {
            assert_eq!(page, 1);
            Ok(FilePage {
                files: files(2),
                response_bytes: 11,
            })
        })
        .unwrap();

        assert!(collection.files.is_empty());
        assert!(!collection.files_complete);
        assert_eq!(
            collection.stop_reason,
            Some(InputCollectionStopReason::ResponseByteLimitReached)
        );
    }

    #[test]
    fn aggregate_response_budget_preserves_request_errors_as_fail_closed_errors() {
        let result = collect_files_with_response_budget(10, |page, _remaining| {
            if page == 1 {
                Ok(FilePage {
                    files: files(100),
                    response_bytes: 5,
                })
            } else {
                Err(FilePageFetchError::Request(
                    "simulated later-page HTTP failure".to_owned(),
                ))
            }
        });

        assert_eq!(
            result.unwrap_err(),
            "simulated later-page HTTP failure".to_owned()
        );
    }

    #[test]
    fn oversized_api_page_is_stopped_at_the_file_count_limit() {
        let collection = collect_files(|page| {
            assert_eq!(page, 1);
            Ok(files(MAX_FILES + 1))
        })
        .unwrap();

        assert_eq!(collection.files.len(), MAX_FILES);
        assert!(!collection.files_complete);
        assert_eq!(
            collection.stop_reason,
            Some(InputCollectionStopReason::FileCountLimitReached)
        );
    }

    #[test]
    fn trusted_policy_mode_never_falls_back_to_legacy_environment_token() {
        let legacy = Some(Zeroizing::new("operator-token".to_owned()));
        let result = select_auth_token(None, legacy, true);
        assert!(result.is_err());
        assert!(result.unwrap_err().contains("GDN-POLICY-AUTH-001"));
    }

    #[test]
    fn ordinary_review_mode_retains_legacy_token_fallback() {
        let legacy = Some(Zeroizing::new("operator-token".to_owned()));
        let selected = select_auth_token(None, legacy, false).unwrap().unwrap();
        assert_eq!(selected.as_str(), "operator-token");
    }

    #[test]
    fn trusted_policy_mode_accepts_app_token_without_legacy_fallback() {
        let app = Some(Zeroizing::new("app-installation-token".to_owned()));
        let selected = select_auth_token(app, None, true).unwrap().unwrap();
        assert_eq!(selected.as_str(), "app-installation-token");
    }

    #[test]
    fn missing_patch_is_retained_but_cannot_make_review_complete() {
        let collection = collect_files(|_| Ok(vec![file(0, None)])).unwrap();

        assert_eq!(collection.files.len(), 1);
        assert!(collection.files[0].patch.is_none());
        assert!(collection.files_complete);
        let snapshot = PullRequestSnapshot {
            title: "test".to_owned(),
            html_url: "https://example.invalid/pull/1".to_owned(),
            state: "open".to_owned(),
            draft: false,
            base_sha: "a".repeat(40),
            head_sha: "b".repeat(40),
            files: collection.files,
            files_complete: collection.files_complete,
            collection_stop_reason: collection.stop_reason,
        };
        assert!(!review(&snapshot).input_complete);
    }

    #[test]
    fn exact_patch_budget_is_accepted() {
        let collection = collect_files(|_| {
            Ok(vec![file(
                0,
                Some("x".repeat(syntra_guardian::review::MAX_PATCH_BYTES)),
            )])
        })
        .unwrap();

        assert_eq!(collection.files.len(), 1);
        assert!(collection.files_complete);
        assert_eq!(collection.stop_reason, None);
    }

    #[test]
    fn first_patch_over_budget_is_not_retained() {
        let collection = collect_files(|_| {
            Ok(vec![file(
                0,
                Some("x".repeat(syntra_guardian::review::MAX_PATCH_BYTES + 1)),
            )])
        })
        .unwrap();

        assert!(collection.files.is_empty());
        assert!(!collection.files_complete);
        assert_eq!(
            collection.stop_reason,
            Some(InputCollectionStopReason::PatchByteLimitReached)
        );
    }

    #[test]
    fn patch_over_budget_after_accepted_file_preserves_only_accepted_file() {
        let collection = collect_files(|_| {
            Ok(vec![
                file(
                    0,
                    Some("x".repeat(syntra_guardian::review::MAX_PATCH_BYTES)),
                ),
                file(1, Some("y".to_owned())),
            ])
        })
        .unwrap();

        assert_eq!(collection.files.len(), 1);
        assert_eq!(collection.files[0].filename, "src/file_0.rs");
        assert!(!collection.files_complete);
        assert_eq!(
            collection.stop_reason,
            Some(InputCollectionStopReason::PatchByteLimitReached)
        );
    }

    #[test]
    fn page_fetch_error_is_propagated_without_partial_success() {
        let mut requested_pages = Vec::new();
        let result = collect_files(|page| {
            requested_pages.push(page);
            if page == 1 {
                Ok(files(100))
            } else {
                Err("simulated API page failure".to_owned())
            }
        });

        assert_eq!(requested_pages, vec![1, 2]);
        assert_eq!(result.unwrap_err(), "simulated API page failure".to_owned());
    }
}

#[cfg(test)]
mod http_tests {
    use super::*;
    use std::{
        io::{Read, Write},
        net::TcpListener,
        thread::{self, JoinHandle},
    };

    fn mock_response(
        status: &str,
        extra_headers: &[(&str, &str)],
        body: &[u8],
    ) -> (String, JoinHandle<String>) {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let address = listener.local_addr().unwrap();
        let body = body.to_vec();
        let status = status.to_owned();
        let headers = extra_headers
            .iter()
            .map(|(name, value)| format!("{name}: {value}\r\n"))
            .collect::<String>();

        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();

            let mut request = Vec::new();
            let mut chunk = [0_u8; 1024];
            loop {
                let count = stream.read(&mut chunk).unwrap();
                if count == 0 {
                    break;
                }
                request.extend_from_slice(&chunk[..count]);
                if request.windows(4).any(|window| window == b"\r\n\r\n") {
                    break;
                }
            }

            let request = String::from_utf8_lossy(&request).into_owned();
            let response_headers = format!(
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n{headers}\r\n",
                body.len()
            );
            stream.write_all(response_headers.as_bytes()).unwrap();
            stream.write_all(&body).unwrap();
            request
        });

        (format!("http://{address}/test"), server)
    }

    #[derive(Debug, Deserialize)]
    struct TestPayload {
        value: u8,
    }

    #[test]
    fn get_json_parses_response_and_sends_expected_github_headers() {
        let (url, server) = mock_response(
            "200 OK",
            &[("Content-Type", "application/json")],
            br#"{"value":7}"#,
        );

        let payload: TestPayload = get_json(&url, Some("local-test-token")).unwrap();
        assert_eq!(payload.value, 7);

        let request = server.join().unwrap().to_ascii_lowercase();
        assert!(request.contains(concat!(
            "user-agent: syntra-guardian/",
            env!("CARGO_PKG_VERSION"),
            " (read-only pr reviewer)"
        )));
        assert!(request.contains("accept: application/vnd.github+json"));
        assert!(request.contains("x-github-api-version: 2022-11-28"));
        assert!(request.contains("authorization: bearer local-test-token"));
    }

    #[derive(Debug, Deserialize)]
    struct HashAlgorithmPayload {
        hash_algorithm: String,
    }

    #[test]
    fn hash_algorithm_lookup_uses_the_documented_api_version() {
        let (url, server) = mock_response(
            "200 OK",
            &[("Content-Type", "application/json")],
            br#"{"hash_algorithm":"sha256"}"#,
        );
        let payload: HashAlgorithmPayload = get_json_with_limit_and_version(
            &url,
            None,
            MAX_HASH_ALGORITHM_RESPONSE_BYTES,
            HASH_ALGORITHM_API_VERSION,
        )
        .unwrap();
        assert_eq!(payload.hash_algorithm, "sha256");
        let request = server.join().unwrap().to_ascii_lowercase();
        assert!(request.contains("x-github-api-version: 2026-03-10"));
    }

    #[test]
    fn get_json_reports_http_status_without_echoing_response_body() {
        for (status, expected) in [
            ("401 Unauthorized", "HTTP 401"),
            ("403 Forbidden", "HTTP 403"),
            ("404 Not Found", "HTTP 404"),
            ("429 Too Many Requests", "HTTP 429"),
            ("500 Internal Server Error", "HTTP 500"),
        ] {
            let (url, server) = mock_response(
                status,
                &[("Content-Type", "application/json")],
                br#"{"message":"private diagnostic body"}"#,
            );

            let result: Result<TestPayload, String> = get_json(&url, None);
            let error = result.unwrap_err();
            assert!(error.contains(expected), "{error}");
            assert!(!error.contains("private diagnostic body"));
            server.join().unwrap();
        }
    }

    #[test]
    fn get_json_rejects_malformed_json() {
        let (url, server) = mock_response(
            "200 OK",
            &[("Content-Type", "application/json")],
            b"{not-json",
        );

        let result: Result<TestPayload, String> = get_json(&url, None);
        assert!(
            result
                .unwrap_err()
                .contains("could not parse GitHub response")
        );
        server.join().unwrap();
    }

    #[test]
    fn get_json_rejects_response_larger_than_configured_bound() {
        let oversized_body = vec![b'x'; MAX_RESPONSE_BYTES as usize + 1];
        let (url, server) = mock_response("200 OK", &[], &oversized_body);

        let result: Result<TestPayload, String> = get_json(&url, None);
        assert!(
            result
                .unwrap_err()
                .contains("GitHub response exceeded the 4 MiB limit")
        );
        server.join().unwrap();
    }

    #[test]
    fn get_json_does_not_follow_redirects() {
        let (url, server) = mock_response(
            "302 Found",
            &[("Location", "http://127.0.0.1:1/redirect-target")],
            br#"{"value":7}"#,
        );

        let result: Result<TestPayload, String> = get_json(&url, None);
        assert!(result.unwrap_err().contains("HTTP 302"));
        let request = server.join().unwrap();
        assert!(request.starts_with("GET /test HTTP/1.1"));
    }

    fn mock_response_sequence(
        responses: Vec<(&'static str, Vec<u8>)>,
    ) -> (String, JoinHandle<Vec<String>>) {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let address = listener.local_addr().unwrap();

        let server = thread::spawn(move || {
            let mut requests = Vec::new();
            for (status, body) in responses {
                let (mut stream, _) = listener.accept().unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(2)))
                    .unwrap();

                let mut request = Vec::new();
                let mut chunk = [0_u8; 1024];
                loop {
                    let count = stream.read(&mut chunk).unwrap();
                    if count == 0 {
                        break;
                    }
                    request.extend_from_slice(&chunk[..count]);
                    if request.windows(4).any(|window| window == b"\r\n\r\n") {
                        break;
                    }
                }

                requests.push(String::from_utf8_lossy(&request).into_owned());
                let response_headers = format!(
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\nContent-Type: application/json\r\n\r\n",
                    body.len()
                );
                stream.write_all(response_headers.as_bytes()).unwrap();
                stream.write_all(&body).unwrap();
            }
            requests
        });

        (format!("http://{address}"), server)
    }

    fn api_file(index: usize, patch: Option<String>) -> serde_json::Value {
        serde_json::json!({
            "filename": format!("src/file_{index}.rs"),
            "status": "modified",
            "additions": 1,
            "deletions": 0,
            "patch": patch
        })
    }

    fn json_page(files: Vec<serde_json::Value>) -> Vec<u8> {
        serde_json::to_vec(&files).unwrap()
    }

    #[test]
    fn http_collection_fetches_a_full_page_and_then_the_final_page() {
        let first_page = (0..100)
            .map(|index| api_file(index, Some("+first-page".to_owned())))
            .collect();
        let second_page = (100..102)
            .map(|index| api_file(index, Some("+second-page".to_owned())))
            .collect();
        let (origin, server) = mock_response_sequence(vec![
            ("200 OK", json_page(first_page)),
            ("200 OK", json_page(second_page)),
        ]);

        let collection = collect_files(|page| {
            let url =
                format!("{origin}/repos/example/project/pulls/1/files?per_page=100&page={page}");
            get_json(&url, None)
        })
        .unwrap();

        let requests = server.join().unwrap();
        assert_eq!(requests.len(), 2);
        assert!(
            requests[0].starts_with(
                "GET /repos/example/project/pulls/1/files?per_page=100&page=1 HTTP/1.1"
            )
        );
        assert!(
            requests[1].starts_with(
                "GET /repos/example/project/pulls/1/files?per_page=100&page=2 HTTP/1.1"
            )
        );
        assert_eq!(collection.files.len(), 102);
        assert!(collection.files_complete);
        assert_eq!(collection.stop_reason, None);
    }

    #[test]
    fn http_collection_enforces_aggregate_response_body_budget_across_pages() {
        let first_page = (0..100)
            .map(|index| api_file(index, Some("+first-page".to_owned())))
            .collect();
        let second_page = vec![api_file(100, Some("+second-page".to_owned()))];
        let first_body = json_page(first_page);
        let second_body = json_page(second_page);
        let aggregate_limit = first_body.len() as u64 + 5;
        let (origin, server) = mock_response_sequence(vec![
            ("200 OK", first_body.clone()),
            ("200 OK", second_body),
        ]);

        let collection =
            collect_files_with_response_budget(aggregate_limit, |page, remaining_bytes| {
                let url = format!(
                    "{origin}/repos/example/project/pulls/1/files?per_page=100&page={page}"
                );
                let response_limit = remaining_bytes.min(MAX_RESPONSE_BYTES);
                match get_json_with_timeouts_and_size::<Vec<FileResponse>>(
                    &url,
                    None,
                    response_limit,
                    DEFAULT_GITHUB_API_VERSION,
                    Duration::from_secs(10),
                    GITHUB_REQUEST_DEADLINE,
                ) {
                    Ok((files, response_bytes)) => Ok(FilePage {
                        files,
                        response_bytes,
                    }),
                    Err(JsonFetchError::ResponseTooLarge)
                        if remaining_bytes <= MAX_RESPONSE_BYTES =>
                    {
                        Err(FilePageFetchError::ResponseByteLimitReached)
                    }
                    Err(error) => Err(FilePageFetchError::Request(
                        error.into_message(&url, response_limit),
                    )),
                }
            })
            .unwrap();

        let requests = server.join().unwrap();
        assert_eq!(requests.len(), 2);
        assert_eq!(collection.files.len(), 100);
        assert!(!collection.files_complete);
        assert_eq!(
            collection.stop_reason,
            Some(InputCollectionStopReason::ResponseByteLimitReached)
        );
        assert!(
            requests[1].starts_with(
                "GET /repos/example/project/pulls/1/files?per_page=100&page=2 HTTP/1.1"
            )
        );
        assert_eq!(first_body.len() as u64 + 5, aggregate_limit);
    }

    #[test]
    fn http_collection_enforces_patch_budget_and_keeps_only_accepted_files() {
        let exact_limit_patch = "x".repeat(syntra_guardian::review::MAX_PATCH_BYTES);
        let body = json_page(vec![
            api_file(0, Some(exact_limit_patch)),
            api_file(1, Some("one-byte-over".to_owned())),
        ]);
        let (origin, server) = mock_response_sequence(vec![("200 OK", body)]);

        let collection = collect_files(|page| {
            let url =
                format!("{origin}/repos/example/project/pulls/1/files?per_page=100&page={page}");
            get_json(&url, None)
        })
        .unwrap();

        let requests = server.join().unwrap();
        assert_eq!(requests.len(), 1);
        assert_eq!(collection.files.len(), 1);
        assert_eq!(
            collection.files[0].patch.as_ref().unwrap().len(),
            syntra_guardian::review::MAX_PATCH_BYTES
        );
        assert!(!collection.files_complete);
        assert_eq!(
            collection.stop_reason,
            Some(InputCollectionStopReason::PatchByteLimitReached)
        );
    }

    #[test]
    fn http_collection_does_not_return_partial_success_after_later_page_error() {
        let first_page = (0..100)
            .map(|index| api_file(index, Some("+available".to_owned())))
            .collect();
        let (origin, server) = mock_response_sequence(vec![
            ("200 OK", json_page(first_page)),
            (
                "500 Internal Server Error",
                br#"{"message":"private upstream diagnostic"}"#.to_vec(),
            ),
        ]);

        let result = collect_files(|page| {
            let url =
                format!("{origin}/repos/example/project/pulls/1/files?per_page=100&page={page}");
            get_json(&url, None)
        });

        let requests = server.join().unwrap();
        assert_eq!(requests.len(), 2);
        let error = result.unwrap_err();
        assert!(error.contains("HTTP 500"), "{error}");
        assert!(!error.contains("private upstream diagnostic"));
    }
    #[test]
    fn get_json_with_limit_enforces_resource_specific_bound() {
        let oversized_body = vec![b'x'; 1025];
        let (url, server) = mock_response("200 OK", &[], &oversized_body);
        let result: Result<TestPayload, String> = get_json_with_limit(&url, None, 1024);
        assert!(result.unwrap_err().contains("resource-specific byte limit"));
        server.join().unwrap();
    }
    #[test]
    fn get_json_enforces_total_request_deadline_against_slow_drip_responses() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let address = listener.local_addr().unwrap();
        let server = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0_u8; 1024];
            let _ = stream.read(&mut request);
            stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: close\r\n\r\n")
                .unwrap();
            let _ = stream.write_all(b"a");
            thread::sleep(Duration::from_millis(100));
            let _ = stream.write_all(b"b");
            thread::sleep(Duration::from_millis(100));
            let _ = stream.write_all(b"cd");
        });
        let url = format!("http://{address}/slow-drip");
        let started = std::time::Instant::now();
        let result: Result<serde_json::Value, String> = get_json_with_timeouts(
            &url,
            None,
            1024,
            DEFAULT_GITHUB_API_VERSION,
            Duration::from_secs(1),
            Duration::from_millis(150),
        );
        let elapsed = started.elapsed();
        assert!(
            result
                .unwrap_err()
                .contains("could not read GitHub response")
        );
        assert!(elapsed < Duration::from_millis(300), "{elapsed:?}");
        server.join().unwrap();
    }
}

#[cfg(test)]
mod cli_tests {
    use super::*;

    #[test]
    fn top_level_failure_message_is_fixed_and_non_sensitive() {
        assert_eq!(
            TOP_LEVEL_FAILURE_MESSAGE,
            "guardian: operation failed; details withheld to protect sensitive information"
        );
    }

    fn args(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_owned()).collect()
    }

    #[test]
    fn trusted_input_diagnostic_classifies_safe_failure_details_without_echoing_input() {
        let cases = [
            (
                "GitHub API returned HTTP 403 for https://api.github.com/repos/private/repo/pulls/1/files?page=1",
                "github_http_status=403",
            ),
            (
                "GitHub API transport error: connection failed; credential=do-not-disclose",
                "github_transport_failure",
            ),
            (
                "could not read GitHub response: private transport detail",
                "github_response_read_failure",
            ),
            (
                "could not parse GitHub response from https://api.github.com/private/repo: secret parser detail",
                "github_response_invalid_json",
            ),
            (
                "GitHub response exceeded the 4 MiB limit: https://api.github.com/private/repo",
                "github_response_too_large",
            ),
            (
                "unexpected response included credential=do-not-disclose",
                "github_file_collection_failed",
            ),
        ];

        for (error, expected_detail) in cases {
            let diagnostic = trusted_input_failure_message(error);
            assert_eq!(
                diagnostic,
                format!(
                    "GDN-POLICY-INPUT-001: pull request file input could not be collected completely [{expected_detail}]"
                )
            );
            assert!(!diagnostic.contains("private/repo"));
            assert!(!diagnostic.contains("do-not-disclose"));
            assert!(!diagnostic.contains("secret"));
            assert!(!diagnostic.contains("private transport detail"));
        }
    }

    #[test]
    fn trusted_input_diagnostic_rejects_malformed_http_status_details() {
        for error in [
            "GitHub API returned HTTP 999 for https://api.github.com/repos/a/b",
            "GitHub API returned HTTP 4xx for https://api.github.com/repos/a/b",
            "GitHub API returned HTTP 403",
        ] {
            assert_eq!(
                trusted_input_failure_message(error),
                "GDN-POLICY-INPUT-001: pull request file input could not be collected completely [github_file_collection_failed]"
            );
        }
    }

    #[test]
    fn trusted_auth_diagnostic_exposes_only_allowlisted_failure_details() {
        assert_eq!(
            trusted_auth_failure_message(
                "GitHub rejected the App installation-token request (HTTP 401)"
            ),
            "GDN-POLICY-AUTH-002: GitHub authentication could not be established [github_http_status=401]"
        );
        assert_eq!(
            trusted_auth_failure_message(
                "GitHub rejected the App installation-token request (HTTP 422) [github_validation_field_repositories]"
            ),
            "GDN-POLICY-AUTH-002: GitHub authentication could not be established [github_http_status=422;github_validation_field_repositories]"
        );
        assert_eq!(
            trusted_auth_failure_message(
                "GitHub rejected the App installation-token request (HTTP 422) [github_validation_field_permissions]"
            ),
            "GDN-POLICY-AUTH-002: GitHub authentication could not be established [github_http_status=422;github_validation_field_permissions]"
        );
        assert_eq!(
            trusted_auth_failure_message(
                "GitHub rejected the App installation-token request (HTTP 422) [github_validation_code_custom]"
            ),
            "GDN-POLICY-AUTH-002: GitHub authentication could not be established [github_http_status=422;github_validation_code_custom]"
        );
        assert_eq!(
            trusted_auth_failure_message(
                "GitHub rejected the App installation-token request (HTTP 422) [github_validation_details_missing]"
            ),
            "GDN-POLICY-AUTH-002: GitHub authentication could not be established [github_http_status=422;github_validation_details_missing]"
        );
        assert_eq!(
            trusted_auth_failure_message("GitHub App private key is not a valid RSA PEM key"),
            "GDN-POLICY-AUTH-002: GitHub authentication could not be established [private_key_format_invalid]"
        );
        assert_eq!(
            trusted_auth_failure_message(
                "GitHub installation token contains permissions outside the required read-only allowlist"
            ),
            "GDN-POLICY-AUTH-002: GitHub authentication could not be established [installation_token_permissions_rejected]"
        );
        assert_eq!(
            trusted_auth_failure_message("GitHub installation token is missing contents: read"),
            "GDN-POLICY-AUTH-002: GitHub authentication could not be established [installation_token_permissions_rejected]"
        );

        let unexpected =
            trusted_auth_failure_message("unexpected response included credential=do-not-disclose");
        assert_eq!(
            unexpected,
            "GDN-POLICY-AUTH-002: GitHub authentication could not be established [unclassified_authentication_failure]"
        );
        assert!(!unexpected.contains("do-not-disclose"));
    }

    #[test]
    fn trusted_auth_diagnostic_classifies_repository_installation_preflight_failures() {
        for (error, expected) in [
            (
                "GitHub App is not installed on the requested repository",
                "app_repository_installation_missing",
            ),
            (
                "configured GitHub App installation ID does not match the repository installation",
                "app_installation_id_mismatch",
            ),
            (
                "GitHub App installation is suspended",
                "app_installation_suspended",
            ),
            (
                "GitHub App installation does not grant pull_requests: read",
                "app_installation_permissions_insufficient",
            ),
        ] {
            assert_eq!(
                trusted_auth_failure_message(error),
                format!(
                    "GDN-POLICY-AUTH-002: GitHub authentication could not be established [{expected}]"
                )
            );
        }
    }

    #[test]
    fn trusted_auth_diagnostic_rejects_unrecognized_error_categories() {
        let diagnostic = trusted_auth_failure_message(
            "GitHub rejected the App installation-token request (HTTP 422) [credential=do-not-disclose]",
        );
        assert_eq!(
            diagnostic,
            "GDN-POLICY-AUTH-002: GitHub authentication could not be established [unclassified_authentication_failure]"
        );
        assert!(!diagnostic.contains("do-not-disclose"));
    }

    #[test]
    fn trusted_auth_diagnostic_rejects_malformed_http_status_details() {
        let diagnostic = trusted_auth_failure_message(
            "GitHub rejected the App installation-token request (HTTP 999)",
        );
        assert_eq!(
            diagnostic,
            "GDN-POLICY-AUTH-002: GitHub authentication could not be established [unclassified_authentication_failure]"
        );
    }

    #[test]
    fn top_level_help_is_recognized_without_network_access() {
        assert!(is_help_request(&args(&["guardian", "--help"])));
        assert!(is_help_request(&args(&["guardian", "-h"])));
    }

    #[test]
    fn review_help_is_recognized_without_network_access() {
        assert!(is_help_request(&args(&["guardian", "review", "--help"])));
        assert!(is_help_request(&args(&["guardian", "review", "-h"])));
        assert!(!is_help_request(&args(&[
            "guardian",
            "review",
            "owner/repo",
            "7"
        ])));
        assert!(CLI_USAGE.starts_with("usage: guardian review OWNER/REPOSITORY"));
    }

    #[test]
    fn legacy_invocation_preserves_schema_v1_default() {
        let parsed = parse_cli_args(&args(&["guardian", "review", "owner/repo", "7"])).unwrap();
        assert_eq!(parsed.report_format, ReportFormat::V1);
        assert!(parsed.trust_config_path.is_none());
    }

    #[test]
    fn trusted_policy_requires_explicit_schema_v2() {
        let parsed = parse_cli_args(&args(&[
            "guardian",
            "review",
            "owner/repo",
            "7",
            "--trust-config",
            "/etc/guardian/trust.toml",
            "--report-format",
            "v2",
        ]))
        .unwrap();
        assert_eq!(parsed.report_format, ReportFormat::V2);
        assert_eq!(
            parsed.trust_config_path,
            Some(PathBuf::from("/etc/guardian/trust.toml"))
        );
    }

    #[test]
    fn trust_config_without_explicit_v2_is_rejected() {
        let error = parse_cli_args(&args(&[
            "guardian",
            "review",
            "owner/repo",
            "7",
            "--trust-config",
            "/etc/guardian/trust.toml",
        ]))
        .unwrap_err();
        assert!(error.contains("requires explicit --report-format v2"));
    }

    #[test]
    fn schema_v2_without_target_policy_is_an_explicit_opt_in() {
        let parsed = parse_cli_args(&args(&[
            "guardian",
            "review",
            "owner/repo",
            "7",
            "--report-format",
            "v2",
        ]))
        .unwrap();
        assert_eq!(parsed.report_format, ReportFormat::V2);
        assert!(parsed.trust_config_path.is_none());
    }

    #[test]
    fn duplicate_and_unknown_options_are_rejected() {
        let duplicate = parse_cli_args(&args(&[
            "guardian",
            "review",
            "owner/repo",
            "7",
            "--report-format",
            "v2",
            "--report-format",
            "v2",
        ]));
        assert!(duplicate.is_err());

        let unknown = parse_cli_args(&args(&[
            "guardian",
            "review",
            "owner/repo",
            "7",
            "--allow-fallback",
        ]));
        assert!(unknown.is_err());
    }

    #[test]
    fn policy_object_response_limits_are_resource_specific() {
        assert_eq!(
            policy_response_limit("https://api.github.com/repos/a/b/git/commits/abc").unwrap(),
            MAX_POLICY_COMMIT_RESPONSE_BYTES
        );
        assert_eq!(
            policy_response_limit("https://api.github.com/repos/a/b/git/trees/abc").unwrap(),
            MAX_POLICY_TREE_RESPONSE_BYTES
        );
        assert_eq!(
            policy_response_limit("https://api.github.com/repos/a/b/git/blobs/abc").unwrap(),
            MAX_POLICY_BLOB_RESPONSE_BYTES
        );
        assert!(policy_response_limit("https://api.github.com/repos/a/b/pulls/1").is_err());
    }

    #[test]
    fn github_api_url_validation_allows_only_bounded_pr_file_pagination_queries() {
        for valid in [
            "repos/example/project/pulls/1/files?per_page=100&page=1",
            "repos/example/project/pulls/42/files?per_page=100&page=10",
            "repos/example/project/git/commits/abc123",
        ] {
            assert_eq!(validate_github_api_path_and_query(valid), Ok(()), "{valid}");
        }

        for invalid in [
            "repos/example/project/pulls/1/files?per_page=99&page=1",
            "repos/example/project/pulls/1/files?per_page=100&page=0",
            "repos/example/project/pulls/1/files?per_page=100&page=11",
            "repos/example/project/pulls/1/files?per_page=100&page=01",
            "repos/example/project/pulls/1/files?page=1&per_page=100",
            "repos/example/project/pulls/1/files?per_page=100&page=1&page=2",
            "repos/example/project/pulls/1?per_page=100&page=1",
            "repos/example/project/issues/1/files?per_page=100&page=1",
            "repos/../project/pulls/1/files?per_page=100&page=1",
            "repos/example/project/pulls/0/files?per_page=100&page=1",
            "repos/example/project/pulls/01/files?per_page=100&page=1",
            "repos/example/project/pulls/1/files?redirect=1",
        ] {
            assert!(
                validate_github_api_path_and_query(invalid).is_err(),
                "unexpectedly accepted {invalid}"
            );
        }
    }

    #[test]
    fn policy_transport_rejects_non_github_and_non_https_origins_before_network() {
        let http: Result<serde_json::Value, String> =
            get_github_json_with_limit("http://api.github.com/repos/a/b", None, 1024);
        let other_host: Result<serde_json::Value, String> =
            get_github_json_with_limit("https://example.com/repos/a/b", None, 1024);
        let query: Result<serde_json::Value, String> =
            get_github_json_with_limit("https://api.github.com/repos/a/b?redirect=1", None, 1024);
        assert!(http.unwrap_err().contains("exact HTTPS API origin"));
        assert!(other_host.unwrap_err().contains("exact HTTPS API origin"));
        assert!(query.unwrap_err().contains("malformed"));
    }
    #[test]
    fn pull_request_metadata_captures_canonical_identity_and_base_ref() {
        let payload = serde_json::json!({
            "title": "fixture",
            "html_url": "https://github.com/example/project/pull/7",
            "state": "open",
            "draft": false,
            "base": {
                "ref": "main",
                "sha": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
                "repo": {
                    "id": 123,
                    "full_name": "example/project"
                }
            },
            "head": {
                "ref": "feature",
                "sha": "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
            }
        });
        let metadata: PullRequestResponse = serde_json::from_value(payload).unwrap();
        assert_eq!(metadata.base.reference, "main");
        let base_repository = metadata.base.repository.as_ref().unwrap();
        assert_eq!(base_repository.id, 123);
        assert_eq!(base_repository.full_name, "example/project");
        assert_eq!(
            metadata.base.sha,
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
        );
    }
}
