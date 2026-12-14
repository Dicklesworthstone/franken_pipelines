//! Synthetic source-owner handoffs for composite fuel capture. These tests
//! exercise exact arithmetic and legal coverage, not source admission or a
//! qualification of any real tariff, population or known-answer gate.
use std::collections::BTreeSet;

use fpline_claim::{LegalFactId, LegalStatus, ScopeId, SourceSha256};
use fpline_core::{Digest, WorldId};
use fpline_formats::json::Value;
use fpline_money::{Ccy, Rational};
use fpline_tariff::capture::*;
use fpline_time::{Instant, TimeInterval};

fn at(seconds: i64) -> Instant { Instant::from_unix_seconds(seconds) }
fn span(start: i64, end: i64) -> TimeInterval { TimeInterval::new(at(start), at(end)).unwrap() }
fn r(n: i128) -> Rational { Rational::from_integer(n) }
fn id(value: &str) -> ScopeId { ScopeId::parse(value).unwrap() }
fn digest(byte: u8) -> Digest { Digest::from_bytes([byte; 32]) }
fn context() -> CaptureContext {
    CaptureContext {
        world: WorldId::parse("shp.compositecapture").unwrap(),
        scope: id("annual-fuel-lauf"), at: at(100), decision_at: at(450),
        input_anchor: digest(1), input_digest: digest(2),
    }
}
fn clause(byte: u8, effective: TimeInterval) -> ClauseEvidence {
    ClauseEvidence {
        fact: LegalFactId::parse(&format!("lf_{}", digest(byte))).unwrap(),
        locator: format!("synthetic/tariff/clause-{byte}"),
        source: SourceSha256::parse_hex(&digest(byte + 1).to_hex()).unwrap(),
        witness: digest(byte + 2), world: context().world, scope: context().scope,
        effective, known_at: at(425), status: LegalStatus::Final { judicial_review_pending: false },
        refund_conditions: BTreeSet::new(),
    }
}
fn slices() -> Vec<ClauseSlice> {
    vec![
        ClauseSlice { zone: id("north"), period: span(100, 200), clause: clause(10, span(100, 200)) },
        ClauseSlice { zone: id("north"), period: span(200, 400), clause: clause(20, span(200, 500)) },
        ClauseSlice { zone: id("south"), period: span(100, 400), clause: clause(30, span(0, 400)) },
    ]
}
fn fixed(total: i128, retained: i128, fuel: i128, lauf: i128) -> CaptureRequest {
    CaptureRequest {
        term: id("fuel-value"), context: context(), total: r(total), unit: CaptureUnit::Dth,
        terms: CaptureTerms::FixedRetentionSlices {
            period: span(100, 400), slices: slices(),
            retained_dth: r(retained), fuel_dth: r(fuel), lauf_dth: r(lauf),
        },
    }
}
fn tracker(total: i128) -> CaptureRequest {
    CaptureRequest {
        term: id("tracker-value"), context: context(), total: r(total), unit: CaptureUnit::Dth,
        terms: CaptureTerms::TrackerSlices {
            period: span(100, 400), slices: slices(), timing_interest: r(0), settlement_at: at(400),
        },
    }
}
fn slices_mut(request: &mut CaptureRequest) -> &mut Vec<ClauseSlice> {
    match &mut request.terms {
        CaptureTerms::FixedRetentionSlices { slices, .. }
        | CaptureTerms::TrackerSlices { slices, .. } => slices,
        _ => panic!("composite fixture"),
    }
}
fn conserved(result: &CaptureAttribution) {
    let value = result.view();
    assert_eq!(value.owner.checked_add(value.holder).unwrap().checked_add(value.system).unwrap(), value.total);
    assert!(result.verify_identity());
    assert_eq!(fpline_core::hash::hash(result.canonical_bytes()), result.digest());
}

