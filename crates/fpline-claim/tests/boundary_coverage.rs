mod boundary_common;
mod common;
mod filing_common;
mod quarter_common;
mod records_common;

use boundary_common as bc;
use common::{digest, energy, rat, scope, time};
use filing_common as fc;
use fpline_claim::boundary_coverage::*;
use fpline_claim::filing_quarters::*;
use fpline_claim::*;
use fpline_time::{AvailabilityTime, CivilDate};
use fpline_units::{BasisDefinition, BasisId, BasisRow, BtuDef, Rational, Unit, constants};
use quarter_common as qc;

fn q(year: i32, quarter: u8) -> BoundaryWindowKey {
    BoundaryWindowKey::Quarter { year, quarter }
}

#[test]
fn exact_registered_conversion_retains_the_full_required_panel() {
    let request = bc::request();
    let view = bc::value(&request).unwrap();
    assert_eq!(view.windows().len(), 15);
    assert_eq!(view.state(), BoundaryState::Provisional);
    assert_eq!(
        view.conversion().gigajoules_per_dth,
        constants::dth_it_gigajoules()
    );
    let registry = constants::all();
    let constant = registry
        .iter()
        .find(|row| row.id == view.conversion().registry_id)
        .unwrap();
    assert_eq!(constant.value, constants::btu_it_joules());
    assert_eq!(
        constant
            .value
            .checked_div(Rational::from_integer(1000))
            .unwrap(),
        view.conversion().gigajoules_per_dth
    );
    assert_eq!(view.conversion().basis, request.energy_basis);
    assert_eq!(
        view.windows()[&BoundaryWindowKey::Annual(1968)].numerator_dth(),
        Some(Rational::from_integer(3294))
    );
    assert_eq!(
        view.windows()[&q(1968, 1)].receipts_dth(),
        Some(Rational::from_integer(910))
    );
    for window in view.windows().values() {
        assert_eq!(window.share(), Some(rat(9, 10)));
        assert_eq!(window.state(), BoundaryState::Provisional);
        assert!(window.refusal().is_none());
        assert!(window.lower_share().is_none());
    }
    assert_eq!(
        view.require_qualified().unwrap_err().refusal_code(),
        Some(254)
    );
    assert!(view.id().starts_with("bcv_"));
    assert_eq!(view.version(), BOUNDARY_COVERAGE_VERSION);
}

#[test]
fn state_machine_uses_point_values_independent_bound_and_strict_quarter_floor() {
    let mut request = bc::qualified_request();
    assert_eq!(
        bc::value(&request).unwrap().state(),
        BoundaryState::Qualified
    );
    assert!(bc::value(&request).unwrap().require_qualified().is_ok());
    request.adverse_heat = None;
    assert_eq!(
        bc::value(&request).unwrap().state(),
        BoundaryState::Provisional
    );
    request.series.heat_basis = BoundaryHeatBasis::Daily {
        source: fc::source(),
    };
    assert_eq!(
        bc::value(&request).unwrap().state(),
        BoundaryState::Provisional
    );
    request.adverse_heat = Some(bc::bound(&request, rat(1, 5)));
    assert_eq!(
        bc::value(&request).unwrap().state(),
        BoundaryState::Provisional
    );
    request.adverse_heat = Some(bc::bound(&request, rat(1, 9)));
    let equality = bc::value(&request).unwrap();
    assert_eq!(
        equality.windows()[&q(1970, 1)].lower_share(),
        Some(rat(4, 5))
    );
    assert_eq!(
        equality.windows()[&q(1970, 1)].state(),
        BoundaryState::Provisional
    );
    assert_eq!(
        equality.windows()[&BoundaryWindowKey::Annual(1970)].state(),
        BoundaryState::Qualified
    );
    assert_eq!(equality.state(), BoundaryState::Provisional);
    bc::set_share(&mut request, rat(799, 1000));
    assert_eq!(bc::value(&request).unwrap().state(), BoundaryState::Failed);
    request.adverse_heat = None;
    bc::set_share(&mut request, rat(4, 5));
    assert_eq!(
        bc::value(&request).unwrap().state(),
        BoundaryState::Provisional
    );
}

