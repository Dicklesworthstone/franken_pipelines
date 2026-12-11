//! Genuine retained captures with synthetic, explicitly admitted explanations.
use super::*;
use fpline_service::fuel_inputs::{decode_cross_schedule_input, encode_cross_schedule_input};

const DOCUMENT: &[u8] = b"Synthetic issuer footnote 7: the annual fuel amount includes a documented reclassification. Page 508 and direct quarters retain their original reported values. This fixture supplies no official source qualification.";

fn discrepancy_setup() -> (Rig, CrossScheduleInput, String) {
    let rows = [
        ("north", "StationFuel", "annual", Some("North"), "508", "100"),
        ("south", "StationFuel", "annual", Some("South"), "508", "200"),
        ("subtotal", "StationFuel", "annual", Some("Total"), "508", "300"),
        ("fuel", "Fuel", "annual", None, "520", "320"),
        ("deliveries", "Deliveries", "annual", None, "520", "36500"),
        ("peak", "Peak", "annual", None, "518", "80"),
        ("q4", "Fuel", "q4", None, "520", "75"),
    ];
    setup_filings([Filing::from_rows(None, false, &["StationFuel", "Fuel", "Deliveries", "Peak"], &rows),
        Filing::new(Some(1), false), Filing::new(Some(2), false), Filing::new(Some(3), false)], None, None)
}
fn explanation_keys(input: &CrossScheduleInput) -> [FuelComparisonKey; 2] {
    let case = input.snapshot.cases[0].key.clone();
    [FuelComparisonKey { case: case.clone(), comparison: FuelComparison::StationFuel },
        FuelComparisonKey { case, comparison: FuelComparison::AnnualQuarters(id("fuel")) }]
}
fn documented() -> (Rig, CrossScheduleInput, String, String) {
    let (mut rig, input, original_anchor) = discrepancy_setup();
    let original = visible(rig.compute(&input, &original_anchor).unwrap());
    // A new owner source policy admits the actual documentary bytes before
    // capture. The later exact-byte material handoff supplies actual SHA rights.
    for grant in &mut rig.fixture.current_rights {
        grant.byte_objects.insert(hash(DOCUMENT)); grant.fields.insert(id(FUEL_EXPLANATION_FIELD));
        grant.forms.insert(DisclosureForm::FreeText);
    }
    for permission in &mut rig.fixture.spec.permissions {
        permission.rights.byte_objects.insert(hash(DOCUMENT)); permission.rights.fields.insert(id(FUEL_EXPLANATION_FIELD));
        permission.rights.forms.insert(DisclosureForm::FreeText);
    }
    for usage in rig.fixture.usage.sources.values_mut() { usage.fields.insert(id(FUEL_EXPLANATION_FIELD)); }
    rig.fixture.spec.epoch += 1; rig.fixture.refresh_disclosure(rig.fixture.disclosure.epoch() + 1);
    let receipt = rig.capture(DOCUMENT, 400);
    let material = rig.material(&[&receipt], 410).remove(0);
    let anchor = call(&mut rig, "doctor", Args::new(), None).envelope.anchor().unwrap().to_owned();
    let admission = FilingAdmission { sequence: rig.node.ledger().head(ContextId::CellFil).seq, ordinal: 0,
        available_to_decider: AvailabilityTime::at(at(410)), witness: hash(b"synthetic independent review of documentary fuel interpretation"),
        restrictions: material.admission().restrictions.clone() };
    let explanations = explanation_keys(&input).into_iter().map(|key| {
        let cause = match &key.comparison { FuelComparison::StationFuel => FuelExplanationCause::FootnotedReclassification,
            FuelComparison::AnnualQuarters(_) => FuelExplanationCause::DocumentedLineConvention };
        let explanation = FuelExplanation { cause, comparison_fingerprint: original.view.comparison_fingerprint(&key).unwrap(),
            source: sha(DOCUMENT), locator: "synthetic Page 520, footnote 7".into(), admission: admission.clone() };
        (key, explanation)
    }).collect();
    let input = input.with_documentary_explanations(explanations, &[&material]).unwrap();
    rig.time(420);
    (rig, input, anchor, original_anchor)
}
fn station_value(reply: &ServiceReply) -> &JsonValue {
    array(&reply.envelope.data()["cases"])[0].get("station_fuel").unwrap()
}

