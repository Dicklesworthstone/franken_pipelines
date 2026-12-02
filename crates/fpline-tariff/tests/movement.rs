//! Real LegalHistory interval inputs exercise the movement adapter. Numerical
//! examples below are synthetic/specification regressions, not captured notice
//! evidence, legal conclusions, production qualification or KA-RB-02 results.
mod movement_common;
use movement_common::*;
use fpline_claim::*;
use fpline_claim::rate_basis::*;
use fpline_tariff::*;
use fpline_time::AvailabilityTime;
use fpline_units::{BasisDefinition, BasisRow, Digest, LiqBasis};

#[test]
fn the_indexed_ceiling_uses_the_prior_ceiling_and_retains_the_filed_rate_separately() {
    let f = fixture();
    let result = view(&f);
    // BD-089's numerical example: 1.3906 * 1.019976 rounds to 1.4184 USD/bbl.
    // The separately filed 0.3200 rate must never become the indexed base.
    assert_eq!(result.prior_ceiling.as_ref().unwrap().units(), 13_906);
    assert_eq!(result.prior_filed_rate.as_ref().unwrap().units(), 3_200);
    assert_eq!(result.proposed_rate.as_ref().unwrap().units(), 3_200);
    assert_eq!(result.calculation.as_ref().unwrap().single_value().unwrap().units(), 14_184);
    assert_eq!(result.comparison, CeilingComparison::WithinCeiling);
    assert!(!result.legal_statuses.is_empty());
    assert_eq!(result.cut, cut());
    assert_eq!(result.movement, *f.spec.basis.handoff.movement());
    assert!(matches!(result.require_assured(), Err(MovementError::ScreenOnly)));
}

#[test]
fn the_exact_notice_multiplier_is_material_to_the_computed_ceiling_and_identity() {
    let original = fixture();
    let first = view(&original);
    let mut changed = fixture();
    let movement = changed.spec.basis.handoff.movement().clone();
    changed.spec.notice = Some(notice(&movement, 1_014_290, &changed.reader));
    changed.spec.notice.as_mut().unwrap().admission.witness = digest("different admitted extraction");
    let second = view(&changed);
    assert_eq!(first.calculation.as_ref().unwrap().single_value().unwrap().units(), 14_184);
    assert_eq!(second.calculation.as_ref().unwrap().single_value().unwrap().units(), 14_105);
    assert_ne!(first.fingerprint, second.fingerprint);
}

#[test]
fn index_notice_identity_year_and_source_binding_cannot_be_substituted() {
    assert!(view(&fixture()).require_ceiling_rules().is_ok());
    let mut missing = fixture();
    missing.spec.notice = None;
    assert_eq!(error(&missing).refusal_code(), Some(221));
    for field in 0..5 {
        let mut f = fixture();
        let notice = f.spec.notice.as_mut().unwrap();
        match field {
            0 => notice.index_year = YEAR - 1,
            1 => notice.accession = scope("different-accession"),
            2 => notice.version = scope("amended-notice"),
            3 => notice.multiplier = NoticeMultiplier::from_decimal(1_019_976, 6,
                SourceIdentity::new(format!("{}/{}", notice.accession, notice.version),
                    digest("not the selected notice")).unwrap()).unwrap(),
            _ => notice.multiplier = NoticeMultiplier::from_decimal(1_019_976, 6,
                SourceIdentity::new("different-accession/v1", notice.selection.fingerprint()).unwrap()).unwrap(),
        }
        let _ = error(&f);
    }
}

#[test]
fn notice_extraction_admission_must_be_real_nonzero_and_available_at_the_shared_cut() {
    assert!(view(&fixture()).require_ceiling_rules().is_ok());
    for field in 0..4 {
        let mut f = fixture();
        let admission = &mut f.spec.notice.as_mut().unwrap().admission;
        match field {
            0 => admission.sequence = cut().sequence() + 1,
            1 => admission.available_to_decider = AvailabilityTime::at(cut().at().checked_add_seconds(1).unwrap()),
            2 => admission.sequence = 0,
            _ => admission.witness = Digest::from_bytes([0; 32]),
        }
        let rejected = error(&f);
        if field < 2 { assert_eq!(rejected.refusal_code(), Some(208)); }
    }
}

