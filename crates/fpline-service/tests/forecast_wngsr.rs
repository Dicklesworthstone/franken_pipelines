//! Policy and witness codecs only. These invented records are not original
//! public-channel evidence or qualifying prospective forecast observations.
#![cfg(feature = "m0")]

use fpline_claim::{FilingDecisionScope, ScopeId, SourceSha256};
use fpline_core::{Digest, WorldId, hash::hash};
use fpline_harvest::eia::{self, WngsrRegion};
use fpline_service::forecast_wngsr::{WngsrForecastSource, WngsrOriginalPublication};
use fpline_time::{CivilDate, Instant, SupportedTime};

fn source() -> WngsrForecastSource {
    WngsrForecastSource {
        scope: FilingDecisionScope { world: WorldId::parse("shp.wngsrfixture").unwrap(),
            context: ScopeId::parse("CELL-FIL").unwrap(), principal: ScopeId::parse("reader").unwrap(),
            observation_policy: hash(b"synthetic WNGSR observation policy") },
        question_id: "RQ-EIA-test".into(), source_locator: "synthetic:wngsr:east:2026-12-18".into(),
        region: WngsrRegion::East, previous_week_ending: CivilDate::new(2026, 12, 11).unwrap(),
        week_ending: CivilDate::new(2026, 12, 18).unwrap(),
        target_start_unix_secs: 1_797_033_600, target_end_unix_secs: 1_797_638_400,
        parser: eia::parser_fingerprint(), calendar_policy: hash(b"synthetic documented calendar"),
        disclosure_policy: hash(b"synthetic channel-search identity and time evidence rules"),
    }
}
fn witness() -> WngsrOriginalPublication {
    let source = source();
    WngsrOriginalPublication { source_sha256: SourceSha256::parse_hex(&hash(b"synthetic report").to_hex()).unwrap(),
        previous_week_ending: source.previous_week_ending, week_ending: source.week_ending,
        calendar_policy: source.calendar_policy, disclosure_policy: source.disclosure_policy,
        first_public_at: SupportedTime::new(Instant::from_unix_seconds(1_798_000_000),
            Instant::from_unix_seconds(1_798_000_010)).unwrap(),
        channel_locator: "synthetic:original-channel-witness".into(),
        evidence: b"Invented test evidence; no real public disclosure is claimed".to_vec() }
}

#[test]
fn source_policy_freezes_region_calendar_parser_and_disclosure_identity() {
    let source = source(); source.validate().unwrap();
    let rule = source.resolution_rule(1_797_000_000, hash(b"synthetic log policy"));
    rule.validate_fields().unwrap();
    assert_eq!(rule.target.respondent, "eia.wngsr.east");
    assert_eq!(rule.target.vintage, fpline_forecast::resolved_score::ResolutionVintage::FirstPublished);
    let mut mutations = Vec::new();
    let mut changed = source.clone(); changed.region = WngsrRegion::Lower48; mutations.push(changed);
    let mut changed = source.clone(); changed.calendar_policy = hash(b"different calendar"); mutations.push(changed);
    let mut changed = source.clone(); changed.disclosure_policy = hash(b"different search"); mutations.push(changed);
    let mut changed = source.clone(); changed.parser = hash(b"different parser"); mutations.push(changed);
    let mut changed = source.clone(); changed.target_start_unix_secs += 3600; mutations.push(changed);
    let mut changed = source.clone(); changed.target_end_unix_secs += 3600; mutations.push(changed);
    let mut changed = source.clone(); changed.source_locator.push_str(":other"); mutations.push(changed);
    let mut changed = source.clone(); changed.question_id.push_str("-other"); mutations.push(changed);
    let mut changed = source.clone(); changed.scope.observation_policy = hash(b"other observation"); mutations.push(changed);
    let mut changed = source.clone(); changed.week_ending = changed.week_ending.checked_add_days(7).unwrap();
    changed.previous_week_ending = changed.previous_week_ending.checked_add_days(7).unwrap(); mutations.push(changed);
    for changed in mutations {
        assert_ne!(source.source_policy_digest(), changed.source_policy_digest());
        assert_ne!(rule, changed.resolution_rule(rule.information_cutoff_unix_secs, rule.time_policy));
    }
    let mut invalid = source.clone(); invalid.previous_week_ending = source.week_ending;
    assert!(invalid.validate().is_err());
    invalid = source; invalid.calendar_policy = Digest::from_bytes([0; 32]);
    assert!(invalid.validate().is_err());
}

#[test]
fn explicit_original_publication_round_trips_without_accepting_a_fetch_or_csv_header() {
    let witness = witness(); let encoded = witness.encode().unwrap();
    assert_eq!(WngsrOriginalPublication::parse(&encoded).unwrap(), witness);
    for bytes in [b"HTTP 200 fetched at 1798000000".as_slice(),
        b"Released: December 24, 2026 at 10:30 a.m. (eastern time)", b"{}"] {
        assert!(WngsrOriginalPublication::parse(bytes).is_err());
    }
    let mut extended = encoded.clone(); extended.push(b' ');
    assert!(WngsrOriginalPublication::parse(&extended).is_err());
    let mut missing = witness.clone(); missing.evidence.clear();
    assert!(missing.encode().is_err());
    let mut unbound = witness; unbound.disclosure_policy = Digest::from_bytes([0; 32]);
    assert!(unbound.encode().is_err());
}

#[test]
fn witness_rejects_extra_fields_noncanonical_times_and_unbounded_evidence() {
    use fpline_envelope::{JsonValue, json};
    let bytes = witness().encode().unwrap();
    let JsonValue::Object(mut fields) = json::parse(&bytes).unwrap() else { panic!("object"); };
    fields.insert("first_retained_is_original".into(), JsonValue::Bool(true));
    assert!(WngsrOriginalPublication::parse(&json::encode(&JsonValue::Object(fields)).unwrap()).is_err());
    let noncanonical = String::from_utf8(bytes).unwrap().replace("1798000000", "1798000000.0");
    assert!(WngsrOriginalPublication::parse(noncanonical.as_bytes()).is_err());
    let mut witness = witness(); witness.evidence.resize(64 * 1024 + 1, 0);
    assert!(witness.encode().is_err());
}