#[test]
fn an_annual_lower_bound_failure_alone_keeps_the_panel_provisional() {
    let mut request = bc::qualified_request();
    request.adverse_heat = Some(bc::bound(&request, rat(1, 50)));
    // Independently filed annual/quarter values can disagree. Every point
    // value passes, but the annual lower bound must still meet the floor.
    request.annual_receipts.insert(
        1970,
        qc::source(
            FilingForm::Form2,
            filing_ytd_period(1970, 4, 0).unwrap(),
            "16",
            4100,
        ),
    );
    let view = bc::value(&request).unwrap();
    let annual = &view.windows()[&BoundaryWindowKey::Annual(1970)];
    assert_eq!(annual.share(), Some(rat(657, 820)));
    assert_eq!(annual.lower_share(), Some(rat(32_193, 41_000)));
    assert_eq!(annual.state(), BoundaryState::Provisional);
    for quarter in 1..=4 {
        assert_eq!(
            view.windows()[&q(1970, quarter)].state(),
            BoundaryState::Qualified
        );
    }
    assert_eq!(view.state(), BoundaryState::Provisional);
}

#[test]
fn xbrl_total_receipts_require_the_exact_system_dimension() {
    use std::collections::BTreeMap;
    let mut request = bc::request();
    let name = |local_name: &str| FilingQName {
        namespace: "urn:synthetic:gas-taxonomy".into(),
        local_name: local_name.into(),
    };
    let axis = name("SystemAxis");
    let member = FilingDimensionValue::Explicit(name("SystemOneMember"));
    let element = name("QuantityOfNaturalGasReceivedByUtility");
    let dimensions = BTreeMap::from([(axis.clone(), member.clone())]);
    let convert = |source: &FilingQuarterSource,
                   dimensions: BTreeMap<FilingQName, FilingDimensionValue>| {
        let selected = source.selected.as_ref().unwrap();
        let FilingValueView::Quantity { quantity, .. } = selected.fact().value() else {
            panic!("quantity fixture")
        };
        let mut cell = source.binding.cell.clone();
        cell.locator = FilingLocator::Xbrl {
            element: element.clone(),
            context: format!("synthetic-context-{}", selected.selection_digest()),
            dimensions,
        };
        qc::selected(
            cell,
            FilingValue::quantity(&energy(quantity.mantissa)).unwrap(),
            FilingVintage::OriginallyFiled,
            FilingReadMode::Operational,
        )
    };
    request.filing_system = BoundarySystemScope::Xbrl {
        system_axis: axis.clone(),
        system_member: member,
    };
    for source in request.annual_receipts.values_mut() {
        *source = convert(source, dimensions.clone());
    }
    for quarter in request.quarterly_receipts.values_mut() {
        quarter.contract.coordinate = FilingQuantityCoordinate::Xbrl {
            element: element.clone(),
            dimensions: dimensions.clone(),
        };
        let FilingQuarterInputs::Direct(source) = &mut quarter.inputs else {
            panic!("direct fixture")
        };
        *source = convert(source, dimensions.clone());
    }
    let valid = bc::value(&request).unwrap();
    assert!(
        valid
            .windows()
            .values()
            .all(|window| window.share() == Some(rat(9, 10)))
    );
    let other = BTreeMap::from([(
        axis,
        FilingDimensionValue::Explicit(name("SystemTwoMember")),
    )]);
    let source = request.annual_receipts.get_mut(&1970).unwrap();
    *source = convert(source, other);
    assert_eq!(
        bc::value(&request).unwrap().windows()[&BoundaryWindowKey::Annual(1970)].refusal(),
        Some(&BoundaryError::SourceMismatch)
    );
}