#[test]
fn caller_roles_cannot_turn_a_filed_rate_into_a_ceiling_or_an_order() {
    assert!(view(&fixture()).require_ceiling_rules().is_ok());
    let mut ceiling_from_rate = fixture();
    if let MovementCeilingSeed::Indexed { prior_ceiling, prior_rate, .. } = &mut ceiling_from_rate.spec.seed {
        *prior_ceiling = Box::new(prior_rate.clone());
    } else { panic!("indexed fixture required"); }
    let _ = error(&ceiling_from_rate);

    let mut rate_from_ceiling = fixture();
    if let MovementCeilingSeed::Indexed { prior_ceiling, prior_rate, .. } = &mut rate_from_ceiling.spec.seed {
        *prior_rate = prior_ceiling.as_ref().clone();
    } else { panic!("indexed fixture required"); }
    let _ = error(&rate_from_ceiling);

    let mut floor_from_rate = fixture();
    floor_from_rate.spec.grandfathered_floor = floor_from_rate.spec.proposed_rate.clone();
    let _ = error(&floor_from_rate);
}

#[test]
fn unresolved_basis_and_filed_authority_never_gain_operative_status() {
    let mut unresolved = fixture();
    let handoff = &unresolved.spec.basis.handoff;
    unresolved.spec.basis.handoff = RateBasisHandoff::new(handoff.world().clone(),
        handoff.movement().clone(), handoff.cut().clone(),
        RateBasisDisposition::Unresolved { reason: RateBasisUnresolvedReason::Unrecognized,
            detail: "synthetic unsupported source basis".into() },
        handoff.evidence().to_vec()).unwrap();
    assert_eq!(error(&unresolved).refusal_code(), Some(272));

    let mut filed = fixture();
    let movement = filed.spec.basis.handoff.movement().clone();
    filed.spec.basis = basis("filed-current-basis", RateBasisKind::Index, &movement,
        LegalStatus::Filed, RightsManifest::default(), &filed.reader);
    assert_eq!(error(&filed).refusal_code(), Some(222),
        "an operative handoff assertion cannot promote its actual Filed LegalFact");

    let mut proposed = fixture();
    mutate_basis_evidence(&mut proposed.spec.basis, |citations|
        citations[0].authority.as_mut().unwrap().status = RateBasisAuthorityStatus::Proposed);
    assert_eq!(error(&proposed).refusal_code(), Some(222));
}

#[test]
fn basis_citations_are_bound_to_actual_selected_status_witnesses_and_versions() {
    assert!(view(&fixture()).require_ceiling_rules().is_ok());
    for field in 0..4 {
        let mut f = fixture();
        mutate_basis_evidence(&mut f.spec.basis, |citations| match field {
            0 => citations[0].receipt_digest = digest("invented status witness"),
            1 => citations[0].source_vintage = "another-version".into(),
            2 => citations[0].locator = Some("another source clause".into()),
            _ => citations[0].source_digest = RateBasisSourceDigest::Blake3(digest("unselected bytes")),
        });
        let _ = error(&f);
    }
}

#[test]
fn movement_coordinates_and_knowledge_cuts_cannot_be_rebound() {
    assert!(view(&fixture()).require_ceiling_rules().is_ok());
    for field in 0..4 {
        let mut f = fixture();
        let rate = f.spec.proposed_rate.as_mut().unwrap();
        match field {
            0 => rate.movement.carrier = "C001061".into(),
            1 => rate.movement.origin = "PT-OtherOrigin".into(),
            2 => rate.movement.service_or_tariff_item = RateBasisService::Service("Item 12".into()),
            _ => rate.movement.customer_scope = RateBasisCustomerScope::Specific("another shipper".into()),
        }
        let _ = error(&f);
    }
    let mut f = fixture();
    let old = &f.spec.basis.handoff;
    let mut different_cut = old.cut().clone();
    different_cut.anchor = "anc_other".parse().unwrap();
    f.spec.basis.handoff = RateBasisHandoff::new(old.world().clone(), old.movement().clone(),
        different_cut, old.disposition().clone(), old.evidence().to_vec()).unwrap();
    let _ = error(&f);
}

