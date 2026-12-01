mod common;
mod filing_common;
mod records_common;

use common::{digest, energy, interval, refusal, scope, time};
use filing_common as fc;
use fpline_claim::*;
use fpline_money::{Ccy, Money, MoneyPrecision};
use fpline_units::{BasisId, BasisRow, EnergyKind, ExactQty, Registry, Source, WorldId, hash};
use records_common::{disclosure, visible};
use std::collections::{BTreeMap, BTreeSet};

const DOMAIN: &[u8] = b"fpline.filing-fact/1\0";

fn units() -> Registry {
    Registry::new(vec![energy(0).basis_row().clone()], vec![]).unwrap()
}
fn archive(fact: &FilingFact, internal: bool) -> RecordArchive {
    let reader = disclosure(&fc::world(), internal);
    visible(fact.project_archive(&reader.context()).unwrap()).unwrap()
}
fn restore(
    fact: &FilingFact, act: &LegalFact, previous: Option<&FilingFact>, internal: bool,
) -> FilingFact {
    let saved = archive(fact, internal);
    let restored = FilingFact::restore(fact.id(), fact.world(), saved.body(), &units(), act, previous).unwrap();
    let again = archive(&restored, internal);
    assert_eq!(again.body(), saved.body());
    assert_eq!(again.id(), saved.id());
    assert_eq!(again.digest(), saved.digest());
    assert_eq!(again.kind(), RecordArchiveKind::FilingFact);
    assert_eq!(again.world(), fact.world());
    assert!(restored.verify_identity());
    restored
}
fn id_of(bytes: &[u8]) -> FilingFactId {
    FilingFactId::parse(&format!("ff_{}", hash(bytes))).unwrap()
}
fn malformed(bytes: &[u8], act: &LegalFact) -> Result<FilingFact, RecordError> {
    // Recompute the claimed handle so these tests reach the structural decoder,
    // rather than only testing the outer expected-identity comparison.
    FilingFact::restore(&id_of(bytes), &fc::world(), bytes, &units(), act, None)
}
fn offset(bytes: &[u8], needle: &[u8]) -> usize {
    bytes.windows(needle.len()).position(|window| window == needle).expect("fixture marker")
}
fn name(local_name: &str) -> FilingQName {
    FilingQName { namespace: "urn:codec:axis".into(), local_name: local_name.into() }
}

#[test]
fn exact_quantities_survive_cold_restore_with_their_printed_precision() {
    for (mantissa, scale, token) in [
        (i128::MIN, 0, i128::MIN.to_string()),
        (i128::MAX, 0, i128::MAX.to_string()),
        (-6_978_000, 4, "-697.8000".into()),
        (0, 3, "0.000".into()),
    ] {
        let quantity = ExactQty::<EnergyKind>::new(
            mantissa, scale, scale, scale, BasisId::parse("BTU-IT").unwrap(), &units(),
        ).unwrap();
        let (mut spec, act) = fc::fixture(10, FilingVintage::OriginallyFiled, 11);
        spec.value = FilingValue::quantity(&quantity).unwrap();
        spec.raw_token = token;
        let fact = fc::build(spec, &act);
        let restored = restore(&fact, &act, None, false);
        assert_eq!(fc::view(&restored), fc::view(&fact));
        match fc::view(&restored).value() {
            FilingValueView::Quantity { quantity, .. } => {
                assert_eq!((quantity.mantissa, quantity.scale, quantity.source_scale), (mantissa, scale, scale));
            }
            other => panic!("expected exact quantity: {other:?}"),
        }
    }
}

#[test]
fn money_nil_zero_and_withdrawal_remain_distinct_after_restore() {
    let money = Money::with_precision(Ccy::Cad, -150,
        MoneyPrecision { scale: 3, source_scale: 3, reporting_scale: 3 }).unwrap();
    let cases = [
        (FilingValue::money(money), "-1.500"),
        (FilingValue::nil(scope("source-nil")), ""),
        (FilingValue::quantity(&energy(0)).unwrap(), "0"),
        (FilingValue::withdrawn(scope("explicit-withdrawal")), "withdrawn"),
    ];
    let mut ids = BTreeSet::new();
    for (value, token) in cases {
        let (mut spec, act) = fc::fixture(10, FilingVintage::OriginallyFiled, 11);
        spec.value = value; spec.raw_token = token.into();
        let fact = fc::build(spec, &act);
        let restored = restore(&fact, &act, None, false);
        assert_eq!(fc::view(&restored), fc::view(&fact));
        assert_eq!(fc::view(&restored).raw_token(), token);
        assert!(ids.insert(restored.id().clone()));
    }
    assert_eq!(ids.len(), 4);
}

