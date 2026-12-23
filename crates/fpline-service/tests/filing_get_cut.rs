//! Filing reads retain their exact cut and require the committed CAS evidence.
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use fpline_core::{DeploymentId, Digest, Opid, WorldId, hash::hash};
use fpline_envelope::{ExitCode, JsonValue};
use fpline_ledger::{ContextId, DeltaRecord, LedgerStore};
use fpline_object::CasStore;
use fpline_runtime::storage::DurabilityClass;
use fpline_service::{
    CallerSurface, ProcessRole, ServiceNode, ServiceReply, ServiceRequest,
    ServiceRoleCap, SessionCredential,
};
use fpline_time::{Instant, TimeEvidence, TimeSource};

fn scratch(label: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "fpline-filing-evidence-{label}-{}-{}",
        std::process::id(),
        SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos(),
    ))
}

fn world() -> WorldId {
    WorldId::ShadowOperator {
        deployment: DeploymentId::new("filingevidence").unwrap(),
        opid: Opid::new(1).unwrap(),
    }
}

fn open(dir: &Path) -> Result<ServiceNode, String> {
    ServiceNode::open(ProcessRole::Daemon, dir, world(), [19; 32], None)
}

fn reader(node: &mut ServiceNode) -> SessionCredential {
    node.sessions_mut().issue(
        "filing-reader",
        [ServiceRoleCap::OperatorRead, ServiceRoleCap::FilingWrite].into_iter().collect(),
        CallerSurface::InteractiveHuman,
        "fplined",
        501,
    )
}

fn request(credential: &SessionCredential, verb: &str, args: BTreeMap<String, JsonValue>) -> ServiceRequest {
    ServiceRequest {
        credential: credential.clone(), peer_uid: 501, audience: "fplined".into(),
        verb: verb.into(), args, idempotency_key: None,
    }
}

fn ingest(node: &mut ServiceNode, credential: &SessionCredential, amount: &str) -> (String, Digest) {
    let reply = node.dispatch(request(credential, "filing.ingest", BTreeMap::from([
        ("fact_id".into(), JsonValue::string("ff_evidence")),
        ("company_id".into(), JsonValue::string("C000412")),
        ("form_kind".into(), JsonValue::string("FORM-6")),
        ("report_year".into(), JsonValue::unsigned(2024)),
        ("schedule".into(), JsonValue::string("P700")),
        ("line_code".into(), JsonValue::string("L09")),
        ("amount_mantissa".into(), JsonValue::string(amount)),
        ("amount_scale".into(), JsonValue::unsigned(0)),
        ("amount_unit".into(), JsonValue::string("USD")),
    ])));
    assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
    (
        reply.envelope.anchor().unwrap().to_owned(),
        Digest::parse_hex(reply.envelope.data()["cas_blake3"].as_str().unwrap()).unwrap(),
    )
}

fn assert_degraded(reply: &ServiceReply) {
    assert_eq!(reply.exit, ExitCode::Degraded, "{}", reply.human);
    assert_eq!(reply.envelope.refusal().unwrap().code(), 542);
    assert!(!reply.envelope.data().contains_key("amount_mantissa"));
    assert!(!reply.envelope.data().contains_key("rows"));
}

