//! Source-bound synthetic rollover cases. These are real admitted LegalHistory
//! selections, not official filings, a census oracle or a KA-RB-02 pass.
mod movement_common;
use movement_common::*;
use fpline_claim::*;
use fpline_claim::rate_basis::*;
use fpline_tariff::*;
use fpline_time::AvailabilityTime;

fn anchor(f: &Fixture) -> RolloverAnchor {
    let MovementCeilingSeed::Indexed { previous_basis, prior_ceiling, prior_rate } = &f.spec.seed else {
        panic!("indexed fixture required");
    };
    RolloverAnchor { basis: previous_basis.clone(), prior_ceiling: prior_ceiling.as_ref().clone(),
        filed_rate: prior_rate.clone() }
}
fn inventory_spec(fixtures: &[&Fixture]) -> RolloverInventorySpec {
    RolloverInventorySpec {
        population: scope("synthetic-declared-rollover"), world: world(), carrier: scope("C001060"),
        index_year: YEAR, reporting_utc_offset_seconds: 0, cut: cut(),
        anchors: fixtures.iter().map(|f| anchor(f)).collect(),
        admission: admitted(4), sender: Label::public(),
    }
}
fn frozen(spec: &RolloverInventorySpec, reader: &Disclosure) -> RolloverInventory {
    visible(freeze_rollover_inventory(spec, &reader.context()).unwrap()).unwrap()
}
fn rollover(inventory: &RolloverInventory, assessments: &[MovementCeiling], reader: &Disclosure) -> Rollover {
    visible(reconcile_rollover(inventory, assessments, &reader.context()).unwrap()).unwrap()
}
fn result(inventory: &RolloverInventory, assessments: &[MovementCeiling], reader: &Disclosure) -> RolloverView {
    visible(rollover(inventory, assessments, reader).project(&reader.context()).unwrap()).unwrap()
}
fn refused(spec: &RolloverInventorySpec, reader: &Disclosure) -> RolloverError {
    visible(freeze_rollover_inventory(spec, &reader.context()).unwrap()).unwrap_err()
}
fn sample(item: &str) -> Fixture {
    sample_grain(RateBasisService::TariffItem(item.into()),
        RateBasisCustomerScope::Specific("synthetic committed shippers".into()))
}
fn sample_grain(service: RateBasisService, customer: RateBasisCustomerScope) -> Fixture {
    let reader = reader(true, &[]);
    let status = LegalStatus::Final { judicial_review_pending: false };
    let mut current = movement(period());
    current.service_or_tariff_item = service.clone(); current.customer_scope = customer.clone();
    let mut previous = movement(index_period(YEAR - 1, 0).unwrap());
    previous.service_or_tariff_item = service; previous.customer_scope = customer;
    let spec = MovementCeilingSpec {
        basis: basis("current-basis", RateBasisKind::Index, &current, status, RightsManifest::default(), &reader),
        seed: MovementCeilingSeed::Indexed {
            previous_basis: basis("previous-basis", RateBasisKind::Index, &previous, status,
                RightsManifest::default(), &reader),
            prior_ceiling: Box::new(tariff_price("prior-ceiling", LegalKind::IndexCeiling,
                &previous, 10_000, movement_span(&previous), status, &reader)),
            prior_rate: tariff_price("prior-rate", LegalKind::RateComponent, &previous, 8_000,
                movement_span(&previous), status, &reader),
        },
        proposed_rate: Some(tariff_price("proposed-rate", LegalKind::RateComponent, &current,
            8_000, period(), status, &reader)),
        grandfathered_floor: None, notice: Some(notice(&current, 1_100_000, &reader)),
        index_year: YEAR, reporting_utc_offset_seconds: 0, evaluated_at: cut().at(),
        admission: admitted(2), sender: Label::public(), rules: CeilingRules::v1(),
    };
    Fixture { spec, reader }
}

