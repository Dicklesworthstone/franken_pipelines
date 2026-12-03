//! Synthetic source-owner handoffs exercise accuracy and durable record bytes.
//! These are not independent public-filing oracles or extractor qualification.
mod common;
mod filing_common;
mod records_common;

use common::{energy, scope};
use filing_common as fc;
use fpline_claim::*;
use fpline_money::{Ccy, Money, MoneyPrecision};
use fpline_units::{BasisId, EnergyKind, ExactQty, Registry, hash};
use records_common::{disclosure, visible};
use std::collections::BTreeSet;

const V1: &[u8] = b"fpline.filing-fact/1\0";
const V2: &[u8] = b"fpline.filing-fact/2\0";

fn units() -> Registry {
    Registry::new(vec![energy(0).basis_row().clone()], vec![]).unwrap()
}
fn decimals(raw: &str) -> FilingAccuracy {
    FilingAccuracy::from_xbrl(Some(raw), None).unwrap()
}
fn precision(raw: &str) -> FilingAccuracy {
    FilingAccuracy::from_xbrl(None, Some(raw)).unwrap()
}
fn quantity(mantissa: i128, scale: u8) -> FilingValue {
    let amount = ExactQty::<EnergyKind>::new(mantissa, scale, scale, scale,
        BasisId::parse("BTU-IT").unwrap(), &units()).unwrap();
    FilingValue::quantity(&amount).unwrap()
}
fn money(currency: Ccy, minor: i128) -> Money {
    Money::with_precision(currency, minor,
        MoneyPrecision { scale: 4, source_scale: 4, reporting_scale: 4 }).unwrap()
}
fn make(value: FilingValue, raw: &str) -> (FilingFact, LegalFact) {
    let (mut spec, act) = fc::fixture(0, FilingVintage::OriginallyFiled, 11);
    spec.value = value;
    spec.raw_token = raw.into();
    (fc::build(spec, &act), act)
}
fn archive(fact: &FilingFact) -> RecordArchive {
    let reader = disclosure(fact.world(), false);
    visible(fact.project_archive(&reader.context()).unwrap()).unwrap()
}
fn restore(fact: &FilingFact, act: &LegalFact, previous: Option<&FilingFact>) -> FilingFact {
    let saved = archive(fact);
    let restored = FilingFact::restore(fact.id(), fact.world(), saved.body(), &units(), act, previous).unwrap();
    assert!(restored.verify_identity());
    assert_eq!(restored.id(), fact.id());
    assert_eq!(restored.digest(), fact.digest());
    assert_eq!(fc::view(&restored), fc::view(fact));
    assert_eq!(archive(&restored).body(), saved.body());
    assert_eq!(saved.kind(), RecordArchiveKind::FilingFact);
    restored
}
fn malformed(bytes: &[u8], act: &LegalFact) -> Result<FilingFact, RecordError> {
    // Rehash mutations so a refusal exercises the decoder and canonical checks,
    // rather than only the separately trusted expected-content handle.
    let id = FilingFactId::parse(&format!("ff_{}", hash(bytes))).unwrap();
    FilingFact::restore(&id, &fc::world(), bytes, &units(), act, None)
}
fn value_start(body: &[u8]) -> usize {
    let mut marker = 9u32.to_le_bytes().to_vec();
    marker.extend_from_slice(b"filing-11");
    let hits = body.windows(marker.len()).enumerate()
        .filter_map(|(i, bytes)| (bytes == marker.as_slice()).then_some(i)).collect::<Vec<_>>();
    assert_eq!(hits.len(), 1);
    hits[0] + marker.len()
}

