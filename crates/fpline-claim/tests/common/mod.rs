#![allow(dead_code)]
use fpline_claim::*;
use fpline_units::{BasisId, Digest, RuntimeId, WorldId, hash};
use fpline_time::{AvailabilityTime, Instant, TimeInterval};
use fpline_units::{BasisDefinition, BasisRow, BtuDef, EnergyKind, ExactQty, KindId, Rational, Registry, Source, Unit};

pub const TRANSFORMS: &str = include_str!("../../../../registries/transforms.toml");
pub fn digest(text: &str) -> Digest { hash(text.as_bytes()) }
pub fn scope(text: &str) -> ScopeId { ScopeId::parse(text).unwrap() }
pub fn time(value: i64) -> Instant { Instant::from_unix_seconds(value) }
pub fn interval(a: i64, b: i64) -> TimeInterval { TimeInterval::new(time(a), time(b)).unwrap() }
pub fn cut(sequence: u64) -> QueryCut { QueryCut::new(RuntimeId::parse("anc_fixture").unwrap(), sequence, time(10)).unwrap() }
pub fn domain(subject: &str, a: i64, b: i64) -> Support {
    Support::new(vec![SupportCell::new(scope(subject), interval(a, b))]).unwrap()
}
pub fn facts() -> StateFacts {
    StateFacts {
        observation: Observation::Observed, assessment: EvidenceAssessment::Admitted,
        validity: interval(-100_000, 40_000_000), review_by: None,
        admitted_sequence: 1, availability: AvailabilityTime::at(time(0)),
        supersession: None, comparisons: Vec::new(), settlement: SettlementEvidence::NotApplicable,
    }
}
pub fn reported() -> Evidence {
    Evidence::source(SourceEvidence::Reported {
        filing: FilingFactId::parse("ff_fixture").unwrap(), source: digest("synthetic source"), reporting_basis: scope("fixture"),
    }, Purpose::AsFiled, scope("fixture"))
}
pub fn measured() -> Evidence {
    Evidence::source(SourceEvidence::Measured { verification: digest("synthetic verification"), domain: scope("fixture") },
        Purpose::AsFiled, scope("fixture"))
}
pub fn source(evidence: SourceEvidence) -> Evidence { Evidence::source(evidence, Purpose::AsFiled, scope("fixture")) }
pub fn state(evidence: &Evidence) -> ClaimState { ClaimState::evaluate(evidence, &facts(), &cut(10), ViewDecision::Visible) }
pub fn registry() -> TransformRegistry { TransformRegistry::load(TRANSFORMS).unwrap() }
pub fn witness(registry: &TransformRegistry, id: &TransformId) -> TransformWitness {
    TransformWitness {
        registry_digest: registry.digest(), contract_digest: registry.contract(id).unwrap().digest(),
        receipt: digest("synthetic qualification fixture, not a gate record"), status: QualificationStatus::Passed,
        validity: interval(-100_000, 40_000_000), scope: scope("fixture"), purpose: Purpose::AsFiled,
        admitted_sequence: 1, availability: AvailabilityTime::at(time(0)),
    }
}
pub fn qualified(name: &str) -> QualifiedTransform {
    let registry = registry();
    let id = TransformId::parse(name).unwrap();
    registry.qualify(&id, &witness(&registry, &id), &cut(10)).unwrap()
}
pub fn energy_dimension() -> Dimension { Dimension::quantity(KindId::Energy, BasisId::parse("BTU-IT").unwrap()) }
pub fn input(evidence: Evidence, coverage: Coverage, role: InputRole, dimension: Dimension, resolution: TemporalResolution) -> ClaimInput {
    let state = state(&evidence);
    ClaimInput::new(ClaimInputParts {
        evidence, state, coverage, validity: facts().validity, dimension, role,
        world: WorldId::parse("shp.fixture").unwrap(), calibration: Calibration::Uncalibrated,
        origin: DataOrigin::Public, resolution,
    }).unwrap()
}
pub fn member(evidence: Evidence, coverage: Coverage) -> ClaimInput {
    input(evidence, coverage, InputRole::Series, energy_dimension(), TemporalResolution::DailyOrCoarser)
}
pub fn energy(amount: i128) -> ExactQty<EnergyKind> {
    let source = Source::new("BD-032 synthetic exact source-cell fixture", digest("BD-032 synthetic energy basis")).unwrap();
    let row = BasisRow::new(BasisId::parse("BTU-IT").unwrap(), Unit::Dth,
        BasisDefinition::Energy { btu: BtuDef::It, joules_per_btu: fpline_units::constants::btu_it_joules() },
        source).unwrap();
    let registry = Registry::new(vec![row], vec![]).unwrap();
    ExactQty::new(amount, 0, 0, 0, BasisId::parse("BTU-IT").unwrap(), &registry).unwrap()
}
pub fn request(from: Meaning, to: Meaning) -> UseRequest {
    UseRequest {
        from, to, requirement: UseRequirement::DisplayOrCompute, minimum_ceiling: Ceiling::Assumed,
        source_resolution: TemporalResolution::DailyOrCoarser, target_resolution: TemporalResolution::DailyOrCoarser,
        public_data: true, supplied_basis: PropositionBasis::NotApplicable, required_basis: PropositionBasis::NotApplicable,
        act: None, heating_value: None, refund_exposure: None,
    }
}
pub fn refusal(error: ClaimError) -> Refusal {
    match error { ClaimError::Refused(refusal) => refusal, other => panic!("expected typed refusal: {other}") }
}
pub fn rat(n: i128, d: u128) -> Rational { Rational::new(n,d).unwrap() }
