//! Synthetic specification regressions. No fixture is an official PDA, captured
//! measurement, operating acceptance, independently qualified gate or posted PPA.
use super::*;
use fpline_claim::*;
use fpline_core::{ContractId, CurtailmentEventId, MeasurementVintageId, NominationId, ReceiptId, RuntimeId, ScheduledQuantityId};
use fpline_formats::allocation::{CurtailmentCitation, NaesbCycle, PriorityClass};
use fpline_time::{AvailabilityTime, CalendarEvidence, CivilDate, LegalTime, LocalTime, SupportedTime,
    TimeEvidence, TimeSource, ZoneDatabase};

const TZ_BYTES: &[u8] = include_bytes!("../../../fpline-time/fixtures/iana-2026c/America_Chicago.tzif");
fn digest(value: &str) -> Digest { hash(value.as_bytes()) }
fn scope(value: &str) -> ScopeId { ScopeId::parse(value).unwrap() }
fn ratio(n: i128, d: u128) -> Rational { Rational::new(n, d).unwrap() }
fn quantity(n: i128) -> QtyParts {
    QtyParts { mantissa: n, scale: 0, kind: "Dth".into(), basis: "BASE-DTH-IT".into(),
        source_scale: 0, reporting_scale: 0, currency: None }
}
fn party(index: usize) -> AllocationParty {
    AllocationParty::ShipperContract { shipper_id: format!("synthetic-shipper-{index}"),
        contract_id: ContractId::parse(&format!("CTR-SYNTHETIC-{index}")).unwrap() }
}
fn operator() -> AllocationParty { AllocationParty::ObaOperatorAccount { operator_account_id: "synthetic-operator".into() } }
fn receipt(label: &str) -> ReceiptRef {
    ReceiptRef { receipt_id: ReceiptId::parse(&format!("rcpt_{label}")).unwrap(), digest: digest(label).into_bytes() }
}
fn registry() -> Registry {
    Registry::load("tolerances", include_str!("../../../../registries/tolerances.toml")).unwrap()
}
fn zones() -> ZoneDatabase {
    ZoneDatabase::from_tzif("2026c", "America/Chicago", TZ_BYTES, hash(TZ_BYTES)).unwrap()
}
fn day(date: CivilDate) -> GasDay {
    let zones = zones();
    fpline_time::GasDayCalendar::new(CalendarId::parse("CAL-ALLOCATION-SYNTHETIC").unwrap(),
        "America/Chicago", LocalTime::new(9, 0, 0).unwrap(), zones.snapshot(),
        CalendarEvidence::synthetic("BD-338 synthetic test calendar", digest("synthetic-calendar")).unwrap())
        .unwrap().day(date, &zones).unwrap()
}

