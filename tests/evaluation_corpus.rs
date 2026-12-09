use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

use syntra_guardian::report_v2::{
    PolicyMetadata, PolicySourceKind, PullRequestMetadata, REPORT_SCHEMA_VERSION, ReviewReportV2,
    RuleSetMetadata, RuleVersion, ToolMetadata,
};
use syntra_guardian::review::{
    ChangedFile, InputCollectionStopReason, PullRequestSnapshot, review,
};

#[derive(Debug, Deserialize)]
struct Corpus {
    corpus_version: u32,
    fixtures: Vec<Fixture>,
}

#[derive(Debug, Deserialize)]
struct Fixture {
    id: String,
    scenario: String,
    #[serde(default)]
    base_sha: Option<String>,
    #[serde(default = "default_true")]
    files_complete: bool,
    #[serde(default)]
    collection_stop_reason: Option<String>,
    #[serde(default)]
    files: Vec<FixtureFile>,
    expected_input_complete: bool,
    expected_report_complete: bool,
    expected_findings: Vec<String>,
    #[serde(default)]
    expected_checks: BTreeMap<String, String>,
    #[serde(default)]
    expected_evidence_tokens: Vec<String>,
    label_rationale: String,
}

#[derive(Debug, Deserialize)]
struct FixtureFile {
    filename: String,
    #[serde(default = "default_status")]
    status: String,
    #[serde(default = "default_one")]
    additions: u64,
    #[serde(default)]
    deletions: u64,
    patch: Option<String>,
}

fn default_true() -> bool {
    true
}

fn default_status() -> String {
    "modified".to_owned()
}

fn default_one() -> u64 {
    1
}

fn stop_reason(value: Option<&str>) -> Option<InputCollectionStopReason> {
    match value {
        None => None,
        Some("page_limit_reached") => Some(InputCollectionStopReason::PageLimitReached),
        Some("patch_byte_limit_reached") => Some(InputCollectionStopReason::PatchByteLimitReached),
        Some(other) => panic!("unknown collection stop reason: {other}"),
    }
}

fn snapshot(fixture: &Fixture) -> PullRequestSnapshot {
    PullRequestSnapshot {
        title: fixture.scenario.clone(),
        html_url: format!("https://github.com/fixture/corpus/pull/{}", fixture.id),
        state: "open".to_owned(),
        draft: false,
        base_sha: fixture.base_sha.clone().unwrap_or_else(|| "a".repeat(40)),
        head_sha: "b".repeat(40),
        files: fixture
            .files
            .iter()
            .map(|file| ChangedFile {
                filename: file.filename.clone(),
                status: file.status.clone(),
                additions: file.additions,
                deletions: file.deletions,
                patch: file.patch.clone(),
            })
            .collect(),
        files_complete: fixture.files_complete,
        collection_stop_reason: stop_reason(fixture.collection_stop_reason.as_deref()),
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

fn schema_v2(snapshot: &PullRequestSnapshot) -> ReviewReportV2 {
    ReviewReportV2::from_snapshot(
        snapshot,
        ToolMetadata {
            name: "syntra-guardian".to_owned(),
            package_version: env!("CARGO_PKG_VERSION").to_owned(),
            build_revision: None,
        },
        rule_set(),
        PullRequestMetadata {
            repository: "fixture/corpus".to_owned(),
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
    .expect("fixture report should satisfy schema-v2 identity contracts")
}

#[test]
fn versioned_evaluation_corpus_matches_production_review_and_schema_v2() {
    let source = include_str!("fixtures/g3_evaluation_v1.json");
    let corpus: Corpus = serde_json::from_str(source).expect("evaluation corpus is valid JSON");
    assert_eq!(corpus.corpus_version, 1);
    assert_eq!(corpus.fixtures.len(), 18);

    let mut seen = BTreeSet::new();
    for fixture in &corpus.fixtures {
        assert!(
            seen.insert(fixture.id.as_str()),
            "duplicate fixture id: {}",
            fixture.id
        );
        assert!(
            !fixture.label_rationale.trim().is_empty(),
            "{} needs label rationale",
            fixture.id
        );

        let input = snapshot(fixture);
        let legacy = review(&input);
        assert_eq!(
            legacy.input_complete, fixture.expected_input_complete,
            "{} input completeness",
            fixture.id
        );

        let actual_findings: BTreeSet<_> = legacy
            .findings
            .iter()
            .map(|finding| finding.rule_id.clone())
            .collect();
        let expected_findings: BTreeSet<_> = fixture.expected_findings.iter().cloned().collect();
        assert_eq!(
            actual_findings, expected_findings,
            "{} finding rules",
            fixture.id
        );

        for (rule_id, expected_status) in &fixture.expected_checks {
            let check = legacy
                .checks
                .iter()
                .find(|check| check.rule_id == *rule_id)
                .unwrap_or_else(|| panic!("{} missing check {}", fixture.id, rule_id));
            let actual_status = serde_json::to_value(check.status).unwrap();
            assert_eq!(
                actual_status.as_str(),
                Some(expected_status.as_str()),
                "{} check {}",
                fixture.id,
                rule_id
            );
        }

        let report = schema_v2(&input);
        assert_eq!(
            report.schema_version, REPORT_SCHEMA_VERSION,
            "{} schema version",
            fixture.id
        );
        assert_eq!(
            report.report_complete, fixture.expected_report_complete,
            "{} report completeness",
            fixture.id
        );
        let serialized = serde_json::to_value(&report).expect("schema-v2 report serializes");
        let serialized_text = serialized.to_string();
        for token in &fixture.expected_evidence_tokens {
            assert!(
                serialized_text.contains(token),
                "{} expected evidence token {:?}",
                fixture.id,
                token
            );
        }

        let repeated = schema_v2(&input);
        let repeated_serialized =
            serde_json::to_value(&repeated).expect("repeated report serializes");
        assert_eq!(
            serialized, repeated_serialized,
            "{} schema-v2 output is deterministic",
            fixture.id
        );
    }
}