#[test]
fn omitted_movements_survive_the_bidirectional_join_and_do_not_become_retired() {
    let first = sample("ItemA");
    let omitted = sample("ItemB");
    let inventory = frozen(&inventory_spec(&[&first, &omitted]), &first.reader);
    let view = result(&inventory, &[assess(&first)], &first.reader);
    assert_eq!(view.rows.len(), 2);
    assert_eq!(view.coverage, RolloverCoverage {
        declared_baseline: 2, assessed_at_boundary: 1, missing_at_boundary: 1,
        baseline_with_later_evidence: 0, new_to_declared_inventory: 0,
    });
    assert_eq!(view.rows[0].state, RolloverState::Unchanged);
    assert_eq!(view.rows[1].state,
        RolloverState::Undecidable(RolloverUndecidable::MissingBoundaryAssessment));
    assert!(view.rows[1].boundary_assessment.is_none());
    assert!(view.rows[1].deltas.is_none());
    assert!(matches!(view.require_ceiling_rules(), Err(RolloverError::Incomplete)));
    assert_eq!(view.population_scope(), "declared-inventory-only");
    assert!(matches!(view.require_assured(), Err(RolloverError::ScreenOnly)));
}

#[test]
fn missing_decrease_and_unchanged_without_new_filing_are_distinct_populated_rows() {
    let mut decrease = sample("ItemA");
    set_index_amounts(&mut decrease, 10_000, 10_000, 900_000);
    decrease.spec.proposed_rate = None;
    let mut unchanged = sample("ItemB");
    unchanged.spec.proposed_rate = None;
    let inventory = frozen(&inventory_spec(&[&decrease, &unchanged]), &decrease.reader);
    let view = result(&inventory, &[assess(&unchanged), assess(&decrease)], &decrease.reader);
    assert_eq!(view.coverage.missing_at_boundary, 0);
    assert_eq!(view.rows[0].state, RolloverState::DecreaseRequired);
    let decision = view.rows[0].boundary_assessment.as_ref().unwrap();
    assert_eq!(decision.decrease, DecreaseDisposition::Missing { due: due() });
    assert_eq!(view.require_ceiling_rules().unwrap_err().refusal_code(), Some(707));
    assert_eq!(view.rows[1].state, RolloverState::Unchanged);
    let deltas = view.rows[0].deltas.as_ref().unwrap();
    assert_eq!(deltas.filed_rate_change, None);
    assert_eq!(deltas.ceiling_headroom, Some((-1_000, -1_000)));
    assert_eq!(deltas.ceiling_change, Some((-1_000, -1_000)));
}

#[test]
fn increases_and_filed_decreases_keep_signed_deltas_against_the_anchored_filed_rate() {
    let mut increase = sample("ItemA");
    set_proposed(&mut increase, 10_000, due());
    let mut decrease = sample("ItemB");
    set_index_amounts(&mut decrease, 10_000, 10_000, 900_000);
    set_proposed(&mut decrease, 9_000, due());
    let inventory = frozen(&inventory_spec(&[&increase, &decrease]), &increase.reader);
    let view = result(&inventory, &[assess(&increase), assess(&decrease)], &increase.reader);
    assert_eq!(view.rows[0].state, RolloverState::Increase);
    assert_eq!(view.rows[0].deltas.as_ref().unwrap().filed_rate_change, Some(2_000));
    assert_eq!(view.rows[0].deltas.as_ref().unwrap().ceiling_headroom, Some((3_000, 3_000)));
    assert_eq!(view.rows[0].deltas.as_ref().unwrap().ceiling_change, Some((1_000, 1_000)));
    assert_eq!(view.rows[1].state, RolloverState::DecreaseFiled);
    assert_eq!(view.rows[1].deltas.as_ref().unwrap().filed_rate_change, Some(-1_000));
    assert!(view.require_ceiling_rules().is_ok());
}

#[test]
fn a_changed_basis_leaves_the_index_path_without_erasing_the_baseline() {
    let mut f = sample("ItemA");
    let inventory = frozen(&inventory_spec(&[&f]), &f.reader);
    let current = f.spec.basis.handoff.movement().clone();
    f.spec.basis = basis("negotiated-current-basis", RateBasisKind::Negotiated, &current,
        LegalStatus::Final { judicial_review_pending: false }, RightsManifest::default(), &f.reader);
    f.spec.notice = None;
    set_proposed(&mut f, 9_000, due());
    let view = result(&inventory, &[assess(&f)], &f.reader);
    assert_eq!(view.rows[0].state, RolloverState::ChangedBasis);
    assert_eq!(view.rows[0].boundary_assessment.as_ref().unwrap().basis, RateBasisKind::Negotiated);
    assert!(view.rows[0].deltas.as_ref().unwrap().ceiling_change.is_none());
    assert!(view.rows[0].deltas.as_ref().unwrap().ceiling_headroom.is_none());
    assert_eq!(view.rows[0].deltas.as_ref().unwrap().filed_rate_change, Some(1_000));
    assert!(view.entrants.is_empty());
}

