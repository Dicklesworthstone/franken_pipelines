mod common;
mod records_common;
use common::*;
use records_common::{disclosure, legal_spec, rights, version, visible, known};
use fpline_claim::*;
use fpline_money::{Ccy, Money, MoneyPrecision, Price};
use fpline_time::{AvailabilityTime, LegalTime, SupportedTime, TimeEvidence, TimeSource};
use fpline_units::{
    BasisDefinition, BasisId, BasisRow, ExactQty, GasBase, Kind, KindAndBasis,
    LiqBasis, PressureAbs, PressureUnit, Rational, Registry, Source, TempAbs, Unit,
    WorldId, formats, hash,
};
use std::collections::BTreeSet;

fn world() -> WorldId { WorldId::parse("shp.fixture").unwrap() }
fn units() -> Registry { Registry::new([energy(1).basis_row().clone()], []).unwrap() }
fn id_of(body: &[u8]) -> LegalFactId {
    LegalFactId::parse(&format!("lf_{}", hash(body))).unwrap()
}
fn archive(fact: &LegalFact, internal: bool) -> RecordArchive {
    let reader = disclosure(fact.world(), internal);
    visible(fact.project_archive(&reader.context()).unwrap()).unwrap()
}
fn show(fact: &LegalFact, internal: bool) -> LegalView {
    let reader = disclosure(fact.world(), internal);
    visible(fact.project(&reader.context()).unwrap()).unwrap()
}
fn rebuild(fact: &LegalFact, registry: &Registry, previous: Option<&LegalFact>) -> LegalFact {
    let saved = archive(fact, true);
    let restored = LegalFact::restore(fact.id(), fact.world(), saved.body(), registry, previous).unwrap();
    assert!(restored.verify_identity());
    assert_eq!(restored.id(), fact.id());
    let actual = show(&restored, true);
    let expected = show(fact, true);
    assert_eq!(actual, expected);
    if let LegalPayloadView::Money(expected) = expected.payload() {
        let LegalPayloadView::Money(actual) = actual.payload() else { panic!("expected restored money") };
        assert_eq!(actual.to_parts(), expected.to_parts());
    }
    assert_eq!(archive(&restored, true).body(), saved.body());
    restored
}

#[test]
fn every_legal_kind_round_trips_without_new_authority() {
    for kind in [
        LegalKind::TariffRecord, LegalKind::RateComponent, LegalKind::RateCase, LegalKind::Order,
        LegalKind::Certificate, LegalKind::Settlement, LegalKind::ContractTerm, LegalKind::CapacityRight,
        LegalKind::ScheduledQuantity, LegalKind::ConfirmedQuantity, LegalKind::AllocatedQuantity,
        LegalKind::Notice, LegalKind::MaopOfRecord, LegalKind::Designation, LegalKind::IndexCeiling,
        LegalKind::FilingAct,
    ] {
        let mut spec = legal_spec(&world(), 10, LegalStatus::Filed);
        spec.kind = kind;
        if matches!(kind, LegalKind::MaopOfRecord | LegalKind::Designation) {
            spec.record_support = Some(LegalRecordSupport {
                traceable: RecordTruth::Yes, verifiable: RecordTruth::No, complete: RecordTruth::Unknown,
            });
        }
        let fact = LegalFact::from_admitted_act(spec, &Label::public()).unwrap();
        let restored = rebuild(&fact, &units(), None);
        assert_eq!(show(&restored, false).kind(), kind);
    }
}

#[test]
fn each_payload_family_preserves_exact_values_limits_and_references() {
    let denominator = KindAndBasis { kind: "energy", basis: BasisId::parse("BTU-IT").unwrap() };
    let price = |amount| Price::new(Ccy::Cad, amount, 4, denominator.clone()).unwrap();
    let payloads = [
        LegalPayload::quantity(&energy(-42)).unwrap(),
        LegalPayload::money(Money::with_precision(Ccy::Cad, -150,
            MoneyPrecision { scale: 3, source_scale: 4, reporting_scale: 2 }).unwrap()),
        LegalPayload::rate(scope("schedule"), scope("component"), price(4300),
            Some(price(4000)), Some(price(4600))).unwrap(),
        LegalPayload::clause("synthetic clause locator".into(),
            SourceSha256::parse_hex(&"ab".repeat(32)).unwrap()).unwrap(),
        LegalPayload::right(scope("capacity-right"), digest("synthetic terms")).unwrap(),
        LegalPayload::designation(scope("segment"), scope("synthetic-class")),
    ];
    for payload in payloads {
        let mut spec = legal_spec(&world(), 10, LegalStatus::Filed);
        spec.payload = payload;
        let fact = LegalFact::from_admitted_act(spec, &Label::public()).unwrap();
        rebuild(&fact, &units(), None);
    }
}