#[test]
fn annual_fixed_capture_retains_each_effective_clause_and_zone_without_allocating_actuals() {
    let result = attribute(fixed(40, 250, 200, 10)).unwrap();
    let view = result.view();
    assert_eq!(view.owner, r(40));
    assert_eq!(view.holder, r(0));
    assert_eq!(view.class, Some(CaptureClass::FixedRetention));
    assert_eq!(view.holding, HoldingPeriod::UntilNextRateCase);
    assert!(view.clause.is_none(), "one clause cannot stand in for the complete annual basis");
    let coverage = view.clause_coverage.as_ref().unwrap();
    assert_eq!(coverage.period, span(100, 400));
    assert_eq!(coverage.slices, slices());
    let value = result.to_json();
    assert_eq!(value.get("schema"), Some(&Value::string("fpline.capture.attribution.v2")));
    assert_eq!(value.get("clause"), Some(&Value::Null));
    let Value::Array(rows) = value.get("clause_coverage").unwrap().get("slices").unwrap() else {
        panic!("complete clause slice array");
    };
    for (row, expected) in rows.iter().zip(slices()) {
        assert_eq!(row.get("zone"), Some(&Value::string(expected.zone.to_string())));
        let source = row.get("clause").unwrap();
        assert_eq!(source.get("legal_fact_id"), Some(&Value::string(expected.clause.fact.to_string())));
        assert_eq!(source.get("source_sha256"), Some(&Value::string(expected.clause.source.to_hex())));
        assert_eq!(source.get("witness"), Some(&Value::string(expected.clause.witness.to_hex())));
        assert_eq!(source.get("locator"), Some(&Value::string(expected.clause.locator)));
        assert!(row.get("fuel_dth").is_none());
        assert!(row.get("lauf_dth").is_none());
    }
    assert_eq!(rows.len(), 3);
    assert_eq!(value.get("terms").unwrap().get("fuel_dth").unwrap().get("numerator"), Some(&Value::string("200")));
    conserved(&result);
}

#[test]
fn sliced_capture_preserves_signed_fixed_deficits_lauf_and_zero_tracker_principal() {
    let negative_lauf = attribute(fixed(8, 25, 20, -3)).unwrap();
    assert_eq!(negative_lauf.view().owner, r(8));
    assert!(negative_lauf.view().measurement_dominated);
    let deficit = attribute(fixed(-25, 80, 100, 5)).unwrap();
    assert_eq!(deficit.view().owner, r(-25));
    for value in [negative_lauf, deficit] { conserved(&value); }
    for total in [-42, 0, 8] {
        let value = attribute(tracker(total)).unwrap();
        assert_eq!(value.view().owner, r(0));
        assert_eq!(value.view().holder, r(total));
        assert_eq!(value.view().holding, HoldingPeriod::UntilSettlement { at: at(400) });
        assert_eq!(value.view().class, Some(CaptureClass::Tracker));
        conserved(&value);
    }
}

#[test]
fn each_zone_requires_exact_contiguous_coverage_with_no_global_union_shortcut() {
    for mutation in 0..7 {
        let mut request = fixed(40, 250, 200, 10);
        let rows = slices_mut(&mut request);
        match mutation {
            0 => { rows.remove(0); },
            1 => { rows[1].period = span(201, 400); },
            2 => { rows[1].period = span(199, 400); },
            3 => { rows.push(rows[0].clone()); },
            4 => { rows[1].period = span(200, 399); },
            5 => { rows[2].period = span(100, 401); },
            6 => { rows[1].zone = id("east"); },
            _ => unreachable!(),
        }
        assert_eq!(attribute(request).unwrap_err(), CaptureError::SupportMismatch, "mutation {mutation}");
    }
    let mut request = fixed(40, 250, 200, 10);
    *slices_mut(&mut request) = vec![
        ClauseSlice { zone: id("north"), period: span(100, 200), clause: clause(10, span(100, 200)) },
        ClauseSlice { zone: id("south"), period: span(200, 400), clause: clause(20, span(200, 400)) },
    ];
    assert_eq!(attribute(request).unwrap_err(), CaptureError::SupportMismatch);
    let mut request = fixed(40, 250, 200, 10);
    request.context.at = at(101);
    assert_eq!(attribute(request).unwrap_err(), CaptureError::SupportMismatch);
}

#[test]
fn every_clause_must_cover_its_slice_and_pass_legal_scope_and_knowledge_checks() {
    for (mutation, refusal) in [(0, 222), (1, 222), (2, 208), (3, 103), (4, 103), (5, 222)] {
        let mut request = fixed(40, 250, 200, 10);
        let source = &mut slices_mut(&mut request)[1].clause;
        match mutation {
            0 => source.status = LegalStatus::Suspended,
            1 => source.effective = span(200, 399),
            2 => source.known_at = at(451),
            3 => source.world = WorldId::parse("shp.otherworld").unwrap(),
            4 => source.scope = id("another-system"),
            5 => source.status = LegalStatus::EffectiveSubjectToRefund,
            _ => unreachable!(),
        }
        assert_eq!(attribute(request).unwrap_err().refusal_code(), Some(refusal), "mutation {mutation}");
    }
    let mut request = tracker(8);
    if let CaptureTerms::TrackerSlices { settlement_at, .. } = &mut request.terms { *settlement_at = at(399); }
    assert_eq!(attribute(request).unwrap_err().refusal_code(), Some(222));
    assert!(attribute(tracker(8)).is_ok(), "settlement at the half-open period end is admissible");
}

