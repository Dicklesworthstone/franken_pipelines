//! Synthetic, explicit period totals; no operator source or gate qualification.
use fpline_claim::{QueryCut, ScopeId};
use fpline_core::{ClaimId, Digest, RuntimeId, WorldId};
use fpline_prover::reconciliation::*;
use fpline_registry::Registry as Tolerances;
use fpline_time::{AvailabilityTime, CivilDate, Instant, TimeInterval};
use fpline_units::{BasisDefinition, BasisId, BasisRow, BtuDef, EnergyKind, ExactQty,
    Rational, Registry, Source, Unit};

const TOLERANCES: &str = include_str!("../../../registries/tolerances.toml");
fn d(byte: u8) -> Digest { Digest::from_bytes([byte; 32]) }
fn at(date: &str) -> Instant {
    Instant::from_utc(date.parse::<CivilDate>().unwrap(), 0, 0, 0).unwrap()
}
fn registry() -> Tolerances { Tolerances::load("tolerances", TOLERANCES).unwrap() }
fn quantity(amount: i128) -> ExactQty<EnergyKind> {
    let basis = BasisId::parse("BTU-IT").unwrap();
    let row = BasisRow::new(basis.clone(), Unit::Dth,
        BasisDefinition::Energy { btu: BtuDef::It, joules_per_btu: fpline_units::constants::btu_it_joules() },
        Source::new("KA-MEAS-01 synthetic energy convention", d(1)).unwrap()).unwrap();
    ExactQty::new(amount, 0, 0, 0, basis, &Registry::new([row], []).unwrap()).unwrap()
}
fn support() -> ReconciliationSupport {
    ReconciliationSupport {
        world: WorldId::parse("sim.wabcdef.12345678").unwrap(),
        system: ScopeId::parse("system-ka-meas-01").unwrap(),
        period: TimeInterval::new(at("2026-01-01"), at("2026-02-01")).unwrap(),
        vintage: 1, cut: QueryCut::new(RuntimeId::parse("anc_prover_fixture").unwrap(), 100, at("2026-03-01")).unwrap(),
        anchor_digest: d(2),
    }
}
fn fixture() -> ReconciliationInput {
    let support = support();
    let amounts = [10_000_000, 9_850_000, 120_000, 0, 0, 10_000, 0];
    let sigmas = [50_000, 24_625, 2_400, 0, 0, 20_000, 0];
    let observations = FlowRole::ALL.into_iter().enumerate().map(|(index, role)| {
        MeasurementObservation::from_admitted(ObservationSpec {
            role, claim: ClaimId::parse(&format!("clm_meas_{index}")).unwrap(), source: d(3 + index as u8),
            support: support.clone(), quantity: quantity(amounts[index]), origin: MeasurementOrigin::SyntheticScenario,
            available: AvailabilityTime::at(at("2026-02-02")), admitted_sequence: 10,
            uncertainty: Some(StandardUncertainty { sigma: quantity(sigmas[index]), source: d(20 + index as u8),
                origin: MeasurementOrigin::SyntheticScenario, available: AvailabilityTime::at(at("2026-02-02")), admitted_sequence: 10 }),
        }).unwrap()
    }).collect();
    ReconciliationInput { support: support.clone(), observations,
        independent_errors: Some(IndependentErrorModel { source: d(40), origin: MeasurementOrigin::SyntheticScenario,
            support, available: AvailabilityTime::at(at("2026-02-02")), admitted_sequence: 10 }) }
}
fn evaluate(input: &ReconciliationInput, level: EvidenceLevel) -> Reconciliation {
    reconcile(input, level, ReconciliationPurpose::BalanceEstimate, &registry()).unwrap()
}
fn mutate(input: &mut ReconciliationInput, index: usize, change: impl FnOnce(&mut ObservationSpec)) {
    let mut spec = input.observations[index].spec().clone(); change(&mut spec);
    input.observations[index] = MeasurementObservation::from_admitted(spec).unwrap();
}
fn within(actual: Rational, expected: Rational, id: &str) {
    let registry = registry(); let row = registry.tolerance(id).unwrap();
    let tolerance = Rational::new(row.value.numerator(), row.value.denominator()).unwrap();
    let difference = actual.checked_sub(expected).unwrap();
    let absolute = if difference.numerator() < 0 { difference.checked_neg().unwrap() } else { difference };
    assert!(absolute.checked_sub(tolerance).unwrap().numerator() <= 0, "{id}: {actual:?} vs {expected:?}");
}