fn request(method: PdaMethod, measured: i128, scheduled: [i128; 2]) -> AllocationRequest {
    let gas_day = day(CivilDate::new(2026, 1, 1).unwrap());
    let mut parties = vec![party(0), party(1)];
    if matches!(method, PdaMethod::Oba { .. }) { parties.push(operator()); }
    let world = WorldId::parse("sim.allocationtest.1234abcd").unwrap();
    let context = AllocationContext { world: world.clone(),
        cut: QueryCut::new(RuntimeId::parse("anc_allocation").unwrap(), 20, gas_day.span().end().checked_add_seconds(100).unwrap()).unwrap(),
        input_anchor: digest("synthetic-input-anchor"), gas_day: gas_day.clone(), schedule_vintage: 3,
        allowed_source_scopes: BTreeSet::from(["synthetic-allocation".into()]) };
    let contract = PdaContract { identity: scope("synthetic-PDA"), point: PointId::parse("PT-SYNTHETIC").unwrap(),
        calendar: gas_day.calendar().id().clone(), direction: FlowDirection::Receipt, component: scope("gas-energy"),
        quantum: quantity(1), parties, method, remainder: RemainderRule::LargestRemainder, zero_weight_residual: None };
    let source = SourceContext { world, direction: contract.direction, component: contract.component.clone(),
        support: gas_day.span(), available_at: gas_day.span().end(), admitted_sequence: 2,
        access_scope: "synthetic-allocation".into(),
        admission: digest("synthetic-source-admission") };
    let key = gas_day_key(&gas_day).unwrap();
    let measurement = SourcedMeasurement { record: MeasurementVintage {
        id: MeasurementVintageId::parse("ms_synthetic_v1").unwrap(), point: contract.point.clone(), gas_day: key,
        vintage: 1, measured_qty: quantity(measured), basis_ref: contract.quantum.basis.clone(), source_receipt: receipt("measurement_v1"),
    }, source: source.clone() };
    let schedules = scheduled.iter().enumerate().map(|(index, q)| SourcedSchedule {
        party: party(index), vintage: context.schedule_vintage, source: source.clone(),
        record: ScheduledQuantity { id: ScheduledQuantityId::parse(&format!("sch_synthetic_{index}")).unwrap(),
            nom: NominationId::parse(&format!("nom_synthetic_{index}")).unwrap(), point: contract.point.clone(), gas_day: key,
            cycle: NaesbCycle::Intraday3, qty: quantity(*q), priority_class: PriorityClass::FirmPrimary,
            binding_constraint: None, bumped_qty: quantity(0), epsq: quantity(0),
            posted_receipt: Some(receipt(&format!("schedule_{index}"))), receipt_scope: source.access_scope.clone(), curtailment_ref: None }
    }).collect();
    let determinant = match &contract.method {
        PdaMethod::ProRata { determinant } | PdaMethod::Theoretical { determinant }
            if *determinant != WeightDeterminant::FinalScheduled => Some(*determinant), _ => None,
    };
    let weights = determinant.map(|determinant| [3, 1].iter().enumerate().map(|(index, q)| SourcedWeight {
        party: party(index), determinant, point: contract.point.clone(), gas_day: key, vintage: 7,
        quantity: quantity(*q), receipt: receipt(&format!("weight_{index}")), source: source.clone(),
    }).collect()).unwrap_or_default();
    AllocationRequest { contract, context, measurement, schedules, weights }
}

// Internal synthetic setup only. The public API has no constructor accepting
// arbitrary authorization fields. A separate regression below exercises the
// real LegalHistory interval-selection path.
fn fixture_authority(request: &AllocationRequest) -> PdaAuthorization {
    let contract_digest = request.contract.digest().unwrap();
    PdaAuthorization { contract_digest,
        fact: LegalFactId::parse(&format!("lf_{contract_digest}")).unwrap(), world: request.context.world.clone(),
        cut: request.context.cut.clone(), effective: request.context.gas_day.span(),
        selected_at: request.context.gas_day.span().start(), selected_support: request.context.gas_day.span(),
        selection_digest: digest("synthetic-interval-selection"), status: LegalStatus::Final { judicial_review_pending: false },
        witness: digest("synthetic-status-witness"),
        sources: BTreeSet::from([SourceSha256::parse_hex(&digest("synthetic-legal-source").to_hex()).unwrap()]),
        refund_conditions: BTreeSet::new() }
}
fn run(request: &AllocationRequest) -> AllocationReceipt { allocate(request, &fixture_authority(request), &registry()).unwrap() }
fn assert_exact(result: &AllocationReceipt) {
    result.verify_identity().unwrap();
    assert_eq!(hash(result.canonical_bytes()), result.digest());
    assert_eq!(result.quanta().iter().copied().sum::<i128>(), result.identity().measured_quanta);
    for row in result.allocations() {
        row.validate().unwrap();
        assert_eq!(fpline_formats::allocation::decode_allocation(&row.encode().unwrap()).unwrap(), *row);
    }
}
fn corrected(mut request: AllocationRequest, measured: i128) -> AllocationRequest {
    request.measurement.record.id = MeasurementVintageId::parse("ms_synthetic_v2").unwrap();
    request.measurement.record.vintage += 1;
    request.measurement.record.measured_qty = quantity(measured);
    request.measurement.record.source_receipt = receipt("measurement_v2");
    request
}

