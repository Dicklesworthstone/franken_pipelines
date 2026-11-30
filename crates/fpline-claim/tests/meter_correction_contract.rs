//! Exact synthetic arithmetic and immutable admission handoffs for plan 8-C.
//! Calibration qualification and prior-period allocation authority remain outside
//! this fixture; no computed correction is admitted automatically.
use fpline_claim::*;
use fpline_time::{AvailabilityTime, CivilDate, Instant, TimeInterval};
use fpline_units::{
    BasisDefinition, BasisId, BasisRow, BtuDef, ClaimId, ClassifiedOutput, Digest,
    EnergyKind, ExactQty, OutputClass, Rational, Registry, RoundingMode,
    RoundingRule, RuleId, RuntimeId, Source, Unit, UnitError, WorldId,
};

fn digest(byte: u8) -> Digest { Digest::from_bytes([byte; 32]) }
fn source(byte: u8) -> Source {
    Source::new("spec:BD-033 synthetic meter correction", digest(byte)).unwrap()
}
fn day(text: &str) -> CivilDate { text.parse().unwrap() }
fn at(text: &str) -> Instant { Instant::from_utc(day(text), 0, 0, 0).unwrap() }
fn span(start: &str, end: &str) -> TimeInterval { TimeInterval::new(at(start), at(end)).unwrap() }
fn world() -> WorldId { WorldId::parse("shp.meter-fixture").unwrap() }
fn cut(date: &str, sequence: u64) -> QueryCut {
    QueryCut::new(RuntimeId::parse("anc_meter_fixture").unwrap(), sequence, at(date)).unwrap()
}
fn basis_row() -> BasisRow {
    BasisRow::new(
        BasisId::parse("BTU-IT").unwrap(), Unit::Dth,
        BasisDefinition::Energy { btu: BtuDef::It, joules_per_btu: fpline_units::constants::btu_it_joules() },
        source(2),
    ).unwrap()
}
fn rule_id() -> RuleId { RuleId::parse("ROUND-METER-FIXTURE").unwrap() }
fn rounding(mode: RoundingMode) -> RoundingRule {
    RoundingRule::new(rule_id(), mode, source(3)).unwrap()
}
fn registry(mode: RoundingMode) -> Registry {
    Registry::new([basis_row()], [rounding(mode)]).unwrap()
}
fn quantity(mantissa: i128, scale: u8, source_scale: u8) -> ExactQty<EnergyKind> {
    ExactQty::new(
        mantissa, scale, source_scale, scale, BasisId::parse("BTU-IT").unwrap(),
        &Registry::new([basis_row()], []).unwrap(),
    ).unwrap()
}
fn original_at(quantity: ExactQty<EnergyKind>, known: QueryCut) -> AdmittedReceipt {
    AdmittedReceipt::from_admitted(
        ClaimId::parse("clm_meter_original").unwrap(), digest(4), world(), known,
        span("2027-03-01", "2027-04-01"), quantity,
    ).unwrap()
}
fn original(amount: i128) -> AdmittedReceipt {
    original_at(quantity(amount, 0, 0), cut("2027-08-01", 30))
}
fn factor_spec(original: &AdmittedReceipt, ratio: Rational) -> MeterFactorSpec {
    MeterFactorSpec {
        claim: ClaimId::parse("clm_meter_factor").unwrap(),
        source: source(5),
        verification: digest(6),
        original_claim: original.claim().clone(),
        original_source: original.source(),
        world: original.world().clone(),
        effective: original.support(),
        cut: original.cut().clone(),
        available: AvailabilityTime::at(at("2027-07-01")),
        admitted_sequence: 20,
        ratio,
    }
}
fn factor(original: &AdmittedReceipt, ratio: Rational) -> AdmittedMeterFactor {
    AdmittedMeterFactor::from_admitted(factor_spec(original, ratio)).unwrap()
}

