//! Declaration restoration uses genuine governed captures and filing authority.
//! Synthetic source content exercises the codec; it is not a qualified roster.
use super::*;
use fpline_service::fuel_inputs::{decode_cross_schedule_input, encode_cross_schedule_input,
    MAX_CROSS_SCHEDULE_DECLARATION_BYTES};
use fpline_core::BasisId;
use fpline_units::{BasisDefinition, BasisRow, BtuDef, Source, Unit};

fn child<'a>(value: &'a mut JsonValue, path: &[&str]) -> &'a mut JsonValue {
    if path.is_empty() { return value; }
    let value = match value {
        JsonValue::Object(values) => values.get_mut(path[0]).unwrap(),
        JsonValue::Array(values) => &mut values[path[0].parse::<usize>().unwrap()],
        _ => panic!("structured declaration field"),
    };
    child(value, &path[1..])
}
fn insert(value: &mut JsonValue, key: &str, item: JsonValue) {
    let JsonValue::Object(values) = value else { panic!("declaration object"); };
    values.insert(key.into(), item);
}
fn changed(bytes: &[u8], path: &[&str], edit: impl FnOnce(&mut JsonValue)) -> Vec<u8> {
    let mut value = json::parse(bytes).unwrap();
    edit(child(&mut value, path));
    let checksum = hash(&json::encode(value.get("payload").unwrap()).unwrap());
    insert(&mut value, "checksum", JsonValue::string(checksum.to_hex()));
    json::encode(&value).unwrap()
}

#[test]
fn complete_declaration_restores_real_source_resolution_after_restart() {
    let (rig, input, anchor) = setup(false, None);
    let original = visible(rig.compute(&input, &anchor).unwrap());
    let bytes = encode_cross_schedule_input(&input).unwrap();
    assert!(bytes.len() <= MAX_CROSS_SCHEDULE_DECLARATION_BYTES);
    let restored = decode_cross_schedule_input(&bytes).unwrap();
    assert_eq!(restored.fingerprint().unwrap(), input.fingerprint().unwrap());
    assert_eq!(restored.snapshot, input.snapshot);
    assert_eq!(restored.sender_taint, input.sender_taint);
    assert_eq!(restored.mapping_capture().raw, input.mapping_capture().raw);
    assert_eq!(restored.mapping_capture().committed, input.mapping_capture().committed);
    assert_eq!(restored.tolerance_capture().raw, input.tolerance_capture().raw);
    assert_eq!(restored.tolerance_capture().committed, input.tolerance_capture().committed);
    assert_eq!(encode_cross_schedule_input(&restored).unwrap(), bytes);
    let reopened = rig.reopen();
    let result = visible(reopened.compute(&restored, &anchor).unwrap());
    assert_eq!(result.view, original.view);
    assert_eq!(result.sources.len(), original.sources.len());
    for (id, source) in &result.sources {
        assert_eq!(source.fact, original.sources[id].fact);
        assert_eq!(source.provenance, original.sources[id].provenance);
        assert_eq!(source.committed, original.sources[id].committed);
    }
    assert_eq!(result.evidence_refs, original.evidence_refs);
}

#[test]
fn canonical_order_is_independent_of_owner_roster_order_but_semantics_are_bound() {
    let (_, input, _) = setup(false, None);
    let original = encode_cross_schedule_input(&input).unwrap();
    let mut reordered = input.clone();
    reordered.snapshot.cases[0].station_fuel.as_mut().unwrap().stations.reverse();
    reordered.snapshot.cases[0].annual_quarters[0].quarters.reverse();
    assert_eq!(encode_cross_schedule_input(&reordered).unwrap(), original);

    let StationRowRole::DeclaredSubtotal(citation) = &mut reordered.snapshot.cases[0].station_fuel.as_mut().unwrap().stations[0].role
        else { panic!("declared subtotal citation"); };
    citation.locator.push_str(" distinct owner interpretation");
    let changed = encode_cross_schedule_input(&reordered).unwrap();
    assert_ne!(changed, original);
    let restored = decode_cross_schedule_input(&changed).unwrap();
    assert_ne!(restored.fingerprint().unwrap(), input.fingerprint().unwrap());
    // Capturing identical mapping bytes does not establish identical meaning.
    assert_eq!(restored.snapshot.mapping_source, input.snapshot.mapping_source);
    assert_eq!(restored.mapping_capture().raw, input.mapping_capture().raw);
}

