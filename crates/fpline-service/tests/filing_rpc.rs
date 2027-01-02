//! RPC composition over the canonical extracted-filing authority.
//! All issuer, publication and timestamp-receipt inputs are declared synthetic.
#![cfg(feature = "m0")]
#[path = "../../fpline-claim/tests/common/mod.rs"]
mod common;
#[path = "../../fpline-claim/tests/records_common/mod.rs"]
mod records_common;
#[path = "../../fpline-harvest/tests/source_common/mod.rs"]
mod source_common;
mod filing_rpc_common;
#[path = "support/gate_reply.rs"]
mod gate_reply;

use std::{collections::{BTreeMap, BTreeSet}, fs, path::{Path, PathBuf}};
use fpline_claim::{DisclosureForm, FilingVintage};
use fpline_core::hash::hash;
use fpline_envelope::{ExitCode, JsonValue};
use fpline_ledger::ContextId;
use fpline_service::{CallerSurface, ServiceRoleCap, ServiceReply, ServiceRequest, filing_access::{FilingReadConfig, FilingReader}};
use fpline_time::{AvailabilityTime, SupportedTime};
use filing_rpc_common::{Filing, Rig, filing, registry, sha};
use source_common::{at, id, world};

type Args = BTreeMap<String, JsonValue>;

fn call(rig: &mut Rig, verb: &str, args: Args, key: Option<&str>) -> ServiceReply {
    rig.node.dispatch(ServiceRequest {
        credential: rig.credential.clone(), peer_uid: 501, audience: "fplined".into(),
        verb: verb.into(), args, idempotency_key: key.map(str::to_owned),
    })
}
fn read_config(rig: &Rig) -> FilingReadConfig {
    let mut usage = rig.fixture.usage.clone();
    usage.form = DisclosureForm::TypedValue;
    FilingReadConfig::new(registry(), rig.fixture.disclosure.clone(), BTreeMap::from([
        (id("reader"), FilingReader { scope: rig.scope.clone(), purpose: id("analysis"), usage }),
    ])).unwrap()
}
fn configure(rig: &mut Rig) {
    let config = read_config(rig);
    rig.node.configure_filing_reads(config).unwrap();
}
fn get_args(filing: &Filing, anchor: &str, vintage: Option<u64>) -> Args {
    let mut args = BTreeMap::from([
        ("fact_id".into(), JsonValue::string(filing.extracted.fact().id().as_str())),
        ("as_of".into(), JsonValue::string(anchor)),
    ]);
    if let Some(vintage) = vintage { args.insert("vintage".into(), JsonValue::unsigned(vintage)); }
    args
}
fn register_args(filing: &Filing, anchor: &str) -> Args {
    BTreeMap::from([
        ("question_id".into(), JsonValue::string("Q-CANONICAL-SOURCE")),
        ("respondent_id".into(), JsonValue::string("C001060")),
        ("target_start_unix_secs".into(), JsonValue::unsigned(2_000_000_000)),
        ("law_kind".into(), JsonValue::string("gaussian")),
        ("mean".into(), JsonValue::string("0")),
        ("std_dev".into(), JsonValue::string("1")),
        ("filing_facts".into(), JsonValue::Array(vec![JsonValue::string(filing.extracted.fact().id().as_str())])),
        ("as_of".into(), JsonValue::string(anchor)),
    ])
}
fn show_args(registration: &str) -> Args {
    BTreeMap::from([("registration_id".into(), JsonValue::string(registration))])
}
fn text(reply: &ServiceReply, field: &str) -> String {
    reply.envelope.data()[field].as_str().unwrap().to_owned()
}
fn assert_ok(reply: &ServiceReply) {
    assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
}
fn assert_denied(reply: &ServiceReply) {
    assert_ne!(reply.exit, ExitCode::Ok, "{}", reply.human);
    assert!(reply.envelope.refusal().is_some(), "{}", reply.human);
    for field in ["raw_token", "value", "opening", "registration", "source_digests",
        "commitment_digest", "resolution_digest", "correction_digest"]
    {
        assert!(!reply.envelope.data().contains_key(field), "refusal exposed {field}");
    }
}
fn source_roots(reply: &ServiceReply) -> BTreeSet<String> {
    assert_ok(reply);
    let Some(JsonValue::Array(roots)) = reply.envelope.data()["registration"].get("source_digests")
        else { panic!("forecast registration must retain its complete source commitment") };
    roots.iter().map(|root| root.as_str().unwrap().to_owned()).collect()
}
fn durable_tree(root: &Path) -> BTreeMap<PathBuf, Option<Vec<u8>>> {
    fn visit(root: &Path, dir: &Path, out: &mut BTreeMap<PathBuf, Option<Vec<u8>>>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            let relative = path.strip_prefix(root).unwrap().to_owned();
            if path.is_dir() { out.insert(relative, None); visit(root, &path, out); }
            else { out.insert(relative, Some(fs::read(path).unwrap())); }
        }
    }
    let mut files = BTreeMap::new();
    visit(root, root, &mut files);
    files
}

