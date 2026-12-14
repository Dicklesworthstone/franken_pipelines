//! Original extracted tracker accounts, admitted independently from Page 520.
//! None of the ledger operands are copied out of this declaration document.
use super::*;

#[derive(Clone, Copy)]
enum Case {
    Complete, NoOpening, NoCredit, NilCredit, ZeroCredit, NegativeCredit, NegativeOpening,
    QuarterCredit, OtherRespondent, Station, WrongSource, Swapped, Unavailable, NegativeRate,
}

fn selected(filing: &Filing, slot: &str) -> JsonValue {
    object([
        ("fact_id", text(filing.facts[slot].fact().id().as_str())),
        ("source_sha256", text(sha(filing.xml.as_bytes()).to_hex())),
        ("system_axis", q("SystemAxis")),
    ])
}

fn setup(case: Case) -> ClausePanel {
    let credit_text = String::from_utf8(TRACKER.to_vec()).unwrap().replace("25 percent", "-25 percent");
    let (bytes, rate_token) = if matches!(case, Case::NegativeRate) {
        (credit_text.as_bytes(), "-25")
    } else { (TRACKER, "25") };
    let mut fixture = clause_panel_with_text(super::Case::Retention, true,
        LegalStatus::Final { judicial_review_pending: false }, true, bytes, rate_token);
    let args = selection(&fixture.panel);
    let original = call(&mut fixture.panel.rig, "tariff.capture.show", args, None);
    ok(&original);
    let row = &array(&original.envelope.data()["rows"])[0];
    let term = row.get("term").unwrap().clone();
    let filing_source = row.get("source_sha256").unwrap().clone();
    fixture.panel.rig = fixture.panel.rig.reopen();
    let rig = &mut fixture.panel.rig;
    let station = matches!(case, Case::Station).then_some("North");
    let filing = Filing::from_release_for_cid(
        if matches!(case, Case::OtherRespondent) { "C001061" } else { "C001060" },
        FilingRelease { ns: NS, entry: ENTRY, year: 2025,
            filing_id: id("synthetic-tracker-account"), published: 160 },
        None, false, &["OpeningBalance", "SettledCredits"], &[
            ("opening", "OpeningBalance", "opening", station, "tracker",
                if matches!(case, Case::NegativeOpening) { "-10" } else { "10" }),
            ("credits", "SettledCredits", if matches!(case, Case::QuarterCredit) { "q4" } else { "annual" },
                station, "tracker", match case { Case::ZeroCredit => "0", Case::NegativeCredit => "-3", Case::NilCredit => "nil", _ => "3" }),
        ],
    );
    let mut objects = vec![hash(filing.xml.as_bytes()), hash(filing.witness.as_bytes()), filing.act.id().digest()];
    objects.extend(filing.facts.values().map(|value| value.fact().digest()));
    grant(rig, &objects);
    rig.admit(&filing, 180, None, matches!(case, Case::Unavailable).then_some("opening"));
    let mut opening = if matches!(case, Case::NoOpening) { JsonValue::Null } else { selected(&filing, "opening") };
    let mut credits = if matches!(case, Case::NoCredit) { JsonValue::Null } else { selected(&filing, "credits") };
    if matches!(case, Case::WrongSource) {
        owner::map(&mut credits).insert("source_sha256".into(), text(sha(b"different source").to_hex()));
    }
    if matches!(case, Case::Swapped) { std::mem::swap(&mut opening, &mut credits); }
    let start = std::str::from_utf8(bytes).unwrap().find(&format!("{rate_token} percent")).unwrap();
    let declaration = json::encode(&object([
        ("schema", text("fpline.fuel-capture/2")),
        ("terms", JsonValue::Array(vec![object([
            ("term", term), ("filing_source_sha256", filing_source),
            ("instrument", text("synthetic-fuel-clause")), ("legal_fact", text(fixture.fact)),
            ("mechanism", text("tracker_with_true_up")),
            ("settlement_unix_secs", number(at(300).unix_seconds())),
            ("rate", object([
                ("source_sha256", text(fixture.source.to_hex())),
                ("clause_start", number(0)), ("clause_end", number(bytes.len() as i64)),
                ("start", number(start as i64)), ("end", number((start + rate_token.len()) as i64)),
                ("unit", text("percent")), ("determinant", text("deliveries_30")),
            ])),
            ("tracker", object([("opening", opening), ("settled_credits", credits)])),
        ])])),
    ])).unwrap();
    grant(rig, &[hash(&declaration)]);
    let receipt = rig.capture(&declaration, 230);
    let material = rig.material(&[&receipt], 240);
    fixture.handle = FuelCaptureInput::from_captured(rig.scope.clone(), &material[0]).unwrap().capture_handle().unwrap();
    fixture.declaration = sha(&declaration);
    let ready = call(rig, "doctor.run", Args::new(), None);
    ok(&ready);
    fixture.panel.anchor = ready.envelope.anchor().unwrap().to_owned();
    fixture.panel = deploy_capture(fixture.panel, &fixture.handle);
    fixture
}