#[test]
fn strict_schema_rejects_injected_operands_unknown_fields_and_duplicate_json_keys() {
    let (_, input, _) = setup(false, None);
    let bytes = encode_cross_schedule_input(&input).unwrap();
    let paths: &[&[&str]] = &[
        &[], &["payload"], &["payload", "snapshot"], &["payload", "snapshot", "decision"],
        &["payload", "snapshot", "admission"], &["payload", "snapshot", "energy_basis"],
        &["payload", "snapshot", "cases", "0"],
        &["payload", "snapshot", "cases", "0", "station_fuel", "stations", "0"],
        &["payload", "snapshot", "cases", "0", "annual_quarters", "0", "annual", "binding"],
        &["payload", "snapshot", "cases", "0", "annual_quarters", "0", "quarters", "0", "contract"],
        &["payload", "mapping_capture"], &["payload", "mapping_capture", "committed"],
        &["payload", "mapping_capture", "restrictions"], &["payload", "evidence", "0"],
    ];
    for path in paths {
        let modified = changed(&bytes, path, |value| insert(value, "unexpected", JsonValue::Null));
        assert!(decode_cross_schedule_input(&modified).is_err(), "unknown field accepted at {path:?}");
    }
    let source = &["payload", "snapshot", "cases", "0", "station_fuel", "page520_fuel"];
    for key in ["selected", "value", "amount_dth"] {
        let modified = changed(&bytes, source, |value| insert(value, key, JsonValue::Null));
        assert!(decode_cross_schedule_input(&modified).is_err(), "caller operand field {key}");
    }
    let duplicate = format!("{{\"schema\":\"fpline.cross-schedule-input/1\",{}", std::str::from_utf8(&bytes[1..]).unwrap());
    assert!(decode_cross_schedule_input(duplicate.as_bytes()).is_err());
}

#[test]
fn checksum_and_full_fingerprint_detect_substitution_and_canonical_bytes_are_required() {
    let (_, input, _) = setup(false, None);
    let bytes = encode_cross_schedule_input(&input).unwrap();
    let mut checksum = json::parse(&bytes).unwrap();
    insert(&mut checksum, "checksum", JsonValue::string(hash(b"different payload").to_hex()));
    assert!(decode_cross_schedule_input(&json::encode(&checksum).unwrap()).is_err());
    let changes: &[(&[&str], JsonValue)] = &[
        (&["payload", "fingerprint"], JsonValue::string(hash(b"different declaration").to_hex())),
        (&["payload", "snapshot", "admission", "witness"], JsonValue::string(hash(b"different admission").to_hex())),
        (&["payload", "mapping_capture", "material"], JsonValue::Null),
        (&["payload", "evidence", "0", "content"], JsonValue::string(hash(b"different content").to_hex())),
        (&["payload", "snapshot", "energy_basis", "source", "reference"], JsonValue::string("changed basis authority")),
    ];
    for (path, replacement) in changes {
        let modified = changed(&bytes, path, |value| *value = replacement.clone());
        assert!(decode_cross_schedule_input(&modified).is_err(), "substitution accepted at {path:?}");
    }
    let mut whitespace = bytes.clone(); whitespace.push(b'\n');
    assert!(decode_cross_schedule_input(&whitespace).is_err());
    let changed_version = changed(&bytes, &["schema"], |value| *value = JsonValue::string("fpline.cross-schedule-input/2"));
    assert!(decode_cross_schedule_input(&changed_version).is_err());
    let noncanonical_number = changed(&bytes, &["payload", "snapshot", "cases", "0", "key", "year"],
        |value| *value = JsonValue::Number("2025.0".into()));
    assert!(decode_cross_schedule_input(&noncanonical_number).is_err());
    assert!(decode_cross_schedule_input(&vec![b' '; MAX_CROSS_SCHEDULE_DECLARATION_BYTES + 1]).is_err());
}