#[test]
fn ka_meas_01_uses_registered_adjustment_and_chi_squared_tolerances() {
    let result = evaluate(&fixture(), EvidenceLevel::E1);
    assert_eq!(result.parity().residual_dth(), Rational::from_integer(20_000));
    assert_eq!(result.parity().variance_dth_squared(), Some(Rational::from_integer(3_512_150_625)));
    assert_eq!(result.parity().assessment(), ResidualAssessment::MeasurementDominated);
    let posterior = result.posterior().unwrap();
    for (flow, expected) in posterior.flows().iter().zip([-14_236, 3_453, 33, 0, 0, 2_278, 0]) {
        within(flow.adjustment_dth(), Rational::from_integer(expected), ADJUSTMENT_TOLERANCE);
        assert!(!flow.binding()); assert_eq!(flow.require_binding().unwrap_err().code(), 144);
    }
    within(posterior.chi_squared(), Rational::new(114, 1_000).unwrap(), CHI_SQUARED_TOLERANCE);
    let sigma = result.parity().standard_uncertainty_dth().unwrap().value();
    assert!(sigma > 59_263.0 && sigma < 59_264.0);
    assert_eq!(result.cause_attribution().unwrap_err().code(), 104);
    assert_eq!(result.unsupported_directions(), ["physical_loss", "receipt_meter_bias", "delivery_meter_bias"]);
    assert!(result.screen_only());
}

#[test]
fn posterior_covariance_is_symmetric_and_annihilates_the_balance_direction() {
    let result = evaluate(&fixture(), EvidenceLevel::E1);
    let posterior = result.posterior().unwrap(); let covariance = posterior.covariance_dth_squared();
    for i in 0..7 {
        assert!(covariance[i][i].numerator() >= 0);
        let mut projected = Rational::ZERO;
        for j in 0..7 {
            assert_eq!(covariance[i][j], covariance[j][i]);
            projected = projected.checked_add(covariance[i][j].checked_mul(Rational::from_integer(FlowRole::ALL[j].coefficient())).unwrap()).unwrap();
        }
        assert_eq!(projected, Rational::ZERO);
    }
    let balance = posterior.flows().iter().fold(Rational::ZERO, |sum, flow|
        sum.checked_add(flow.estimate_dth().checked_mul(Rational::from_integer(flow.role().coefficient())).unwrap()).unwrap());
    assert_eq!(balance, Rational::ZERO);
}

#[test]
fn e0_does_not_invent_independent_uncertainty_or_run_the_e1_projection() {
    let mut input = fixture(); input.independent_errors = None;
    let result = evaluate(&input, EvidenceLevel::E0);
    assert_eq!(result.parity().residual_dth(), Rational::from_integer(20_000));
    assert_eq!(result.parity().variance_dth_squared(), None);
    assert_eq!(result.parity().assessment(), ResidualAssessment::UncertaintyUnavailable);
    assert!(result.posterior().is_none());
    assert_eq!(reconcile(&input, EvidenceLevel::E1, ReconciliationPurpose::BalanceEstimate, &registry()).unwrap_err().code(), 103);
    input = fixture(); mutate(&mut input, 0, |spec| spec.uncertainty = None);
    assert_eq!(evaluate(&input, EvidenceLevel::E0).parity().variance_dth_squared(), None);
    assert_eq!(reconcile(&input, EvidenceLevel::E1, ReconciliationPurpose::BalanceEstimate, &registry()).unwrap_err().code(), 103);
}

#[test]
fn physical_balance_keeps_linepack_and_excludes_tariff_retention() {
    let mut input = fixture();
    for (i, amount) in [1000, 990, 0, 0, 0, 10, 0].into_iter().enumerate() {
        mutate(&mut input, i, |spec| spec.quantity = quantity(amount));
    }
    assert_eq!(evaluate(&input, EvidenceLevel::E0).parity().residual_dth(), Rational::ZERO);
    // A 10-Dth tariff retention has no place in the physical input equation.
    mutate(&mut input, 5, |spec| spec.quantity = quantity(0));
    assert_eq!(evaluate(&input, EvidenceLevel::E0).parity().residual_dth(), Rational::from_integer(10));
    mutate(&mut input, 3, |spec| spec.quantity = quantity(3));
    mutate(&mut input, 4, |spec| spec.quantity = quantity(2));
    mutate(&mut input, 6, |spec| spec.quantity = quantity(-7));
    assert_eq!(evaluate(&input, EvidenceLevel::E0).parity().residual_dth(), Rational::from_integer(12));
}

