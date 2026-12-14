//! Comparator-bearing Shadow registrations over the real service and receipt verifier.
#![cfg(all(feature = "m0", unix))]
#![forbid(unsafe_code)]

mod cos_rpc_common;
#[path = "forecast_filing/signed.rs"] mod signed;
#[path = "forecast_filing/socket.rs"] mod socket;

use std::collections::BTreeMap;
use cos_rpc_common::{Rig, at, world};
use fpline_core::Digest;
use fpline_envelope::{ExitCode, JsonValue as J, json};
use fpline_forecast::real_lane::comparators::{FY_END, FY_START, VERSION};

fn obj<const N: usize>(fields: [(&str, J); N]) -> J {
    J::Object(fields.into_iter().map(|(k, v)| (k.into(), v)).collect())
}

fn fixture() -> (Rig, signed::Registered) {
    let (mut rig, mut entry) = signed::prepare(true);
    rig.set_time(25);
    let cut = at(15).unix_seconds();
    let num = |v: i64| J::Number(v.to_string());
    entry.source.target_start_unix_secs = FY_START;
    entry.source.target_end_unix_secs = FY_END;
    entry.source.source_locator = "ferc:ecollection:C001060:form6:page700:line9:2026".into();
    let rule = entry.source.resolution_rule(cut, entry.policy.policy_digest());
    let policy = obj([
        ("source_locator", J::string(&entry.source.source_locator)), ("target_end_unix_secs", num(FY_END)),
        ("vintage", J::string("first_published")), ("first_disclosure_search", J::string(rule.first_disclosure_search)),
        ("information_cutoff_unix_secs", num(cut)), ("source_policy", J::string(rule.source_policy.to_hex())),
        ("time_policy", J::string(rule.time_policy.to_hex())),
    ]);
    let card = obj([
        ("card_key", J::string(signed::QUESTION)), ("kind", J::string("oil.page700.cos")),
        ("internal_respondent_name", J::string("Synthetic Comparator Oil")), ("internal_cid", J::string("C001060")),
        ("unit", J::string("USD")), ("year", num(2026)), ("horizon_kind", J::string("annual_unconditioned")),
        ("is_t1_nowcast", J::Bool(true)), ("ytd_vintage_present", J::Bool(false)), ("is_annual_labelled", J::Bool(true)),
        ("anchor_id", J::string(&rig.commit.anchor)), ("cutoff_unix_secs", num(cut)),
        ("resolution_policy", J::string("first_published")),
    ]);
    let facts = (2021..=2025).map(|year| obj([
        ("year", num(year)), ("respondent_id", J::string("C001060")), ("kind", J::string("oil.page700.cos")),
        ("unit", J::string("USD")), ("value_minor", J::string(((year - 2020) * 100).to_string())),
        ("support", J::string("annual")), ("vintage", J::string("as_of_cutoff")),
        ("fact_id", J::string(format!("ff_prior_{year}"))),
        ("fact_digest", J::string(cos_rpc_common::digest(&format!("synthetic-prior-{year}")).to_hex())),
        ("published_at_unix_secs", num(cut - (2026 - year) * 31_536_000 + 11_000_000)),
    ])).collect();
    let baseline = obj([
        ("schema", J::string(VERSION)), ("card_key", J::string(signed::QUESTION)),
        ("recipe_id", J::string("synthetic-annual")), ("index_ref", J::string("ppi_fg_ratio:WPUFD49207:2025/2024")),
        ("index_multiplier_millionths", num(1_050_000)), ("persistence_rule", J::string("annual")),
        ("climatology_window_years", num(5)), ("min_clim_history_years", num(3)),
        ("history", J::Array(facts)), ("registry_epoch", num(1)), ("minor_scale", num(2)),
        ("series_available_at", num(cut - 1)), ("ytd_available_at", J::Null),
        ("manifest_digest", J::string(cos_rpc_common::digest("synthetic-BD-057").to_hex())),
        ("series_digest", J::string(cos_rpc_common::digest("synthetic-BD-078").to_hex())),
    ]);
    let reply = signed::call(&mut rig.node, &rig.credential, "forecast.register", BTreeMap::from([
        ("question_id".into(), J::string(signed::QUESTION)), ("respondent_id".into(), J::string("C001060")),
        ("as_of".into(), J::string(&rig.commit.anchor)), ("nowcast".into(), J::Bool(true)),
        ("target_start_unix_secs".into(), num(FY_START)), ("resolution_policy".into(), policy),
        ("quantity".into(), J::string("page700_cos")), ("unit".into(), J::string("USD")),
        ("law_kind".into(), J::string("gaussian")), ("mean".into(), J::string("6")), ("std_dev".into(), J::string("1")),
        ("cards".into(), J::Array(vec![card])), ("baseline".into(), baseline),
    ]));
    assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
    assert_eq!(reply.envelope.data()["counted_eligible"], J::Bool(false));
    entry.before_source = reply.envelope.anchor().unwrap().into();
    entry.id = reply.envelope.data()["registration_id"].as_str().unwrap().into();
    entry.commitment = Digest::parse_hex(reply.envelope.data()["commitment_digest"].as_str().unwrap()).unwrap();
    let stamp = at(35).unix_seconds();
    entry.receipt = signed::signed_receipt_at(&entry.policy, entry.commitment, stamp, stamp - 1, stamp + 1);
    (rig, entry)
}