#[test]
fn oba_signed_minus_zero_plus_five_has_a_typed_owner() {
    for residual in [-5, 0, 5] {
        let input = request(PdaMethod::Oba { account: operator() }, 100 + residual, [60, 40]);
        let result = run(&input);
        assert_eq!(result.quanta(), &[60, 40, residual]);
        assert_eq!(result.residue_account(), Some(&operator()));
        assert_eq!(result.residue_quanta(), residual);
        assert!(result.allocations().iter().all(|row| row.state == AllocationState::Provisional));
        assert_exact(&result);
    }
}

#[test]
fn confirmed_and_final_scheduled_determinants_are_distinct() {
    let scheduled = request(PdaMethod::ProRata { determinant: WeightDeterminant::FinalScheduled }, 80, [60, 40]);
    let confirmed = request(PdaMethod::ProRata { determinant: WeightDeterminant::ConfirmedNomination }, 80, [60, 40]);
    assert_eq!(run(&scheduled).quanta(), &[48, 32]);
    assert_eq!(run(&confirmed).quanta(), &[60, 20]);
    assert!(run(&confirmed).sources().iter().any(|s| s.role == "pda-weight"));
    assert_ne!(run(&scheduled).digest(), run(&confirmed).digest());
}

#[test]
fn ranked_waterfall_and_swing_have_different_shortage_semantics() {
    for (measured, ranked, swing) in [(20, [20, 0], [60, -40]), (95, [60, 35], [60, 35]), (110, [60, 50], [60, 50]), (-5, [0, -5], [60, -65])] {
        assert_eq!(run(&request(PdaMethod::Ranked, measured, [60, 40])).quanta(), &ranked);
        assert_eq!(run(&request(PdaMethod::Swing { account: party(1) }, measured, [60, 40])).quanta(), &swing);
    }
    let mut inverted = request(PdaMethod::Ranked, 20, [60, 40]);
    inverted.schedules[0].record.priority_class = PriorityClass::Interruptible;
    assert_eq!(allocate(&inverted, &fixture_authority(&inverted), &registry()).unwrap_err(), AllocationError::MethodNotInPda);
}

#[test]
fn fixed_percentages_and_well_tests_use_exact_signed_largest_remainders() {
    let method = PdaMethod::Percentage { shares: vec![FixedShare { party: party(0), fraction: ratio(1, 2) },
        FixedShare { party: party(1), fraction: ratio(1, 2) }] };
    for (measured, expected) in [(5, [3, 2]), (-5, [-3, -2]), (0, [0, 0])] {
        let result = run(&request(method.clone(), measured, [60, 40]));
        assert_eq!(result.quanta(), &expected);
        assert_exact(&result);
    }
    let theoretical = request(PdaMethod::Theoretical { determinant: WeightDeterminant::TheoreticalVolume }, 7, [60, 40]);
    let well = request(PdaMethod::Theoretical { determinant: WeightDeterminant::WellTest }, 7, [60, 40]);
    assert_eq!(run(&theoretical).quanta(), &[5, 2]);
    assert_eq!(run(&well).quanta(), &[5, 2]);
    assert_ne!(run(&well).digest(), run(&theoretical).digest());
}

#[test]
fn zero_denominator_requires_an_explicit_lawful_residual_account() {
    let mut input = request(PdaMethod::ProRata { determinant: WeightDeterminant::FinalScheduled }, 5, [0, 0]);
    assert_eq!(allocate(&input, &fixture_authority(&input), &registry()).unwrap_err().refusal_code(), Some(101));
    input.contract.zero_weight_residual = Some(party(1));
    let result = run(&input);
    assert_eq!(result.quanta(), &[0, 5]);
    assert_eq!(result.residue_account(), Some(&party(1)));
    input.measurement.record.measured_qty = quantity(-5);
    assert_eq!(run(&input).quanta(), &[0, -5]);
    input.contract.zero_weight_residual = None;
    input.measurement.record.measured_qty = quantity(0);
    assert_eq!(run(&input).quanta(), &[0, 0]);
}

#[test]
fn pda_may_assign_rounding_to_an_account_instead_of_largest_remainder() {
    let mut input = request(PdaMethod::ProRata { determinant: WeightDeterminant::FinalScheduled }, 5, [1, 1]);
    input.contract.remainder = RemainderRule::ResidualAccount(party(1));
    let result = run(&input);
    assert_eq!(result.quanta(), &[2, 3]);
    assert_eq!(result.residue_quanta(), 1);
    let authority = fixture_authority(&input);
    input.contract.remainder = RemainderRule::LargestRemainder;
    assert_eq!(allocate(&input, &authority, &registry()).unwrap_err(), AllocationError::MethodNotInPda);
}