#[test]
fn viking_heat_margin_and_changed_input_recompute_the_state() {
    let mut request = bc::request();
    bc::set_share(&mut request, rat(4033, 5000)); // 0.8066, an explicitly synthetic panel.
    let view = bc::value(&request).unwrap();
    let margin = view.heat_margin().unwrap();
    assert_eq!(margin.minimum_quarter_share, rat(4033, 5000));
    assert_eq!(
        margin.break_even_gigajoules_per_thousand_cubic_metres,
        Some(rat(150_000, 4033))
    );
    assert_eq!(margin.maximum_adverse_fraction, rat(33, 4033));
    request.adverse_heat = Some(bc::bound(&request, rat(41, 5000))); // 0.82% adverse correction.
    let adverse = bc::value(&request).unwrap();
    assert_eq!(
        adverse.windows()[&q(1970, 1)].lower_share(),
        Some(rat(19_999_647, 25_000_000))
    );
    assert_eq!(adverse.state(), BoundaryState::Provisional);
    request.adverse_heat = Some(bc::bound(&request, rat(1, 200)));
    assert_eq!(
        bc::value(&request).unwrap().state(),
        BoundaryState::Qualified
    );
    bc::set_share(&mut request, rat(4018, 5000)); // Reproduced share 0.3 percentage points lower.
    let changed = bc::value(&request).unwrap();
    assert_eq!(
        changed.windows()[&q(1970, 1)].lower_share(),
        Some(rat(399_791, 500_000))
    );
    assert_eq!(changed.state(), BoundaryState::Provisional);
    assert_ne!(changed.fingerprint(), adverse.fingerprint());
}

#[test]
fn annual_break_even_and_minimum_quarter_diagnostics_are_distinct() {
    let mut request = bc::request();
    bc::set_share(&mut request, rat(3919, 5000)); // 78.38%, synthetic GTN arithmetic.
    request.series.heat_basis = BoundaryHeatBasis::Fixed {
        gigajoules_per_thousand_cubic_metres: rat(189, 5),
        source: fc::source(),
    };
    // One quarter is weaker than the annual weighted share.
    let date = CivilDate::new(1970, 1, 1).unwrap();
    request
        .series
        .days
        .iter_mut()
        .find(|day| day.date == date)
        .unwrap()
        .energy_gj = Some(Rational::ZERO);
    let view = bc::value(&request).unwrap();
    let annual = view.windows()[&BoundaryWindowKey::Annual(1968)]
        .break_even_gigajoules_per_thousand_cubic_metres()
        .unwrap();
    assert_eq!(annual, rat(151_200, 3919));
    let quarter = view
        .heat_margin()
        .unwrap()
        .break_even_gigajoules_per_thousand_cubic_metres
        .unwrap();
    assert!(quarter.checked_sub(annual).unwrap().is_positive());
    assert_eq!(view.state(), BoundaryState::Failed);
}

#[test]
fn every_required_window_rejects_a_missing_or_duplicate_day_and_keeps_denominator() {
    let base = bc::qualified_request();
    let original = bc::value(&base).unwrap();
    for (key, expected) in original.windows() {
        let date = expected.expected_period().start().to_utc().unwrap().date();
        let mut missing = base.clone();
        missing.series.days.retain(|day| day.date != date);
        let view = bc::value(&missing).unwrap();
        assert_eq!(view.windows().len(), 15);
        assert_eq!(view.windows()[key].missing_days(), &[date]);
        assert_eq!(view.windows()[key].receipts_dth(), expected.receipts_dth());
        assert_eq!(
            view.windows()[key].refusal(),
            Some(&BoundaryError::IncompleteDailySeries)
        );
        assert_eq!(view.state(), BoundaryState::Failed);
        let mut duplicate = base.clone();
        let row = duplicate
            .series
            .days
            .iter()
            .find(|day| day.date == date)
            .unwrap()
            .clone();
        duplicate.series.days.push(row);
        let view = bc::value(&duplicate).unwrap();
        assert_eq!(view.windows()[key].duplicate_days(), &[date]);
        assert_eq!(view.windows()[key].receipts_dth(), expected.receipts_dth());
        assert_eq!(
            view.windows()[key].refusal(),
            Some(&BoundaryError::IncompleteDailySeries)
        );
        assert_eq!(view.state(), BoundaryState::Failed);
    }
}

