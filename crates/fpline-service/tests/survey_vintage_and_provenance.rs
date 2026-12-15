//! End-to-end daemon tests for wired `BD-051` (`survey.vintage.{list,diff,get}`) and
//! `BD-051`/`BD-099` (`survey.provenance.show`) live service verbs.
#![cfg(feature = "m0")]

use std::collections::{BTreeMap, BTreeSet};
use std::time::{SystemTime, UNIX_EPOCH};

use fpline_core::hash::hash;
use fpline_core::{DeploymentId, Opid, WorldId};
use fpline_envelope::{ExitCode, JsonValue};
use fpline_service::{
    CallerSurface, ProcessRole, ServiceNode, ServiceReply, ServiceRequest, ServiceRoleCap,
    SessionCredential,
};

fn setup() -> (ServiceNode, SessionCredential, SessionCredential) {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "fpline-survey-vintage-prov-{}-{nanos}",
        std::process::id()
    ));
    let world = WorldId::ShadowOperator {
        deployment: DeploymentId::new("svint").unwrap(),
        opid: Opid::new(1).unwrap(),
    };
    let mut node = ServiceNode::open(ProcessRole::Daemon, &dir, world, [73; 32], None).unwrap();
    let op_cred = node.sessions_mut().issue(
        "operator-harvester",
        BTreeSet::from([
            ServiceRoleCap::PublicRead,
            ServiceRoleCap::OperatorRead,
            ServiceRoleCap::Harvester,
            ServiceRoleCap::FilingWrite,
        ]),
        CallerSurface::InteractiveHuman,
        "fplined",
        501,
    );
    let pub_cred = node.sessions_mut().issue(
        "public-reader",
        BTreeSet::from([ServiceRoleCap::PublicRead]),
        CallerSurface::InteractiveHuman,
        "fplined",
        502,
    );
    (node, op_cred, pub_cred)
}

fn dispatch(
    node: &mut ServiceNode,
    cred: &SessionCredential,
    uid: u32,
    verb: &str,
    args: BTreeMap<String, JsonValue>,
    idem: Option<&str>,
) -> ServiceReply {
    node.dispatch(ServiceRequest {
        credential: cred.clone(),
        peer_uid: uid,
        audience: "fplined".into(),
        verb: verb.into(),
        args,
        idempotency_key: idem.map(str::to_owned),
    })
}

fn make_fact_json(
    source_key: &str,
    schedule: &str,
    vintage_id: &str,
    is_original: bool,
    pub_avail_earliest: Option<i64>,
    pub_avail_latest: Option<i64>,
    admission_seq: u64,
    evidence_class: &str,
    schema_fp_seed: &[u8],
    value: &str,
    with_provenance: bool,
) -> JsonValue {
    let mut m = BTreeMap::from([
        ("source_key".into(), JsonValue::string(source_key)),
        ("respondent_id".into(), JsonValue::string("C000640")),
        ("schedule".into(), JsonValue::string(schedule)),
        ("concept_or_line".into(), JsonValue::string("line_1")),
        ("period_key".into(), JsonValue::string("FY2025")),
        ("vintage_id".into(), JsonValue::string(vintage_id)),
        ("is_original".into(), JsonValue::Bool(is_original)),
        (
            "reporting_interval".into(),
            JsonValue::Object(BTreeMap::from([
                ("start_unix_secs".into(), JsonValue::Number("1735689600".into())),
                ("end_unix_secs".into(), JsonValue::Number("1767225599".into())),
            ])),
        ),
        (
            "retrieved_at_unix_secs".into(),
            JsonValue::Number(pub_avail_latest.unwrap_or(1_776_000_000).to_string()),
        ),
        (
            "admission".into(),
            {
                let mut adm = BTreeMap::from([
                    ("parser_id".into(), JsonValue::string("ferc.xbrl")),
                    ("parser_version".into(), JsonValue::string("1.0.0")),
                    ("admission_seq".into(), JsonValue::unsigned(admission_seq)),
                    ("anchor_id".into(), JsonValue::string("anc_0000000000000001")),
                ]);
                if let (Some(e), Some(l)) = (pub_avail_earliest, pub_avail_latest) {
                    adm.insert(
                        "available_to_decider".into(),
                        JsonValue::Object(BTreeMap::from([
                            ("earliest_unix_secs".into(), JsonValue::Number(e.to_string())),
                            ("latest_unix_secs".into(), JsonValue::Number(l.to_string())),
                        ])),
                    );
                }
                JsonValue::Object(adm)
            },
        ),
        ("evidence_class".into(), JsonValue::string(evidence_class)),
        (
            "schema_fingerprint".into(),
            JsonValue::string(hash(schema_fp_seed).to_hex()),
        ),
        (
            "disposition".into(),
            JsonValue::Object(BTreeMap::from([
                ("kind".into(), JsonValue::string("value")),
                ("raw_token".into(), JsonValue::string(value)),
                ("unit".into(), JsonValue::string("Dth")),
                ("canonical_value".into(), JsonValue::string(value)),
            ])),
        ),
    ]);
    if let (Some(e), Some(l)) = (pub_avail_earliest, pub_avail_latest) {
        m.insert(
            "public_availability".into(),
            JsonValue::Object(BTreeMap::from([
                ("earliest_unix_secs".into(), JsonValue::Number(e.to_string())),
                ("latest_unix_secs".into(), JsonValue::Number(l.to_string())),
            ])),
        );
    }
    if with_provenance {
        m.insert(
            "provenance".into(),
            JsonValue::Object(BTreeMap::from([
                ("raw_sha256".into(), JsonValue::string(hash(b"raw-sha256").to_hex())),
                ("cas_blake3".into(), JsonValue::string(hash(b"cas-blake3").to_hex())),
                (
                    "harvest_receipt_digest".into(),
                    JsonValue::string(hash(b"receipt").to_hex()),
                ),
                ("parser_id".into(), JsonValue::string("ferc.xbrl")),
                ("parser_version".into(), JsonValue::string("1.0.0")),
                ("locator".into(), JsonValue::string("ferc:form2/p521/l1")),
                ("raw_token".into(), JsonValue::string(value)),
                ("unit".into(), JsonValue::string("Dth")),
            ])),
        );
    }
    JsonValue::Object(m)
}

#[test]
fn manual_source_declarations_cannot_override_key_or_origin_restrictions() {
    let (mut node, op, reader) = setup();
    let before = node.ledger().head(fpline_ledger::ContextId::CellSrc).seq;
    let key = "fpline1:sho.svint.1:raw:manual:origin:202601:g0";
    let register = |node: &mut ServiceNode, source: &str, locator: &str| {
        dispatch(node, &op, 501, "survey.raw.register", BTreeMap::from([
            ("source_key".into(), JsonValue::string(source)),
            ("locator".into(), JsonValue::string(locator)),
            ("host_class".into(), JsonValue::string("federal_bulk")),
            ("requires_api_key".into(), JsonValue::Bool(false)),
            ("terms_resolved".into(), JsonValue::Bool(true)),
            ("raw_text".into(), JsonValue::string("manual comparison bytes")),
        ]), Some(key))
    };
    for (source, locator) in [
        ("EIA.API_V2", "https://example.invalid/transfer"),
        ("ferc.data_api", "https://example.invalid/archive"),
        ("eia.bulk", "https://api.eia.gov/v2/gas"),
        ("ferc.ecollection", "https://api.data.ferc.gov/v1/dataset/45/details"),
        ("alias", "https://ebb.tceconnects.com/infopost/archive"),
        ("alias", "https://tcplus.com/GTN/OAC"),
        ("alias", "https://api.eia.gov@example.invalid/data"),
    ] {
        let refusal = register(&mut node, source, locator);
        assert_eq!(refusal.envelope.refusal().unwrap().code(), 340, "{source} {locator}");
        assert_eq!(node.ledger().head(fpline_ledger::ContextId::CellSrc).seq, before);
    }
    // An independent keyless manual source can still use the same key.
    let good = register(&mut node, "eia.bulk", "https://example.invalid/bulk/archive.zip");
    assert_eq!(good.exit, ExitCode::Ok, "{}", good.human);
    let read = dispatch(&mut node, &reader, 502, "survey.raw.get", BTreeMap::from([
        ("raw_id".into(), good.envelope.data()["raw_sha256"].clone()),
    ]), None);
    assert_eq!(read.envelope.data()["raw_utf8"], JsonValue::string("manual comparison bytes"));
}