#[test]
fn filing_get_returns_typed_source_record_at_exact_cut_and_requires_current_config_after_restart() {
    let original = filing("0012.500", FilingVintage::OriginallyFiled, -20, "v1", None);
    let revised = filing("88", FilingVintage::Amended(1), 150, "v1", None);
    let mut rig = Rig::new(&[&original, &revised]);
    let (raw, witness) = rig.input(&original, 0);
    let first = rig.admit(&original, &raw, &witness, "rpc-original", 100,
        AvailabilityTime::at(at(20)), None);
    configure(&mut rig);
    let first_get = call(&mut rig, "filing.get", get_args(&original, &first.anchor, Some(first.receipt.committed.seq)), None);
    assert_ok(&first_get);
    let data = first_get.envelope.data();
    assert_eq!(data["record_kind"].as_str(), Some("source_extracted_filing"));
    assert_eq!(data["fact_id"].as_str(), Some(original.extracted.fact().id().as_str()));
    assert_eq!(data["raw_token"].as_str(), Some("0012.500"));
    assert_eq!(data["source_sha256"], JsonValue::string(sha(original.xml.as_bytes()).to_hex()));
    assert_eq!(data["value"].get("kind").and_then(JsonValue::as_str), Some("reported_quantity"));
    assert_eq!(data["value"].get("mantissa").and_then(JsonValue::as_str), Some("12500"));
    assert_eq!(data["value"].get("scale"), Some(&JsonValue::unsigned(3)));
    assert_eq!(data["value"].get("source_scale"), Some(&JsonValue::unsigned(3)));
    assert_eq!(data["value"].get("unit").and_then(JsonValue::as_str), Some("Dth"));
    assert_eq!(data["value"].get("accuracy").unwrap().get("raw").and_then(JsonValue::as_str), Some("INF"));
    assert!(!data.contains_key("amount_mantissa"));
    assert_eq!(data["cell_src_seq"], JsonValue::unsigned(raw.committed.seq));
    assert_eq!(data["source_cas_digest"], JsonValue::string(raw.raw.cas_root.to_hex()));
    assert_eq!(data["availability_witness_cas_digest"], JsonValue::string(witness.raw.cas_root.to_hex()));
    assert_eq!(data["extraction"].get("coordinate").unwrap().get("kind").and_then(JsonValue::as_str), Some("xbrl"));
    assert_eq!(first_get.envelope.anchor(), Some(first.anchor.as_str()));

    let (raw2, witness2) = rig.input(&revised, 200);
    let second = rig.admit(&revised, &raw2, &witness2, "rpc-revised", 300,
        AvailabilityTime::at(at(250)), Some(original.extracted.fact().id().clone()));
    let old = call(&mut rig, "filing.get", get_args(&original, &first.anchor, None), None);
    assert_ok(&old);
    assert_eq!(old.envelope.data(), first_get.envelope.data(), "later issuer amendments cannot change an exact older read");
    assert_eq!(old.envelope.anchor(), Some(first.anchor.as_str()));
    let current = call(&mut rig, "filing.get", get_args(&revised, &second.anchor, Some(second.receipt.committed.seq)), None);
    assert_ok(&current);
    assert_eq!(text(&current, "raw_token"), "88");
    let future = call(&mut rig, "filing.get", get_args(&revised, &first.anchor, Some(second.receipt.committed.seq)), None);
    assert_denied(&future);
    let wrong_vintage = call(&mut rig, "filing.get", get_args(&original, &second.anchor, Some(second.receipt.committed.seq)), None);
    assert_denied(&wrong_vintage);

    rig.set_time(350);
    rig = rig.reopen();
    assert_denied(&call(&mut rig, "filing.get", get_args(&original, &first.anchor, None), None));
    configure(&mut rig);
    let restored = call(&mut rig, "filing.get", get_args(&original, &first.anchor, None), None);
    assert_ok(&restored);
    assert_eq!(restored.envelope.data(), first_get.envelope.data());
    assert_eq!(restored.envelope.anchor(), Some(first.anchor.as_str()));
}