#[test]
fn leap_day_gap_and_duplicate_cannot_cancel_each_other_by_count() {
    let mut request = bc::request();
    let missing = CivilDate::new(1968, 2, 29).unwrap();
    let duplicate = CivilDate::new(1968, 2, 28).unwrap();
    request
        .series
        .days
        .iter_mut()
        .find(|day| day.date == missing)
        .unwrap()
        .date = duplicate;
    let view = bc::value(&request).unwrap();
    assert_eq!(request.series.days.len(), 1096);
    let window = &view.windows()[&q(1968, 1)];
    assert_eq!(window.missing_days(), &[missing]);
    assert_eq!(window.duplicate_days(), &[duplicate]);
    assert!(window.numerator_dth().is_none());
    assert!(window.share().is_none());
    assert_eq!(view.state(), BoundaryState::Failed);
}

#[test]
fn absent_annual_and_quarter_are_explicit_slots_not_a_smaller_successful_panel() {
    let mut request = bc::qualified_request();
    request.quarterly_receipts.remove(&(1969, 3));
    request.annual_receipts.remove(&1968);
    let view = bc::value(&request).unwrap();
    assert_eq!(view.windows().len(), 15);
    assert_eq!(
        view.windows()[&q(1969, 3)].refusal(),
        Some(&BoundaryError::MissingQuarterReceipts)
    );
    assert_eq!(
        view.windows()[&q(1969, 3)].expected_period(),
        filing_quarter_period(1969, 3, 0).unwrap()
    );
    assert_eq!(
        view.windows()[&BoundaryWindowKey::Annual(1968)].refusal(),
        Some(&BoundaryError::MissingAnnualReceipts)
    );
    assert_eq!(view.state(), BoundaryState::Failed);
}

#[test]
fn null_negative_and_overflowing_energy_are_unavailable_but_reported_zero_is_kept() {
    for energy in [None, Some(Rational::from_integer(-1))] {
        let mut request = bc::request();
        request.series.days[0].energy_gj = energy;
        let view = bc::value(&request).unwrap();
        assert_eq!(
            view.windows()[&q(1968, 1)].unavailable_days(),
            &[request.series.days[0].date]
        );
        assert_eq!(view.state(), BoundaryState::Failed);
    }
    let mut request = bc::request();
    request.series.days[0].energy_gj = Some(Rational::ZERO);
    assert!(
        bc::value(&request).unwrap().windows()[&q(1968, 1)]
            .refusal()
            .is_none()
    );
    request.series.days[0].energy_gj = Some(Rational::from_integer(i128::MAX));
    request.series.days[1].energy_gj = Some(Rational::from_integer(i128::MAX));
    let view = bc::value(&request).unwrap();
    assert_eq!(
        view.windows()[&q(1968, 1)].refusal(),
        Some(&BoundaryError::Arithmetic)
    );
    assert_eq!(view.windows().len(), 15);
}

