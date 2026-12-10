#![cfg(feature = "m0")]
//! End-to-end integration proof (synthetic sources, not official FERC oracles) exercising all four
//! pure M0 engines wired through `ServiceNode::dispatch` using genuine `CELL-FIL` + CAS persisted
//! witnesses and sealed `FilingSelection` / `LegalIntervalSelection` projections:
//! 1. `fpline_regscreen::rev_cos::screen` (`ratebase.screen.run --recipe rev_cos --mapping-id ...`)
//! 2. `fpline_tariff::movement::assess_movement` (`tariff.ceiling.run --movement-id ...`)
//! 3. `fpline_tariff::rollover::{freeze_rollover_inventory, reconcile_rollover}` (`tariff.ceiling.run --rollover-id ...`)
//! 4. `fpline_stamp::render_form6_p700` (`stamp.draft.prepare --rules-id ...`)

use fpline_core::{WorldId, hash::hash};
use fpline_cos::{Page700Line, annual_period};
use fpline_envelope::{ExitCode, JsonValue, json};
use fpline_service::{
    CallerSurface, ProcessRole, ServiceNode, ServiceRequest, ServiceRoleCap, SessionCredential,
};
use fpline_tariff::index_period;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

const WORLD: &str = "sho.depwitness.1";
const PRINCIPAL: &str = "op-w20";
const SOURCE_SHA: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
const CONCEPT_SHA: &str = "d964a25b7e076c756e639cc88d2545482153b5184348e051eeb69e426da67004";
const WORDING_TOML: &str = include_str!("../../../registries/wording.toml");
const DAY: i64 = 86_400;

fn temp_dir(label: &str) -> PathBuf {
    let n = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
    let d = std::env::temp_dir().join(format!("fpl-w20-{label}-{}-{n}", std::process::id()));
    fs::create_dir_all(&d).expect("mkdir");
    d
}

fn jparse(s: &str) -> JsonValue {
    json::parse(s.as_bytes()).unwrap_or_else(|e| panic!("bad JSON ({e}): {s}"))
}

fn h(s: &str) -> String {
    hash(s.as_bytes()).to_hex()
}

fn jget<'a>(mut v: &'a JsonValue, path: &[&str]) -> &'a JsonValue {
    for &k in path {
        v = v.get(k).unwrap_or_else(|| panic!("missing JSON key `{k}` in {v:?}"));
    }
    v
}

fn call(
    node: &mut ServiceNode,
    cred: &SessionCredential,
    verb: &str,
    args: BTreeMap<String, JsonValue>,
    key: Option<&str>,
) -> (ExitCode, JsonValue) {
    let r = node.dispatch(ServiceRequest {
        credential: cred.clone(),
        peer_uid: 1_000,
        audience: "fplined".into(),
        verb: verb.into(),
        args,
        idempotency_key: key.map(str::to_owned),
    });
    let env_b = r.envelope.encode_line().expect("encode");
    (r.exit, json::parse(&env_b).expect("parse"))
}

fn ingest(node: &mut ServiceNode, cred: &SessionCredential, kind: &str, subject: &str, payload: &str) -> (String, String) {
    let (ex, env) = call(
        node,
        cred,
        "filing.ingest",
        BTreeMap::from([
            ("record_kind".into(), JsonValue::string(kind)),
            ("subject".into(), JsonValue::string(subject)),
            ("payload".into(), jparse(payload)),
        ]),
        Some(&format!("fpline1:{WORLD}:raw:w20:{subject}:NT:g0")),
    );
    assert_eq!(ex, ExitCode::Ok, "ingest {kind}/{subject} failed: {env:?}");
    (
        jget(&env, &["data", "canonical_id"]).as_str().unwrap().to_owned(),
        jget(&env, &["data", "cas_root"]).as_str().unwrap().to_owned(),
    )
}

fn all_roles() -> BTreeSet<ServiceRoleCap> {
    BTreeSet::from([
        ServiceRoleCap::PublicRead,
        ServiceRoleCap::OperatorRead,
        ServiceRoleCap::FilingWrite,
        ServiceRoleCap::CertRead,
        ServiceRoleCap::RepairAdmin,
        ServiceRoleCap::Owner,
    ])
}