#[test]
fn example_8c_corrects_exactly_once_and_retains_the_original_vintage() {
    let original = original(14_880_000);
    let before = original.clone();
    let factor = factor(&original, Rational::new(10_035, 10_000).unwrap());
    let calibration = factor.clone();
    let registry = registry(RoundingMode::HalfEven);
    let correction = correct_meter_receipt(&original, &factor, 0, &registry, &rule_id()).unwrap();

    assert_eq!(correction.exact(), Rational::new(9_920_000_000, 669).unwrap());
    assert_eq!(correction.exact_delta(), Rational::new(34_720_000, 669).unwrap());
    assert_eq!(correction.posted().mantissa(), 14_828_102);
    assert_eq!(correction.posted().scale(), 0);
    assert_eq!(correction.posted().unit(), Unit::Dth);
    assert_eq!(correction.posted().basis_row(), original.quantity().basis_row());
    assert_eq!(correction.imbalance_delta().mantissa(), 51_898);
    assert_eq!(correction.imbalance_delta().scale(), 0);
    assert_eq!(
        correction.posted().checked_add(correction.imbalance_delta()).unwrap().as_rational().unwrap(),
        original.quantity().as_rational().unwrap(),
    );
    assert_eq!(correction.rounding(), registry.rounding(&rule_id()).unwrap());
    assert_eq!(correction.rounding_witness().value, 14_828_102);
    assert_eq!(correction.rounding_witness().remainder, 431);
    assert_eq!(correction.rounding_witness().denominator, 669);
    assert!(!correction.rounding_witness().is_exact());
    assert_eq!(correction.original(), &before);
    assert_eq!(correction.factor(), &calibration);
    assert_eq!(original, before);
    assert_eq!(factor, calibration);
    assert_eq!(correction.factor().spec().source.digest(), digest(5));
    assert_eq!(correction.factor().spec().verification, digest(6));
    assert_eq!(MeterCorrection::OUTPUT_CLASS, OutputClass::Exact);
    assert_eq!(AdmittedMeterFactor::OUTPUT_CLASS, OutputClass::Exact);

    // Admission of a distinct v2 is an explicit subsequent owner action. It
    // cannot alter the receipt retained in this correction or the caller's v1.
    let v2 = AdmittedReceipt::from_admitted(
        ClaimId::parse("clm_meter_v2").unwrap(), digest(7), original.world().clone(),
        original.cut().clone(), original.support(), correction.posted().clone(),
    ).unwrap();
    assert_ne!(v2.claim(), original.claim());
    assert_eq!(v2.quantity().mantissa(), 14_828_102);
    assert_eq!(correction.original().quantity().mantissa(), 14_880_000);
    assert_eq!(original.quantity().mantissa(), 14_880_000);
}

#[test]
fn later_factor_knowledge_never_changes_an_earlier_cut() {
    let late = original(100);
    let factor = factor(&late, Rational::new(101, 100).unwrap());
    let earlier = original_at(quantity(100, 0, 0), cut("2027-04-01", 10));
    let registry = registry(RoundingMode::HalfEven);
    assert!(matches!(
        correct_meter_receipt(&earlier, &factor, 0, &registry, &rule_id()),
        Err(ChargeError::InputMismatch(_)),
    ));
    assert_eq!(earlier.quantity().mantissa(), 100);

    let mut availability_lookahead = factor_spec(&earlier, Rational::ONE);
    availability_lookahead.admitted_sequence = 1;
    assert!(matches!(
        AdmittedMeterFactor::from_admitted(availability_lookahead),
        Err(ChargeError::InputMismatch(_)),
    ));
    let mut sequence_lookahead = factor_spec(&earlier, Rational::ONE);
    sequence_lookahead.available = AvailabilityTime::at(at("2027-03-01"));
    assert!(matches!(
        AdmittedMeterFactor::from_admitted(sequence_lookahead),
        Err(ChargeError::InputMismatch(_)),
    ));
    let mut unknown_availability = factor_spec(&late, Rational::ONE);
    unknown_availability.available = AvailabilityTime::Unknown;
    assert!(matches!(
        AdmittedMeterFactor::from_admitted(unknown_availability),
        Err(ChargeError::InputMismatch(_)),
    ));
    assert!(correct_meter_receipt(&late, &factor, 0, &registry, &rule_id()).is_ok());
}

