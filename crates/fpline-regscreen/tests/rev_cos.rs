//! BD-081 source-bound revenue/COS regressions. Every selection comes from the
//! real immutable history types. Synthetic sources do not qualify a real filer.
#[path = "rev_cos/common.rs"]
mod common;
#[path = "rev_cos/cuts.rs"]
mod cuts;
use common::*;
use fpline_claim::*;
use fpline_claim::rate_basis::*;
use fpline_money::{Ccy, Money, MoneyPrecision};
use fpline_regscreen::rev_cos::*;
use fpline_time::{AvailabilityTime, TimeInterval};
use fpline_units::{Rational, hash};

fn negotiated(amount: Option<i128>) -> Vec<BasisPlan> {
    vec![planned("negotiated", RateBasisKind::Negotiated, amount)]
}
fn rewrite_handoff(value: &RateBasisHandoff, change: impl FnOnce(&mut RateBasisMovement, &mut Vec<RateBasisEvidence>)) -> RateBasisHandoff {
    let mut movement = value.movement().clone();
    let mut evidence = value.evidence().to_vec();
    change(&mut movement, &mut evidence);
    RateBasisHandoff::new(value.world().clone(), movement, value.cut().clone(), value.disposition().clone(), evidence).unwrap()
}

#[test]
fn filed_ratio_and_supported_negotiated_coverage_are_explained_without_an_index_finding() {
    for (revenue, expected) in [(84_000, Rational::new(21, 25).unwrap()), (83_500, Rational::new(167, 200).unwrap())] {
        let s = scenario(revenue, 100_000, negotiated(Some(revenue)));
        let view = s.view();
        assert_eq!(view.ratio(), &RevenueRatio::Exact(expected));
        assert_eq!(view.state(), RevenueCosState::ExplainedNonIndexed);
        assert_eq!(view.basis()[0].application, RevenueBasisApplication::ExcludedFromIndexRecipe);
        let coverage = view.coverage().as_ref().unwrap();
        assert_eq!(coverage.confirmed[&RateBasisKind::Negotiated].minor(), revenue);
        assert_eq!(coverage.confirmed_shares[&RateBasisKind::Negotiated], Rational::ONE);
        assert_eq!(coverage.unknown.minor(), 0);
        assert_eq!(view.inputs().revenue.as_ref().unwrap().fact().raw_token(), "synthetic source token revenue");
        assert_eq!(view.status(), "screen-only");
        assert_eq!(view.require_assured(), Err(RevenueCosError::ScreenOnly));
    }
}

#[test]
fn absent_basis_join_refuses_even_with_valid_filed_dollars() {
    let s = scenario(120_000, 100_000, vec![]);
    let error = s.calculate().unwrap_err();
    assert_eq!(error, RevenueCosError::RateBasisJoinMissing);
    assert_eq!(error.refusal_code(), Some(272));
}

#[test]
fn a_tariff_citation_does_not_imply_revenue_coverage() {
    let s = scenario(84_000, 100_000, negotiated(None));
    let view = s.view();
    assert_eq!(view.ratio(), &RevenueRatio::Exact(Rational::new(21, 25).unwrap()));
    assert_eq!(view.coverage(), &Err(RevenueCoverageUnavailable::NoUsableRevenueDeterminants));
    assert_eq!(view.state(), RevenueCosState::ReportOnly);
    assert_eq!(view.basis()[0].unavailable, Some(RevenueUnavailable::Absent));
}

#[test]
fn indexed_carrier_ratio_remains_a_report_only_diagnostic() {
    let s = scenario(200_000, 100_000, vec![planned("indexed", RateBasisKind::Index, Some(200_000))]);
    let view = s.view();
    assert_eq!(view.ratio(), &RevenueRatio::Exact(Rational::from_integer(2)));
    assert_eq!(view.state(), RevenueCosState::ReportOnly);
    assert_eq!(view.basis()[0].application, RevenueBasisApplication::IndexedMovementNeedsOwnScreen);
}