#[test]
fn declaration_and_untrimmed_attribute_spelling_are_separate_evidence() {
    for (raw, expected) in [
        ("-6", FilingAccuracyDeclaration::Decimals(-6)),
        ("-2147483648", FilingAccuracyDeclaration::Decimals(i32::MIN)),
        ("2147483647", FilingAccuracyDeclaration::Decimals(i32::MAX)),
        (" \t+000004\r\n", FilingAccuracyDeclaration::Decimals(4)),
        ("-0", FilingAccuracyDeclaration::Decimals(0)),
        (" INF ", FilingAccuracyDeclaration::InfiniteDecimals),
    ] {
        let accuracy = decimals(raw);
        assert_eq!(accuracy.declaration(), expected);
        assert_eq!(accuracy.attribute(), "decimals");
        assert_eq!(accuracy.raw(), raw);
    }
    for (raw, expected) in [
        (" +0007 ", FilingAccuracyDeclaration::Precision(7)),
        ("4294967295", FilingAccuracyDeclaration::Precision(u32::MAX)),
        ("-0000", FilingAccuracyDeclaration::Precision(0)),
        ("\tINF\n", FilingAccuracyDeclaration::InfinitePrecision),
    ] {
        let accuracy = precision(raw);
        assert_eq!(accuracy.declaration(), expected);
        assert_eq!(accuracy.attribute(), "precision");
        assert_eq!(accuracy.raw(), raw);
    }
}

#[test]
fn signed_decimal_places_never_become_unsigned_encoding_scales() {
    for value in [i32::MIN, -1000, -6, -1, 0, 38, 1000, i32::MAX] {
        let accuracy = decimals(&value.to_string());
        for (mantissa, scale) in [(0, 0), (-1234500, 4), (i128::MIN, 38)] {
            assert_eq!(accuracy.decimal_places(mantissa, scale).unwrap(),
                FilingDecimalPlaces::Finite(i64::from(value)));
        }
    }
}

#[test]
fn significant_digits_use_exact_magnitude_including_i128_minimum() {
    // XBRL 2.1 section 4.6.6: inferred decimals = precision - floor(log10(|v|)) - 1.
    // https://www.xbrl.org/Specification/XBRL-2.1/REC-2003-12-31/XBRL-2.1-REC-2003-12-31%2Bcorrected-errata-2013-02-20.html
    for (raw, mantissa, scale, expected) in [
        ("5", 1234500, 4, 2),
        ("5", -12345, 2, 2),
        ("5", 1, 38, 42),
        ("5", -1000, 0, 1),
        ("5", i128::MIN, 0, -34),
        ("5", i128::MAX, 38, 4),
        ("38", i128::MIN, 0, -1),
        ("4294967295", 1, 38, 4294967332),
    ] {
        assert_eq!(precision(raw).decimal_places(mantissa, scale).unwrap(),
            FilingDecimalPlaces::Finite(expected), "precision={raw}, value={mantissa}e-{scale}");
    }
    // Trailing zeroes in the encoding do not add significant source accuracy.
    for (mantissa, scale) in [(123, 0), (1230, 1), (1230000, 4)] {
        assert_eq!(precision("2").decimal_places(mantissa, scale).unwrap(),
            FilingDecimalPlaces::Finite(-1));
    }
}

#[test]
fn unknown_and_infinite_accuracy_remain_distinct_at_numeric_zero() {
    for scale in [0, 4, 38] {
        assert_eq!(precision("0").decimal_places(0, scale).unwrap(), FilingDecimalPlaces::Unknown);
        assert_eq!(precision("-0000").decimal_places(-1, scale).unwrap(), FilingDecimalPlaces::Unknown);
        assert_eq!(precision("1").decimal_places(0, scale).unwrap(), FilingDecimalPlaces::Infinite);
        assert_eq!(decimals("0").decimal_places(0, scale).unwrap(), FilingDecimalPlaces::Finite(0));
        for accuracy in [decimals("INF"), precision("INF")] {
            assert_eq!(accuracy.decimal_places(0, scale).unwrap(), FilingDecimalPlaces::Infinite);
            assert_eq!(accuracy.decimal_places(i128::MIN, scale).unwrap(), FilingDecimalPlaces::Infinite);
        }
    }
    for accuracy in [decimals("0"), decimals("INF"), precision("0"), precision("1")] {
        assert!(accuracy.decimal_places(0, 39).is_err());
    }
}