#[test]
fn duplicate_rosters_unbounded_text_and_preselected_fact_objects_cannot_be_archived() {
    let (rig, input, anchor) = setup(false, None);
    let mut duplicate = input.clone();
    let stations = &mut duplicate.snapshot.cases[0].station_fuel.as_mut().unwrap().stations;
    stations.push(stations[0].clone());
    assert!(encode_cross_schedule_input(&duplicate).is_err());
    let mut duplicate = input.clone();
    let lines = &mut duplicate.snapshot.cases[0].annual_quarters;
    lines.push(lines[0].clone());
    assert!(encode_cross_schedule_input(&duplicate).is_err());
    let mut duplicate = input.clone();
    duplicate.snapshot.cases[0].annual_quarters[0].quarters[3].quarter = 1;
    assert!(encode_cross_schedule_input(&duplicate).is_err());

    let mut unbounded = input.clone();
    let FilingLocator::Xbrl { context, .. } = &mut unbounded.snapshot.cases[0].annual_quarters[0].annual.binding.cell.locator
        else { panic!("source XBRL locator"); };
    *context = "a".repeat(4097);
    assert!(encode_cross_schedule_input(&unbounded).is_err());
    let actual = visible(rig.compute(&input, &anchor).unwrap());
    let mut selected = input.clone();
    selected.snapshot.cases[0].station_fuel.as_mut().unwrap().page520_fuel.selected =
        actual.view.snapshot.cases[0].station_fuel.as_ref().unwrap().page520_fuel.selected.clone();
    assert!(selected.snapshot.cases[0].station_fuel.as_ref().unwrap().page520_fuel.selected.is_some());
    assert!(encode_cross_schedule_input(&selected).is_err());
}

#[test]
fn complete_alternative_owner_fields_survive_without_becoming_selected_evidence() {
    let (_, mut input, _) = setup(false, None);
    input.sender_taint = Label::new([Restriction::Internal, Restriction::Restricted(id("owner-review"))]).unwrap();
    input.snapshot.admission.available_to_decider = AvailabilityTime::Unknown;
    let alternate_basis = BasisRow::new(BasisId::parse("BTU-F60-OWNER").unwrap(), Unit::Dth,
        BasisDefinition::Energy { btu: BtuDef::F60, joules_per_btu: Rational::new(1054, 1).unwrap() },
        Source::new("synthetic owner F60 source", hash(b"owner F60 source bytes")).unwrap()).unwrap();
    input.snapshot.energy_basis = alternate_basis.clone();
    let case = &mut input.snapshot.cases[0];
    case.vintage = FilingVintage::Amended(2);
    let stations = case.station_fuel.as_mut().unwrap();
    stations.stations[0].role = StationRowRole::NonFuel(FuelCitation { source: input.snapshot.mapping_source,
        locator: "explicit synthetic non-fuel classification".into() });
    stations.stations[0].source.binding.cell.locator = FilingLocator::XbrlText {
        element: qname("StationDescription"), context: "annual-north".into(), language: "en".into(),
        dimensions: BTreeMap::from([(qname("StationKey"), FilingDimensionValue::Typed("north-record".into()))]),
    };
    let line = &mut case.annual_quarters[0];
    let FilingQuarterInputs::YtdDifference { current, .. } = &line.quarters[2].inputs else { panic!("Q3 YTD source"); };
    line.quarters[3].inputs = FilingQuarterInputs::AnnualMinusYtd { annual: line.annual.clone(), through_q3: current.clone() };
    for quarter in &mut line.quarters {
        quarter.contract.basis = alternate_basis.clone();
        quarter.contract.vintage = FilingVintage::Resubmitted(3);
        quarter.contract.admission.available_to_decider = AvailabilityTime::Supported(SupportedTime::new(at(7), at(9)).unwrap());
    }
    let bytes = encode_cross_schedule_input(&input).unwrap();
    let restored = decode_cross_schedule_input(&bytes).unwrap();
    assert_eq!(restored.snapshot, input.snapshot);
    assert_eq!(restored.sender_taint, input.sender_taint);
    assert_eq!(restored.fingerprint().unwrap(), input.fingerprint().unwrap());
    assert!(restored.snapshot.cases[0].annual_quarters[0].annual.selected.is_none());
}

#[test]
fn decoded_capture_audits_never_replace_current_source_permission() {
    let (mut rig, input, anchor) = setup(false, None);
    let restored = decode_cross_schedule_input(&encode_cross_schedule_input(&input).unwrap()).unwrap();
    assert!(matches!(rig.compute(&restored, &anchor).unwrap(), Projected::Visible(_)));
    rig.fixture.current_rights.retain(|grant| grant.source.source.as_bytes() != sha(TOLERANCE).as_bytes());
    rig.fixture.refresh_disclosure(rig.fixture.disclosure.epoch() + 1);
    assert!(matches!(rig.compute(&restored, &anchor).unwrap(), Projected::NotFound));
    assert!(matches!(rig.reopen().compute(&restored, &anchor).unwrap(), Projected::NotFound));
}
