//! Exact private opening, source extraction and pinned-history replay before paired scoring.
#[path = "common/verified.rs"]
mod verified;

use fpline_core::hash::{Digest, hash};
use fpline_forecast::population::State;
use fpline_forecast::resolved_score::{
    ForecastResolutionRule, RESOLUTION_RULE_PREFIX, ResolutionVintage,
    verify_forecast_score,
};
use fpline_forecast::{ForecastEstimand, LedgerForecastError, ResolutionDisposition};
use verified::Case;

#[test]
fn replay_scores_the_original_law_and_original_capture() {
    let candidate = Case::binary("event-A", "candidate", 0.75, true);
    let reference = Case::binary("event-A", "reference", 0.5, true);
    let a = candidate.verify().unwrap();
    let b = reference.verify().unwrap();
    assert_eq!(a.resolution().primary_score.as_ref().unwrap().loss().finite().unwrap().get(), 0.0625);
    assert_eq!(b.resolution().primary_score.as_ref().unwrap().loss().finite().unwrap().get(), 0.25);
    assert_eq!(a.target_rule_digest(), candidate.rule.digest());
    assert_eq!(a.target_rule_digest(), b.target_rule_digest());
    assert_eq!(a.observation_digest(), b.observation_digest());
    assert_eq!(a.outcome_source(), hash(b"yes"));
    assert_eq!(a.resolved_vintage(), "2027-release-1");
    assert_eq!(a.disclosure_proof(), hash(b"first publication search"));
    assert_eq!(a.effective_disposition(), &ResolutionDisposition::Counted);
    assert!(a.prospective());
    assert_eq!(a.eligibility().state(), State::Counted);
    assert_eq!(a.eligibility().reason(), None);
    assert_eq!(a.eligibility().authentication(), "independently_verified");
    assert!(a.eligibility().admissible());
    assert_eq!(a.history_tip(), a.resolution().resolution_digest);
    assert_ne!(a.resolution().resolution_digest, b.resolution().resolution_digest);
    let different = Case::binary("event-A", "candidate", 0.75, false).verify().unwrap();
    assert_ne!(a.observation_digest(), different.observation_digest());
}

#[test]
fn the_single_registration_field_freezes_the_complete_recoverable_rule() {
    let case = Case::binary("event-A", "candidate", 0.75, true);
    let binding = &case.registration.disclosure_search_rule;
    let decoded = ForecastResolutionRule::from_registration_binding(binding).unwrap();
    assert_eq!(decoded, case.rule);
    assert_eq!(decoded.registration_binding(), *binding);
    assert!(decoded.validate(&case.registration).is_ok());
    // The governed filing sources do not include an artificial policy object.
    assert_eq!(case.registration.source_digests, vec![hash(b"pre-cohort synthetic climatology inputs")]);

    let alternatives: Vec<fn(&mut ForecastResolutionRule)> = vec![
        |r| r.source_policy = hash(b"new reader"),
        |r| r.time_policy = hash(b"new timing authority"),
        |r| r.information_cutoff_unix_secs += 1,
        |r| r.first_disclosure_search = "only the later mirror".into(),
        |r| r.target.vintage = ResolutionVintage::Named("amended".into()),
        |r| r.target.target_end_exclusive += 1,
        |r| r.target.source_locator = "fixture:alternate".into(),
    ];
    for change in alternatives {
        let mut changed = decoded.clone();
        change(&mut changed);
        let roundtrip = ForecastResolutionRule::from_registration_binding(&changed.registration_binding()).unwrap();
        assert_eq!(changed, roundtrip);
        assert_ne!(changed.digest(), decoded.digest());
        assert_eq!(changed.validate(&case.registration), Err(LedgerForecastError::CommitmentMismatch));
    }
}

#[test]
fn corrupt_ambiguous_or_oversized_rule_encodings_fail_closed() {
    let case = Case::binary("event-A", "candidate", 0.75, true);
    let binding = case.rule.registration_binding();
    let (_, hex) = binding.split_once(':').unwrap();
    for invalid in [
        "legacy search description".to_string(),
        format!("{RESOLUTION_RULE_PREFIX}{}", hex.to_uppercase()),
        format!("{binding}00"), format!("{binding}f"), format!("{}zz", &binding[..binding.len()-2]),
        format!("{RESOLUTION_RULE_PREFIX}{}", "00".repeat(32769)),
        binding[..binding.len()-2].to_string(),
    ] {
        assert!(ForecastResolutionRule::from_registration_binding(&invalid).is_err());
    }
    let mut invalid_rules = Vec::new();
    let mut rule = case.rule.clone();
    rule.target.vintage = ResolutionVintage::Named(" ".into());
    invalid_rules.push(rule);
    let mut rule = case.rule.clone();
    rule.information_cutoff_unix_secs = rule.target.target_start;
    invalid_rules.push(rule);
    let mut rule = case.rule.clone();
    rule.source_policy = Digest::from_bytes([0;32]);
    invalid_rules.push(rule);
    let mut rule = case.rule.clone();
    rule.target.source_locator = "x".repeat(4097);
    invalid_rules.push(rule);
    for invalid in invalid_rules {
        assert!(invalid.validate_fields().is_err());
        assert!(ForecastResolutionRule::from_registration_binding(&invalid.registration_binding()).is_err());
    }
}

