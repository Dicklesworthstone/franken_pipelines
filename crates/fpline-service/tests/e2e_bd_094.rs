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

const KEY: &str = "fpline1:shp.fixture:fc:C001060:p700.line9:FY2026:g0";
type Args = BTreeMap<String, J>;

fn register(rig: &mut Rig, args: Args, key: Option<&str>) -> fpline_service::ServiceReply {
    rig.node.dispatch(fpline_service::ServiceRequest {
        credential: rig.credential.clone(), peer_uid: 501, audience: "fplined".into(),
        verb: "forecast.register".into(), args, idempotency_key: key.map(str::to_owned),
    })
}

fn fixture() -> (Rig, signed::Registered) {
    let (rig, entry, _) = prepared(|_, _| {});
    (rig, entry)
}

fn prepared(before: impl FnOnce(&mut Rig, &Args)) -> (Rig, signed::Registered, Args) {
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
    let args = BTreeMap::from([
        ("estimand".into(), J::string("observable")),
        ("question_id".into(), J::string(signed::QUESTION)), ("respondent_id".into(), J::string("C001060")),
        ("as_of".into(), J::string(&rig.commit.anchor)), ("nowcast".into(), J::Bool(true)),
        ("target_start_unix_secs".into(), num(FY_START)), ("resolution_policy".into(), policy),
        ("quantity".into(), J::string("page700_cos")), ("unit".into(), J::string("USD")),
        ("law_kind".into(), J::string("gaussian")), ("mean".into(), J::string("6")), ("std_dev".into(), J::string("1")),
        ("cards".into(), J::Array(vec![card])), ("baseline".into(), baseline),
    ]);
    before(&mut rig, &args);
    let reply = register(&mut rig, args.clone(), Some(KEY));
    assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
    assert_eq!(reply.envelope.data()["counted_eligible"], J::Bool(false));
    entry.before_source = reply.envelope.anchor().unwrap().into();
    entry.id = reply.envelope.data()["registration_id"].as_str().unwrap().into();
    entry.commitment = Digest::parse_hex(reply.envelope.data()["commitment_digest"].as_str().unwrap()).unwrap();
    let stamp = at(35).unix_seconds();
    entry.receipt = signed::signed_receipt_at(&entry.policy, entry.commitment, stamp, stamp - 1, stamp + 1);
    assert_eq!(reply.envelope.data()["already_prepared"], J::Bool(false));
    assert_eq!(reply.envelope.data()["request_digest"].as_str().unwrap().len(), 64);
    (rig, entry, args)
}

#[test]
fn t1_only_commits_once_and_reauthenticates_the_original_proof_after_restart() {
    fn refused(reply: fpline_service::ServiceReply, code: u16) {
        assert_ne!(reply.exit, ExitCode::Ok, "{}", reply.human);
        assert_eq!(reply.envelope.refusal().unwrap().code(), code, "{}", reply.human);
    }
    let (mut rig, entry, args) = prepared(|rig, args| {
        refused(register(rig, args.clone(), None), 201);
        for key in [KEY.replace("C001060", "SYS-LIQ-1"), KEY.replace("line9", "line10"),
            KEY.replace("FY2026", "Q2026Q4"), KEY.replace(":fc:", ":pkt:")] {
            refused(register(rig, args.clone(), Some(&key)), 201);
        }
        refused(register(rig, args.clone(), Some(&KEY.replace("g0", "g1"))), 561);
        let mut stale = args.clone();
        stale.insert("expect_anchor".into(), J::string("anc_0000000000000000"));
        refused(register(rig, stale, Some(KEY)), 561);
        let mut wrong_policy = args.clone();
        let J::Object(policy) = wrong_policy.get_mut("resolution_policy").unwrap() else { unreachable!() };
        policy.insert("time_policy".into(), J::string("ab".repeat(32)));
        refused(register(rig, wrong_policy, Some(KEY)), 608);
    });
    let retry = register(&mut rig, args.clone(), Some(KEY));
    assert_eq!(retry.exit, ExitCode::Ok, "{}", retry.human);
    let first = retry.envelope.data();
    assert_eq!(first["receipt_authentication"].as_str(), Some("not_verified"));
    let stamp = at(21).unix_seconds();
    let before = signed::signed_receipt_at(&entry.policy, entry.commitment, stamp, stamp - 1, stamp + 1);
    refused(signed::attach_at_head(&mut rig, &entry, &before, 40, &entry.before_source), 608);
    let recorded = signed::attach_at_head(&mut rig, &entry, &entry.receipt, 50, &entry.before_source);
    assert_eq!(recorded.exit, ExitCode::Ok, "{}", recorded.human);
    let mut rig = rig.reopen();
    signed::log(&mut rig.node);
    rig.set_time(60);
    let mut absent = args.clone();
    absent.remove("respondent_id");
    refused(register(&mut rig, absent, Some(KEY)), 201);
    let mut rebound = args.clone();
    rebound.insert("respondent_id".into(), J::string("C001061"));
    refused(register(&mut rig, rebound, Some(KEY)), 201);
    let mut mutation = args.clone();
    mutation.insert("std_dev".into(), J::string("2"));
    refused(register(&mut rig, mutation, Some(KEY)), 560);
    let mut downgrade = args.clone();
    downgrade.remove("cards");
    downgrade.remove("baseline");
    refused(register(&mut rig, downgrade, Some(&KEY.replace("C001060", "SYS-LIQ-1"))), 201);
    let replay = register(&mut rig, args, Some(KEY));
    assert_eq!(replay.exit, ExitCode::Ok, "{}", replay.human);
    assert_eq!(replay.envelope.anchor(), recorded.envelope.anchor());
    let data = replay.envelope.data();
    for field in ["request_digest", "commitment_digest", "cell_fcst_seq", "registration_id", "outcome_json"] {
        assert_eq!(first[field], data[field], "{field}");
    }
    assert_eq!(data["receipt_authentication"].as_str(), Some("timing_verified"));
    assert_eq!(data["receipt_latest_unix_secs"], J::Number(at(36).unix_seconds().to_string()));
    assert_eq!(data["counted_eligible"], J::Bool(false));
}

