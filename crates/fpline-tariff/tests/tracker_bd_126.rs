//! Exact BD-126 arithmetic regressions, not original-source fixtures or
//! independent KA-TRF-02 qualification. Source admission is tested by the bridge.
use std::collections::BTreeSet;
use fpline_claim::{LegalFactId, LegalStatus, ScopeId, SourceSha256};
use fpline_core::{Digest, WorldId, hash::hash};
use fpline_formats::json::Value;
use fpline_money::Rational;
use fpline_tariff::capture::{CaptureContext, ClauseEvidence};
use fpline_tariff::tracker::{
    AppliedBound, FullLiquidationPolicy, MissingTrackerOperand, TrackerError,
    TrackerProjectionRequest, project, roll_forward,
};
use fpline_time::{Instant, TimeInterval};

fn r(value: i128) -> Rational { Rational::from_integer(value) }
fn q(numerator: i128, denominator: u128) -> Rational { Rational::new(numerator, denominator).unwrap() }
fn at(value: i64) -> Instant { Instant::from_unix_seconds(value) }
fn period(start: i64, end: i64) -> TimeInterval { TimeInterval::new(at(start), at(end)).unwrap() }
fn digest(byte: u8) -> Digest { Digest::from_bytes([byte; 32]) }
fn scope(value: &str) -> ScopeId { ScopeId::parse(value).unwrap() }

fn input() -> TrackerProjectionRequest {
    let world = WorldId::parse("shp.trackertest").unwrap();
    let scope = scope("C000118.fuel");
    TrackerProjectionRequest {
        context: CaptureContext {
            world: world.clone(), scope: scope.clone(), at: at(100), decision_at: at(100),
            input_anchor: digest(1), input_digest: digest(2),
        },
        closed_period: period(0, 100), next_period: period(100, 200),
        opening: Some(r(10)), forecast_cost: Some(r(100)), forecast_determinant: Some(r(10_000)),
        policy: FullLiquidationPolicy {
            clause: ClauseEvidence {
                fact: LegalFactId::parse(&format!("lf_{}", digest(3))).unwrap(),
                locator: "tariff/item-17/tracker".into(),
                source: SourceSha256::parse_hex(&digest(4).to_hex()).unwrap(), witness: digest(5),
                world, scope, effective: period(0, 300), known_at: at(90),
                status: LegalStatus::Final { judicial_review_pending: false },
                refund_conditions: BTreeSet::new(),
            },
            source_digest: digest(6), floor: None, cap: None,
        },
    }
}

#[test]
fn ninety_dth_liquidates_ten_dth_opening_credit_exactly() {
    let result = project(input()).unwrap();
    let view = result.view();
    assert!(view.complete());
    assert_eq!(view.raw_rate, Some(q(9, 1000)));
    assert_eq!(view.applied_rate, Some(q(9, 1000)));
    assert_eq!(view.projected_recovery, Some(r(90)));
    assert_eq!(view.carry_balance, Some(Rational::ZERO));
    assert_eq!(view.bound_applied, None);
    assert!(view.prospective_at_decision);
    assert!(result.verify_identity());
    assert_eq!(hash(result.canonical_bytes()), result.digest());
}

#[test]
fn capped_deficit_survives_and_is_recovered_in_following_period() {
    let mut first = input();
    first.policy.cap = Some(q(8, 1000));
    let first = project(first).unwrap();
    assert_eq!(first.view().raw_rate, Some(q(9, 1000)));
    assert_eq!(first.view().applied_rate, Some(q(8, 1000)));
    assert_eq!(first.view().projected_recovery, Some(r(80)));
    assert_eq!(first.view().carry_balance, Some(r(-10)));
    assert_eq!(first.view().bound_applied, Some(AppliedBound::Cap));
    let mut next = input();
    next.closed_period = period(100, 200);
    next.next_period = period(200, 300);
    next.context.at = at(200);
    next.context.decision_at = at(200);
    next.context.input_digest = first.digest();
    next.opening = first.view().carry_balance;
    let next = project(next).unwrap();
    assert_eq!(next.view().applied_rate, Some(q(11, 1000)));
    assert_eq!(next.view().projected_recovery, Some(r(110)));
    assert_eq!(next.view().carry_balance, Some(Rational::ZERO));
    assert_eq!(first.view().carry_balance, Some(r(-10)));
    assert!(first.verify_identity());
}