#[test]
fn raw_hash_lookup_and_paged_reads_share_the_retained_receipt() {
    let (mut node, op, reader) = setup();
    let before = dispatch(&mut node, &op, 501, "anchor.show", BTreeMap::new(), None)
        .envelope.data()["anchor_id"].clone();
    let input = "00c3a9ff7f0102";
    // Independently computed over seven binary bytes, including an invalid UTF-8 byte.
    let sha = "192dad5c12e03621e0dcb3e295372a920e60a99a3428cddc6b5bb0ecc07e4485";
    let reg = dispatch(&mut node, &op, 501, "survey.raw.register", BTreeMap::from([
        ("source_key".into(), JsonValue::string("ferc.ecollection")),
        ("locator".into(), JsonValue::string("https://example.invalid/raw/binary")),
        ("terms_resolved".into(), JsonValue::Bool(true)),
        ("raw_hex".into(), JsonValue::string(input)),
    ]), Some("fpline1:sho.svint.1:raw:ferc:bin:202601:g0"));
    assert_eq!(reg.exit, ExitCode::Ok, "{}", reg.human);
    let receipt = reg.envelope.data();
    assert_eq!(receipt["raw_sha256"], JsonValue::string(sha));
    let anchor = JsonValue::string(reg.envelope.anchor().unwrap());
    let select = || BTreeMap::from([("raw_id".to_owned(), JsonValue::string(sha))]);
    let read = |node: &mut ServiceNode, args| dispatch(node, &reader, 502, "survey.raw.get", args, None);
    let full = read(&mut node, select());
    assert_eq!(full.exit, ExitCode::Ok, "{}", full.human);
    let data = full.envelope.data();
    assert_eq!(data["raw_id"], receipt["raw_id"]);
    assert_eq!(data["raw_hex"], JsonValue::string(input));
    assert_eq!(data["raw_utf8"], JsonValue::Null);
    assert_eq!(data["bytes"], JsonValue::unsigned(7));
    let prov = dispatch(&mut node, &reader, 502, "survey.provenance.show", BTreeMap::from([
        ("fact_id".into(), JsonValue::string(format!("sha256:{}", sha.to_ascii_uppercase()))),
    ]), None);
    assert_eq!(prov.exit, ExitCode::Ok);
    assert_eq!(prov.envelope.data()["batch_digest"], data["batch_digest"]);
    assert_eq!(prov.envelope.data()["cas_blake3"], receipt["cas_root"]);
    assert!(!prov.envelope.data().contains_key("raw_hex"));
    let mut collected = String::new();
    for (offset, count, next) in [(0, 3, 3), (3, 3, 6), (6, 1, 0)] {
        let mut args = select();
        args.insert("as_of".into(), anchor.clone());
        args.insert("byte_offset".into(), JsonValue::unsigned(offset));
        args.insert("limit".into(), JsonValue::unsigned(3));
        if offset == 3 {
            args.insert("raw_id".into(), receipt["raw_id"].clone());
            args.insert("expected_sha256".into(), JsonValue::string(sha));
        }
        let page = read(&mut node, args);
        assert_eq!(page.exit, ExitCode::Ok, "{}", page.human);
        let p = page.envelope.data();
        assert_eq!(page.envelope.anchor(), reg.envelope.anchor());
        assert_eq!(p["bytes"], JsonValue::unsigned(7));
        assert_eq!(p["raw_sha256"], JsonValue::string(sha));
        assert_eq!(p["page_bytes"], JsonValue::unsigned(count));
        assert_eq!(p["byte_offset"], JsonValue::unsigned(offset));
        assert_eq!(p["next_offset"], if next == 0 { JsonValue::Null } else { JsonValue::unsigned(next) });
        collected.push_str(p["raw_hex"].as_str().unwrap());
    }
    assert_eq!(collected, input);
    for (field, value, code) in [
        ("as_of", before, 246),
        ("raw_id", receipt["cas_root"].clone(), 246),
        ("expected_sha256", JsonValue::string("0".repeat(64)), 247),
        ("limit", JsonValue::unsigned(0), 201),
        ("limit", JsonValue::unsigned(262145), 201),
        ("limit", JsonValue::string("3"), 201),
        ("byte_offset", JsonValue::unsigned(1), 201),
    ] {
        let mut args = select();
        args.insert(field.into(), value);
        let refused = read(&mut node, args);
        assert_eq!(refused.envelope.refusal().unwrap().code(), code);
        assert!(!refused.envelope.data().contains_key("raw_hex"));
    }
    let mut args = select();
    args.insert("limit".into(), JsonValue::unsigned(2));
    args.insert("byte_offset".into(), JsonValue::unsigned(1));
    assert_eq!(read(&mut node, args.clone()).envelope.refusal().unwrap().code(), 201);
    args.insert("as_of".into(), anchor);
    args.insert("raw_id".into(), receipt["raw_id"].clone());
    assert_eq!(read(&mut node, args.clone()).envelope.refusal().unwrap().code(), 201);
    args.insert("raw_id".into(), JsonValue::string(sha));
    args.insert("byte_offset".into(), JsonValue::unsigned(u64::MAX));
    assert_eq!(read(&mut node, args).envelope.refusal().unwrap().code(), 201);

    // Corrupt the suffix outside the requested range. Verification must still
    // fail before releasing even a single byte from the unchanged prefix.
    let root = fpline_core::Digest::parse_hex(receipt["cas_root"].as_str().unwrap()).unwrap();
    let manifest = node.cas().verify_object(root).unwrap();
    let path = node.cas().chunk_path(manifest.chunks[0].digest);
    std::fs::write(path, [0, 0xc3, 0xa9, 0xff, 0x7f, 1, 9]).unwrap();
    let mut args = select();
    args.insert("limit".into(), JsonValue::unsigned(1));
    let corrupt = read(&mut node, args);
    assert_eq!(corrupt.envelope.refusal().unwrap().code(), 246);
    assert!(!corrupt.envelope.data().contains_key("raw_hex"));
}

#[test]
fn raw_get_accounts_for_the_socket_wrapper_at_the_size_boundary() {
    let (mut node, op, reader) = setup();
    let register = |node: &mut ServiceNode, n: usize, key: &str| {
        let reg = dispatch(node, &op, 501, "survey.raw.register", BTreeMap::from([
            ("source_key".into(), JsonValue::string("ferc.ecollection")),
            ("locator".into(), JsonValue::string("https://example.invalid/raw/edge")),
            ("terms_resolved".into(), JsonValue::Bool(true)),
            ("raw_text".into(), JsonValue::string("x".repeat(n))),
        ]), Some(key));
        assert_eq!(reg.exit, ExitCode::Ok, "{}", reg.human);
        BTreeMap::from([("raw_id".into(), reg.envelope.data()["raw_id"].clone())])
    };
    let args = register(&mut node, 1, "fpline1:sho.svint.1:raw:ferc:edge:202601:g0");
    let sample = dispatch(&mut node, &reader, 502, "survey.raw.get", args, None);
    assert_eq!(sample.exit, ExitCode::Ok);
    // Each ASCII byte adds two hex characters and one text character.
    // Leave room for the length field but less than the wrapper alone.
    let n = (fpline_envelope::json::MAX_BYTES - sample.envelope.encode_line().unwrap().len() - 16) / 3;
    let mut args = register(&mut node, n, "fpline1:sho.svint.1:raw:ferc:edge:202601:g1");
    let whole = dispatch(&mut node, &reader, 502, "survey.raw.get", args.clone(), None);
    assert_eq!(whole.envelope.refusal().unwrap().code(), 201);
    args.insert("limit".into(), JsonValue::unsigned(1));
    let page = dispatch(&mut node, &reader, 502, "survey.raw.get", args, None);
    assert_eq!(page.exit, ExitCode::Ok);
    assert_eq!(page.envelope.data()["raw_hex"], JsonValue::string("78"));
    let mut data = page.envelope.data().clone();
    for key in ["byte_offset", "page_bytes", "next_offset"] { data.remove(key); }
    data.insert("raw_hex".into(), JsonValue::string("78".repeat(n)));
    data.insert("raw_utf8".into(), JsonValue::string("x".repeat(n)));
    let env = fpline_envelope::Envelope::result("survey.raw.get", page.envelope.anchor().map(str::to_owned), page.envelope.mode(), data).unwrap();
    assert!(env.encode_line().is_ok(), "envelope alone would have fit");
    let wire = JsonValue::Object(BTreeMap::from([
        ("envelope".into(), env.to_value().unwrap()),
        ("exit".into(), JsonValue::unsigned(0)),
        ("human".into(), JsonValue::string("")),
    ]));
    assert!(fpline_envelope::json::encode(&wire).is_err());
}

#[test]
fn raw_reply_larger_than_the_wire_limit_can_be_reassembled_in_hex_pages() {
    let (mut node, op, reader) = setup();
    let sha = "b692b8d778735956ed87134d17f638ad62ce327f5e50941f02299ce7ef6d0ddc";
    let reg = dispatch(&mut node, &op, 501, "survey.raw.register", BTreeMap::from([
        ("source_key".into(), JsonValue::string("ferc.ecollection")),
        ("locator".into(), JsonValue::string("https://example.invalid/raw/large")),
        ("terms_resolved".into(), JsonValue::Bool(true)),
        ("raw_text".into(), JsonValue::string("a".repeat(530_000))),
    ]), Some("fpline1:sho.svint.1:raw:ferc:large:202601:g0"));
    assert_eq!(reg.exit, ExitCode::Ok, "{}", reg.human);
    assert_eq!(reg.envelope.data()["raw_sha256"], JsonValue::string(sha));
    let mut args = BTreeMap::from([("raw_id".to_owned(), JsonValue::string(sha))]);
    let whole = dispatch(&mut node, &reader, 502, "survey.raw.get", args.clone(), None);
    assert_eq!(whole.envelope.refusal().unwrap().code(), 201);
    args.insert("as_of".into(), JsonValue::string(reg.envelope.anchor().unwrap()));
    args.insert("limit".into(), JsonValue::unsigned(262144));
    let mut result = String::new();
    for offset in [0, 262144, 524288] {
        args.insert("byte_offset".into(), JsonValue::unsigned(offset));
        let reply = dispatch(&mut node, &reader, 502, "survey.raw.get", args.clone(), None);
        assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
        assert!(reply.envelope.encode_line().unwrap().len() <= fpline_envelope::json::MAX_BYTES);
        let data = reply.envelope.data();
        result.push_str(data["raw_hex"].as_str().unwrap());
        assert_eq!(data["next_offset"], if offset == 524288 { JsonValue::Null } else { JsonValue::unsigned(offset + 262144) });
    }
    assert_eq!(result, "61".repeat(530_000));
}