#[test]
fn status_flags_retroactivity_and_jurisdiction_are_exact() {
    let statuses = [
        LegalStatus::Filed, LegalStatus::Suspended, LegalStatus::EffectiveSubjectToRefund,
        LegalStatus::Final { judicial_review_pending: false },
        LegalStatus::Final { judicial_review_pending: true },
        LegalStatus::VacatedOrRemanded { vacatur: false },
        LegalStatus::VacatedOrRemanded { vacatur: true },
        LegalStatus::Rejected, LegalStatus::Withdrawn, LegalStatus::Superseded, LegalStatus::Expired,
    ];
    let retroactivities = [
        Retroactivity::None, Retroactivity::RefundWithInterest { rule: scope("refund-rule") },
        Retroactivity::ProspectiveOnly, Retroactivity::PpaToProductionMonth { clause: scope("correction-clause") },
        Retroactivity::TrueUp { period: scope("period") },
    ];
    let jurisdictions = [
        Jurisdiction::Undetermined, Jurisdiction::Nga4, Jurisdiction::Nga5, Jurisdiction::Nga7,
        Jurisdiction::Ngpa311, Jurisdiction::Hinshaw, Jurisdiction::Ica, Jurisdiction::State(scope("state")),
    ];
    for (index, status) in statuses.into_iter().enumerate() {
        let mut spec = legal_spec(&world(), 10, status);
        spec.retroactivity = retroactivities[index % retroactivities.len()].clone();
        spec.jurisdiction = jurisdictions[index % jurisdictions.len()].clone();
        let fact = LegalFact::from_admitted_act(spec, &Label::public()).unwrap();
        let restored = rebuild(&fact, &units(), None);
        assert_eq!(show(&restored, false).status(), status);
    }
}

#[test]
fn issuer_variants_and_supported_clocks_survive_restore() {
    let issuers = [
        Issuer::Ferc, Issuer::Phmsa, Issuer::Cer, Issuer::StateCommission(scope("state")),
        Issuer::Court(scope("court")), Issuer::Operator(scope("operator")),
        Issuer::Transporter(scope("transporter")), Issuer::Shipper(scope("shipper")),
        Issuer::ContractParties(BTreeSet::from([scope("party-a"), scope("party-b")])),
    ];
    for issuer in issuers {
        let mut spec = legal_spec(&world(), 10, LegalStatus::Filed);
        spec.issuer = issuer;
        let supported = SupportedTime::new(time(9), time(11)).unwrap();
        spec.act = RecordedIssuerAct::from_admitted(spec.act.admitted().clone(), supported).unwrap();
        spec.time = LegalTime::new(supported, interval(-200, -100), AvailabilityTime::Unknown,
            TimeEvidence::new(TimeSource::Manual, time(100), Some(60)).unwrap());
        let fact = LegalFact::from_admitted_act(spec, &Label::public()).unwrap();
        rebuild(&fact, &units(), None);
    }
    let simulated = WorldId::parse("sim.w7kq2ma.3e81c0d9").unwrap();
    let fact = LegalFact::from_admitted_act(legal_spec(&simulated, 10, LegalStatus::Filed), &Label::public()).unwrap();
    rebuild(&fact, &units(), None);
}

#[test]
fn provenance_inputs_and_transitive_restrictions_remain_bound() {
    let mut spec = legal_spec(&world(), 10, LegalStatus::Filed);
    let claim = fpline_units::ClaimId::parse("clm_input").unwrap();
    let legal = LegalFactId::parse(&format!("lf_{}", digest("legal input"))).unwrap();
    let source = SourceSha256::parse_hex(&"ab".repeat(32)).unwrap();
    let parameters = digest("recipe parameters");
    let act = digest("human act");
    spec.provenance = RecordProvenance {
        claims: BTreeSet::from([claim.clone()]), legal_facts: BTreeSet::from([legal]),
        sources: BTreeSet::from([source]), acts: BTreeSet::from([act]),
        recipes: BTreeSet::from([RecordRecipe {
            transform: TransformId::parse("transform.codec").unwrap(), code_revision: scope("revision"),
            parameters, seed_commitment: Some(digest("sealed seed commitment")),
        }]),
    };
    let internal = Label::new([Restriction::Internal]).unwrap();
    spec.input_restrictions = [
        RecordInputId::Claim(claim), RecordInputId::Legal(legal), RecordInputId::Source(source),
        RecordInputId::Act(act), RecordInputId::Parameters(parameters),
    ].into_iter().map(|id| (id, SourceRestrictions { label: internal.clone(), rights: rights() })).collect();
    let fact = LegalFact::from_admitted_act(spec, &Label::public()).unwrap();
    let restored = rebuild(&fact, &units(), None);
    let outsider = disclosure(&world(), false);
    assert!(matches!(restored.project(&outsider.context()).unwrap(), Projected::NotFound));
    assert!(matches!(restored.project_archive(&outsider.context()).unwrap(), Projected::NotFound));
    let foreign = disclosure(&WorldId::parse("shp.other").unwrap(), true);
    assert!(matches!(restored.project_archive(&foreign.context()).unwrap(), Projected::NotFound));
}