#[test]
fn direct_ytd_and_q4_remainder_have_equal_ratios_and_distinct_construction_provenance() {
    let mut request = bc::request();
    let direct = bc::value(&request).unwrap();
    let year = 1970;
    let second = request.quarterly_receipts.get_mut(&(year, 2)).unwrap();
    second.inputs = FilingQuarterInputs::YtdDifference {
        current: qc::source(
            FilingForm::Form3Q,
            filing_ytd_period(year, 2, 0).unwrap(),
            "16",
            1810,
        ),
        previous: qc::source(
            FilingForm::Form3Q,
            filing_ytd_period(year, 1, 0).unwrap(),
            "16",
            900,
        ),
    };
    let fourth = request.quarterly_receipts.get_mut(&(year, 4)).unwrap();
    fourth.inputs = FilingQuarterInputs::AnnualMinusYtd {
        annual: request.annual_receipts[&year].clone(),
        through_q3: qc::source(
            FilingForm::Form3Q,
            filing_ytd_period(year, 3, 0).unwrap(),
            "16",
            2730,
        ),
    };
    let derived = bc::value(&request).unwrap();
    for quarter in [2, 4] {
        assert_eq!(
            derived.windows()[&q(year, quarter)].share(),
            direct.windows()[&q(year, quarter)].share()
        );
    }
    let remainder = derived.windows()[&q(year, 4)].quarter().unwrap();
    assert_eq!(remainder.value(), Rational::from_integer(920));
    assert_eq!(
        remainder.construction(),
        FilingQuarterConstruction::AnnualMinusYtd
    );
    assert!(!remainder.independent_of_annual());
    assert_ne!(direct.fingerprint(), derived.fingerprint());
}

#[test]
fn q4_ytd_400_less_300_is_100_without_fabricating_a_direct_observation() {
    let mut request = bc::request();
    let annual = qc::source(
        FilingForm::Form2,
        filing_ytd_period(1970, 4, 0).unwrap(),
        "16",
        400,
    );
    request.annual_receipts.insert(1970, annual.clone());
    request
        .quarterly_receipts
        .get_mut(&(1970, 4))
        .unwrap()
        .inputs = FilingQuarterInputs::AnnualMinusYtd {
        annual,
        through_q3: qc::source(
            FilingForm::Form3Q,
            filing_ytd_period(1970, 3, 0).unwrap(),
            "16",
            300,
        ),
    };
    let view = bc::value(&request).unwrap();
    assert_eq!(
        view.windows()[&q(1970, 4)].receipts_dth(),
        Some(Rational::from_integer(100))
    );
    assert!(
        !view.windows()[&q(1970, 4)]
            .quarter()
            .unwrap()
            .independent_of_annual()
    );
}

#[test]
fn wrong_entity_transport_only_zero_receipts_and_mismatched_annual_q4_refuse() {
    let mut request = bc::request();
    request.cid = scope("C000002");
    assert_eq!(
        bc::value(&request).unwrap().windows()[&BoundaryWindowKey::Annual(1970)].refusal(),
        Some(&BoundaryError::SourceMismatch)
    );
    request = bc::request();
    request
        .annual_receipts
        .get_mut(&1970)
        .unwrap()
        .binding
        .cell
        .locator = FilingLocator::PageLine {
        page: "520".into(),
        line: "transport-only".into(),
        column: Some("value".into()),
    };
    assert_eq!(
        bc::value(&request).unwrap().windows()[&BoundaryWindowKey::Annual(1970)].refusal(),
        Some(&BoundaryError::SourceMismatch)
    );
    request = bc::request();
    request.annual_receipts.insert(
        1970,
        qc::source(
            FilingForm::Form2,
            filing_ytd_period(1970, 4, 0).unwrap(),
            "16",
            0,
        ),
    );
    assert_eq!(
        bc::value(&request).unwrap().windows()[&BoundaryWindowKey::Annual(1970)].refusal(),
        Some(&BoundaryError::NonpositiveReceipts)
    );
    request = bc::request();
    request
        .quarterly_receipts
        .get_mut(&(1970, 4))
        .unwrap()
        .inputs = FilingQuarterInputs::Direct(request.annual_receipts[&1970].clone());
    assert_eq!(
        bc::value(&request).unwrap().windows()[&q(1970, 4)]
            .refusal()
            .unwrap()
            .refusal_code(),
        Some(247)
    );
}

