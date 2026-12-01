//! Exact physical quantities survive guarded cold storage without acquiring an
//! interval-total or operational-capacity interpretation. Fixtures are synthetic.
mod common;
mod filing_common;
mod records_common;

use common::{digest, interval, scope, time};
use filing_common as fc;
use fpline_claim::*;
use fpline_money::{Ccy, Price};
use fpline_time::{AvailabilityTime, SupportedTime, TimeEvidence, TimeSource};
use fpline_units::{
    BasisDefinition, BasisId, BasisRow, DurationKind, ExactQty, Kind, KindAndBasis,
    LengthKind, PowerKind, Registry, Source, Unit, hash,
};
use records_common::{disclosure, known, legal_spec, visible};

const BASIS_SOURCE: &str = "synthetic-physical-codec-basis-source";

fn row<K: Kind>(unit: Unit, definition: BasisDefinition) -> BasisRow {
    BasisRow::new(BasisId::parse(&format!("BASE-CODEC-{}", K::ID.name())).unwrap(), unit, definition,
        Source::new(BASIS_SOURCE, digest("synthetic physical basis definition")).unwrap()).unwrap()
}
fn quantity<K: Kind>(row: &BasisRow, registry: &Registry) -> ExactQty<K> {
    ExactQty::new(80_812_500, 4, 4, 2, row.id().clone(), registry).unwrap()
}
fn filing<K: Kind>(row: &BasisRow, registry: &Registry) -> (FilingFact, LegalFact) {
    let (mut spec, act) = fc::fixture(0, FilingVintage::OriginallyFiled, 11);
    spec.value = FilingValue::quantity(&quantity::<K>(row, registry)).unwrap();
    spec.raw_token = "8081.2500".into();
    (fc::build(spec, &act), act)
}
fn filing_archive(fact: &FilingFact) -> RecordArchive {
    let reader = disclosure(fact.world(), false);
    visible(fact.project_archive(&reader.context()).unwrap()).unwrap()
}
fn legal_archive(fact: &LegalFact) -> RecordArchive {
    let reader = disclosure(fact.world(), false);
    visible(fact.project_archive(&reader.context()).unwrap()).unwrap()
}
fn basis_tag_offset(body: &[u8]) -> usize {
    let offsets = body.windows(BASIS_SOURCE.len()).enumerate()
        .filter_map(|(i, part)| (part == BASIS_SOURCE.as_bytes()).then_some(i)).collect::<Vec<_>>();
    assert_eq!(offsets.len(), 1, "one complete archived physical basis row");
    // v1 row wire contract: citation text, 32-byte source digest, definition tag.
    offsets[0] + BASIS_SOURCE.len() + 32
}
fn roundtrip<K: Kind>(unit: Unit, definition: BasisDefinition, expected_tag: u8) {
    let row = row::<K>(unit, definition);
    let registry = Registry::new([row.clone()], []).unwrap();
    let (fact, act) = filing::<K>(&row, &registry); let saved = filing_archive(&fact);
    assert_eq!(saved.body()[basis_tag_offset(saved.body())], expected_tag);
    let restored = FilingFact::restore(fact.id(), fact.world(), saved.body(), &registry, &act, None).unwrap();
    assert!(restored.verify_identity()); assert_eq!(restored.id(), fact.id());
    assert_eq!(filing_archive(&restored).body(), saved.body());
    let shown = fc::view(&restored);
    assert_eq!(shown, fc::view(&fact)); assert_eq!(shown.raw_token(), "8081.2500");
    let FilingValueView::Quantity { quantity, unit: actual_unit, basis } = shown.value()
        else { panic!("exact quantity required") };
    assert_eq!(quantity.kind, K::ID.name()); assert_eq!(actual_unit, unit.symbol());
    assert_eq!(quantity.mantissa, 80_812_500);
    assert_eq!((quantity.scale, quantity.source_scale, quantity.reporting_scale), (4, 4, 2));
    assert_eq!(basis, &row);

    let mut spec = legal_spec(&fc::world(), 10, LegalStatus::Filed);
    spec.payload = LegalPayload::quantity(&ExactQty::<K>::new(80_812_500, 4, 4, 2, row.id().clone(), &registry).unwrap()).unwrap();
    let legal = LegalFact::from_admitted_act(spec, &Label::public()).unwrap();
    let saved = legal_archive(&legal);
    assert_eq!(saved.body()[basis_tag_offset(saved.body())], expected_tag);
    let restored = LegalFact::restore(legal.id(), legal.world(), saved.body(), &registry, None).unwrap();
    assert!(restored.verify_identity()); assert_eq!(restored.id(), legal.id());
    assert_eq!(legal_archive(&restored).body(), saved.body());
    let reader = disclosure(legal.world(), false);
    let shown = visible(restored.project(&reader.context()).unwrap()).unwrap();
    let LegalPayloadView::Quantity { quantity, unit: actual_unit, basis } = shown.payload()
        else { panic!("exact legal quantity required") };
    assert_eq!(quantity.kind, K::ID.name()); assert_eq!(actual_unit, unit.symbol()); assert_eq!(basis, &row);
}

