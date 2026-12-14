//! Candidate comparisons use the governed original filing and clause paths.
//! These synthetic sources do not supply an independent retained-used census.
use super::*;

const COMBINED_FIXED: &[u8] = b"Synthetic regression combined fuel and LAUF tariff, full calendar year 2025. Fixed retention is 25 percent of deliveries. The retained-for-fuel element covers fuel_used plus signed LAUF. The carrier retains the difference until the next rate case. This is not a live tariff or independently qualified authority.";
const COMBINED_TRACKER: &[u8] = b"Synthetic regression combined fuel and LAUF tariff, full calendar year 2025. Tracker retention is 25 percent of deliveries. The retained-for-fuel element covers fuel_used plus signed LAUF. Principal returns to shippers at a future true-up settlement. This is not a live tariff or independently qualified authority.";

/// A separately captured source-owner interpretation explicitly admits the
/// combined form. Legacy captures keep their own narrower metadata unchanged.
fn combined_panel(input_case: Case, tracker: bool) -> ClausePanel {
    let bytes = if tracker {
        COMBINED_TRACKER
    } else {
        COMBINED_FIXED
    };
    let mut fixture = clause_panel_with_text(
        input_case,
        tracker,
        LegalStatus::Final {
            judicial_review_pending: false,
        },
        true,
        bytes,
        "25",
    );
    let args = selection(&fixture.panel);
    let original = call(&mut fixture.panel.rig, "tariff.capture.show", args, None);
    ok(&original);
    let row = &array(&original.envelope.data()["rows"])[0];
    let term = row.get("term").unwrap().clone();
    let filing_source = row.get("source_sha256").unwrap().clone();
    fixture.panel.rig = fixture.panel.rig.reopen();
    let rig = &mut fixture.panel.rig;
    let start = std::str::from_utf8(bytes)
        .unwrap()
        .find("25 percent")
        .unwrap();
    let declaration = json::encode(&object([
        ("schema", text("fpline.fuel-capture/4")),
        (
            "terms",
            JsonValue::Array(vec![object([
                ("term", term),
                ("filing_source_sha256", filing_source),
                ("instrument", text("synthetic-fuel-clause")),
                (
                    "mechanism",
                    text(if tracker {
                        "tracker_with_true_up"
                    } else {
                        "fixed_retention"
                    }),
                ),
                (
                    "settlement_unix_secs",
                    if tracker {
                        number(at(300).unix_seconds())
                    } else {
                        JsonValue::Null
                    },
                ),
                ("tracker", JsonValue::Null),
                ("comparison_form", text("combined")),
                (
                    "basis",
                    object([
                        ("kind", text("annual")),
                        ("legal_fact", text(fixture.fact)),
                        (
                            "rate",
                            object([
                                ("source_sha256", text(fixture.source.to_hex())),
                                ("clause_start", number(0)),
                                ("clause_end", number(bytes.len() as i64)),
                                ("start", number(start as i64)),
                                ("end", number((start + 2) as i64)),
                                ("unit", text("percent")),
                                ("determinant", text("deliveries_30")),
                            ]),
                        ),
                    ]),
                ),
            ])]),
        ),
    ]))
    .unwrap();
    grant(rig, &[hash(&declaration)]);
    let receipt = rig.capture(&declaration, 230);
    let material = rig.material(&[&receipt], 240);
    fixture.handle = FuelCaptureInput::from_captured(rig.scope.clone(), &material[0])
        .unwrap()
        .capture_handle()
        .unwrap();
    fixture.declaration = sha(&declaration);
    let ready = call(rig, "doctor.run", Args::new(), None);
    ok(&ready);
    fixture.panel.anchor = ready.envelope.anchor().unwrap().to_owned();
    fixture.panel = deploy_capture(fixture.panel, &fixture.handle);
    fixture
}

