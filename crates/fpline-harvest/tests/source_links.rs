mod source_common;
use source_common::*;
use fpline_claim::{ClaimError, Projected};
use fpline_harvest::*;

fn plan(fixture: &Fixture) -> LinkCheckPlan {
    visible(fixture.catalog.link_check_plan(&fixture.request(), &fixture.policy(), &fixture.context()))
}
fn view(fixture: &Fixture, plan: &LinkCheckPlan) -> LinkCheckPlanView {
    visible(plan.project(&fixture.catalog, &fixture.policy(), &fixture.context()))
}
fn observation(plan: &LinkCheckPlanView, target: EndpointTarget, seconds: i64) -> LinkCheckObservation {
    LinkCheckObservation {
        plan: plan.fingerprint, target,
        endpoint: plan.entries.iter().find(|row| row.target == target).unwrap().endpoint.clone(),
        recorded_at: at(seconds), receipt: digest("independent-link-capture"),
    }
}

#[test]
fn offline_plan_classifies_data_terms_and_robots_with_same_permissions() {
    let fixture = Fixture::one();
    let plan = plan(&fixture);
    let view = view(&fixture, &plan);
    assert_eq!(view.entries.len(), 3);
    assert!(view.entries.iter().all(|row| matches!(row.disposition, LinkDisposition::Attempt { .. })));
    assert_eq!(view.entries[0].target, EndpointTarget::Data);
    assert_eq!(view.entries[1].target, EndpointTarget::Terms);
    assert_eq!(view.entries[2].target, EndpointTarget::Robots);
}

#[test]
fn unapproved_archive_never_plans_even_policy_endpoint_probes() {
    let fixture = Fixture::many(&["ebb.archive"]);
    let plan = plan(&fixture);
    let view = view(&fixture, &plan);
    assert!(view.entries.iter().all(|row| matches!(row.disposition,
        LinkDisposition::Unattempted { refusal: SourceRefusal::TermsUnresolved })));
    let result = LinkCheckResult::transport_failure(observation(&view, EndpointTarget::Data, 0)).unwrap();
    assert!(matches!(plan.alert_for(&result, &fixture.catalog, &fixture.policy(), &fixture.context()),
        Ok(Projected::Visible(Err(HarvestError::Invalid { .. })))));
}

#[test]
fn cross_host_terms_need_independent_host_admission() {
    let fixture = Fixture::from_text(registry(&["fixture.one"], ROBOTS)
        .replace("https://example.invalid/terms", "https://policy.invalid/terms"), ROBOTS);
    let plan = plan(&fixture);
    let view = view(&fixture, &plan);
    assert!(matches!(view.entries[0].disposition, LinkDisposition::Attempt { .. }));
    assert!(matches!(view.entries[1].disposition,
        LinkDisposition::Unattempted { refusal: SourceRefusal::TermsUnresolved }));
    assert!(matches!(view.entries[2].disposition, LinkDisposition::Attempt { .. }));
}

#[test]
fn revalidated_plan_identity_accepts_its_result_after_time_advances() {
    let mut fixture = Fixture::one();
    let plan = plan(&fixture);
    let original = view(&fixture, &plan);
    fixture.set_time(1);
    let rechecked = view(&fixture, &plan);
    assert_eq!(rechecked, original);
    let result = LinkCheckResult::from_received_response(observation(&rechecked, EndpointTarget::Terms, 1),
        200, b"new policy body").unwrap();
    let alert = visible(plan.alert_for(&result, &fixture.catalog, &fixture.policy(), &fixture.context())).unwrap();
    assert_eq!(alert.plan, rechecked.fingerprint);
    assert_eq!(alert.recorded_at, at(1));
    assert_eq!(alert.reason, LinkAlertReason::TermsChanged);
    assert_eq!(alert.due_by, at(1 + 86_400));
}

#[test]
fn previously_permitted_plan_refuses_when_current_time_expires() {
    let mut fixture = Fixture::one();
    let plan = plan(&fixture);
    fixture.set_time(TERMS_REVIEW_SECONDS + 1);
    assert_eq!(refusal(plan.project(&fixture.catalog, &fixture.policy(), &fixture.context())), 340);
    let fresh = plan_from(&fixture);
    let fresh_view = view(&fixture, &fresh);
    assert!(fresh_view.entries.iter().all(|row| matches!(row.disposition,
        LinkDisposition::Unattempted { refusal: SourceRefusal::TermsUnresolved })));
}
fn plan_from(fixture: &Fixture) -> LinkCheckPlan { plan(fixture) }