#[test]
fn t1_latest_witness_instant_must_strictly_precede_the_deadline() {
    use fpline_forecast::m0_register::M0_END_CUTOFF_2027_02_26_UTC as end;
    let (mut rig, entry) = fixture();
    let after = end - at(0).unix_seconds() + 60;
    let tied = signed::signed_receipt_at(&entry.policy, entry.commitment, end - 1, end - 2, end);
    let late = signed::attach_at_head(&mut rig, &entry, &tied, after, &entry.before_source);
    assert_eq!(late.exit, ExitCode::Authorization, "{}", late.human);
    assert_eq!(late.envelope.refusal().unwrap().code(), 608);
    // Retain the genuine external clock even when the proof arrives later.
    let earlier = signed::signed_receipt_at(&entry.policy, entry.commitment, end - 2, end - 3, end - 1);
    let attached = signed::attach_at_head(&mut rig, &entry, &earlier, after + 1, &entry.before_source);
    assert_eq!(attached.exit, ExitCode::Ok, "{}", attached.human);
    assert_eq!(attached.envelope.data()["receipt_latest_unix_secs"], J::Number((end - 1).to_string()));
    assert_eq!(attached.envelope.data()["counted_eligible"], J::Bool(false));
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
fn signed_t1_receipt_audit_through_reopened_socket() -> std::io::Result<()> {
    let records = socket::run(95, std::path::Path::new(env!("CARGO_BIN_EXE_fplined")), Some(50), fixture())?;
    let steps = [
        "run.start", "orient", "t1.non_slot.register", "t1.non_slot.replay", "t1.non_slot.identity",
        "t1.non_slot.rebind", "t1.non_slot.key_conflict", "t1.non_slot.sys_alias", "audit.open",
        "audit.seeded.wrong_scope", "audit.seeded.wrong_cut", "audit.seeded.before_receipt",
        "audit.seeded.wrong_identity", "audit.seeded.unverifiable_receipt", "audit.seeded.wrong_stage",
        "audit.seeded.duplicate", "replay.key", "audit.replay", "run.end",
    ];
    assert_eq!(records.len(), steps.len());
    for (row, step) in records.iter().zip(steps) {
        assert_eq!(row.get("bead").unwrap().as_str(), Some("BD-095"));
        assert_eq!(row.get("step").unwrap().as_str(), Some(step));
        assert_eq!(row.get("verdict").unwrap().as_str(), Some("PASS"), "{step}");
        if !step.starts_with("run.") {
            assert_eq!(row.get("exec").unwrap().get("bin").unwrap().as_str(), Some("fpline"));
            assert_eq!(row.get("stage").unwrap().as_str(), Some("internal"));
        }
    }
    Ok(())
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
