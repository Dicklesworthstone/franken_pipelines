mod common;
mod records_common;
mod filing_common;
use common::*;
use records_common::{disclosure, rights, visible};
use filing_common as fc;
use fpline_claim::*;
use fpline_money::{Ccy, Money, MoneyPrecision};
use fpline_time::AvailabilityTime;
use fpline_units::{BasisId, EnergyKind, ExactQty, Registry, WorldId};
use std::collections::{BTreeMap, BTreeSet};

fn original() -> (FilingFactSpec, LegalFact) { fc::fixture(10, FilingVintage::OriginallyFiled, 11) }
fn name(namespace: &str, local: &str) -> FilingQName {
    FilingQName { namespace: namespace.into(), local_name: local.into() }
}
fn scaled_energy(mantissa: i128, scale: u8) -> ExactQty<EnergyKind> {
    let row = energy(1).basis_row().clone();
    let registry = Registry::new(vec![row], vec![]).unwrap();
    ExactQty::new(mantissa, scale, scale, scale, BasisId::parse("BTU-IT").unwrap(), &registry).unwrap()
}

#[test]
fn original_amendment_and_resubmission_have_distinct_immutable_ids() {
    let original = fc::make_fact(10, FilingVintage::OriginallyFiled, 11);
    let amendment = fc::make_fact(11, FilingVintage::Amended(1), 21);
    let resubmission = fc::make_fact(11, FilingVintage::Resubmitted(1), 21);
    assert_eq!(BTreeSet::from([original.id(), amendment.id(), resubmission.id()]).len(), 3);
    let a = fc::view(&original); let b = fc::view(&resubmission);
    assert_eq!(a.key().cell, b.key().cell);
    assert_eq!(a.key().vintage, FilingVintage::OriginallyFiled);
    assert_eq!(b.key().vintage, FilingVintage::Resubmitted(1));
    assert_eq!(a.raw_token(), "10"); assert_eq!(b.raw_token(), "11");
    assert_eq!(a.source_sha256(), fc::source());
    assert!(original.verify_identity() && amendment.verify_identity() && resubmission.verify_identity());
    let evidence = a.evidence(Purpose::AsFiled, a.reporting_scope().clone());
    assert_eq!(evidence.class(), &EvidenceClass::Reported { filing: original.id().clone() });
    assert_eq!(evidence.ceiling(), Ceiling::Reported);
    assert_eq!(a.evidence(Purpose::Physical, a.reporting_scope().clone()).ceiling(), Ceiling::Uncalibrated);
}

#[test]
fn every_material_cell_and_source_interpretation_changes_content_identity() {
    let (spec, act) = original();
    let original = fc::build(spec.clone(), &act);
    let mut variants = Vec::new();
    let mut changed = spec.clone(); changed.key.cell.respondent = FilingRespondent::Opid(123); variants.push(changed);
    let mut changed = spec.clone(); changed.key.cell.form = FilingForm::Form6Q; variants.push(changed);
    let mut changed = spec.clone(); changed.key.cell.period = FilingPeriod::Instant(time(100)); variants.push(changed);
    let mut changed = spec.clone(); changed.key.cell.locator = FilingLocator::PageLine {
        page: "520".into(), line: "different-line".into(), column: Some("value".into()),
    }; variants.push(changed);
    let mut changed = spec.clone(); changed.key.vintage = FilingVintage::Amended(1); variants.push(changed);
    let mut changed = spec.clone(); changed.value = FilingValue::quantity(&energy(11)).unwrap(); variants.push(changed);
    let mut changed = spec.clone(); changed.raw_token = "10.0".into(); variants.push(changed);
    let mut changed = spec.clone(); changed.extraction.parser_version = scope("v2"); variants.push(changed);
    let mut changed = spec.clone(); changed.extraction.parser = scope("another-parser"); variants.push(changed);
    let mut changed = spec.clone(); changed.confidentiality = Label::new([Restriction::Internal]).unwrap(); variants.push(changed);
    let mut changed = spec.clone(); changed.existence = Existence::Under(Label::public()); variants.push(changed);
    for changed in variants {
        let fact = fc::build(changed, &act);
        assert_ne!(original.id(), fact.id()); assert!(fact.verify_identity());
    }
    // Same data, but a distinct sender/source restriction must not disappear
    // merely because the output is already under an equally restrictive label.
    let internal = Label::new([Restriction::Internal]).unwrap();
    let mut held = spec.clone(); held.confidentiality = internal.clone();
    let a = fc::build(held.clone(), &act);
    let b = FilingFact::from_admitted_act(held.clone(), &act, &fc::restrictions(), &internal).unwrap();
    let c = FilingFact::from_admitted_act(held, &act,
        &SourceRestrictions { label: internal, rights: rights() }, &Label::public()).unwrap();
    assert_ne!(a.id(), b.id()); assert_ne!(a.id(), c.id()); assert_ne!(b.id(), c.id());
}