#[test]
fn captured_documentary_causes_reclassify_exact_source_values_and_roundtrip_without_writes() {
    let (mut rig, input, anchor, earlier) = documented();
    let encoded = encode_cross_schedule_input(&input).unwrap();
    assert_eq!(json::parse(&encoded).unwrap().get("schema"), Some(&JsonValue::string("fpline.cross-schedule-input/3")));
    let restored = decode_cross_schedule_input(&encoded).unwrap();
    assert_eq!(restored.fingerprint().unwrap(), input.fingerprint().unwrap());
    assert_eq!(restored.explanations(), input.explanations());
    assert_eq!(encode_cross_schedule_input(&restored).unwrap(), encoded);
    assert!(matches!(rig.compute(&restored, &earlier), Err(FuelInputError::Screen(CrossScheduleError::AvailabilityLookahead))));
    configure(&mut rig, &restored);
    let heads = rig.node.ledger().all_heads(); let roots = rig.node.cas().published_roots().clone();
    let result = call(&mut rig, "ratebase.screen", args(&anchor), None); ok(&result);
    let station = station_value(&result);
    assert_eq!(station.get("adjusted_delta_dth_exact"), Some(&JsonValue::string("-20/1")));
    assert_eq!(station.get("adjusted_station_sum_dth_exact"), Some(&JsonValue::string("300/1")));
    assert_eq!(station.get("disposition").unwrap().get("state"), Some(&JsonValue::string("explained")));
    let explanation = station.get("explanation").unwrap();
    assert_eq!(explanation.get("source_sha256"), Some(&JsonValue::string(sha(DOCUMENT).to_hex())));
    assert_eq!(explanation.get("cause"), Some(&JsonValue::string("footnoted_reclassification")));
    assert_eq!(explanation.get("applied"), Some(&JsonValue::Bool(true)));
    let quarter = &array(array(&result.envelope.data()["cases"])[0].get("annual_quarters").unwrap())[0];
    assert_eq!(quarter.get("result").unwrap().get("delta_dth_exact"), Some(&JsonValue::string("20/1")));
    assert_eq!(quarter.get("result").unwrap().get("explanation").unwrap().get("cause"),
        Some(&JsonValue::string("documented_line_convention")));
    assert_eq!(result.envelope.data()["assured"], JsonValue::Bool(false));
    let again = call(&mut rig, "ratebase.screen", args(&anchor), None); ok(&again);
    assert_eq!(again.envelope.data(), result.envelope.data());
    assert_eq!(rig.node.ledger().all_heads(), heads); assert_eq!(rig.node.cas().published_roots(), &roots);
    let mut reopened = rig.reopen(); configure(&mut reopened, &restored);
    let replay = call(&mut reopened, "ratebase.screen", args(&anchor), None); ok(&replay);
    assert_eq!(replay.envelope.data(), result.envelope.data());
}

#[test]
fn an_explanation_needs_real_retained_bytes_and_an_exact_current_comparison_pin() {
    let (mut rig, input, anchor, _) = documented();
    let mut explanations = input.explanations().clone();
    explanations.values_mut().next().unwrap().comparison_fingerprint = hash(b"another comparison with the same rounded display");
    let changed = input.clone().with_explanations(explanations).unwrap();
    assert!(matches!(rig.compute(&changed, &anchor), Err(FuelInputError::Screen(CrossScheduleError::SourceMismatch))));

    let mut imaginary = input.explanations().clone();
    imaginary.values_mut().next().unwrap().source = sha(b"uncaptured documentary bytes");
    assert!(input.clone().with_explanations(imaginary).is_err());
    configure(&mut rig, &input);
    let mut request = args(&anchor);
    request.insert("explanation".into(), JsonValue::string("footnoted_reclassification"));
    refused(&call(&mut rig, "ratebase.screen", request, None), 201);
}