#[test]
fn missing_ambiguous_invalid_and_overbound_declarations_refuse() {
    assert!(FilingAccuracy::from_xbrl(None, None).is_err());
    assert!(FilingAccuracy::from_xbrl(Some("2"), Some("2")).is_err());
    assert!(FilingAccuracy::from_xbrl(Some("INF"), Some("INF")).is_err());
    for raw in ["", " \t\r\n", "+", "-", "1.0", "1e2", "1 2", "++2", "--2",
        "inf", "+INF", "-INF", "NaN", "\u{a0}2", "\u{ff12}", "2\0"] {
        assert!(FilingAccuracy::from_xbrl(Some(raw), None).is_err(), "decimals={raw:?}");
        assert!(FilingAccuracy::from_xbrl(None, Some(raw)).is_err(), "precision={raw:?}");
    }
    for raw in ["-2147483649", "2147483648"] {
        assert!(FilingAccuracy::from_xbrl(Some(raw), None).is_err());
    }
    for raw in ["-1", "-0001", "4294967296"] {
        assert!(FilingAccuracy::from_xbrl(None, Some(raw)).is_err());
    }
    let bounded = format!("{}-6", " ".repeat(MAX_FILING_ACCURACY_BYTES - 2));
    assert_eq!(decimals(&bounded).raw().len(), MAX_FILING_ACCURACY_BYTES);
    assert!(FilingAccuracy::from_xbrl(Some(&format!(" {bounded}")), None).is_err());
}

#[test]
fn accuracy_binding_requires_one_unbound_numerical_value() {
    let date = FilingValue::date_support(FilingDateSupport::Single("2024-02-29".parse().unwrap())).unwrap();
    for value in [FilingValue::nil(scope("nil")), FilingValue::withdrawn(scope("withdrawn")), date] {
        assert!(value.with_xbrl_accuracy(decimals("2")).is_err());
    }
    for value in [quantity(1, 0), FilingValue::money(Money::new(Ccy::Usd, 100))] {
        let bound = value.with_xbrl_accuracy(decimals("2")).unwrap();
        assert!(bound.with_xbrl_accuracy(precision("3")).is_err());
    }
}

#[test]
fn exact_quantities_keep_source_accuracy_and_tokens_through_v2_archive() {
    for (mantissa, scale, raw) in [
        (i128::MIN, 0, i128::MIN.to_string()),
        (i128::MAX, 0, i128::MAX.to_string()),
        (-1234500, 4, " -00123.4500 ".into()),
        (0, 4, "-0.0000".into()),
    ] {
        for accuracy in [decimals("-6"), decimals("2147483647"), precision(" +0005 "), precision("0"), precision("INF")] {
            let value = quantity(mantissa, scale).with_xbrl_accuracy(accuracy.clone()).unwrap();
            let (fact, act) = make(value, &raw);
            let saved = archive(&fact);
            assert!(saved.body().starts_with(V2));
            assert_eq!(saved.body()[value_start(saved.body())], 5);
            let restored = restore(&fact, &act, None);
            let view = fc::view(&restored);
            assert_eq!(view.raw_token(), raw);
            assert_eq!(view.source_sha256(), fc::source());
            assert_eq!(view.value().xbrl_accuracy(), Some(&accuracy));
            assert_eq!(view.value().xbrl_decimal_places().unwrap(),
                Some(accuracy.decimal_places(mantissa, scale).unwrap()));
            match view.value() {
                FilingValueView::ReportedQuantity { quantity, basis, unit, .. } => {
                    assert_eq!(*quantity, FilingDecimal { mantissa, scale, source_scale: scale });
                    assert_eq!(basis, energy(0).basis_row());
                    assert_eq!(unit, basis.unit().symbol());
                }
                other => panic!("expected source-accurate quantity: {other:?}"),
            }
        }
    }
}