#[test]
fn unmatched_current_movements_are_retained_separately_relative_to_declared_scope() {
    let baseline = sample("ItemA");
    let mut entrant = sample("ItemB");
    set_proposed(&mut entrant, 12_000, due());
    let inventory = frozen(&inventory_spec(&[&baseline]), &baseline.reader);
    let view = result(&inventory, &[assess(&baseline), assess(&entrant)], &baseline.reader);
    assert_eq!(view.coverage.declared_baseline, 1);
    assert_eq!(view.coverage.new_to_declared_inventory, 1);
    assert_eq!(view.entrants[0].grain.service_or_tariff_item, RateBasisService::TariffItem("ItemB".into()));
    assert_eq!(view.entrants[0].assessments[0].comparison, CeilingComparison::AboveCeiling);
    assert_eq!(view.require_ceiling_rules().unwrap_err().refusal_code(), Some(706));
    assert_eq!(view.population_scope(), "declared-inventory-only");
}

#[test]
fn a_later_assessment_cannot_repair_a_missing_july_boundary_join() {
    let baseline = fixture();
    let later = fixture_starting_at(due().checked_add_seconds(31 * DAY).unwrap());
    let inventory = frozen(&inventory_spec(&[&baseline]), &baseline.reader);
    let view = result(&inventory, &[assess(&later)], &baseline.reader);
    assert_eq!(view.coverage.missing_at_boundary, 1);
    assert_eq!(view.coverage.baseline_with_later_evidence, 1);
    assert_eq!(view.rows[0].later_assessments.len(), 1);
    assert!(view.rows[0].boundary_assessment.is_none());
    assert_eq!(view.rows[0].state,
        RolloverState::Undecidable(RolloverUndecidable::MissingBoundaryAssessment));
    assert!(view.entrants.is_empty());
}

#[test]
fn a_rounding_tie_retains_both_ceiling_deltas_and_remains_undecidable() {
    let mut f = sample("ItemA");
    set_index_amounts(&mut f, 1, 0, 1_500_000);
    set_proposed(&mut f, 1, due());
    let inventory = frozen(&inventory_spec(&[&f]), &f.reader);
    let view = result(&inventory, &[assess(&f)], &f.reader);
    assert_eq!(view.rows[0].state, RolloverState::Undecidable(RolloverUndecidable::RoundingTie));
    assert_eq!(view.rows[0].deltas.as_ref().unwrap().ceiling_headroom, Some((1, 2)));
    assert_eq!(view.rows[0].deltas.as_ref().unwrap().ceiling_change, Some((0, 1)));
    assert!(matches!(view.require_ceiling_rules(),
        Err(RolloverError::Movement(MovementError::Ceiling(CeilingError::RoundingTie)))));
}

#[test]
fn grandfathering_stays_in_the_assessment_and_does_not_hide_the_nominal_ceiling() {
    let mut f = sample("ItemA");
    set_index_amounts(&mut f, 10_000, 10_000, 900_000);
    f.spec.proposed_rate = None;
    set_floor(&mut f, 10_000);
    let inventory = frozen(&inventory_spec(&[&f]), &f.reader);
    let view = result(&inventory, &[assess(&f)], &f.reader);
    assert_eq!(view.rows[0].state, RolloverState::Unchanged);
    assert_eq!(view.rows[0].boundary_assessment.as_ref().unwrap()
        .grandfathered_floor.as_ref().unwrap().units(), 10_000);
    assert_eq!(view.rows[0].deltas.as_ref().unwrap().ceiling_headroom, Some((-1_000, -1_000)));
    assert!(view.require_ceiling_rules().is_ok());
}

