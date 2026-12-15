//! Complete synthetic panels exercise real service behavior and exact failures.
use super::*;
use panel::Fault;

fn annual_bytes(year: i32, series: &str, december: &str) -> Vec<u8> {
    let rows = (1..=13).rev().map(|month| {
        let value = match month { 13 => "999", 12 => december, _ => "1.000" };
        let notes = if month == 12 { r#"[{"code":"P","text":"Preliminary."}]"# } else { "[{}]" };
        format!(r#"{{"year":"{year}","period":"M{month:02}","value":"{value}","footnotes":{notes}}}"#)
    }).collect::<Vec<_>>().join(",");
    format!(r#"{{"status":"REQUEST_SUCCEEDED","message":[],"Results":{{"series":[{{"seriesID":"{series}","data":[{rows}]}}]}}}}"#).into_bytes()
}

fn release(source: &CapturedBytes, vintage: &str, available: i64) -> fpline_service::notice_inputs::NoticeCaptureSpec {
    fpline_service::notice_inputs::NoticeCaptureSpec {
        source: sha(source.bytes()), vintage: vintage.into(),
        publication: fpline_time::AvailabilityTime::at(at(30)),
        available_to_decider: fpline_time::AvailabilityTime::at(at(available)),
    }
}

#[test]
fn independent_ppi_releases_survive_restart_without_changing_the_answer() {
    for review in [Workpaper::Nopr, Workpaper::Final] {
        let Setup { rig, input, anchor, materials, workpaper_pin, oracle_pin, .. } = Setup::with_releases(review, [
            annual_bytes(2019, "SYNTHETIC-PPI", "1.000"), annual_bytes(2024, "SYNTHETIC-PPI", "13.000"),
        ]);
        let base = release(&materials[5], "base-v1", 50);
        let end = release(&materials[6], "end-v1", 60);
        assert!(input.clone().with_ppi_releases((&materials[5], end.clone()), (&materials[6], base.clone())).is_err());
        let bound = input.with_ppi_releases((&materials[5], base), (&materials[6], end)).unwrap();
        let mut rig = rig.deploy(review, Some(&bound));
        let heads = rig.node.ledger().all_heads();
        let roots = rig.node.cas().published_roots().clone();
        let answer = rig.call("ratebase.known_answer", invocation(review, &anchor));
        ok(&answer);
        let data = answer.envelope.data();
        assert_eq!(data["workpaper_pin"], JsonValue::string(workpaper_pin.to_string()));
        assert_eq!(data["oracle_pin"], JsonValue::string(oracle_pin.to_string()));
        assert_eq!(data["conforms"], JsonValue::Bool(true));
        assert_eq!(data["known_answer_qualified"], JsonValue::Bool(false));
        assert_eq!(array(&data["source_evidence"]).len(), 5);
        let comparison = &data["ppi_cell_vs_bls"];
        assert_eq!(comparison.get("status").unwrap().as_str(), Some("compared"));
        boolean(comparison, "affects_arithmetic", false);
        let start = comparison.get("base").unwrap();
        let end = comparison.get("end").unwrap();
        boolean(start, "matches", true);
        boolean(end, "matches", false);
        assert_eq!(start.get("cell_minus_mean_exact"), Some(&JsonValue::string("0/1")));
        assert_eq!(end.get("raw_monthly_mean_exact"), Some(&JsonValue::string("2/1")));
        assert_eq!(array(end.get("preliminary_months").unwrap()), &[JsonValue::unsigned(12)]);
        assert_eq!(end.get("sha256"), Some(&JsonValue::string(sha(materials[6].bytes()).to_hex())));
        let ppi = parsed_ratio(data["ppi"].get("end").unwrap().get("exact").unwrap());
        assert_eq!(parsed_ratio(end.get("cell_minus_mean_exact").unwrap()),
            ppi.checked_sub(Rational::from_integer(2)).unwrap());
        let retry = rig.call("ratebase.known_answer", invocation(review, &anchor));
        ok(&retry);
        assert_eq!(retry.envelope.data(), data);
        assert_eq!(rig.node.ledger().all_heads(), heads);
        assert_eq!(rig.node.cas().published_roots(), &roots);
        rig.time(100);
        let mut rig = rig.deploy(review, Some(&bound));
        let reopened = rig.call("ratebase.known_answer", invocation(review, &anchor));
        ok(&reopened);
        assert_eq!(reopened.envelope.data(), data);

        // Withholding only one auxiliary release hides both comparisons. The
        // independently permitted workbook and its original arithmetic remain.
        let removed = sha(materials[6].bytes());
        let mut count = 0;
        for grant in &mut rig.fixture.current_rights {
            if grant.source.source.as_bytes() == removed.as_bytes() {
                count += usize::from(grant.forms.remove(&DisclosureForm::TypedValue));
            }
        }
        assert!(count > 0);
        rig.fixture.refresh_disclosure(rig.fixture.disclosure.epoch() + 1);
        let mut rig = rig.deploy(review, Some(&bound));
        let restricted = rig.call("ratebase.known_answer", invocation(review, &anchor));
        ok(&restricted);
        let mut expected = data.clone();
        expected.insert("ppi_cell_vs_bls".into(), object([
            ("status", JsonValue::string("unavailable")), ("role", JsonValue::string("report_only")),
            ("affects_arithmetic", JsonValue::Bool(false)),
        ]));
        assert_eq!(restricted.envelope.data(), &expected);
    }
}

#[test]
fn wrong_series_and_revisions_after_the_decision_cannot_fill_a_missing_comparison() {
    let review = Workpaper::Final;
    for (series, available) in [("SYNTHETIC-ADJUSTED", 60), ("SYNTHETIC-PPI", 81)] {
        let Setup { rig, input, anchor, materials, .. } = Setup::with_releases(review, [
            annual_bytes(2019, "SYNTHETIC-PPI", "1.000"), annual_bytes(2024, series, "1.200"),
        ]);
        let bound = input.with_ppi_releases(
            (&materials[5], release(&materials[5], "base", 50)),
            (&materials[6], release(&materials[6], "revised", available))).unwrap();
        let mut rig = rig.deploy(review, Some(&bound));
        rig.time(110);
        let later = rig.latest_anchor();
        for read in [&anchor, &later] {
            let reply = rig.call("ratebase.known_answer", invocation(review, read));
            ok(&reply);
            let diagnostic = &reply.envelope.data()["ppi_cell_vs_bls"];
            assert_eq!(diagnostic.get("status"), Some(&JsonValue::string("unavailable")));
            assert!(diagnostic.get("base").is_none() && diagnostic.get("end").is_none());
            assert_eq!(reply.envelope.data()["conforms"], JsonValue::Bool(true));
        }
    }
}

fn parsed_ratio(value: &JsonValue) -> Rational {
    let (numerator, denominator) = value.as_str().unwrap().split_once('/').unwrap();
    Rational::new(numerator.parse().unwrap(), denominator.parse().unwrap()).unwrap()
}
fn number(value: &JsonValue) -> f64 {
    let JsonValue::Number(value) = value else { panic!("expected number") };
    value.parse().unwrap()
}
fn boolean(value: &JsonValue, key: &str, expected: bool) {
    assert_eq!(value.get(key), Some(&JsonValue::Bool(expected)), "{key}");
}

pub(super) fn question(anchor: &str, oracle: Option<&str>) -> Args {
    let mut args = BTreeMap::from([
        ("question_id".into(), JsonValue::string("Q-RATES-01")),
        ("as_of".into(), JsonValue::string(anchor)),
        ("allow_older_cut".into(), JsonValue::Bool(true)),
    ]);
    if let Some(name) = oracle {
        args.insert("oracle".into(), JsonValue::string(name));
    }
    args
}

pub(super) fn same_answer(answer: &ServiceReply, direct: &ServiceReply, anchor: &str) {
    assert_eq!(answer.exit, direct.exit, "{}", answer.human);
    assert_eq!(answer.envelope.anchor(), Some(anchor));
    assert_eq!(answer.envelope.refusal().map(|r| r.code()), direct.envelope.refusal().map(|r| r.code()));
    assert_eq!(answer.envelope.data()["authority_unchanged"], JsonValue::Bool(true));
    assert_eq!(answer.envelope.data()["answered_by_expected_refusal"], JsonValue::Bool(false));
    let steps = array(&answer.envelope.data()["steps"]);
    assert_eq!(steps.len(), 1);
    boolean(&steps[0], "ok", direct.exit == ExitCode::Ok);
    let nested = steps[0].get("envelope").unwrap();
    assert_eq!(nested.get("verb").unwrap().as_str(), Some("ratebase.known_answer"));
    assert!(nested.get("data") == Some(&JsonValue::Object(direct.envelope.data().clone())));
    assert_eq!(nested.get("refusal"), direct.envelope.to_value().unwrap().get("refusal"));
    assert!(answer.envelope.encode_line().is_ok());
}

#[test]
fn question_selects_one_workpaper_and_keeps_comparison_separate_from_qualification() {
    for (review, name, other) in [(Workpaper::Final, "final", "nopr"), (Workpaper::Nopr, "nopr", "final")] {
        let Setup { rig, input, anchor, before_anchor, .. } = Setup::new(review, panel::bytes(review, Fault::None));
        let mut rig = rig.deploy(review, Some(&input));
        let heads = rig.node.ledger().all_heads();
        let roots = rig.node.cas().published_roots().clone();
        let direct = rig.call("ratebase.known_answer", invocation(review, &anchor));
        ok(&direct);
        let selected = rig.call("question.run", question(&anchor, Some(name)));
        same_answer(&selected, &direct, &anchor);
        assert_eq!(direct.envelope.data()["oracle"].as_str(), Some(name));
        assert_eq!(direct.envelope.data()["conforms"], JsonValue::Bool(true));
        for flag in ["known_answer_qualified", "physical_workbook_verified"] {
            assert_eq!(direct.envelope.data()[flag], JsonValue::Bool(false));
        }
        let default = rig.call("question.run", BTreeMap::from([
            ("question_id".into(), JsonValue::string("Q-RATES-01")),
        ]));
        if name == "final" {
            let latest = rig.latest_anchor();
            let current = rig.call("ratebase.known_answer", invocation(review, &latest));
            ok(&current);
            same_answer(&default, &current, &latest);
        } else {
            refused(&default, 270);
        }
        refused(&rig.call("question.run", question(&anchor, Some(other))), 270);
        for invalid in ["", "rm26-6", "true", "FINAL"] {
            refused(&rig.call("question.run", question(&anchor, Some(invalid))), 201);
        }
        let before = rig.call("ratebase.known_answer", invocation(review, &before_anchor));
        refused(&before, 270);
        same_answer(&rig.call("question.run", question(&before_anchor, Some(name))), &before, &before_anchor);
        assert_eq!(rig.node.ledger().all_heads(), heads);
        assert_eq!(rig.node.cas().published_roots(), &roots);
        rig.time(80);
        let mut rig = rig.deploy(review, Some(&input));
        assert_ne!(rig.latest_anchor(), anchor);
        same_answer(&rig.call("question.run", question(&anchor, Some(name))), &direct, &anchor);
    }
}

#[test]
fn both_captured_panels_deliver_exact_cohorts_operands_and_unrounded_comparisons() {
    for review in [Workpaper::Nopr, Workpaper::Final] {
        let bytes = panel::bytes(review, Fault::None);
        let source_hashes: Vec<_> = bytes.iter().map(|bytes| sha(bytes).to_hex()).collect();
        let Setup { rig, input, anchor, cut, workpaper_pin, oracle_pin, .. } = Setup::new(review, bytes);
        let mut rig = rig.deploy(review, Some(&input));
        let heads = rig.node.ledger().all_heads();
        let roots = rig.node.cas().published_roots().clone();
        let reply = rig.call("ratebase.known_answer", invocation(review, &anchor));
        ok(&reply);
        assert_eq!(reply.envelope.anchor(), Some(anchor.as_str()));
        let data = reply.envelope.data();
        assert_eq!(data["ka_id"], JsonValue::string("KA-RB-01"));
        assert_eq!(data["oracle"], JsonValue::string(oracle_name(review)));
        for flag in ["conforms", "independent_comparison_conforms"] {
            assert_eq!(data[flag], JsonValue::Bool(true));
        }
        for flag in ["known_answer_qualified", "physical_workbook_verified"] {
            assert_eq!(data[flag], JsonValue::Bool(false));
        }
        assert_eq!(data["source_association"], JsonValue::string("owner_admitted_extracted_report"));
        assert_eq!(data["workpaper_pin"], JsonValue::string(workpaper_pin.to_hex()));
        assert_eq!(data["actual_workpaper_pin"], data["workpaper_pin"]);
        assert_eq!(data["oracle_pin"], JsonValue::string(oracle_pin.to_hex()));
        assert_eq!(data["original_cut"], object([
            ("anchor", JsonValue::string(&anchor)),
            ("sequence", JsonValue::unsigned(cut.sequence())),
            ("at", JsonValue::Number(cut.at().unix_seconds().to_string())),
        ]));
        let (eligible, retained) = review.counts();
        assert_eq!(data["eligible_count"], JsonValue::unsigned(eligible as u64));
        assert_eq!(data["retained_count"], JsonValue::unsigned(retained as u64));
        assert_eq!(array(&data["rows"]).len(), eligible);
        let expected_cids: Vec<_> = (0..eligible).map(|index| JsonValue::string(format!("C{index:06}"))).collect();
        let expected_retained: Vec<_> = (20..eligible - 20).map(|index| JsonValue::string(format!("C{index:06}"))).collect();
        assert_eq!(data["eligible_cids"], JsonValue::Array(expected_cids.clone()));
        assert_eq!(data["expected_eligible_cids"], JsonValue::Array(expected_cids));
        assert_eq!(data["retained_cids"], JsonValue::Array(expected_retained.clone()));
        assert_eq!(data["expected_retained_cids"], JsonValue::Array(expected_retained));
        for (index, row) in array(&data["rows"]).iter().enumerate() {
            assert_eq!(row.get("cid"), Some(&JsonValue::string(format!("C{index:06}"))));
            assert_eq!(row.get("base_cost").unwrap().get("exact"), Some(&JsonValue::string("2000/1")));
            assert_eq!(row.get("end_cost").unwrap().get("exact"),
                Some(&JsonValue::string(rational(2001 + 2 * index as i128 - eligible as i128, 1))));
            assert_eq!(row.get("base_weight_exact"), Some(&JsonValue::string("1/1")));
            assert_eq!(row.get("growth_exact"),
                Some(&JsonValue::string(rational(1 + 2 * index as i128 - eligible as i128, 2000))));
            boolean(row, "retained", (20..eligible - 20).contains(&index));
        }
        let statistics = &data["statistics"];
        for key in ["full_median", "trimmed_mean", "weighted_trimmed_mean", "diagnostic_band_median"] {
            assert!(number(statistics.get(key).unwrap()).abs() <= 1e-15, "{key}");
        }
        assert_eq!(statistics.get("full_median_population"), Some(&JsonValue::unsigned(eligible as u64)));
        assert_eq!(statistics.get("mean_population"), Some(&JsonValue::unsigned(retained as u64)));
        for key in ["full_median", "trimmed_mean", "weighted_trimmed_mean", "mean"] {
            assert!(number(data["annualized"].get(key).unwrap()).abs() <= 1e-15, "{key}");
        }
        let lower = match review { Workpaper::Nopr => rational(-78, 1000), Workpaper::Final => rational(-776, 10000) };
        assert_eq!(data["quantiles"].get("lower").unwrap().get("value_exact"), Some(&JsonValue::string(lower)));
        assert!(array(&data["structural_mismatches"]).is_empty());
        let numeric = &data["numeric_comparison"];
        boolean(numeric, "within_tolerance", true); boolean(numeric, "display_matches", true);
        let expected_pp = match review { Workpaper::Nopr => -1_423_294_048_624, Workpaper::Final => -547_985_307_557 };
        assert_eq!(numeric.get("expected_pp"), Some(&JsonValue::string(rational(expected_pp, 1_000_000_000_000))));
        let residual = parsed_ratio(numeric.get("signed_residual_pp").unwrap());
        let error = parsed_ratio(numeric.get("absolute_error_pp").unwrap());
        assert_eq!(residual.numerator().unsigned_abs(), error.numerator().unsigned_abs());
        assert_eq!(residual.denominator(), error.denominator());
        assert!(error.numerator().unsigned_abs().checked_mul(1_000_000_000).unwrap() <= error.denominator());
        assert_eq!(data["tolerance"].get("absolute_pp"), Some(&JsonValue::string("1/1000000000")));
        boolean(&data["captured_replay"], "agrees", true);
        boolean(&data["captured_replay"], "percentile_cohort_matches", true);
        assert_eq!(array(data["captured_replay"].get("growth_cache_residuals").unwrap()).len(), eligible);
        for (index, evidence) in array(&data["source_evidence"]).iter().enumerate() {
            assert_eq!(evidence.get("sha256"), Some(&JsonValue::string(&source_hashes[index])));
            assert!(!array(evidence.get("references").unwrap()).is_empty());
        }
        assert_eq!(array(&data["source_evidence"]).len(), 5);
        let source_text = array(&data["untrusted"]);
        assert_eq!(source_text.len(), 5);
        for term in source_text {
            let JsonValue::Object(fields) = term else { panic!("standard source-text object required") };
            assert_eq!(fields.len(), 4);
            let text = term.get("text").unwrap().as_str().unwrap();
            assert_eq!(term.get("sha256"), Some(&JsonValue::string(sha(text.as_bytes()).to_hex())));
        }
        let line = reply.envelope.encode_line().unwrap();
        let restored = fpline_envelope::Envelope::decode_line(&line).unwrap();
        assert_eq!(restored.data(), data);
        assert_eq!(restored.anchor(), reply.envelope.anchor());
        assert_eq!(rig.node.ledger().all_heads(), heads);
        assert_eq!(rig.node.cas().published_roots(), &roots);
    }
}

#[test]
fn restart_and_later_serving_anchors_preserve_original_workpaper_identity() {
    let review = Workpaper::Final;
    let Setup { rig, input, anchor, before_anchor, .. } = Setup::new(review, panel::bytes(review, Fault::None));
    let mut rig = rig.deploy(review, Some(&input));
    let first = rig.call("ratebase.known_answer", invocation(review, &anchor)); ok(&first);
    let retry = rig.call("ratebase.known_answer", invocation(review, &anchor)); ok(&retry);
    assert_eq!(first.envelope.data(), retry.envelope.data());
    rig.time(80);
    let mut rig = rig.deploy(review, Some(&input));
    let later_anchor = rig.latest_anchor();
    assert_ne!(later_anchor, anchor);
    let heads = rig.node.ledger().all_heads(); let roots = rig.node.cas().published_roots().clone();
    let latest = rig.call("ratebase.known_answer", invocation(review, &later_anchor)); ok(&latest);
    let historical = rig.call("ratebase.known_answer", invocation(review, &anchor)); ok(&historical);
    assert_eq!(latest.envelope.anchor(), Some(later_anchor.as_str()));
    for key in ["workpaper_pin", "actual_workpaper_pin", "oracle_pin", "receipt_digest", "input_digest",
        "comparison_fingerprint", "original_cut", "source_evidence", "numeric_comparison", "rows"] {
        assert_eq!(latest.envelope.data()[key], first.envelope.data()[key], "{key}");
        assert_eq!(historical.envelope.data()[key], first.envelope.data()[key], "{key}");
    }
    let before_capture = rig.call("ratebase.known_answer", invocation(review, &before_anchor));
    refused(&before_capture, 270); hidden(&before_capture);
    assert_eq!(rig.node.ledger().all_heads(), heads); assert_eq!(rig.node.cas().published_roots(), &roots);
}

#[test]
fn independent_exact_cid_and_weight_mismatches_precede_numeric_acceptance() {
    for (fault, kind) in [(Fault::ExpectedCid, "eligible_cids"), (Fault::ExpectedWeight, "base_weights")] {
        let review = Workpaper::Nopr;
        let Setup { rig, input, anchor, .. } = Setup::new(review, panel::bytes(review, fault));
        let mut rig = rig.deploy(review, Some(&input));
        let reply = rig.call("ratebase.known_answer", invocation(review, &anchor)); refused(&reply, 270);
        same_answer(&rig.call("question.run", question(&anchor, Some("nopr"))), &reply, &anchor);
        let data = reply.envelope.data();
        assert_eq!(data["conforms"], JsonValue::Bool(false));
        assert_eq!(data["numeric_comparison"], JsonValue::Null);
        let mismatch = array(&data["structural_mismatches"]).iter()
            .find(|value| value.get("kind").and_then(JsonValue::as_str) == Some(kind)).unwrap();
        if fault == Fault::ExpectedWeight {
            assert_eq!(mismatch.get("cids"), Some(&JsonValue::Array(vec![JsonValue::string("C000020")])));
        } else {
            assert_eq!(mismatch.get("missing"), Some(&JsonValue::Array(vec![JsonValue::string("C999999")])));
            assert_eq!(mismatch.get("unexpected"), Some(&JsonValue::Array(vec![JsonValue::string("C000195")])));
        }
        boolean(&data["captured_replay"], "agrees", true);
        assert_eq!(data["known_answer_qualified"], JsonValue::Bool(false));
    }
}

#[test]
fn matching_display_cannot_mask_an_unrounded_numeric_failure() {
    let review = Workpaper::Final;
    let Setup { rig, input, anchor, .. } = Setup::new(review, panel::bytes(review, Fault::PpiAnswerDrift));
    let mut rig = rig.deploy(review, Some(&input));
    let reply = rig.call("ratebase.known_answer", invocation(review, &anchor)); refused(&reply, 270);
    let data = reply.envelope.data();
    assert!(array(&data["structural_mismatches"]).is_empty());
    boolean(&data["numeric_comparison"], "display_matches", true);
    boolean(&data["numeric_comparison"], "within_tolerance", false);
    let error = parsed_ratio(data["numeric_comparison"].get("absolute_error_pp").unwrap());
    assert!(error.numerator().unsigned_abs().checked_mul(1_000_000_000).unwrap() > error.denominator());
    assert_eq!(data["conforms"], JsonValue::Bool(false));
}

#[test]
fn matching_independent_answer_does_not_hide_incomplete_percentile_evidence() {
    for fault in [Fault::PercentileRange, Fault::MissingGrowth] {
        let review = Workpaper::Nopr;
        let Setup { rig, input, anchor, .. } = Setup::new(review, panel::bytes(review, fault));
        let mut rig = rig.deploy(review, Some(&input));
        let reply = rig.call("ratebase.known_answer", invocation(review, &anchor)); refused(&reply, 270);
        let data = reply.envelope.data();
        assert_eq!(data["independent_comparison_conforms"], JsonValue::Bool(true));
        assert_eq!(data["conforms"], JsonValue::Bool(false));
        boolean(&data["captured_replay"], "agrees", false);
        boolean(&data["captured_replay"], "percentile_cohort_matches", false);
        let cohort = data["captured_replay"].get("lower_percentile").unwrap().get("cohort").unwrap();
        if fault == Fault::MissingGrowth {
            assert_eq!(cohort.get("status"), Some(&JsonValue::string("missing_growth_cells")));
        } else {
            assert_eq!(cohort.get("status"), Some(&JsonValue::string("compared")));
            assert_eq!(array(cohort.get("missing").unwrap()).len(), 1);
        }
    }
}

#[test]
fn owner_binding_rejects_retargeted_answer_and_false_map_report_association() {
    for fault in [Fault::ExpectedAnswer, Fault::MapMismatch] {
        assert!(Setup::try_new(Workpaper::Nopr, panel::bytes(Workpaper::Nopr, fault)).is_err());
    }
}