#[test]
fn forecast_replays_frozen_filing_selection_but_current_revocation_blocks_every_consumer() {
    let original = filing("0012.500", FilingVintage::OriginallyFiled, -20, "v1", None);
    let revised = filing("88", FilingVintage::Amended(1), 150, "v1", None);
    let mut rig = Rig::new(&[&original, &revised]);
    let (raw, witness) = rig.input(&original, 0);
    let first = rig.admit(&original, &raw, &witness, "forecast-original", 100,
        AvailabilityTime::at(at(20)), None);
    configure(&mut rig);
    let mut required_roots: BTreeSet<_> = rig.node.ledger().batches_for(ContextId::CellFil)[0].deltas
        .iter().filter_map(|delta| delta.cas_root).map(|root| root.to_hex()).collect();
    required_roots.extend([raw.raw.cas_root.to_hex(), witness.raw.cas_root.to_hex()]);
    assert_eq!(required_roots.len(), 5, "admission, fact, act, raw and availability witness are distinct evidence");
    rig.set_time(110);
    let args = register_args(&original, &first.anchor);
    let registration_key = "canonical-filing-forecast";
    let registration = call(&mut rig, "forecast.register", args.clone(), Some(registration_key));
    assert_ok(&registration);
    assert_eq!(text(&registration, "input_anchor"), first.anchor);
    let registration_id = text(&registration, "registration_id");
    let initial_show = call(&mut rig, "forecast.show", show_args(&registration_id), None);
    let frozen_roots = source_roots(&initial_show);
    assert!(required_roots.is_subset(&frozen_roots), "forecast must bind every retained filing dependency");
    let forecast_head = rig.node.ledger().head(ContextId::CellFcst);
    let replay = call(&mut rig, "forecast.register", args.clone(), Some(registration_key));
    assert_ok(&replay);
    assert_eq!(replay.envelope.data()["already_prepared"], JsonValue::Bool(true));
    assert_eq!(rig.node.ledger().head(ContextId::CellFcst), forecast_head);

    let (raw2, witness2) = rig.input(&revised, 200);
    let second = rig.admit(&revised, &raw2, &witness2, "forecast-revised", 300,
        AvailabilityTime::at(at(250)), Some(original.extracted.fact().id().clone()));
    // Exact record display is separate from operational LatestAsKnownAt use.
    assert_denied(&call(&mut rig, "forecast.register", register_args(&original, &second.anchor), Some("superseded-at-new-cut")));
    assert_denied(&call(&mut rig, "forecast.register", register_args(&revised, &first.anchor), Some("future-at-old-cut")));
    let revised_registration = call(&mut rig, "forecast.register", register_args(&revised, &second.anchor), Some("revised-at-new-cut"));
    assert_ok(&revised_registration);
    let new_registration_id = text(&revised_registration, "registration_id");
    let after_amendment = call(&mut rig, "forecast.show", show_args(&registration_id), None);
    assert_eq!(source_roots(&after_amendment), frozen_roots);

    rig.set_time(350);
    rig = rig.reopen();
    assert_denied(&call(&mut rig, "forecast.show", show_args(&registration_id), None));
    configure(&mut rig);
    let reopened = call(&mut rig, "forecast.show", show_args(&registration_id), None);
    assert_eq!(source_roots(&reopened), frozen_roots);
    let before_replay = rig.node.ledger().head(ContextId::CellFcst);
    let replay = call(&mut rig, "forecast.register", args.clone(), Some(registration_key));
    assert_ok(&replay);
    assert_eq!(rig.node.ledger().head(ContextId::CellFcst), before_replay);

    rig.set_time(400);
    let resolution = resolution_args(&registration_id, &text(&registration, "commitment_digest"));
    let resolution_key = key(&registration_id, "resolve", 0);
    let resolved = call(&mut rig, "forecast.resolve", resolution.clone(), Some(&resolution_key));
    assert_ok(&resolved);
    rig.set_time(401);
    let correction = correction_args(&registration_id, &text(&resolved, "resolution_digest"));
    let correction_key = key(&registration_id, "correction", 0);
    let corrected = call(&mut rig, "forecast.resolve", correction.clone(), Some(&correction_key));
    assert_ok(&corrected);
    let history = call(&mut rig, "forecast.show", show_args(&registration_id), None);
    assert_ok(&history);
    assert_eq!(history.envelope.data()["counted_eligible"], JsonValue::Bool(false), "synthetic proof is not authenticated external evidence");

    let earlier_policy = read_config(&rig);
    rig.fixture.current_rights.clear();
    rig.fixture.refresh_disclosure(2);
    rig.set_time(402);
    configure(&mut rig);
    let heads = rig.node.ledger().all_heads();
    let roots = rig.node.cas().published_roots().clone();
    let files = durable_tree(&rig.dir);
    for (verb, request) in [
        ("filing.get", get_args(&original, &first.anchor, None)),
        ("forecast.show", show_args(&registration_id)),
        ("explain.id", BTreeMap::from([("id".into(), JsonValue::string(&registration_id))])),
    ] {
        assert_denied(&call(&mut rig, verb, request, None));
    }
    for replay_key in [registration_key, "fresh-after-revocation"] {
        assert_denied(&call(&mut rig, "forecast.register", args.clone(), Some(replay_key)));
    }
    let next_correction = correction_args(&registration_id, &text(&corrected, "correction_digest"));
    let new_resolution = resolution_args(&new_registration_id, &text(&revised_registration, "commitment_digest"));
    for (request, replay_key) in [
        (resolution, resolution_key), (correction, correction_key),
        (next_correction, key(&registration_id, "correction", 1)),
        (new_resolution, key(&new_registration_id, "resolve", 0)),
    ] {
        assert_denied(&call(&mut rig, "forecast.resolve", request, Some(&replay_key)));
    }
    assert_eq!(rig.node.ledger().all_heads(), heads);
    assert_eq!(rig.node.cas().published_roots(), &roots);
    assert_eq!(durable_tree(&rig.dir), files, "refused reads and writes must not persist any state");
    assert!(rig.node.configure_filing_reads(earlier_policy).is_err(), "historic policy cannot restore revoked access");
}

#[test]
fn forecast_cannot_use_unknown_or_straddling_availability_by_advancing_current_read_time() {
    for availability in [AvailabilityTime::Unknown,
        AvailabilityTime::Supported(SupportedTime::new(at(90), at(120)).unwrap())]
    {
        let source = filing("0012.500", FilingVintage::OriginallyFiled, -20, "v1", None);
        let mut rig = Rig::new(&[&source]);
        let (raw, witness) = rig.input(&source, 0);
        let committed = rig.admit(&source, &raw, &witness, "unavailable-at-cut", 100, availability, None);
        configure(&mut rig);
        rig.set_time(150);
        let heads = rig.node.ledger().all_heads();
        let files = durable_tree(&rig.dir);
        assert_denied(&call(&mut rig, "forecast.register", register_args(&source, &committed.anchor), Some("no-lookahead")));
        assert_eq!(rig.node.ledger().all_heads(), heads);
        assert_eq!(durable_tree(&rig.dir), files);
    }
}

fn key(registration: &str, action: &str, generation: u64) -> String {
    format!("fpline1:{}:fc:C001060:{registration}:{action}:g{generation}", world())
}
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
fn resolution_args(registration: &str, commitment: &str) -> Args {
    let proof = format!("synthetic-storage-fixture:{commitment}").into_bytes();
    BTreeMap::from([
        ("registration_id".into(), JsonValue::string(registration)),
        ("receipt_unix_secs".into(), JsonValue::unsigned(1_900_000_000)),
        ("disclosure_unix_secs".into(), JsonValue::unsigned(2_100_000_000)),
        ("trust_anchor_digest".into(), JsonValue::string(hash(b"synthetic-pin").to_hex())),
        ("receipt_token_digest".into(), JsonValue::string(hash(&proof).to_hex())),
        ("proof_hex".into(), JsonValue::string(hex(&proof))),
        ("observation_source_digest".into(), JsonValue::string(hash(b"synthetic-observation").to_hex())),
        ("disclosure_locator".into(), JsonValue::string("fixture:canonical-filing-observation")),
        ("outcome_value".into(), JsonValue::string("0.1")),
    ])
}
fn correction_args(registration: &str, predecessor: &str) -> Args {
    BTreeMap::from([
        ("registration_id".into(), JsonValue::string(registration)),
        ("correction".into(), JsonValue::string("uncounted")),
        ("reason".into(), JsonValue::string("synthetic earlier disclosure evidence")),
        ("evidence_locator".into(), JsonValue::string("fixture:earlier-disclosure")),
        ("evidence_hex".into(), JsonValue::string(hex(b"retained synthetic correction bytes"))),
        ("expect_predecessor".into(), JsonValue::string(predecessor)),
    ])
}