#[test]
fn mixed_items_and_midyear_basis_change_keep_separate_supported_scopes() {
    let mut first = planned("item-a-first", RateBasisKind::Negotiated, Some(30_000));
    first.item = "item-a"; first.period = TimeInterval::new(span().start(), july()).unwrap();
    let mut second = planned("item-a-second", RateBasisKind::Index, Some(20_000));
    second.item = "item-a"; second.period = TimeInterval::new(july(), span().end()).unwrap();
    let other = planned("item-b", RateBasisKind::Index, Some(40_000));
    let mut s = scenario(100_000, 80_000, vec![first, second, other]);
    let initial = s.view();
    let coverage = initial.coverage().as_ref().unwrap();
    assert_eq!(coverage.confirmed_shares[&RateBasisKind::Index], Rational::new(3, 5).unwrap());
    assert_eq!(coverage.confirmed_shares[&RateBasisKind::Negotiated], Rational::new(3, 10).unwrap());
    assert_eq!(coverage.unknown_share, Rational::new(1, 10).unwrap());
    assert_eq!(initial.state(), RevenueCosState::ReportOnly);
    s.inputs.basis.reverse();
    s.remap(|spec| spec.basis.reverse());
    assert_eq!(s.view(), initial);
}

#[test]
fn unknown_conflicted_and_unallocated_revenue_never_enter_confirmed_coverage() {
    let mut unknown = planned("unknown", RateBasisKind::Index, Some(20_000));
    unknown.disposition = RateBasisDisposition::Unresolved { reason: RateBasisUnresolvedReason::Unrecognized, detail: "source tag unrecognized".into() };
    let mut conflict = planned("conflict", RateBasisKind::Index, Some(10_000));
    conflict.disposition = RateBasisDisposition::Conflicted { reason: "unresolved source classifications".into() };
    let s = scenario(100_000, 100_000, vec![planned("known", RateBasisKind::Negotiated, Some(50_000)), unknown, conflict]);
    let view = s.view();
    let coverage = view.coverage().as_ref().unwrap();
    assert_eq!(coverage.confirmed_shares[&RateBasisKind::Negotiated], Rational::new(1, 2).unwrap());
    assert_eq!(coverage.conflicted_share, Rational::new(1, 10).unwrap());
    assert_eq!(coverage.unknown_share, Rational::new(2, 5).unwrap());
    assert_eq!(view.state(), RevenueCosState::ReportOnly);
    assert!(view.basis().iter().any(|row| row.application == RevenueBasisApplication::Conflicted));
    assert!(view.basis().iter().any(|row| row.application == RevenueBasisApplication::Unresolved));
}

#[test]
fn overlapping_revenue_scopes_are_rejected_even_when_their_source_cells_differ() {
    let s = scenario(100, 100, vec![planned("a", RateBasisKind::Index, Some(50)), planned("b", RateBasisKind::Negotiated, Some(50))]);
    let mut spec = s.mapping.spec().clone();
    spec.basis[1].handoff = rewrite_handoff(&spec.basis[1].handoff, |movement, _|
        movement.service_or_tariff_item = RateBasisService::TariffItem("a".into()));
    assert!(matches!(RevenueCosMapping::from_admitted(spec), Err(RevenueCosError::SupportMismatch("overlapping movement revenue scopes"))));
}

#[test]
fn an_all_customer_scope_cannot_double_count_a_specific_customer() {
    let s = scenario(100, 100, vec![planned("a", RateBasisKind::Index, Some(50)), planned("b", RateBasisKind::Negotiated, Some(50))]);
    let mut spec = s.mapping.spec().clone();
    spec.basis[1].handoff = rewrite_handoff(&spec.basis[1].handoff, |movement, _| {
        movement.service_or_tariff_item = RateBasisService::TariffItem("a".into());
        movement.customer_scope = RateBasisCustomerScope::Specific("customer-one".into());
    });
    assert!(matches!(RevenueCosMapping::from_admitted(spec), Err(RevenueCosError::SupportMismatch(_))));
    let mut spec = s.mapping.spec().clone();
    spec.basis[1].handoff = rewrite_handoff(&spec.basis[1].handoff, |movement, _|
        movement.service_or_tariff_item = RateBasisService::Service("broad service label".into()));
    assert!(matches!(RevenueCosMapping::from_admitted(spec), Err(RevenueCosError::SupportMismatch(_))));
}