#[test]
fn source_bound_tracker_balances_keep_opening_recovery_cost_and_settlement_separate() {
    for (case, balance, credit, opening) in [
        (Case::Complete, "15", "3", "10"),
        (Case::ZeroCredit, "18", "0", "10"),
        (Case::NegativeCredit, "21", "-3", "10"),
        (Case::NegativeOpening, "-5", "3", "-10"),
    ] {
        let mut fixture = setup(case);
        let args = selection(&fixture.panel);
        let reply = call(&mut fixture.panel.rig, "prover.fuel.show", args.clone(), None);
        ok(&reply);
        let row = &array(&reply.envelope.data()["rows"])[0];
        let derived = row.get("derived").unwrap();
        assert_eq!(derived.get("actual_dth"), Some(&rational("17")));
        assert_eq!(derived.get("tariff_retained_dth"), Some(&rational("25")));
        assert_eq!(derived.get("tariff_difference_dth"), Some(&rational("8")));
        assert_eq!(derived.get("tracker_balance_dth"), Some(&rational(balance)));
        let operands = row.get("tracker_sources").unwrap();
        for (role, expected) in [("opening", opening), ("settled_credits", credit)] {
            let source = operands.get(role).unwrap();
            assert!(source.get("fact_id").unwrap().as_str().unwrap().starts_with("ff_"));
            assert_eq!(source.get("reported").unwrap().get("dth"), Some(&rational(expected)));
            assert_eq!(source.get("filing_id"), Some(&text("synthetic-tracker-account")));
            assert!(source.get("coordinate").unwrap().get("byte_range").is_some());
        }
        let captured = call(&mut fixture.panel.rig, "tariff.capture.show", args, None);
        assert_eq!(capture(&captured).get("owner"), Some(&rational("0")));
        assert_eq!(capture(&captured).get("holder"), Some(&rational("8")));
        assert_eq!(array(&captured.envelope.data()["rows"])[0].get("derived").unwrap().get("tracker_balance_dth"), Some(&rational(balance)));
    }
}

#[test]
fn missing_tracker_stock_or_settlement_is_unknown_even_when_current_period_is_comparable() {
    for case in [Case::NoOpening, Case::NoCredit, Case::NilCredit] {
        let mut fixture = setup(case);
        let args = selection(&fixture.panel);
        let reply = call(&mut fixture.panel.rig, "prover.fuel.show", args, None);
        ok(&reply);
        let row = &array(&reply.envelope.data()["rows"])[0];
        assert_eq!(row.get("derived").unwrap().get("tariff_difference_dth"), Some(&rational("8")));
        assert_eq!(row.get("derived").unwrap().get("tracker_balance_dth"), Some(&JsonValue::Null));
        let missing = if matches!(case, Case::NoOpening) { "opening" } else { "settled_credits" };
        let source = row.get("tracker_sources").unwrap().get(missing).unwrap();
        if matches!(case, Case::NilCredit) {
            assert!(source.get("fact_id").unwrap().as_str().unwrap().starts_with("ff_"));
            assert!(source.get("coordinate").unwrap().get("byte_range").is_some());
            assert_eq!(source.get("reported").unwrap().get("dth"), Some(&JsonValue::Null));
        } else {
            assert_eq!(source, &JsonValue::Null);
        }
    }
}

#[test]
fn unmatched_tracker_support_source_or_knowledge_cannot_produce_a_balance() {
    for case in [Case::QuarterCredit, Case::OtherRespondent, Case::Station,
        Case::WrongSource, Case::Swapped, Case::Unavailable] {
        let mut fixture = setup(case);
        let args = selection(&fixture.panel);
        for verb in ["prover.fuel.show", "tariff.capture.show"] {
            let reply = call(&mut fixture.panel.rig, verb, args.clone(), None);
            refused(&reply, 270);
            assert!(!reply.envelope.data().contains_key("rows"));
        }
    }
}

#[test]
fn an_explicit_credit_percentage_is_preserved_only_under_a_tracker_clause() {
    let mut fixture = setup(Case::NegativeRate);
    let args = selection(&fixture.panel);
    let reply = call(&mut fixture.panel.rig, "prover.fuel.show", args.clone(), None);
    ok(&reply);
    let derived = array(&reply.envelope.data()["rows"])[0].get("derived").unwrap();
    assert_eq!(derived.get("tariff_retained_dth"), Some(&rational("-25")));
    assert_eq!(derived.get("tariff_difference_dth"), Some(&rational("-42")));
    assert_eq!(derived.get("tracker_balance_dth"), Some(&rational("-35")));
    let reply = call(&mut fixture.panel.rig, "tariff.capture.show", args, None);
    assert_eq!(capture(&reply).get("owner"), Some(&rational("0")));
    assert_eq!(capture(&reply).get("holder"), Some(&rational("-42")));
    let fixed = String::from_utf8(FIXED.to_vec()).unwrap().replace("25 percent", "-25 percent");
    let mut fixture = clause_panel_with_text(super::Case::Retention, false,
        LegalStatus::Final { judicial_review_pending: false }, true, fixed.as_bytes(), "-25");
    let args = selection(&fixture.panel);
    for verb in ["prover.fuel.show", "tariff.capture.show"] {
        refused(&call(&mut fixture.panel.rig, verb, args.clone(), None), 270);
    }
}

#[test]
fn original_tracker_result_survives_restart_and_is_read_only() {
    let mut fixture = setup(Case::Complete);
    let args = selection(&fixture.panel);
    let heads = fixture.panel.rig.node.ledger().all_heads();
    let reply = call(&mut fixture.panel.rig, "prover.fuel.show", args.clone(), None);
    ok(&reply);
    fixture.panel = deploy_capture(fixture.panel, &fixture.handle);
    let replay = call(&mut fixture.panel.rig, "prover.fuel.show", args, None);
    ok(&replay);
    assert_eq!(replay.envelope.data(), reply.envelope.data());
    assert_eq!(fixture.panel.rig.node.ledger().all_heads(), heads);
}