#[test]
fn reset_from_a_nonindexed_basis_uses_the_prior_filed_rate() {
    let mut f = fixture();
    let MovementCeilingSeed::Indexed { previous_basis, prior_rate, .. } = f.spec.seed.clone() else {
        panic!("indexed fixture required");
    };
    let previous = basis("previous-cost-based", RateBasisKind::CostBased,
        previous_basis.handoff.movement(), LegalStatus::Final { judicial_review_pending: false },
        RightsManifest::default(), &f.reader);
    f.spec.seed = MovementCeilingSeed::ResetFromNonIndex { previous_basis: previous, prior_rate };
    let result = view(&f);
    assert_eq!(result.reset_base.as_ref().unwrap().units(), 3_200);
    assert_eq!(result.prior_filed_rate.as_ref().unwrap().units(), 3_200);
    assert!(result.prior_ceiling.is_none());
    assert_eq!(result.calculation.as_ref().unwrap().single_value().unwrap().units(), 3_264);
}

#[test]
fn an_initial_rate_establishes_a_base_without_an_extra_proposed_rate_or_notice() {
    for kind in [RateBasisKind::Index, RateBasisKind::Negotiated] {
        let mut f = fixture();
        let current = f.spec.basis.handoff.movement().clone();
        f.spec.basis = basis("initial-basis", kind, &current,
            LegalStatus::Final { judicial_review_pending: false }, RightsManifest::default(), &f.reader);
        let rate = f.spec.proposed_rate.take().unwrap();
        f.spec.seed = MovementCeilingSeed::InitialRate { rate };
        f.spec.notice = None;
        let result = view(&f);
        assert_eq!(result.reset_base.as_ref().unwrap().units(), 3_200);
        assert_eq!(result.change, MovementChange::InitialBase);
        assert!(result.calculation.is_none());
        assert!(result.proposed_rate.is_none());
        assert!(matches!(result.require_assured(), Err(MovementError::ScreenOnly)));
    }
}

#[test]
fn an_initial_base_fingerprint_retains_basis_evidence_even_without_an_index_calculation() {
    let mut f = fixture();
    f.spec.seed = MovementCeilingSeed::InitialRate { rate: f.spec.proposed_rate.take().unwrap() };
    f.spec.notice = None;
    let original = view(&f);
    assert!(original.calculation.is_none());
    mutate_basis_evidence(&mut f.spec.basis, |citations|
        citations[0].original_tag = Some("different retained source spelling".into()));
    let changed_tag = view(&f);
    assert!(changed_tag.calculation.is_none());
    assert_eq!(changed_tag.reset_base.as_ref().unwrap().units(), original.reset_base.as_ref().unwrap().units());
    assert_ne!(changed_tag.fingerprint, original.fingerprint);
    mutate_basis_evidence(&mut f.spec.basis, |citations|
        citations[0].authority.as_mut().unwrap().clause = "CLAUSE-another-source-section".parse().unwrap());
    let changed_clause = view(&f);
    assert_eq!(changed_clause.reset_base.as_ref().unwrap().units(), original.reset_base.as_ref().unwrap().units());
    assert_ne!(changed_clause.fingerprint, changed_tag.fingerprint);
    assert_ne!(changed_clause.fingerprint, original.fingerprint);
}

#[test]
fn inapplicable_notice_and_floor_inputs_are_refused_in_initial_and_nonindex_modes() {
    for initial in [true, false] {
        for with_notice in [true, false] {
            let mut f = fixture();
            let current = f.spec.basis.handoff.movement().clone();
            if initial {
                f.spec.seed = MovementCeilingSeed::InitialRate {
                    rate: f.spec.proposed_rate.take().unwrap(),
                };
            } else {
                f.spec.basis = basis("nonindex-current", RateBasisKind::CostBased, &current,
                    LegalStatus::Final { judicial_review_pending: false }, RightsManifest::default(), &f.reader);
            }
            if !with_notice {
                f.spec.notice = None;
                set_floor(&mut f, 3_200);
            }
            let _ = error(&f);
        }
    }
}