#[test]
fn totals_cannot_be_reused_as_movement_revenue_determinants() {
    let s = scenario(100, 100, negotiated(Some(100)));
    for binding in [&s.mapping.spec().revenue, &s.mapping.spec().filed_cos] {
        let mut spec = s.mapping.spec().clone();
        spec.basis[0].revenue = Some(binding.clone());
        assert!(matches!(RevenueCosMapping::from_admitted(spec), Err(RevenueCosError::SupportMismatch(_))));
    }
}

#[test]
fn coverage_cannot_exceed_the_filed_revenue_or_hide_negative_determinants() {
    let s = scenario(100, 100, vec![planned("a", RateBasisKind::Index, Some(60)), planned("b", RateBasisKind::Negotiated, Some(50))]);
    assert_eq!(s.calculate().unwrap_err(), RevenueCosError::RevenueCoverageExceedsTotal);
    let s = scenario(100, 100, negotiated(Some(-1)));
    assert_eq!(s.view().coverage(), &Err(RevenueCoverageUnavailable::NegativeRevenueDeterminant));
}

#[test]
fn full_width_money_ratios_and_coverage_do_not_overflow_intermediate_sums() {
    let maximum = i128::MAX;
    let half = maximum / 2;
    let s = scenario(maximum, maximum, vec![planned("a", RateBasisKind::Negotiated, Some(half)),
        planned("b", RateBasisKind::Negotiated, Some(maximum - half))]);
    let view = s.view();
    assert_eq!(view.ratio(), &RevenueRatio::Exact(Rational::ONE));
    assert_eq!(view.coverage().as_ref().unwrap().confirmed[&RateBasisKind::Negotiated].minor(), maximum);
    assert_eq!(view.state(), RevenueCosState::ExplainedNonIndexed);
}

#[test]
fn absent_nil_withdrawn_and_unknown_accuracy_are_typed_unavailable_inputs() {
    for value in [FilingValue::nil(scope("not-reported")), FilingValue::withdrawn(scope("issuer-withdrawal")),
        money(0).with_xbrl_accuracy(FilingAccuracy::from_xbrl(None, Some("0")).unwrap()).unwrap()] {
        let s = scenario_with(value, money(100), negotiated(None), |_, _, _| {});
        let view = s.view();
        assert!(matches!(view.ratio(), RevenueRatio::Undecidable { revenue: Some(_), filed_cos: None, zero_denominator: false }));
        assert_eq!(view.state(), RevenueCosState::Undecidable);
    }
    let mut s = scenario(100, 100, negotiated(None));
    s.inputs.filed_cos = None;
    assert!(matches!(s.view().ratio(), RevenueRatio::Undecidable { revenue: None, filed_cos: Some(RevenueUnavailable::Absent), zero_denominator: false }));
}

#[test]
fn zero_denominators_are_undecidable_and_real_zero_or_negative_revenue_is_retained() {
    let s = scenario(100, 0, negotiated(None));
    assert!(matches!(s.view().ratio(), RevenueRatio::Undecidable { zero_denominator: true, .. }));
    for amount in [0, -100] {
        let s = scenario(amount, 100, negotiated(None));
        assert_eq!(s.view().ratio(), &RevenueRatio::Exact(Rational::from_integer(amount / 100)));
        assert_eq!(s.view().coverage(), &Err(RevenueCoverageUnavailable::NonpositiveRevenue));
    }
    let s = scenario(100, -100, negotiated(Some(100)));
    assert_eq!(s.view().ratio(), &RevenueRatio::Exact(Rational::from_integer(-1)));
    assert_eq!(s.view().state(), RevenueCosState::ReportOnly);
}