#[test]
fn identity_is_repeatable_across_generated_exact_values() {
    let mut ids = BTreeSet::new();
    for amount in -128..=128 {
        let (spec, act) = fc::fixture(amount, FilingVintage::OriginallyFiled, 11);
        let first = fc::build(spec.clone(), &act); let second = fc::build(spec, &act);
        assert_eq!(first.id(), second.id()); assert!(first.verify_identity());
        assert!(ids.insert(first.id().clone()));
    }
    assert_eq!(ids.len(), 257);
}

#[test]
fn exact_quantity_and_money_preserve_printed_scale_without_rounding() {
    let (mut spec, act) = original();
    spec.value = FilingValue::quantity(&scaled_energy(6_978_000, 4)).unwrap();
    spec.raw_token = "697.8000".into();
    let fact = fc::build(spec.clone(), &act);
    let shown = fc::view(&fact);
    match shown.value() {
        FilingValueView::Quantity { quantity, unit, basis } => {
            assert_eq!((quantity.mantissa, quantity.scale, quantity.source_scale, quantity.reporting_scale), (6_978_000,4,4,4));
            assert_eq!(unit, "Dth"); assert_eq!(basis.id().as_str(), "BTU-IT");
        }
        other => panic!("expected exact quantity: {other:?}"),
    }
    assert_eq!(shown.raw_token(), "697.8000");
    spec.value = FilingValue::quantity(&scaled_energy(6_978, 1)).unwrap();
    assert_ne!(fact.id(), fc::build(spec.clone(), &act).id());
    let money = Money::with_precision(Ccy::Cad, 150, MoneyPrecision { scale: 3, source_scale: 3, reporting_scale: 3 }).unwrap();
    spec.value = FilingValue::money(money); spec.raw_token = "1.500".into();
    let shown = fc::view(&fc::build(spec, &act));
    assert_eq!(shown.value(), &FilingValueView::Money(money));
    let FilingValueView::Money(projected) = shown.value() else { panic!("expected filed money") };
    assert_eq!(projected.to_parts(), money.to_parts());
    assert_eq!(projected.precision(), money.precision());
    assert_eq!(shown.raw_token(), "1.500");
}

#[test]
fn line_keys_do_not_alias_a_total_or_another_column() {
    // Names and line labels are synthetic; no unsourced real line number is asserted.
    let (mut received, act) = fc::fixture(0, FilingVintage::OriginallyFiled, 11);
    received.key.cell.locator = fc::cell("520", "synthetic-received-for-transmission").locator;
    let mut total = received.clone();
    total.key.cell.locator = fc::cell("520", "synthetic-total-receipts").locator;
    total.value = FilingValue::quantity(&scaled_energy(6_978, 1)).unwrap(); total.raw_token = "697.8".into();
    let received = fc::view(&fc::build(received, &act));
    let total = fc::view(&fc::build(total, &act));
    assert_ne!(received.key(), total.key()); assert_eq!(fc::amount(&received), 0);
    assert_eq!(total.raw_token(), "697.8");

    let (mut a, act) = original(); let mut b = a.clone();
    a.key.cell.locator = FilingLocator::PageLine { page: "a".into(), line: "bc".into(), column: None };
    b.key.cell.locator = FilingLocator::PageLine { page: "ab".into(), line: "c".into(), column: None };
    assert_ne!(fc::build(a, &act).id(), fc::build(b, &act).id());
}

