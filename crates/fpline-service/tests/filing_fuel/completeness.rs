//! Aggregate packet dispositions over real captured filing inputs. An exact
//! arithmetic result does not resolve a different unsupported comparison.
use super::*;

#[test]
fn unmatched_cer_keeps_a_consistent_filing_comparison_and_its_retained_packet_undecidable() {
    let (mut rig, mut input, anchor) = setup(false, None);
    input.snapshot.cases[0].station_fuel = None;
    input.snapshot.cases[0].peak_day = None;
    configure(&mut rig, &input);

    let computed = call(&mut rig, "ratebase.screen", args(&anchor), None);
    ok(&computed);
    let data = computed.envelope.data();
    assert_eq!(data["state"], JsonValue::string("undecidable"));
    assert_eq!(data["comparison_counts"].get("consistent"), Some(&JsonValue::unsigned(1)));
    assert_eq!(data["comparison_counts"].get("unsupported"), Some(&JsonValue::unsigned(1)));
    let case = &array(&data["cases"])[0];
    let quarters = &array(case.get("annual_quarters").unwrap())[0];
    assert_eq!(quarters.get("result").unwrap().get("disposition").unwrap().get("state"),
        Some(&JsonValue::string("consistent")));
    assert_eq!(case.get("cer_comparison").unwrap().get("reason"),
        Some(&JsonValue::string("no_matched_series")));

    let screen_key = key("rsc", "cross_schedule_fuel");
    permit_body(&mut rig, &input, &screen_body(&computed, &screen_key));
    let registered = call(&mut rig, "ratebase.screen.register", args(&anchor), Some(&screen_key));
    ok(&registered);
    assert_eq!(registered.envelope.data()["state"], JsonValue::string("undecidable"));
    let screen_id = registered.envelope.data()["screen_id"].as_str().unwrap().to_owned();
    let packet_key = key("pkt", &screen_id);
    let expected = packet_body(&registered, &packet_key);
    assert_eq!(expected["state"], JsonValue::string("undecidable"));
    permit_body(&mut rig, &input, &expected);
    let packet = call(&mut rig, "packet.prepare", packet_args(&screen_id), Some(&packet_key));
    ok(&packet);
    let root = Digest::parse_hex(packet.envelope.data()["cas_blake3"].as_str().unwrap()).unwrap();
    assert_eq!(json::parse(&rig.node.cas().get_verified(root).unwrap().1).unwrap(),
        JsonValue::Object(expected));

    let mut rig = rig.reopen();
    configure(&mut rig, &input);
    let replayed = call(&mut rig, "packet.prepare", packet_args(&screen_id), Some(&packet_key));
    ok(&replayed);
    assert_eq!(replayed.envelope.data()["cas_blake3"], JsonValue::string(root.to_hex()));
    assert_eq!(json::parse(&rig.node.cas().get_verified(root).unwrap().1).unwrap().get("state"),
        Some(&JsonValue::string("undecidable")));
}

#[test]
fn subtotal_explanation_cannot_resolve_construction_identity_but_an_observed_discrepancy_remains() {
    let (mut rig, mut input, anchor) = setup(false, None);
    let peak = input.snapshot.cases[0].peak_day.take();
    let line = &mut input.snapshot.cases[0].annual_quarters[0];
    let FilingQuarterInputs::YtdDifference { current, .. } = &line.quarters[2].inputs
        else { panic!("Q3 must retain the captured YTD source"); };
    line.quarters[3].inputs = FilingQuarterInputs::AnnualMinusYtd {
        annual: line.annual.clone(), through_q3: current.clone(),
    };
    configure(&mut rig, &input);
    let incomplete = call(&mut rig, "ratebase.screen", args(&anchor), None);
    ok(&incomplete);
    assert_eq!(incomplete.envelope.data()["state"], JsonValue::string("undecidable"));
    let case = &array(&incomplete.envelope.data()["cases"])[0];
    assert_eq!(case.get("station_fuel").unwrap().get("disposition").unwrap().get("state"),
        Some(&JsonValue::string("explained")));
    let quarters = array(case.get("annual_quarters").unwrap())[0].get("result").unwrap();
    assert_eq!(quarters.get("delta_dth_exact"), Some(&JsonValue::string("0/1")));
    assert_eq!(quarters.get("disposition").unwrap().get("reason"),
        Some(&JsonValue::string("construction_identity")));

    input.snapshot.cases[0].peak_day = peak;
    configure(&mut rig, &input);
    let discrepancy = call(&mut rig, "ratebase.screen", args(&anchor), None);
    ok(&discrepancy);
    assert_eq!(discrepancy.envelope.data()["state"], JsonValue::string("issuer_discrepancy"));
    assert_eq!(discrepancy.envelope.data()["comparison_counts"].get("unsupported"),
        Some(&JsonValue::unsigned(2)));
}

#[test]
fn missing_reported_inputs_still_refuse_even_with_a_visible_discrepancy() {
    let (mut rig, input, anchor) = setup(true, None);
    configure(&mut rig, &input);
    let result = call(&mut rig, "ratebase.screen", args(&anchor), None);
    refused(&result, 270);
    assert_eq!(result.envelope.data()["state"], JsonValue::string("refused"));
    assert_eq!(result.envelope.data()["comparison_counts"].get("issuer_discrepancy"),
        Some(&JsonValue::unsigned(1)));
    assert_eq!(result.envelope.data()["comparison_counts"].get("unsupported"),
        Some(&JsonValue::unsigned(1)));
}