#[test]
fn caller_permutations_preserve_contractual_order_and_canonical_receipts() {
    let mut input = request(PdaMethod::ProRata { determinant: WeightDeterminant::ConfirmedNomination }, 11, [60, 40]);
    let expected = run(&input);
    input.schedules.reverse(); input.weights.reverse();
    assert_eq!(run(&input), expected);
    let mut input = request(PdaMethod::Percentage { shares: vec![FixedShare { party: party(0), fraction: ratio(1, 2) },
        FixedShare { party: party(1), fraction: ratio(1, 2) }] }, 5, [1, 1]);
    let terms = input.contract.digest().unwrap(); let expected = run(&input);
    if let PdaMethod::Percentage { shares } = &mut input.contract.method { shares.reverse(); }
    assert_eq!(input.contract.digest().unwrap(), terms);
    assert_eq!(run(&input).canonical_bytes(), expected.canonical_bytes());
    input.contract.parties.reverse();
    assert_eq!(run(&input).quanta(), &[3, 2]);
    assert_eq!(run(&input).allocations()[0].party, party(1));
}

#[test]
fn correction_appends_signed_delta_witness_without_mutating_predecessor() {
    let input = request(PdaMethod::Oba { account: operator() }, 95, [60, 40]);
    let original = run(&input); let before = original.canonical_bytes().to_vec();
    let next = corrected(input, 105);
    let correction = correct(&original, original.digest(), &next, &fixture_authority(&next), &registry()).unwrap();
    assert_eq!(correction.deltas().iter().map(|d| d.quanta).collect::<Vec<_>>(), [0, 0, 10]);
    assert_eq!(correction.measured_delta_quanta(), 10);
    assert_eq!(hash(correction.canonical_bytes()), correction.digest());
    assert_eq!(original.canonical_bytes(), before);
    assert_eq!(correction.allocation().predecessor(), Some(original.digest()));
    for (prior, replacement) in original.allocations().iter().zip(correction.allocation().allocations()) {
        assert_eq!(replacement.supersedes.as_ref(), Some(&prior.id));
        assert_eq!(replacement.state, AllocationState::PriorPeriodAdjusted);
        assert_ne!(replacement.id, prior.id);
    }
    assert_exact(correction.allocation());
    assert_eq!(correct(&original, original.digest(), &next, &fixture_authority(&next), &registry()).unwrap(), correction);
}

#[test]
fn corrections_fail_closed_for_stale_identity_mutation_and_schedule_drift() {
    let input = request(PdaMethod::ProRata { determinant: WeightDeterminant::ConfirmedNomination }, 95, [60, 40]);
    let original = run(&input);
    let next = corrected(input.clone(), 105);
    assert_eq!(correct(&original, digest("wrong-predecessor"), &next, &fixture_authority(&next), &registry()).unwrap_err(), AllocationError::StaleAnchor);
    let mut changed = next.clone(); changed.schedules[0].record.qty = quantity(61);
    assert_eq!(correct(&original, original.digest(), &changed, &fixture_authority(&changed), &registry()).unwrap_err(), AllocationError::EditNotSupersede);
    let mut changed = next.clone(); changed.weights[0].quantity = quantity(4);
    assert_eq!(correct(&original, original.digest(), &changed, &fixture_authority(&changed), &registry()).unwrap_err(), AllocationError::EditNotSupersede);
    let mut changed = next.clone(); changed.measurement.record.id = original.measurement.id.clone();
    assert_eq!(correct(&original, original.digest(), &changed, &fixture_authority(&changed), &registry()).unwrap_err(), AllocationError::EditNotSupersede);
    assert_eq!(correct(&original, original.digest(), &input, &fixture_authority(&input), &registry()).unwrap_err(), AllocationError::EditNotSupersede);
    let mut older = next.clone(); older.measurement.record.vintage = 0;
    assert_eq!(correct(&original, original.digest(), &older, &fixture_authority(&older), &registry()).unwrap_err(), AllocationError::ClosedVintageMutation);
    let mut changed = next; changed.contract.direction = FlowDirection::Delivery;
    assert_eq!(correct(&original, original.digest(), &changed, &fixture_authority(&changed), &registry()).unwrap_err(), AllocationError::MethodNotInPda);
}