#[test]
fn factor_cannot_be_rebound_to_another_source_world_support_or_anchor() {
    let original = original(100);
    let registry = registry(RoundingMode::HalfEven);
    for mismatch in 0..5 {
        let mut spec = factor_spec(&original, Rational::new(101, 100).unwrap());
        match mismatch {
            0 => spec.original_claim = ClaimId::parse("clm_another_measurement").unwrap(),
            1 => spec.original_source = digest(8),
            2 => spec.world = WorldId::parse("shp.another-world").unwrap(),
            3 => spec.effective = span("2027-03-15", "2027-04-01"),
            4 => spec.cut = QueryCut::new(
                RuntimeId::parse("anc_other_meter_anchor").unwrap(),
                original.cut().sequence(), original.cut().at(),
            ).unwrap(),
            _ => unreachable!(),
        }
        let factor = AdmittedMeterFactor::from_admitted(spec).unwrap();
        assert!(matches!(
            correct_meter_receipt(&original, &factor, 0, &registry, &rule_id()),
            Err(ChargeError::InputMismatch(_)),
        ), "mismatch {mismatch}");
    }

    // A verification can cover a larger effective period, but a monthly total
    // cannot be partially corrected using a factor valid for only half of it.
    let mut broader = factor_spec(&original, Rational::ONE);
    broader.effective = span("2027-02-01", "2027-05-01");
    assert!(correct_meter_receipt(
        &original, &AdmittedMeterFactor::from_admitted(broader).unwrap(), 0, &registry, &rule_id(),
    ).is_ok());
}

#[test]
fn factors_require_positive_ratios_and_nonzero_provenance() {
    let original = original(100);
    for ratio in [Rational::ZERO, Rational::from_integer(-1)] {
        assert!(matches!(
            AdmittedMeterFactor::from_admitted(factor_spec(&original, ratio)),
            Err(ChargeError::Invalid(_)),
        ));
    }
    for missing in 0..3 {
        let mut spec = factor_spec(&original, Rational::ONE);
        match missing {
            0 => spec.source = Source::new("missing calibration body", digest(0)).unwrap(),
            1 => spec.verification = digest(0),
            2 => spec.original_source = digest(0),
            _ => unreachable!(),
        }
        assert!(matches!(AdmittedMeterFactor::from_admitted(spec), Err(ChargeError::Invalid(_))));
    }
    let mut reused_identity = factor_spec(&original, Rational::ONE);
    reused_identity.claim = original.claim().clone();
    assert!(matches!(
        AdmittedMeterFactor::from_admitted(reused_identity),
        Err(ChargeError::InputMismatch(_)),
    ));
}

#[test]
fn underreading_keeps_a_negative_imbalance_and_identity_correction_is_exact() {
    let original = original(100);
    let registry = registry(RoundingMode::HalfEven);
    let underreading = factor(&original, Rational::new(1, 2).unwrap());
    let correction = correct_meter_receipt(&original, &underreading, 0, &registry, &rule_id()).unwrap();
    assert_eq!(correction.posted().mantissa(), 200);
    assert_eq!(correction.exact_delta(), Rational::from_integer(-100));
    assert_eq!(correction.imbalance_delta().mantissa(), -100);
    assert!(correction.rounding_witness().is_exact());

    let identity = factor(&original, Rational::ONE);
    let unchanged = correct_meter_receipt(&original, &identity, 0, &registry, &rule_id()).unwrap();
    assert_eq!(unchanged.posted(), original.quantity());
    assert_eq!(unchanged.imbalance_delta().mantissa(), 0);
    assert_eq!(unchanged.exact_delta(), Rational::ZERO);

    let zero = original_at(quantity(0, 0, 0), original.cut().clone());
    let zero_factor = factor(&zero, Rational::new(10035, 10000).unwrap());
    let correction = correct_meter_receipt(&zero, &zero_factor, 0, &registry, &rule_id()).unwrap();
    assert_eq!(correction.exact(), Rational::ZERO);
    assert_eq!(correction.posted().mantissa(), 0);
    assert_eq!(correction.imbalance_delta().mantissa(), 0);
}