#[test]
fn source_backed_missing_operands_and_annual_remainder_keep_their_original_dispositions() {
    let (mut rig, mut input, anchor, _) = documented();
    let station = input.snapshot.cases[0].station_fuel.as_mut().unwrap();
    let FilingLocator::Xbrl { element, .. } = &mut station.page520_fuel.binding.cell.locator else { panic!("XBRL selector"); };
    element.local_name = "UncollectedFuel".into(); station.page520_fuel.binding.expected_fact = None;
    configure(&mut rig, &input);
    let result = call(&mut rig, "ratebase.screen", args(&anchor), None); refused(&result, 270);
    assert_eq!(station_value(&result).get("disposition").unwrap().get("reason"), Some(&JsonValue::string("missing_inputs")));
    assert_eq!(station_value(&result).get("explanation").unwrap().get("applied"), Some(&JsonValue::Bool(false)));

    let (mut rig, mut input, anchor, _) = documented();
    let line = &mut input.snapshot.cases[0].annual_quarters[0];
    let FilingQuarterInputs::YtdDifference { current, .. } = &line.quarters[2].inputs else { panic!("Q3 YTD source"); };
    let through_q3 = current.clone(); let annual = line.annual.clone();
    line.quarters[3].inputs = FilingQuarterInputs::AnnualMinusYtd { annual, through_q3 };
    configure(&mut rig, &input);
    let result = call(&mut rig, "ratebase.screen", args(&anchor), None); ok(&result);
    let quarter = array(array(&result.envelope.data()["cases"])[0].get("annual_quarters").unwrap())[0].get("result").unwrap();
    assert_eq!(quarter.get("disposition").unwrap().get("reason"), Some(&JsonValue::string("construction_identity")));
    assert_eq!(quarter.get("explanation").unwrap().get("applied"), Some(&JsonValue::Bool(false)));
    assert_eq!(quarter.get("delta_dth_exact"), Some(&JsonValue::string("0/1")));
}

#[test]
fn canonical_documentary_codec_rejects_unregistered_causes_empty_maps_and_unbound_fields() {
    let (_rig, input, _, _) = documented();
    let original = encode_cross_schedule_input(&input).unwrap();
    for mutation in ["physical_cause", "free_text", "empty", "duplicate", "blank_locator", "zero_pin"] {
        let mut value = json::parse(&original).unwrap();
        let JsonValue::Object(root) = &mut value else { panic!("root"); };
        let payload = root.get_mut("payload").unwrap();
        let JsonValue::Object(fields) = payload else { panic!("payload"); };
        let JsonValue::Array(rows) = fields.get_mut("explanations").unwrap() else { panic!("explanations"); };
        match mutation {
            "empty" => rows.clear(),
            "duplicate" => rows.push(rows[0].clone()),
            _ => {
                let JsonValue::Object(row) = &mut rows[0] else { panic!("explanation row"); };
                match mutation {
                    "physical_cause" => { row.insert("cause".into(), JsonValue::string("meter_bias")); },
                    "free_text" => { row.insert("explanation".into(), JsonValue::string("arbitrary explanatory narrative")); },
                    "blank_locator" => { row.insert("locator".into(), JsonValue::string(" ")); },
                    _ => { row.insert("comparison_fingerprint".into(), JsonValue::string(Digest::from_bytes([0; 32]).to_hex())); },
                }
            },
        }
        // Recompute the outer checksum so structural validation, rather than
        // only a corrupted envelope, rejects the injected authority fields.
        let checksum = hash(&json::encode(payload).unwrap());
        root.insert("checksum".into(), JsonValue::string(checksum.to_hex()));
        assert!(decode_cross_schedule_input(&json::encode(&value).unwrap()).is_err(), "{mutation}");
    }
}

#[test]
fn documentary_permission_checks_precede_even_a_damaged_unrelated_source_archive() {
    for denial in ["free_text", "field", "rights"] {
        let (mut rig, input, anchor, _) = documented();
        assert!(matches!(rig.compute(&input, &anchor).unwrap(), Projected::Visible(_)));
        let root = rig.node.cas().root_path(input.mapping_capture().raw.cas_root);
        std::fs::write(&root, b"deliberately damaged synthetic mapping CAS manifest").unwrap();
        match denial {
            "free_text" => for grant in &mut rig.fixture.current_rights {
                if grant.source.source.as_bytes() == sha(DOCUMENT).as_bytes() { grant.forms.remove(&DisclosureForm::FreeText); }
            },
            "field" => for usage in rig.fixture.usage.sources.values_mut() { usage.fields.remove(&id(FUEL_EXPLANATION_FIELD)); },
            _ => rig.fixture.current_rights.retain(|grant| grant.source.source.as_bytes() != sha(DOCUMENT).as_bytes()),
        }
        rig.fixture.refresh_disclosure(rig.fixture.disclosure.epoch() + 1);
        assert!(matches!(rig.compute(&input, &anchor).unwrap(), Projected::NotFound), "{denial}");
        configure(&mut rig, &input);
        hidden(&call(&mut rig, "ratebase.screen", args(&anchor), None));
    }
}

