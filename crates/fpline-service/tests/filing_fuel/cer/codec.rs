//! Canonical CER restoration is an input boundary, never a source-authority grant.
use super::*;
use fpline_service::fuel_inputs::{decode_cross_schedule_input, encode_cross_schedule_input};

fn child<'a>(value: &'a mut JsonValue, path: &[&str]) -> &'a mut JsonValue {
    if path.is_empty() { return value; }
    let value = match value {
        JsonValue::Object(values) => values.get_mut(path[0]).unwrap(),
        JsonValue::Array(values) => &mut values[path[0].parse::<usize>().unwrap()],
        _ => panic!("structured CER declaration field"),
    };
    child(value, &path[1..])
}
fn insert(value: &mut JsonValue, key: &str, item: JsonValue) {
    let JsonValue::Object(values) = value else { panic!("CER declaration object"); };
    values.insert(key.into(), item);
}
fn changed(bytes: &[u8], path: &[&str], edit: impl FnOnce(&mut JsonValue)) -> Vec<u8> {
    let mut value = json::parse(bytes).unwrap();
    edit(child(&mut value, path));
    let checksum = hash(&json::encode(value.get("payload").unwrap()).unwrap());
    insert(&mut value, "checksum", JsonValue::string(checksum.to_hex()));
    json::encode(&value).unwrap()
}
fn cer_changed(bytes: &[u8], path: &[&str], edit: impl FnOnce(&mut JsonValue)) -> Vec<u8> {
    let mut full = vec!["payload", "cer", "0", "input"]; full.extend_from_slice(path);
    changed(bytes, &full, edit)
}

#[test]
fn retained_material_publication_and_selectors_are_bound_in_addition_to_daily_source_sha() {
    let (_, input, _) = setup_cer(vec![csv(None, None, false)], true);
    let bytes = encode_cross_schedule_input(&input).unwrap();
    let restored = decode_cross_schedule_input(&bytes).unwrap();
    // Eq covers otherwise opaque capture/material audits, not just public spec.
    assert_eq!(restored.cer_inputs(), input.cer_inputs());
    assert_eq!(restored.snapshot, input.snapshot);
    let replacements: &[(&[&str], JsonValue)] = &[
        (&["captures", "0", "source", "content"], JsonValue::string(hash(b"different CER content").to_hex())),
        (&["captures", "0", "source", "material"], JsonValue::Null),
        (&["captures", "0", "publication"], JsonValue::Null),
        (&["captures", "0", "publication_source"], JsonValue::string(sha(HEAT_BOUND).to_hex())),
        (&["captures", "0", "revision_source"], JsonValue::string(sha(HEAT_BOUND).to_hex())),
        (&["supporting", "0", "content"], JsonValue::string(hash(b"different support bytes").to_hex())),
        (&["schema", "headers", "0"], JsonValue::string("Unrecognized Date")),
        (&["adverse_heat", "locator"], JsonValue::string("different independent heat interpretation")),
        (&["adverse_heat", "adverse_fraction", "numerator"], JsonValue::string("2")),
        (&["annual_receipts", "0", "source", "binding", "expected_fact"],
            JsonValue::string(format!("ff_{}", hash(b"different filed annual receipts")))),
    ];
    for (path, replacement) in replacements {
        let modified = cer_changed(&bytes, path, |value| *value = replacement.clone());
        assert!(decode_cross_schedule_input(&modified).is_err(), "CER substitution accepted at {path:?}");
    }
}

#[test]
fn nested_cer_unknown_fields_preselected_operands_and_duplicate_coordinates_are_rejected() {
    let (_, input, _) = setup_cer(vec![csv(None, None, false)], true);
    let bytes = encode_cross_schedule_input(&input).unwrap();
    let paths: &[&[&str]] = &[
        &["schema"], &["series_key"], &["heat_basis"], &["adverse_heat"],
        &["captures", "0"], &["captures", "0", "source"], &["captures", "0", "source", "restrictions"],
        &["quarterly_receipts", "0", "request", "contract"],
    ];
    for path in paths {
        let modified = cer_changed(&bytes, path, |value| insert(value, "unexpected", JsonValue::Null));
        assert!(decode_cross_schedule_input(&modified).is_err(), "unknown CER field accepted at {path:?}");
    }
    for path in [&["annual_receipts", "0", "source"][..],
        &["quarterly_receipts", "0", "request", "inputs", "source"][..]] {
        let modified = cer_changed(&bytes, path, |value| insert(value, "selected", JsonValue::Null));
        assert!(decode_cross_schedule_input(&modified).is_err(), "preselected CER receipt accepted at {path:?}");
    }
    for name in ["annual_receipts", "quarterly_receipts", "captures", "supporting"] {
        let modified = cer_changed(&bytes, &[name], |value| {
            let JsonValue::Array(rows) = value else { panic!("bounded source rows"); };
            rows.push(rows[0].clone());
        });
        assert!(decode_cross_schedule_input(&modified).is_err(), "duplicate CER coordinate in {name}");
    }
    let duplicate_case = changed(&bytes, &["payload", "cer"], |value| {
        let JsonValue::Array(rows) = value else { panic!("CER case rows"); };
        rows.push(rows[0].clone());
    });
    assert!(decode_cross_schedule_input(&duplicate_case).is_err());
}

#[test]
fn fixed_heat_metadata_roundtrips_and_empty_cer_preserves_the_version_one_boundary() {
    let (_, input, _) = setup_cer(vec![csv(None, None, false)], true);
    let mut inputs = input.cer_inputs().clone();
    let cer = inputs.values_mut().next().unwrap();
    cer.spec.heat_basis = BoundaryHeatBasis::Fixed { gigajoules_per_thousand_cubic_metres: Rational::new(75, 2).unwrap(),
        source: sha(CER_METADATA) };
    cer.spec.meter_independence = BoundaryMeterIndependence::Independent;
    let fixed = input.clone().with_cer_inputs(inputs).unwrap();
    assert_ne!(fixed.fingerprint().unwrap(), input.fingerprint().unwrap());
    let bytes = encode_cross_schedule_input(&fixed).unwrap();
    let restored = decode_cross_schedule_input(&bytes).unwrap();
    assert_eq!(restored.cer_inputs(), fixed.cer_inputs());
    assert_eq!(encode_cross_schedule_input(&restored).unwrap(), bytes);

    let legacy = input.with_cer_inputs(BTreeMap::new()).unwrap();
    let bytes = encode_cross_schedule_input(&legacy).unwrap();
    let value = json::parse(&bytes).unwrap();
    assert_eq!(value.get("schema"), Some(&JsonValue::string("fpline.cross-schedule-input/1")));
    assert!(value.get("payload").unwrap().get("cer").is_none());
    let restored = decode_cross_schedule_input(&bytes).unwrap();
    assert!(restored.cer_inputs().is_empty());
    assert_eq!(restored.fingerprint().unwrap(), legacy.fingerprint().unwrap());
    assert_eq!(encode_cross_schedule_input(&restored).unwrap(), bytes);

    let unversioned_extension = changed(&bytes, &["payload"], |value| insert(value, "cer", JsonValue::Array(Vec::new())));
    assert!(decode_cross_schedule_input(&unversioned_extension).is_err());
    let empty_version_two = changed(&unversioned_extension, &["schema"],
        |value| *value = JsonValue::string("fpline.cross-schedule-input/2"));
    assert!(decode_cross_schedule_input(&empty_version_two).is_err());
}