#[test]
fn xbrl_context_and_full_typed_members_survive_restore() {
    let (mut spec, act) = fc::fixture(10, FilingVintage::Resubmitted(2), 11);
    spec.key.cell.locator = FilingLocator::Xbrl {
        element: FilingQName { namespace: "urn:codec:taxonomy:2025".into(), local_name: "Receipts".into() },
        context: "codec-xbrl-context".into(),
        dimensions: BTreeMap::from([
            (name("A"), FilingDimensionValue::Typed("<station>North &amp; South</station>".into())),
            (name("B"), FilingDimensionValue::Explicit(name("TotalMember"))),
        ]),
    };
    let fact = fc::build(spec, &act);
    let restored = restore(&fact, &act, None, false);
    assert_eq!(fc::view(&restored).key(), fc::view(&fact).key());
    assert_eq!(fc::view(&restored).key().vintage, FilingVintage::Resubmitted(2));
}

#[test]
fn alternate_respondent_form_period_and_column_variants_roundtrip() {
    let forms = [FilingForm::Form2, FilingForm::Form2A, FilingForm::Form3Q,
        FilingForm::Form6, FilingForm::Form6Q, FilingForm::Cer(scope("synthetic-table")),
        FilingForm::Other(scope("synthetic-form"))];
    for (n, form) in forms.into_iter().enumerate() {
        let (mut spec, act) = fc::fixture(10, FilingVintage::Amended(3), 11);
        spec.key.cell.form = form;
        if n % 2 == 0 {
            spec.key.cell.respondent = FilingRespondent::Opid(123);
            spec.key.cell.period = FilingPeriod::Instant(time(100));
            spec.key.cell.locator = FilingLocator::PageLine { page: "700".into(), line: "11".into(), column: None };
        }
        let fact = fc::build(spec, &act);
        assert_eq!(fc::view(&restore(&fact, &act, None, false)), fc::view(&fact));
    }
}

#[test]
fn restored_parser_correction_requires_the_exact_prior_extraction() {
    let (mut spec, act) = fc::fixture(10, FilingVintage::OriginallyFiled, 11);
    spec.raw_token = "PT8081H".into();
    let first = fc::build(spec.clone(), &act);
    spec.value = FilingValue::quantity(&energy(8081)).unwrap();
    spec.extraction = fc::parser("v2");
    let second = FilingFact::reextract(&first, spec, &act, &fc::restrictions(), &Label::public()).unwrap();
    let restored_first = restore(&first, &act, None, false);
    let restored_second = restore(&second, &act, Some(&restored_first), false);
    let view = fc::view(&restored_second);
    assert_eq!(view.key(), fc::view(&first).key());
    assert_eq!(view.supersedes_extraction(), Some(first.id()));
    assert_eq!(view.raw_token(), "PT8081H");
    assert_eq!(fc::amount(&view), 8081);
    let saved = archive(&second, false);
    assert_eq!(FilingFact::restore(second.id(), second.world(), saved.body(), &units(), &act, None)
        .unwrap_err().refusal_code(), Some(108));
    let wrong = fc::make_fact(99, FilingVintage::OriginallyFiled, 11);
    assert_eq!(FilingFact::restore(second.id(), second.world(), saved.body(), &units(), &act, Some(&wrong))
        .unwrap_err().refusal_code(), Some(108));
    let saved = archive(&first, false);
    assert_eq!(FilingFact::restore(first.id(), first.world(), saved.body(), &units(), &act, Some(&restored_first))
        .unwrap_err().refusal_code(), Some(108));
}

#[test]
fn actual_filing_act_world_and_expected_content_handle_are_required() {
    let (spec, act) = fc::fixture(10, FilingVintage::OriginallyFiled, 11);
    let fact = fc::build(spec, &act); let saved = archive(&fact, false);
    let (_, wrong_act) = fc::fixture(10, FilingVintage::OriginallyFiled, 21);
    assert!(FilingFact::restore(fact.id(), fact.world(), saved.body(), &units(), &wrong_act, None).is_err());
    let foreign = WorldId::parse("shp.foreign").unwrap();
    assert_eq!(FilingFact::restore(fact.id(), &foreign, saved.body(), &units(), &act, None)
        .unwrap_err().refusal_code(), Some(305));
    let wrong_id = FilingFactId::parse(&format!("ff_{}", digest("different record"))).unwrap();
    assert!(FilingFact::restore(&wrong_id, fact.world(), saved.body(), &units(), &act, None).is_err());
    let mut flipped = saved.body().to_vec();
    let index = offset(&flipped, b"synthetic-receipts");
    flipped[index] ^= 1;
    assert!(FilingFact::restore(fact.id(), fact.world(), &flipped, &units(), &act, None).is_err());
}