#[test]
fn original_documentary_screen_and_packet_replay_after_restart_and_declaration_replacement() {
    let (mut rig, input, anchor, _) = documented(); configure(&mut rig, &input);
    let computed = call(&mut rig, "ratebase.screen", args(&anchor), None); ok(&computed);
    let screen_key = key("rsc", "cross_schedule_fuel");
    let body = screen_body(&computed, &screen_key); permit_body(&mut rig, &input, &body);
    let registered = call(&mut rig, "ratebase.screen.register", args(&anchor), Some(&screen_key)); ok(&registered);
    let screen_id = registered.envelope.data()["screen_id"].as_str().unwrap().to_owned();
    let packet_key = key("pkt", &screen_id); let packet_request = packet_args(&screen_id);
    let expected = packet_body(&registered, &packet_key); permit_body(&mut rig, &input, &expected);
    let packet = call(&mut rig, "packet.prepare", packet_request.clone(), Some(&packet_key)); ok(&packet);
    let root = Digest::parse_hex(packet.envelope.data()["cas_blake3"].as_str().unwrap()).unwrap();
    assert_eq!(json::parse(&rig.node.cas().get_verified(root).unwrap().1).unwrap(), JsonValue::Object(expected));

    let mut rig = rig.reopen();
    let replaced = input.clone().with_explanations(BTreeMap::new()).unwrap(); configure(&mut rig, &replaced);
    let current = call(&mut rig, "ratebase.screen", args(&anchor), None); ok(&current);
    assert_eq!(station_value(&current).get("disposition").unwrap().get("state"), Some(&JsonValue::string("issuer_discrepancy")));
    assert!(station_value(&current).get("explanation").is_none());
    let heads = rig.node.ledger().all_heads(); let roots = rig.node.cas().published_roots().clone();
    let replay = call(&mut rig, "ratebase.screen.register", args(&anchor), Some(&screen_key)); ok(&replay);
    assert_eq!(replay.envelope.data()["already_prepared"], JsonValue::Bool(true));
    assert_eq!(station_value(&replay), station_value(&registered));
    let replay = call(&mut rig, "packet.prepare", packet_request.clone(), Some(&packet_key)); ok(&replay);
    assert_eq!(replay.envelope.data()["cas_blake3"], JsonValue::string(root.to_hex()));
    assert_eq!(rig.node.ledger().all_heads(), heads); assert_eq!(rig.node.cas().published_roots(), &roots);
    rig.fixture.current_rights.retain(|grant| grant.source.source.as_bytes() != sha(DOCUMENT).as_bytes());
    rig.fixture.refresh_disclosure(rig.fixture.disclosure.epoch() + 1); configure(&mut rig, &replaced);
    hidden(&call(&mut rig, "ratebase.screen.register", args(&anchor), Some(&screen_key)));
    hidden(&call(&mut rig, "packet.prepare", packet_request, Some(&packet_key)));
}

#[test]
fn empty_explanation_builder_preserves_existing_version_one_bytes_and_identity() {
    let (_rig, input, _) = setup(false, None);
    let fingerprint = input.fingerprint().unwrap(); let bytes = encode_cross_schedule_input(&input).unwrap();
    let empty = input.with_documentary_explanations(BTreeMap::new(), &[]).unwrap();
    assert_eq!(empty.fingerprint().unwrap(), fingerprint);
    assert_eq!(encode_cross_schedule_input(&empty).unwrap(), bytes);
    let value = json::parse(&bytes).unwrap();
    assert_eq!(value.get("schema"), Some(&JsonValue::string("fpline.cross-schedule-input/1")));
    assert!(value.get("payload").unwrap().get("explanations").is_none());
}