#[test]
fn survey_provenance_show_verifies_raw_and_filing_and_enforces_246_without_oracle() {
    let (mut node, op, pub_r) = setup();
    let initial_anchor = dispatch(&mut node, &op, 501, "anchor.show", BTreeMap::new(), None)
        .envelope
        .data()
        .get("anchor_id")
        .and_then(JsonValue::as_str)
        .unwrap()
        .to_owned();

    // 1. Register a real manual RawObject into CELL-SRC + CAS.
    let reg = dispatch(
        &mut node,
        &op,
        501,
        "survey.raw.register",
        BTreeMap::from([
            ("source_key".into(), JsonValue::string("ferc.ecollection")),
            ("locator".into(), JsonValue::string("https://example.invalid/raw/1")),
            ("terms_resolved".into(), JsonValue::Bool(true)),
            ("raw_text".into(), JsonValue::string("raw-ferc-payload-v1")),
        ]),
        Some("fpline1:sho.svint.1:raw:ferc:r1:202601:g0"),
    );
    assert_eq!(reg.exit, ExitCode::Ok, "raw.register failed: {}", reg.human);
    let raw_id = reg.envelope.data().get("raw_id").and_then(JsonValue::as_str).unwrap().to_owned();
    let expected_sha = reg.envelope.data().get("raw_sha256").and_then(JsonValue::as_str).unwrap().to_owned();

    // Public reader verifies CELL-SRC raw_ provenance at latest anchor.
    let prov_raw = dispatch(
        &mut node,
        &pub_r,
        502,
        "survey.provenance.show",
        BTreeMap::from([("fact_id".into(), JsonValue::string(&raw_id))]),
        None,
    );
    assert_eq!(prov_raw.exit, ExitCode::Ok, "raw provenance failed: {}", prov_raw.human);
    assert_eq!(prov_raw.envelope.data().get("provenance_verified"), Some(&JsonValue::Bool(true)));
    assert_eq!(prov_raw.envelope.data().get("raw_sha256"), Some(&JsonValue::string(&expected_sha)));

    // Asking at the pre-commit anchor refuses 246 NoProvenanceChain!
    let prov_before = dispatch(
        &mut node,
        &pub_r,
        502,
        "survey.provenance.show",
        BTreeMap::from([
            ("fact_id".into(), JsonValue::string(&raw_id)),
            ("as_of".into(), JsonValue::string(&initial_anchor)),
        ]),
        None,
    );
    assert_eq!(prov_before.exit, ExitCode::DomainLaw);
    assert_eq!(prov_before.envelope.refusal().map(|r| r.code()), Some(246));

    // Verified raw bytes round-trip via survey.raw.get + 247 ReparseMismatch control.
    let rget = dispatch(
        &mut node,
        &pub_r,
        502,
        "survey.raw.get",
        BTreeMap::from([("raw_id".into(), JsonValue::string(&raw_id))]),
        None,
    );
    assert_eq!(rget.exit, ExitCode::Ok, "survey.raw.get failed: {}", rget.human);
    assert_eq!(rget.envelope.data().get("raw_utf8"), Some(&JsonValue::string("raw-ferc-payload-v1")));
    assert_eq!(rget.envelope.data().get("raw_sha256"), Some(&JsonValue::string(&expected_sha)));

    let wrong_sha = "0".repeat(64);
    let prov_247 = dispatch(
        &mut node,
        &pub_r,
        502,
        "survey.provenance.show",
        BTreeMap::from([
            ("fact_id".into(), JsonValue::string(&raw_id)),
            ("expected_sha256".into(), JsonValue::string(&wrong_sha)),
        ]),
        None,
    );
    assert_eq!(prov_247.exit, ExitCode::DomainLaw);
    assert_eq!(prov_247.envelope.refusal().map(|r| r.code()), Some(247));

    let rget_247 = dispatch(
        &mut node,
        &pub_r,
        502,
        "survey.raw.get",
        BTreeMap::from([
            ("raw_id".into(), JsonValue::string(&raw_id)),
            ("expected_sha256".into(), JsonValue::string(&wrong_sha)),
        ]),
        None,
    );
    assert_eq!(rget_247.exit, ExitCode::DomainLaw);
    assert_eq!(rget_247.envelope.refusal().map(|r| r.code()), Some(247));

    let rget_before = dispatch(
        &mut node,
        &pub_r,
        502,
        "survey.raw.get",
        BTreeMap::from([
            ("raw_id".into(), JsonValue::string(&raw_id)),
            ("as_of".into(), JsonValue::string(&initial_anchor)),
        ]),
        None,
    );
    assert_eq!(rget_before.exit, ExitCode::DomainLaw);
    assert_eq!(rget_before.envelope.refusal().map(|r| r.code()), Some(246));

    // 2. Ingest a real filing fact into CELL-FIL + CAS.
    let ing = dispatch(
        &mut node,
        &op,
        501,
        "filing.ingest",
        BTreeMap::from([
            ("fact_id".into(), JsonValue::string("fact-p700-1")),
            ("company_id".into(), JsonValue::string("C000640")),
            ("form_kind".into(), JsonValue::string("form2")),
            ("report_year".into(), JsonValue::unsigned(2025)),
            ("schedule".into(), JsonValue::string("p.521")),
            ("line_code".into(), JsonValue::string("1")),
            ("account".into(), JsonValue::string("489")),
            ("amount_mantissa".into(), JsonValue::string("1234500")),
            ("amount_scale".into(), JsonValue::unsigned(2)),
            ("amount_unit".into(), JsonValue::string("USD")),
        ]),
        Some("fpline1:sho.svint.1:fil:ferc:f1:202601:g0"),
    );
    assert_eq!(ing.exit, ExitCode::Ok, "filing.ingest failed: {}", ing.human);

    // Operator verifies CELL-FIL provenance chain.
    let prov_fil = dispatch(
        &mut node,
        &op,
        501,
        "survey.provenance.show",
        BTreeMap::from([("fact_id".into(), JsonValue::string("fact-p700-1"))]),
        None,
    );
    assert_eq!(prov_fil.exit, ExitCode::Ok, "filing provenance failed: {}", prov_fil.human);
    assert_eq!(prov_fil.envelope.data().get("kind"), Some(&JsonValue::string("filing_fact")));
    assert_eq!(prov_fil.envelope.data().get("provenance_verified"), Some(&JsonValue::Bool(true)));
    assert_eq!(prov_fil.envelope.data()["verification_mode"].as_str(), Some("stored_row_only"));
    assert_eq!(prov_fil.envelope.data()["source_trace_verified"], JsonValue::Bool(false));

    // An operator can see the new row now, but the earlier anchor cannot.
    let historical = dispatch(
        &mut node,
        &op,
        501,
        "survey.provenance.show",
        BTreeMap::from([
            ("fact_id".into(), JsonValue::string("fact-p700-1")),
            ("as_of".into(), JsonValue::string(&initial_anchor)),
        ]),
        None,
    );
    assert_eq!(historical.exit, ExitCode::DomainLaw);
    assert_eq!(historical.envelope.refusal().map(|r| r.code()), Some(246));
    assert_eq!(historical.envelope.anchor(), Some(initial_anchor.as_str()));
    assert!(!historical.envelope.data().contains_key("raw_sha256"));

    // Public reader probing private CELL-FIL fact gets identical 246 refusal as missing ID (zero existence oracle).
    let pub_probe_real = dispatch(
        &mut node,
        &pub_r,
        502,
        "survey.provenance.show",
        BTreeMap::from([("fact_id".into(), JsonValue::string("fact-p700-1"))]),
        None,
    );
    let pub_probe_missing = dispatch(
        &mut node,
        &pub_r,
        502,
        "survey.provenance.show",
        BTreeMap::from([("fact_id".into(), JsonValue::string("fact-does-not-exist"))]),
        None,
    );
    assert_eq!(pub_probe_real.exit, ExitCode::DomainLaw);
    assert_eq!(pub_probe_real.envelope.refusal().map(|r| r.code()), Some(246));
    assert_eq!(pub_probe_missing.envelope.refusal().map(|r| r.code()), Some(246));
    assert_eq!(pub_probe_real.human, pub_probe_missing.human);
    assert_eq!(
        pub_probe_real.envelope.encode_line().unwrap(),
        pub_probe_missing.envelope.encode_line().unwrap()
    );
}

