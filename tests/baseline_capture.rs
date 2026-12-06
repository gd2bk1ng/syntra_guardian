//! The immutable pre-G3 schema-v1 capture is retained as historical evidence.
//! Current rule behavior is covered by focused review-engine regression tests.

#[test]
fn schema_v1_pre_g3_fixture_remains_frozen_as_historical_evidence() {
    let fixture = include_str!("fixtures/g3_schema_v1_baseline.json").trim_end();
    let parsed: serde_json::Value =
        serde_json::from_str(fixture).expect("historical schema-v1 fixture is valid JSON");
    assert_eq!(parsed["schema_version"], 1);
    assert_eq!(parsed["title"], "G3 baseline fixture");
    assert_eq!(
        parsed["checks"]
            .as_array()
            .expect("checks are an array")
            .len(),
        6
    );
    assert_eq!(parsed["checks"][4]["status"], "passed");
    assert_eq!(
        parsed["checks"][5]["status"],
        "passed",
        "the historical fixture records the pre-G3 API rule behavior"
    );
}
