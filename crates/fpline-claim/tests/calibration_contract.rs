mod common;
use common::*;
use fpline_claim::*;
use fpline_units::{Rational, WorldId};

fn record() -> CalibrationRecord {
    CalibrationRecord::new(CalibrationId::parse("calib_fixture").unwrap(), digest("scored dataset vintage"),
        scope("fixture"), domain("meter", 0, 86_400), 100, rat(7,10), rat(1,10)).unwrap()
}
fn map() -> ExactAffineMap {
    ExactAffineMap::new(fpline_units::constants::psi_pascals().checked_div(Rational::from_integer(1000)).unwrap(),
        rat(0,1), scope("psi"), scope("kPa"), digest("exact declared unit constants")).unwrap()
}
fn conditions() -> TransportConditions {
    TransportConditions {
        transform_receipt: digest("admitted affine qualification fixture"),
        input_support: domain("meter", 0, 86_400), output_support: domain("meter", 0, 86_400),
        input_scope: scope("fixture"), output_scope: scope("fixture"),
        factor: FactorKnowledge::ExactDeclared, dependence: Dependence::SingleInput,
        fitted: false, extrapolation: false,
    }
}

#[test]
fn calibration_score_uses_registered_cov80_and_pit_without_inventing_samples() {
    let record = record();
    assert_eq!(record.score().unwrap(), rat(1,2));
    assert_eq!(Calibration::Uncalibrated.score().unwrap(), Rational::ZERO);
    let calibrated = Calibration::Registered(record.clone());
    assert_eq!(calibrated.score().unwrap(), rat(1,2));
    assert_eq!(calibrated.original().unwrap().observations(), 100);
    let make = |cov80, ks_pit, count| CalibrationRecord::new(CalibrationId::parse("calib_other").unwrap(),
        digest("other scored dataset"), scope("fixture"), domain("meter",0,86_400), count, cov80, ks_pit);
    assert_eq!(make(rat(4,5), rat(0,1), 1).unwrap().score().unwrap(), Rational::ONE);
    assert_eq!(make(rat(3,5), rat(0,1), 1).unwrap().score().unwrap(), Rational::ZERO);
    assert_eq!(make(rat(4,5), rat(3,4), 1).unwrap().score().unwrap(), rat(1,4));
    assert!(make(rat(4,5), rat(0,1), 0).is_err());
    assert!(make(rat(-1,100), rat(0,1), 100).is_err());
    assert!(make(rat(4,5), rat(101,100), 100).is_err());
    assert!(make(rat(i128::MAX,1), rat(0,1), 100).is_err());
}

#[test]
fn affine_transport_keeps_samples_and_rejects_uncertain_or_changed_support() {
    let original = record();
    let result = transport(&original, map(), conditions()).unwrap();
    assert_eq!(result.original(), &original);
    assert_eq!(result.observations(), 100);
    assert_eq!(result.output_support(), original.support());
    assert_eq!(result.scale_dimensional_score(rat(2,1)).unwrap(), fpline_units::constants::psi_pascals().checked_div(Rational::from_integer(500)).unwrap());
    assert!(result.scale_dimensional_score(rat(-1,1)).is_err());
    let inherited = Calibration::Transported(Box::new(result.clone()));
    assert_eq!(inherited.score().unwrap(), original.score().unwrap());
    assert_eq!(inherited.original().unwrap().observations(), original.observations());
    for value in [rat(-1000,1), rat(0,1), rat(1,3), rat(100_000,1)] {
        assert_eq!(result.map().inverse(result.map().apply(value).unwrap()).unwrap(), value);
    }
    let affine = ExactAffineMap::new(rat(9,5),rat(32,1),scope("degC"),scope("degF"),digest("affine constants")).unwrap();
    assert_eq!(affine.apply(rat(0,1)).unwrap(), rat(32,1));
    assert_eq!(affine.inverse(rat(212,1)).unwrap(), rat(100,1));
    assert!(ExactAffineMap::new(Rational::ZERO,Rational::ZERO,scope("a"),scope("b"),digest("zero")).is_err());
    assert!(ExactAffineMap::new(rat(-1,1),Rational::ZERO,scope("a"),scope("b"),digest("decreasing")).is_err());

    let mut uncertain = conditions(); uncertain.factor = FactorKnowledge::Uncertain;
    let mut support = conditions(); support.output_support = domain("meter",0,172_800);
    let mut subject = conditions(); subject.input_support = domain("different_meter",0,86_400);
    let mut scope_changed = conditions(); scope_changed.output_scope = scope("other");
    let mut fit = conditions(); fit.fitted = true;
    let mut extrapolated = conditions(); extrapolated.extrapolation = true;
    let mut unqualified = conditions(); unqualified.dependence = Dependence::Unqualified;
    let mut joint = conditions(); joint.dependence = Dependence::QualifiedJoint { receipt: digest("joint law needs its own scoring") };
    for bad in [uncertain, support, subject, scope_changed, fit, extrapolated, unqualified, joint] {
        let failure = refusal(transport(&original,map(),bad).unwrap_err());
        assert_eq!(failure.code, RefusalCode::Laundering);
        assert_eq!(failure.rule, "NL-4");
    }
}