#[test]
fn signed_t1_opening_survives_restart_and_rejects_an_altered_operand() {
    let (mut rig, entry) = fixture();
    let recorded = signed::attach_at_head(&mut rig, &entry, &entry.receipt, 50, &entry.before_source);
    assert_eq!(recorded.exit, ExitCode::Ok, "{}", recorded.human);
    let show = |rig: &mut Rig| {
        let result = signed::call(&mut rig.node, &rig.credential, "forecast.show", BTreeMap::from([
            ("registration_id".into(), J::string(&entry.id)), ("verify_receipt".into(), J::Bool(true)),
            ("as_of".into(), J::string(recorded.envelope.anchor().unwrap())),
        ]));
        assert_eq!(result.exit, ExitCode::Ok, "{}", result.human);
        let fields = result.envelope.data();
        assert_eq!(fields["receipt_authentication"].as_str(), Some("timing_verified"));
        assert_eq!(fields["counted_eligible"], J::Bool(false));
        assert_eq!(fields["registration"].get("comparator_digest"), fields["comparator_bundle"].get("bundle_digest"));
        json::encode(&fields["comparator_bundle"]).unwrap()
    };
    let before = show(&mut rig);
    let mut rig = rig.reopen();
    signed::log(&mut rig.node);
    assert_eq!(before, show(&mut rig));
    let root = rig.dir.clone();
    drop(rig);
    let vault = root.join("ops/forecast_vault.json");
    let raw = std::fs::read_to_string(&vault).unwrap();
    let altered = raw.replace("ff_prior_2021", "ff_prior_2019");
    assert_ne!(raw, altered);
    std::fs::write(&vault, altered).unwrap();
    let failure = fpline_service::ServiceNode::open(fpline_service::ProcessRole::Harvester, &root, world(), [93; 32], None);
    assert!(failure.err().is_some_and(|reason| reason.contains("integrity failure")));
}

#[test]
fn real_binaries_register_compare_and_replay() -> std::io::Result<()> {
    let records = socket::run(94, std::path::Path::new(env!("CARGO_BIN_EXE_fplined")), Some(50), fixture())?;
    let steps = [
        "run.start", "orient", "receipt.fixture", "recipe.freeze.synthetic", "arm.build.N-PERSIST",
        "arm.build.persistence_x_index", "arm.build.N-CLIM", "bundle.digest", "post_cutoff_vintage",
        "wrong_scope_quarter", "missing_index", "missing_vintage", "counted", "wrong_score", "register.fixture", "retry",
        "replay.compare", "population", "run.end",
    ];
    assert_eq!(records.len(), steps.len());
    for (row, step) in records.iter().zip(steps) {
        assert_eq!(row.get("bead").unwrap().as_str(), Some("BD-094"));
        assert_eq!(row.get("step").unwrap().as_str(), Some(step));
        assert_eq!(row.get("verdict").unwrap().as_str(), Some("PASS"), "{step}");
        if !step.starts_with("run.") {
            assert_eq!(row.get("exec").unwrap().get("bin").unwrap().as_str(), Some("fpline"));
            assert_eq!(row.get("stage").unwrap().as_str(), Some("internal"));
        }
    }
    Ok(())
}
