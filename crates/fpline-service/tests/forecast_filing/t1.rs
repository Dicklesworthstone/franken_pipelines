//! Shared signed T-1 setup used by the comparator, replay and service boundary checks.
use std::collections::BTreeMap;
use crate::{cos_rpc_common::{self, Rig, at}, signed};
use fpline_core::Digest;
use fpline_envelope::{ExitCode, JsonValue as J};
use fpline_forecast::real_lane::comparators::{FY_END, FY_START, VERSION};

fn obj<const N: usize>(fields: [(&str, J); N]) -> J {
    J::Object(fields.into_iter().map(|(k, v)| (k.into(), v)).collect())
}

pub(super) const KEY: &str = "fpline1:shp.fixture:fc:C001060:p700.line9:FY2026:g0";
pub(super) type Args = BTreeMap<String, J>;

pub(super) fn register(rig: &mut Rig, args: Args, key: Option<&str>) -> fpline_service::ServiceReply {
    rig.node.dispatch(fpline_service::ServiceRequest {
        credential: rig.credential.clone(), peer_uid: 501, audience: "fplined".into(),
        verb: "forecast.register".into(), args, idempotency_key: key.map(str::to_owned),
    })
}

pub(super) fn fixture() -> (Rig, signed::Registered) {
    let (rig, entry, _) = prepared(|_, _| {});
    (rig, entry)
}

pub(super) fn prepared(before: impl FnOnce(&mut Rig, &Args)) -> (Rig, signed::Registered, Args) {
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