#[test]
fn continuing_a_nonindexed_kind_is_distinct_from_changing_basis() {
    for previous_kind in [RateBasisKind::CostBased, RateBasisKind::Negotiated] {
        let mut f = fixture();
        let current = f.spec.basis.handoff.movement().clone();
        f.spec.basis = basis("nonindex-current", RateBasisKind::CostBased, &current,
            LegalStatus::Final { judicial_review_pending: false }, RightsManifest::default(), &f.reader);
        let MovementCeilingSeed::Indexed { previous_basis, prior_rate, .. } = f.spec.seed.clone() else {
            panic!("indexed fixture required");
        };
        let previous = basis("nonindex-previous", previous_kind, previous_basis.handoff.movement(),
            LegalStatus::Final { judicial_review_pending: false }, RightsManifest::default(), &f.reader);
        f.spec.seed = MovementCeilingSeed::ResetFromNonIndex { previous_basis: previous, prior_rate };
        f.spec.notice = None;
        let result = view(&f);
        assert_eq!(result.comparison, CeilingComparison::NotIndexed);
        assert_eq!(result.reset_base.as_ref().unwrap().units(), 3_200);
        assert_eq!(result.change, if previous_kind == RateBasisKind::CostBased {
            MovementChange::Unchanged
        } else { MovementChange::ChangedBasis });
    }
}

#[test]
fn a_required_decrease_becomes_missing_on_the_index_year_boundary() {
    let mut f = fixture();
    set_index_amounts(&mut f, 10_000, 10_000, 900_000);
    f.spec.proposed_rate = None;
    f.spec.evaluated_at = due().checked_add_seconds(-1).unwrap();
    let before = view(&f);
    assert_eq!(before.decrease, DecreaseDisposition::Required { due: due() });
    assert_eq!(before.change, MovementChange::DecreaseRequired);
    f.spec.evaluated_at = due();
    let at_boundary = view(&f);
    assert_eq!(at_boundary.decrease, DecreaseDisposition::Missing { due: due() });
    assert_eq!(at_boundary.require_ceiling_rules().unwrap_err().refusal_code(), Some(707));
}

#[test]
fn decrease_timeliness_uses_the_selected_source_effective_date_not_the_query_start() {
    let queried_start = due().checked_add_seconds(DAY).unwrap();
    for on_time in [true, false] {
        let mut f = fixture_starting_at(queried_start);
        set_index_amounts(&mut f, 10_000, 10_000, 900_000);
        let effective = if on_time { due() } else { queried_start };
        set_proposed(&mut f, 9_000, effective);
        f.spec.evaluated_at = queried_start.checked_add_seconds(DAY).unwrap();
        let result = view(&f);
        assert_eq!(result.calculation.as_ref().unwrap().single_value().unwrap().units(), 9_000);
        assert_eq!(result.decrease, DecreaseDisposition::Filed { effective, due: due(), on_time });
        if on_time {
            assert!(result.require_ceiling_rules().is_ok());
        } else {
            assert_eq!(result.require_ceiling_rules().unwrap_err().refusal_code(), Some(707));
        }
    }
}

#[test]
fn a_grandfathered_floor_protects_a_prior_rate_without_authorizing_a_new_increase() {
    let mut protected = fixture();
    set_index_amounts(&mut protected, 10_000, 9_500, 900_000);
    protected.spec.proposed_rate = None;
    set_floor(&mut protected, 9_500);
    assert_eq!(view(&protected).decrease, DecreaseDisposition::NotRequired);

    let mut increase = fixture();
    set_index_amounts(&mut increase, 10_000, 9_300, 900_000);
    set_floor(&mut increase, 9_500);
    set_proposed(&mut increase, 9_400, due());
    let result = view(&increase);
    assert_eq!(result.decrease, DecreaseDisposition::NotRequired);
    assert_eq!(result.comparison, CeilingComparison::AboveCeiling);
    assert_eq!(result.require_ceiling_rules().unwrap_err().refusal_code(), Some(706));
}

#[test]
fn unresolved_half_unit_rounding_keeps_both_candidates_and_no_breach_conclusion() {
    let mut f = fixture();
    set_index_amounts(&mut f, 5, 6, 1_100_000);
    set_proposed(&mut f, 6, due());
    let result = view(&f);
    let calculation = result.calculation.as_ref().unwrap();
    assert!(calculation.rounding_tie());
    assert_eq!((calculation.lower().units(), calculation.upper().units()), (5, 6));
    assert_eq!(result.comparison, CeilingComparison::RoundingTie);
    assert_eq!(result.change, MovementChange::Undecidable);
    let error = result.require_ceiling_rules().unwrap_err();
    assert!(!matches!(error.refusal_code(), Some(706 | 707)));
    assert!(matches!(error, MovementError::Ceiling(CeilingError::RoundingTie)));
}