#[test]
fn xbrl_names_context_and_sorted_dimensions_are_all_bound() {
    let (mut a, act) = original();
    let entries = [
        (name("urn:synthetic:axes", "System"), FilingDimensionValue::Explicit(name("urn:synthetic:members", "North"))),
        (name("urn:synthetic:axes", "Account"), FilingDimensionValue::Typed("<account>101</account>".into())),
    ];
    a.key.cell.locator = FilingLocator::Xbrl {
        element: name("urn:synthetic:v1", "Receipts"), context: "year-2021".into(),
        dimensions: entries.clone().into_iter().collect(),
    };
    let first = fc::build(a.clone(), &act);
    let mut b = a.clone();
    if let FilingLocator::Xbrl { dimensions, .. } = &mut b.key.cell.locator {
        *dimensions = entries.into_iter().rev().collect();
    }
    assert_eq!(first.id(), fc::build(b, &act).id());
    for which in 0..4 {
        let mut changed = a.clone();
        if let FilingLocator::Xbrl { element, context, dimensions } = &mut changed.key.cell.locator {
            match which {
                0 => element.namespace = "urn:synthetic:v2".into(),
                1 => *context = "year-2020".into(),
                2 => { dimensions.insert(name("urn:synthetic:axes", "System"), FilingDimensionValue::Explicit(name("urn:synthetic:members", "South"))); },
                _ => { dimensions.insert(name("urn:synthetic:other-axes", "System"), FilingDimensionValue::Typed("North".into())); },
            }
        }
        assert_ne!(first.id(), fc::build(changed, &act).id());
    }
}

#[test]
fn only_the_actual_same_world_filing_act_can_back_a_record() {
    let (spec, _) = original();
    let mut wrong_kind = fc::act_spec(11); wrong_kind.kind = LegalKind::TariffRecord;
    let act = LegalFact::from_admitted_act(wrong_kind, &Label::public()).unwrap();
    assert_eq!(FilingFact::from_admitted_act(spec.clone(), &act, &fc::restrictions(), &Label::public())
        .unwrap_err().refusal_code(), Some(222));
    let (mut wrong_world, act) = original();
    wrong_world.world = WorldId::parse("shp.other").unwrap();
    assert_eq!(FilingFact::from_admitted_act(wrong_world, &act, &fc::restrictions(), &Label::public())
        .unwrap_err().refusal_code(), Some(305));
    let fact = fc::build(spec, &act); let shown = fc::view(&fact);
    assert_eq!(shown.filing_act(), act.id()); assert_eq!(shown.filing_status(), LegalStatus::Filed);
}

#[test]
fn instrument_publication_and_source_cannot_be_substituted() {
    let (spec, act) = original();
    for which in 0..3 {
        let mut changed = spec.clone();
        match which {
            0 => changed.filing_id = scope("unrelated-filing"),
            1 => changed.publication_time = AvailabilityTime::at(time(10)),
            _ => changed.source_sha256 = SourceSha256::parse_hex(&"ab".repeat(32)).unwrap(),
        }
        assert!(matches!(FilingFact::from_admitted_act(changed, &act, &fc::restrictions(), &Label::public()), Err(RecordError::Invalid(_))));
    }
    let mut missing_source = fc::act_spec(11);
    missing_source.provenance.sources.clear(); missing_source.input_restrictions.clear();
    let missing_source = LegalFact::from_admitted_act(missing_source, &Label::public()).unwrap();
    assert!(FilingFact::from_admitted_act(spec, &missing_source, &fc::restrictions(), &Label::public()).is_err());
}