#[test]
fn calibration_record_vintage_and_physical_support_are_bound_to_input() {
    let record = record();
    let evidence = Evidence::source(SourceEvidence::ModelledCalibrated {
        calibration: record.id().clone(), record: record.record_digest(), domain: scope("fixture"),
    }, Purpose::Prediction, scope("fixture"));
    let parts = ClaimInputParts {
        evidence: evidence.clone(), state: state(&evidence), coverage: Coverage::complete(record.support().clone()).unwrap(),
        validity: facts().validity, dimension: energy_dimension(), role: InputRole::Series,
        world: WorldId::parse("shp.fixture").unwrap(), calibration: Calibration::Registered(record.clone()),
        origin: DataOrigin::Public, resolution: TemporalResolution::DailyOrCoarser,
    };
    assert!(ClaimInput::new(parts.clone()).is_ok());
    let mut revision = parts.clone();
    revision.calibration = Calibration::Registered(CalibrationRecord::new(record.id().clone(), digest("different score vintage"),
        scope("fixture"), record.support().clone(), 100, rat(4,5), Rational::ZERO).unwrap());
    assert_eq!(refusal(ClaimInput::new(revision).unwrap_err()).code, RefusalCode::Laundering);
    let mut changed = parts.clone();
    changed.coverage = Coverage::complete(domain("meter",0,172_800)).unwrap();
    assert_eq!(refusal(ClaimInput::new(changed).unwrap_err()).code, RefusalCode::Laundering);
    let mut absent = parts;
    absent.calibration = Calibration::Uncalibrated;
    assert_eq!(refusal(ClaimInput::new(absent).unwrap_err()).code, RefusalCode::Laundering);
}


fn calibration_record_at(cov80: Rational, ks_pit: Rational) -> CalibrationRecord {
    CalibrationRecord::new(CalibrationId::parse("calib_score_range").unwrap(),
        digest("independent exact scoring fixture"), scope("fixture"),
        domain("meter",0,86_400),100,cov80,ks_pit).unwrap()
}

#[test]
fn score_clamping_and_piecewise_evaluation_preserve_representable_extrema() {
    let tiny = rat(1,u128::MAX-2);
    assert_eq!(calibration_record_at(tiny,Rational::ZERO).score().unwrap(),Rational::ZERO);

    let denominator = 1_u128 << 126;
    let near_one = rat(i128::try_from(denominator-1).unwrap(),denominator);
    assert_eq!(calibration_record_at(near_one,Rational::ZERO).score().unwrap(),
        rat(5,denominator));

    // cov80 is just below 4/5. Its coverage-only score has an irreducible
    // numerator larger than i128, but KS limits the actual score to 1/2.
    // Constructing the coverage candidate before selecting min would refuse.
    let near_target = rat(i128::MAX,(5_u128 << 125)+1);
    assert_eq!(calibration_record_at(near_target,rat(1,2)).score().unwrap(),rat(1,2));
    assert_eq!(calibration_record_at(near_target,Rational::ONE).score().unwrap(),Rational::ZERO);
    assert_eq!(calibration_record_at(tiny,Rational::ONE).score().unwrap(),Rational::ZERO);

    // The selected irreducible coverage score itself is not representable.
    assert!(matches!(calibration_record_at(near_target,Rational::ZERO).score(),
        Err(ClaimError::Arithmetic)));
}

#[test]
fn exact_score_matches_an_independent_integer_oracle_on_the_full_percent_grid() {
    for coverage in 0_i128..=100 {
        for ks in 0_i128..=100 {
            // All inputs have denominator 100, giving this independent
            // integer oracle for the stated NL-8 formula.
            let penalty = (5*(coverage-80).abs()).max(ks).min(100);
            let actual = calibration_record_at(rat(coverage,100),rat(ks,100)).score().unwrap();
            assert_eq!(actual,rat(100-penalty,100));
        }
    }
}