#[test]
fn altered_opening_foreign_source_and_policy_substitution_do_not_score() {
    let original = Case::binary("event-A", "candidate", 0.75, true);
    let mut replay = original.replay();
    replay.source_bytes = b"no";
    assert!(verify_forecast_score(replay, &original.owner).is_err());

    let mut foreign = Case::binary("event-A", "candidate", 0.75, true);
    foreign.owner.target.target_end_exclusive += 86400;
    assert!(matches!(foreign.verify(), Err(LedgerForecastError::OutcomeLawMismatch(_))));
    let mut policy = Case::binary("event-A", "candidate", 0.75, true);
    policy.owner.time_policy = hash(b"different verifier");
    assert_eq!(policy.verify().unwrap_err().refusal_code(), 608);
    let mut policy = Case::binary("event-A", "candidate", 0.75, true);
    policy.owner.source_policy = hash(b"different source mapping");
    assert_eq!(policy.verify().unwrap_err().refusal_code(), 608);

    let alternate = Case::binary("event-A", "candidate", 0.01, true);
    let mut replay = original.replay();
    replay.registration = &alternate.registration;
    assert_eq!(verify_forecast_score(replay, &original.owner).unwrap_err(), LedgerForecastError::CommitmentMismatch);
    let mut causal = original.registration.clone();
    causal.estimand = ForecastEstimand::Interventional;
    assert_eq!(original.rule.validate(&causal), Err(LedgerForecastError::EstimandEvidenceRequired));
}

#[test]
fn only_independently_supported_strict_precedence_is_counted() {
    let mut example = Case::binary("event-A", "candidate", 0.75, true);
    example.owner.receipt_early = example.rule.information_cutoff_unix_secs;
    assert_eq!(example.verify().unwrap_err().refusal_code(), 608);
    example.owner.receipt_early = 999;
    example.owner.receipt_late = example.owner.first_release;
    assert!(matches!(example.verify(), Err(LedgerForecastError::LateRegistration { .. })));
    example.owner.receipt_late = example.rule.target.target_start;
    let uncertain = example.verify().unwrap();
    assert!(matches!(uncertain.effective_disposition(), ResolutionDisposition::Withheld { .. }));
    assert!(!uncertain.prospective());
    assert_eq!(uncertain.eligibility().state(), State::Excluded);
    assert!(!uncertain.eligibility().admissible());
    assert_eq!(uncertain.receipt_latest_unix_secs(), example.rule.target.target_start);
    let nowcast = Case::binary("event-A", "candidate", 0.75, true).at_receipt(2000).verify().unwrap();
    assert_eq!(nowcast.effective_disposition(), &ResolutionDisposition::Nowcast);
    assert_eq!(nowcast.eligibility().state(), State::Nowcast);
    assert!(nowcast.eligibility().admissible());
    assert!(!nowcast.prospective());
    assert!(nowcast.resolution().primary_score.is_some());

    // The legacy imprint check alone cannot admit a valid-looking timestamp.
    let mut forged = Case::binary("event-A", "candidate", 0.75, true);
    forged.receipt.receipt_unix_secs = 900;
    assert_eq!(forged.verify().unwrap_err().refusal_code(), 608);
    assert!(forged.receipt.validate_for(&forged.commitment).is_ok());
}

#[test]
fn historical_exclusions_are_replayed_against_the_authoritative_tip() {
    let mut case = Case::binary("event-A", "candidate", 0.75, true).exclude("early mirror").exclude("timing audit");
    let verified = case.verify().unwrap();
    assert_eq!(verified.resolution().disposition, ResolutionDisposition::Counted);
    assert!(verified.resolution().primary_score.is_some());
    assert_eq!(verified.effective_disposition(), &ResolutionDisposition::Uncounted { reason: "timing audit".into() });
    assert!(!verified.prospective());
    assert_eq!(verified.eligibility().state(), State::Excluded);
    assert_eq!(verified.eligibility().refusal_code(), None);
    assert_eq!(verified.history_anchor(), hash(b"comparison cut"));
    assert_eq!(verified.history_tip(), case.owner.history.effective_tip);
    case.owner.history.corrections.pop();
    assert_eq!(case.verify().unwrap_err(), LedgerForecastError::ReceiptBindingMismatch);

    let mut upgraded = Case::binary("event-A", "candidate", 0.75, true).exclude("early mirror");
    upgraded.owner.history.corrections[0].new_disposition = ResolutionDisposition::Counted;
    assert_eq!(upgraded.verify().unwrap_err().refusal_code(), 608);
    let mut unrelated = Case::binary("event-A", "candidate", 0.75, true);
    unrelated.owner.history.original_resolution = hash(b"other original");
    assert_eq!(unrelated.verify().unwrap_err(), LedgerForecastError::ReceiptBindingMismatch);
}

#[test]
fn shared_source_void_binds_the_original_failure_and_has_no_numeric_loss() {
    let void = Case::binary("event-A", "candidate", 0.75, true).source_void("provider withdrew release");
    let observed = void.verify().unwrap();
    assert!(matches!(observed.effective_disposition(), ResolutionDisposition::Void { .. }));
    assert!(observed.resolution().primary_score.is_none());
    assert_eq!(observed.outcome_source(), hash(b"void:provider withdrew release"));
    let reference = Case::binary("event-A", "reference", 0.5, true).source_void("provider withdrew release");
    assert_eq!(reference.verify().unwrap().observation_digest(), observed.observation_digest());
    let mut bad_cut = reference.replay();
    bad_cut.history_anchor = hash(b"new evaluation cut");
    assert!(verify_forecast_score(bad_cut, &reference.owner).is_err());
}