#[test]
fn explain_source_filing_returns_verified_lineage_and_obeys_cut_and_current_grants() {
    let filing = filing("0012.500", FilingVintage::OriginallyFiled, -20, "v1", None);
    let mut rig = Rig::new(&[&filing]);
    let (raw, witness) = rig.input(&filing, 0);
    let before = call(&mut rig, "doctor.run", BTreeMap::new(), None).envelope.anchor().unwrap().to_owned();
    let admitted = rig.admit(&filing, &raw, &witness, "explain-original", 100,
        AvailabilityTime::at(at(20)), None);
    configure(&mut rig);
    let credential = rig.node.sessions_mut().issue("reader",
        [ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead].into_iter().collect(),
        CallerSurface::Service, "fplined", 501);
    let lookup = |node: &mut fpline_service::ServiceNode, id: &str, anchor: &str| {
        node.dispatch(ServiceRequest {
            credential: credential.clone(), peer_uid: 501, audience: "fplined".into(),
            verb: "explain.id".into(), idempotency_key: None,
            args: BTreeMap::from([("id".into(), JsonValue::string(id)), ("as_of".into(), JsonValue::string(anchor))]),
        })
    };
    let id = filing.extracted.fact().id().as_str();
    let known = lookup(&mut rig.node, id, &admitted.anchor);
    assert_ok(&known);
    assert_eq!(known.envelope.verb(), "explain.id");
    assert_eq!(known.envelope.anchor(), Some(admitted.anchor.as_str()));
    assert_eq!(known.envelope.data()["source_sha256"], JsonValue::string(sha(filing.xml.as_bytes()).to_hex()));
    assert_eq!(known.envelope.data()["cell_src_seq"], JsonValue::unsigned(raw.committed.seq));
    assert_eq!(known.envelope.data()["availability_witness_cas_digest"], JsonValue::string(witness.raw.cas_root.to_hex()));
    assert!(!known.envelope.data().contains_key("raw_token"));

    let absent = format!("ff_{}", "ab".repeat(32));
    assert_eq!(lookup(&mut rig.node, id, &before).envelope, lookup(&mut rig.node, &absent, &before).envelope);
    rig.fixture.current_rights.clear();
    rig.fixture.refresh_disclosure(2);
    configure(&mut rig);
    let revoked = lookup(&mut rig.node, id, &admitted.anchor);
    assert_eq!(revoked.envelope.refusal().unwrap().title(), "NoClaimInDomain");
    assert!(revoked.envelope.refusal().unwrap().why().starts_with("RecordNotFound: "), "{}", revoked.human);
    assert_eq!(revoked.envelope, lookup(&mut rig.node, &absent, &admitted.anchor).envelope);
}

#[test]
fn filing_question_continues_at_the_original_cut_after_another_issuer_files() {
    // Cross the real 32-row question limit. All companies use the same
    // source, so an accidental source-wide answer to a CID query is visible.
    let filings: Vec<_> = (0..34).map(|n| {
        filing_rpc_common::filing_with_company_label(
            "7", FilingVintage::OriginallyFiled, n * 100 - 20, "v1", None,
            fpline_claim::Label::public(), &format!("C{:06}", 1000 + n),
        )
    }).collect();
    let mut rig = Rig::new(&filings.iter().collect::<Vec<_>>());
    let writer = rig.credential.clone();
    let reader = rig.node.sessions_mut().issue("reader",
        [ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead].into_iter().collect(),
        CallerSurface::Service, "fplined", 501);
    let (raw, witness) = rig.input(&filings[0], 0);
    let from = call(&mut rig, "doctor.run", Args::new(), None).envelope.anchor().unwrap().to_owned();
    rig.admit(&filings[0], &raw, &witness, "changes-0", 50, AvailabilityTime::at(at(20)), None);
    let admit = |rig: &mut Rig, n: usize| {
        let start = n as i64 * 100;
        let (raw, witness) = rig.input(&filings[n], start);
        rig.admit(&filings[n], &raw, &witness, &format!("changes-{n}"), start + 50,
            AvailabilityTime::at(at(start + 20)), None).anchor
    };
    for n in 1..32 { admit(&mut rig, n); }
    let pinned = admit(&mut rig, 32);
    configure(&mut rig);
    rig.credential = reader.clone();
    let request = |subject: &str| Args::from([
        ("question_id".into(), JsonValue::string("Q-DATA-03")),
        ("subject".into(), JsonValue::string(subject)),
        ("from".into(), JsonValue::string(&from)),
    ]);
    let page = |reply: &ServiceReply| {
        assert_ok(reply);
        let JsonValue::Array(steps) = &reply.envelope.data()["steps"] else { panic!("missing steps") };
        let Some(JsonValue::Object(data)) = steps[0].get("envelope").and_then(|e| e.get("data")) else {
            panic!("missing anchor diff");
        };
        data.clone()
    };
    let heads = rig.node.ledger().all_heads();
    let single = page(&call(&mut rig, "question.run", request("C001032"), None));
    let JsonValue::Array(last) = &single["entries"] else { panic!("missing CID entries") };
    assert_eq!(last.len(), 1);
    assert_eq!(last[0].get("subject").unwrap().as_str(), Some(filings[32].extracted.fact().id().as_str()));
    let answer = call(&mut rig, "question.run", request("fixture.one"), None);
    let first = page(&answer);
    assert_eq!(first["complete"], JsonValue::Bool(false));
    let JsonValue::Array(rows) = &first["entries"] else { panic!("missing source entries") };
    assert_eq!(rows.len(), 32);
    for (row, filing) in rows.iter().zip(&filings) {
        assert_eq!(row.get("subject").unwrap().as_str(), Some(filing.extracted.fact().id().as_str()));
    }
    let [action] = answer.envelope.next_actions() else { panic!("expected a single continuation") };
    assert_eq!(action.verb_id(), Some("anchor.diff"));
    assert_eq!(action.args()["to"], JsonValue::string(&pinned));
    assert_eq!(action.args()["cursor"], first["next_cursor"]);
    assert_eq!(action.args()["subject"], JsonValue::string("fixture.one"));
    assert_eq!(heads, rig.node.ledger().all_heads());
    rig.credential = writer;
    assert_ne!(admit(&mut rig, 33), pinned);
    rig.credential = reader;
    let tail = call(&mut rig, "anchor.diff", action.args().clone(), None);
    assert_ok(&tail);
    assert_eq!(tail.envelope.anchor(), Some(pinned.as_str()));
    assert_eq!(tail.envelope.data()["entries"], single["entries"]);
    assert_eq!(tail.envelope.data()["seen_delta_count"], JsonValue::unsigned(33));
    assert_eq!(tail.envelope.data()["complete"], JsonValue::Bool(true));
    assert!(tail.envelope.next_actions().is_empty());
}