#[test]
fn same_basis_name_with_different_pinned_metadata_is_rejected() {
    let (spec, act) = fc::fixture(10, FilingVintage::OriginallyFiled, 11);
    let fact = fc::build(spec, &act); let saved = archive(&fact, false);
    let empty = Registry::new(vec![], vec![]).unwrap();
    assert!(FilingFact::restore(fact.id(), fact.world(), saved.body(), &empty, &act, None).is_err());
    let quantity = energy(0); let row = quantity.basis_row();
    let changed = BasisRow::new(row.id().clone(), row.unit(), row.definition().clone(),
        Source::new("different basis source", digest("different basis citation")).unwrap()).unwrap();
    let changed = Registry::new(vec![changed], vec![]).unwrap();
    assert!(FilingFact::restore(fact.id(), fact.world(), saved.body(), &changed, &act, None).is_err());
}

#[test]
fn truncated_overlong_trailing_and_future_bodies_never_restore() {
    let (spec, act) = fc::fixture(10, FilingVintage::OriginallyFiled, 11);
    let fact = fc::build(spec, &act); let saved = archive(&fact, false);
    for length in 0..saved.body().len() {
        assert!(malformed(&saved.body()[..length], &act).is_err(), "accepted prefix length {length}");
    }
    let mut future = saved.body().to_vec(); future[DOMAIN.len() - 2] = b'2';
    assert!(malformed(&future, &act).is_err());
    let mut trailing = saved.body().to_vec(); trailing.push(0);
    assert!(malformed(&trailing, &act).is_err());
    let overlong = vec![0; MAX_RECORD_BYTES + 1];
    assert!(malformed(&overlong, &act).is_err());
    let mut huge_string = saved.body().to_vec();
    huge_string[DOMAIN.len() + 1..DOMAIN.len() + 5].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(malformed(&huge_string, &act).is_err());
    let mut bad_tag = saved.body().to_vec(); bad_tag[DOMAIN.len()] = 255;
    assert!(malformed(&bad_tag, &act).is_err());
}

#[test]
fn invalid_raw_utf8_zero_source_and_forged_derived_scope_are_rejected() {
    let (mut spec, act) = fc::fixture(10, FilingVintage::OriginallyFiled, 11);
    spec.raw_token = "codec-unique-raw-token".into();
    let fact = fc::build(spec, &act); let saved = archive(&fact, false);
    let mut utf8 = saved.body().to_vec();
    let index = offset(&utf8, b"codec-unique-raw-token"); utf8[index] = 255;
    assert!(malformed(&utf8, &act).is_err());
    let mut source = saved.body().to_vec();
    let index = offset(&source, fc::source().as_bytes());
    source[index..index + 32].fill(0);
    assert!(malformed(&source, &act).is_err());
    let mut scope = saved.body().to_vec();
    let view = fc::view(&fact);
    let index = offset(&scope, view.reporting_scope().as_str().as_bytes());
    let last = index + view.reporting_scope().as_str().len() - 1;
    scope[last] = if scope[last] == b'0' { b'1' } else { b'0' };
    assert!(malformed(&scope, &act).is_err());
}

#[test]
fn duplicate_unordered_and_excessive_dimensions_are_rejected() {
    let (mut spec, act) = fc::fixture(10, FilingVintage::OriginallyFiled, 11);
    spec.key.cell.locator = FilingLocator::Xbrl {
        element: name("Fact"), context: "codec-dimension-count".into(),
        dimensions: BTreeMap::from([
            (name("A"), FilingDimensionValue::Typed("first".into())),
            (name("B"), FilingDimensionValue::Typed("second".into())),
        ]),
    };
    let fact = fc::build(spec, &act); let saved = archive(&fact, false);
    let marker_a = b"urn:codec:axis\x01\x00\x00\x00A";
    let marker_b = b"urn:codec:axis\x01\x00\x00\x00B";
    let a = offset(saved.body(), marker_a) + marker_a.len() - 1;
    let b = offset(saved.body(), marker_b) + marker_b.len() - 1;
    let mut duplicate = saved.body().to_vec(); duplicate[a] = b'B';
    assert!(malformed(&duplicate, &act).is_err());
    let mut unordered = saved.body().to_vec(); unordered[a] = b'B'; unordered[b] = b'A';
    assert!(malformed(&unordered, &act).is_err());
    let mut excessive = saved.body().to_vec();
    let count = offset(&excessive, b"codec-dimension-count") + b"codec-dimension-count".len();
    excessive[count..count + 4].copy_from_slice(&257_u32.to_le_bytes());
    assert!(malformed(&excessive, &act).is_err());
}

