//! Deployment selectors contain no future outcome or first-release evidence.
use super::*;
use fpline_harvest::eia::EiaParserVersion;
use fpline_service::forecast_wngsr::{WNGSR_FORECAST_DISCLOSURE_SEARCH, WNGSR_FORECAST_QUANTITY};
use fpline_time::{CivilDate, Instant};

fn timestamp(day: u8) -> JsonValue {
    JsonValue::Number(Instant::from_utc(CivilDate::new(2027, 5, day).unwrap(), 0, 0, 0)
        .unwrap().unix_seconds().to_string())
}
fn selector() -> JsonValue {
    object([
        ("reader", text("reader")), ("question_id", text("RQ-EIA-test")),
        ("source_locator", text("synthetic:wngsr:east:2027-05-28")), ("region", text("east")),
        ("previous_week_ending", text("2027-05-21")), ("week_ending", text("2027-05-28")),
        ("target_start_unix_secs", timestamp(22)), ("target_end_unix_secs", timestamp(29)),
        ("parser", text(EiaParserVersion::CURRENT.fingerprint().to_hex())),
        ("calendar_policy", text(hash(b"synthetic reviewed calendar").to_hex())),
        ("disclosure_policy", text(hash(b"synthetic reviewed first-disclosure search").to_hex())),
    ])
}
fn configuration() -> JsonValue {
    let mut value = forecast_configuration();
    *path(&mut value, &["schema"]) = text("fpline.filing-deployment/17");
    let filing = map(path(&mut value, &["forecast_filing_sources", "0"]));
    filing.insert("observation".into(), JsonValue::Null);
    filing.insert("target".into(), JsonValue::Null);
    map(&mut value).insert("tariff_captures".into(), JsonValue::Array(vec![]));
    map(&mut value).insert("forecast_wngsr_sources".into(), JsonValue::Array(vec![selector()]));
    value
}
fn weekly_row(manifest: &JsonValue) -> &JsonValue {
    let JsonValue::Array(rows) = manifest.get("sources").unwrap() else { panic!("sources"); };
    rows.iter().find(|row| row.get("question_id").and_then(JsonValue::as_str) == Some("RQ-EIA-test"))
        .expect("weekly source")
}

#[test]
fn weekly_manifest_freezes_source_and_preserves_existing_filing_policy() {
    let value = configuration(); let original = parse(&value); let manifest = original.forecast_filing_manifest();
    assert_eq!(manifest.get("schema").and_then(JsonValue::as_str), Some("fpline.forecast-source-policies/1"));
    let row = weekly_row(&manifest);
    assert_eq!(row.get("quantity").and_then(JsonValue::as_str), Some(WNGSR_FORECAST_QUANTITY));
    assert_eq!(row.get("unit").and_then(JsonValue::as_str), Some("Bcf"));
    assert_eq!(row.get("respondent_id").and_then(JsonValue::as_str), Some("eia.wngsr.east"));
    assert_eq!(row.get("vintage").and_then(JsonValue::as_str), Some("first_published"));
    assert_eq!(row.get("first_disclosure_search").and_then(JsonValue::as_str), Some(WNGSR_FORECAST_DISCLOSURE_SEARCH));
    for field in ["outcome", "observation_source_digest", "publication_time", "receipt_time"] {
        assert!(row.get(field).is_none());
    }
    let legacy = parse(&forecast_configuration()).forecast_filing_manifest();
    let JsonValue::Array(old) = legacy.get("sources").unwrap() else { panic!("sources"); };
    let JsonValue::Array(new) = manifest.get("sources").unwrap() else { panic!("sources"); };
    assert_eq!(old[0], new[0]);
    for (key, replacement) in [
        ("region", text("lower48")), ("calendar_policy", text(hash(b"another calendar").to_hex())),
        ("disclosure_policy", text(hash(b"another search").to_hex())),
        ("parser", text(EiaParserVersion::V1.fingerprint().to_hex())),
        ("source_locator", text("synthetic:another-source")),
    ] {
        let mut changed = value.clone();
        *path(&mut changed, &["forecast_wngsr_sources", "0", key]) = replacement;
        let parsed = parse(&changed); let next = parsed.forecast_filing_manifest();
        assert_eq!(original.policy_digest(), parsed.policy_digest());
        assert_ne!(original.authorization_digest(), parsed.authorization_digest());
        assert_ne!(row.get("source_policy"), weekly_row(&next).get("source_policy"));
    }
}

#[test]
fn weekly_deployment_rejects_missing_ambiguous_or_outcome_bearing_selectors() {
    let value = configuration();
    for (key, replacement) in [
        ("reader", text("unconfigured")), ("region", text("all-regions")),
        ("week_ending", text("2027-05-29")), ("previous_week_ending", text("not-a-date")),
        ("parser", text(hash(b"unavailable compiled parser").to_hex())),
        ("calendar_policy", text("00".repeat(32))), ("disclosure_policy", text("00".repeat(32))),
        ("target_start_unix_secs", JsonValue::unsigned(0)), ("target_end_unix_secs", timestamp(22)),
    ] {
        let mut changed = value.clone(); *path(&mut changed, &["forecast_wngsr_sources", "0", key]) = replacement;
        assert!(FilingDeploymentConfig::parse(&json::encode(&changed).unwrap()).is_err(), "accepted {key}");
    }
    for key in ["outcome", "source_digest", "publication_time", "receipt_time", "first_retained"] {
        let mut changed = value.clone();
        map(path(&mut changed, &["forecast_wngsr_sources", "0"])).insert(key.into(), text("caller supplied"));
        assert!(FilingDeploymentConfig::parse(&json::encode(&changed).unwrap()).is_err(), "accepted {key}");
    }
    let mut duplicate = value.clone();
    *path(&mut duplicate, &["forecast_wngsr_sources"]) = JsonValue::Array(vec![selector(); 2]);
    assert!(FilingDeploymentConfig::parse(&json::encode(&duplicate).unwrap()).is_err());
    let mut missing = value.clone(); map(&mut missing).remove("forecast_wngsr_sources");
    assert!(FilingDeploymentConfig::parse(&json::encode(&missing).unwrap()).is_err());
    let mut older = value; *path(&mut older, &["schema"]) = text("fpline.filing-deployment/15");
    map(&mut older).remove("tariff_captures");
    assert!(FilingDeploymentConfig::parse(&json::encode(&older).unwrap()).is_err());
    map(&mut older).remove("forecast_wngsr_sources");
    parse(&older);
}

#[test]
fn empty_weekly_configuration_retains_the_legacy_manifest_schema_and_rows() {
    let mut newer = configuration();
    *path(&mut newer, &["forecast_wngsr_sources"]) = JsonValue::Array(vec![]);
    let mut older = newer.clone();
    *path(&mut older, &["schema"]) = text("fpline.filing-deployment/15");
    map(&mut older).remove("tariff_captures");
    map(&mut older).remove("forecast_wngsr_sources");
    let old = parse(&older).forecast_filing_manifest(); let new = parse(&newer).forecast_filing_manifest();
    assert_eq!(new.get("schema"), old.get("schema"));
    assert_eq!(new.get("sources"), old.get("sources"));
    assert_eq!(new.get("world"), old.get("world"));
    // Schema/authority selection is deliberately fenced even with no weekly rows.
    assert_ne!(new.get("authorization_digest"), old.get("authorization_digest"));
}