#[test]
fn money_inference_uses_major_units_and_keeps_lexical_scale_four() {
    for currency in [Ccy::Usd, Ccy::Cad] {
        for accuracy in [decimals("-3"), precision(" +0005 "), decimals("INF"), precision("0")] {
            let value = FilingValue::money(money(currency, -12345)).with_xbrl_accuracy(accuracy.clone()).unwrap();
            let (fact, act) = make(value, "-00123.4500");
            let saved = archive(&fact);
            assert!(saved.body().starts_with(V2));
            assert_eq!(saved.body()[value_start(saved.body())], 6);
            let restored = restore(&fact, &act, None);
            let view = fc::view(&restored);
            assert_eq!(view.raw_token(), "-00123.4500");
            assert_eq!(view.value().xbrl_accuracy(), Some(&accuracy));
            assert_eq!(view.value().xbrl_decimal_places().unwrap(),
                Some(accuracy.decimal_places(-12345, 2).unwrap()));
            if accuracy.declaration() == FilingAccuracyDeclaration::Precision(5) {
                assert_eq!(view.value().xbrl_decimal_places().unwrap(), Some(FilingDecimalPlaces::Finite(2)));
            }
            match view.value() {
                FilingValueView::ReportedMoney { amount, .. } => assert_eq!(*amount,
                    FilingMoney { currency, minor: -12345, scale: 4, source_scale: 4 }),
                other => panic!("expected source-accurate money: {other:?}"),
            }
        }
    }
}

#[test]
fn exact_money_retains_currency_source_encoding_and_accuracy_after_restore() {
    for (currency, minor, scale, source_scale, raw) in [
        (Ccy::Usd, 12345, 4, 6, "123.450000"),
        (Ccy::Cad, -10050, 3, 3, "-100.500"),
        (Ccy::Usd, 0, 0, 2, "0.00"),
    ] {
        let original = Money::with_precision(currency, minor,
            MoneyPrecision { scale, source_scale, reporting_scale: 1 }).unwrap();
        let plain_view = FilingValueView::Money(original);
        let (projected, accuracy) = plain_view.exact_money().unwrap();
        assert_eq!((projected, accuracy), (original, None));
        assert_eq!(projected.to_parts(), original.to_parts());
        assert_eq!(projected.precision(), original.precision());
        for accuracy in [decimals("-3"), precision(" +0005 "), decimals("INF"), precision("INF")] {
            let value = FilingValue::money(original).with_xbrl_accuracy(accuracy.clone()).unwrap();
            let (fact, act) = make(value, raw);
            let restored = restore(&fact, &act, None);
            let view = fc::view(&restored);
            let (amount, retained_accuracy) = view.value().exact_money().unwrap();
            let expected = Money::with_precision(currency, minor,
                MoneyPrecision { scale, source_scale, reporting_scale: source_scale }).unwrap();
            assert_eq!(amount, expected);
            assert_eq!(amount.encode().unwrap(), expected.encode().unwrap());
            assert_eq!(retained_accuracy, Some(&accuracy));
            assert!(std::ptr::eq(retained_accuracy.unwrap(), view.value().xbrl_accuracy().unwrap()));
        }
    }
}

#[test]
fn exact_money_refuses_unknown_precision_even_for_a_filed_zero() {
    for minor in [0, 12345] {
        for raw in ["0", "-000", " +0000 "] {
            let value = FilingValue::money(money(Ccy::Usd, minor))
                .with_xbrl_accuracy(precision(raw)).unwrap();
            let (fact, act) = make(value, if minor == 0 { "0.0000" } else { "123.4500" });
            let restored = restore(&fact, &act, None);
            let view = fc::view(&restored);
            assert_eq!(view.value().xbrl_decimal_places().unwrap(), Some(FilingDecimalPlaces::Unknown));
            assert_eq!(view.value().xbrl_accuracy().unwrap().raw(), raw);
            assert_eq!(view.value().exact_money().unwrap_err().refusal_code(), Some(202));
        }
    }
}