#[test]
fn one_registered_rounding_step_avoids_double_rounding_and_records_ties() {
    let registry = registry(RoundingMode::HalfEven);
    let original = original(2549);
    let factor = factor(&original, Rational::from_integer(1000));
    let correction = correct_meter_receipt(&original, &factor, 0, &registry, &rule_id()).unwrap();
    assert_eq!(correction.exact(), Rational::new(2549, 1000).unwrap());
    assert_eq!(correction.posted().mantissa(), 3);
    let intermediate = correction.exact().round_scaled(1, RoundingMode::HalfEven).unwrap();
    assert_eq!(Rational::from_decimal(intermediate.value, 1).unwrap().round(RoundingMode::HalfEven).unwrap().value, 2);

    for (amount, posted) in [(5, 2), (7, 4)] {
        let original = original_at(quantity(amount, 0, 0), cut("2027-08-01", 30));
        let factor = AdmittedMeterFactor::from_admitted(factor_spec(&original, Rational::from_integer(2))).unwrap();
        let correction = correct_meter_receipt(&original, &factor, 0, &registry, &rule_id()).unwrap();
        assert_eq!(correction.posted().mantissa(), posted);
        assert_eq!(correction.rounding_witness().remainder, 1);
        assert_eq!(correction.rounding_witness().denominator, 2);
    }
}

#[test]
fn posting_retains_source_precision_and_replaces_only_reporting_precision() {
    let original = original_at(quantity(12_345, 3, 3), cut("2027-08-01", 30));
    let factor = factor(&original, Rational::new(101, 100).unwrap());
    let registry = registry(RoundingMode::HalfEven);
    let correction = correct_meter_receipt(&original, &factor, 2, &registry, &rule_id()).unwrap();
    assert_eq!(correction.exact(), Rational::new(2469, 202).unwrap());
    assert_eq!(correction.posted().mantissa(), 1222);
    assert_eq!(correction.posted().scale(), 2);
    assert_eq!(correction.posted().source_scale(), 3);
    assert_eq!(correction.posted().reporting_scale(), 2);
    assert_eq!(correction.original().quantity().mantissa(), 12_345);
    assert_eq!(correction.original().quantity().scale(), 3);
    assert_eq!(correction.imbalance_delta().as_rational().unwrap(), Rational::new(1, 8).unwrap());
}

#[test]
fn registry_cannot_rebind_a_quantity_basis_or_supply_an_unsourced_rounding_law() {
    let original = original(100);
    let factor = factor(&original, Rational::new(101, 100).unwrap());
    let changed_row = BasisRow::new(
        BasisId::parse("BTU-IT").unwrap(), Unit::Dth,
        BasisDefinition::Energy { btu: BtuDef::It, joules_per_btu: fpline_units::constants::btu_it_joules() },
        source(9),
    ).unwrap();
    let rebound = Registry::new([changed_row], [rounding(RoundingMode::HalfEven)]).unwrap();
    assert_eq!(
        correct_meter_receipt(&original, &factor, 0, &rebound, &rule_id()).unwrap_err(),
        ChargeError::CurrencyOrBasisMismatch,
    );
    let no_rule = Registry::new([basis_row()], []).unwrap();
    assert!(correct_meter_receipt(&original, &factor, 0, &no_rule, &rule_id()).is_err());
    let unsourced = RoundingRule::new(
        rule_id(), RoundingMode::HalfEven, Source::new("no admitted rule body", digest(0)).unwrap(),
    ).unwrap();
    let unsourced = Registry::new([basis_row()], [unsourced]).unwrap();
    assert!(matches!(
        correct_meter_receipt(&original, &factor, 0, &unsourced, &rule_id()),
        Err(ChargeError::Invalid(_)),
    ));
}

#[test]
fn exact_posting_invalid_scale_and_arithmetic_overflow_refuse() {
    let original = original(1);
    let factor = factor(&original, Rational::from_integer(3));
    let exact = registry(RoundingMode::Exact);
    assert_eq!(
        correct_meter_receipt(&original, &factor, 0, &exact, &rule_id()).unwrap_err(),
        ChargeError::Arithmetic(UnitError::PrecisionLoss),
    );
    let ordinary = registry(RoundingMode::HalfEven);
    assert!(correct_meter_receipt(&original, &factor, 39, &ordinary, &rule_id()).is_err());

    let huge = original_at(quantity(i128::MAX, 0, 0), cut("2027-08-01", 30));
    let tiny_factor = AdmittedMeterFactor::from_admitted(factor_spec(
        &huge, Rational::new(1, u128::MAX).unwrap(),
    )).unwrap();
    assert_eq!(
        correct_meter_receipt(&huge, &tiny_factor, 0, &ordinary, &rule_id()).unwrap_err(),
        ChargeError::Arithmetic(UnitError::Overflow),
    );
}