#[test]
fn scheduled_energy_wrong_btu_basis_and_later_source_evidence_do_not_pass() {
    let mut request = bc::request();
    request.series.kind = BoundarySeriesKind::ScheduledGasEnergy;
    assert_eq!(bc::value(&request).unwrap_err().refusal_code(), Some(245));
    request = bc::request();
    request.energy_basis = BasisRow::new(
        BasisId::parse("BTU-THERMOCHEMICAL").unwrap(),
        Unit::Dth,
        BasisDefinition::Energy {
            btu: BtuDef::Thermochemical,
            joules_per_btu: Rational::from_integer(1054),
        },
        energy(1).basis_row().source().clone(),
    )
    .unwrap();
    assert_eq!(bc::value(&request), Err(BoundaryError::BasisMismatch));
    request = bc::request();
    request.series.publication = AvailabilityTime::at(time(32_000_002));
    assert_eq!(bc::value(&request).unwrap_err().refusal_code(), Some(208));
    request = bc::request();
    request.series.material_sequence = request.cut.sequence() + 1;
    assert_eq!(bc::value(&request).unwrap_err().refusal_code(), Some(208));
    request = bc::request();
    request
        .quarterly_receipts
        .get_mut(&(1970, 2))
        .unwrap()
        .contract
        .admission
        .available_to_decider = AvailabilityTime::at(time(32_000_002));
    assert_eq!(
        bc::value(&request).unwrap().windows()[&q(1970, 2)]
            .refusal()
            .unwrap()
            .refusal_code(),
        Some(208)
    );
}

#[test]
fn exact_series_scope_calendar_and_independent_heat_evidence_are_bound() {
    let mut request = bc::qualified_request();
    request.series.key.point = "other point".into();
    assert_eq!(bc::value(&request), Err(BoundaryError::SourceMismatch));
    request = bc::qualified_request();
    request.series.cut = records_common::known(11, 32_000_001);
    assert_eq!(bc::value(&request), Err(BoundaryError::SourceMismatch));
    request = bc::qualified_request();
    request.series.reporting_utc_offset_seconds = -18_000;
    assert_eq!(bc::value(&request), Err(BoundaryError::SourceMismatch));
    request = bc::qualified_request();
    let bound = request.adverse_heat.as_mut().unwrap();
    bound.source = fc::source();
    bound.admission.restrictions = qc::admission().restrictions;
    assert_eq!(bc::value(&request), Err(BoundaryError::SourceMismatch));
    request = bc::qualified_request();
    request.adverse_heat.as_mut().unwrap().period = filing_ytd_period(1970, 4, 0).unwrap();
    assert_eq!(bc::value(&request), Err(BoundaryError::SourceMismatch));
}

#[test]
fn a_heat_bound_cannot_follow_a_different_source_vintage_factor_or_calendar() {
    let original = bc::qualified_request();
    let mut revised = original.clone();
    revised.series.selection_digest = digest("same point, different admitted source vintage");
    assert_eq!(bc::value(&revised), Err(BoundaryError::SourceMismatch));
    revised.adverse_heat = Some(bc::bound(&revised, rat(1, 100)));
    assert_eq!(
        bc::value(&revised).unwrap().state(),
        BoundaryState::Qualified
    );

    let mut changed_factor = original.clone();
    changed_factor.series.heat_basis = BoundaryHeatBasis::Fixed {
        gigajoules_per_thousand_cubic_metres: rat(40, 1),
        source: fc::source(),
    };
    assert_eq!(
        bc::value(&changed_factor),
        Err(BoundaryError::SourceMismatch)
    );
    changed_factor.adverse_heat = Some(bc::bound(&changed_factor, rat(1, 100)));
    assert_eq!(
        bc::value(&changed_factor).unwrap().state(),
        BoundaryState::Qualified
    );

    let mut other_calendar = original;
    other_calendar
        .adverse_heat
        .as_mut()
        .unwrap()
        .reporting_utc_offset_seconds = -18_000;
    assert_eq!(
        bc::value(&other_calendar),
        Err(BoundaryError::SourceMismatch)
    );
}