// Independent analytical uniform-distribution oracle. Its small-fixture
// comparison uses checked cross products, not the candidate's continued
// fraction comparator.
fn oracle_le(a: Rational,b: Rational) -> bool {
    let left = a.numerator().checked_mul(i128::try_from(b.denominator()).unwrap()).unwrap();
    let right = b.numerator().checked_mul(i128::try_from(a.denominator()).unwrap()).unwrap();
    left <= right
}
fn oracle_add(a: Rational,b: Rational) -> Rational { a.checked_add(b).unwrap() }
fn oracle_sub(a: Rational,b: Rational) -> Rational { a.checked_sub(b).unwrap() }
fn oracle_mul(a: Rational,b: Rational) -> Rational { a.checked_mul(b).unwrap() }
fn oracle_div(a: Rational,b: Rational) -> Rational { a.checked_div(b).unwrap() }
fn uniform_cdf(x: Rational,lo: Rational,hi: Rational) -> Rational {
    if oracle_le(x,lo) { Rational::ZERO }
    else if oracle_le(hi,x) { Rational::ONE }
    else { oracle_div(oracle_sub(x,lo),oracle_sub(hi,lo)) }
}
fn uniform_crps(y: Rational,lo: Rational,hi: Rational) -> Rational {
    let width = oracle_sub(hi,lo);
    if oracle_le(y,lo) {
        return oracle_add(oracle_sub(lo,y),oracle_div(width,rat(3,1)));
    }
    if oracle_le(hi,y) {
        return oracle_add(oracle_sub(y,hi),oracle_div(width,rat(3,1)));
    }
    // E|X-y| - E|X-X'|/2, for independent X,X' uniform on [lo,hi].
    let a = oracle_sub(y,lo);
    let b = oracle_sub(hi,y);
    oracle_sub(oracle_div(oracle_add(oracle_mul(a,a),oracle_mul(b,b)),
        oracle_mul(rat(2,1),width)),oracle_div(width,rat(6,1)))
}

#[test]
fn psi_kpa_preserves_analytical_pit_and_every_central_interval_hit() {
    let conversion = map();
    let (lo,hi) = (rat(-3,1),rat(7,1));
    let central = (rat(-2,1),rat(6,1)); // central 80% interval
    let (zlo,zhi) = (conversion.apply(lo).unwrap(),conversion.apply(hi).unwrap());
    let zcentral = (conversion.apply(central.0).unwrap(),conversion.apply(central.1).unwrap());
    let mut hits = 0_usize;
    for numerator in -65_i128..=117 {
        let y = rat(numerator,13);
        let z = conversion.apply(y).unwrap();
        assert_eq!(conversion.inverse(z).unwrap(),y);
        assert_eq!(uniform_cdf(z,zlo,zhi),uniform_cdf(y,lo,hi));
        let before = oracle_le(central.0,y) && oracle_le(y,central.1);
        let after = oracle_le(zcentral.0,z) && oracle_le(z,zcentral.1);
        assert_eq!(before,after);
        hits += usize::from(before);
    }
    assert_eq!(hits,105); // inclusive numerator range -26..78
}

#[test]
fn affine_crps_scale_matches_an_independently_recomputed_transformed_law() {
    let conversion = ExactAffineMap::new(map().scale(),rat(17,3),
        scope("psi"),scope("shifted-kPa"),digest("exact signed affine fixture")).unwrap();
    let receipt = transport(&record(),conversion.clone(),conditions()).unwrap();
    let (lo,hi) = (rat(-3,1),rat(7,1));
    let (zlo,zhi) = (conversion.apply(lo).unwrap(),conversion.apply(hi).unwrap());
    for numerator in -15_i128..=24 {
        let y = rat(numerator,2);
        let z = conversion.apply(y).unwrap();
        let original_crps = uniform_crps(y,lo,hi);
        let recomputed = uniform_crps(z,zlo,zhi);
        assert_eq!(receipt.scale_dimensional_score(original_crps).unwrap(),recomputed);
        assert_eq!(conversion.inverse(z).unwrap(),y);
    }
    assert!(receipt.scale_dimensional_score(rat(-1,1)).is_err());
}

#[test]
fn exact_round_trip_cannot_inflate_observation_count_or_change_record_vintage() {
    let forward = map();
    let inverse = ExactAffineMap::new(
        Rational::ONE.checked_div(forward.scale()).unwrap(),Rational::ZERO,
        scope("kPa"),scope("psi"),forward.constants()).unwrap();
    let original = CalibrationRecord::new(CalibrationId::parse("calib_maximum_count").unwrap(),
        digest("immutable maximum observation count"),scope("fixture"),
        domain("meter",0,86_400),u64::MAX,rat(4,5),Rational::ZERO).unwrap();
    let first = transport(&original,forward.clone(),conditions()).unwrap();
    let second = transport(first.original(),inverse.clone(),conditions()).unwrap();
    for numerator in -100_i128..=100 {
        let y = rat(numerator,11);
        assert_eq!(inverse.apply(forward.apply(y).unwrap()).unwrap(),y);
    }
    assert_eq!(first.original(),second.original());
    assert_eq!(second.original().record_digest(),original.record_digest());
    assert_eq!(second.observations(),u64::MAX);
}

#[test]
fn absent_receipt_and_unrepresentable_affine_result_remain_explicit_failures() {
    let mut no_receipt = conditions();
    no_receipt.transform_receipt = fpline_units::Digest::from_bytes([0;32]);
    assert_eq!(refusal(transport(&record(),map(),no_receipt).unwrap_err()).code,
        RefusalCode::Laundering);
    let doubling = ExactAffineMap::new(rat(2,1),Rational::ZERO,
        scope("a"),scope("b"),digest("exact double")).unwrap();
    assert!(matches!(doubling.apply(rat(i128::MAX,1)),Err(ClaimError::Arithmetic)));
}

