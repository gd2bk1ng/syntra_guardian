//! Offline, deterministic resource benchmark for the production review pipeline.
//!
//! Run a release build and measure this process externally with /usr/bin/time -v.
//! Fixture construction is included in peak RSS, but excluded from timed review phases.

use std::env;
use std::hint::black_box;
use std::time::{Duration, Instant};

use serde_json::json;
use syntra_guardian::report_v2::{
    PolicyMetadata, PolicySourceKind, PullRequestMetadata, ReviewReportV2, RuleSetMetadata,
    RuleVersion, ToolMetadata,
};
use syntra_guardian::review::{ChangedFile, PullRequestSnapshot, review};

const MAX_FILES: usize = 1_000;
const MAX_PATCH_BYTES: usize = 2 * 1024 * 1024;

struct Config {
    files: usize,
    patch_bytes: usize,
    iterations: usize,
    finding_heavy: bool,
}

fn parse_config() -> Result<Config, String> {
    let mut files = 100;
    let mut patch_bytes = 256 * 1024;
    let mut iterations = 5;
    let mut finding_heavy = false;
    let mut args = env::args().skip(1);
    while let Some(argument) = args.next() {
        let value = |args: &mut std::iter::Skip<std::env::Args>, name: &str| {
            args.next()
                .ok_or_else(|| format!("missing value for {name}"))
        };
        match argument.as_str() {
            "--files" => {
                files = value(&mut args, "--files")?
                    .parse()
                    .map_err(|_| "invalid --files".to_owned())?
            }
            "--patch-bytes" => {
                patch_bytes = value(&mut args, "--patch-bytes")?
                    .parse()
                    .map_err(|_| "invalid --patch-bytes".to_owned())?
            }
            "--iterations" => {
                iterations = value(&mut args, "--iterations")?
                    .parse()
                    .map_err(|_| "invalid --iterations".to_owned())?
            }
            "--finding-heavy" => finding_heavy = true,
            "--help" | "-h" => {
                println!(
                    "guardian_resource_benchmark [--files N] [--patch-bytes N] [--iterations N] [--finding-heavy]"
                );
                std::process::exit(0);
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    if files == 0 || files > MAX_FILES {
        return Err(format!("--files must be in 1..={MAX_FILES}"));
    }
    if patch_bytes > MAX_PATCH_BYTES {
        return Err(format!("--patch-bytes must be <= {MAX_PATCH_BYTES}"));
    }
    if iterations == 0 || iterations > 100 {
        return Err("--iterations must be in 1..=100".to_owned());
    }
    Ok(Config {
        files,
        patch_bytes,
        iterations,
        finding_heavy,
    })
}

fn synthetic_snapshot(config: &Config) -> PullRequestSnapshot {
    let base_patch = config.patch_bytes / config.files;
    let remainder = config.patch_bytes % config.files;
    let files = (0..config.files)
        .map(|index| {
            let filename = if config.finding_heavy {
                match index % 4 {
                    0 => format!(".github/workflows/ci-{index}.yml"),
                    1 => format!("src/module_{index}.rs"),
                    2 => format!("tests/module_{index}.rs"),
                    _ if index == 3 => "Cargo.toml".to_owned(),
                    _ => format!("docs/fixture-{index}.md"),
                }
            } else {
                format!("docs/generated-{index}.md")
            };
            let target_bytes = base_patch + usize::from(index < remainder);
            let prefix = if config.finding_heavy && index % 4 == 0 {
                "permissions:\n  contents: write\n"
            } else if config.finding_heavy && index % 4 == 1 {
                "pub fn synthetic_api() {}\n"
            } else {
                "synthetic deterministic benchmark content\n"
            };
            let mut patch = String::with_capacity(target_bytes);
            patch.push_str("@@ -1 +1 @@\n");
            patch.push('+');
            patch.push_str(prefix);
            if patch.len() < target_bytes {
                patch.extend(std::iter::repeat_n('x', target_bytes - patch.len()));
            } else {
                patch.truncate(target_bytes);
            }
            ChangedFile {
                filename,
                status: "modified".to_owned(),
                additions: 1,
                deletions: 1,
                patch: Some(patch),
            }
        })
        .collect();

    PullRequestSnapshot {
        title: "Synthetic offline resource benchmark".to_owned(),
        html_url: "https://github.com/benchmark/synthetic/pull/1".to_owned(),
        state: "open".to_owned(),
        draft: false,
        base_sha: "a".repeat(40),
        head_sha: "b".repeat(40),
        files,
        files_complete: true,
        collection_stop_reason: None,
    }
}

fn rule_set() -> RuleSetMetadata {
    RuleSetMetadata {
        id: "guardian-deterministic".to_owned(),
        version: 1,
        rules: [
            ("GDN-META-001", 1),
            ("GDN-DIFF-001", 1),
            ("GDN-WORKFLOW-001", 3),
            ("GDN-DEPENDENCY-001", 2),
            ("GDN-TEST-001", 3),
            ("GDN-API-001", 3),
        ]
        .into_iter()
        .map(|(rule_id, version)| RuleVersion {
            rule_id: rule_id.to_owned(),
            version,
        })
        .collect(),
    }
}

fn schema_report(snapshot: &PullRequestSnapshot) -> ReviewReportV2 {
    ReviewReportV2::from_snapshot(
        snapshot,
        ToolMetadata {
            name: "syntra-guardian".to_owned(),
            package_version: env!("CARGO_PKG_VERSION").to_owned(),
            build_revision: option_env!("GIT_COMMIT").map(str::to_owned),
        },
        rule_set(),
        PullRequestMetadata {
            repository: "benchmark/synthetic".to_owned(),
            repository_id: None,
            base_ref: None,
            number: 1,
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
    .expect("synthetic snapshot must satisfy report identity contracts")
}

fn median(mut values: Vec<Duration>) -> Duration {
    values.sort_unstable();
    values[values.len() / 2]
}

fn main() {
    let config = parse_config().unwrap_or_else(|error| {
        eprintln!("error: {error}");
        std::process::exit(2);
    });
    let snapshot = synthetic_snapshot(&config);

    // Warm-up is intentionally separate from measured iterations.
    black_box(review(&snapshot));
    black_box(schema_report(&snapshot));

    let mut review_times = Vec::with_capacity(config.iterations);
    let mut report_times = Vec::with_capacity(config.iterations);
    let mut serialize_times = Vec::with_capacity(config.iterations);
    let mut report_bytes = 0usize;
    let mut finding_count = 0usize;
    let mut check_count = 0usize;
    for _ in 0..config.iterations {
        let start = Instant::now();
        let result = review(black_box(&snapshot));
        review_times.push(start.elapsed());
        finding_count = result.findings.len();
        check_count = result.checks.len();
        black_box(result);

        let start = Instant::now();
        let report = schema_report(black_box(&snapshot));
        report_times.push(start.elapsed());

        let start = Instant::now();
        let serialized = serde_json::to_vec(black_box(&report)).expect("report serializes");
        serialize_times.push(start.elapsed());
        report_bytes = serialized.len();
        black_box(serialized);
    }

    let output = json!({
        "benchmark": "syntra_guardian_resource_v1",
        "workload": {
            "files": config.files,
            "patch_bytes": config.patch_bytes,
            "finding_heavy": config.finding_heavy,
            "iterations": config.iterations,
            "input_complete": snapshot.files_complete
        },
        "results": {
            "review_median_us": median(review_times).as_micros(),
            "schema_v2_build_median_us": median(report_times).as_micros(),
            "json_serialize_median_us": median(serialize_times).as_micros(),
            "serialized_report_bytes": report_bytes,
            "finding_count": finding_count,
            "check_count": check_count
        },
        "limits": {
            "max_files": MAX_FILES,
            "max_patch_bytes": MAX_PATCH_BYTES,
            "measurements_are_synthetic": true,
            "peak_rss_must_be_measured_externally": true
        }
    });
    println!(
        "{}",
        serde_json::to_string_pretty(&output).expect("benchmark output serializes")
    );
}