#[test]
fn corrections_cannot_rewind_knowledge_or_rebind_an_immutable_anchor() {
    let input = request(PdaMethod::Oba { account: operator() }, 95, [60, 40]);
    let original = run(&input);
    let next = corrected(input, 105);
    for (anchor, sequence, time_offset, input_anchor) in [
        ("anc_older", 19, 0, digest("older-anchor")),
        ("anc_older", 20, -1, digest("older-anchor")),
        ("anc_allocation", 21, 0, next.context.input_anchor),
        ("anc_allocation", 20, 0, digest("changed-anchor-content")),
    ] {
        let mut changed = next.clone();
        changed.context.cut = QueryCut::new(RuntimeId::parse(anchor).unwrap(), sequence,
            next.context.cut.at().checked_add_seconds(time_offset).unwrap()).unwrap();
        changed.context.input_anchor = input_anchor;
        assert_eq!(correct(&original, original.digest(), &changed, &fixture_authority(&changed), &registry()).unwrap_err(),
            AllocationError::StaleAnchor);
    }
    let mut advanced = next;
    advanced.context.cut = QueryCut::new(RuntimeId::parse("anc_newer").unwrap(), 21,
        advanced.context.cut.at().checked_add_seconds(1).unwrap()).unwrap();
    advanced.context.input_anchor = digest("newer-anchor-content");
    assert_exact(correct(&original, original.digest(), &advanced, &fixture_authority(&advanced), &registry()).unwrap().allocation());
}

#[test]
fn a_correction_cannot_substitute_a_different_exact_tolerance_row() {
    let input = request(PdaMethod::Ranked, 95, [60, 40]);
    let original = run(&input); let next = corrected(input, 100);
    let changed_text = include_str!("../../../../registries/tolerances.toml")
        .replace("signed difference between settlement quantum allocation sum and measurement", "unrelated exact quantity");
    let changed = Registry::load("tolerances", &changed_text).unwrap();
    assert_ne!(registry().tolerance(IDENTITY_TOLERANCE).unwrap().content_digest(), changed.tolerance(IDENTITY_TOLERANCE).unwrap().content_digest());
    assert_eq!(correct(&original, original.digest(), &next, &fixture_authority(&next), &changed).unwrap_err(), AllocationError::ToleranceUnregistered);
}

#[test]
fn source_identity_basis_quantum_availability_and_registered_tolerance_are_checked() {
    let input = request(PdaMethod::ProRata { determinant: WeightDeterminant::FinalScheduled }, 95, [60, 40]);
    let authority = fixture_authority(&input); let tolerances = registry();
    let check = |changed: &AllocationRequest, error| assert_eq!(allocate(changed, &authority, &tolerances).unwrap_err(), error);
    let mut changed = input.clone(); changed.measurement.source.world = WorldId::parse("shp.another").unwrap(); check(&changed, AllocationError::WorldMismatch);
    let mut changed = input.clone(); changed.measurement.source.direction = FlowDirection::Delivery; check(&changed, AllocationError::SupportMismatch);
    let mut changed = input.clone(); changed.measurement.source.component = scope("liquid-volume"); check(&changed, AllocationError::SupportMismatch);
    let mut changed = input.clone(); changed.measurement.record.point = PointId::parse("PT-ANOTHER").unwrap(); check(&changed, AllocationError::SupportMismatch);
    let mut changed = input.clone(); changed.measurement.record.measured_qty.basis = "BASE-OTHER".into(); check(&changed, AllocationError::BasisMismatch);
    let mut changed = input.clone(); changed.measurement.record.measured_qty.scale = 1;
    check(&changed, AllocationError::AllocationIncomplete("quantity is not an integer settlement quantum"));
    let mut changed = input.clone(); changed.measurement.source.available_at = changed.context.cut.at().checked_add_seconds(1).unwrap(); check(&changed, AllocationError::AvailabilityLookahead);
    let mut changed = input.clone(); changed.schedules[0].source.access_scope = "another-shipper".into(); check(&changed, AllocationError::SourceScopeMismatch);
    let mut changed = input.clone(); changed.schedules[0].record.posted_receipt = None; check(&changed, AllocationError::AllocationIncomplete("uncommitted schedule"));
    let mut changed = input.clone(); changed.schedules.push(changed.schedules[0].clone()); check(&changed, AllocationError::AllocationIncomplete("duplicate or operator schedule"));
    let mut changed = input.clone(); changed.schedules[0].vintage += 1; check(&changed, AllocationError::EditNotSupersede);
    let mut changed = input.clone(); changed.measurement.source.admitted_sequence = 0; check(&changed, AllocationError::StaleAnchor);
    let mut changed = input.clone(); changed.measurement.source.admitted_sequence = changed.context.cut.sequence() + 1; check(&changed, AllocationError::StaleAnchor);
    let wrong = Registry::load("tolerances", include_str!("../../../../registries/tolerances.toml").replace(IDENTITY_TOLERANCE, "TOL-UNRELATED").as_str()).unwrap();
    assert_eq!(allocate(&input, &authority, &wrong).unwrap_err(), AllocationError::ToleranceUnregistered);
}

