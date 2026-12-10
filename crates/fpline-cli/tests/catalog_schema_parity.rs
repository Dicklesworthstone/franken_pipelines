//! Wave-26 compiled-binary `robot-docs --json` surface schema parity test (`BD-045`, `BD-102`).
use std::collections::{BTreeMap, BTreeSet};
use std::process::Command;

use fpline_verbs::wire::{JsonValue, json};

#[test]
fn fpline_binary_robot_docs_declares_all_wave26_recipes_and_args() {
    let bin = env!("CARGO_BIN_EXE_fpline");
    let out = Command::new(bin)
        .args(["robot-docs", "--json"])
        .output()
        .expect("run fpline robot-docs --json");
    assert!(
        out.status.success(),
        "fpline robot-docs --json failed (status={:?}): stderr={} stdout={}",
        out.status.code(),
        String::from_utf8_lossy(&out.stderr),
        String::from_utf8_lossy(&out.stdout),
    );
    let parsed = json::parse(&out.stdout).expect("parse robot docs envelope JSON");
    let catalog = parsed
        .get("data")
        .and_then(|d| d.get("catalog"))
        .expect("data.catalog in fpline robot-docs --json envelope");
    let JsonValue::Array(verbs) = catalog.get("verbs").expect("verbs array") else {
        panic!("missing verbs array in fpline robot-docs --json");
    };
    let mut descs = BTreeMap::new();
    let mut args_by_verb: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for v in verbs {
        let id = v.get("id").and_then(JsonValue::as_str).expect("verb id").to_owned();
        let desc = v.get("description").and_then(JsonValue::as_str).unwrap_or("").to_owned();
        let mut names = BTreeSet::new();
        if let Some(JsonValue::Object(input)) = v.get("input_schema")
            && let Some(JsonValue::Object(props)) = input.get("properties")
        {
            for name in props.keys() {
                names.insert(name.clone());
            }
        }
        descs.insert(id.clone(), desc);
        args_by_verb.insert(id, names);
    }

    let rb_desc = descs.get("ratebase.screen.run").expect("ratebase.screen.run");
    for recipe in [
        "ceiling", "pct", "kahn", "keystone", "census", "rev_cos", "page700", "cos_cohort",
        "ror_interval", "rm26_6", "boundary_coverage", "ecollection_feed", "cross_schedule_fuel",
        "multiplier_notice", "workpaper_kahn", "lineage_kahn", "tariff_pct", "forecast_score",
        "rm26_report", "crosswalk_candidates", "crosswalk_em",
    ] {
        assert!(rb_desc.contains(recipe), "missing recipe `{recipe}` in binary --docs");
    }

    let ka_desc = descs.get("ratebase.known-answer.run").expect("ratebase.known-answer.run");
    for ka in ["KA-RB-01", "KA-RB-01R", "KA-RB-02", "KA-RB-03", "KA-RB-04", "KA-RB-GAS"] {
        assert!(ka_desc.contains(ka), "missing `{ka}` in binary --docs");
    }

    for (verb, arg) in [
        ("doctor.run", "rebuild_projections"),
        ("replay.bundle.verify", "verify_rebuild"),
        ("reg.show", "reject_quarantined"),
        ("reg.diff", "kind"),
        ("reg.diff", "before_xml"),
        ("reg.diff", "after_xml"),
        ("survey.source.check", "link_check"),
        ("survey.source.harvest", "robots_disallowed"),
        ("ratebase.screen.run", "census_id"),
        ("ratebase.screen.run", "manifest_id"),
        ("ratebase.screen.run", "rm26_report_json"),
        ("ratebase.screen.run", "crosswalk_json"),
        ("ratebase.screen.run", "request"),
        ("forecast.resolve", "strict_receipt"),
        ("forecast.resolve", "proof_hex"),
        ("alignment.xwalk.get", "history_id"),
        ("alignment.xwalk.explain", "link_id"),
    ] {
        let declared = args_by_verb.get(verb).unwrap_or_else(|| panic!("missing verb {verb}"));
        assert!(declared.contains(arg), "verb {verb} missing arg `{arg}` in binary --docs");
    }
}