#[test]
fn same_numbers_from_different_prior_sources_cannot_replace_the_frozen_anchor() {
    for role in 0..3 {
        let mut f = fixture();
        let inventory = frozen(&inventory_spec(&[&f]), &f.reader);
        let MovementCeilingSeed::Indexed { previous_basis, prior_ceiling, prior_rate } = &mut f.spec.seed else {
            panic!("indexed fixture required");
        };
        let movement = previous_basis.handoff.movement().clone();
        let status = LegalStatus::Final { judicial_review_pending: false };
        match role {
            0 => *previous_basis = basis("substituted-basis", RateBasisKind::Index, &movement,
                status, RightsManifest::default(), &f.reader),
            1 => **prior_ceiling = tariff_price("substituted-ceiling", LegalKind::IndexCeiling,
                &movement, 13_906, movement_span(&movement), status, &f.reader),
            _ => *prior_rate = tariff_price("substituted-rate", LegalKind::RateComponent,
                &movement, 3_200, movement_span(&movement), status, &f.reader),
        }
        let decision = assess(&f);
        let error = visible(reconcile_rollover(&inventory, &[decision], &f.reader.context()).unwrap()).unwrap_err();
        assert_eq!(error.refusal_code(), Some(103));
    }
}

#[test]
fn initial_rates_cannot_relabel_an_existing_indexed_baseline_as_a_new_movement() {
    let mut f = fixture();
    let inventory = frozen(&inventory_spec(&[&f]), &f.reader);
    f.spec.seed = MovementCeilingSeed::InitialRate { rate: f.spec.proposed_rate.take().unwrap() };
    f.spec.notice = None;
    let error = visible(reconcile_rollover(&inventory, &[assess(&f)], &f.reader.context()).unwrap()).unwrap_err();
    assert_eq!(error.refusal_code(), Some(103));
}

#[test]
fn baseline_and_current_duplicates_refuse_instead_of_changing_denominators() {
    let f = fixture();
    let duplicate = inventory_spec(&[&f, &f]);
    assert!(matches!(refused(&duplicate, &f.reader), RolloverError::Invalid(_)));
    let inventory = frozen(&inventory_spec(&[&f]), &f.reader);
    let assessment = assess(&f);
    let error = visible(reconcile_rollover(&inventory, &[assessment.clone(), assessment],
        &f.reader.context()).unwrap()).unwrap_err();
    assert!(matches!(error, RolloverError::Invalid(_)));
}

#[test]
fn a_service_and_a_tariff_item_are_not_assumed_disjoint_at_the_same_endpoints() {
    let item = sample("ItemA");
    let service = sample_grain(RateBasisService::Service("Transport".into()),
        RateBasisCustomerScope::Specific("synthetic committed shippers".into()));
    assert!(matches!(refused(&inventory_spec(&[&item, &service]), &item.reader),
        RolloverError::Invalid(_)));
    let inventory = frozen(&inventory_spec(&[&item]), &item.reader);
    let error = visible(reconcile_rollover(&inventory, &[assess(&service)], &item.reader.context()).unwrap()).unwrap_err();
    assert_eq!(error.refusal_code(), Some(103));
}

#[test]
fn all_customer_and_specific_customer_scopes_cannot_double_count_the_same_item() {
    let specific = sample("ItemA");
    let all = sample_grain(RateBasisService::TariffItem("ItemA".into()),
        RateBasisCustomerScope::AllCustomers("all shippers".into()));
    assert!(matches!(refused(&inventory_spec(&[&specific, &all]), &specific.reader),
        RolloverError::Invalid(_)));
    let inventory = frozen(&inventory_spec(&[&specific]), &specific.reader);
    let error = visible(reconcile_rollover(&inventory, &[assess(&all)], &specific.reader.context()).unwrap()).unwrap_err();
    assert_eq!(error.refusal_code(), Some(103));
}

#[test]
fn exact_item_and_customer_grain_is_preserved_in_the_join() {
    let first = sample("ItemA");
    let second = sample_grain(RateBasisService::TariffItem("ItemA".into()),
        RateBasisCustomerScope::Specific("another declared shipper".into()));
    let third = sample("ItemB");
    let inventory = frozen(&inventory_spec(&[&third, &second, &first]), &first.reader);
    let view = result(&inventory, &[assess(&third), assess(&first)], &first.reader);
    assert_eq!(view.rows.len(), 3);
    assert_eq!(view.coverage.assessed_at_boundary, 2);
    assert_eq!(view.coverage.missing_at_boundary, 1);
    assert_eq!(view.rows.iter().filter(|row| row.boundary_assessment.is_none()).count(), 1);
    assert!(view.entrants.is_empty());
}