#[test]
fn cached_movement_results_recheck_source_grants_and_internal_entitlement() {
    let mut f = fixture();
    let licensed = rights_source("current basis interpretation");
    f.reader = reader(true, &[licensed]);
    let current = f.spec.basis.handoff.movement().clone();
    f.spec.basis = basis("licensed-current-basis", RateBasisKind::Index, &current,
        LegalStatus::Final { judicial_review_pending: false },
        RightsManifest::new([licensed]).unwrap(), &f.reader);
    let receipt = assess(&f);
    assert!(visible(receipt.project(&f.reader.context()).unwrap()).is_ok());

    let no_rights = reader(true, &[]);
    assert!(matches!(receipt.project(&no_rights.context()),
        Err(ClaimError::Refused(Refusal { code: RefusalCode::GrantConditionsExceeded, .. }))));
    let no_entitlement = reader(false, &[licensed]);
    assert!(matches!(receipt.project(&no_entitlement.context()).unwrap(), Projected::NotFound));

    // Semantic faults remain behind the same aggregate guard.
    mutate_basis_evidence(&mut f.spec.basis, |citations| citations[0].receipt_digest = digest("bad witness"));
    assert!(matches!(assess_movement(&f.spec, &no_entitlement.context()).unwrap(), Projected::NotFound));
}

#[test]
fn notice_extraction_rights_remain_material_after_a_result_is_cached() {
    let mut f = fixture();
    let licensed = rights_source("notice numeric extraction");
    f.spec.notice.as_mut().unwrap().admission.restrictions.rights = RightsManifest::new([licensed]).unwrap();
    f.reader = reader(true, &[licensed]);
    let receipt = assess(&f);
    let result = visible(receipt.project(&f.reader.context()).unwrap()).unwrap();
    assert_eq!(result.calculation.as_ref().unwrap().single_value().unwrap().units(), 14_184);
    let denied = reader(true, &[]);
    assert!(matches!(receipt.project(&denied.context()),
        Err(ClaimError::Refused(Refusal { code: RefusalCode::GrantConditionsExceeded, .. }))));
}

#[test]
fn an_admitted_number_still_requires_an_operative_ferc_notice() {
    for field in 0..3 {
        let mut f = fixture();
        let movement = f.spec.basis.handoff.movement().clone();
        let notice = f.spec.notice.as_mut().unwrap();
        let selection = legal_selection(
            notice.accession.as_str(),
            (if field == 0 { LegalKind::Order } else { LegalKind::Notice },
                if field == 1 { Issuer::Transporter(scope(&movement.carrier)) } else { Issuer::Ferc }),
            LegalPayload::clause("synthetic notice authority test".into(), source()).unwrap(),
            (period(), movement_span(&movement)),
            if field == 2 { LegalStatus::Filed }
                else { LegalStatus::Final { judicial_review_pending: false } },
            RightsManifest::default(), &f.reader,
        );
        // Rebind the numerical extraction to the real selected source so a
        // source mismatch cannot accidentally satisfy this authority test.
        notice.multiplier = NoticeMultiplier::from_decimal(1_019_976, 6,
            SourceIdentity::new(format!("{}/{}", notice.accession, notice.version),
                selection.fingerprint()).unwrap()).unwrap();
        notice.selection = selection;
        assert_eq!(error(&f).refusal_code(), Some(222));
    }
}

#[test]
fn an_initial_base_fingerprint_preserves_the_full_physical_denominator() {
    let mut f = fixture();
    let rate = f.spec.proposed_rate.take().unwrap();
    f.spec.seed = MovementCeilingSeed::InitialRate { rate };
    f.spec.notice = None;
    let gross = view(&f);
    assert!(gross.calculation.is_none());
    let MovementCeilingSeed::InitialRate { rate } = &mut f.spec.seed else {
        panic!("initial fixture required");
    };
    let original = rate.denominator.clone();
    rate.denominator = BasisRow::new(original.id().clone(), original.unit(),
        BasisDefinition::Liquid(LiqBasis::Nsv60F), original.source().clone()).unwrap();
    let net = view(&f);
    assert!(net.calculation.is_none());
    assert_eq!(gross.reset_base.as_ref().unwrap().units(), net.reset_base.as_ref().unwrap().units());
    assert_eq!(gross.reset_base.as_ref().unwrap().basis().definition(),
        &BasisDefinition::Liquid(LiqBasis::Gsv60F));
    assert_eq!(net.reset_base.as_ref().unwrap().basis().definition(),
        &BasisDefinition::Liquid(LiqBasis::Nsv60F));
    assert_ne!(gross.fingerprint, net.fingerprint);
}