#[test]
fn unavailable_later_cas_refuses_affected_reads_but_preserves_earlier_cut() {
    for fault in ["missing-root", "missing-chunk", "corrupt-chunk"] {
        let dir = scratch(fault);
        let mut node = open(&dir).unwrap();
        let credential = reader(&mut node);
        let (first, first_root) = ingest(&mut node, &credential, "12");
        let (latest, latest_root) = ingest(&mut node, &credential, "35");
        assert_ne!(first_root, latest_root);
        let (manifest, _) = node.cas().get_verified(latest_root).unwrap();
        let chunk = node.cas().chunk_path(manifest.chunks[0].digest);
        match fault {
            "missing-root" => {
                let root = node.cas().root_path(latest_root);
                fs::rename(&root, root.with_extension("withheld")).unwrap();
            }
            "missing-chunk" => {
                fs::rename(&chunk, chunk.with_extension("withheld")).unwrap();
            }
            "corrupt-chunk" => {
                let mut bytes = fs::read(&chunk).unwrap();
                bytes[0] ^= 1;
                fs::write(&chunk, bytes).unwrap();
            }
            _ => unreachable!(),
        }

        for as_of in [None, Some(latest.as_str())] {
            let mut get = BTreeMap::from([
                ("fact_id".into(), JsonValue::string("ff_evidence")),
                ("vintage".into(), JsonValue::string("latest-at-cut")),
            ]);
            let mut query = BTreeMap::from([("aggregate".into(), JsonValue::Bool(true))]);
            if let Some(anchor) = as_of {
                get.insert("as_of".into(), JsonValue::string(anchor));
                query.insert("as_of".into(), JsonValue::string(anchor));
            }
            let get = node.dispatch(request(&credential, "filing.get", get));
            assert_degraded(&get);
            assert_eq!(get.envelope.anchor(), Some(latest.as_str()));
            let query = node.dispatch(request(&credential, "filing.query", query));
            assert_degraded(&query);
            assert_eq!(query.envelope.anchor(), Some(latest.as_str()));
        }

        // The old cut does not cite the later damaged object. Neither the
        // revision selector nor the range/aggregate query may pull it in.
        let old = node.dispatch(request(&credential, "filing.get", BTreeMap::from([
            ("fact_id".into(), JsonValue::string("ff_evidence")),
            ("as_of".into(), JsonValue::string(&first)),
        ])));
        assert_eq!(old.exit, ExitCode::Ok, "{}", old.human);
        assert_eq!(old.envelope.anchor(), Some(first.as_str()));
        assert_eq!(old.envelope.data()["amount_mantissa"], JsonValue::string("12"));
        assert_eq!(old.envelope.data()["source_cas_digest"], JsonValue::string(first_root.to_hex()));
        let old_query = node.dispatch(request(&credential, "filing.query", BTreeMap::from([
            ("as_of".into(), JsonValue::string(&first)),
            ("aggregate".into(), JsonValue::Bool(true)),
        ])));
        assert_eq!(old_query.exit, ExitCode::Ok, "{}", old_query.human);
        assert_eq!(old_query.envelope.anchor(), Some(first.as_str()));
        assert_eq!(old_query.envelope.data()["aggregate"].get("sum_mantissa").unwrap().as_str(), Some("12000000"));

        drop(node);
        let error = match open(&dir) {
            Ok(_) => panic!("restart accepted a committed filing with {fault}"),
            Err(error) => error,
        };
        assert!(error.contains("CAS source verification failed"), "{error}");
    }
}

#[test]
fn tariff_search_reads_the_requested_cut_and_refuses_damaged_text() {
    let dir = scratch("tariff-text");
    let mut node = open(&dir).unwrap();
    let credential = node.sessions_mut().issue(
        "tariff-reader",
        [ServiceRoleCap::PublicRead, ServiceRoleCap::FilingWrite].into_iter().collect(),
        CallerSurface::InteractiveHuman,
        "fplined",
        501,
    );
    let mut cuts = Vec::new();
    for (id, body) in [
        ("trf_first", "Fuel retention for the north zone"),
        ("trf_second", "Fuel retention for the south zone"),
    ] {
        let reply = node.dispatch(request(&credential, "filing.ingest", BTreeMap::from([
            ("record_kind".into(), JsonValue::string("tariff_doc")),
            ("tariff_id".into(), JsonValue::string(id)),
            ("pipeline_id".into(), JsonValue::string("C000412")),
            ("section_id".into(), JsonValue::string("6.1")),
            ("title".into(), JsonValue::string("Fuel sheet")),
            ("body".into(), JsonValue::string(body)),
        ])));
        assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
        let root = Digest::parse_hex(reply.envelope.data()["cas_root"].as_str().unwrap()).unwrap();
        cuts.push((reply.envelope.anchor().unwrap().to_owned(), root));
    }
    let search = |node: &mut ServiceNode, query: &str, as_of: Option<JsonValue>| {
        let mut args = BTreeMap::from([("query".into(), JsonValue::string(query))]);
        if let Some(anchor) = as_of {
            args.insert("as_of".into(), anchor);
        }
        node.dispatch(request(&credential, "tariff.search", args))
    };
    let ids = |reply: &ServiceReply| -> Vec<String> {
        assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
        let JsonValue::Array(rows) = &reply.envelope.data()["rows"] else { panic!("rows missing") };
        rows.iter().map(|row| row.get("tariff_id").unwrap().as_str().unwrap().to_owned()).collect()
    };
    let (first, latest) = (cuts[0].0.as_str(), cuts[1].0.as_str());

    let now = search(&mut node, "retention", None);
    assert_eq!(ids(&now), ["trf_first", "trf_second"]);
    assert_eq!(now.envelope.anchor(), Some(latest));
    let earlier = search(&mut node, "retention", Some(JsonValue::string(first)));
    assert_eq!(ids(&earlier), ["trf_first"]);
    assert_eq!(earlier.envelope.anchor(), Some(first));
    for invalid in [JsonValue::string("anc_8888888888888888"), JsonValue::unsigned(1)] {
        let refused = search(&mut node, "retention", Some(invalid));
        assert_eq!(refused.envelope.refusal().unwrap().code(), 201, "{}", refused.human);
        assert!(!refused.envelope.data().contains_key("rows"));
    }

    let (manifest, _) = node.cas().get_verified(cuts[1].1).unwrap();
    let chunk = node.cas().chunk_path(manifest.chunks[0].digest);
    let mut bytes = fs::read(&chunk).unwrap();
    bytes[0] ^= 1;
    fs::write(&chunk, bytes).unwrap();
    let damaged = search(&mut node, "retention", None);
    assert_degraded(&damaged);
    assert_eq!(damaged.envelope.anchor(), Some(latest));
    // Neither the older cut nor a search that only matches the intact text
    // depends on the damaged object.
    assert_eq!(ids(&search(&mut node, "retention", Some(JsonValue::string(first)))), ["trf_first"]);
    assert_eq!(ids(&search(&mut node, "north", None)), ["trf_first"]);

    drop(node);
    let Err(error) = open(&dir) else { panic!("restart accepted a damaged tariff text") };
    assert!(error.contains("CAS source verification failed"), "{error}");
}