fn vintage_request(facts: Vec<JsonValue>) -> BTreeMap<String, JsonValue> {
    BTreeMap::from([
        ("source_key".into(), JsonValue::string("ferc.form2")),
        ("respondent_id".into(), JsonValue::string("C000640")),
        ("schedule".into(), JsonValue::string("p.521")),
        ("concept_or_line".into(), JsonValue::string("line_1")),
        ("period_key".into(), JsonValue::string("FY2025")),
        ("as_of".into(), JsonValue::unsigned(200)),
        ("policy".into(), JsonValue::string("latest_as_known_at")),
        ("facts".into(), JsonValue::Array(facts)),
    ])
}

fn vintage_object(value: &mut JsonValue) -> &mut BTreeMap<String, JsonValue> {
    let JsonValue::Object(fields) = value else { panic!("expected JSON object") };
    fields
}

#[test]
fn anchored_vintage_checks_retained_receipt_at_admission_and_decision() {
    let (mut node, op, reader) = setup();
    let register = |node: &mut ServiceNode, key: &str| {
        let reply = dispatch(node, &op, 501, "survey.raw.register", BTreeMap::from([
            ("source_key".into(), JsonValue::string("ferc.form2")),
            ("locator".into(), JsonValue::string("https://example.invalid/form2/receipt")),
            ("terms_resolved".into(), JsonValue::Bool(true)),
            ("raw_text".into(), JsonValue::string("line_1,100,Dth")),
        ]), Some(key));
        assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
        reply
    };
    let reg = register(&mut node, "fpline1:sho.svint.1:raw:ferc:receipt1:202601:g0");
    let anchor = reg.envelope.anchor().unwrap();
    let proof = dispatch(&mut node, &reader, 502, "survey.provenance.show", BTreeMap::from([
        ("as_of".into(), JsonValue::string(anchor)),
        ("fact_id".into(), reg.envelope.data()["raw_sha256"].clone()),
    ]), None);
    assert_eq!(proof.exit, ExitCode::Ok, "{}", proof.human);
    let receipt = proof.envelope.data();
    let seq = node.ledger().head(fpline_ledger::ContextId::CellSrc).seq;
    let JsonValue::Number(recorded) = &receipt["recorded_at_unix"] else { panic!("recorded time") };
    let recorded = recorded.parse::<u64>().unwrap();
    let mut fact = make_fact_json("ferc.form2", "p.521", "original", true, Some(100), Some(100),
        seq, "official_filing", b"schema-v1", "100", true);
    let fields = vintage_object(&mut fact);
    let admission = vintage_object(fields.get_mut("admission").unwrap());
    admission.insert("anchor_id".into(), JsonValue::string(anchor));
    let provenance = vintage_object(fields.get_mut("provenance").unwrap());
    for (name, key) in [("raw_sha256", "raw_sha256"), ("cas_blake3", "cas_blake3"),
                        ("harvest_receipt_digest", "batch_digest")] {
        provenance.insert(name.into(), receipt[key].clone());
    }
    let query = |row: JsonValue| {
        let mut args = vintage_request(vec![row]);
        args.insert("anchor".into(), JsonValue::string(anchor));
        args.insert("as_of".into(), JsonValue::unsigned(recorded + 3600));
        args
    };
    let read = |node: &mut ServiceNode, args| dispatch(node, &reader, 502, "survey.vintage.get", args, None);
    let good = read(&mut node, query(fact.clone()));
    assert_eq!(good.exit, ExitCode::Ok, "{}", good.human);
    assert_eq!(good.envelope.anchor(), Some(anchor));
    let data = good.envelope.data();
    assert_eq!(data["cut_seq"], receipt["cell_src_seq"]);
    assert_eq!(data["input_basis"], JsonValue::string("supplied_bundle"));
    let source = &data["verified_raw_source"];
    assert_eq!(source.get("kind"), Some(&JsonValue::string("raw.register")));
    assert_eq!(source.get("batch_digest"), Some(&receipt["batch_digest"]));
    assert_eq!(source.get("raw_id"), Some(&receipt["raw_id"]));

    let mut args = query(fact.clone());
    args.insert("as_of".into(), JsonValue::unsigned(recorded));
    // The registration clock has one second of uncertainty.
    assert_eq!(read(&mut node, args.clone()).envelope.refusal().unwrap().code(), 208);
    args.insert("read_mode".into(), JsonValue::string("historical"));
    args.insert("as_of".into(), JsonValue::unsigned(200));
    let recovered = read(&mut node, args);
    assert_eq!(recovered.exit, ExitCode::Ok, "{}", recovered.human);
    assert_eq!(recovered.envelope.data()["read_label"], JsonValue::string("historical_public_reconstruction"));
    assert_eq!(&recovered.envelope.data()["verified_raw_source"], source);

    let mut args = query(fact.clone());
    args.insert("cut_seq".into(), JsonValue::unsigned(seq + 1));
    assert_eq!(read(&mut node, args.clone()).envelope.refusal().unwrap().code(), 208);
    args.insert("cut_seq".into(), JsonValue::unsigned(seq - 1));
    let narrowed = read(&mut node, args);
    assert_eq!(narrowed.envelope.data()["resolution"], JsonValue::string("empty"));
    assert!(!narrowed.envelope.data().contains_key("verified_raw_source"));

    for (section, key) in [("provenance", "raw_sha256"), ("provenance", "cas_blake3"),
        ("provenance", "harvest_receipt_digest"), ("provenance", "parser_version"),
        ("admission", "anchor_id")] {
        let mut wrong = fact.clone();
        let part = vintage_object(vintage_object(&mut wrong).get_mut(section).unwrap());
        part.insert(key.into(), JsonValue::string(hash(key.as_bytes()).to_hex()));
        let reply = read(&mut node, query(wrong));
        assert_eq!(reply.envelope.refusal().unwrap().code(), 246, "{key}");
        assert!(!reply.envelope.data().contains_key("fact"));
    }
    let mut wrong = fact.clone();
    vintage_object(&mut wrong).insert("source_key".into(), JsonValue::string("other.source"));
    let mut args = query(wrong);
    args.insert("source_key".into(), JsonValue::string("other.source"));
    assert_eq!(read(&mut node, args).envelope.refusal().unwrap().code(), 246);

    let again = register(&mut node, "fpline1:sho.svint.1:raw:ferc:receipt2:202601:g0");
    assert_ne!(again.envelope.anchor(), Some(anchor));
    assert_eq!(read(&mut node, query(fact.clone())).envelope.data(), data);
    let later = again.envelope.anchor().unwrap();
    let fields = vintage_object(&mut fact);
    let admission = vintage_object(fields.get_mut("admission").unwrap());
    admission.insert("anchor_id".into(), JsonValue::string(later));
    admission.insert("admission_seq".into(), JsonValue::unsigned(seq + 1));
    let mut args = query(fact);
    args.insert("anchor".into(), JsonValue::string(later));
    let reread = read(&mut node, args);
    assert_eq!(reread.exit, ExitCode::Ok, "{}", reread.human);
    assert_eq!(&reread.envelope.data()["verified_raw_source"], source);
}

#[cfg(unix)]
mod loopback_policy;