#[test]
fn exact_money_rechecks_public_reported_fields_and_never_zero_fills_other_states() {
    for (minor, scale, source_scale) in [
        (100, 39, 2),
        (100, 2, 39),
        (101, 1, 2), // One decimal place cannot exactly encode these cents.
        (i128::MAX, 3, 3), // Retaining this wire scale would overflow.
    ] {
        let view = FilingValueView::ReportedMoney {
            amount: FilingMoney { currency: Ccy::Usd, minor, scale, source_scale },
            accuracy: decimals("-6"),
        };
        assert!(matches!(view.exact_money(), Err(RecordError::Invalid(_))));
    }
    for (value, raw) in [
        (quantity(1, 0), "1"),
        (quantity(1, 0).with_xbrl_accuracy(decimals("-6")).unwrap(), "1"),
        (FilingValue::nil(scope("source-nil")), ""),
        (FilingValue::withdrawn(scope("source-withdrawal")), "withdrawn"),
        (FilingValue::date_support(FilingDateSupport::Single("2024-02-29".parse().unwrap())).unwrap(), "2024-02-29"),
    ] {
        let (fact, _) = make(value, raw);
        assert!(matches!(fc::view(&fact).value().exact_money(), Err(RecordError::Invalid(_))));
    }
}

#[test]
fn attribute_choice_and_spelling_participate_in_record_identity() {
    let mut ids = BTreeSet::new();
    for accuracy in [decimals("2"), decimals("+02"), decimals(" 2 "),
        precision("2"), decimals("INF"), precision("INF")] {
        let value = quantity(123, 0).with_xbrl_accuracy(accuracy.clone()).unwrap();
        let (first, _) = make(value.clone(), "123");
        let (again, _) = make(value, "123");
        assert_eq!(first.id(), again.id());
        assert!(ids.insert(first.id().clone()));
        assert_eq!(fc::view(&first).value().xbrl_accuracy(), Some(&accuracy));
    }
    assert_eq!(ids.len(), 6);
}

#[test]
fn v2_adds_explicit_accuracy_without_reinterpreting_legacy_v1_bytes() {
    let amount = money(Ccy::Usd, -12345);
    let legacy = FilingValue::money(amount);
    let (old, old_act) = make(legacy.clone(), "-00123.4500");
    let (new, new_act) = make(legacy.with_xbrl_accuracy(decimals("-000003")).unwrap(), "-00123.4500");
    let saved_old = archive(&old);
    let saved_new = archive(&new);
    assert!(saved_old.body().starts_with(V1));
    assert!(saved_new.body().starts_with(V2));
    let at = value_start(saved_new.body());
    let encoded = amount.encode().unwrap();
    let mut expected_value = vec![6];
    expected_value.extend_from_slice(&(encoded.len() as u32).to_le_bytes());
    expected_value.extend_from_slice(&encoded);
    expected_value.extend_from_slice(&[0, 7, 0, 0, 0]);
    expected_value.extend_from_slice(b"-000003");
    assert_eq!(&saved_new.body()[at..at + expected_value.len()], expected_value.as_slice());
    let accuracy_at = at + 1 + 4 + encoded.len();
    let mut expected_old = saved_new.body().to_vec();
    expected_old[..V1.len()].copy_from_slice(V1);
    expected_old[at] = 1;
    drop(expected_old.drain(accuracy_at..accuracy_at + 12));
    assert_eq!(saved_old.body(), expected_old.as_slice());
    assert_ne!(old.id(), new.id());
    let restored_old = restore(&old, &old_act, None);
    restore(&new, &new_act, None);
    let view = fc::view(&restored_old);
    assert_eq!(view.value(), &FilingValueView::Money(amount));
    let FilingValueView::Money(projected) = view.value() else { panic!("expected legacy money") };
    assert_eq!(projected.to_parts(), amount.to_parts());
    assert_eq!(view.value().xbrl_accuracy(), None);
    assert_eq!(view.value().xbrl_decimal_places().unwrap(), None);
    for (value, raw, tag) in [
        (quantity(1, 0), "1", 0),
        (FilingValue::nil(scope("source-nil")), "", 2),
        (FilingValue::withdrawn(scope("source-withdrawal")), "withdrawn", 3),
        (FilingValue::date_support(FilingDateSupport::Single("2024-02-29".parse().unwrap())).unwrap(), "2024-02-29", 4),
    ] {
        let (fact, act) = make(value, raw);
        let saved = archive(&fact);
        assert!(saved.body().starts_with(V1));
        assert_eq!(saved.body()[value_start(saved.body())], tag);
        assert_eq!(fc::view(&restore(&fact, &act, None)).value().xbrl_accuracy(), None);
    }
}

