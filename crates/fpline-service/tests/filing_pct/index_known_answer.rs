//! Independently captured annual PCT expectations over real eTariff and filings.
use super::*;
use fpline_envelope::{JsonValue, json};
use fpline_service::{FilingReadConfig, FilingReader, index_capture::IndexKnownAnswer};

#[path = "../index_known_answer_common/mod.rs"] mod support;

fn object<const N: usize>(fields: [(&str, JsonValue); N]) -> JsonValue {
    JsonValue::Object(fields.into_iter().map(|(key, value)| (key.into(), value)).collect())
}

fn oracle(setup: &Setup, gap: &str, disposition: &str) -> Vec<u8> {
    json::encode(&object([
        ("schema", JsonValue::string("fpline.index.oracle/1")),
        ("index_year", JsonValue::unsigned(2026)), ("ceilings", JsonValue::Array(vec![])),
        ("pcts", JsonValue::Array(vec![object([
            ("declaration_id", JsonValue::string(setup.input.spec.id.as_str())),
            ("declaration_fingerprint", JsonValue::string(setup.input.fingerprint().unwrap().to_hex())),
            ("gap_pp_exact", JsonValue::string(gap)), ("disposition", JsonValue::string(disposition)),
        ])])),
    ])).unwrap()
}

fn deploy(mut setup: Setup, known: &IndexKnownAnswer) -> Setup {
    setup.rig = setup.rig.reopen_as(ProcessRole::Daemon);
    let config = FilingReadConfig::new(registry(), setup.rig.fixture.disclosure.clone(), BTreeMap::from([(
        id("reader"), FilingReader { scope: setup.scope.clone(), purpose: id("analysis"), usage: setup.rig.fixture.usage.clone() },
    )])).unwrap().with_pct_inputs(vec![setup.input.clone()]).unwrap()
        .with_index_known_answers(vec![known.clone()]).unwrap();
    setup.rig.node.configure_filing_reads(config).unwrap();
    setup
}

fn captured(mut setup: Setup, gap: &str, disposition: &str) -> (Setup, IndexKnownAnswer, SourceSha256) {
    let bytes = oracle(&setup, gap, disposition);
    let pin = sha(&bytes);
    let seconds = setup.input.spec.cut.at().unix_seconds() - at(0).unix_seconds() + 100;
    let material = support::capture(&mut setup.rig, &bytes, seconds);
    let known = IndexKnownAnswer::from_captured(setup.scope.clone(), 2026, &material).unwrap();
    (setup, known, pin)
}

#[test]
fn annual_pct_component_preserves_signed_gaps_and_the_exact_threshold_tie() {
    // Expectations come directly from the independently chosen fixture ratios:
    // 5%-20%=-15 pp; 20%-0%=20 pp; and 10%-0%=10 pp (unresolved threshold tie).
    for (proposed, later, expected, disposition) in [
        (105, 120, "-15/1", "below_threshold"),
        (120, 100, "20/1", "above_threshold"),
        (110, 100, "10/1", "undecidable"),
    ] {
        let (setup, known, _) = captured(setup(100, proposed, 100, later, EtariffRateUnit::CentsPerBarrel), expected, disposition);
        let mut setup = deploy(setup, &known);
        let anchor = support::anchor(&mut setup.rig);
        let args = support::request(2026, &anchor);
        let heads = setup.rig.node.ledger().all_heads(); let roots = setup.rig.node.cas().published_roots().clone();
        let reply = support::call(&mut setup.rig, "ratebase.known_answer", args.clone()); support::ok(&reply);
        let data = reply.envelope.data();
        assert_eq!(data["comparison_scope"], JsonValue::string("declared_annual_cohort"));
        assert_eq!(data["conforms"], JsonValue::Bool(true));
        assert_eq!(data["known_answer_qualified"], JsonValue::Bool(false));
        assert_eq!(data["full_historical_suite_verified"], JsonValue::Bool(false));
        assert!(support::array(&data["ceiling_comparisons"]).is_empty());
        let rows = support::array(&data["pct_comparisons"]); assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].get("conforms"), Some(&JsonValue::Bool(true)));
        let actual = rows[0].get("actual").unwrap();
        assert_eq!(actual.get("gap_pp_exact"), Some(&JsonValue::string(expected)));
        assert_eq!(actual.get("disposition"), Some(&JsonValue::string(disposition)));
        assert_eq!(setup.rig.node.ledger().all_heads(), heads); assert_eq!(setup.rig.node.cas().published_roots(), &roots);
        let mut setup = deploy(setup, &known);
        let replay = support::call(&mut setup.rig, "ratebase.known_answer", args); support::ok(&replay);
        assert_eq!(replay.envelope.data(), data);
    }
}

#[test]
fn annual_pct_compares_the_exact_signed_result_and_its_disposition_independently() {
    for (gap, disposition) in [("-14/1", "below_threshold"), ("-15/1", "above_threshold")] {
        let (setup, known, _) = captured(setup(100, 105, 100, 120, EtariffRateUnit::CentsPerBarrel), gap, disposition);
        let mut setup = deploy(setup, &known);
        let anchor = support::anchor(&mut setup.rig);
        let reply = support::call(&mut setup.rig, "ratebase.known_answer", support::request(2026, &anchor));
        support::refused(&reply, 270, false);
        assert_eq!(reply.envelope.data()["conforms"], JsonValue::Bool(false));
        let row = &support::array(&reply.envelope.data()["pct_comparisons"])[0];
        assert_eq!(row.get("conforms"), Some(&JsonValue::Bool(false)));
        assert_eq!(row.get("actual").unwrap().get("gap_pp_exact"), Some(&JsonValue::string("-15/1")));
    }
}

#[test]
fn annual_pct_never_conforms_when_a_required_numeric_denominator_is_missing() {
    let (setup, known, _) = captured(setup(100, 105, 0, 100, EtariffRateUnit::CentsPerBarrel), "0/1", "undecidable");
    let mut setup = deploy(setup, &known);
    let anchor = support::anchor(&mut setup.rig);
    let reply = support::call(&mut setup.rig, "ratebase.known_answer", support::request(2026, &anchor));
    support::refused(&reply, 270, false);
    assert_ne!(reply.envelope.data().get("conforms"), Some(&JsonValue::Bool(true)));
    assert_ne!(reply.envelope.data().get("known_answer_qualified"), Some(&JsonValue::Bool(true)));
}