#[test]
fn restore_requires_complete_predecessor_chain_and_preserves_refund_resolution() {
    let a = LegalFact::from_admitted_act(legal_spec(&world(), 10, LegalStatus::Filed), &Label::public()).unwrap();
    let b = LegalFact::supersede(&a, legal_spec(&world(), 20, LegalStatus::Suspended),
        LegalChange::StatusTransition, BTreeSet::new(), &Label::public()).unwrap();
    let c = LegalFact::supersede(&b, legal_spec(&world(), 30, LegalStatus::EffectiveSubjectToRefund),
        LegalChange::StatusTransition, BTreeSet::new(), &Label::public()).unwrap();
    let resolution = LegalFactId::parse(&format!("lf_{}", digest("independently admitted final refund order"))).unwrap();
    let mut spec = legal_spec(&world(), 40, LegalStatus::Final { judicial_review_pending: false });
    spec.refund_conditions.clear();
    spec.input_restrictions.insert(RecordInputId::Legal(resolution),
        SourceRestrictions { label: Label::public(), rights: rights() });
    let d = LegalFact::supersede(&c, spec, LegalChange::StatusTransition,
        BTreeSet::from([RefundResolution { condition: scope("refund-condition"), order: resolution }]),
        &Label::public()).unwrap();
    let old = LegalHistory::from_admitted(vec![version(a.clone(), 1, 11), version(b.clone(), 2, 21),
        version(c.clone(), 3, 31), version(d.clone(), 4, 41)]).unwrap();
    let ar = rebuild(&a, &units(), None);
    let br = rebuild(&b, &units(), Some(&ar));
    let cr = rebuild(&c, &units(), Some(&br));
    let dr = rebuild(&d, &units(), Some(&cr));
    let saved = archive(&d, false);
    assert!(LegalFact::restore(d.id(), &world(), saved.body(), &units(), None).is_err());
    assert_eq!(LegalFact::restore(d.id(), &world(), saved.body(), &units(), Some(&ar)).unwrap_err(),
        RecordError::EditNotSupersede);
    assert!(LegalFact::restore(a.id(), &world(), archive(&a, false).body(), &units(), Some(&ar)).is_err());
    let restored = LegalHistory::from_admitted(vec![version(ar, 1, 11), version(br, 2, 21),
        version(cr, 3, 31), version(dr, 4, 41)]).unwrap();
    let reader = disclosure(&world(), false);
    for (sequence, expected) in [(1, LegalStatus::Filed), (2, LegalStatus::Suspended),
        (3, LegalStatus::EffectiveSubjectToRefund), (4, LegalStatus::Final { judicial_review_pending: false })] {
        let before = old.project_at(&world(), time(150), &known(sequence, 100), &reader.context()).unwrap();
        let after = restored.project_at(&world(), time(150), &known(sequence, 100), &reader.context()).unwrap();
        assert_eq!(before, after);
        assert_eq!(visible(after).unwrap().status(), expected);
    }
}

#[test]
fn same_basis_name_with_changed_source_metadata_does_not_restore_quantity() {
    let fact = LegalFact::from_admitted_act(legal_spec(&world(), 10, LegalStatus::Filed), &Label::public()).unwrap();
    let saved = archive(&fact, false);
    let original = energy(1).basis_row().clone();
    let altered = BasisRow::new(original.id().clone(), original.unit(), original.definition().clone(),
        Source::new("changed citation", digest("changed basis source")).unwrap()).unwrap();
    let changed = Registry::new([altered], []).unwrap();
    assert!(LegalFact::restore(fact.id(), &world(), saved.body(), &changed, None).is_err());
    let missing = Registry::new([], []).unwrap();
    assert!(LegalFact::restore(fact.id(), &world(), saved.body(), &missing, None).is_err());
    assert!(LegalFact::restore(fact.id(), &world(), saved.body(), &units(), None).is_ok());
}