#[test]
fn source_amount_precision_is_retained_without_changing_the_exact_ratio() {
    let amount = Money::with_precision(Ccy::Usd, 84_000, MoneyPrecision { scale: 5, source_scale: 5, reporting_scale: 0 }).unwrap();
    let s = scenario_with(FilingValue::money(amount), money(100_000), negotiated(None), |_, _, _| {});
    let view = s.view();
    assert_eq!(view.ratio(), &RevenueRatio::Exact(Rational::new(21, 25).unwrap()));
    assert_eq!(view.inputs().revenue.as_ref().unwrap().fact().value().exact_money().unwrap().0, amount);
}

#[test]
fn currency_quantity_and_same_policy_but_different_issuer_vintage_refuse() {
    let cad = scenario_with(FilingValue::money(Money::new(Ccy::Cad, 100)), money(100), negotiated(None), |_, _, _| {});
    assert_eq!(cad.calculate().unwrap_err(), RevenueCosError::CurrencyMismatch);
    let date = FilingValue::date_support(FilingDateSupport::Single(fpline_time::CivilDate::new(2025, 1, 1).unwrap())).unwrap();
    let date = scenario_with(date, money(100), negotiated(None), |_, _, _| {});
    assert_eq!(date.calculate().unwrap_err(), RevenueCosError::UndeclaredUnit);
    let mut mixed = scenario(100, 100, negotiated(None));
    let other_filing = scenario_for("different-issuer-filing", money(100), money(100), negotiated(None), |_, _, _| {});
    mixed.inputs.filed_cos = other_filing.inputs.filed_cos;
    assert!(matches!(mixed.calculate(), Err(RevenueCosError::SupportMismatch("filed revenue/COS issuer vintage"))));
}

#[test]
fn role_substitution_parser_scope_and_period_changes_are_not_accepted() {
    let mut s = scenario(100, 100, negotiated(None));
    s.inputs.revenue = s.inputs.filed_cos.clone();
    assert_eq!(s.calculate().unwrap_err(), RevenueCosError::SchemaDrift);
    let mut s = scenario(100, 100, negotiated(None));
    s.remap(|spec| spec.revenue.extraction.parser_version = scope("different-parser"));
    assert_eq!(s.calculate().unwrap_err(), RevenueCosError::SchemaDrift);
    let mut s = scenario(100, 100, negotiated(None));
    s.remap(|spec| spec.scope.principal = scope("different-original-decider"));
    assert!(matches!(s.calculate(), Err(RevenueCosError::SupportMismatch(_))));
    let s = scenario(100, 100, negotiated(None));
    let mut spec = s.mapping.spec().clone();
    spec.revenue.cell.period = FilingPeriod::Duration(fpline_cos::annual_period(2024, 0).unwrap());
    assert!(matches!(RevenueCosMapping::from_admitted(spec), Err(RevenueCosError::SupportMismatch(_))));
}

#[test]
fn language_scoped_text_cells_cannot_supply_any_monetary_role() {
    let source = scenario(100, 100, negotiated(Some(100)));
    for language in ["en", "fr-ca"] {
        for role in 0..3 {
            let mut spec = source.mapping.spec().clone();
            let binding = match role {
                0 => &mut spec.revenue,
                1 => &mut spec.filed_cos,
                _ => spec.basis[0].revenue.as_mut().unwrap(),
            };
            binding.cell.locator = FilingLocator::XbrlText {
                element: FilingQName {
                    namespace: "urn:ferc:form6".into(), local_name: "RevenueCaption".into(),
                },
                context: "annual".into(), dimensions: Default::default(), language: language.into(),
            };
            assert_eq!(RevenueCosMapping::from_admitted(spec).unwrap_err(), RevenueCosError::UndeclaredUnit);
        }
    }
}