#[test]
fn actual_terms_and_robots_hashes_drive_change_alerts() {
    let fixture = Fixture::one();
    let plan = plan(&fixture);
    let view = view(&fixture, &plan);
    for (target, original, changed, reason) in [
        (EndpointTarget::Terms, TERMS, b"changed terms".as_slice(), LinkAlertReason::TermsChanged),
        (EndpointTarget::Robots, ROBOTS, b"changed robots".as_slice(), LinkAlertReason::RobotsChanged),
    ] {
        let unchanged = LinkCheckResult::from_received_response(observation(&view, target, 0), 200, original).unwrap();
        assert_eq!(visible(plan.alert_for(&unchanged, &fixture.catalog, &fixture.policy(), &fixture.context())), None);
        let changed = LinkCheckResult::from_received_response(observation(&view, target, 0), 200, changed).unwrap();
        let alert = visible(plan.alert_for(&changed, &fixture.catalog, &fixture.policy(), &fixture.context())).unwrap();
        assert_eq!(alert.reason, reason);
        assert_eq!(alert.due_by, at(86_400));
    }
}

#[test]
fn transport_and_http_failures_produce_precise_twenty_four_hour_deadlines() {
    let fixture = Fixture::one();
    let plan = plan(&fixture);
    let view = view(&fixture, &plan);
    let failure = LinkCheckResult::transport_failure(observation(&view, EndpointTarget::Data, 0)).unwrap();
    let alert = visible(plan.alert_for(&failure, &fixture.catalog, &fixture.policy(), &fixture.context())).unwrap();
    assert_eq!(alert.reason, LinkAlertReason::TransportFailure);
    assert_eq!(alert.due_by, at(86_400));
    let failure = LinkCheckResult::from_received_response(observation(&view, EndpointTarget::Data, 0), 503, b"unavailable").unwrap();
    let alert = visible(plan.alert_for(&failure, &fixture.catalog, &fixture.policy(), &fixture.context())).unwrap();
    assert_eq!(alert.reason, LinkAlertReason::HttpStatus(503));
    assert_eq!(alert.due_by, at(86_400));
}

#[test]
fn result_binding_rejects_wrong_plan_endpoint_or_future_time() {
    let fixture = Fixture::one();
    let plan = plan(&fixture);
    let view = view(&fixture, &plan);
    for mutation in 0..3 {
        let mut row = observation(&view, EndpointTarget::Terms, 0);
        match mutation {
            0 => row.plan = digest("different-plan"),
            1 => row.endpoint = "https://example.invalid/other".into(),
            _ => row.recorded_at = at(1),
        }
        let result = LinkCheckResult::transport_failure(row).unwrap();
        assert!(matches!(plan.alert_for(&result, &fixture.catalog, &fixture.policy(), &fixture.context()),
            Ok(Projected::Visible(Err(HarvestError::Invalid { .. })))));
    }
}

#[test]
fn current_terms_change_cannot_hide_prior_attempt_alert_but_rights_revocation_can() {
    let mut fixture = Fixture::one();
    let plan = plan(&fixture);
    let view = view(&fixture, &plan);
    let result = LinkCheckResult::from_received_response(observation(&view, EndpointTarget::Terms, 0),
        200, b"changed terms").unwrap();
    fixture.replace_current(LICENCE, b"changed terms", ROBOTS);
    fixture.spec.epoch += 1;
    let alert = visible(plan.alert_for(&result, &fixture.catalog, &fixture.policy(), &fixture.context())).unwrap();
    assert_eq!(alert.reason, LinkAlertReason::TermsChanged);
    fixture.current_rights.clear();
    fixture.refresh_disclosure(2);
    assert!(matches!(plan.alert_for(&result, &fixture.catalog, &fixture.policy(), &fixture.context()),
        Err(ClaimError::Refused(refusal)) if refusal.code.number() == 344));
}

#[test]
fn result_hash_is_computed_and_invalid_status_or_missing_receipt_refuses() {
    let fixture = Fixture::one();
    let plan = plan(&fixture);
    let view = view(&fixture, &plan);
    let result = LinkCheckResult::from_received_response(observation(&view, EndpointTarget::Terms, 0), 200, TERMS).unwrap();
    assert_eq!(result.outcome(), &LinkCheckOutcome::Response { status: 200, sha256: fpline_core::hash::sha256_bytes(TERMS) });
    assert!(LinkCheckResult::from_received_response(observation(&view, EndpointTarget::Terms, 0), 99, TERMS).is_err());
    let mut no_receipt = observation(&view, EndpointTarget::Terms, 0);
    no_receipt.receipt = fpline_core::Digest::from_bytes([0; 32]);
    assert!(LinkCheckResult::transport_failure(no_receipt).is_err());
}