#[test]
fn an_initial_seed_and_supplied_rate_cannot_mix_physical_bases_behind_one_basis_id() {
    let mut f = fixture();
    f.spec.seed = MovementCeilingSeed::InitialRate { rate: f.spec.proposed_rate.as_ref().unwrap().clone() };
    f.spec.notice = None;
    let proposal = f.spec.proposed_rate.as_mut().unwrap();
    let original = proposal.denominator.clone();
    proposal.denominator = BasisRow::new(original.id().clone(), original.unit(),
        BasisDefinition::Liquid(LiqBasis::Nsv60F), original.source().clone()).unwrap();
    assert!(matches!(error(&f), MovementError::Ceiling(CeilingError::BasisMismatch)));
}

#[test]
fn an_initial_base_rejects_an_additional_rate_even_with_matching_units_and_authority() {
    for units in [3_200, 3_300] {
        let mut f = fixture();
        let rate = f.spec.proposed_rate.as_ref().unwrap().clone();
        f.spec.seed = MovementCeilingSeed::InitialRate { rate };
        f.spec.notice = None;
        set_proposed(&mut f, units, due());
        assert!(matches!(error(&f), MovementError::Invalid(_)));
    }
}

#[test]
fn a_filed_only_proposal_cannot_discharge_an_operative_decrease() {
    for evaluated_at in [due().checked_add_seconds(-1).unwrap(), due()] {
        let mut f = fixture();
        set_index_amounts(&mut f, 10_000, 10_000, 900_000);
        let current = f.spec.basis.handoff.movement().clone();
        f.spec.proposed_rate = Some(tariff_price("filed-decrease", LegalKind::RateComponent,
            &current, 9_000, period(), LegalStatus::Filed, &f.reader));
        f.spec.evaluated_at = evaluated_at;
        let result = view(&f);
        assert_eq!(result.proposed_rate.as_ref().unwrap().units(), 9_000,
            "the filed proposal remains visible without becoming operative");
        assert_eq!(result.change, MovementChange::DecreaseRequired);
        assert_eq!(result.decrease, if evaluated_at < due() {
            DecreaseDisposition::Required { due: due() }
        } else { DecreaseDisposition::Missing { due: due() } });
        if evaluated_at >= due() {
            assert_eq!(result.require_ceiling_rules().unwrap_err().refusal_code(), Some(707));
        }
    }
}

#[test]
fn a_nonindexed_reset_base_requires_an_operative_current_rate() {
    let mut f = fixture();
    let current = f.spec.basis.handoff.movement().clone();
    f.spec.basis = basis("nonindex-current", RateBasisKind::CostBased, &current,
        LegalStatus::Final { judicial_review_pending: false }, RightsManifest::default(), &f.reader);
    f.spec.notice = None;
    let operative = view(&f);
    assert_eq!(operative.comparison, CeilingComparison::NotIndexed);
    assert_eq!(operative.reset_base.as_ref().unwrap().units(), 3_200);

    f.spec.proposed_rate = Some(tariff_price("filed-current-rate", LegalKind::RateComponent,
        &current, 3_200, period(), LegalStatus::Filed, &f.reader));
    assert_eq!(error(&f).refusal_code(), Some(222));
}