#[test]
fn current_text_field_and_actual_source_rights_precede_all_diagnostics() {
    let mut request = bc::request();
    let allowed = bc::reader();
    assert!(matches!(
        request
            .project(&Label::public(), &allowed.context())
            .unwrap(),
        Projected::Visible(Ok(_))
    ));
    let mut missing_field = bc::reader();
    missing_field
        .usage
        .sources
        .get_mut(&qc::rights())
        .unwrap()
        .fields
        .clear();
    request.cid = scope("invalid-cid");
    assert!(matches!(
        request
            .project(&Label::public(), &missing_field.context())
            .unwrap(),
        Projected::NotFound
    ));
    let mut typed_only = qc::reader();
    typed_only
        .usage
        .sources
        .get_mut(&qc::rights())
        .unwrap()
        .fields
        .insert(scope("cer.gas.series"));
    assert!(matches!(
        request
            .project(&Label::public(), &typed_only.context())
            .unwrap(),
        Projected::NotFound
    ));
    request = bc::request();
    let source = request.annual_receipts.get_mut(&1970).unwrap();
    let other =
        SourceSha256::parse_hex("cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc")
            .unwrap();
    source.selected = qc::selected_with_raw_source(
        source.binding.cell.clone(),
        FilingValue::quantity(&energy(3650)).unwrap(),
        FilingVintage::OriginallyFiled,
        FilingReadMode::Operational,
        other,
        false,
    )
    .selected;
    assert!(matches!(
        request
            .project(&Label::public(), &allowed.context())
            .unwrap(),
        Projected::NotFound
    ));
    request = bc::request();
    let mut revoked = bc::reader();
    revoked.usage.sources.remove(&qc::rights());
    assert!(matches!(
        request
            .project(&Label::public(), &revoked.context())
            .unwrap(),
        Projected::NotFound
    ));
}

#[test]
fn canonical_identity_preserves_order_equivalence_and_every_provenance_change() {
    let request = bc::request();
    let original = bc::value(&request).unwrap();
    let mut shuffled = request.clone();
    shuffled.series.days.reverse();
    let replay = bc::value(&shuffled).unwrap();
    assert_eq!(replay, original);
    let mut equivalent = request.clone();
    for day in &mut equivalent.series.days {
        let value = day.energy_gj.unwrap();
        day.energy_gj =
            Some(Rational::new(value.numerator() * 2, value.denominator() * 2).unwrap());
    }
    assert_eq!(
        bc::value(&equivalent).unwrap().fingerprint(),
        original.fingerprint()
    );
    let mut changed = request.clone();
    changed.series.days[0].locator.push_str(" revised locator");
    assert_ne!(
        bc::value(&changed).unwrap().fingerprint(),
        original.fingerprint()
    );
    changed = request.clone();
    changed
        .series
        .material_witnesses
        .insert(digest("additional source admission"));
    assert_ne!(
        bc::value(&changed).unwrap().fingerprint(),
        original.fingerprint()
    );
    changed = request.clone();
    changed.mapping_source = bc::heat_bound_source();
    changed.admission.restrictions.rights =
        RightsManifest::new([qc::rights(), bc::heat_rights()]).unwrap();
    assert_ne!(
        bc::value(&changed).unwrap().fingerprint(),
        original.fingerprint()
    );
    let mut missing = request;
    missing.annual_receipts.get_mut(&1969).unwrap().selected = None;
    let absent = bc::value(&missing).unwrap();
    missing
        .annual_receipts
        .get_mut(&1969)
        .unwrap()
        .binding
        .extraction
        .parser_version = scope("v2");
    assert_ne!(
        bc::value(&missing).unwrap().fingerprint(),
        absent.fingerprint()
    );
}