#[test]
fn an_oba_only_roster_cannot_bypass_source_scope_token_validation() {
    let mut input = request(PdaMethod::Oba { account: operator() }, 5, [0, 0]);
    input.contract.parties = vec![operator()]; input.schedules.clear();
    for invalid in ["", " synthetic-allocation", "synthetic-allocation\n"] {
        input.context.allowed_source_scopes = BTreeSet::from([invalid.into()]);
        input.measurement.source.access_scope = invalid.into();
        assert_eq!(allocate(&input, &fixture_authority(&input), &registry()).unwrap_err(), AllocationError::SourceScopeMismatch);
    }
}

#[test]
fn curtailment_citations_survive_exactly_and_cannot_cross_an_unapproved_scope() {
    let mut input = request(PdaMethod::Swing { account: party(1) }, 95, [60, 40]);
    let citation = CurtailmentCitation { curtailment_id: CurtailmentEventId::parse("curt_synthetic").unwrap(),
        event_digest: digest("synthetic-curtailment").into_bytes(), originating_receipt: receipt("curtailment"),
        source_access_scope: "synthetic-allocation".into() };
    input.schedules[0].record.curtailment_ref = Some(citation.clone());
    let result = run(&input);
    assert_eq!(result.allocations()[0].curtailment_ref, Some(citation.clone()));
    let next = corrected(input.clone(), 90);
    let correction = correct(&result, result.digest(), &next, &fixture_authority(&next), &registry()).unwrap();
    assert_eq!(correction.allocation().allocations()[0].curtailment_ref, Some(citation));
    input.schedules[0].record.curtailment_ref.as_mut().unwrap().source_access_scope = "unapproved-shipper".into();
    assert_eq!(allocate(&input, &fixture_authority(&input), &registry()).unwrap_err(), AllocationError::SourceScopeMismatch);
}

#[test]
fn actual_dst_day_boundaries_are_required_without_a_twenty_four_hour_default() {
    for (date, expected_hours) in [(CivilDate::new(2026, 3, 7).unwrap(), 23), (CivilDate::new(2026, 10, 31).unwrap(), 25)] {
        let mut input = request(PdaMethod::Ranked, 100, [60, 40]);
        replace_day(&mut input, day(date));
        assert_eq!(input.context.gas_day.hours().unwrap(), expected_hours);
        assert_exact(&run(&input));
        let start = input.context.gas_day.span().start();
        input.measurement.source.support = TimeInterval::new(start, start.checked_add_seconds(86_400).unwrap()).unwrap();
        assert_eq!(allocate(&input, &fixture_authority(&input), &registry()).unwrap_err(), AllocationError::GasDayBoundaryMismatch);
    }
}