fn report(reply: &ServiceReply) -> &JsonValue {
    ok(reply);
    let value = &reply.envelope.data()["retained_used"];
    assert_eq!(
        value.get("schema"),
        Some(&text("fpline.retained-used-candidate/1"))
    );
    assert_eq!(
        value.get("known_answer_qualified"),
        Some(&JsonValue::Bool(false))
    );
    assert_eq!(
        value.get("physical_attribution"),
        Some(&JsonValue::Bool(false))
    );
    assert_eq!(value.get("independent_census"), Some(&JsonValue::Null));
    assert_eq!(value.get("stage_witness"), Some(&text("withheld")));
    value
}

fn case(reply: &ServiceReply) -> &JsonValue {
    let cases = array(report(reply).get("cases_in_page").unwrap());
    assert_eq!(cases.len(), 1);
    &cases[0]
}

fn partition(
    reply: &ServiceReply,
    accounted: i64,
    unsupported: i64,
    unclassified: i64,
    feasible: i64,
) {
    let counts = report(reply).get("population").unwrap();
    let pending = feasible - accounted;
    let unresolved = unclassified - pending;
    for (name, expected) in [
        ("filers", 1),
        ("complete", 1),
        ("covered", feasible),
        ("accounted", accounted),
        ("cleaning_hazards", 0),
        ("issuer_discrepancies", 0),
        ("unsupported", unsupported),
        ("unclassified", unclassified),
        ("pending_classification", pending),
        ("unresolved_form", unresolved),
        ("filed_comparison_feasible", feasible),
    ] {
        assert_eq!(counts.get(name), Some(&number(expected)), "{name}");
    }
    assert_eq!(feasible + unsupported + unresolved, 1);
    assert_eq!(feasible, accounted + pending);
    assert_eq!(
        array(report(reply).get("annual_population").unwrap())[0].get("counts"),
        Some(counts)
    );
}

#[test]
fn original_combined_element_remains_distinct_from_broad_retention_and_tariff_totals() {
    let mut fixture = combined_panel(Case::Retention, false);
    let args = selection(&fixture.panel);
    let heads = fixture.panel.rig.node.ledger().all_heads();
    let roots = fixture.panel.rig.node.cas().published_roots().clone();
    let reply = call(
        &mut fixture.panel.rig,
        "prover.fuel.show",
        args.clone(),
        None,
    );
    let comparison = case(&reply);
    let row = &array(&reply.envelope.data()["rows"])[0];
    assert_eq!(
        comparison
            .get("tariff_evidence")
            .unwrap()
            .get("comparison_form"),
        Some(&text("combined"))
    );
    assert_eq!(
        row.get("derived").unwrap().get("filed_difference_dth"),
        Some(&rational("6"))
    );
    assert_eq!(
        row.get("derived").unwrap().get("tariff_difference_dth"),
        Some(&rational("8"))
    );
    // The combined clause compares only retained-for-fuel 21 against 20 + (-3).
    for (name, expected) in [
        ("used_dth", "17"),
        ("retained_dth", "21"),
        ("difference_dth", "4"),
    ] {
        assert_eq!(comparison.get(name), Some(&rational(expected)));
    }
    assert_eq!(
        comparison.get("key").unwrap().get("component"),
        Some(&text("combined"))
    );
    assert_eq!(
        comparison.get("identity_withheld"),
        Some(&JsonValue::Bool(false))
    );
    assert_eq!(
        comparison.get("terms_used"),
        Some(&JsonValue::Array(vec![
            text("retained_for_fuel"),
            text("fuel_used"),
            text("lauf_32"),
        ]))
    );
    assert_eq!(
        comparison.get("disposition"),
        Some(&object([
            ("class", text("unclassified")),
            ("cause", text("registered_tolerance_required")),
        ]))
    );
    let tariff = comparison.get("tariff_consistency").unwrap();
    assert_eq!(tariff.get("tariff_retained_dth"), Some(&rational("25")));
    assert_eq!(tariff.get("difference_dth"), Some(&rational("-4")));
    assert_eq!(tariff.get("absolute_difference_dth"), Some(&rational("4")));
    assert_eq!(tariff.get("tolerance_id"), Some(&JsonValue::Null));
    assert_eq!(tariff.get("within_tolerance"), Some(&JsonValue::Null));
    for field in [
        "filing_id",
        "published_unix_secs",
        "source_sha256",
        "locators",
        "tariff_evidence",
    ] {
        assert_eq!(
            comparison.get(field),
            row.get(field),
            "source binding: {field}"
        );
    }
    let original = row.get("reported").unwrap();
    let reported = comparison.get("reported").unwrap();
    assert_eq!(
        reported.get("retained_for_fuel"),
        original.get("retained_fuel")
    );
    for field in ["fuel_used", "lauf_32", "retained_lauf"] {
        assert_eq!(
            reported.get(field),
            original.get(field),
            "original operand: {field}"
        );
    }
    assert!(
        reported
            .get("receipts_16")
            .unwrap()
            .get("fact_id")
            .unwrap()
            .as_str()
            .unwrap()
            .starts_with("ff_")
    );
    assert!(
        reported
            .get("deliveries_30")
            .unwrap()
            .get("fact_id")
            .unwrap()
            .as_str()
            .unwrap()
            .starts_with("ff_")
    );
    partition(&reply, 0, 0, 1, 1);
    let captured = call(
        &mut fixture.panel.rig,
        "tariff.capture.show",
        args.clone(),
        None,
    );
    assert_eq!(report(&captured), report(&reply));
    let mut limited = args.clone();
    limited.insert("limit".into(), number(1));
    assert_eq!(
        report(&call(
            &mut fixture.panel.rig,
            "prover.fuel.show",
            limited,
            None
        )),
        report(&reply)
    );
    fixture.panel = deploy_capture(fixture.panel, &fixture.handle);
    let replay = call(&mut fixture.panel.rig, "prover.fuel.show", args, None);
    assert_eq!(replay.envelope.data(), reply.envelope.data());
    assert_eq!(fixture.panel.rig.node.ledger().all_heads(), heads);
    assert_eq!(fixture.panel.rig.node.cas().published_roots(), &roots);
}