#[test]
fn parser_upgrade_appends_same_vintage_without_editing_the_original() {
    let (mut spec, act) = original(); spec.raw_token = "PT8081H".into();
    let old = fc::build(spec.clone(), &act); let old_id = old.id().clone();
    spec.value = FilingValue::quantity(&energy(8_081)).unwrap(); spec.extraction = fc::parser("v2");
    let new = FilingFact::reextract(&old, spec, &act, &fc::restrictions(), &Label::public()).unwrap();
    assert_ne!(new.id(), old.id()); assert_eq!(old.id(), &old_id);
    assert!(new.verify_identity() && old.verify_identity());
    let a = fc::view(&old); let b = fc::view(&new);
    assert_eq!(a.key(), b.key()); assert_eq!(a.key().vintage, FilingVintage::OriginallyFiled);
    assert_eq!(a.raw_token(), b.raw_token()); assert_eq!(a.source_sha256(), b.source_sha256());
    assert_eq!(b.supersedes_extraction(), Some(&old_id));
    assert_eq!(fc::amount(&a), 10); assert_eq!(fc::amount(&b), 8_081);
}

#[test]
fn reextraction_cannot_forge_an_amendment_source_or_withdrawal() {
    let (spec, act) = original(); let prior = fc::build(spec.clone(), &act);
    for which in 0..7 {
        let mut changed = spec.clone(); changed.extraction = fc::parser("v2");
        match which {
            0 => changed.key.vintage = FilingVintage::Resubmitted(1),
            1 => changed.raw_token = "11".into(),
            2 => changed.source_sha256 = SourceSha256::parse_hex(&"ab".repeat(32)).unwrap(),
            3 => changed.publication_time = AvailabilityTime::at(time(12)),
            4 => changed.key.cell = fc::cell("521", "synthetic-receipts"),
            5 => changed.extraction = fc::parser("v1"),
            _ => changed.value = FilingValue::withdrawn(scope("issuer-withdrawal")),
        }
        assert_eq!(FilingFact::reextract(&prior, changed, &act, &fc::restrictions(), &Label::public())
            .unwrap_err().refusal_code(), Some(108));
    }
    let mut changed = spec; changed.extraction = fc::parser("v2");
    let (_, another_act) = fc::fixture(10, FilingVintage::OriginallyFiled, 21);
    assert_eq!(FilingFact::reextract(&prior, changed, &another_act, &fc::restrictions(), &Label::public())
        .unwrap_err().refusal_code(), Some(108));
}

#[test]
fn nil_and_explicit_withdrawal_never_become_zero() {
    let (mut spec, act) = original(); spec.value = FilingValue::nil(scope("source-nil")); spec.raw_token.clear();
    let nil = fc::build(spec.clone(), &act);
    assert!(matches!(fc::view(&nil).value(), FilingValueView::Nil { reason } if reason == &scope("source-nil")));
    spec.value = FilingValue::quantity(&energy(0)).unwrap();
    assert!(FilingFact::from_admitted_act(spec.clone(), &act, &fc::restrictions(), &Label::public()).is_err());
    spec.raw_token = "0".into(); let zero = fc::build(spec.clone(), &act);
    spec.value = FilingValue::withdrawn(scope("explicit-withdrawal")); spec.raw_token = "withdrawn".into();
    let withdrawn = fc::build(spec, &act);
    assert!(matches!(fc::view(&withdrawn).value(), FilingValueView::Withdrawn { .. }));
    assert_eq!(BTreeSet::from([nil.id(), zero.id(), withdrawn.id()]).len(), 3);
}

#[test]
fn act_source_sender_and_prior_restrictions_are_all_monotone() {
    let internal = Label::new([Restriction::Internal]).unwrap();
    let outsider = disclosure(&fc::world(), false); let reviewer = disclosure(&fc::world(), true);
    for origin in 0..3 {
        let (spec, public_act) = original(); let mut source = fc::restrictions(); let mut sender = Label::public();
        let mut act_spec = fc::act_spec(11);
        match origin {
            0 => act_spec.confidentiality = internal.clone(),
            1 => source.label = internal.clone(),
            _ => sender = internal.clone(),
        }
        let act = if origin == 0 { LegalFact::from_admitted_act(act_spec, &Label::public()).unwrap() } else { public_act };
        let old = FilingFact::from_admitted_act(spec.clone(), &act, &source, &sender).unwrap();
        let mut corrected = spec; corrected.extraction = fc::parser("v2");
        let new = FilingFact::reextract(&old, corrected, &act, &fc::restrictions(), &Label::public()).unwrap();
        assert_eq!(old.project(&outsider.context()).unwrap(), Projected::NotFound);
        assert_eq!(new.project(&outsider.context()).unwrap(), Projected::NotFound);
        assert_eq!(visible(new.project(&reviewer.context()).unwrap()).unwrap().raw_token(), "10");
    }
}

