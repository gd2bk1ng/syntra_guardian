use std::{env, io::Read, process, time::Duration};

use serde::Deserialize;
use syntra_guardian::review::{
    ChangedFile, InputCollectionStopReason, MAX_PATCH_BYTES, PullRequestSnapshot, review,
};
use zeroize::Zeroizing;

mod github_app;

const MAX_PAGES: u32 = 10;
const MAX_RESPONSE_BYTES: u64 = 4 * 1024 * 1024;
const USER_AGENT: &str = "syntra-guardian/0.2 (read-only PR reviewer)";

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
struct GitRef {
    sha: String,
}

#[derive(Deserialize)]
struct FileResponse {
    filename: String,
    status: String,
    additions: u64,
    deletions: u64,
    patch: Option<String>,
}

fn main() {
    if let Err(error) = run() {
        eprintln!("guardian: {error}");
        process::exit(2);
    }
}

fn run() -> Result<(), String> {
    let args: Vec<String> = env::args().collect();
    if args.len() != 4 || args[1] != "review" {
        return Err(format!(
            "usage: {} review OWNER/REPOSITORY PULL_REQUEST_NUMBER",
            args.first().map(String::as_str).unwrap_or("guardian")
        ));
    }
    let repo = &args[2];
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
    let number: u64 = args[3]
        .parse()
        .map_err(|_| "pull request number must be a positive integer")?;
    if number == 0 {
        return Err("pull request number must be positive".to_owned());
    }

    let app_token = github_app::installation_token_for_repository(repo)?;
    // Move the environment-owned String directly into Zeroizing. Reject
    // surrounding whitespace instead of creating a trimmed credential copy.
    let auth_token = app_token.or_else(|| {
        env::var("GITHUB_TOKEN")
            .ok()
            .map(Zeroizing::new)
            .filter(|token| !token.trim().is_empty() && token.trim() == token.as_str())
    });
    let auth_token_ref = auth_token.as_ref().map(|token| token.as_str());

    let base_url = format!("https://api.github.com/repos/{repo}/pulls/{number}");
    let pr: PullRequestResponse = get_json(&base_url, auth_token_ref)?;
    if pr.state != "open" {
        eprintln!("notice: pull request state is {}", pr.state);
    }

    let mut files = Vec::new();
    let mut files_complete = false;
    let mut patch_bytes = 0usize;
    let mut collection_stop_reason = None;
    'pages: for page in 1..=MAX_PAGES {
        let url = format!("{base_url}/files?per_page=100&page={page}");
        let batch: Vec<FileResponse> = get_json(&url, auth_token_ref)?;
        let count = batch.len();
        for file in batch {
            if let Some(patch) = &file.patch {
                let next_patch_bytes = patch_bytes
                    .checked_add(patch.len())
                    .ok_or("patch size counter overflowed")?;
                if next_patch_bytes > MAX_PATCH_BYTES {
                    eprintln!("notice: stopping at the configured 2 MiB combined patch limit");
                    collection_stop_reason =
                        Some(InputCollectionStopReason::PatchByteLimitReached);
                    break 'pages;
                }
                patch_bytes = next_patch_bytes;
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

    if !files_complete && collection_stop_reason.is_none() {
        collection_stop_reason = Some(InputCollectionStopReason::PageLimitReached);
    }

    let snapshot = PullRequestSnapshot {
        title: pr.title,
        html_url: pr.html_url,
        state: pr.state,
        draft: pr.draft,
        base_sha: pr.base.sha,
        head_sha: pr.head.sha,
        files,
        files_complete,
        collection_stop_reason,
    };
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
    Ok(())
}

fn get_json<T: for<'de> Deserialize<'de>>(
    url: &str,
    auth_token: Option<&str>,
) -> Result<T, String> {
    let agent = ureq::AgentBuilder::new()
        .redirects(0)
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(20))
        .timeout_write(Duration::from_secs(10))
        .build();
    let mut request = agent
        .get(url)
        .set("User-Agent", USER_AGENT)
        .set("Accept", "application/vnd.github+json")
        .set("X-GitHub-Api-Version", "2022-11-28");
    if let Some(token) = auth_token {
        // Keep the application-owned authorization-header buffer short-lived.
        let authorization = Zeroizing::new(format!("Bearer {token}"));
        request = request.set("Authorization", authorization.as_str());
    }
    let response = request.call().map_err(|error| match error {
        ureq::Error::Status(code, _) => format!("GitHub API returned HTTP {code} for {url}"),
        ureq::Error::Transport(error) => format!("GitHub API transport error: {error}"),
    })?;
    let mut body = String::new();
    response
        .into_reader()
        .take(MAX_RESPONSE_BYTES + 1)
        .read_to_string(&mut body)
        .map_err(|error| format!("could not read GitHub response: {error}"))?;
    if body.len() as u64 > MAX_RESPONSE_BYTES {
        return Err(format!("GitHub response exceeded the 4 MiB limit: {url}"));
    }
    serde_json::from_str(&body)
        .map_err(|error| format!("could not parse GitHub response from {url}: {error}"))
}