#[test]
fn floor_retains_unliquidated_shipper_credit() {
    let mut request = input();
    request.policy.floor = Some(q(1, 100));
    let result = project(request).unwrap();
    assert_eq!(result.view().raw_rate, Some(q(9, 1000)));
    assert_eq!(result.view().applied_rate, Some(q(1, 100)));
    assert_eq!(result.view().projected_recovery, Some(r(100)));
    assert_eq!(result.view().carry_balance, Some(r(10)));
    assert_eq!(result.view().bound_applied, Some(AppliedBound::Floor));
}

#[test]
fn negative_credit_rate_has_no_invented_zero_floor() {
    let mut request = input();
    request.opening = Some(r(110));
    let result = project(request.clone()).unwrap();
    assert_eq!(result.view().raw_rate, Some(q(-1, 1000)));
    assert_eq!(result.view().applied_rate, Some(q(-1, 1000)));
    assert_eq!(result.view().projected_recovery, Some(r(-10)));
    assert_eq!(result.view().carry_balance, Some(Rational::ZERO));
    request.policy.floor = Some(Rational::ZERO);
    let floored = project(request).unwrap();
    assert_eq!(floored.view().applied_rate, Some(Rational::ZERO));
    assert_eq!(floored.view().carry_balance, Some(r(10)));
}

#[test]
fn separately_settled_credit_is_counted_once_in_opening() {
    let opening = roll_forward(r(10), r(95), r(100), r(3)).unwrap();
    assert_eq!(opening, r(2));
    let mut request = input();
    request.opening = Some(opening);
    let result = project(request).unwrap();
    assert_eq!(result.view().applied_rate, Some(q(49, 5000)));
    assert_eq!(result.view().projected_recovery, Some(r(98)));
    assert_eq!(result.view().carry_balance, Some(Rational::ZERO));
    // Reversed credit and signed actual-cost corrections keep their signs.
    assert_eq!(roll_forward(r(10), r(90), r(100), r(-5)).unwrap(), r(5));
    assert_eq!(roll_forward(r(10), r(0), r(-5), r(0)).unwrap(), r(15));
}

#[test]
fn every_missing_operand_combination_remains_incomplete() {
    for missing in 1_u32..8 {
        let mut request = input();
        let mut expected = Vec::new();
        if missing & 1 != 0 { request.opening = None; expected.push(MissingTrackerOperand::Opening); }
        if missing & 2 != 0 { request.forecast_cost = None; expected.push(MissingTrackerOperand::ForecastCost); }
        if missing & 4 != 0 { request.forecast_determinant = None; expected.push(MissingTrackerOperand::ForecastDeterminant); }
        let result = project(request).unwrap();
        assert!(!result.view().complete());
        assert_eq!(result.view().missing, expected);
        assert_eq!(result.view().raw_rate, None);
        assert_eq!(result.view().applied_rate, None);
        assert_eq!(result.view().projected_recovery, None);
        assert_eq!(result.view().carry_balance, None);
        assert_eq!(result.to_json().get("state"), Some(&Value::string("incomplete")));
    }
}

#[test]
fn invalid_present_operands_are_not_hidden_by_missing_other_input() {
    for determinant in [0, -1] {
        let mut request = input();
        request.opening = None;
        request.forecast_determinant = Some(r(determinant));
        assert!(matches!(project(request), Err(TrackerError::Invalid(_))));
    }
    let mut request = input();
    request.opening = None;
    request.forecast_cost = Some(r(-1));
    assert!(matches!(project(request), Err(TrackerError::Invalid(_))));
    let mut request = input();
    request.forecast_cost = None;
    request.policy.floor = Some(q(1, 100));
    request.policy.cap = Some(q(8, 1000));
    assert!(matches!(project(request), Err(TrackerError::Invalid(_))));
}

#[test]
fn signed_rate_bounds_conserve_exact_integer_recovery_and_carry() {
    for unbounded_recovery in -32_i128..=32 {
        let mut request = input();
        request.opening = Some(r(100 - unbounded_recovery));
        request.forecast_determinant = Some(r(10));
        request.policy.floor = Some(q(-3, 10));
        request.policy.cap = Some(q(2, 10));
        let result = project(request).unwrap();
        let recovery = unbounded_recovery.clamp(-3, 2);
        assert_eq!(result.view().raw_rate, Some(q(unbounded_recovery, 10)));
        assert_eq!(result.view().applied_rate, Some(q(recovery, 10)));
        assert_eq!(result.view().projected_recovery, Some(r(recovery)));
        assert_eq!(result.view().carry_balance, Some(r(recovery - unbounded_recovery)));
        assert_eq!(result.view().bound_applied,
            if unbounded_recovery < -3 { Some(AppliedBound::Floor) }
            else if unbounded_recovery > 2 { Some(AppliedBound::Cap) }
            else { None });
    }
}