#[test]
fn missing_legal_sources_and_substituted_clauses_fail_the_basis_join() {
    let mut s = scenario(100, 100, negotiated(None));
    s.inputs.basis[0].legal_sources.clear();
    assert_eq!(s.calculate().unwrap_err(), RevenueCosError::RateBasisJoinMissing);
    let mut s = scenario(100, 100, negotiated(None));
    s.remap(|spec| spec.basis[0].clauses[0].locator = "different clause".into());
    assert!(matches!(s.calculate(), Err(RevenueCosError::SupportMismatch("basis exact clause payload"))));
    let mut s = scenario(100, 100, negotiated(None));
    s.remap(|spec| spec.basis[0].clauses[0].text_sha256 = SourceSha256::parse_hex(
        "88d4266fd4e6338d13b845fcf289579d209c897823b9217da3e161936f031589").unwrap());
    assert!(matches!(s.calculate(), Err(RevenueCosError::SupportMismatch("basis exact clause payload"))));
    let mut s = scenario(100, 100, negotiated(None));
    s.remap(|spec| spec.basis[0].handoff = rewrite_handoff(&spec.basis[0].handoff, |_, evidence|
        evidence[0].source_digest = RateBasisSourceDigest::Blake3(hash(b"unrelated legal body"))));
    assert!(matches!(screen(&s.mapping, &s.inputs, &Label::public(), &s.reader.context()).unwrap(), Projected::NotFound));
}

#[test]
fn original_status_witness_and_source_vintage_are_bound() {
    for mutate in [0, 1] {
        let mut s = scenario(100, 100, negotiated(None));
        s.remap(|spec| spec.basis[0].handoff = rewrite_handoff(&spec.basis[0].handoff, |_, evidence| {
            if mutate == 0 { evidence[0].receipt_digest = hash(b"different selected witness"); }
            else { evidence[0].source_vintage = "v2".into(); }
        }));
        assert!(matches!(s.calculate(), Err(RevenueCosError::SupportMismatch(_))));
    }
}

#[test]
fn later_mapping_admission_cannot_enter_an_earlier_decision() {
    let mut s = scenario(100, 100, negotiated(None));
    s.remap(|spec| spec.admission.available_to_decider = AvailabilityTime::at(cut().at().checked_add_seconds(1).unwrap()));
    assert_eq!(s.calculate().unwrap_err(), RevenueCosError::AvailabilityLookahead);
}

#[test]
fn current_rights_are_rechecked_before_calculation_and_every_cached_projection() {
    let s = scenario(100, 100, negotiated(None));
    let calculation = s.calculate().unwrap();
    let revoked = reader(true, false);
    assert!(matches!(calculation.project(&revoked.context()),
        Err(ClaimError::Refused(Refusal { code: RefusalCode::GrantConditionsExceeded, .. }))));
    assert!(matches!(screen(&s.mapping, &s.inputs, &Label::public(), &revoked.context()),
        Err(ClaimError::Refused(Refusal { code: RefusalCode::GrantConditionsExceeded, .. }))));
    assert!(!format!("{calculation:?}").contains("C000001"));
}

#[test]
fn legal_source_restrictions_survive_cached_reads_and_cover_unquantified_rows() {
    let mut plan = planned("restricted-basis", RateBasisKind::Negotiated, None);
    plan.confidential = true;
    let s = scenario(100, 100, vec![plan]);
    let calculation = s.calculate().unwrap();
    let no_entitlement = reader(false, true);
    assert!(hidden(calculation.project(&no_entitlement.context()).unwrap()));
}

#[test]
fn missing_amounts_do_not_erase_the_declared_source_permissions() {
    let mut s = scenario(100, 100, negotiated(None));
    s.inputs.revenue = None;
    s.inputs.filed_cos = None;
    let revoked = reader(true, false);
    assert!(matches!(screen(&s.mapping, &s.inputs, &Label::public(), &revoked.context()),
        Err(ClaimError::Refused(Refusal { code: RefusalCode::GrantConditionsExceeded, .. }))));
    s.remap(|spec| spec.admission.restrictions.rights = RightsManifest::new([]).unwrap());
    assert!(hidden(screen(&s.mapping, &s.inputs, &Label::public(), &s.reader.context()).unwrap()));
}