#[test]
fn negative_residual_is_signed_and_requires_measurement_reconciliation() {
    let mut input = fixture(); mutate(&mut input, 1, |spec| spec.quantity = quantity(10_050_000));
    let result = evaluate(&input, EvidenceLevel::E1);
    assert_eq!(result.parity().residual_dth(), Rational::from_integer(-180_000));
    assert_eq!(result.parity().assessment(), ResidualAssessment::NegativeMeasurementDominated);
    assert!(result.parity().measurement_reconciliation_required());
    assert_eq!(result.cause_attribution().unwrap_err().code(), 104);
    for purpose in [ReconciliationPurpose::FixLauf, ReconciliationPurpose::AttributeCause] {
        assert_eq!(reconcile(&input, EvidenceLevel::E1, purpose, &registry()).unwrap_err().code(),
            if purpose == ReconciliationPurpose::FixLauf { 146 } else { 104 });
    }
}

#[test]
fn physical_coverage_and_support_are_not_inferred() {
    let mut input = fixture(); input.observations.pop();
    assert_eq!(reconcile(&input, EvidenceLevel::E0, ReconciliationPurpose::BalanceEstimate, &registry()).unwrap_err().code(), 103);
    input = fixture(); input.observations[1] = input.observations[0].clone();
    assert_eq!(reconcile(&input, EvidenceLevel::E0, ReconciliationPurpose::BalanceEstimate, &registry()).unwrap_err().code(), 103);
    input = fixture(); mutate(&mut input, 1, |spec| spec.support.period = TimeInterval::new(at("2026-01-02"), at("2026-02-01")).unwrap());
    assert_eq!(reconcile(&input, EvidenceLevel::E0, ReconciliationPurpose::BalanceEstimate, &registry()).unwrap_err().code(), 103);
    input = fixture(); mutate(&mut input, 1, |spec| spec.support.anchor_digest = d(99));
    assert_eq!(reconcile(&input, EvidenceLevel::E0, ReconciliationPurpose::BalanceEstimate, &registry()).unwrap_err().code(), 103);
}

#[test]
fn observation_and_uncertainty_admission_fail_closed() {
    let base = fixture().observations[0].spec().clone();
    for coordinate in 0..9 {
        let mut spec = base.clone();
        let code = match coordinate {
            0 => { spec.origin = MeasurementOrigin::SealedTruth; 650 },
            1 => { spec.uncertainty.as_mut().unwrap().origin = MeasurementOrigin::SealedTruth; 650 },
            2 => { spec.origin = MeasurementOrigin::OperatorMeasurement; 350 },
            3 => { spec.available = AvailabilityTime::Unknown; 561 },
            4 => { spec.admitted_sequence = 101; 561 },
            5 => { spec.uncertainty.as_mut().unwrap().available = AvailabilityTime::at(at("2026-04-01")); 561 },
            6 => { spec.support.world = WorldId::parse("shp.prover").unwrap(); 350 },
            7 => { spec.admitted_sequence = 0; 561 },
            _ => { spec.uncertainty.as_mut().unwrap().admitted_sequence = 0; 561 },
        };
        assert_eq!(MeasurementObservation::from_admitted(spec).unwrap_err().code(), code);
    }
    let mut input = fixture(); input.independent_errors.as_mut().unwrap().origin = MeasurementOrigin::SealedTruth;
    assert_eq!(reconcile(&input, EvidenceLevel::E1, ReconciliationPurpose::BalanceEstimate, &registry()).unwrap_err().code(), 650);
    input = fixture(); input.independent_errors.as_mut().unwrap().admitted_sequence = 0;
    assert_eq!(reconcile(&input, EvidenceLevel::E1, ReconciliationPurpose::BalanceEstimate, &registry()).unwrap_err().code(), 561);
}

#[test]
fn zero_variance_is_not_inverted_and_large_inputs_fail_without_saturation() {
    let mut input = fixture();
    for i in 0..7 { mutate(&mut input, i, |spec| spec.uncertainty.as_mut().unwrap().sigma = quantity(0)); }
    assert_eq!(evaluate(&input, EvidenceLevel::E0).parity().variance_dth_squared(), Some(Rational::ZERO));
    assert_eq!(reconcile(&input, EvidenceLevel::E1, ReconciliationPurpose::BalanceEstimate, &registry()).unwrap_err().code(), 103);
    mutate(&mut input, 0, |spec| spec.uncertainty.as_mut().unwrap().sigma = quantity(i128::MAX));
    assert_eq!(reconcile(&input, EvidenceLevel::E1, ReconciliationPurpose::BalanceEstimate, &registry()).unwrap_err().code(), 101);
}