#[cfg(unix)]
#[test]
fn anchored_vintage_rechecks_governed_capture_after_restart_and_revocation() {
    use fpline_harvest::governor::{HostClass, HostConfig};
    use fpline_service::harvester::{
        HarvestItemOutcome, HarvestWorkItem, HarvesterConfig, HarvesterEngine, LoopbackHttpTransport,
    };
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use std::time::Duration;

    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    let now = stamp.as_secs() as i64;
    let dir = std::env::temp_dir().join(format!("bd051-governed-{}-{}", std::process::id(), stamp.as_nanos()));
    let open = || ServiceNode::open(ProcessRole::Daemon, &dir, WorldId::ShadowOperator {
        deployment: DeploymentId::new("deplocal").unwrap(), opid: Opid::new(1).unwrap(),
    }, [37; 32], None).unwrap();
    let mut node = open();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let endpoint = format!("http://localhost:{}/data", listener.local_addr().unwrap().port());
    loopback_policy::install(&dir, now, &[("fixture", "test", &endpoint)]);
    let mut config = HarvesterConfig::new(dir.clone());
    config.allow_loopback = true;
    config.outbox_mode = true;
    config.check_robots = false;
    let mut engine = HarvesterEngine::open(config, vec![HostConfig {
        host: "localhost".into(), class: HostClass::FederalBulk,
        initial_backoff_seconds: 2, maximum_backoff_seconds: 60,
    }], now).unwrap();
    let item = HarvestWorkItem {
        request_id: "vintage-read".into(), endpoint, source_key: "fixture".into(), feed: "test".into(),
        terms_resolved: true, terms_reviewed_at_unix: now, robots_disallowed: false,
        requires_api_key: false, host_class: HostClass::FederalBulk, expected_format: "text/plain".into(),
    };
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let mut lines = BufReader::new(&stream).lines().map(Result::unwrap);
        assert!(lines.next().unwrap().starts_with("GET /data "));
        assert!(lines.any(|line| line.is_empty()));
        stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\n100").unwrap();
    });
    let batch = engine.execute_batch(&[item], &LoopbackHttpTransport, now).unwrap();
    let HarvestItemOutcome::Stored { raw_sha256, .. } = &batch.items[0] else { panic!("capture failed") };
    server.join().unwrap();
    drop(engine);
    assert_eq!(node.drain_harvester_outbox().unwrap(), 1);
    let issue = |node: &mut ServiceNode| node.sessions_mut().issue("reader",
        BTreeSet::from([ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead]),
        CallerSurface::InteractiveHuman, "fplined", 501);
    let op = issue(&mut node);
    let proof = dispatch(&mut node, &op, 501, "survey.provenance.show", BTreeMap::from([
        ("fact_id".into(), JsonValue::string(raw_sha256)),
    ]), None);
    assert_eq!(proof.exit, ExitCode::Ok, "{}", proof.human);
    let anchor = JsonValue::string(proof.envelope.anchor().unwrap());
    let receipt = proof.envelope.data();
    let seq = node.ledger().head(fpline_ledger::ContextId::CellSrc).seq;
    let mut fact = make_fact_json("fixture", "p.521", "v1", true, Some(now), Some(now), seq,
        "published_series", b"schema", "100", true);
    let fields = vintage_object(&mut fact);
    vintage_object(fields.get_mut("admission").unwrap()).insert("anchor_id".into(), anchor.clone());
    let prov = vintage_object(fields.get_mut("provenance").unwrap());
    prov.insert("raw_sha256".into(), receipt["raw_sha256"].clone());
    prov.insert("cas_blake3".into(), receipt["cas_blake3"].clone());
    prov.insert("harvest_receipt_digest".into(), receipt["batch_digest"].clone());
    let request = |row| {
        let mut args = vintage_request(vec![row]);
        args.insert("anchor".into(), anchor.clone());
        args.insert("source_key".into(), JsonValue::string("fixture"));
        args.insert("as_of".into(), JsonValue::unsigned(stamp.as_secs() + 3600));
        args
    };
    let read = |node: &mut ServiceNode, cred: &SessionCredential, args| dispatch(node, cred, 501, "survey.vintage.get", args, None);
    let good = read(&mut node, &op, request(fact.clone()));
    assert_eq!(good.exit, ExitCode::Ok, "{}", good.human);
    let raw = &good.envelope.data()["verified_raw_source"];
    assert_eq!(raw.get("kind"), Some(&JsonValue::string("harvest.run")));
    assert_eq!(raw.get("loopback_fixture"), Some(&JsonValue::Bool(true)));
    assert_eq!(raw.get("retrieved_at_unix"), Some(&receipt["retrieved_at_unix"]));
    let mut backdated = fact.clone();
    vintage_object(&mut backdated).insert("retrieved_at_unix_secs".into(), JsonValue::unsigned(stamp.as_secs() - 1));
    assert_eq!(read(&mut node, &op, request(backdated)).envelope.refusal().unwrap().code(), 246);

    drop(node);
    let mut node = open();
    let op = issue(&mut node);
    assert_eq!(read(&mut node, &op, request(fact.clone())).envelope.data(), good.envelope.data());
    let public = node.sessions_mut().issue("public", BTreeSet::from([ServiceRoleCap::PublicRead]),
        CallerSurface::InteractiveHuman, "fplined", 501);
    let hidden = read(&mut node, &public, request(fact.clone()));
    assert_eq!(hidden.envelope.refusal().unwrap().code(), 246);
    assert!(!hidden.envelope.data().contains_key("verified_raw_source"));
    loopback_policy::install(&dir, now - 1, &[]);
    for mode in ["operational", "historical"] {
        let mut args = request(fact.clone());
        args.insert("read_mode".into(), JsonValue::string(mode));
        let denied = read(&mut node, &op, args);
        assert_eq!(denied.envelope.refusal().unwrap().code(), 344);
        assert!(!denied.envelope.data().contains_key("fact"));
    }
}

#[test]
fn vintage_replay_is_stable_under_new_facts_and_respects_sequenced_coverage() {
    let (mut node, _, reader) = setup();
    let read = |node: &mut ServiceNode, args| dispatch(node, &reader, 502, "survey.vintage.get", args, None);
    let row = |id, seq, value| make_fact_json("ferc.form2", "p.521", id, true,
        Some(100), Some(100), seq, "official_filing", b"schema-v1", value, true);
    let mut args = vintage_request(vec![row("v1", 1, "10")]);
    args.insert("cut_seq".into(), JsonValue::unsigned(1));
    let old = read(&mut node, args.clone());
    assert_eq!(old.exit, ExitCode::Ok, "{}", old.human);
    assert_eq!(old.envelope.anchor(), None);
    assert!(!old.envelope.data().contains_key("verified_raw_source"));
    args.insert("facts".into(), JsonValue::Array(vec![row("v2", 2, "20"), row("v1", 1, "10")]));
    args.insert("amendments".into(), JsonValue::Array(vec![JsonValue::Object(BTreeMap::from([
        ("source_key".into(), JsonValue::string("ferc.form2")),
        ("respondent_id".into(), JsonValue::string("C000640")),
        ("from_vintage_id".into(), JsonValue::string("v1")),
        ("to_vintage_id".into(), JsonValue::string("v2")),
        ("recorded_at_seq".into(), JsonValue::unsigned(2)),
        ("scope".into(), JsonValue::string("full_replacement")),
    ]))]));
    let replay = read(&mut node, args.clone());
    assert_eq!(replay.envelope.data(), old.envelope.data());
    args.insert("as_of_unix_secs".into(), JsonValue::unsigned(201));
    assert_eq!(read(&mut node, args.clone()).envelope.refusal().unwrap().code(), 201);
    args.remove("as_of_unix_secs");
    args.insert("freshness_policies".into(), JsonValue::Array(vec![JsonValue::Object(BTreeMap::from([
        ("source_key".into(), JsonValue::string("ferc.form2")),
        ("expected_window_secs".into(), JsonValue::unsigned(20)),
        ("tolerance_secs".into(), JsonValue::unsigned(1)),
    ]))]));
    args.insert("transport_events".into(), JsonValue::Array(vec![JsonValue::Object(BTreeMap::from([
        ("source_key".into(), JsonValue::string("ferc.form2")),
        ("kind".into(), JsonValue::string("complete_coverage")),
        ("at_unix_secs".into(), JsonValue::unsigned(195)),
        ("seq".into(), JsonValue::unsigned(2)),
    ]))]));
    assert_eq!(read(&mut node, args.clone()).envelope.refusal().unwrap().code(), 241);
    args.insert("cut_seq".into(), JsonValue::unsigned(2));
    let newer = read(&mut node, args);
    assert_eq!(newer.exit, ExitCode::Ok, "{}", newer.human);
    assert_eq!(newer.envelope.data()["fact"].get("vintage_id"), Some(&JsonValue::string("v2")));
    assert_ne!(newer.envelope.data()["canonical_chain_digest"], old.envelope.data()["canonical_chain_digest"]);

    let mut tied = vintage_request(vec![row("v1", 1, "100"), row("v1", 1, "101")]);
    let conflict = read(&mut node, tied.clone());
    assert_eq!(conflict.envelope.data()["resolution"], JsonValue::string("conflicted"));
    tied.insert("expected_reparse_digest".into(), JsonValue::string(hash(b"token").to_hex()));
    assert_eq!(read(&mut node, tied.clone()).envelope.refusal().unwrap().code(), 207);
    tied.remove("expected_reparse_digest");
    tied.insert("from_vintage".into(), JsonValue::string("v1"));
    tied.insert("to_vintage".into(), JsonValue::string("v2"));
    let diff = dispatch(&mut node, &reader, 502, "survey.vintage.diff", tied, None);
    assert_eq!(diff.envelope.refusal().unwrap().code(), 207);
}

#[test]
fn measured_diff_failure_withholds_even_older_cuts_and_question_reads() {
    let (mut node, op, reader) = setup();
    let ci = node.sessions_mut().issue("ci-runner", BTreeSet::from([
        ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead, ServiceRoleCap::CiGateRunner,
    ]), CallerSurface::Service, "fplined", 503);
    let anchor = dispatch(&mut node, &op, 501, "anchor.show", BTreeMap::new(), None)
        .envelope.data()["anchor_id"].clone();
    for (index, (scope, outcome, denominator, blocked)) in [
        ("m0", "FAIL", 1, true), ("other", "PASS", 1, true),
        ("m0", "NOT-RUN", 0, true), ("m0", "PASS", 1, false),
    ].into_iter().enumerate() {
        let key = format!("fpline1:sho.svint.1:gate:m0:GATE-DIFF-01:run{index}:g0");
        let gate = dispatch(&mut node, &ci, 503, "gate.register", BTreeMap::from([
            ("gate_id".into(), JsonValue::string("GATE-DIFF-01")),
            ("stage".into(), JsonValue::string("M0")),
            ("scope".into(), JsonValue::string(scope)),
            ("outcome".into(), JsonValue::string(outcome)),
            ("claim_kind".into(), JsonValue::string("K")),
            ("reason".into(), JsonValue::string("ordered diff replay test")),
            ("measured_denominators".into(), JsonValue::unsigned(denominator)),
        ]), Some(&key));
        assert_eq!(gate.exit, ExitCode::Ok, "{}", gate.human);
        let args = BTreeMap::from([("from".into(), anchor.clone()), ("to".into(), anchor.clone())]);
        let direct = dispatch(&mut node, &reader, 502, "anchor.diff", args.clone(), None);
        if blocked {
            let mut question = args;
            question.insert("question_id".into(), JsonValue::string("Q-AGENT-03"));
            let nested = dispatch(&mut node, &reader, 502, "question.run", question, None);
            for reply in [direct, nested] {
                assert_eq!(reply.exit, ExitCode::Authorization, "{}", reply.human);
                assert_eq!(reply.envelope.refusal().unwrap().code(), 614);
                assert!(!reply.envelope.data().contains_key("entries"));
            }
        } else {
            assert_eq!(direct.exit, ExitCode::Ok, "{}", direct.human);
            assert_eq!(direct.envelope.data()["delta_count"], JsonValue::unsigned(0));
        }
    }
}