#[test]
fn filing_diff_counts_only_currently_authorized_admissions_and_rechecks_cursors() {
    let original = filing("0012.500", FilingVintage::OriginallyFiled, -20, "v1", None);
    let revised = filing("88", FilingVintage::Amended(1), 150, "v1", None);
    let mut rig = Rig::new(&[&original, &revised]);
    let (raw, witness) = rig.input(&original, 0);
    let before = call(&mut rig, "doctor.run", Args::new(), None).envelope.anchor().unwrap().to_owned();
    let first = rig.admit(&original, &raw, &witness, "diff-original", 100, AvailabilityTime::at(at(20)), None);
    let (raw2, witness2) = rig.input(&revised, 200);
    let second = rig.admit(&revised, &raw2, &witness2, "diff-revision", 300,
        AvailabilityTime::at(at(250)), Some(original.extracted.fact().id().clone()));
    let heads = rig.node.ledger().all_heads();
    let query = Args::from([
        ("from".into(), JsonValue::string(&before)),
        ("to".into(), JsonValue::string(&second.anchor)),
        ("kind".into(), JsonValue::string("filing.admitted")),
        ("limit".into(), JsonValue::unsigned(1)),
    ]);
    let empty = |reply: ServiceReply| {
        assert_ok(&reply);
        let data = reply.envelope.data();
        assert_eq!(data["entries"], JsonValue::Array(vec![]));
        assert_eq!(data["counts"], JsonValue::Object(Args::new()));
        assert_eq!(data["seen_delta_count"], JsonValue::unsigned(0));
        assert_eq!(data["complete"], JsonValue::Bool(true));
        assert_eq!(data["next_cursor"], JsonValue::Null);
        assert!(reply.envelope.next_actions().is_empty());
    };
    // OperatorRead alone does not grant even admission existence.
    empty(call(&mut rig, "anchor.diff", query.clone(), None));
    configure(&mut rig);
    rig.credential = rig.node.sessions_mut().issue("reader",
        [ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead].into_iter().collect(),
        CallerSurface::Service, "fplined", 501);
    let one = call(&mut rig, "anchor.diff", query.clone(), None);
    assert_ok(&one);
    let next = one.envelope.next_actions().first().unwrap().args().clone();
    let two = call(&mut rig, "anchor.diff", next.clone(), None);
    assert_ok(&two);
    for (reply, commit, kind, count) in [
        (&one, &first, "originally_filed", 1), (&two, &second, "amended", 2),
    ] {
        let data = reply.envelope.data();
        let JsonValue::Array(rows) = &data["entries"] else { panic!("missing rows") };
        assert_eq!(rows.len(), 1);
        let row = &rows[0];
        assert_eq!(row.get("subject").unwrap().as_str(), Some(commit.receipt.fact.as_str()));
        assert_eq!(row.get("issuer_vintage").unwrap().get("kind").unwrap().as_str(), Some(kind));
        assert!(row.get("value").is_none() && row.get("raw_token").is_none());
        assert_eq!(data["seen_delta_count"], JsonValue::unsigned(count));
        assert_eq!(data["complete"], JsonValue::Bool(count == 2));
    }
    let mut by_id = query.clone();
    by_id.remove("kind");
    by_id.insert("subject".into(), JsonValue::string(first.receipt.fact.as_str()));
    let selected = call(&mut rig, "anchor.diff", by_id.clone(), None);
    assert_ok(&selected);
    assert_eq!(selected.envelope.data()["entries"], one.envelope.data()["entries"]);
    assert_eq!(selected.envelope.data()["complete"], JsonValue::Bool(true));
    let mut generic = query.clone();
    generic.remove("kind");
    generic.insert("limit".into(), JsonValue::unsigned(100));
    let log = Args::from([("context".into(), JsonValue::string("CELL-FIL"))]);
    let logs = call(&mut rig, "log.show", log, None);
    assert_ok(&logs);
    let log_bytes = String::from_utf8(logs.envelope.encode_line().unwrap()).unwrap();
    for batch in rig.node.ledger().batches_for(ContextId::CellFil) {
        assert!(!log_bytes.contains(&batch.batch_id));
    }
    let changes = |subject: &str| Args::from([
        ("question_id".into(), JsonValue::string("Q-DATA-03")),
        ("subject".into(), JsonValue::string(subject)),
        ("from".into(), JsonValue::string(&before)),
    ]);
    let page = |reply: &ServiceReply| {
        assert_ok(reply);
        let data = reply.envelope.data();
        assert_eq!(data["authority_unchanged"], JsonValue::Bool(true));
        let JsonValue::Array(steps) = &data["steps"] else { panic!("missing diff") };
        assert_eq!(steps.len(), 1);
        assert_eq!(steps[0].get("verb").unwrap().as_str(), Some("anchor.diff"));
        let diff = steps[0].get("envelope").unwrap().get("data").unwrap();
        assert_eq!(diff.get("complete"), Some(&JsonValue::Bool(true)));
        let JsonValue::Array(entries) = diff.get("entries").unwrap() else { panic!("missing changes") };
        assert_eq!(diff.get("delta_count"), Some(&JsonValue::unsigned(entries.len() as u64)));
        entries.clone()
    };
    let answer = call(&mut rig, "question.run", changes("C001060"), None);
    let entries = page(&answer);
    assert_eq!(entries.len(), 2);
    assert_eq!(answer.envelope.anchor(), Some(second.anchor.as_str()));
    for (entry, source, commit, vintage) in [
        (&entries[0], &raw, &first, "originally_filed"), (&entries[1], &raw2, &second, "amended"),
    ] {
        assert_eq!(entry.get("subject").unwrap().as_str(), Some(commit.receipt.fact.as_str()));
        assert_eq!(entry.get("company_id").unwrap().as_str(), Some("C001060"));
        assert_eq!(entry.get("source_key").unwrap().as_str(), Some("fixture.one"));
        assert_eq!(entry.get("raw_sha256"), Some(&JsonValue::string(source.raw.source_sha256.to_hex())));
        assert!(entry.get("value").is_none() && entry.get("raw_token").is_none());
        assert!(answer.human.contains(commit.receipt.fact.as_str()) && answer.human.contains(vintage));
    }
    let mut by_source = changes("fixture.one");
    by_source.insert("to".into(), JsonValue::string("latest"));
    assert_eq!(page(&call(&mut rig, "question.run", by_source.clone(), None)), entries);
    by_source.insert("to".into(), JsonValue::string(&first.anchor));
    assert_eq!(page(&call(&mut rig, "question.run", by_source.clone(), None)), entries[..1]);
    by_source.insert("as_of".into(), JsonValue::string(&second.anchor));
    for invalid in [by_source, changes("fixture..one"), changes("C1060"), changes("47")] {
        let refused = call(&mut rig, "question.run", invalid, None);
        assert_eq!(refused.envelope.refusal().unwrap().code(), 201);
    }
    for miss in ["fixture.other", "C001061"] {
        assert!(page(&call(&mut rig, "question.run", changes(miss), None)).is_empty());
    }
    let mut scoped = query.clone();
    scoped.insert("kind".into(), JsonValue::string("CELL-SRC,CELL-FIL"));
    assert_eq!(call(&mut rig, "anchor.diff", scoped.clone(), None).envelope.refusal().unwrap().code(), 201);
    scoped.insert("subject".into(), JsonValue::string("fixture.one"));
    let part = call(&mut rig, "anchor.diff", scoped, None);
    assert_ok(&part);
    assert_eq!(part.envelope.data()["entries"], JsonValue::Array(entries[..1].to_vec()));
    let resume = part.envelope.next_actions()[0].args().clone();
    let mut wrong = resume.clone();
    wrong.insert("subject".into(), JsonValue::string("C001060"));
    assert_eq!(call(&mut rig, "anchor.diff", wrong, None).envelope.refusal().unwrap().code(), 305);
    let rest = call(&mut rig, "anchor.diff", resume.clone(), None);
    assert_ok(&rest);
    assert_eq!(rest.envelope.data()["entries"], JsonValue::Array(entries[1..].to_vec()));
    let operator = rig.credential.clone();
    rig.credential = rig.node.sessions_mut().issue("reader",
        [ServiceRoleCap::PublicRead].into_iter().collect(), CallerSurface::Service, "fplined", 501);
    let denied = call(&mut rig, "question.run", changes("fixture.one"), None);
    assert_eq!(denied.envelope.refusal().unwrap().code(), 306);
    let bytes = String::from_utf8(denied.envelope.encode_line().unwrap()).unwrap();
    for secret in [first.receipt.fact.as_str(), second.receipt.fact.as_str(), "raw_sha256", "counts"] {
        assert!(!bytes.contains(secret));
    }
    rig.credential = operator;
    rig.fixture.current_rights.clear();
    rig.fixture.refresh_disclosure(2);
    configure(&mut rig);
    assert!(page(&call(&mut rig, "question.run", changes("C001060"), None)).is_empty());
    assert_eq!(call(&mut rig, "anchor.diff", resume, None).envelope.refusal().unwrap().code(), 305);
    let expired = call(&mut rig, "anchor.diff", next, None);
    assert_eq!(expired.envelope.refusal().unwrap().code(), 305);
    assert!(!expired.envelope.data().contains_key("counts"));
    empty(call(&mut rig, "anchor.diff", query, None));
    empty(call(&mut rig, "anchor.diff", by_id, None));
    let all = call(&mut rig, "anchor.diff", generic, None);
    assert_ok(&all);
    let bytes = String::from_utf8(all.envelope.encode_line().unwrap()).unwrap();
    for id in [first.receipt.fact.as_str(), second.receipt.fact.as_str(), "filing.admitted"] {
        assert!(!bytes.contains(id));
    }
    assert_eq!(heads, rig.node.ledger().all_heads());
}