#[test]
fn bounds_compare_without_overflow_or_implicit_rounding() {
    let mut request = input();
    request.policy.floor = Some(r(i128::MIN));
    request.policy.cap = Some(r(i128::MAX));
    let result = project(request).unwrap();
    assert_eq!(result.view().applied_rate, Some(q(9, 1000)));
    assert_eq!(result.view().bound_applied, None);
    let mut request = input();
    request.policy.floor = Some(q(9, 1000));
    request.policy.cap = Some(q(18, 2000));
    let result = project(request).unwrap();
    assert_eq!(result.view().bound_applied, None);
    assert_eq!(result.view().carry_balance, Some(Rational::ZERO));
}

#[test]
fn periods_must_be_adjacent_and_clause_must_cover_entire_next_period() {
    for closed in [period(0, 99), period(0, 101)] {
        let mut request = input(); request.closed_period = closed;
        assert_eq!(project(request).unwrap_err(), TrackerError::SupportMismatch);
    }
    let mut request = input(); request.context.at = at(101);
    assert_eq!(project(request).unwrap_err(), TrackerError::SupportMismatch);
    for effective in [period(101, 200), period(100, 199)] {
        let mut request = input(); request.policy.clause.effective = effective;
        assert_eq!(project(request).unwrap_err(), TrackerError::LegalStatusInsufficient);
    }
    let mut request = input(); request.policy.clause.effective = period(100, 200);
    assert!(project(request).is_ok());
}

#[test]
fn source_world_scope_status_and_knowledge_cut_are_enforced() {
    let mut request = input();
    request.policy.clause.world = WorldId::parse("shp.othertracker").unwrap();
    assert_eq!(project(request).unwrap_err().refusal_code(), Some(103));
    let mut request = input();
    request.policy.clause.scope = scope("C000119.fuel");
    assert_eq!(project(request).unwrap_err().refusal_code(), Some(103));
    for status in [LegalStatus::Filed, LegalStatus::Suspended, LegalStatus::Rejected,
        LegalStatus::Withdrawn, LegalStatus::Superseded, LegalStatus::Expired] {
        let mut request = input(); request.policy.clause.status = status;
        assert_eq!(project(request).unwrap_err().refusal_code(), Some(222));
    }
    let mut request = input(); request.policy.clause.known_at = at(101);
    assert_eq!(project(request).unwrap_err().refusal_code(), Some(208));
    let mut request = input(); request.policy.clause.known_at = at(100);
    assert!(project(request).is_ok());
}

#[test]
fn operative_remand_preserves_conditions_and_vacatur_refuses() {
    let mut request = input();
    request.policy.clause.status = LegalStatus::VacatedOrRemanded { vacatur: false };
    request.policy.clause.refund_conditions.insert(scope("remand.item17"));
    let result = project(request.clone()).unwrap();
    assert!(result.view().conditional_legal_status);
    assert_eq!(result.view().refund_conditions, BTreeSet::from([scope("remand.item17")]));
    let json = result.to_json();
    let clause = json.get("policy").unwrap().get("clause").unwrap();
    let status = clause.get("status").unwrap();
    assert_eq!(status.get("kind"), Some(&Value::string("vacated_or_remanded")));
    assert_eq!(status.get("vacatur"), Some(&Value::Bool(false)));
    assert_eq!(clause.get("refund_conditions"), Some(&Value::Array(vec![Value::string("remand.item17")])));
    request.policy.clause.status = LegalStatus::VacatedOrRemanded { vacatur: true };
    assert_eq!(project(request).unwrap_err(), TrackerError::LegalStatusInsufficient);
}