#[test]
fn source_based_inventory_requires_index_basis_and_distinct_ceiling_and_rate_roles() {
    for field in 0..3 {
        let f = fixture();
        let mut spec = inventory_spec(&[&f]);
        match field {
            0 => change_basis_kind(&mut spec.anchors[0].basis, RateBasisKind::CostBased),
            1 => spec.anchors[0].prior_ceiling = spec.anchors[0].filed_rate.clone(),
            _ => spec.anchors[0].filed_rate = spec.anchors[0].prior_ceiling.clone(),
        }
        let _ = refused(&spec, &f.reader);
    }
}

#[test]
fn baseline_interval_carrier_year_cut_and_reporting_offset_are_bound() {
    for field in 0..5 {
        let f = fixture();
        let mut spec = inventory_spec(&[&f]);
        match field {
            0 => spec.carrier = scope("C000999"),
            1 => spec.index_year += 1,
            2 => spec.cut = QueryCut::new(cut().anchor().clone(), cut().sequence() + 1, cut().at()).unwrap(),
            3 => spec.reporting_utc_offset_seconds = 3_600,
            _ => spec.anchors = vec![anchor(&fixture_starting_at(due().checked_add_seconds(DAY).unwrap()))],
        }
        let _ = refused(&spec, &f.reader);
    }
}

#[test]
fn inventory_admission_must_be_available_at_the_declared_knowledge_cut() {
    for field in 0..3 {
        let f = fixture();
        let mut spec = inventory_spec(&[&f]);
        match field {
            0 => spec.admission.sequence = spec.cut.sequence() + 1,
            1 => spec.admission.available_to_decider =
                AvailabilityTime::at(spec.cut.at().checked_add_seconds(1).unwrap()),
            _ => spec.admission.witness = fpline_units::Digest::from_bytes([0; 32]),
        }
        let error = refused(&spec, &f.reader);
        if field < 2 { assert_eq!(error.refusal_code(), Some(208)); }
    }
}

#[test]
fn later_cuts_are_explicitly_retrospective_even_with_old_source_dates() {
    let f = fixture();
    let inventory = frozen(&inventory_spec(&[&f]), &f.reader);
    let view = visible(inventory.project(&f.reader.context()).unwrap()).unwrap();
    assert_eq!(view.timing, InventoryTiming::RetrospectiveAtCut);
    assert_eq!(view.boundary, due());
    assert_eq!(view.cut, cut());
}

#[test]
fn a_before_rollover_knowledge_cut_is_labelled_without_claiming_a_precommitment_receipt() {
    let f = fixture();
    let mut spec = inventory_spec(&[&f]);
    spec.index_year = YEAR + 1;
    let current = f.spec.basis.handoff.movement().clone();
    spec.anchors = vec![RolloverAnchor {
        basis: f.spec.basis.clone(),
        prior_ceiling: tariff_price("next-year-prior-ceiling", LegalKind::IndexCeiling,
            &current, 14_184, period(), LegalStatus::Final { judicial_review_pending: false }, &f.reader),
        filed_rate: f.spec.proposed_rate.clone().unwrap(),
    }];
    let inventory = frozen(&spec, &f.reader);
    let view = visible(inventory.project(&f.reader.context()).unwrap()).unwrap();
    assert!(view.cut.at() < view.boundary);
    assert_eq!(view.timing, InventoryTiming::BeforeRolloverAtCut);
}

#[test]
fn omitted_baseline_source_rights_remain_material_to_empty_and_cached_reconciliations() {
    let mut f = fixture();
    let licensed = rights_source("baseline-only source");
    f.reader = reader(true, &[licensed]);
    let MovementCeilingSeed::Indexed { previous_basis, .. } = &mut f.spec.seed else {
        panic!("indexed fixture required");
    };
    let previous = previous_basis.handoff.movement().clone();
    *previous_basis = basis("restricted-baseline", RateBasisKind::Index, &previous,
        LegalStatus::Final { judicial_review_pending: false }, RightsManifest::new([licensed]).unwrap(), &f.reader);
    let inventory = frozen(&inventory_spec(&[&f]), &f.reader);
    let cached = rollover(&inventory, &[], &f.reader);
    let without_rights = reader(true, &[]);
    assert!(matches!(cached.project(&without_rights.context()),
        Err(ClaimError::Refused(Refusal { code: RefusalCode::GrantConditionsExceeded, .. }))));
    assert!(matches!(inventory.project(&without_rights.context()),
        Err(ClaimError::Refused(Refusal { code: RefusalCode::GrantConditionsExceeded, .. }))));
    assert!(matches!(reconcile_rollover(&inventory, &[], &without_rights.context()),
        Err(ClaimError::Refused(Refusal { code: RefusalCode::GrantConditionsExceeded, .. }))));
}