fn quantity_registry() -> Registry {
    let source = Source::new("synthetic codec basis", digest("synthetic codec basis")).unwrap();
    let row = |id, unit, definition| BasisRow::new(BasisId::parse(id).unwrap(), unit, definition, source.clone()).unwrap();
    Registry::new([
        energy(1).basis_row().clone(),
        row("BASE-GAS", Unit::Mcf, BasisDefinition::Gas(GasBase {
            pressure: PressureAbs::new(Rational::from_integer(101325), PressureUnit::Pascal).unwrap(),
            temperature: TempAbs::kelvin(Rational::from_integer(288)).unwrap(),
            water: fpline_units::WaterBasis::Dry, source: source.clone(),
        })),
        row("BASE-LIQ", Unit::Barrel, BasisDefinition::Liquid(LiqBasis::Gsv60F)),
        row("BASE-DIST", Unit::BarrelMile, BasisDefinition::VolumeDistance(LiqBasis::Nsv60F)),
        row("SI", Unit::Fraction, BasisDefinition::Dimensionless),
        row("SI", Unit::FractionDelta, BasisDefinition::Dimensionless),
        row("SI", Unit::Pascal, BasisDefinition::AbsolutePressure),
        row("SI", Unit::Kelvin, BasisDefinition::AbsoluteTemperature),
        row("SI", Unit::KelvinDelta, BasisDefinition::TemperatureDelta),
    ], []).unwrap()
}
fn quantity<K: Kind>(registry: &Registry, basis: &str) -> LegalPayload {
    LegalPayload::quantity(&ExactQty::<K>::new(1, 0, 0, 0,
        BasisId::parse(basis).unwrap(), registry).unwrap()).unwrap()
}
#[test]
fn all_nine_quantity_kinds_restore_through_typed_adapters() {
    let registry = quantity_registry();
    use fpline_units::{GasVolume, EnergyKind, LiquidVolume, VolumeDistance, FractionKind,
        FractionDeltaKind, PressureKind, TempAbsKind, TempDeltaKind};
    for payload in [
        quantity::<GasVolume>(&registry, "BASE-GAS"), quantity::<EnergyKind>(&registry, "BTU-IT"),
        quantity::<LiquidVolume>(&registry, "BASE-LIQ"), quantity::<VolumeDistance>(&registry, "BASE-DIST"),
        quantity::<FractionKind>(&registry, "SI"), quantity::<FractionDeltaKind>(&registry, "SI"),
        quantity::<PressureKind>(&registry, "SI"), quantity::<TempAbsKind>(&registry, "SI"),
        quantity::<TempDeltaKind>(&registry, "SI"),
    ] {
        let mut spec = legal_spec(&world(), 10, LegalStatus::Filed);
        spec.payload = payload;
        let fact = LegalFact::from_admitted_act(spec, &Label::public()).unwrap();
        rebuild(&fact, &registry, None);
    }
}
fn change_quantity(body: &[u8], update: impl FnOnce(&mut formats::QtyParts)) -> Vec<u8> {
    let start = body.windows(4).position(|part| part == b"FPLN").unwrap();
    let length = u32::from_le_bytes(body[start + 8..start + 12].try_into().unwrap()) as usize + 16;
    let mut parts = formats::qty::decode(&body[start..start + length]).unwrap();
    update(&mut parts);
    let changed = formats::qty::encode(&parts).unwrap();
    assert_eq!(changed.len(), length);
    let mut result = body.to_vec();
    result[start..start + length].copy_from_slice(&changed);
    result
}
#[test]
fn valid_neutral_frames_cannot_bypass_typed_quantity_domains() {
    let registry = quantity_registry();
    for (payload, value) in [
        (quantity::<fpline_units::FractionKind>(&registry, "SI"), 2),
        (quantity::<fpline_units::PressureKind>(&registry, "SI"), 0),
        (quantity::<fpline_units::TempAbsKind>(&registry, "SI"), -1),
    ] {
        let mut spec = legal_spec(&world(), 10, LegalStatus::Filed);
        spec.payload = payload;
        let fact = LegalFact::from_admitted_act(spec, &Label::public()).unwrap();
        let saved = archive(&fact, false);
        let changed = change_quantity(saved.body(), |parts| parts.mantissa = value);
        assert!(LegalFact::restore(id_of(&changed), &world(), &changed, &registry, None).is_err());
    }
}