#[test]
fn input_order_is_irrelevant_but_source_and_assumption_identity_are_bound() {
    let input = fixture(); let original = evaluate(&input, EvidenceLevel::E1);
    let mut permuted = input.clone();
    for _ in 0..7 { permuted.observations.rotate_left(1); assert_eq!(evaluate(&permuted, EvidenceLevel::E1), original); }
    permuted.observations.reverse(); assert_eq!(evaluate(&permuted, EvidenceLevel::E1).canonical_bytes(), original.canonical_bytes());
    let mut changed = input.clone(); changed.independent_errors.as_mut().unwrap().source = d(91);
    assert_ne!(evaluate(&changed, EvidenceLevel::E1).canonical_digest(), original.canonical_digest());
    changed = input; mutate(&mut changed, 0, |spec| spec.source = d(92));
    assert_ne!(evaluate(&changed, EvidenceLevel::E1).canonical_digest(), original.canonical_digest());
}

fn next_vintage(input: &ReconciliationInput) -> ReconciliationInput {
    let mut next = input.clone(); next.support.vintage += 1;
    next.support.cut = QueryCut::new(RuntimeId::parse("anc_prover_next").unwrap(), 110, at("2026-04-01")).unwrap();
    next.support.anchor_digest = d(90);
    let support = next.support.clone();
    for i in 0..7 { mutate(&mut next, i, |spec| spec.support = support.clone()); }
    next.independent_errors.as_mut().unwrap().support = support;
    next
}

#[test]
fn revisions_append_signed_deltas_without_mutating_or_reassigning_claims() {
    let input = fixture(); let original = evaluate(&input, EvidenceLevel::E1); let bytes = original.canonical_bytes();
    let mut next = next_vintage(&input);
    mutate(&mut next, 0, |spec| { spec.claim = ClaimId::parse("clm_meas_0_revision").unwrap(); spec.source = d(93); spec.quantity = quantity(9_990_000); });
    let revision = reconcile_revision(&original, original.canonical_digest(), &next, &registry()).unwrap();
    assert_eq!(revision.residual_delta_dth(), Rational::from_integer(-10_000));
    assert_eq!(revision.predecessor(), original.canonical_digest());
    assert_eq!(original.canonical_bytes(), bytes);
    assert_eq!(reconcile_revision(&original, d(88), &next, &registry()).unwrap_err().code(), 561);
    assert_eq!(reconcile_revision(&original, original.canonical_digest(), &input, &registry()).unwrap_err().code(), 141);
    let mut reused = next_vintage(&input); mutate(&mut reused, 0, |spec| spec.quantity = quantity(9_990_000));
    assert_eq!(reconcile_revision(&original, original.canonical_digest(), &reused, &registry()).unwrap_err().code(), 141);
    let mut swapped = next_vintage(&input);
    let first = swapped.observations[0].spec().claim.clone(); let second = swapped.observations[1].spec().claim.clone();
    mutate(&mut swapped, 0, |spec| spec.claim = second); mutate(&mut swapped, 1, |spec| spec.claim = first);
    assert_eq!(reconcile_revision(&original, original.canonical_digest(), &swapped, &registry()).unwrap_err().code(), 141);
    assert!(reconcile_revision(&original, original.canonical_digest(), &next_vintage(&input), &registry()).is_ok());
    let mut rebound = next_vintage(&input);
    rebound.support.cut = QueryCut::new(input.support.cut.anchor().clone(), 110, at("2026-04-01")).unwrap();
    assert_eq!(reconcile_revision(&original, original.canonical_digest(), &rebound, &registry()).unwrap_err().code(), 561);
}

#[test]
fn unavailable_registered_tolerance_and_unsupported_levels_refuse() {
    let replaced = TOLERANCES.replace(IDENTITY_TOLERANCE, "TOL-PROVER-UNRELATED");
    let registry = Tolerances::load("tolerances", &replaced).unwrap();
    assert_eq!(reconcile(&fixture(), EvidenceLevel::E0, ReconciliationPurpose::BalanceEstimate, &registry).unwrap_err().code(), 187);
    for level in [EvidenceLevel::E2, EvidenceLevel::E3] {
        assert_eq!(reconcile(&fixture(), level, ReconciliationPurpose::BalanceEstimate, &registry).unwrap_err().code(), 104);
    }
}