#[test]
fn new_entrant_rights_are_guarded_before_any_population_or_semantic_diagnostic() {
    let baseline = sample("ItemA");
    let mut entrant = sample("ItemB");
    let licensed = rights_source("unmatched entrant source");
    entrant.reader = reader(true, &[licensed]);
    let current = entrant.spec.basis.handoff.movement().clone();
    entrant.spec.basis = basis("restricted-entrant", RateBasisKind::Index, &current,
        LegalStatus::Final { judicial_review_pending: false }, RightsManifest::new([licensed]).unwrap(), &entrant.reader);
    let inventory = frozen(&inventory_spec(&[&baseline]), &baseline.reader);
    let assessment = assess(&entrant);
    let cached = rollover(&inventory, &[assess(&baseline), assessment.clone()], &entrant.reader);
    assert!(matches!(cached.project(&baseline.reader.context()),
        Err(ClaimError::Refused(Refusal { code: RefusalCode::GrantConditionsExceeded, .. }))));
    // Duplicate evidence would cause a semantic error only after disclosure.
    assert!(matches!(reconcile_rollover(&inventory, &[assessment.clone(), assessment], &baseline.reader.context()),
        Err(ClaimError::Refused(Refusal { code: RefusalCode::GrantConditionsExceeded, .. }))));
}

#[test]
fn inventory_interpretation_rights_and_internal_access_are_rechecked_on_every_read() {
    let f = fixture();
    let licensed = rights_source("declared inventory interpretation");
    let allowed = reader(true, &[licensed]);
    let mut spec = inventory_spec(&[&f]);
    spec.admission.restrictions.rights = RightsManifest::new([licensed]).unwrap();
    let inventory = frozen(&spec, &allowed);
    let cached = rollover(&inventory, &[assess(&f)], &allowed);
    assert!(matches!(cached.project(&f.reader.context()),
        Err(ClaimError::Refused(Refusal { code: RefusalCode::GrantConditionsExceeded, .. }))));
    let without_internal = reader(false, &[licensed]);
    assert!(matches!(cached.project(&without_internal.context()).unwrap(), Projected::NotFound));
    spec.carrier = scope("C000999");
    assert!(matches!(freeze_rollover_inventory(&spec, &without_internal.context()).unwrap(), Projected::NotFound));
}

#[test]
fn inventory_order_and_current_arrival_order_do_not_change_identity_or_output_order() {
    let a = sample("ItemA"); let b = sample("ItemB"); let c = sample("ItemC");
    let first = frozen(&inventory_spec(&[&b, &a]), &a.reader);
    let second = frozen(&inventory_spec(&[&a, &b]), &a.reader);
    let left = result(&first, &[assess(&c), assess(&b), assess(&a)], &a.reader);
    let right = result(&second, &[assess(&a), assess(&c), assess(&b)], &a.reader);
    assert_eq!(left.inventory.fingerprint, right.inventory.fingerprint);
    assert_eq!(left.fingerprint, right.fingerprint);
    assert_eq!(left.rows.iter().map(|row| &row.anchor.movement).collect::<Vec<_>>(),
        right.rows.iter().map(|row| &row.anchor.movement).collect::<Vec<_>>());
    assert_eq!(left.entrants[0].grain, right.entrants[0].grain);
}

#[test]
fn inventory_identity_changes_with_declared_scope_admission_or_baseline_denominator() {
    let f = fixture();
    let original = inventory_spec(&[&f]);
    let first = visible(frozen(&original, &f.reader).project(&f.reader.context()).unwrap()).unwrap();
    for field in 0..3 {
        let mut changed = original.clone();
        match field {
            0 => changed.population = scope("another-declared-population"),
            1 => changed.admission.witness = digest("different inventory admission"),
            _ => {
                let additional = sample("AnotherItem");
                changed.anchors.push(anchor(&additional));
            }
        }
        let other = visible(frozen(&changed, &f.reader).project(&f.reader.context()).unwrap()).unwrap();
        assert_ne!(first.fingerprint, other.fingerprint);
    }
}