#[test]
fn wave20_live_witness_persistence_and_four_m0_engines_end_to_end() {
    let dir = temp_dir("all4");
    let world = WorldId::parse(WORLD).unwrap();
    let mut node = ServiceNode::open(ProcessRole::Daemon, &dir, world.clone(), [0x42; 32], Some(WORDING_TOML))
        .expect("open daemon");
    let cred = node.sessions_mut().issue(PRINCIPAL, all_roles(), CallerSurface::InteractiveHuman, "fplined", 1_000);
    let outsider = node.sessions_mut().issue("outsider-w20", all_roles(), CallerSurface::InteractiveHuman, "fplined", 1_000);

    // 1. Admit disclosure policy for PRINCIPAL (internal entitlement + source rights, zero entitlements for outsider).
    let terms_dig = h("w20-ferc-terms");
    let rev_use = |vtype: &str, vname: &str| {
        jparse(&format!(
            r#"{{"venue":{{"type":"{vtype}","name":"{vname}"}},"form":"typed_value","sources":[{{"source":"{SOURCE_SHA}","terms":"{terms_dig}"}}]}}"#
        ))
    };
    let policy_json = format!(
        r#"{{"epoch":1,"worlds":[{{"world":"{WORLD}","label":[]}}],"entitlements":[{{"id":"ent-1","principal":"{PRINCIPAL}","world":"{WORLD}","compartments":["internal"],"purposes":["analysis"],"access":"content","validity":{{"start":0,"end":4000000000}}}}],"rights":[{{"id":"rg-1","source":"{SOURCE_SHA}","terms":"{terms_dig}","world":"{WORLD}","recipients":["{PRINCIPAL}"],"purposes":["analysis"],"venues":[{{"type":"internal","name":"internal-rev-cos"}},{{"type":"external","name":"ext-review"}}],"forms":["typed_value"],"validity":{{"start":0,"end":4000000000}}}}]}}"#
    );
    ingest(&mut node, &cred, "admitted_disclosure_policy", "pol-1", &policy_json);

    // Negative: cross-world witness is refused 305 WorldMismatch and never committed.
    let (xw_ex, xw_env) = call(
        &mut node,
        &cred,
        "filing.ingest",
        BTreeMap::from([
            ("record_kind".into(), JsonValue::string("admitted_legal_act")),
            ("subject".into(), JsonValue::string("bad-world-act")),
            ("payload".into(), jparse(&format!(r#"{{"actor":"a","role":"r","world":"sho.otherworld.1","at":100,"receipt":"{}","origin":"ingested"}}"#, h("xw")))),
        ]),
        None,
    );
    assert_eq!(xw_ex, ExitCode::Authorization, "{xw_env:?}");
    assert_eq!(jget(&xw_env, &["refusal", "code"]), &JsonValue::string("FPLINE-REF-305"));

    // Negative: duplicate immutable witness subject refused Conflict.
    let (dup_ex, _) = call(
        &mut node,
        &cred,
        "filing.ingest",
        BTreeMap::from([
            ("record_kind".into(), JsonValue::string("admitted_disclosure_policy")),
            ("subject".into(), JsonValue::string("pol-1")),
            ("payload".into(), jparse(&policy_json)),
        ]),
        None,
    );
    assert_eq!(dup_ex, ExitCode::Conflict);

    // 2. Shared annual 2025 span & filing act for BD-081 rev_cos::screen and BD-091 render_form6_p700.
    let ann = annual_period(2025, 0).unwrap();
    let (a_start, a_end) = (ann.start().unix_seconds(), ann.end().unix_seconds());
    let pub_ts = a_end + 10 * DAY;
    let cut_ts = pub_ts + 30 * DAY;
    let obs_pol = h("w20-obs-policy");
    let map_dig = h("w20-map-digest");

    let fact_act_json = format!(
        r#"{{"kind":"filing_act","issuer":{{"type":"transporter","id":"C001060"}},"instrument":{{"identity":"f6-2025","version":"original","locator":"form6/2025"}},"act":{{"actor":"filer","role":"officer","world":"{WORLD}","at":{pub_ts},"receipt":"{}","origin":"ingested"}},"payload":{{"type":"clause","locator":"form6/2025/cover","text_sha256":"{SOURCE_SHA}"}},"time":{{"act_time":{{"at":{pub_ts}}},"effective":{{"start":{a_start},"end":{a_end}}},"publication_time":{{"at":{pub_ts}}},"record_time":{{"source":"filing","observed_at":{pub_ts},"offset_bound":0}}}},"status":"filed","jurisdiction":"ica","provenance":{{"sources":["{SOURCE_SHA}"]}},"input_restrictions":[{{"kind":"source","id":"{SOURCE_SHA}","label":[],"rights":[]}}],"confidentiality":[],"rights":[],"available_to_decider":{{"at":{pub_ts}}}}}"#,
        h("f6-act")
    );
    ingest(&mut node, &cred, "admitted_legal_fact", "f6-act-2025", &fact_act_json);

    // Negative: caller-supplied invalidated_at_sequence is rejected (ledger-bound authority only).
    let bad_inv_json = format!(r#"{},"invalidated_at_sequence":1}}"#, fact_act_json.strip_suffix('}').unwrap());
    let (bi_ex, _) = call(
        &mut node,
        &cred,
        "filing.ingest",
        BTreeMap::from([
            ("record_kind".into(), JsonValue::string("admitted_legal_fact")),
            ("subject".into(), JsonValue::string("f6-act-forged-inv")),
            ("payload".into(), jparse(&bad_inv_json)),
        ]),
        None,
    );
    assert_eq!(bi_ex, ExitCode::Usage);

    // Negative: CEII-labeled legal fact is refused at ingest.
    let ceii_json = fact_act_json.replace(r#""confidentiality":[]"#, r#""confidentiality":[{"type":"ceii","id":"doc-1"}]"#);
    let (ceii_ex, ceii_env) = call(
        &mut node,
        &cred,
        "filing.ingest",
        BTreeMap::from([
            ("record_kind".into(), JsonValue::string("admitted_legal_fact")),
            ("subject".into(), JsonValue::string("f6-act-ceii")),
            ("payload".into(), jparse(&ceii_json)),
        ]),
        None,
    );
    assert_eq!(ceii_ex, ExitCode::Authorization, "{ceii_env:?}");

    let ingest_cell = |node: &mut ServiceNode, subj: &str, page: &str, line: &str, minor: i128| {
        let pj = format!(
            r#"{{"world":"{WORLD}","key":{{"cell":{{"respondent":"C001060","form":"6","period":{{"start":{a_start},"end":{a_end}}},"locator":{{"type":"page_line","page":"{page}","line":"{line}","column":"current-year"}}}},"vintage":"originally_filed"}},"filing_id":"f6-2025","filing_act_ref":"f6-act-2025","value":{{"type":"money","ccy":"USD","minor":"{minor}"}},"publication_time":{{"at":{pub_ts}}},"raw_token":"{minor}","source_sha256":"{SOURCE_SHA}","extraction":{{"parser":"xbrl","parser_version":"v1"}},"available_to_decider":{{"at":{pub_ts}}}}}"#
        );
        ingest(node, &cred, "admitted_filing_fact", subj, &pj);
    };
    let (p700_l1_id, _) = ingest(&mut node, &cred, "admitted_filing_fact", "p700-l1", &format!(
        r#"{{"world":"{WORLD}","key":{{"cell":{{"respondent":"C001060","form":"6","period":{{"start":{a_start},"end":{a_end}}},"locator":{{"type":"page_line","page":"700","line":"1","column":"current-year"}}}},"vintage":"originally_filed"}},"filing_id":"f6-2025","filing_act_ref":"f6-act-2025","value":{{"type":"money","ccy":"USD","minor":"30000"}},"publication_time":{{"at":{pub_ts}}},"raw_token":"30000","source_sha256":"{SOURCE_SHA}","extraction":{{"parser":"xbrl","parser_version":"v1"}},"available_to_decider":{{"at":{pub_ts}}}}}"#
    ));
    // Page 700 balanced COS lines: 1+2+3+4+7c+8 = 100_000 (USD $1,000.00), line 9 = 100_000, line 10 rev = 84_000.
    for (subj, line, val) in [
        ("p700-l2", "2", 20_000i128),
        ("p700-l3", "3", 5_000),
        ("p700-l4", "4", 5_000),
        ("p700-l7c", "7c", 25_000),
        ("p700-l8", "8", 15_000),
        ("p700-l9", "9", 100_000),
        ("p700-l10", "10", 84_000),
    ] {
        ingest_cell(&mut node, subj, "700", line, val);
    }
    // Wave-21: gas_volume / GasBase witness decodes cleanly via witness_codec.
    let gas_basis_dig = h("w21-gas-base");
    let gas_fact_json = format!(
        r#"{{"world":"{WORLD}","key":{{"cell":{{"respondent":"C001060","form":"2","period":{{"start":{a_start},"end":{a_end}}},"locator":{{"type":"page_line","page":"520","line":"16","column":"current-year"}}}},"vintage":"originally_filed"}},"filing_id":"f6-2025","filing_act_ref":"f6-act-2025","value":{{"type":"quantity","kind":"gas_volume","mantissa":"125000","scale":0,"basis":{{"id":"BASE-GAS-1473-60F-DRY","unit":"Mcf","definition":"gas","pressure_num":"1473","pressure_den":"100","pressure_unit":"psia","temp_num":"60","temp_den":"1","temp_unit":"f","water_basis":"dry","source_ref":"w21:gas-base","source_digest":"{gas_basis_dig}"}}}},"publication_time":{{"at":{pub_ts}}},"raw_token":"125000","source_sha256":"{SOURCE_SHA}","extraction":{{"parser":"xbrl","parser_version":"v1"}},"available_to_decider":{{"at":{pub_ts}}}}}"#
    );
    ingest(&mut node, &cred, "admitted_filing_fact", "f2-gas-l16", &gas_fact_json);
    ingest_cell(&mut node, "rev-neg-1", "detail", "neg-1", 84_000);

    // Negotiated tariff basis legal fact for rev_cos::screen.
    let neg_issued = a_start - DAY;
    let neg_lf_json = format!(
        r#"{{"kind":"tariff_record","issuer":{{"type":"transporter","id":"C001060"}},"instrument":{{"identity":"neg-1","version":"v1","locator":"synthetic/neg-1/clause"}},"act":{{"actor":"transporter","role":"officer","world":"{WORLD}","at":{neg_issued},"receipt":"{}","origin":"ingested"}},"payload":{{"type":"clause","locator":"synthetic/neg-1/clause","text_sha256":"{SOURCE_SHA}"}},"time":{{"act_time":{{"at":{neg_issued}}},"effective":{{"start":{a_start},"end":{a_end}}},"publication_time":{{"at":{neg_issued}}},"record_time":{{"source":"filing","observed_at":{neg_issued},"offset_bound":0}}}},"status":"final","jurisdiction":"ica","provenance":{{"sources":["{SOURCE_SHA}"]}},"input_restrictions":[{{"kind":"source","id":"{SOURCE_SHA}","label":[],"rights":[]}}],"confidentiality":[],"rights":[],"available_to_decider":{{"at":{neg_issued}}}}}"#,
        h("neg-1-act")
    );
    let (neg_lf_id, neg_wit) = ingest(&mut node, &cred, "admitted_legal_fact", "lf-neg-1", &neg_lf_json);

    let rev_cos_map_json = format!(
        r#"{{"id":"map-2025","mapping_digest":"{map_dig}","scope":{{"world":"{WORLD}","context":"CELL-FIL","principal":"{PRINCIPAL}","observation_policy":"{obs_pol}"}},"vintage_policy":{{"type":"latest_as_known_at","at":{cut_ts}}},"respondent":"C001060","calendar_year":2025,"reporting_utc_offset_seconds":0,"revenue":{{"cell":{{"respondent":"C001060","form":"6","period":{{"start":{a_start},"end":{a_end}}},"locator":{{"type":"page_line","page":"700","line":"10","column":"current-year"}}}},"extraction":{{"parser":"xbrl","parser_version":"v1"}},"source_sha256s":["{SOURCE_SHA}"]}},"filed_cos":{{"cell":{{"respondent":"C001060","form":"6","period":{{"start":{a_start},"end":{a_end}}},"locator":{{"type":"page_line","page":"700","line":"9","column":"current-year"}}}},"extraction":{{"parser":"xbrl","parser_version":"v1"}},"source_sha256s":["{SOURCE_SHA}"]}},"basis":[{{"id":"neg-1","handoff":{{"world":"{WORLD}","movement":{{"carrier":"C001060","origin":"orig","destination":"dest","tariff_item":"neg-1","customer_scope":{{"all_customers":"declared"}},"effective":{{"start":{a_start},"end":{a_end}}}}},"disposition":{{"type":"supported","kind":"negotiated"}},"evidence":[{{"original_tag":"negotiated","source_vintage":"v1","receipt":"rcpt_revcos","receipt_digest":"{neg_wit}","source_sha256":"{SOURCE_SHA}","locator":"synthetic/neg-1/clause","authority":{{"fact":"{neg_lf_id}","clause":"CLAUSE-neg-1","status":"operative"}}}}]}},"legal_sources":[{{"history_ref":"lf-neg-1","interval":{{"start":{a_start},"end":{a_end}}}}}],"clauses":[{{"clause":"CLAUSE-neg-1","fact_ref":"lf-neg-1","locator":"synthetic/neg-1/clause","text_sha256":"{SOURCE_SHA}"}}],"revenue":{{"cell":{{"respondent":"C001060","form":"6","period":{{"start":{a_start},"end":{a_end}}},"locator":{{"type":"page_line","page":"detail","line":"neg-1","column":"current-year"}}}},"extraction":{{"parser":"xbrl","parser_version":"v1"}},"source_sha256s":["{SOURCE_SHA}"]}}}}],"admission_restrictions":{{"rights":[{{"source":"{SOURCE_SHA}","terms":"{terms_dig}"}}]}},"available_to_decider":{{"at":{pub_ts}}}}}"#
    );
    ingest(&mut node, &cred, "admitted_rev_cos_mapping", "map-2025", &rev_cos_map_json);

    // Without mapping_id, rev_cos still refuses 272 RateBasisJoinMissing (no regression).
    let (no_map_ex, no_map_env) = call(
        &mut node,
        &cred,
        "ratebase.screen",
        BTreeMap::from([("recipe".into(), JsonValue::string("rev_cos"))]),
        None,
    );
    assert_eq!(no_map_ex, ExitCode::DomainLaw);
    assert_eq!(jget(&no_map_env, &["refusal", "code"]), &JsonValue::string("FPLINE-REF-272"));

    // ENGINE 1: Live rev_cos::screen -> Exact 84000/100000 = 21/25, ExplainedNonIndexed, screen-only.
    let (rc_ex, rc_env) = call(
        &mut node,
        &cred,
        "ratebase.screen",
        BTreeMap::from([
            ("recipe".into(), JsonValue::string("rev_cos")),
            ("mapping_id".into(), JsonValue::string("map-2025")),
            ("policy_id".into(), JsonValue::string("pol-1")),
            ("cut_unix_secs".into(), JsonValue::Number(cut_ts.to_string())),
            ("disclosure_use".into(), rev_use("internal", "internal-rev-cos")),
        ]),
        None,
    );
    assert_eq!(rc_ex, ExitCode::Ok, "rev_cos live failed: {rc_env:?}");
    assert_eq!(jget(&rc_env, &["data", "engine"]), &JsonValue::string("fpline-regscreen::rev_cos::screen"));
    assert_eq!(jget(&rc_env, &["data", "state"]), &JsonValue::string("ExplainedNonIndexed"));
    assert_eq!(jget(&rc_env, &["data", "ratio", "numerator"]), &JsonValue::string("21"));
    assert_eq!(jget(&rc_env, &["data", "ratio", "denominator"]), &JsonValue::string("25"));
    assert_eq!(jget(&rc_env, &["data", "status"]), &JsonValue::string("screen-only"));
    assert_eq!(jget(&rc_env, &["data", "coverage_available"]), &JsonValue::Bool(true));

    // Negative: external entitled venue on internal-only rev_cos engine refuses 380; public venue suppresses.
    let (rc_ext_ex, rc_ext_env) = call(
        &mut node,
        &cred,
        "ratebase.screen",
        BTreeMap::from([
            ("recipe".into(), JsonValue::string("rev_cos")),
            ("mapping_id".into(), JsonValue::string("map-2025")),
            ("policy_id".into(), JsonValue::string("pol-1")),
            ("cut_unix_secs".into(), JsonValue::Number(cut_ts.to_string())),
            ("disclosure_use".into(), rev_use("external", "ext-review")),
        ]),
        None,
    );
    assert_eq!(rc_ext_ex, ExitCode::Authorization, "{rc_ext_env:?}");
    assert_eq!(jget(&rc_ext_env, &["refusal", "code"]), &JsonValue::string("FPLINE-REF-380"));

    let (rc_pub_ex, _) = call(
        &mut node,
        &cred,
        "ratebase.screen",
        BTreeMap::from([
            ("recipe".into(), JsonValue::string("rev_cos")),
            ("mapping_id".into(), JsonValue::string("map-2025")),
            ("policy_id".into(), JsonValue::string("pol-1")),
            ("cut_unix_secs".into(), JsonValue::Number(cut_ts.to_string())),
            ("disclosure_use".into(), rev_use("public", "pub-web")),
        ]),
        None,
    );
    assert_ne!(rc_pub_ex, ExitCode::Ok);

    // Negative: unentitled outsider does not receive the internal-only rev_cos result.
    let (rc_out_ex, _) = call(
        &mut node,
        &outsider,
        "ratebase.screen",
        BTreeMap::from([
            ("recipe".into(), JsonValue::string("rev_cos")),
            ("mapping_id".into(), JsonValue::string("map-2025")),
            ("policy_id".into(), JsonValue::string("pol-1")),
            ("cut_unix_secs".into(), JsonValue::Number(cut_ts.to_string())),
        ]),
        None,
    );
    assert_ne!(rc_out_ex, ExitCode::Ok);

    // 3. Admit tariff movement & rollover witnesses for index year 2025 (engines 2 & 3).
    let prev_p = index_period(2024, 0).unwrap();
    let curr_p = index_period(2025, 0).unwrap();
    let (ps, pe) = (prev_p.start().unix_seconds(), prev_p.end().unix_seconds());
    let (cs, ce) = (curr_p.start().unix_seconds(), curr_p.end().unix_seconds());
    let m_adm = cs - DAY;
    let bbl_dig = h("w20-barrel");
    let denom = format!(r#"{{"id":"BASE-BBL-60F-GSV","unit":"bbl","definition":"liquid","liq_basis":"gsv_60f","source_ref":"w20:barrel","source_digest":"{bbl_dig}"}}"#);
    let mk_mov = |s: i64, e: i64| format!(r#"{{"carrier":"C001060","origin":"orig","destination":"dest","tariff_item":"ItemA","customer_scope":{{"specific":"committed"}},"effective":{{"start":{s},"end":{e}}}}}"#);
    let ingest_lf = |node: &mut ServiceNode, subj: &str, kind: &str, issuer: &str, payload: &str, s: i64, e: i64| {
        let at = s - 10 * DAY;
        let pubt = at + 1;
        let j = format!(
            r#"{{"kind":"{kind}","issuer":{issuer},"instrument":{{"identity":"{subj}","version":"v1","locator":"syn/{subj}/clause"}},"act":{{"actor":"iss","role":"owner","world":"{WORLD}","at":{at},"receipt":"{}","origin":"ingested"}},"payload":{payload},"time":{{"act_time":{{"at":{at}}},"effective":{{"start":{s},"end":{e}}},"publication_time":{{"at":{pubt}}},"record_time":{{"source":"filing","observed_at":{pubt},"offset_bound":0}}}},"status":"final","jurisdiction":"ica","provenance":{{"sources":["{SOURCE_SHA}"]}},"input_restrictions":[{{"kind":"source","id":"{SOURCE_SHA}","label":[],"rights":[]}}],"available_to_decider":{{"at":{pubt}}}}}"#,
            h(subj)
        );
        ingest(node, &cred, "admitted_legal_fact", subj, &j)
    };
    let rate_pay = |u: i128| format!(r#"{{"type":"rate","schedule":"sched","component":"comp","value":{{"ccy":"USD","mantissa":"{u}","scale":4,"kind":"liq_volume","basis_id":"BASE-BBL-60F-GSV"}}}}"#);
    let (pb_id, pb_w) = ingest_lf(&mut node, "prev-basis", "order", r#""ferc""#, &format!(r#"{{"type":"clause","locator":"syn/prev","text_sha256":"{SOURCE_SHA}"}}"#), ps, pe);
    let (cb_id, cb_w) = ingest_lf(&mut node, "curr-basis", "order", r#""ferc""#, &format!(r#"{{"type":"clause","locator":"syn/curr","text_sha256":"{SOURCE_SHA}"}}"#), cs, ce);
    ingest_lf(&mut node, "prior-ceil", "index_ceiling", r#"{"type":"transporter","id":"C001060"}"#, &rate_pay(10_000), ps, pe);
    ingest_lf(&mut node, "prior-rate", "rate_component", r#"{"type":"transporter","id":"C001060"}"#, &rate_pay(8_000), ps, pe);
    ingest_lf(&mut node, "prop-rate", "rate_component", r#"{"type":"transporter","id":"C001060"}"#, &rate_pay(8_000), cs, ce);
    ingest_lf(&mut node, "idx-notice", "notice", r#""ferc""#, &format!(r#"{{"type":"clause","locator":"syn/notice","text_sha256":"{SOURCE_SHA}"}}"#), cs, ce);

    let mk_basis = |subj: &str, lf_id: &str, wit: &str, s: i64, e: i64| {
        let b3 = lf_id.strip_prefix("lf_").unwrap();
        format!(r#"{{"handoff":{{"world":"{WORLD}","movement":{},"disposition":{{"type":"supported","kind":"index"}},"evidence":[{{"original_tag":"index","source_vintage":"v1","receipt":"rcpt_{subj}","receipt_digest":"{wit}","source_blake3":"{b3}","locator":"syn/{subj}/clause","authority":{{"fact":"{lf_id}","clause":"CLAUSE-basis","status":"operative"}}}}]}},"sources":[{{"history_ref":"{subj}","interval":{{"start":{s},"end":{e}}}}}]}}"#, mk_mov(s, e))
    };
    let mk_pref = |subj: &str, s: i64, e: i64| format!(r#"{{"movement":{},"source":{{"history_ref":"{subj}","interval":{{"start":{s},"end":{e}}}}},"schedule":"sched","component":"comp","denominator":{denom}}}"#, mk_mov(s, e));
    let mov_json = format!(
        r#"{{"basis":{},"seed":{{"type":"indexed","previous_basis":{},"prior_ceiling":{},"prior_rate":{}}},"proposed_rate":{},"notice":{{"source":{{"history_ref":"idx-notice","interval":{{"start":{cs},"end":{ce}}}}},"accession":"idx-notice","version":"v1","index_year":2025,"multiplier_mantissa":"1100000","multiplier_source_ref":"idx-notice/v1","available_to_decider":{{"at":{m_adm}}}}},"index_year":2025,"reporting_utc_offset_seconds":0,"available_to_decider":{{"at":{m_adm}}}}}"#,
        mk_basis("curr-basis", &cb_id, &cb_w, cs, ce),
        mk_basis("prev-basis", &pb_id, &pb_w, ps, pe),
        mk_pref("prior-ceil", ps, pe),
        mk_pref("prior-rate", ps, pe),
        mk_pref("prop-rate", cs, ce),
    );
    ingest(&mut node, &cred, "admitted_movement_spec", "mov-a", &mov_json);

    let rol_json = format!(
        r#"{{"population":"syn-pop","world":"{WORLD}","carrier":"C001060","index_year":2025,"reporting_utc_offset_seconds":0,"anchors":[{{"basis":{},"prior_ceiling":{},"filed_rate":{}}}],"available_to_decider":{{"at":{m_adm}}}}}"#,
        mk_basis("prev-basis", &pb_id, &pb_w, ps, pe),
        mk_pref("prior-ceil", ps, pe),
        mk_pref("prior-rate", ps, pe),
    );
    ingest(&mut node, &cred, "admitted_rollover_spec", "rol-2025", &rol_json);

    // ENGINE 2: Live assess_movement -> WithinCeiling / Unchanged (8_000 <= 10_000 * 1.1 = 11_000).
    let (mv_ex, mv_env) = call(
        &mut node,
        &cred,
        "tariff.ceiling",
        BTreeMap::from([
            ("movement_id".into(), JsonValue::string("mov-a")),
            ("policy_id".into(), JsonValue::string("pol-1")),
            ("cut_unix_secs".into(), JsonValue::Number(cut_ts.to_string())),
        ]),
        None,
    );
    assert_eq!(mv_ex, ExitCode::Ok, "assess_movement live failed: {mv_env:?}");
    assert_eq!(jget(&mv_env, &["data", "engine"]), &JsonValue::string("fpline-tariff::movement::assess_movement"));
    assert_eq!(jget(&mv_env, &["data", "comparison"]), &JsonValue::string("WithinCeiling"));
    assert_eq!(jget(&mv_env, &["data", "change"]), &JsonValue::string("Unchanged"));

    // Negative: cut before admission availability refuses 208 AvailabilityLookahead.
    let (la_ex, la_env) = call(
        &mut node,
        &cred,
        "tariff.ceiling",
        BTreeMap::from([
            ("movement_id".into(), JsonValue::string("mov-a")),
            ("policy_id".into(), JsonValue::string("pol-1")),
            ("cut_unix_secs".into(), JsonValue::Number((m_adm - 10).to_string())),
        ]),
        None,
    );
    assert_eq!(la_ex, ExitCode::DomainLaw, "{la_env:?}");
    assert_eq!(jget(&la_env, &["refusal", "code"]), &JsonValue::string("FPLINE-REF-208"));

    // ENGINE 3: Live freeze_rollover_inventory + reconcile_rollover.
    let (rl_ex, rl_env) = call(
        &mut node,
        &cred,
        "tariff.ceiling",
        BTreeMap::from([
            ("rollover_id".into(), JsonValue::string("rol-2025")),
            ("policy_id".into(), JsonValue::string("pol-1")),
            ("cut_unix_secs".into(), JsonValue::Number(cut_ts.to_string())),
            ("reconcile_movement_ids".into(), JsonValue::Array(vec![JsonValue::string("mov-a")])),
        ]),
        None,
    );
    assert_eq!(rl_ex, ExitCode::Ok, "rollover live failed: {rl_env:?}");
    assert_eq!(jget(&rl_env, &["data", "engine"]), &JsonValue::string("fpline-tariff::rollover"));
    assert_eq!(jget(&rl_env, &["data", "anchor_count"]), &JsonValue::unsigned(1));
    assert_eq!(jget(&rl_env, &["data", "reconciled", "declared_baseline"]), &JsonValue::unsigned(1));
    assert_eq!(jget(&rl_env, &["data", "reconciled", "assessed_at_boundary"]), &JsonValue::unsigned(1));
    assert_eq!(jget(&rl_env, &["data", "reconciled", "missing_at_boundary"]), &JsonValue::unsigned(0));

    // 4. Admit Page 700 rules & render live Form 6 Page 700 draft via stamp.draft.prepare (engine 4).
    let bindings_json: Vec<String> = Page700Line::ALL
        .iter()
        .map(|l| {
            let lc = l.printed_line();
            format!(r#"{{"line":"{lc}","cell":{{"respondent":"C001060","form":"6","period":{{"start":{a_start},"end":{a_end}}},"locator":{{"type":"page_line","page":"700","line":"{lc}","column":"current-year"}}}},"extraction":{{"parser":"xbrl","parser_version":"v1"}}}}"#)
        })
        .collect();
    let p700_json = format!(
        r#"{{"filing_spec":{{"id":"fsp_form6_2025","form":"6","form_year":2025,"rule_citation":"18 CFR 357.2","edition_date":"2025-01-01","filer_test":"interstate oil carrier","due_date_rule":"April 18","renderer_version":"0.1.0","concept_map_version":"2025-v0","concept_map_sha256":"{CONCEPT_SHA}"}},"rules_version":"p700-v1","construction":"cos-p700","mapping_digest":"{map_dig}","scope":{{"world":"{WORLD}","context":"CELL-FIL","principal":"{PRINCIPAL}","observation_policy":"{obs_pol}"}},"vintage_policy":{{"type":"latest_as_known_at","at":{cut_ts}}},"respondent":"C001060","calendar_year":2025,"reporting_utc_offset_seconds":0,"bindings":[{}],"available_to_decider":{{"at":{pub_ts}}}}}"#,
        bindings_json.join(",")
    );
    ingest(&mut node, &cred, "admitted_p700_rules", "p700-2025", &p700_json);

    let stamp_key = format!("fpline1:{WORLD}:stamp:C001060:p700-2025:FY2025:g0");
    let stamp_args = BTreeMap::from([
        ("rules_id".into(), JsonValue::string("p700-2025")),
        ("policy_id".into(), JsonValue::string("pol-1")),
        ("cut_unix_secs".into(), JsonValue::Number(cut_ts.to_string())),
    ]);
    // Missing key refused 201 Usage.
    let (sk_ex, _) = call(&mut node, &cred, "stamp.draft.prepare", stamp_args.clone(), None);
    assert_eq!(sk_ex, ExitCode::Usage);

    // ENGINE 4: Live render_form6_p700 -> screen-only, computed == filed == 100_000, residual == 0, all 10 flags false.
    let (st_ex, st_env) = call(&mut node, &cred, "stamp.draft.prepare", stamp_args.clone(), Some(&stamp_key));
    assert_eq!(st_ex, ExitCode::Ok, "stamp.draft.prepare failed: {st_env:?}");
    let sd = jget(&st_env, &["data"]);
    assert_eq!(jget(sd, &["engine"]), &JsonValue::string("fpline-stamp::render_form6_p700"));
    assert!(jget(sd, &["draft_id"]).as_str().is_some_and(|id| id.starts_with("drf_")), "{sd:?}");
    let draft_id = jget(sd, &["draft_id"]).as_str().unwrap().to_owned();
    assert!(jget(sd, &["draft_bytes_cas_root"]).as_str().is_some_and(|h| h.len() == 64), "{sd:?}");
    assert_eq!(jget(sd, &["assurance_disposition"]), &JsonValue::string("screen-only"));
    assert_eq!(jget(sd, &["computed_total_cos_minor"]), &JsonValue::string("100000"));
    assert_eq!(jget(sd, &["filed_total_cos_minor"]), &JsonValue::string("100000"));
    assert_eq!(jget(sd, &["cos_residual_minor"]), &JsonValue::string("0"));
    assert_eq!(jget(sd, &["gap_count"]), &JsonValue::unsigned(0));
    let JsonValue::Object(flags_map) = jget(sd, &["flags"]) else { panic!("flags object") };
    assert_eq!(flags_map.len(), 10);
    assert!(flags_map.values().all(|v| v == &JsonValue::Bool(false)));

    // Replay returns already_prepared; mutated payload with same key refuses 560 KeyConflict.
    let (rep_ex, rep_env) = call(&mut node, &cred, "stamp.draft.prepare", stamp_args.clone(), Some(&stamp_key));
    assert_eq!(rep_ex, ExitCode::Ok);
    assert_eq!(jget(&rep_env, &["data", "already_prepared"]), &JsonValue::Bool(true));
    let mut mut_args = stamp_args.clone();
    mut_args.insert("audience".into(), JsonValue::string("public"));
    let (cf_ex, cf_env) = call(&mut node, &cred, "stamp.draft.prepare", mut_args, Some(&stamp_key));
    assert_eq!(cf_ex, ExitCode::Conflict, "{cf_env:?}");
    assert_eq!(jget(&cf_env, &["refusal", "code"]), &JsonValue::string("FPLINE-REF-560"));

    // Negative: non-GAAP label rejected 796 NonGaapUnreconciled.
    let mut ng_args = stamp_args.clone();
    ng_args.insert("non_gaap_labels".into(), JsonValue::Array(vec![JsonValue::string("Adjusted EBITDA")]));
    let (ng_ex, ng_env) = call(&mut node, &cred, "stamp.draft.prepare", ng_args, Some(&format!("fpline1:{WORLD}:stamp:C001060:ng:FY2025:g0")));
    assert_eq!(ng_ex, ExitCode::DomainLaw, "{ng_env:?}");
    assert_eq!(jget(&ng_env, &["refusal", "code"]), &JsonValue::string("FPLINE-REF-796"));

    // Negative: plug_overrides rejected 107 PlugForbidden (newly wired CrossScheduleInputs).
    let mut plug_args = stamp_args.clone();
    plug_args.insert("plug_overrides".into(), jparse(r#"{"1":"500"}"#));
    let (pl_ex, pl_env) = call(&mut node, &cred, "stamp.draft.prepare", plug_args, Some(&format!("fpline1:{WORLD}:stamp:C001060:plug:FY2025:g0")));
    assert_eq!(pl_ex, ExitCode::DomainLaw, "{pl_env:?}");
    assert_eq!(jget(&pl_env, &["refusal", "code"]), &JsonValue::string("FPLINE-REF-107"));

    // Negative: public audience with pipeline_label rejected 346 RealPipelineNamed.
    let mut pub_args = stamp_args.clone();
    pub_args.insert("audience".into(), JsonValue::string("public"));
    pub_args.insert("pipeline_label".into(), JsonValue::string("Keystone Pipeline"));
    let (pn_ex, pn_env) = call(&mut node, &cred, "stamp.draft.prepare", pub_args, Some(&format!("fpline1:{WORLD}:stamp:C001060:pub:FY2025:g0")));
    assert_eq!(pn_ex, ExitCode::Authorization, "{pn_env:?}");
    assert_eq!(jget(&pn_env, &["refusal", "code"]), &JsonValue::string("FPLINE-REF-346"));

    // Wave-21: explain.id and lane.show resolve drf_, lf_, and admitted ff_ under OperatorRead & public suppression walls.
    let pub_only = node.sessions_mut().issue("pub-only-w21", BTreeSet::from([ServiceRoleCap::PublicRead]), CallerSurface::InteractiveHuman, "fplined", 1_000);
    for (id, exp_kind) in [(&draft_id, "stamp_draft"), (&neg_lf_id, "legal_fact"), (&p700_l1_id, "filing_fact")] {
        let (ex_ok, env_ok) = call(&mut node, &cred, "explain.id", BTreeMap::from([("id".into(), JsonValue::string(id))]), None);
        assert_eq!(ex_ok, ExitCode::Ok, "explain.id {id} failed: {env_ok:?}");
        assert_eq!(jget(&env_ok, &["data", "kind"]), &JsonValue::string(exp_kind));
        let (ex_no, _) = call(&mut node, &pub_only, "explain.id", BTreeMap::from([("id".into(), JsonValue::string(id))]), None);
        assert_ne!(ex_no, ExitCode::Ok);
        let (ln_ok, ln_env) = call(&mut node, &cred, "lane.show", BTreeMap::from([("id".into(), JsonValue::string(id))]), None);
        assert_eq!(ln_ok, ExitCode::Ok, "lane.show {id} failed: {ln_env:?}");
        assert_eq!(jget(&ln_env, &["data", "projection"]), &JsonValue::string("visible"));
        assert_eq!(jget(&ln_env, &["data", "object_kind"]), &JsonValue::string(exp_kind));
        let (ln_pub, ln_pub_env) = call(&mut node, &cred, "lane.show", BTreeMap::from([("id".into(), JsonValue::string(id)), ("venue".into(), JsonValue::string("public"))]), None);
        assert_eq!(ln_pub, ExitCode::Ok);
        assert_eq!(jget(&ln_pub_env, &["data", "projection"]), &JsonValue::string("not_found"));
    }

    // Wave-21: replay.verify validates all witness.* deltas and stamp.draft CAS blobs + canonical bytes digest.
    let (rv_ex, rv_env) = call(&mut node, &cred, "replay.verify", BTreeMap::new(), None);
    assert_eq!(rv_ex, ExitCode::Ok, "replay.verify failed: {rv_env:?}");
    assert_eq!(jget(&rv_env, &["data", "verified"]), &JsonValue::Bool(true));
    let w_cnt = match jget(&rv_env, &["data", "witness_records_verified"]) {
        JsonValue::Number(s) => s.parse::<u64>().unwrap_or(0),
        _ => 0,
    };
    assert!(w_cnt >= 18, "{rv_env:?}");
    assert_eq!(jget(&rv_env, &["data", "stamp_drafts_verified"]), &JsonValue::unsigned(1));

    // Wave-21: Gym/Sim world refuses stamp.draft.prepare with 305 WorldMismatch (modes S/L only).
    let sim_dir = temp_dir("sim-stamp");
    let sim_world = WorldId::parse("sim.w7kq2ma.000f7fff").unwrap();
    let mut sim_node = ServiceNode::open(ProcessRole::Daemon, &sim_dir, sim_world, [0x43; 32], Some(WORDING_TOML)).expect("open sim");
    let sim_cred = sim_node.sessions_mut().issue(PRINCIPAL, all_roles(), CallerSurface::InteractiveHuman, "fplined", 1_000);
    let (sim_ex, sim_env) = call(&mut sim_node, &sim_cred, "stamp.draft.prepare", stamp_args, Some("fpline1:sim.w7kq2ma.000f7fff:stamp:C001060:p700-2025:FY2025:g0"));
    assert_eq!(sim_ex, ExitCode::Authorization, "{sim_env:?}");
    assert_eq!(jget(&sim_env, &["refusal", "code"]), &JsonValue::string("FPLINE-REF-305"));
    let _ = fs::remove_dir_all(&sim_dir);

    // 5. Reopen ServiceNode from disk and verify witness replay from persisted CELL-FIL + CAS succeeds identically!
    drop(node);
    let mut node2 = ServiceNode::open(ProcessRole::Daemon, &dir, world, [0x42; 32], Some(WORDING_TOML))
        .expect("reopen daemon");
    let cred2 = node2.sessions_mut().issue(PRINCIPAL, all_roles(), CallerSurface::InteractiveHuman, "fplined", 1_000);
    let rc_anchor = jget(&rc_env, &["anchor"]).clone();
    let (rc2_ex, rc2_env) = call(
        &mut node2,
        &cred2,
        "ratebase.screen",
        BTreeMap::from([
            ("recipe".into(), JsonValue::string("rev_cos")),
            ("mapping_id".into(), JsonValue::string("map-2025")),
            ("policy_id".into(), JsonValue::string("pol-1")),
            ("as_of".into(), rc_anchor.clone()),
            ("cut_unix_secs".into(), JsonValue::Number(cut_ts.to_string())),
            ("disclosure_use".into(), rev_use("internal", "internal-rev-cos")),
        ]),
        None,
    );
    assert_eq!(rc2_ex, ExitCode::Ok, "post-restart rev_cos failed: {rc2_env:?}");
    assert_eq!(jget(&rc2_env, &["anchor"]), &rc_anchor);
    assert_eq!(jget(&rc2_env, &["data", "fingerprint"]), jget(&rc_env, &["data", "fingerprint"]));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn wave21_live_xbrl_instance_extraction_projection_and_replay() {
    use fpline_xbrl::sha256::sha256_bytes;
    use fpline_xbrl::taxonomy::{PinnedResource, PinnedTaxonomyPackage, package_manifest_sha256};

    let dir = temp_dir("xbrl");
    let world = WorldId::parse(WORLD).unwrap();
    let mut node = ServiceNode::open(ProcessRole::Daemon, &dir, world, [0x44; 32], Some(WORDING_TOML)).expect("open");
    let cred = node.sessions_mut().issue(PRINCIPAL, all_roles(), CallerSurface::InteractiveHuman, "fplined", 1_000);

    let entry = "https://example.invalid/w21.xsd";
    let schema = r#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:xbrli="http://www.xbrl.org/2003/instance" xmlns:t="urn:w21" targetNamespace="urn:w21"><xs:element name="Receipts" type="xbrli:decimalItemType" substitutionGroup="xbrli:item" xbrli:periodType="duration" nillable="true"/></xs:schema>"#;
    let res = [PinnedResource { uri: entry, bytes: schema.as_bytes(), sha256: sha256_bytes(schema.as_bytes()) }];
    let pkg = PinnedTaxonomyPackage { package_id: "w21-pkg", version: "2025", entrypoint: entry, resources: &res, package_sha256: [0; 32] };
    let pkg_sha = package_manifest_sha256(&pkg).unwrap();
    let entry_sha = sha256_bytes(schema.as_bytes());
    let hx = |b: [u8; 32]| b.iter().map(|x| format!("{x:02x}")).collect::<String>();
    let cmap = format!(
        "schema_version = 1\nid = \"w21-map\"\npackage_id = \"w21-pkg\"\ntaxonomy_version = \"2025\"\nentrypoint = \"{entry}\"\npackage_sha256 = \"sha256:{}\"\nentrypoint_sha256 = \"sha256:{}\"\neffective_from = \"2025-01-01\"\neffective_to = \"2026-01-01\"\n\n[[concepts]]\nid = \"receipts\"\nform = \"2\"\npage = \"520\"\nline = \"16\"\ncolumn = \"current\"\nperiod = \"current\"\nrequired = true\ncollected = true\nconcept = \"{{urn:w21}}Receipts\"\ndeclared_type = \"{{http://www.xbrl.org/2003/instance}}decimalItemType\"\ntransform = \"decimal\"\nunit = {{ measures = [\"{{urn:w21}}Dth\"], output = \"Dth\", basis = \"BTU-IT\" }}\ndimensions = []\nauthority = \"synthetic:w21\"\n",
        hx(pkg_sha), hx(entry_sha),
    );
    let xbrl = format!(
        r#"<xbrli:xbrl xmlns:xbrli="http://www.xbrl.org/2003/instance" xmlns:link="http://www.xbrl.org/2003/linkbase" xmlns:xlink="http://www.w3.org/1999/xlink" xmlns:t="urn:w21"><link:schemaRef xlink:type="simple" xlink:href="{entry}"/><xbrli:context id="c1"><xbrli:entity><xbrli:identifier scheme="urn:w21:entity">C001060</xbrli:identifier></xbrli:entity><xbrli:period><xbrli:startDate>2025-01-01</xbrli:startDate><xbrli:endDate>2025-12-31</xbrli:endDate></xbrli:period></xbrli:context><xbrli:unit id="u1"><xbrli:measure>t:Dth</xbrli:measure></xbrli:unit><t:Receipts contextRef="c1" unitRef="u1" decimals="0">425000</t:Receipts></xbrli:xbrl>"#
    );
    let tax_pkg = JsonValue::Object(BTreeMap::from([
        ("package_id".into(), JsonValue::string("w21-pkg")),
        ("version".into(), JsonValue::string("2025")),
        ("entrypoint".into(), JsonValue::string(entry)),
        ("resources".into(), JsonValue::Array(vec![JsonValue::Object(BTreeMap::from([
            ("uri".into(), JsonValue::string(entry)),
            ("xml".into(), JsonValue::string(schema)),
        ]))])),
    ]));
    let req_obj = jparse(r#"{"form":"2","entity_scheme":"urn:w21:entity","entity_identifier":"C001060","effective_on":"2025-07-01","periods":{"current":{"start":"2025-01-01","end":"2025-12-31"}}}"#);

    let (ex, env) = call(
        &mut node,
        &cred,
        "filing.ingest",
        BTreeMap::from([
            ("record_kind".into(), JsonValue::string("xbrl_instance")),
            ("raw_xbrl".into(), JsonValue::string(&xbrl)),
            ("concept_map_toml".into(), JsonValue::string(&cmap)),
            ("taxonomy_package".into(), tax_pkg.clone()),
            ("request".into(), req_obj.clone()),
            ("require_complete".into(), JsonValue::Bool(true)),
        ]),
        Some(&format!("fpline1:{WORLD}:raw:w21:xbrl1:FY2025:g0")),
    );
    assert_eq!(ex, ExitCode::Ok, "xbrl_instance ingest failed: {env:?}");
    assert_eq!(jget(&env, &["data", "engine"]), &JsonValue::string("fpline-filing::extract::extract_xbrl_with_limits"));
    assert_eq!(jget(&env, &["data", "projected_fact_count"]), &JsonValue::unsigned(1));
    let JsonValue::Array(fids) = jget(&env, &["data", "projected_fact_ids"]) else { panic!("fact ids") };
    let fid = fids[0].as_str().unwrap().to_owned();
    assert!(fid.starts_with("ff_"));

    // Extracted fact is live in explain.id and passes replay.verify!
    let (ex_e, env_e) = call(&mut node, &cred, "explain.id", BTreeMap::from([("id".into(), JsonValue::string(&fid))]), None);
    assert_eq!(ex_e, ExitCode::Ok, "{env_e:?}");
    assert_eq!(jget(&env_e, &["data", "company_id"]), &JsonValue::string("C001060"));
    let (rv_ex, rv_env) = call(&mut node, &cred, "replay.verify", BTreeMap::new(), None);
    assert_eq!(rv_ex, ExitCode::Ok, "replay.verify after xbrl_instance failed: {rv_env:?}");
    assert_eq!(jget(&rv_env, &["data", "verified"]), &JsonValue::Bool(true));

    // Negative: wrong expected_sha256 refuses 247 SourceDigestMismatch.
    let (bad_ex, bad_env) = call(
        &mut node,
        &cred,
        "filing.ingest",
        BTreeMap::from([
            ("record_kind".into(), JsonValue::string("xbrl_instance")),
            ("raw_xbrl".into(), JsonValue::string(&xbrl)),
            ("expected_sha256".into(), JsonValue::string(SOURCE_SHA)),
            ("concept_map_toml".into(), JsonValue::string(&cmap)),
            ("taxonomy_package".into(), tax_pkg.clone()),
            ("request".into(), req_obj.clone()),
        ]),
        None,
    );
    assert_eq!(bad_ex, ExitCode::DomainLaw, "{bad_env:?}");
    assert_eq!(jget(&bad_env, &["refusal", "code"]), &JsonValue::string("FPLINE-REF-247"));

    // Negative: decimal with scale > 6 (DEFAULT_AMOUNT_SCALE) is refused BEFORE CAS/ledger write (zero projection poisoning).
    let xbrl_hi_scale = xbrl.replace(">425000<", ">425.1234567<").replace("decimals=\"0\"", "decimals=\"7\"");
    let (sc_ex, sc_env) = call(
        &mut node,
        &cred,
        "filing.ingest",
        BTreeMap::from([
            ("record_kind".into(), JsonValue::string("xbrl_instance")),
            ("raw_xbrl".into(), JsonValue::string(&xbrl_hi_scale)),
            ("concept_map_toml".into(), JsonValue::string(&cmap)),
            ("taxonomy_package".into(), tax_pkg),
            ("request".into(), req_obj),
        ]),
        None,
    );
    assert_eq!(sc_ex, ExitCode::DomainLaw, "scale>6 must refuse cleanly: {sc_env:?}");
    assert_eq!(jget(&sc_env, &["refusal", "code"]), &JsonValue::string("FPLINE-REF-101"));
    let (rv2_ex, rv2_env) = call(&mut node, &cred, "replay.verify", BTreeMap::new(), None);
    assert_eq!(rv2_ex, ExitCode::Ok, "replay.verify must remain healthy after scale>6 refusal: {rv2_env:?}");

    let _ = fs::remove_dir_all(&dir);
}