#[test]
fn hours_and_seconds_roundtrip_as_duration_with_append_only_tag_nine() {
    roundtrip::<DurationKind>(Unit::Hour, BasisDefinition::Duration, 9);
    roundtrip::<DurationKind>(Unit::Second, BasisDefinition::Duration, 9);
}

#[test]
fn mechanical_horsepower_and_watts_roundtrip_as_power_with_tag_ten() {
    roundtrip::<PowerKind>(Unit::MechanicalHorsepower, BasisDefinition::Power, 10);
    roundtrip::<PowerKind>(Unit::Watt, BasisDefinition::Power, 10);
}

#[test]
fn miles_and_metres_roundtrip_as_length_with_tag_eleven() {
    roundtrip::<LengthKind>(Unit::Mile, BasisDefinition::Length, 11);
    roundtrip::<LengthKind>(Unit::Metre, BasisDefinition::Length, 11);
}

fn reject_changed_basis<K: Kind>(unit: Unit, replacement_unit: Unit, definition: BasisDefinition) {
    let row = row::<K>(unit, definition.clone()); let registry = Registry::new([row.clone()], []).unwrap();
    let (fact, act) = filing::<K>(&row, &registry); let saved = filing_archive(&fact);
    let replacement = BasisRow::new(row.id().clone(), replacement_unit, definition, row.source().clone()).unwrap();
    let changed_registry = Registry::new([replacement], []).unwrap();
    assert!(FilingFact::restore(fact.id(), fact.world(), saved.body(), &changed_registry, &act, None).is_err());
    let changed_source = BasisRow::new(row.id().clone(), unit, row.definition().clone(),
        Source::new("changed physical basis source", digest("changed physical basis source")).unwrap()).unwrap();
    let changed_registry = Registry::new([changed_source], []).unwrap();
    assert!(FilingFact::restore(fact.id(), fact.world(), saved.body(), &changed_registry, &act, None).is_err());
    let empty = Registry::new([], []).unwrap();
    assert!(FilingFact::restore(fact.id(), fact.world(), saved.body(), &empty, &act, None).is_err());
}

#[test]
fn cold_restore_requires_the_full_pinned_unit_and_citation_not_just_the_basis_name() {
    reject_changed_basis::<DurationKind>(Unit::Hour, Unit::Second, BasisDefinition::Duration);
    reject_changed_basis::<PowerKind>(Unit::MechanicalHorsepower, Unit::Watt, BasisDefinition::Power);
    reject_changed_basis::<LengthKind>(Unit::Mile, Unit::Metre, BasisDefinition::Length);
}

#[test]
fn changed_or_unknown_basis_definition_tag_refuses_even_with_a_recomputed_handle() {
    let row = row::<DurationKind>(Unit::Hour, BasisDefinition::Duration);
    let registry = Registry::new([row.clone()], []).unwrap();
    let (fact, act) = filing::<DurationKind>(&row, &registry); let saved = filing_archive(&fact);
    for wrong_tag in [5, 8, 10, 11, 255] {
        let mut changed = saved.body().to_vec(); changed[basis_tag_offset(saved.body())] = wrong_tag;
        let expected = FilingFactId::parse(&format!("ff_{}", hash(&changed))).unwrap();
        assert!(FilingFact::restore(&expected, fact.world(), &changed, &registry, &act, None).is_err());
    }
}