#[test]
fn an_empty_current_set_still_returns_every_declared_baseline_row() {
    let a = sample("ItemA"); let b = sample("ItemB");
    let inventory = frozen(&inventory_spec(&[&a, &b]), &a.reader);
    let view = result(&inventory, &[], &a.reader);
    assert_eq!(view.rows.len(), 2);
    assert_eq!(view.coverage.missing_at_boundary, 2);
    assert!(view.entrants.is_empty());
    assert!(view.rows.iter().all(|row| matches!(row.state,
        RolloverState::Undecidable(RolloverUndecidable::MissingBoundaryAssessment))));
}

#[test]
fn a_falling_ceiling_and_remaining_headroom_use_their_separate_anchored_baselines() {
    let mut f = sample("ItemA");
    set_index_amounts(&mut f, 10_000, 8_000, 900_000);
    f.spec.proposed_rate = None;
    let inventory = frozen(&inventory_spec(&[&f]), &f.reader);
    let view = result(&inventory, &[assess(&f)], &f.reader);
    let deltas = view.rows[0].deltas.as_ref().unwrap();
    assert_eq!(deltas.ceiling_change, Some((-1_000, -1_000)));
    assert_eq!(deltas.ceiling_headroom, Some((1_000, 1_000)));
    assert_eq!(deltas.filed_rate_change, None);
    assert_eq!(view.rows[0].state, RolloverState::Unchanged);
}

#[test]
fn an_explicitly_empty_declared_baseline_can_retain_a_first_indexed_entrant() {
    let mut f = sample("NewItem");
    f.spec.seed = MovementCeilingSeed::InitialRate { rate: f.spec.proposed_rate.take().unwrap() };
    f.spec.notice = None;
    let inventory = frozen(&inventory_spec(&[]), &f.reader);
    let view = result(&inventory, &[assess(&f)], &f.reader);
    assert_eq!(view.coverage.declared_baseline, 0);
    assert_eq!(view.coverage.new_to_declared_inventory, 1);
    assert!(view.rows.is_empty());
    assert_eq!(view.entrants[0].assessments[0].change, MovementChange::InitialBase);
    assert_eq!(view.population_scope(), "declared-inventory-only");
}



#[test]
fn population_rule_checks_refuse_mixed_pre_and_post_deadline_evaluation_times() {
    let later = sample("ItemA");
    let mut before = sample("ItemB");
    set_index_amounts(&mut before, 10_000, 10_000, 900_000);
    before.spec.proposed_rate = None;
    before.spec.evaluated_at = due().checked_add_seconds(-1).unwrap();
    let inventory = frozen(&inventory_spec(&[&later, &before]), &later.reader);
    let assessments = [assess(&later), assess(&before)];
    let error = visible(reconcile_rollover(&inventory, &assessments, &later.reader.context()).unwrap()).unwrap_err();
    assert_eq!(error.refusal_code(), Some(103));
}

#[test]
fn population_evaluation_time_is_explicit_and_absent_for_an_empty_assessment_set() {
    let mut first = sample("ItemA"); let mut second = sample("ItemB");
    let historical_at = due().checked_add_seconds(-1).unwrap();
    first.spec.evaluated_at = historical_at;
    second.spec.evaluated_at = historical_at;
    let inventory = frozen(&inventory_spec(&[&first, &second]), &first.reader);
    let view = result(&inventory, &[assess(&first), assess(&second)], &first.reader);
    assert_eq!(view.evaluated_at, Some(historical_at));
    assert!(view.evaluated_at.unwrap() < view.inventory.cut.at());
    assert_eq!(result(&inventory, &[], &first.reader).evaluated_at, None);
}

#[test]
fn label_union_overflow_suppresses_even_malformed_hidden_inventory_diagnostics() {
    let f = fixture();
    let mut spec = inventory_spec(&[&f]);
    spec.sender = Label::new((0..MAX_LABEL_RESTRICTIONS).map(|index|
        Restriction::Restricted(scope(&format!("rollover-hidden-{index}"))))).unwrap();
    // The sender is valid at the bound, but adding Internal would overflow it.
    // This cannot disclose either the label error or the wrong-carrier error.
    spec.carrier = scope("C000999");
    assert!(matches!(freeze_rollover_inventory(&spec, &f.reader.context()).unwrap(), Projected::NotFound));
}