#[test]
fn unneeded_retained_lauf_and_tariff_determinants_cannot_erase_a_feasible_filed_case() {
    for (input_case, covered, pending) in [
        (Case::RetentionAbsent, 0, 1),
        (Case::RetentionMissingDeliveries, 1, 0),
    ] {
        let mut fixture = combined_panel(input_case, false);
        let args = selection(&fixture.panel);
        let reply = call(&mut fixture.panel.rig, "prover.fuel.show", args, None);
        let comparison = case(&reply);
        assert_eq!(comparison.get("difference_dth"), Some(&rational("4")));
        assert_eq!(
            comparison.get("identity_withheld"),
            Some(&JsonValue::Bool(false))
        );
        if matches!(input_case, Case::RetentionAbsent) {
            assert_eq!(
                comparison.get("reported").unwrap().get("retained_lauf"),
                Some(&JsonValue::Null)
            );
            assert_eq!(
                array(&reply.envelope.data()["rows"])[0]
                    .get("derived")
                    .unwrap()
                    .get("filed_difference_dth"),
                Some(&JsonValue::Null)
            );
        } else {
            assert_eq!(
                comparison.get("tariff_consistency"),
                Some(&object([
                    ("status", text("unsupported")),
                    ("cause", text("missing_basis")),
                    ("identity_withheld", JsonValue::Bool(true)),
                ]))
            );
            assert_eq!(
                comparison.get("disposition"),
                Some(&object([
                    ("class", text("accounted")),
                    ("cause", text("fixed_retention")),
                ]))
            );
        }
        partition(&reply, covered, 0, pending, 1);
    }
}