#[test]
fn filing_question_pins_revision_provenance_and_current_permissions() {
    let original = filing("0012.500", FilingVintage::OriginallyFiled, -20, "v1", None);
    let revised = filing("88", FilingVintage::Amended(1), 150, "v1", None);
    let mut rig = Rig::new(&[&original, &revised]);
    let (raw, proof) = rig.input(&original, 0);
    let first = rig.admit(&original, &raw, &proof, "question-original", 100, AvailabilityTime::at(at(20)), None);
    let (raw2, proof2) = rig.input(&revised, 200);
    let second = rig.admit(&revised, &raw2, &proof2, "question-amended", 300,
        AvailabilityTime::at(at(250)), Some(original.extracted.fact().id().clone()));
    configure(&mut rig);
    rig.credential = rig.node.sessions_mut().issue("reader",
        [ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead].into_iter().collect(),
        CallerSurface::Service, "fplined", 501);
    let heads = rig.node.ledger().all_heads();
    let request = |record: &Filing, cut: &str, time: Option<i64>| {
        let mut args = get_args(record, cut, None);
        args.insert("question_id".into(), JsonValue::string("Q-DATA-02"));
        if let Some(t) = time {
            args.insert("cut_unix_secs".into(), JsonValue::Number(at(t).unix_seconds().to_string()));
        }
        args
    };
    for (record, cut, stamp, kind, root) in [
        (&original, &first.anchor, None, "originally_filed", raw.raw.cas_root),
        (&original, &second.anchor, None, "originally_filed", raw.raw.cas_root),
        (&original, &first.anchor, Some(100), "originally_filed", raw.raw.cas_root),
        // The decider had the revision at 250 but it entered CELL-FIL at 300.
        (&original, &second.anchor, Some(299), "originally_filed", raw.raw.cas_root),
        (&revised, &second.anchor, Some(300), "amended", raw2.raw.cas_root),
    ] {
        let answer = call(&mut rig, "question.run", request(record, cut, stamp), None);
        assert_ok(&answer);
        assert_eq!(answer.envelope.anchor(), Some(cut.as_str()));
        let data = answer.envelope.data();
        assert_eq!(data["fact_id"].as_str(), Some(record.extracted.fact().id().as_str()));
        assert_eq!(data["issuer_vintage"].get("kind").and_then(JsonValue::as_str), Some(kind));
        assert_eq!(data["raw_cas_blake3"], JsonValue::string(root.to_hex()));
        assert_eq!(data["source_trace_verified"], JsonValue::Bool(true));
        let range = data["extraction"].get("coordinate").unwrap().get("byte_range").unwrap();
        let offset = |key: &str| match range.get(key).unwrap() {
            JsonValue::Number(number) => number.parse::<usize>().unwrap(),
            other => panic!("expected byte offset, got {other:?}"),
        };
        let (start, end) = (offset("start"), offset("end"));
        assert!(start < end && end <= record.xml.len());
        assert!(answer.human.contains(&format!("Verified XBRL bytes [{start}, {end})")));
        assert_eq!(data["read_label"].as_str(), Some(if stamp.is_some() { "operational_as_known_at" } else { "exact_admission" }));
        assert_eq!(data["authority_unchanged"], JsonValue::Bool(true));
        assert_eq!(data["next_action"], JsonValue::Null);
        let JsonValue::Array(steps) = &data["steps"] else { panic!("missing evidence") };
        assert_eq!(steps.len(), 2);
        for (step, verb) in steps.iter().zip(["survey.provenance.show", "survey.vintage.get"]) {
            assert_eq!(step.get("verb").and_then(JsonValue::as_str), Some(verb));
            let envelope = step.get("envelope").unwrap();
            assert_eq!(envelope.get("anchor").and_then(JsonValue::as_str), Some(cut.as_str()));
            let fields = envelope.get("data").unwrap();
            for key in ["fact_id", "fact_digest", "raw_sha256", "issuer_vintage", "cell_fil_seq", "cell_src_seq"] {
                assert_eq!(fields.get(key), Some(&data[key]), "{key}");
            }
            assert!(fields.get("raw_token").is_none() && fields.get("value").is_none());
        }
    }
    let refused = |reply: ServiceReply, code: &str, verb: &str| {
        assert_ok(&reply);
        let data = reply.envelope.data();
        assert_eq!(data["answered_by_expected_refusal"], JsonValue::Bool(true));
        assert_eq!(data["authority_unchanged"], JsonValue::Bool(true));
        for key in ["fact_id", "issuer_vintage", "raw_sha256", "extraction", "fact_digest"] {
            assert!(!data.contains_key(key), "{key}");
        }
        let JsonValue::Array(steps) = &data["steps"] else { panic!("missing refusal") };
        assert_eq!(steps.len(), 1, "no partial proof after refusal");
        assert_eq!(steps[0].get("verb").and_then(JsonValue::as_str), Some(verb));
        let envelope = steps[0].get("envelope").unwrap();
        assert_eq!(envelope.get("anchor").unwrap(), &data["pinned_anchor"]);
        assert_eq!(envelope.get("refusal").unwrap().get("code").unwrap().as_str(), Some(code));
    };
    refused(call(&mut rig, "question.run", request(&revised, &first.anchor, None), None),
        "FPLINE-REF-246", "survey.provenance.show");
    let mut mismatch = get_args(&original, &first.anchor, None);
    mismatch.insert("expected_sha256".into(), JsonValue::string(raw2.raw.source_sha256.to_hex()));
    let mismatch = call(&mut rig, "survey.provenance.show", mismatch, None);
    assert_eq!(mismatch.envelope.refusal().unwrap().code(), 247);
    assert_eq!(mismatch.envelope.anchor(), Some(first.anchor.as_str()));
    for time in [210, 299, 310] {
        refused(call(&mut rig, "question.run", request(&revised, &second.anchor, Some(time)), None),
            "FPLINE-REF-208", "survey.vintage.get");
    }
    let stale = call(&mut rig, "question.run", request(&original, &second.anchor, Some(300)), None);
    assert_eq!(stale.envelope.refusal().unwrap().code(), 207);
    assert!(!stale.envelope.data().contains_key("extraction"));
    for (key, bad) in [("fact_id", "ff_unknown"), ("cut_unix_secs", "+1"), ("bundle", "{}")] {
        let mut invalid = request(&original, &first.anchor, None);
        invalid.insert(key.into(), JsonValue::string(bad));
        let reply = call(&mut rig, "question.run", invalid, None);
        assert_eq!(reply.exit, ExitCode::Usage);
        assert!(!reply.envelope.data().contains_key("steps"));
    }
    let mut mixed = Args::from([
        ("fact_id".into(), JsonValue::string(original.extracted.fact().id().as_str())),
        ("anchor".into(), JsonValue::string(&first.anchor)),
    ]);
    mixed.insert("bundle".into(), JsonValue::Object(Args::new()));
    assert_eq!(call(&mut rig, "survey.vintage.get", mixed, None).exit, ExitCode::Usage);
    let operator = rig.credential.clone();
    rig.credential = rig.node.sessions_mut().issue("reader",
        [ServiceRoleCap::PublicRead].into_iter().collect(), CallerSurface::Service, "fplined", 501);
    refused(call(&mut rig, "question.run", request(&original, &first.anchor, None), None),
        "FPLINE-REF-246", "survey.provenance.show");
    rig.credential = operator;
    rig.fixture.current_rights.clear();
    rig.fixture.refresh_disclosure(2);
    configure(&mut rig);
    refused(call(&mut rig, "question.run", request(&original, &first.anchor, None), None),
        "FPLINE-REF-246", "survey.provenance.show");
    assert_eq!(heads, rig.node.ledger().all_heads());
}