#[test]
fn refund_and_review_conditions_survive_the_calculation() {
    let mut request = input();
    request.policy.clause.status = LegalStatus::EffectiveSubjectToRefund;
    assert_eq!(project(request.clone()).unwrap_err(), TrackerError::LegalStatusInsufficient);
    request.policy.clause.refund_conditions.insert(scope("refund.item17"));
    let result = project(request).unwrap();
    assert!(result.view().conditional_legal_status);
    assert_eq!(result.view().refund_conditions, BTreeSet::from([scope("refund.item17")]));
    let json = result.to_json();
    let clause = json.get("policy").unwrap().get("clause").unwrap();
    assert_eq!(clause.get("refund_conditions"), Some(&Value::Array(vec![Value::string("refund.item17")])));
    let mut request = input();
    request.policy.clause.status = LegalStatus::Final { judicial_review_pending: true };
    assert!(project(request).unwrap().view().conditional_legal_status);
}

#[test]
fn past_period_projection_is_marked_retrospective_without_rewriting_inputs() {
    let original = project(input()).unwrap();
    let mut later = input();
    later.context.decision_at = at(150);
    let later = project(later).unwrap();
    assert!(!later.view().prospective_at_decision);
    assert_eq!(original.view().applied_rate, later.view().applied_rate);
    assert_ne!(original.digest(), later.digest());
}

#[test]
fn exact_replay_and_source_changes_have_immutable_content_identities() {
    let request = input();
    let original = project(request.clone()).unwrap();
    assert_eq!(project(request.clone()).unwrap(), original);
    let mut corrected = request.clone();
    corrected.forecast_cost = Some(r(101));
    corrected.context.input_digest = digest(9);
    let corrected = project(corrected).unwrap();
    assert_ne!(corrected.digest(), original.digest());
    assert_eq!(original.view().applied_rate, Some(q(9, 1000)));
    for mutation in 0..5 {
        let mut changed = request.clone();
        match mutation {
            0 => changed.context.input_digest = digest(10),
            1 => changed.context.input_anchor = digest(11),
            2 => changed.policy.source_digest = digest(12),
            3 => changed.policy.clause.witness = digest(13),
            _ => changed.policy.clause.source = SourceSha256::parse_hex(&digest(14).to_hex()).unwrap(),
        }
        let changed = project(changed).unwrap();
        assert_eq!(changed.view().applied_rate, original.view().applied_rate);
        assert_ne!(changed.digest(), original.digest());
        assert!(changed.verify_identity());
    }
    assert!(original.verify_identity());
}

#[test]
fn zero_source_commitments_and_control_locators_refuse() {
    for mutation in 0..5 {
        let mut request = input();
        match mutation {
            0 => request.context.input_anchor = digest(0),
            1 => request.context.input_digest = digest(0),
            2 => request.policy.source_digest = digest(0),
            3 => request.policy.clause.witness = digest(0),
            _ => request.policy.clause.locator = "tariff\ninjected".into(),
        }
        assert!(matches!(project(request), Err(TrackerError::Invalid(_))));
    }
}

#[test]
fn overflow_refuses_instead_of_wrapping_or_dropping_balance() {
    let mut request = input();
    request.forecast_cost = Some(r(i128::MAX));
    request.opening = Some(r(-1));
    assert_eq!(project(request).unwrap_err(), TrackerError::ArithmeticOverflow);
    let mut request = input();
    request.forecast_cost = Some(r(1));
    request.opening = Some(r(0));
    request.forecast_determinant = Some(q(1, u128::MAX));
    assert_eq!(project(request).unwrap_err(), TrackerError::ArithmeticOverflow);
    let mut request = input();
    request.policy.floor = Some(r(i128::MAX));
    assert_eq!(project(request).unwrap_err(), TrackerError::ArithmeticOverflow);
    assert_eq!(roll_forward(r(i128::MAX), r(1), r(0), r(0)).unwrap_err(), TrackerError::ArithmeticOverflow);
}

#[test]
fn calculation_json_does_not_issue_authority_or_promote_qualification() {
    let result = project(input()).unwrap();
    let json = result.to_json();
    assert_eq!(json.get("schema"), Some(&Value::string("fpline.tracker.projection.v1")));
    assert_eq!(json.get("claim_level"), Some(&Value::string("screen-only")));
    for key in ["projected_rate_filed", "true_up_issued", "qualified", "physical_savings_attribution"] {
        assert_eq!(json.get(key), Some(&Value::Bool(false)));
    }
    assert!(json.get("id").is_none());
    assert_eq!(json.get("digest"), Some(&Value::string(result.digest().to_hex())));
    let Value::Object(flags) = json.get("flags").unwrap() else { panic!("hard-false flag object required") };
    assert_eq!(flags.len(), 10);
    assert!(flags.iter().all(|(_, value)| value == &Value::Bool(false)));
}