#[test]
fn an_index_reset_needs_the_actual_prior_rate_start_in_the_previous_index_year() {
    let previous_year = index_period(YEAR - 1, 0).unwrap();
    let current_start = due().checked_add_seconds(DAY).unwrap();
    for (actual_start, eligible) in [
        (previous_year.start().checked_add_seconds(DAY).unwrap(), true),
        (due(), false),
        (previous_year.start().checked_add_seconds(-DAY).unwrap(), false),
    ] {
        let mut f = fixture_starting_at(current_start);
        // The older source remains selected over an otherwise eligible previous
        // interval. Checking only the query slice would incorrectly accept it.
        let selected_start = if actual_start < previous_year.start() {
            previous_year.start()
        } else { actual_start };
        let previous = movement(interval(selected_start, current_start));
        let status = LegalStatus::Final { judicial_review_pending: false };
        let previous_basis = basis("reset-previous-basis", RateBasisKind::CostBased, &previous,
            status, RightsManifest::default(), &f.reader);
        let prior_rate = tariff_price("reset-prior-rate", LegalKind::RateComponent, &previous,
            3_200, interval(actual_start, current_start), status, &f.reader);
        f.spec.seed = MovementCeilingSeed::ResetFromNonIndex { previous_basis, prior_rate };
        if eligible {
            let result = view(&f);
            assert_eq!(result.reset_base.as_ref().unwrap().units(), 3_200);
            assert_eq!(result.calculation.as_ref().unwrap().single_value().unwrap().units(), 3_264);
        } else {
            assert!(matches!(error(&f), MovementError::Invalid(_)));
        }
    }
}

#[test]
fn an_assessment_cannot_observe_deadlines_after_its_knowledge_cut() {
    let mut f = fixture();
    f.spec.evaluated_at = cut().at();
    assert!(view(&f).require_ceiling_rules().is_ok());
    f.spec.evaluated_at = cut().at().checked_add_seconds(1).unwrap();
    assert_eq!(error(&f).refusal_code(), Some(208));
}

#[test]
fn indexed_multiplication_requires_a_prior_year_ceiling_source() {
    let previous_year = index_period(YEAR - 1, 0).unwrap();
    let current_start = due().checked_add_seconds(DAY).unwrap();
    for (actual_start, eligible) in [
        (previous_year.start().checked_add_seconds(DAY).unwrap(), true),
        (due(), false),
        (previous_year.start().checked_add_seconds(-DAY).unwrap(), false),
    ] {
        let mut f = fixture_starting_at(current_start);
        let selected_start = if actual_start < previous_year.start() {
            previous_year.start()
        } else { actual_start };
        let previous = movement(interval(selected_start, current_start));
        let status = LegalStatus::Final { judicial_review_pending: false };
        let previous_basis = basis("index-previous-basis", RateBasisKind::Index, &previous,
            status, RightsManifest::default(), &f.reader);
        let prior_rate = tariff_price("index-prior-rate", LegalKind::RateComponent, &previous,
            3_200, movement_span(&previous), status, &f.reader);
        let prior_ceiling = tariff_price("index-prior-ceiling", LegalKind::IndexCeiling, &previous,
            13_906, interval(actual_start, current_start), status, &f.reader);
        f.spec.seed = MovementCeilingSeed::Indexed {
            previous_basis, prior_ceiling: Box::new(prior_ceiling), prior_rate,
        };
        if eligible {
            let result = view(&f);
            assert_eq!(result.prior_ceiling.as_ref().unwrap().units(), 13_906);
            assert_eq!(result.calculation.as_ref().unwrap().single_value().unwrap().units(), 14_184);
        } else {
            assert!(matches!(error(&f), MovementError::Invalid(_)),
                "same-year multiplication or an omitted intervening index year must refuse");
        }
    }
}

#[test]
fn an_initial_rate_requires_an_actual_current_year_start() {
    let queried_start = due().checked_add_seconds(DAY).unwrap();
    for (actual_start, eligible) in [
        (due(), true),
        (due().checked_add_seconds(-1).unwrap(), false),
    ] {
        let mut f = fixture_starting_at(queried_start);
        let current = f.spec.basis.handoff.movement().clone();
        let rate = tariff_price("initial-source-rate", LegalKind::RateComponent, &current,
            3_200, interval(actual_start, period().end()),
            LegalStatus::Final { judicial_review_pending: false }, &f.reader);
        f.spec.seed = MovementCeilingSeed::InitialRate { rate };
        f.spec.proposed_rate = None;
        f.spec.notice = None;
        if eligible {
            let result = view(&f);
            assert_eq!(result.reset_base.as_ref().unwrap().units(), 3_200);
            assert_eq!(result.change, MovementChange::InitialBase);
            assert!(result.calculation.is_none());
        } else {
            assert!(matches!(error(&f), MovementError::Invalid(_)),
                "a later query slice cannot make an older rate an initial current-year rate");
        }
    }
}