#[test]
fn rate_denominators_keep_the_new_kind_and_exact_basis_on_cold_restore() {
    for (unit, definition) in [(Unit::Hour, BasisDefinition::Duration),
        (Unit::MechanicalHorsepower, BasisDefinition::Power), (Unit::Mile, BasisDefinition::Length)] {
        let id = BasisId::parse(&format!("BASE-RATE-{}", unit.kind().name())).unwrap();
        let row = BasisRow::new(id.clone(), unit, definition,
            Source::new(BASIS_SOURCE, digest("synthetic price denominator basis")).unwrap()).unwrap();
        let registry = Registry::new([row], []).unwrap();
        let price = Price::new(Ccy::Usd, 12_345, 4, KindAndBasis { kind: unit.kind().name(), basis: id }).unwrap();
        let mut spec = legal_spec(&fc::world(), 10, LegalStatus::Filed);
        spec.payload = LegalPayload::rate(scope("schedule"), scope("physical-component"), price.clone(), None, None).unwrap();
        let fact = LegalFact::from_admitted_act(spec, &Label::public()).unwrap(); let saved = legal_archive(&fact);
        let restored = LegalFact::restore(fact.id(), fact.world(), saved.body(), &registry, None).unwrap();
        assert_eq!(legal_archive(&restored).body(), saved.body());
        let reader = disclosure(fact.world(), false);
        let shown = visible(restored.project(&reader.context()).unwrap()).unwrap();
        let LegalPayloadView::Rate { value, .. } = shown.payload() else { panic!("rate required") };
        assert_eq!(value, &price);
    }
}

fn reject_interval_total<K: Kind>(unit: Unit, definition: BasisDefinition) {
    let row = row::<K>(unit, definition); let registry = Registry::new([row.clone()], []).unwrap();
    let (fact, _) = filing::<K>(&row, &registry);
    let admission = FilingAdmission { sequence: 1, ordinal: 0, available_to_decider: AvailabilityTime::at(time(11)),
        witness: digest("synthetic physical quantity admission"), restrictions: fc::restrictions() };
    let history = FilingHistory::from_admitted(FilingDecisionScope {
        world: fc::world(), context: scope("physical-context"), principal: scope("decider"),
        observation_policy: digest("synthetic physical reporting policy"),
    }, vec![AdmittedFilingFact { fact: fact.clone(), admission, public_proof: None }], vec![], vec![]).unwrap();
    let reader = disclosure(fact.world(), false);
    let query = FilingQuery { cell: fc::view(&fact).key().cell.clone(),
        policy: Some(FilingVintagePolicy::LatestAsKnownAt(time(150))), cut: known(1, 150),
        parser: fc::parser("v1"), mode: FilingReadMode::Operational, require_fact: None };
    let Projected::Visible(selection) = history.project(&query, &reader.context()).unwrap()
        else { panic!("selected filing required") };
    let selection = selection.unwrap();
    let timing = FilingClaimTiming { collection_time: SupportedTime::at(time(12)),
        record_time: TimeEvidence::new(TimeSource::Filing, time(14), Some(1)).unwrap(),
        validity: interval(0, 2000), review_by: None };
    let total = FilingIntervalTotalAdmission { fact: fact.id().clone(), admission: FilingAdmission {
        sequence: 1, ordinal: 1, available_to_decider: AvailabilityTime::at(time(15)),
        witness: digest("unsupported interval-total interpretation"), restrictions: fc::restrictions(),
    } };
    let Projected::Visible(result) = selection.project_reported_numeric(&timing, &total, &registry, &reader.context()).unwrap()
        else { panic!("guarded typed refusal required") };
    assert_eq!(result.unwrap_err().refusal_code(), Some(105));
}

#[test]
fn preserving_station_hours_power_or_mileage_does_not_authorize_interval_total_claims() {
    reject_interval_total::<DurationKind>(Unit::Hour, BasisDefinition::Duration);
    reject_interval_total::<PowerKind>(Unit::MechanicalHorsepower, BasisDefinition::Power);
    reject_interval_total::<LengthKind>(Unit::Mile, BasisDefinition::Length);
}