#[test]
fn current_ka_data_04_failure_blocks_old_cuts_until_corresponding_measured_pass() {
    let (mut node, op, reader) = setup();
    let ci = node.sessions_mut().issue("ci-runner", BTreeSet::from([
        ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead, ServiceRoleCap::CiGateRunner,
    ]), CallerSurface::Service, "fplined", 503);
    let anchor = dispatch(&mut node, &op, 501, "anchor.show", BTreeMap::new(), None)
        .envelope.data()["anchor_id"].clone();
    let mut args = vintage_request(vec![]);
    args.insert("anchor".into(), anchor);
    args.insert("bundle".into(), JsonValue::Object(BTreeMap::from([
        ("ka_data_04_failed".into(), JsonValue::Bool(false)),
    ])));
    let read = |node: &mut ServiceNode, args| dispatch(node, &reader, 502, "survey.vintage.get", args, None);
    args.insert("ka_data_04_failed".into(), JsonValue::Bool(true));
    assert_eq!(read(&mut node, args.clone()).envelope.refusal().unwrap().code(), 614);
    args.insert("ka_data_04_failed".into(), JsonValue::Bool(false));
    assert_eq!(read(&mut node, args.clone()).exit, ExitCode::Ok);
    for (index, (scope, outcome, denominator, blocked)) in [
        ("m0", "FAIL", 1, true), ("other", "PASS", 1, true),
        ("m0", "NOT-RUN", 0, true), ("m0", "PASS", 1, false),
    ].into_iter().enumerate() {
        let key = format!("fpline1:sho.svint.1:gate:m0:KA-DATA-04:run{index}:g0");
        let gate = dispatch(&mut node, &ci, 503, "gate.register", BTreeMap::from([
            ("gate_id".into(), JsonValue::string("KA-DATA-04")),
            ("stage".into(), JsonValue::string("M0")),
            ("scope".into(), JsonValue::string(scope)),
            ("outcome".into(), JsonValue::string(outcome)),
            ("claim_kind".into(), JsonValue::string("K")),
            ("reason".into(), JsonValue::string("vintage read barrier integration test")),
            ("measured_denominators".into(), JsonValue::unsigned(denominator)),
        ]), Some(&key));
        assert_eq!(gate.exit, ExitCode::Ok, "{}", gate.human);
        for mode in ["operational", "historical"] {
            args.insert("read_mode".into(), JsonValue::string(mode));
            let reply = read(&mut node, args.clone());
            if blocked {
                assert_eq!(reply.exit, ExitCode::Authorization, "{}", reply.human);
                assert_eq!(reply.envelope.refusal().unwrap().code(), 614);
            } else {
                assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
            }
        }
    }
}