#[test]
fn provenance_census_checks_the_entire_authorized_history_at_each_anchor() {
    let original = filing("0012.500", FilingVintage::OriginallyFiled, -20, "v1", None);
    let revised = filing("12.500", FilingVintage::Amended(1), 150, "v1", None);
    let mut rig = Rig::new(&[&original, &revised]);
    let (raw, proof) = rig.input(&original, 0);
    let first = rig.admit(&original, &raw, &proof, "trace-original", 100, AvailabilityTime::at(at(20)), None);
    let (raw2, proof2) = rig.input(&revised, 200);
    let second = rig.admit(&revised, &raw2, &proof2, "trace-revised", 300,
        AvailabilityTime::at(at(250)), Some(original.extracted.fact().id().clone()));
    configure(&mut rig);
    rig.credential = rig.node.sessions_mut().issue("reader",
        [ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead].into_iter().collect(),
        CallerSurface::Service, "fplined", 501);
    let args = |cut: &str| BTreeMap::from([
        ("gate_id".into(), JsonValue::string("GATE-DATA-02")),
        ("anchor".into(), JsonValue::string(cut)),
    ]);
    let before = rig.node.ledger().head(ContextId::CellGate);
    let old = call(&mut rig, "gate.run", args(&first.anchor), None);
    assert_ok(&old);
    assert_eq!(old.envelope.data()["facts"], JsonValue::unsigned(1));
    let all = call(&mut rig, "gate.run", args(&second.anchor), None);
    assert_ok(&all);
    for key in ["facts", "traced", "raw_objects", "decoded_objects"] {
        assert_eq!(all.envelope.data()[key], JsonValue::unsigned(2));
    }
    assert_eq!(text(&all, "outcome"), "NOT-RUN");
    assert_eq!(all.envelope.data()["registration_eligible"], JsonValue::Bool(false));
    assert_eq!(all.envelope.data()["trace_complete"], JsonValue::Bool(true));
    assert_ne!(text(&old, "trace_digest"), text(&all, "trace_digest"));
    gate_reply::check(&JsonValue::Object(all.envelope.data().clone()));
    let mut pins = args(&second.anchor);
    pins.insert("expected_digest".into(), old.envelope.data()["trace_digest"].clone());
    let mismatch = call(&mut rig, "gate.run", pins, None);
    assert_eq!(mismatch.envelope.refusal().unwrap().title(), "ReparseMismatch");
    let mut unsupported = args(&first.anchor);
    unsupported.insert("subject".into(), JsonValue::string("other"));
    assert_denied(&call(&mut rig, "gate.run", unsupported, None));
    let show = get_args(&original, &first.anchor, None);
    let proof = call(&mut rig, "survey.provenance.show", show.clone(), None);
    assert_ok(&proof);
    let read = call(&mut rig, "filing.get", show.clone(), None);
    assert_ok(&read);
    assert_eq!(proof.envelope.data()["extraction"], read.envelope.data()["extraction"]);
    assert!(!proof.envelope.data().contains_key("raw_token"));
    rig.fixture.current_rights.clear();
    rig.fixture.refresh_disclosure(2);
    configure(&mut rig);
    for denied in [
        call(&mut rig, "gate.run", args(&first.anchor), None),
        call(&mut rig, "gate.run", args(&second.anchor), None),
        call(&mut rig, "survey.provenance.show", show, None),
    ] {
        assert_denied(&denied);
        for key in ["facts", "fact_ids", "extraction", "trace_digest", "mismatches"] {
            assert!(!denied.envelope.data().contains_key(key));
        }
    }
    assert_eq!(rig.node.ledger().head(ContextId::CellGate), before);
}