#[test]
fn wrong_identity_world_versions_lengths_tags_and_trailing_bytes_refuse() {
    let fact = LegalFact::from_admitted_act(legal_spec(&world(), 10, LegalStatus::Filed), &Label::public()).unwrap();
    let saved = archive(&fact, false);
    let bytes = saved.body();
    assert!(LegalFact::restore(id_of(b"another body"), &world(), bytes, &units(), None).is_err());
    assert_eq!(LegalFact::restore(fact.id(), &WorldId::parse("shp.other").unwrap(), bytes, &units(), None)
        .unwrap_err(), RecordError::WorldMismatch);
    for length in 0..bytes.len() {
        let truncated = &bytes[..length];
        assert!(LegalFact::restore(id_of(truncated), &world(), truncated, &units(), None).is_err());
    }
    let domain = b"fpline.legal-record/1\0";
    let mut unknown_version = bytes.to_vec(); unknown_version[domain.len() - 2] = b'2';
    let mut unknown_kind = bytes.to_vec(); unknown_kind[domain.len()] = 255;
    let mut oversized_text = bytes.to_vec();
    oversized_text[domain.len() + 2..domain.len() + 6].copy_from_slice(&u32::MAX.to_le_bytes());
    let mut trailing = bytes.to_vec(); trailing.push(0);
    for changed in [unknown_version, unknown_kind, oversized_text, trailing] {
        assert!(LegalFact::restore(id_of(&changed), &world(), &changed, &units(), None).is_err());
    }
    let huge = vec![0; MAX_RECORD_BYTES + 1];
    assert!(LegalFact::restore(id_of(&huge), &world(), &huge, &units(), None).is_err());
}

#[test]
fn duplicated_or_reordered_issuer_sets_are_not_normalized_on_restore() {
    let mut spec = legal_spec(&world(), 10, LegalStatus::Filed);
    spec.issuer = Issuer::ContractParties(BTreeSet::from([scope("party-a"), scope("party-b")]));
    let fact = LegalFact::from_admitted_act(spec, &Label::public()).unwrap();
    let saved = archive(&fact, false);
    let bytes = saved.body();
    let a = bytes.windows(7).position(|part| part == b"party-a").unwrap();
    let b = bytes.windows(7).position(|part| part == b"party-b").unwrap();
    let mut reversed = bytes.to_vec();
    reversed[a..a + 7].copy_from_slice(b"party-b");
    reversed[b..b + 7].copy_from_slice(b"party-a");
    let mut duplicate = bytes.to_vec(); duplicate[b..b + 7].copy_from_slice(b"party-a");
    for changed in [reversed, duplicate] {
        assert!(LegalFact::restore(id_of(&changed), &world(), &changed, &units(), None).is_err());
    }
}

#[test]
fn restoring_a_supersession_cannot_lower_the_predecessors_label() {
    let mut spec = legal_spec(&world(), 10, LegalStatus::Filed);
    spec.confidentiality = Label::new([Restriction::Internal]).unwrap();
    let previous = LegalFact::from_admitted_act(spec, &Label::public()).unwrap();
    let next = LegalFact::supersede(&previous, legal_spec(&world(), 20, LegalStatus::Filed),
        LegalChange::Correction, BTreeSet::new(), &Label::public()).unwrap();
    let saved = archive(&next, true);
    let marker = b"fpline.label/1\0";
    let positions: Vec<_> = saved.body().windows(marker.len()).enumerate()
        .filter_map(|(index, bytes)| (bytes == marker).then_some(index)).collect();
    // Input restrictions precede the final content label; sender taint is last.
    let start = positions[positions.len() - 2] - 4;
    let length = u32::from_le_bytes(saved.body()[start..start + 4].try_into().unwrap()) as usize;
    let public = Label::public().canonical_bytes();
    let mut changed = saved.body().to_vec();
    let replacement: Vec<_> = (public.len() as u32).to_le_bytes().into_iter().chain(public).collect();
    drop(changed.splice(start..start + 4 + length, replacement));
    assert!(LegalFact::restore(id_of(&changed), &world(), &changed, &units(), Some(&previous)).is_err());
    let restored = rebuild(&next, &units(), Some(&previous));
    let outsider = disclosure(&world(), false);
    assert!(matches!(restored.project(&outsider.context()).unwrap(), Projected::NotFound));
}