#[test]
fn survey_vintage_list_diff_get_enforce_bd051_gates_and_labels() {
    let (mut node, op, _) = setup();

    // Register one raw object so cell_src_raw_matches reflects live CELL-SRC.
    let reg2 = dispatch(
        &mut node,
        &op,
        501,
        "survey.raw.register",
        BTreeMap::from([
            ("source_key".into(), JsonValue::string("ferc.form2")),
            ("locator".into(), JsonValue::string("https://example.invalid/form2/v1")),
            ("terms_resolved".into(), JsonValue::Bool(true)),
            ("raw_text".into(), JsonValue::string("nw-form2-v1")),
        ]),
        Some("fpline1:sho.svint.1:raw:ferc:r2:202601:g0"),
    );
    assert_eq!(reg2.exit, ExitCode::Ok, "raw.register #2 failed: {}", reg2.human);

    // Two vintages for Northwest p.521 + unchanged p.520 under NamedSchedules partial amendment.
    let f_v1_521 = make_fact_json("ferc.form2", "p.521", "v1-orig", true, Some(1_776_000_000), Some(1_776_000_000), 1, "official_filing", b"schema-v1", "100", true);
    let f_v1_520 = make_fact_json("ferc.form2", "p.520", "v1-orig", true, Some(1_776_000_000), Some(1_776_000_000), 1, "official_filing", b"schema-v1", "500", true);
    let f_v2_521 = make_fact_json("ferc.form2", "p.521", "v2-resub", false, Some(1_787_184_000), Some(1_787_184_000), 5, "official_filing", b"schema-v1", "125", true);
    let amend = JsonValue::Object(BTreeMap::from([
        ("source_key".into(), JsonValue::string("ferc.form2")),
        ("respondent_id".into(), JsonValue::string("C000640")),
        ("from_vintage_id".into(), JsonValue::string("v1-orig")),
        ("to_vintage_id".into(), JsonValue::string("v2-resub")),
        (
            "scope".into(),
            JsonValue::Object(BTreeMap::from([(
                "named_schedules".into(),
                JsonValue::Array(vec![JsonValue::string("p.521")]),
            )])),
        ),
        ("recorded_at_seq".into(), JsonValue::unsigned(5)),
    ]));

    // 1. survey.vintage.list
    let vlist = dispatch(
        &mut node,
        &op,
        501,
        "survey.vintage.list",
        BTreeMap::from([
            ("source_key".into(), JsonValue::string("ferc.form2")),
            ("respondent_id".into(), JsonValue::string("C000640")),
            ("schedule".into(), JsonValue::string("p.521")),
            ("concept_or_line".into(), JsonValue::string("line_1")),
            ("period_key".into(), JsonValue::string("FY2025")),
            ("facts".into(), JsonValue::Array(vec![f_v1_521.clone(), f_v1_520.clone(), f_v2_521.clone()])),
            ("amendments".into(), JsonValue::Array(vec![amend.clone()])),
        ]),
        None,
    );
    assert_eq!(vlist.exit, ExitCode::Ok, "vintage list failed: {}", vlist.human);
    assert_eq!(vlist.envelope.data().get("vintage_count"), Some(&JsonValue::unsigned(2)));
    assert_eq!(vlist.envelope.data().get("cell_src_raw_matches"), Some(&JsonValue::unsigned(1)));

    // 2. survey.vintage.diff: NamedSchedules carries p.520 forward, so only p.521 diffs!
    let vdiff = dispatch(
        &mut node,
        &op,
        501,
        "survey.vintage.diff",
        BTreeMap::from([
            ("source_key".into(), JsonValue::string("ferc.form2")),
            ("respondent_id".into(), JsonValue::string("C000640")),
            ("from_vintage".into(), JsonValue::string("v1-orig")),
            ("to_vintage".into(), JsonValue::string("v2-resub")),
            ("facts".into(), JsonValue::Array(vec![f_v1_521.clone(), f_v1_520.clone(), f_v2_521.clone()])),
            ("amendments".into(), JsonValue::Array(vec![amend.clone()])),
        ]),
        None,
    );
    assert_eq!(vdiff.exit, ExitCode::Ok, "vintage diff failed: {}", vdiff.human);
    assert_eq!(vdiff.envelope.data().get("diff_count"), Some(&JsonValue::unsigned(1)));

    // 3. survey.vintage.get without policy across restated vintages refuses 221 VintageUnspecified.
    let v221 = dispatch(
        &mut node,
        &op,
        501,
        "survey.vintage.get",
        BTreeMap::from([
            ("source_key".into(), JsonValue::string("ferc.form2")),
            ("respondent_id".into(), JsonValue::string("C000640")),
            ("schedule".into(), JsonValue::string("p.521")),
            ("concept_or_line".into(), JsonValue::string("line_1")),
            ("period_key".into(), JsonValue::string("FY2025")),
            ("as_of".into(), JsonValue::string("2026-08-25")),
            ("cut_seq".into(), JsonValue::unsigned(10)),
            ("facts".into(), JsonValue::Array(vec![f_v1_521.clone(), f_v2_521.clone()])),
            ("amendments".into(), JsonValue::Array(vec![amend.clone()])),
        ]),
        None,
    );
    assert_eq!(v221.exit, ExitCode::DomainLaw);
    assert_eq!(v221.envelope.refusal().map(|r| r.code()), Some(221));

    // 4. Operational vs. historical read labels & lookahead refusal 208.
    let vop = dispatch(
        &mut node,
        &op,
        501,
        "survey.vintage.get",
        BTreeMap::from([
            ("source_key".into(), JsonValue::string("ferc.form2")),
            ("respondent_id".into(), JsonValue::string("C000640")),
            ("schedule".into(), JsonValue::string("p.521")),
            ("concept_or_line".into(), JsonValue::string("line_1")),
            ("period_key".into(), JsonValue::string("FY2025")),
            ("as_of".into(), JsonValue::string("2026-08-25")),
            ("read_mode".into(), JsonValue::string("operational")),
            ("cut_seq".into(), JsonValue::unsigned(2)),
            ("policy".into(), JsonValue::string("latest_as_known_at")),
            ("facts".into(), JsonValue::Array(vec![f_v1_521.clone(), f_v2_521.clone()])),
            ("amendments".into(), JsonValue::Array(vec![amend.clone()])),
        ]),
        None,
    );
    assert_eq!(vop.exit, ExitCode::Ok, "op read failed: {}", vop.human);
    assert_eq!(vop.envelope.data().get("read_label"), Some(&JsonValue::string("operational_as_known_at")));
    assert_eq!(
        vop.envelope.data().get("fact").and_then(|f| f.get("vintage_id")),
        Some(&JsonValue::string("v1-orig"))
    );

    // Forcing v2-resub at cut_seq 2 refuses 208 AvailabilityLookahead.
    let v208 = dispatch(
        &mut node,
        &op,
        501,
        "survey.vintage.get",
        BTreeMap::from([
            ("source_key".into(), JsonValue::string("ferc.form2")),
            ("respondent_id".into(), JsonValue::string("C000640")),
            ("schedule".into(), JsonValue::string("p.521")),
            ("concept_or_line".into(), JsonValue::string("line_1")),
            ("period_key".into(), JsonValue::string("FY2025")),
            ("as_of".into(), JsonValue::string("2026-08-25")),
            ("cut_seq".into(), JsonValue::unsigned(2)),
            ("force_vintage".into(), JsonValue::string("v2-resub")),
            ("policy".into(), JsonValue::string("latest_as_known_at")),
            ("facts".into(), JsonValue::Array(vec![f_v1_521.clone(), f_v2_521.clone()])),
        ]),
        None,
    );
    assert_eq!(v208.exit, ExitCode::DomainLaw);
    assert_eq!(v208.envelope.refusal().map(|r| r.code()), Some(208));

    // Historical public reconstruction labels itself explicitly and sees v2-resub regardless of cut_seq.
    let vhist = dispatch(
        &mut node,
        &op,
        501,
        "survey.vintage.get",
        BTreeMap::from([
            ("source_key".into(), JsonValue::string("ferc.form2")),
            ("respondent_id".into(), JsonValue::string("C000640")),
            ("schedule".into(), JsonValue::string("p.521")),
            ("concept_or_line".into(), JsonValue::string("line_1")),
            ("period_key".into(), JsonValue::string("FY2025")),
            ("as_of".into(), JsonValue::string("2026-08-25")),
            ("read_mode".into(), JsonValue::string("historical")),
            ("policy".into(), JsonValue::string("latest_as_known_at")),
            ("facts".into(), JsonValue::Array(vec![f_v1_521.clone(), f_v2_521.clone()])),
            ("amendments".into(), JsonValue::Array(vec![amend.clone()])),
        ]),
        None,
    );
    assert_eq!(vhist.exit, ExitCode::Ok, "historical read failed: {}", vhist.human);
    assert_eq!(
        vhist.envelope.data().get("read_label"),
        Some(&JsonValue::string("historical_public_reconstruction"))
    );
    assert_eq!(
        vhist.envelope.data().get("fact").and_then(|f| f.get("vintage_id")),
        Some(&JsonValue::string("v2-resub"))
    );

    // 4b. Recipient availability (BD-051 commit 915dedf): a fact with public_availability before as_of
    //     but unknown admission.available_to_decider (null) is withheld from operational reads while
    //     remaining visible to historical public reconstruction.
    let mut f_undelivered = f_v1_521.clone();
    if let JsonValue::Object(ref mut obj) = f_undelivered
        && let Some(JsonValue::Object(adm)) = obj.get_mut("admission")
    {
        adm.insert("available_to_decider".into(), JsonValue::Null);
    }
    let vop_undelivered = dispatch(
        &mut node,
        &op,
        501,
        "survey.vintage.get",
        BTreeMap::from([
            ("source_key".into(), JsonValue::string("ferc.form2")),
            ("respondent_id".into(), JsonValue::string("C000640")),
            ("schedule".into(), JsonValue::string("p.521")),
            ("concept_or_line".into(), JsonValue::string("line_1")),
            ("period_key".into(), JsonValue::string("FY2025")),
            ("as_of".into(), JsonValue::string("2026-08-25")),
            ("read_mode".into(), JsonValue::string("operational")),
            ("cut_seq".into(), JsonValue::unsigned(10)),
            ("policy".into(), JsonValue::string("latest_as_known_at")),
            ("facts".into(), JsonValue::Array(vec![f_undelivered.clone()])),
        ]),
        None,
    );
    assert_eq!(vop_undelivered.exit, ExitCode::Ok, "undelivered op read failed: {}", vop_undelivered.human);
    assert_eq!(vop_undelivered.envelope.data().get("resolution"), Some(&JsonValue::string("empty")));
    let vhist_undelivered = dispatch(
        &mut node,
        &op,
        501,
        "survey.vintage.get",
        BTreeMap::from([
            ("source_key".into(), JsonValue::string("ferc.form2")),
            ("respondent_id".into(), JsonValue::string("C000640")),
            ("schedule".into(), JsonValue::string("p.521")),
            ("concept_or_line".into(), JsonValue::string("line_1")),
            ("period_key".into(), JsonValue::string("FY2025")),
            ("as_of".into(), JsonValue::string("2026-08-25")),
            ("read_mode".into(), JsonValue::string("historical")),
            ("policy".into(), JsonValue::string("latest_as_known_at")),
            ("facts".into(), JsonValue::Array(vec![f_undelivered])),
        ]),
        None,
    );
    assert_eq!(vhist_undelivered.exit, ExitCode::Ok, "undelivered hist read failed: {}", vhist_undelivered.human);
    assert_eq!(vhist_undelivered.envelope.data().get("resolution"), Some(&JsonValue::string("resolved")));

    // 5. Unresolved conflict with require_resolved=true refuses 207 Conflicted.
    let v207 = dispatch(
        &mut node,
        &op,
        501,
        "survey.vintage.get",
        BTreeMap::from([
            ("source_key".into(), JsonValue::string("ferc.form2")),
            ("respondent_id".into(), JsonValue::string("C000640")),
            ("schedule".into(), JsonValue::string("p.521")),
            ("concept_or_line".into(), JsonValue::string("line_1")),
            ("period_key".into(), JsonValue::string("FY2025")),
            ("as_of".into(), JsonValue::string("2026-08-25")),
            ("policy".into(), JsonValue::string("latest_as_known_at")),
            ("require_resolved".into(), JsonValue::Bool(true)),
            ("facts".into(), JsonValue::Array(vec![f_v1_521.clone(), f_v2_521.clone()])),
        ]),
        None,
    );
    assert_eq!(v207.exit, ExitCode::DomainLaw);
    assert_eq!(v207.envelope.refusal().map(|r| r.code()), Some(207));

    // 6. EBB scheduled_posting refused with 245 when require_measured=true.
    let f_ebb = make_fact_json("ebb.posting", "oac", "cycle-3", true, Some(1_776_000_000), Some(1_776_000_000), 1, "scheduled_posting", b"schema-ebb", "900", true);
    let v245 = dispatch(
        &mut node,
        &op,
        501,
        "survey.vintage.get",
        BTreeMap::from([
            ("source_key".into(), JsonValue::string("ebb.posting")),
            ("respondent_id".into(), JsonValue::string("C000640")),
            ("schedule".into(), JsonValue::string("oac")),
            ("concept_or_line".into(), JsonValue::string("line_1")),
            ("period_key".into(), JsonValue::string("FY2025")),
            ("as_of".into(), JsonValue::string("2026-08-25")),
            ("policy".into(), JsonValue::string("latest_as_known_at")),
            ("require_measured".into(), JsonValue::Bool(true)),
            ("facts".into(), JsonValue::Array(vec![f_ebb])),
        ]),
        None,
    );
    assert_eq!(v245.exit, ExitCode::DomainLaw);
    assert_eq!(v245.envelope.refusal().map(|r| r.code()), Some(245));

    // 7. Reparse mismatch refuses 247; KA-DATA-04 failure refuses 614 (exit 7).
    let v247 = dispatch(
        &mut node,
        &op,
        501,
        "survey.vintage.get",
        BTreeMap::from([
            ("source_key".into(), JsonValue::string("ferc.form2")),
            ("respondent_id".into(), JsonValue::string("C000640")),
            ("schedule".into(), JsonValue::string("p.521")),
            ("concept_or_line".into(), JsonValue::string("line_1")),
            ("period_key".into(), JsonValue::string("FY2025")),
            ("as_of".into(), JsonValue::string("2026-08-25")),
            ("policy".into(), JsonValue::string("latest_as_known_at")),
            ("expected_reparse_digest".into(), JsonValue::string(hash(b"wrong-reparse").to_hex())),
            ("facts".into(), JsonValue::Array(vec![f_v1_521.clone()])),
        ]),
        None,
    );
    assert_eq!(v247.exit, ExitCode::DomainLaw);
    assert_eq!(v247.envelope.refusal().map(|r| r.code()), Some(247));

    let v614 = dispatch(
        &mut node,
        &op,
        501,
        "survey.vintage.get",
        BTreeMap::from([
            ("source_key".into(), JsonValue::string("ferc.form2")),
            ("respondent_id".into(), JsonValue::string("C000640")),
            ("schedule".into(), JsonValue::string("p.521")),
            ("concept_or_line".into(), JsonValue::string("line_1")),
            ("period_key".into(), JsonValue::string("FY2025")),
            ("as_of".into(), JsonValue::string("2026-08-25")),
            ("policy".into(), JsonValue::string("latest_as_known_at")),
            ("ka_data_04_failed".into(), JsonValue::Bool(true)),
            ("facts".into(), JsonValue::Array(vec![f_v1_521])),
        ]),
        None,
    );
    assert_eq!(v614.exit, ExitCode::Authorization);
    assert_eq!(v614.envelope.refusal().map(|r| r.code()), Some(614));
}