#[test]
fn v2_refuses_bad_attributes_noncanonical_money_and_version_confusion() {
    let value = FilingValue::money(money(Ccy::Usd, -12345)).with_xbrl_accuracy(decimals("-000003")).unwrap();
    let (fact, act) = make(value, "-00123.4500");
    let saved = archive(&fact);
    let at = value_start(saved.body());
    let encoded_length = u32::from_le_bytes(saved.body()[at + 1..at + 5].try_into().unwrap()) as usize;
    let accuracy_at = at + 5 + encoded_length;
    assert_eq!(&saved.body()[accuracy_at..accuracy_at + 5], &[0, 7, 0, 0, 0]);
    for tag in [1, 2, 255] {
        // Tag 1 would reinterpret the negative decimals as invalid precision.
        let mut bytes = saved.body().to_vec(); bytes[accuracy_at] = tag;
        assert!(malformed(&bytes, &act).is_err());
    }
    for version in *b"13" {
        let mut bytes = saved.body().to_vec(); bytes[V2.len() - 2] = version;
        assert!(malformed(&bytes, &act).is_err());
    }
    let (old, old_act) = make(FilingValue::money(money(Ccy::Usd, -12345)), "-00123.4500");
    let mut upgraded_header = archive(&old).body().to_vec();
    upgraded_header[..V2.len()].copy_from_slice(V2);
    assert!(malformed(&upgraded_header, &old_act).is_err());
    let mut invalid_integer = saved.body().to_vec(); invalid_integer[accuracy_at + 5] = b'x';
    assert!(malformed(&invalid_integer, &act).is_err());
    let mut invalid_utf8 = saved.body().to_vec(); invalid_utf8[accuracy_at + 5] = 255;
    assert!(malformed(&invalid_utf8, &act).is_err());
    let mut count_bomb = saved.body().to_vec();
    count_bomb[accuracy_at + 1..accuracy_at + 5].copy_from_slice(&u32::MAX.to_le_bytes());
    assert!(malformed(&count_bomb, &act).is_err());
    let oversized = "0".repeat(MAX_FILING_ACCURACY_BYTES + 1);
    let mut oversized_field = (oversized.len() as u32).to_le_bytes().to_vec();
    oversized_field.extend_from_slice(oversized.as_bytes());
    let mut overbound = saved.body().to_vec();
    drop(overbound.splice(accuracy_at + 1..accuracy_at + 12, oversized_field));
    assert!(malformed(&overbound, &act).is_err());
    let alternate = Money::with_precision(Ccy::Usd, -12345,
        MoneyPrecision { scale: 4, source_scale: 4, reporting_scale: 3 }).unwrap().encode().unwrap();
    assert_eq!(alternate.len(), encoded_length);
    let mut noncanonical = saved.body().to_vec();
    noncanonical[at + 5..accuracy_at].copy_from_slice(&alternate);
    assert!(malformed(&noncanonical, &act).is_err());
    for end in 0..saved.body().len() {
        assert!(malformed(&saved.body()[..end], &act).is_err(), "accepted v2 prefix {end}");
    }
    let mut trailing = saved.body().to_vec(); trailing.push(0);
    assert!(malformed(&trailing, &act).is_err());
}

