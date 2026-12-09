//! Exercise the actual registered command with independently frozen annual evidence.
use super::*;

fn manifest(filings: &[Filing], cer: &[u8], changed: bool, excess: bool) -> Vec<u8> {
    let rows = filings.iter().map(|filing| {
        let days = if matches!(filing.year, 2020 | 2024) { 366 } else { 365 };
        let expected_cer = if excess && filing.year == 2025 { 2 * days } else { days };
        let expected_filed = if changed && filing.year == 2023 { days + 1 } else { days };
        JsonValue::Object(BTreeMap::from([
            ("year".into(), JsonValue::Number(filing.year.to_string())),
            ("filing_sha256".into(), JsonValue::string(sha(&filing.raw).to_hex())),
            ("fact_id".into(), JsonValue::string(filing.extraction.fact().id().as_str())),
            ("cer_barrels_exact".into(), JsonValue::string(format!("{expected_cer}/1"))),
            ("filed_barrels_exact".into(), JsonValue::string(format!("{expected_filed}/1"))),
        ]))
    }).collect();
    json::encode(&JsonValue::Object(BTreeMap::from([
        ("schema".into(), JsonValue::string("fpline.keystone.oracle/1")),
        ("mapping_sha256".into(), JsonValue::string(sha(MAPPING).to_hex())),
        ("cer_sha256".into(), JsonValue::string(sha(cer).to_hex())),
        ("cer_revision".into(), JsonValue::unsigned(1)),
        ("relative_tolerance".into(), JsonValue::string("1/100")),
        ("years".into(), JsonValue::Array(rows)),
    ]))).unwrap()
}
fn invocation(anchor: &str, oracle: Option<&str>) -> Args {
    let mut args = BTreeMap::from([
        ("ka_id".into(), JsonValue::string("KA-RB-03")), ("as_of".into(), JsonValue::string(anchor)),
        ("allow_older_cut".into(), JsonValue::Bool(true)),
    ]);
    if let Some(oracle) = oracle { args.insert("oracle".into(), JsonValue::string(oracle)); }
    args
}
fn frozen(changed: bool, excess: bool) -> (Rig, KeystoneInput, String, String) {
    let filings = (2020..=2025).map(Filing::new).collect::<Vec<_>>();
    let csv = csv(None, None, excess);
    let oracle = manifest(&filings, &csv, changed, excess);
    let pin = sha(&oracle).to_hex();
    let Setup { rig, input, anchor, .. } = setup_with_support(vec![csv], vec![AvailabilityTime::at(at(1))], filings, &[oracle]);
    (deploy(rig, &input), input, anchor, pin)
}

#[test]
fn independent_six_year_panel_replays_through_restart_and_rechecks_its_own_rights() {
    let (mut rig, input, anchor, pin) = frozen(false, false);
    let heads = rig.node.ledger().all_heads();
    let known = call(&mut rig, "ratebase.known_answer", invocation(&anchor, None), None); ok(&known);
    let data = known.envelope.data();
    assert_eq!(data["oracle_sha256"], JsonValue::string(&pin));
    assert_eq!(data["conforms"], JsonValue::Bool(true));
    assert_eq!(data["known_answer_qualified"], JsonValue::Bool(false));
    assert_eq!(data["denominators"].get("observed_product_months"), Some(&JsonValue::unsigned(144)));
    assert_eq!(array(&data["oracle_comparisons"]).len(), 6);
    assert_eq!(rig.node.ledger().all_heads(), heads);

    let mut rig = deploy(rig, &input);
    let again = call(&mut rig, "ratebase.known_answer", invocation(&anchor, Some(&pin)), None); ok(&again);
    assert_eq!(data, again.envelope.data());
    let wrong = call(&mut rig, "ratebase.known_answer", invocation(&anchor, Some(&sha(b"unknown frozen panel").to_hex())), None);
    hidden(&wrong); refused(&wrong, 270);
    let mut revoked = false;
    for grant in &mut rig.fixture.current_rights {
        if grant.source.source.to_hex() == pin { revoked |= grant.forms.remove(&DisclosureForm::FreeText); }
    }
    assert!(revoked);
    rig.fixture.refresh_disclosure(rig.fixture.disclosure.epoch() + 1);
    let mut rig = deploy(rig, &input);
    let denied = call(&mut rig, "ratebase.known_answer", invocation(&anchor, Some(&pin)), None);
    hidden(&denied); refused(&denied, 270);
    assert!(denied.envelope.data().get("oracle_comparisons").is_none());
}

#[test]
fn expected_volume_and_actual_one_percent_acceptance_are_independent_checks() {
    for (changed, excess, year) in [(true, false, 2023), (false, true, 2025)] {
        let (mut rig, _, anchor, pin) = frozen(changed, excess);
        let reply = call(&mut rig, "ratebase.known_answer", invocation(&anchor, Some(&pin)), None);
        refused(&reply, 270);
        let data = reply.envelope.data();
        assert_eq!(data["conforms"], JsonValue::Bool(false));
        let row = &array(&data["oracle_comparisons"])[year - 2020];
        assert_eq!(row.get("volumes_match"), Some(&JsonValue::Bool(!changed)));
        assert_eq!(row.get("within_one_percent"), Some(&JsonValue::Bool(!excess)));
        assert_eq!(row.get("filing_matches"), Some(&JsonValue::Bool(true)));
    }
}
