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