#[test]
fn every_material_source_right_is_rechecked_on_projection() {
    for origin in 0..3 {
        let (mut spec, public_act) = original(); let mut source = fc::restrictions(); let mut act_spec = fc::act_spec(11);
        let rights = RightsManifest::new([SourceRights { source: digest("restricted source"), terms: digest("source terms") }]).unwrap();
        match origin { 0 => act_spec.rights = rights, 1 => source.rights = rights, _ => spec.rights = rights }
        let act = if origin == 0 { LegalFact::from_admitted_act(act_spec, &Label::public()).unwrap() } else { public_act };
        let old = FilingFact::from_admitted_act(spec.clone(), &act, &source, &Label::public()).unwrap();
        let reader = disclosure(&fc::world(), false);
        assert_eq!(refusal(old.project(&reader.context()).unwrap_err()).code.number(), 344);
        spec.extraction = fc::parser("v2"); spec.rights = records_common::rights();
        let corrected = FilingFact::reextract(&old, spec, &act, &fc::restrictions(), &Label::public()).unwrap();
        assert_eq!(refusal(corrected.project(&reader.context()).unwrap_err()).code.number(), 344);
    }
}

#[test]
fn hidden_records_debug_and_public_naming_do_not_disclose_values() {
    let (mut spec, act) = original(); spec.raw_token = "CANARY-private-number".into();
    spec.confidentiality = Label::new([Restriction::Internal]).unwrap();
    spec.existence = Existence::Under(Label::public());
    let hidden = fc::build(spec.clone(), &act);
    assert!(!format!("{hidden:?}").contains("CANARY")); assert!(!format!("{spec:?}").contains("CANARY"));
    assert!(!format!("{:?}", spec.value).contains("10"));
    let reader = disclosure(&fc::world(), false);
    assert_eq!(hidden.project(&reader.context()).unwrap(), Projected::NotFound);
    let foreign = disclosure(&WorldId::parse("shp.other").unwrap(), true);
    assert_eq!(hidden.project(&foreign.context()).unwrap(), Projected::NotFound);
    let fact = fc::make_fact(10, FilingVintage::OriginallyFiled, 11);
    let mut public_reader = disclosure(&fc::world(), false);
    public_reader.usage.venue = DisclosureVenue::Public(scope("publication"));
    assert_eq!(visible(fact.project(&public_reader.context()).unwrap()).unwrap_err().refusal_code(), Some(346));
}

#[test]
fn malformed_keys_and_excessive_source_tokens_are_rejected() {
    let (spec, act) = original();
    for which in 0..6 {
        let mut invalid = spec.clone();
        match which {
            0 => invalid.key.vintage = FilingVintage::Amended(0),
            1 => invalid.key.vintage = FilingVintage::Resubmitted(0),
            2 => invalid.key.cell.respondent = FilingRespondent::Opid(0),
            3 => invalid.key.cell.respondent = FilingRespondent::Cid(scope("not-a-CID")),
            4 => invalid.raw_token = "1".repeat(4097),
            _ => invalid.key.cell.locator = FilingLocator::Xbrl {
                element: name("urn:namespace", "unresolved:prefix"), context: "context".into(), dimensions: BTreeMap::new(),
            },
        }
        assert!(matches!(FilingFact::from_admitted_act(invalid, &act, &fc::restrictions(), &Label::public()), Err(RecordError::Invalid(_))));
    }
}