#[test]
fn missing_form_or_required_used_operand_has_an_explicit_withheld_case() {
    let mut panel = setup_panel(Case::Retention).deploy(true);
    let args = selection(&panel);
    let reply = call(&mut panel.rig, "prover.fuel.show", args, None);
    let comparison = case(&reply);
    assert_eq!(
        comparison.get("key").unwrap().get("component"),
        Some(&text("unresolved"))
    );
    assert_eq!(comparison.get("difference_dth"), Some(&JsonValue::Null));
    assert_eq!(comparison.get("used_dth"), Some(&JsonValue::Null));
    assert_eq!(
        comparison.get("disposition"),
        Some(&object([
            ("class", text("unsupported")),
            ("cause", text("no_captured_clause")),
        ]))
    );
    partition(&reply, 0, 1, 0, 0);
    for input_case in [Case::RetentionMissingFuel, Case::RetentionMissingLauf] {
        let mut fixture = combined_panel(input_case, false);
        let args = selection(&fixture.panel);
        let reply = call(&mut fixture.panel.rig, "prover.fuel.show", args, None);
        let comparison = case(&reply);
        assert_eq!(
            comparison.get("key").unwrap().get("component"),
            Some(&text("combined"))
        );
        assert_eq!(comparison.get("difference_dth"), Some(&JsonValue::Null));
        assert_eq!(
            comparison.get("identity_withheld"),
            Some(&JsonValue::Bool(true))
        );
        assert_eq!(
            comparison.get("disposition"),
            Some(&object([
                ("class", text("unsupported")),
                ("cause", text("required_line_missing")),
            ]))
        );
        partition(&reply, 0, 1, 0, 0);
    }
}

#[test]
fn a_tracker_interpretation_alone_cannot_claim_cited_true_up_coverage() {
    let mut fixture = combined_panel(Case::Retention, true);
    let args = selection(&fixture.panel);
    let reply = call(&mut fixture.panel.rig, "prover.fuel.show", args, None);
    let comparison = case(&reply);
    assert_eq!(comparison.get("difference_dth"), Some(&rational("4")));
    assert_eq!(
        comparison.get("disposition"),
        Some(&object([
            ("class", text("unclassified")),
            ("cause", text("true_up_coverage_required")),
        ]))
    );
    partition(&reply, 0, 0, 1, 1);
}

#[test]
fn concealed_original_operands_never_reach_the_candidate_projection() {
    let mut panel = setup_panel(Case::RetentionConcealed).deploy(true);
    let args = selection(&panel);
    for verb in ["prover.fuel.show", "tariff.capture.show"] {
        let reply = call(&mut panel.rig, verb, args.clone(), None);
        withheld(&reply);
        for field in ["rows", "retained_used", "cases_in_page", "population"] {
            assert!(!reply.envelope.data().contains_key(field));
        }
    }
}

#[test]
fn legacy_capture_keeps_its_arithmetic_without_inventing_a_comparison_form() {
    let mut fixture = clause_panel(
        false,
        LegalStatus::Final {
            judicial_review_pending: false,
        },
        true,
    );
    let args = selection(&fixture.panel);
    let reply = call(
        &mut fixture.panel.rig,
        "prover.fuel.show",
        args.clone(),
        None,
    );
    let comparison = case(&reply);
    assert_eq!(
        comparison.get("key").unwrap().get("component"),
        Some(&text("unresolved"))
    );
    assert_eq!(comparison.get("difference_dth"), Some(&JsonValue::Null));
    assert_eq!(comparison.get("used_dth"), Some(&JsonValue::Null));
    assert_eq!(
        comparison.get("disposition"),
        Some(&object([
            ("class", text("unclassified")),
            ("cause", text("comparison_form_unresolved")),
        ]))
    );
    partition(&reply, 0, 0, 1, 0);
    let row = &array(&reply.envelope.data()["rows"])[0];
    assert_eq!(
        row.get("derived").unwrap().get("tariff_difference_dth"),
        Some(&rational("8"))
    );
    let captured = call(&mut fixture.panel.rig, "tariff.capture.show", args, None);
    assert_eq!(capture(&captured).get("owner"), Some(&rational("8")));
    assert_eq!(report(&captured), report(&reply));
}