#[test]
fn source_only_authorization_is_not_an_artifact_or_public_export_grant() {
    let mut s = scenario(100, 100, negotiated(None));
    let calculation = s.calculate().unwrap();
    s.reader.usage.form = DisclosureForm::Artifact;
    assert!(matches!(calculation.project(&s.reader.context()),
        Err(ClaimError::Refused(Refusal { code: RefusalCode::GrantConditionsExceeded, .. }))));
    s.reader.usage.form = DisclosureForm::TypedValue;
    s.reader.viewer = ViewerContext::from_resolved(world(), Recipient::Public, scope("rev-cos-review"), cut().at());
    assert!(hidden(calculation.project(&s.reader.context()).unwrap()));
}

#[test]
fn duplicate_input_rows_are_refused_and_original_basis_tags_change_identity() {
    let mut s = scenario(100, 100, negotiated(None));
    s.inputs.basis.push(s.inputs.basis[0].clone());
    assert_eq!(s.calculate().unwrap_err(), RevenueCosError::Conflicted);
    let mut s = scenario(100, 100, negotiated(None));
    let before = s.view();
    s.remap(|spec| spec.basis[0].handoff = rewrite_handoff(&spec.basis[0].handoff, |_, evidence|
        evidence[0].original_tag = Some("different original source tag".into())));
    let after = s.view();
    assert_eq!(before.ratio(), after.ratio());
    assert_ne!(before.fingerprint(), after.fingerprint());
}

#[test]
fn authority_less_blake3_citations_cannot_bypass_source_disclosure() {
    for disposition in [
        RateBasisDisposition::Unresolved { reason: RateBasisUnresolvedReason::Unavailable, detail: "source not admitted".into() },
        RateBasisDisposition::Conflicted { reason: "source classifications conflict".into() },
    ] {
        let mut plan = planned("unbound-source", RateBasisKind::Index, None);
        plan.disposition = disposition;
        let mut s = scenario(100, 100, vec![plan]);
        s.remap(|spec| {
            spec.basis[0].handoff = rewrite_handoff(&spec.basis[0].handoff, |_, evidence| {
                evidence[0].authority = None;
                evidence[0].source_digest = RateBasisSourceDigest::Blake3(hash(b"unbound private evidence"));
                evidence[0].original_tag = Some("private source tag".into());
            });
            spec.basis[0].clauses.clear();
        });
        s.inputs.basis[0].legal_sources.clear();
        assert!(matches!(screen(&s.mapping, &s.inputs, &Label::public(), &s.reader.context()).unwrap(), Projected::NotFound));
    }
}

#[test]
fn matching_blake3_body_citations_use_the_actual_selected_legal_source() {
    let mut s = scenario(100, 100, negotiated(Some(100)));
    let body = s.inputs.basis[0].legal_sources[0].segments()[0].view().id().digest();
    s.remap(|spec| spec.basis[0].handoff = rewrite_handoff(&spec.basis[0].handoff, |_, evidence|
        evidence[0].source_digest = RateBasisSourceDigest::Blake3(body)));
    let view = s.view();
    assert_eq!(view.ratio(), &RevenueRatio::Exact(Rational::ONE));
    assert_eq!(view.state(), RevenueCosState::ExplainedNonIndexed);
}

#[test]
fn matching_blake3_body_citations_recheck_hidden_sources_before_diagnostics() {
    let mut plan = planned("restricted-blake3", RateBasisKind::Negotiated, None);
    plan.confidential = true;
    let mut s = scenario(100, 100, vec![plan]);
    let body = s.inputs.basis[0].legal_sources[0].segments()[0].view().id().digest();
    s.remap(|spec| spec.basis[0].handoff = rewrite_handoff(&spec.basis[0].handoff, |_, evidence|
        evidence[0].source_digest = RateBasisSourceDigest::Blake3(body)));
    let calculation = s.calculate().unwrap();
    let denied = reader(false, true);
    assert!(hidden(calculation.project(&denied.context()).unwrap()));
    // Even a semantic error cannot expose restricted evidence to this reader.
    s.remap(|spec| spec.basis[0].clauses[0].locator = "wrong selected clause".into());
    assert!(hidden(screen(&s.mapping, &s.inputs, &Label::public(), &denied.context()).unwrap()));
}