#[test]
fn act_source_sender_and_requested_existence_are_replayed_without_losing_taint() {
    let internal = Label::new([Restriction::Internal]).unwrap();
    let outsider = disclosure(&fc::world(), false); let reviewer = disclosure(&fc::world(), true);
    for origin in 0..3 {
        let (mut spec, public_act) = fc::fixture(10, FilingVintage::OriginallyFiled, 11);
        spec.existence = Existence::Under(Label::public());
        let mut act_spec = fc::act_spec(11);
        let mut source = fc::restrictions(); let mut sender = Label::public();
        match origin {
            0 => act_spec.confidentiality = internal.clone(),
            1 => source.label = internal.clone(),
            _ => sender = internal.clone(),
        }
        let act = if origin == 0 {
            LegalFact::from_admitted_act(act_spec, &Label::public()).unwrap()
        } else { public_act };
        let fact = FilingFact::from_admitted_act(spec, &act, &source, &sender).unwrap();
        let restored = restore(&fact, &act, None, true);
        assert_eq!(restored.project(&outsider.context()).unwrap(), Projected::NotFound);
        assert!(matches!(restored.project_archive(&outsider.context()).unwrap(), Projected::NotFound));
        assert_eq!(visible(restored.project(&reviewer.context()).unwrap()).unwrap(),
            visible(fact.project(&reviewer.context()).unwrap()).unwrap());
    }
}

#[test]
fn restored_reextraction_keeps_restrictions_inherited_only_from_its_predecessor() {
    let (mut spec, act) = fc::fixture(10, FilingVintage::OriginallyFiled, 11);
    spec.confidentiality = Label::new([Restriction::Internal]).unwrap();
    let first = fc::build(spec.clone(), &act);
    spec.confidentiality = Label::public(); spec.extraction = fc::parser("v2");
    let second = FilingFact::reextract(&first, spec, &act, &fc::restrictions(), &Label::public()).unwrap();
    let restored_first = restore(&first, &act, None, true);
    let restored_second = restore(&second, &act, Some(&restored_first), true);
    let outsider = disclosure(&fc::world(), false);
    assert_eq!(restored_second.project(&outsider.context()).unwrap(), Projected::NotFound);
}

#[test]
fn restoring_source_rights_still_requires_current_grants() {
    for origin in 0..3 {
        let (mut spec, public_act) = fc::fixture(10, FilingVintage::OriginallyFiled, 11);
        let source_right = SourceRights { source: digest("licensed filing source"), terms: digest("filing terms") };
        let rights = RightsManifest::new([source_right]).unwrap();
        let mut source = fc::restrictions(); let mut act_spec = fc::act_spec(11);
        match origin {
            0 => act_spec.rights = rights,
            1 => source.rights = rights,
            _ => spec.rights = rights,
        }
        let act = if origin == 0 {
            LegalFact::from_admitted_act(act_spec, &Label::public()).unwrap()
        } else { public_act };
        let fact = FilingFact::from_admitted_act(spec, &act, &source, &Label::public()).unwrap();
        let mut allowed = disclosure(&fc::world(), false);
        allowed.policy = DisclosurePolicy::new(7, vec![(fc::world(), Label::public())], vec![], vec![RightsGrant {
            id: scope("archive-grant"), source: source_right, world: fc::world(),
            recipients: BTreeSet::from([allowed.viewer.recipient().clone()]),
            purposes: BTreeSet::from([allowed.viewer.purpose().clone()]),
            venues: BTreeSet::from([allowed.usage.venue.clone()]),
            forms: BTreeSet::from([DisclosureForm::TypedValue, DisclosureForm::Artifact]),
            fields: BTreeSet::new(), byte_objects: BTreeSet::from([fact.digest()]),
            reconstruction_inputs: BTreeSet::new(), required_conditions: BTreeSet::new(),
            validity: interval(0, 2000),
        }]).unwrap();
        allowed.usage.sources.insert(source_right, SourceUse::default());
        let saved = visible(fact.project_archive(&allowed.context()).unwrap()).unwrap();
        let restored = FilingFact::restore(fact.id(), fact.world(), saved.body(), &units(), &act, None).unwrap();
        assert_eq!(visible(restored.project(&allowed.context()).unwrap()).unwrap(),
            visible(fact.project(&allowed.context()).unwrap()).unwrap());
        let revoked = disclosure(&fc::world(), false);
        assert_eq!(refusal(restored.project(&revoked.context()).unwrap_err()).code.number(), 344);
        assert_eq!(refusal(restored.project_archive(&revoked.context()).unwrap_err()).code.number(), 344);
    }
}