#[test]
fn accuracy_reextraction_preserves_the_original_vintage_source_and_ancestor() {
    let (mut spec, act) = fc::fixture(0, FilingVintage::OriginallyFiled, 11);
    spec.value = quantity(-1234500, 4);
    spec.raw_token = "-00123.4500".into();
    let old = fc::build(spec.clone(), &act);
    let original_bytes = archive(&old).body().to_vec();
    let mut corrected = spec.clone();
    corrected.extraction = fc::parser("v2");
    corrected.value = corrected.value.with_xbrl_accuracy(decimals("-3")).unwrap();
    let new = FilingFact::reextract(&old, corrected.clone(), &act, &fc::restrictions(), &Label::public()).unwrap();
    assert!(original_bytes.starts_with(V1));
    assert!(archive(&new).body().starts_with(V2));
    assert_ne!(old.id(), new.id());
    assert_eq!(archive(&old).body(), original_bytes.as_slice());
    let restored_old = restore(&old, &act, None);
    let restored_new = restore(&new, &act, Some(&restored_old));
    let before = fc::view(&restored_old);
    let after = fc::view(&restored_new);
    assert_eq!(after.key(), before.key());
    assert_eq!(after.key().vintage, FilingVintage::OriginallyFiled);
    assert_eq!(after.raw_token(), before.raw_token());
    assert_eq!(after.source_sha256(), before.source_sha256());
    assert_eq!(after.publication_time(), before.publication_time());
    assert_eq!(after.filing_act(), before.filing_act());
    assert_eq!(after.reporting_scope(), before.reporting_scope());
    assert_eq!(after.supersedes_extraction(), Some(old.id()));
    assert_eq!(before.value().xbrl_accuracy(), None);
    assert_eq!(after.value().xbrl_accuracy(), Some(&decimals("-3")));
    let saved = archive(&new);
    assert_eq!(FilingFact::restore(new.id(), new.world(), saved.body(), &units(), &act, None)
        .unwrap_err().refusal_code(), Some(108));
    let wrong = fc::make_fact(1, FilingVintage::OriginallyFiled, 11);
    assert_eq!(FilingFact::restore(new.id(), new.world(), saved.body(), &units(), &act, Some(&wrong))
        .unwrap_err().refusal_code(), Some(108));
    let mut changed_source = corrected.clone(); changed_source.raw_token = "-123.45".into();
    assert_eq!(FilingFact::reextract(&old, changed_source, &act, &fc::restrictions(), &Label::public())
        .unwrap_err().refusal_code(), Some(108));
    corrected.extraction = spec.extraction;
    assert_eq!(FilingFact::reextract(&old, corrected, &act, &fc::restrictions(), &Label::public())
        .unwrap_err().refusal_code(), Some(108));
}

#[test]
fn decoded_filed_text_round_trips_without_normalizing_its_source() {
    let (fact, act) = make(FilingValue::text("  Pétrole & gaz\n").unwrap(), "  Pétrole &amp; gaz\n");
    let body = archive(&fact);
    assert!(body.body().starts_with(b"fpline.filing-fact/3\0"));
    let shown = fc::view(&restore(&fact, &act, None));
    assert_eq!(shown.value(), &FilingValueView::Text("  Pétrole & gaz\n".into()));
    assert_eq!(shown.raw_token(), "  Pétrole &amp; gaz\n");
    assert!(shown.value().exact_money().is_err());
    assert!(FilingValue::text("123").unwrap().with_xbrl_accuracy(decimals("0")).is_err());
    assert!(FilingValue::text(" \n\t").is_err());
    assert!(FilingValue::text("").is_err());
    assert!(FilingValue::text(&"é".repeat(2049)).is_err());
    for prefix in [V1, V2] {
        let mut forged = body.body().to_vec();
        forged[..prefix.len()].copy_from_slice(prefix);
        assert!(malformed(&forged, &act).is_err());
    }
}