#[test]
fn rebuild_requires_exact_source_subject_and_one_revision_per_batch() {
    let valid = br#"{"fact_id":"ff_bound","company_id":"C000412","form_kind":"FORM-6","report_year":2024,"amount_mantissa":"12","amount_scale":0}"#;
    for fault in ["none", "absent-root", "different-source", "wrong-subject", "malformed", "duplicate"] {
        let dir = scratch(fault);
        let mut cas = CasStore::open(dir.join("cas")).unwrap();
        let payload = if fault == "malformed" { b"not a filing".as_slice() } else { valid.as_slice() };
        let source_bytes = if fault == "different-source" { b"unrelated source".as_slice() } else { payload };
        let (manifest, _) = cas.put_bytes(source_bytes).unwrap();
        let delta = DeltaRecord {
            subject: if fault == "wrong-subject" { "ff_different" } else { "ff_bound" }.into(),
            kind: "filing.fact".into(), lane: "operator".into(),
            cas_root: (fault != "absent-root").then_some(manifest.root),
            refs: vec![], payload: payload.to_vec(),
        };
        let deltas = if fault == "duplicate" { vec![delta.clone(), delta] } else { vec![delta] };
        let mut ledger = LedgerStore::open(dir.join("ledger"), "local_testfs").unwrap();
        ledger.append_batch(
            ContextId::CellFil, "binding-test", "filing-writer", "test", hash(b"test-stack"),
            DurabilityClass::Durable, deltas, vec![],
            Some(TimeEvidence::new(TimeSource::Filing, Instant::from_unix_seconds(1_751_328_000), Some(1)).unwrap()),
        ).unwrap();
        drop(ledger);
        drop(cas);
        match (fault, open(&dir)) {
            ("none", Ok(mut node)) => {
                let credential = reader(&mut node);
                let read = node.dispatch(request(&credential, "filing.get", BTreeMap::from([
                    ("fact_id".into(), JsonValue::string("ff_bound")),
                ])));
                assert_eq!(read.exit, ExitCode::Ok, "{}", read.human);
                assert_eq!(read.envelope.data()["amount_mantissa"], JsonValue::string("12"));
            }
            ("none", Err(error)) => panic!("valid source binding failed: {error}"),
            (_, Ok(_)) => panic!("rebuild accepted {fault}"),
            (_, Err(error)) => assert!(error.contains("filing evidence"), "{fault}: {error}"),
        }
    }
}