#[test]
fn survey_vintage_get_schema_drift_stale_and_missing_provenance() {
    let (mut node, op, _) = setup();

    // 1. Missing provenance refuses 246 NoProvenanceChain.
    let f_no_prov = make_fact_json("ferc.form2", "p.521", "v1", true, Some(1_776_000_000), Some(1_776_000_000), 1, "official_filing", b"schema-v1", "100", false);
    let r246 = dispatch(
        &mut node,
        &op,
        501,
        "survey.vintage.get",
        BTreeMap::from([
            ("source_key".into(), JsonValue::string("ferc.form2")),
            ("respondent_id".into(), JsonValue::string("C000640")),
            ("schedule".into(), JsonValue::string("p.521")),
            ("concept_or_line".into(), JsonValue::string("line_1")),
            ("period_key".into(), JsonValue::string("FY2025")),
            ("as_of".into(), JsonValue::string("2026-08-25")),
            ("policy".into(), JsonValue::string("latest_as_known_at")),
            ("facts".into(), JsonValue::Array(vec![f_no_prov])),
        ]),
        None,
    );
    assert_eq!(r246.exit, ExitCode::DomainLaw);
    assert_eq!(r246.envelope.refusal().map(|r| r.code()), Some(246));

    // 2. SchemaDrift (242) quarantines drifted schema on decision-facing read, then revalidation lifts quarantine.
    let drifted_fact = make_fact_json("ferc.pudl", "page700", "v2026.12.0", true, Some(1_776_000_000), Some(1_776_000_000), 2, "published_series", b"schema-v2-drifted", "42", true);
    let admitted_schema = JsonValue::Object(BTreeMap::from([
        ("source_key".into(), JsonValue::string("ferc.pudl")),
        (
            "structure".into(),
            JsonValue::Object(BTreeMap::from([
                ("kind".into(), JsonValue::string("tabular")),
                (
                    "columns".into(),
                    JsonValue::Array(vec![JsonValue::Array(vec![
                        JsonValue::string("cid"),
                        JsonValue::string("TEXT"),
                    ])]),
                ),
            ])),
        ),
        ("seen_at_unix_secs".into(), JsonValue::Number("1775000000".into())),
        ("golden_digest".into(), JsonValue::string(hash(b"golden-v1").to_hex())),
    ]));
    let r242 = dispatch(
        &mut node,
        &op,
        501,
        "survey.vintage.get",
        BTreeMap::from([
            ("source_key".into(), JsonValue::string("ferc.pudl")),
            ("respondent_id".into(), JsonValue::string("C000640")),
            ("schedule".into(), JsonValue::string("page700")),
            ("concept_or_line".into(), JsonValue::string("line_1")),
            ("period_key".into(), JsonValue::string("FY2025")),
            ("as_of".into(), JsonValue::string("2026-08-25")),
            ("policy".into(), JsonValue::string("latest_as_known_at")),
            (
                "bundle".into(),
                JsonValue::Object(BTreeMap::from([
                    ("admitted_schemas".into(), JsonValue::Array(vec![admitted_schema.clone()])),
                    ("facts".into(), JsonValue::Array(vec![drifted_fact.clone()])),
                ])),
            ),
        ]),
        None,
    );
    assert_eq!(r242.exit, ExitCode::DomainLaw);
    assert_eq!(r242.envelope.refusal().map(|r| r.code()), Some(242));

    let reval = JsonValue::Object(BTreeMap::from([
        ("source_key".into(), JsonValue::string("ferc.pudl")),
        ("structure_hash".into(), JsonValue::string(hash(b"schema-v2-drifted").to_hex())),
        ("golden_pass_digest".into(), JsonValue::string(hash(b"golden-v2-pass").to_hex())),
        ("at_unix_secs".into(), JsonValue::Number("1776100000".into())),
        ("seq".into(), JsonValue::unsigned(3)),
    ]));
    let ok_after_reval = dispatch(
        &mut node,
        &op,
        501,
        "survey.vintage.get",
        BTreeMap::from([
            ("source_key".into(), JsonValue::string("ferc.pudl")),
            ("respondent_id".into(), JsonValue::string("C000640")),
            ("schedule".into(), JsonValue::string("page700")),
            ("concept_or_line".into(), JsonValue::string("line_1")),
            ("period_key".into(), JsonValue::string("FY2025")),
            ("as_of".into(), JsonValue::string("2026-08-25")),
            ("policy".into(), JsonValue::string("latest_as_known_at")),
            (
                "bundle".into(),
                JsonValue::Object(BTreeMap::from([
                    ("admitted_schemas".into(), JsonValue::Array(vec![admitted_schema])),
                    ("facts".into(), JsonValue::Array(vec![drifted_fact])),
                    ("revalidations".into(), JsonValue::Array(vec![reval])),
                ])),
            ),
        ]),
        None,
    );
    assert_eq!(ok_after_reval.exit, ExitCode::Ok, "revalidated schema must pass: {}", ok_after_reval.human);

    // 3. StaleSource (241): HTTP 304 transport health never advances coverage; explicit historical vintage bypasses staleness.
    let f_fresh = make_fact_json("eia.series", "weekly", "v2026w01", true, Some(1_770_000_000), Some(1_770_000_000), 1, "published_series", b"schema-eia", "77", true);
    let stale_bundle = JsonValue::Object(BTreeMap::from([
        (
            "freshness_policies".into(),
            JsonValue::Array(vec![JsonValue::Object(BTreeMap::from([
                ("source_key".into(), JsonValue::string("eia.series")),
                ("expected_window_secs".into(), JsonValue::Number("86400".into())),
                ("tolerance_secs".into(), JsonValue::Number("3600".into())),
            ]))]),
        ),
        (
            "transport_events".into(),
            JsonValue::Array(vec![
                JsonValue::Object(BTreeMap::from([
                    ("source_key".into(), JsonValue::string("eia.series")),
                    ("kind".into(), JsonValue::string("complete_coverage")),
                    ("at_unix_secs".into(), JsonValue::Number("1770000000".into())),
                ])),
                JsonValue::Object(BTreeMap::from([
                    ("source_key".into(), JsonValue::string("eia.series")),
                    ("kind".into(), JsonValue::string("not_modified")),
                    ("at_unix_secs".into(), JsonValue::Number("1787100000".into())),
                ])),
            ]),
        ),
        ("facts".into(), JsonValue::Array(vec![f_fresh])),
    ]));
    let r241 = dispatch(
        &mut node,
        &op,
        501,
        "survey.vintage.get",
        BTreeMap::from([
            ("source_key".into(), JsonValue::string("eia.series")),
            ("respondent_id".into(), JsonValue::string("C000640")),
            ("schedule".into(), JsonValue::string("weekly")),
            ("concept_or_line".into(), JsonValue::string("line_1")),
            ("period_key".into(), JsonValue::string("FY2025")),
            ("as_of".into(), JsonValue::Number("1787184000".into())),
            ("policy".into(), JsonValue::string("latest_as_known_at")),
            ("bundle".into(), stale_bundle.clone()),
        ]),
        None,
    );
    assert_eq!(r241.exit, ExitCode::DomainLaw);
    assert_eq!(r241.envelope.refusal().map(|r| r.code()), Some(241));

    let hist_bypass = dispatch(
        &mut node,
        &op,
        501,
        "survey.vintage.get",
        BTreeMap::from([
            ("source_key".into(), JsonValue::string("eia.series")),
            ("respondent_id".into(), JsonValue::string("C000640")),
            ("schedule".into(), JsonValue::string("weekly")),
            ("concept_or_line".into(), JsonValue::string("line_1")),
            ("period_key".into(), JsonValue::string("FY2025")),
            ("as_of".into(), JsonValue::Number("1787184000".into())),
            ("explicit_historical_vintage".into(), JsonValue::string("v2026w01")),
            ("bundle".into(), stale_bundle),
        ]),
        None,
    );
    assert_eq!(hist_bypass.exit, ExitCode::Ok, "explicit historical vintage must bypass staleness: {}", hist_bypass.human);
}