fn replace_day(input: &mut AllocationRequest, gas_day: GasDay) {
    let key = gas_day_key(&gas_day).unwrap();
    input.context.cut = QueryCut::new(RuntimeId::parse("anc_allocation").unwrap(), 20, gas_day.span().end().checked_add_seconds(100).unwrap()).unwrap();
    input.measurement.record.gas_day = key;
    input.measurement.source.support = gas_day.span(); input.measurement.source.available_at = gas_day.span().end();
    for schedule in &mut input.schedules {
        schedule.record.gas_day = key; schedule.source.support = gas_day.span(); schedule.source.available_at = gas_day.span().end();
    }
    for weight in &mut input.weights {
        weight.gas_day = key; weight.source.support = gas_day.span(); weight.source.available_at = gas_day.span().end();
    }
    input.context.gas_day = gas_day;
}

#[test]
fn six_methods_each_have_one_thousand_synthetic_point_days_against_independent_rules() {
    let methods = [PdaMethod::Oba { account: operator() },
        PdaMethod::ProRata { determinant: WeightDeterminant::ConfirmedNomination }, PdaMethod::Ranked,
        PdaMethod::Swing { account: party(1) },
        PdaMethod::Percentage { shares: vec![FixedShare { party: party(0), fraction: ratio(3, 4) }, FixedShare { party: party(1), fraction: ratio(1, 4) }] },
        PdaMethod::Theoretical { determinant: WeightDeterminant::WellTest }];
    let tolerances = registry(); let zones = zones();
    let base = CivilDate::new(2026, 1, 1).unwrap();
    for (method_index, method) in methods.into_iter().enumerate() {
        let template = request(method, 0, [60, 40]);
        for sample in 0..1000i64 {
            let measured = i128::from((sample * 37) % 211) - 5;
            let mut input = template.clone();
            let gas_day = input.context.gas_day.calendar().day(base.checked_add_days(sample).unwrap(), &zones).unwrap();
            replace_day(&mut input, gas_day); input.measurement.record.measured_qty = quantity(measured);
            let result = allocate(&input, &fixture_authority(&input), &tolerances).unwrap();
            let expected = match method_index {
                0 => vec![60, 40, measured - 100],
                2 => { let first = measured.clamp(0, 60); vec![first, measured - first] },
                3 => vec![60, measured - 60],
                _ => {
                    // Independent quotient/modulo oracle for the exact 3:1
                    // shares, with declared order breaking equal remainders.
                    let total = measured.abs(); let mut first = total * 3 / 4; let mut second = total / 4;
                    if first + second != total {
                        if total * 3 % 4 >= total % 4 { first += 1; } else { second += 1; }
                    }
                    vec![first * measured.signum(), second * measured.signum()]
                }
            };
            assert_eq!(result.quanta(), expected, "method {method_index}, sample {sample}");
            assert_exact(&result);
            let next = corrected(input, measured + 7);
            let correction = correct(&result, result.digest(), &next, &fixture_authority(&next), &tolerances).unwrap();
            assert_eq!(correction.deltas().iter().map(|d| d.quanta).sum::<i128>(), 7);
        }
    }
}

#[test]
fn checked_i128_failure_never_returns_a_partial_allocation() {
    let mut input = request(PdaMethod::Oba { account: operator() }, 1, [i128::MAX, 1]);
    assert_eq!(allocate(&input, &fixture_authority(&input), &registry()).unwrap_err(), AllocationError::ArithmeticOverflow);
    input.schedules[1].record.qty = quantity(0);
    assert_exact(&run(&input));
}