#[test]
fn refund_conditions_on_any_slice_remain_visible_in_the_aggregate() {
    let mut request = fixed(40, 250, 200, 10);
    let source = &mut slices_mut(&mut request)[1].clause;
    source.status = LegalStatus::EffectiveSubjectToRefund;
    source.refund_conditions.insert(id("specific-refund-proceeding"));
    let result = attribute(request).unwrap();
    assert!(result.view().conditional_legal_status);
    assert!(result.view().clause_coverage.as_ref().unwrap().slices[1]
        .clause.refund_conditions.contains(&id("specific-refund-proceeding")));
    let value = result.to_json();
    let Value::Object(flags) = value.get("flags").unwrap() else { panic!("flags"); };
    assert_eq!(flags.len(), 10);
    assert!(flags.iter().all(|(_, value)| value == &Value::Bool(false)));
    assert_eq!(value.get("physical_savings_attribution"), Some(&Value::Bool(false)));
    assert_eq!(value.get("claim_level"), Some(&Value::string("screen-only")));
    conserved(&result);
}

#[test]
fn slice_permutations_replay_the_same_identity_and_are_not_new_supersessions() {
    let input = fixed(40, 250, 200, 10);
    let expected = attribute(input.clone()).unwrap();
    let bytes = expected.canonical_bytes().to_vec();
    for order in [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]] {
        let mut request = input.clone();
        let original = slices();
        *slices_mut(&mut request) = order.into_iter().map(|i| original[i].clone()).collect();
        assert_eq!(attribute(request.clone()).unwrap(), expected);
        assert_eq!(CaptureAttribution::supersede(&expected, request).unwrap_err().refusal_code(), Some(108));
    }
    for index in 0..3 {
        let mut request = input.clone();
        slices_mut(&mut request)[index].clause.witness = digest(80);
        let changed = attribute(request.clone()).unwrap();
        assert_ne!(changed.id(), expected.id(), "every legal witness participates in identity");
        assert_eq!(changed.view().owner, expected.view().owner);
        request.context.decision_at = at(460);
        let replacement = CaptureAttribution::supersede(&expected, request).unwrap();
        assert_eq!(replacement.supersedes(), Some(expected.digest()));
        assert_eq!(expected.canonical_bytes(), bytes);
    }
}

#[test]
fn composite_arithmetic_keeps_unit_and_total_checks_and_separate_timing_transfers() {
    assert_eq!(attribute(fixed(41, 250, 200, 10)).unwrap_err(), CaptureError::SupportMismatch);
    let mut request = fixed(40, 250, 200, 10);
    request.unit = CaptureUnit::Money(Ccy::Usd);
    assert_eq!(attribute(request).unwrap_err(), CaptureError::UnitMismatch);
    let mut request = tracker(8);
    if let CaptureTerms::TrackerSlices { timing_interest, .. } = &mut request.terms { *timing_interest = r(1); }
    assert_eq!(attribute(request.clone()).unwrap_err(), CaptureError::UnitMismatch);
    request.unit = CaptureUnit::Money(Ccy::Usd);
    let result = attribute(request).unwrap();
    assert_eq!(result.view().owner, r(0));
    assert_eq!(result.view().holder, r(8));
    assert_eq!(result.view().timing_interest, r(1));
    assert_eq!(result.to_json().get("timing_interest").unwrap().get("holder").unwrap().get("numerator"),
        Some(&Value::string("-1")));
    conserved(&result);
}

#[test]
fn empty_or_oversized_composite_coverage_is_refused_before_evaluation() {
    let mut empty = tracker(8);
    slices_mut(&mut empty).clear();
    assert!(matches!(attribute(empty), Err(CaptureError::Invalid(_))));
    let mut oversized = tracker(8);
    let row = slices()[0].clone();
    *slices_mut(&mut oversized) = vec![row; 4097];
    assert!(matches!(attribute(oversized), Err(CaptureError::Invalid(_))));
    let mut zones = tracker(8);
    *slices_mut(&mut zones) = (0..257).map(|index| ClauseSlice {
        zone: id(&format!("zone-{index:03}")), period: span(100, 400),
        clause: clause(10, span(100, 400)),
    }).collect();
    assert!(matches!(attribute(zones), Err(CaptureError::Invalid(_))));
}

#[test]
fn singular_capture_keeps_the_original_v1_shape() {
    let mut input = fixed(40, 250, 200, 10);
    input.terms = CaptureTerms::FixedRetention {
        clause: clause(10, span(100, 400)), retained_dth: r(250), fuel_dth: r(200), lauf_dth: r(10),
    };
    let result = attribute(input).unwrap();
    assert!(result.view().clause.is_some());
    assert!(result.view().clause_coverage.is_none());
    let value = result.to_json();
    assert_eq!(value.get("schema"), Some(&Value::string("fpline.capture.attribution.v1")));
    assert!(value.get("clause_coverage").is_none());
    conserved(&result);
}
