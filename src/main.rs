use std::{env, process};

use serde::Deserialize;
use syntra_guardian::review::{review, ChangedFile, PullRequestSnapshot};

const MAX_PAGES: u32 = 10;
const USER_AGENT: &str = "syntra-guardian/0.1 (read-only PR reviewer)";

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
    if repo.split('/').count() != 2 || repo.chars().any(char::is_whitespace) {
        return Err("repository must be in OWNER/REPOSITORY form".to_owned());
    }
    let number: u64 = args[3].parse().map_err(|_| "pull request number must be a positive integer")?;
    if number == 0 {
        return Err("pull request number must be positive".to_owned());
    }

    let base_url = format!("https://api.github.com/repos/{repo}/pulls/{number}");
    let pr: PullRequestResponse = get_json(&base_url)?;
    if pr.state != "open" {
        eprintln!("notice: pull request state is {}", pr.state);
    }
    let mut files = Vec::new();
    let mut files_complete = false;
    for page in 1..=MAX_PAGES {
        let url = format!("{base_url}/files?per_page=100&page={page}");
        let batch: Vec<FileResponse> = get_json(&url)?;
        let count = batch.len();
        files.extend(batch.into_iter().map(|file| ChangedFile {
            filename: file.filename,
            status: file.status,
            additions: file.additions,
            deletions: file.deletions,
            patch: file.patch,
        }));
        if count < 100 {
            files_complete = true;
            break;
        }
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
    };
    let report = review(&snapshot);
    println!("{}", serde_json::to_string_pretty(&report).map_err(|error| error.to_string())?);
    if !report.complete {
        eprintln!("notice: review is incomplete; inspect limitations before relying on findings");
    }
    Ok(())
}

fn get_json<T: for<'de> Deserialize<'de>>(url: &str) -> Result<T, String> {
    let mut request = ureq::get(url)
        .set("User-Agent", USER_AGENT)
        .set("Accept", "application/vnd.github+json")
        .set("X-GitHub-Api-Version", "2022-11-28");
    if let Ok(token) = env::var("GITHUB_TOKEN") {
        if !token.trim().is_empty() {
            request = request.set("Authorization", &format!("Bearer {}", token.trim()));
        }
    }
    let response = request.call().map_err(|error| match error {
        ureq::Error::Status(code, _) => format!("GitHub API returned HTTP {code} for {url}"),
        ureq::Error::Transport(error) => format!("GitHub API transport error: {error}"),
    })?;
    let body = response.into_string().map_err(|error| format!("could not read GitHub response: {error}"))?;
    serde_json::from_str(&body).map_err(|error| format!("could not parse GitHub response from {url}: {error}"))
}