fn selected_legal_history(input: &AllocationRequest, status: LegalStatus, terms: Digest) -> LegalIntervalSelection {
    let world = input.context.world.clone(); let span = input.context.gas_day.span();
    let at = span.start().checked_add_seconds(-100).unwrap();
    let source = SourceSha256::parse_hex(&digest("synthetic-source-sha256").to_hex()).unwrap();
    let act = RecordedIssuerAct::from_admitted(IssuerAct { actor: scope("synthetic-operator"), role: scope("point-operator"),
        world: world.clone(), at, receipt: digest("synthetic-issuer-act"), origin: IssuerActOrigin::Simulated }, SupportedTime::at(at)).unwrap();
    let fact = LegalFact::from_admitted_act(LegalFactSpec {
        kind: LegalKind::ContractTerm, issuer: Issuer::Operator(scope("synthetic-operator")),
        instrument: LegalInstrument { identity: scope("synthetic-PDA"), version: scope("v1"), locator: "synthetic/PDA/point-day".into() },
        act, payload: LegalPayload::right(scope(input.contract.point.as_str()), terms).unwrap(),
        time: LegalTime::new(SupportedTime::at(at), span, AvailabilityTime::at(at), TimeEvidence::new(TimeSource::Filing, at, Some(0)).unwrap()),
        status, retroactivity: Retroactivity::None, jurisdiction: Jurisdiction::Nga4, record_support: None,
        conditions: BTreeSet::new(), refund_conditions: BTreeSet::new(),
        provenance: RecordProvenance { sources: BTreeSet::from([source]), ..RecordProvenance::default() },
        input_restrictions: BTreeMap::from([(RecordInputId::Source(source), SourceRestrictions { label: Label::public(), rights: RightsManifest::default() })]),
        confidentiality: Label::public(), rights: RightsManifest::default(), existence: Existence::ContentOnly,
    }, &Label::public()).unwrap();
    let history = LegalHistory::from_admitted(vec![AdmittedLegalVersion { fact, admitted_sequence: 1, ordinal: 0,
        available_to_decider: AvailabilityTime::at(at), witness: LegalWitness { digest: digest("synthetic-legal-witness"), invalidated_at_sequence: None } }]).unwrap();
    let viewer = ViewerContext::from_resolved(world.clone(), Recipient::Principal(scope("reviewer")), scope("synthetic-validation"), input.context.cut.at());
    let policy = DisclosurePolicy::new(1, vec![(world.clone(), Label::public())], vec![], vec![]).unwrap();
    let usage = DisclosureUse { venue: DisclosureVenue::Internal(scope("synthetic-validation")), form: DisclosureForm::TypedValue, sources: BTreeMap::new() };
    let context = ViewContext { viewer: &viewer, policy: &policy, usage: &usage };
    match history.project_interval(&world, span, &input.context.cut, &context).unwrap() {
        Projected::Visible(result) => result.unwrap(),
        other => panic!("expected disclosed synthetic legal selection: {other:?}"),
    }
}

#[test]
fn selected_legal_history_must_authorize_the_exact_terms_and_complete_day() {
    let input = request(PdaMethod::ProRata { determinant: WeightDeterminant::FinalScheduled }, 95, [60, 40]);
    let selected = selected_legal_history(&input, LegalStatus::Final { judicial_review_pending: false }, input.contract.digest().unwrap());
    let authority = PdaAuthorization::from_selected(&input.contract, &selected).unwrap();
    assert_exact(&allocate(&input, &authority, &registry()).unwrap());
    let mut changed = input.clone(); changed.contract.method = PdaMethod::Ranked;
    assert_eq!(PdaAuthorization::from_selected(&changed.contract, &selected).unwrap_err(), AllocationError::MethodNotInPda);
    let filed = selected_legal_history(&input, LegalStatus::Filed, input.contract.digest().unwrap());
    assert_eq!(PdaAuthorization::from_selected(&input.contract, &filed).unwrap_err(), AllocationError::LegalStatusInsufficient);
    let wrong_terms = selected_legal_history(&input, LegalStatus::Final { judicial_review_pending: false }, digest("unrelated-terms"));
    assert_eq!(PdaAuthorization::from_selected(&input.contract, &wrong_terms).unwrap_err(), AllocationError::MethodNotInPda);
    let mut changed = input.clone();
    changed.context.cut = QueryCut::new(changed.context.cut.anchor().clone(), 21, changed.context.cut.at()).unwrap();
    assert_eq!(allocate(&changed, &authority, &registry()).unwrap_err(), AllocationError::StaleAnchor);
    let mut changed = input;
    let tomorrow = changed.context.gas_day.calendar().day(changed.context.gas_day.date().checked_add_days(1).unwrap(), &zones()).unwrap();
    replace_day(&mut changed, tomorrow);
    let mut old_authority = authority; old_authority.cut = changed.context.cut.clone();
    assert_eq!(allocate(&changed, &old_authority, &registry()).unwrap_err(), AllocationError::LegalStatusInsufficient);
}
