//! Replay a prepublication forecast from actual admitted XBRL and a witnessed log.
//! Synthetic source/issuer handoffs exercise mechanics, not official qualification.
#![cfg(feature = "m0")]

mod cos_rpc_common;
#[path = "forecast_filing/common.rs"] mod metric_common;
#[path = "forecast_filing/metrics.rs"] mod metrics;

use std::collections::{BTreeMap, BTreeSet};

use cos_rpc_common::{Rig, at, id, registry};
use fpline_claim::{DisclosureForm, SourceSha256};
use fpline_core::{Digest, hash::{hash, sha256_bytes}};
use fpline_envelope::{ExitCode, JsonValue, json};
use fpline_filing::mapping::MemberRole;
use fpline_forecast::{
    ed25519_pubkey_from_seed, sign_ed25519,
    transparency::{LogReceiptProof, PinnedLog},
};
use fpline_ledger::ContextId;
use fpline_service::{
    CallerSurface, FilingForecastSource, FilingReadConfig, FilingReader, ServiceNode, ServiceReply, ServiceRequest,
    ServiceRoleCap,
    SessionCredential, forecast_log::ForecastLogPolicies,
};
use fpline_time::SupportedTime;

const ISSUE: i64 = -80_000_000;
const QUESTION: &str = "Q-FILING-P700";
const LOG: &str = "synthetic-independent-page700-log";

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut result = String::new();
    for byte in bytes { write!(&mut result, "{byte:02x}").unwrap(); }
    result
}

fn log(node: &mut ServiceNode) -> PinnedLog {
    let log_key = ed25519_pubkey_from_seed(&[31; 32]);
    let witness_key = ed25519_pubkey_from_seed(&[47; 32]);
    let pinned_at = at(ISSUE - 100).unix_seconds();
    let pinned_root = sha256_bytes(b"");
    let policy = PinnedLog::new(LOG, log_key, witness_key, 0, pinned_root, pinned_at).unwrap();
    let row = JsonValue::Object(BTreeMap::from([
        ("question_id".into(), JsonValue::string(QUESTION)),
        ("log_id".into(), JsonValue::string(LOG)),
        ("log_key".into(), JsonValue::string(hex(&log_key))),
        ("witness_key".into(), JsonValue::string(hex(&witness_key))),
        ("pinned_size".into(), JsonValue::unsigned(0)),
        ("pinned_root".into(), JsonValue::string(hex(&pinned_root))),
        ("pinned_at_unix_secs".into(), JsonValue::Number(pinned_at.to_string())),
    ]));
    let config = JsonValue::Object(BTreeMap::from([
        ("schema".into(), JsonValue::string("fpline.forecast-log-policies/1")),
        ("logs".into(), JsonValue::Array(vec![row])),
    ]));
    node.install_forecast_log_policies(ForecastLogPolicies::parse(&json::encode(&config).unwrap()).unwrap()).unwrap();
    policy
}

fn signed_receipt(policy: &PinnedLog, commitment: Digest) -> Vec<u8> {
    let receipt = at(ISSUE + 10).unix_seconds();
    signed_receipt_at(policy, commitment, receipt, receipt - 1, receipt + 1)
}

fn signed_receipt_at(policy: &PinnedLog, commitment: Digest, receipt: i64, earliest: i64, latest: i64) -> Vec<u8> {
    let mut leaf = [0; 33];
    leaf[1..].copy_from_slice(commitment.as_bytes());
    let mut proof = LogReceiptProof {
        commitment, root: sha256_bytes(&leaf), leaf_index: 0, tree_size: 1,
        receipt_unix_secs: receipt, earliest_unix_secs: earliest, latest_unix_secs: latest,
        log_signature: [0; 64], witness_signature: [0; 64], inclusion_path: vec![], consistency_path: vec![],
    };
    proof.log_signature = sign_ed25519(&[31; 32], &proof.checkpoint_signing_bytes(policy)).1;
    proof.witness_signature = sign_ed25519(&[47; 32], &proof.witness_signing_bytes(policy)).1;
    proof.encode().unwrap()
}

fn call(node: &mut ServiceNode, credential: &SessionCredential, verb: &str,
    args: BTreeMap<String, JsonValue>) -> ServiceReply {
    node.dispatch(ServiceRequest { credential: credential.clone(), peer_uid: 501,
        audience: "fplined".into(), verb: verb.into(), args, idempotency_key: None })
}

struct Registered {
    id: String,
    commitment: Digest,
    source: FilingForecastSource,
    receipt: Vec<u8>,
    policy: PinnedLog,
    before_source: String,
}

fn prepare(publication: bool) -> (Rig, Registered) {
    let mut registered = None;
    let rig = Rig::with_forecast_setup(false, 0, ISSUE,
        publication.then_some(SupportedTime::at(at(-15))),
        |node, credential, fixture, scope, fact, mapping| {
            let source = FilingForecastSource {
                scope: scope.clone(), question_id: QUESTION.into(),
                source_locator: "ferc:ecollection:C001060:form6:page700:line9:2025".into(),
                respondent_id: id("C001060"), target_start_unix_secs: 1_735_689_600,
                target_end_unix_secs: 1_767_225_600, parser: fact.extraction().clone(),
                mapping_sha256: SourceSha256::parse_hex(&mapping.to_hex()).unwrap(),
                column: "current".into(), member_role: MemberRole::Reported,
                observation: None,
            };
            let config = FilingReadConfig::new(registry(), fixture.disclosure.clone(), BTreeMap::from([
                (id("reader"), FilingReader { scope: scope.clone(), purpose: id("analysis"), usage: fixture.usage.clone() }),
            ])).unwrap().with_forecast_filing_sources(vec![source.clone()]).unwrap();
            node.configure_filing_reads(config).unwrap();
            let policy = log(node);
            let rule = source.resolution_rule(at(ISSUE).unix_seconds(), policy.policy_digest());
            let resolution_policy = JsonValue::Object(BTreeMap::from([
                ("source_locator".into(), JsonValue::string(&rule.target.source_locator)),
                ("target_end_unix_secs".into(), JsonValue::Number(rule.target.target_end_exclusive.to_string())),
                ("vintage".into(), JsonValue::string("first_published")),
                ("first_disclosure_search".into(), JsonValue::string(&rule.first_disclosure_search)),
                ("information_cutoff_unix_secs".into(), JsonValue::Number(rule.information_cutoff_unix_secs.to_string())),
                ("source_policy".into(), JsonValue::string(rule.source_policy.to_hex())),
                ("time_policy".into(), JsonValue::string(rule.time_policy.to_hex())),
            ]));
            let reply = call(node, credential, "forecast.register", BTreeMap::from([
                ("question_id".into(), JsonValue::string(QUESTION)),
                ("respondent_id".into(), JsonValue::string("C001060")),
                ("target_start_unix_secs".into(), JsonValue::Number(source.target_start_unix_secs.to_string())),
                ("law_kind".into(), JsonValue::string("gaussian")),
                ("mean".into(), JsonValue::string("60")), ("std_dev".into(), JsonValue::string("5")),
                ("quantity".into(), JsonValue::string("page700_cos")), ("unit".into(), JsonValue::string("USD")),
                ("resolution_policy".into(), resolution_policy),
            ]));
            assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
            let commitment = Digest::parse_hex(reply.envelope.data()["commitment_digest"].as_str().unwrap()).unwrap();
            registered = Some(Registered {
                id: reply.envelope.data()["registration_id"].as_str().unwrap().into(),
                commitment,
                source, receipt: signed_receipt(&policy, commitment), policy,
                before_source: reply.envelope.anchor().unwrap().into(),
            });
        });
    (rig, registered.unwrap())
}

fn configure(rig: &mut Rig, source: FilingForecastSource) {
    let mut usage = rig.fixture.usage.clone();
    usage.form = DisclosureForm::TypedValue;
    let config = FilingReadConfig::new(registry(), rig.fixture.disclosure.clone(), BTreeMap::from([
        (id("reader"), FilingReader { scope: source.scope.clone(), purpose: id("analysis"), usage }),
    ])).unwrap().with_forecast_filing_sources(vec![source]).unwrap();
    rig.node.configure_filing_reads(config).unwrap();
}

fn resolve(rig: &mut Rig, registration: &Registered, value: &str, raw_digest: Digest) -> ServiceReply {
    rig.set_time(30);
    call(&mut rig.node, &rig.credential, "forecast.resolve", BTreeMap::from([
        ("registration_id".into(), JsonValue::string(&registration.id)),
        ("receipt_unix_secs".into(), JsonValue::Number(at(ISSUE + 10).unix_seconds().to_string())),
        ("receipt_kind".into(), JsonValue::string("transparency_log")),
        ("log_id".into(), JsonValue::string(LOG)), ("checkpoint_index".into(), JsonValue::unsigned(1)),
        ("trust_anchor_digest".into(), JsonValue::string(registration.policy.policy_digest().to_hex())),
        ("receipt_token_digest".into(), JsonValue::string(hash(&registration.receipt).to_hex())),
        ("proof_hex".into(), JsonValue::string(hex(&registration.receipt))),
        ("disclosure_unix_secs".into(), JsonValue::Number(at(-15).unix_seconds().to_string())),
        ("disclosure_locator".into(), JsonValue::string(&registration.source.source_locator)),
        ("observation_source_digest".into(), JsonValue::string(raw_digest.to_hex())),
        ("outcome_value".into(), JsonValue::string(value)),
    ]))
}

fn verify(rig: &mut Rig, registration: &Registered, anchor: Option<&str>) -> ServiceReply {
    let mut args = BTreeMap::from([
        ("registration_id".into(), JsonValue::string(&registration.id)),
        ("verify".into(), JsonValue::Bool(true)),
    ]);
    if let Some(anchor) = anchor { args.insert("as_of".into(), JsonValue::string(anchor)); }
    call(&mut rig.node, &rig.credential, "forecast.show", args)
}

fn refused(reply: &ServiceReply) {
    assert_ne!(reply.exit, ExitCode::Ok, "{}", reply.human);
    for field in ["opening", "counted_eligible", "observation_source_digest", "disclosure_proof_digest"] {
        assert!(!reply.envelope.data().contains_key(field), "refusal disclosed {field}");
    }
}

#[test]
fn shipped_verifier_replays_real_page700_source_and_signed_log_after_reopen() {
    let (mut rig, registration) = prepare(true);
    let raw = hash(rig.xml.as_bytes());
    let resolved = resolve(&mut rig, &registration, "66", raw);
    assert_eq!(resolved.exit, ExitCode::Ok, "{}", resolved.human);
    let cut = resolved.envelope.anchor().unwrap().to_owned();
    let before = rig.node.ledger().head(ContextId::CellFcst);
    let verified = verify(&mut rig, &registration, Some(&cut));
    assert_eq!(verified.exit, ExitCode::Ok, "{}", verified.human);
    assert_eq!(verified.envelope.data()["receipt_authentication"].as_str(), Some("independently_verified"));
    assert_eq!(verified.envelope.data()["counted_eligible"], JsonValue::Bool(true));
    assert_eq!(verified.envelope.data()["observation_source_digest"].as_str(), Some(raw.to_hex().as_str()));
    assert_eq!(verified.envelope.data()["disclosure_proof_digest"].as_str(), Some(raw.to_hex().as_str()));
    assert_eq!(rig.node.ledger().head(ContextId::CellFcst), before);
    refused(&verify(&mut rig, &registration, Some(&registration.before_source)));

    let mut rig = rig.reopen();
    // No restored policy snapshot silently becomes current disclosure authority.
    refused(&verify(&mut rig, &registration, Some(&cut)));
    configure(&mut rig, registration.source.clone());
    log(&mut rig.node);
    let reopened = verify(&mut rig, &registration, Some(&cut));
    assert_eq!(reopened.exit, ExitCode::Ok, "{}", reopened.human);
    assert_eq!(reopened.envelope.data(), verified.envelope.data());

    // Historical-cut verification still observes a current source revocation.
    rig.fixture.current_rights.retain(|grant| grant.source.source != rig.raw_source);
    rig.fixture.refresh_disclosure(2);
    configure(&mut rig, registration.source.clone());
    refused(&verify(&mut rig, &registration, Some(&cut)));
    assert_eq!(rig.node.ledger().head(ContextId::CellFcst), before);
}

#[test]
fn caller_supplied_score_and_digest_cannot_replace_the_filed_observation() {
    for (value, wrong_source) in [("99", false), ("66", true)] {
        let (mut rig, registration) = prepare(true);
        let source = if wrong_source { hash(b"different outcome bytes") } else { hash(rig.xml.as_bytes()) };
        let resolved = resolve(&mut rig, &registration, value, source);
        assert_eq!(resolved.exit, ExitCode::Ok, "{}", resolved.human);
        let head = rig.node.ledger().head(ContextId::CellFcst);
        refused(&verify(&mut rig, &registration, None));
        assert_eq!(rig.node.ledger().head(ContextId::CellFcst), head);
    }
}

#[test]
fn original_publication_evidence_is_required_and_source_policy_cannot_be_rebound() {
    let (mut rig, registration) = prepare(false);
    let source = hash(rig.xml.as_bytes());
    assert_eq!(resolve(&mut rig, &registration, "66", source).exit, ExitCode::Ok);
    refused(&verify(&mut rig, &registration, None));

    let (mut rig, registration) = prepare(true);
    let source = hash(rig.xml.as_bytes());
    assert_eq!(resolve(&mut rig, &registration, "66", source).exit, ExitCode::Ok);
    let mut changed = registration.source.clone();
    changed.column = "other-column".into();
    assert_ne!(changed.source_policy_digest(), registration.source.source_policy_digest());
    configure(&mut rig, changed);
    refused(&verify(&mut rig, &registration, None));
    configure(&mut rig, registration.source.clone());
    assert_eq!(verify(&mut rig, &registration, None).exit, ExitCode::Ok);
}

fn attach_receipt(rig: &mut Rig, registration: &Registered, proof: &[u8]) -> ServiceReply {
    rig.set_time(20);
    rig.node.dispatch(ServiceRequest {
        credential: rig.credential.clone(), peer_uid: 501, audience: "fplined".into(),
        verb: "forecast.receipt.record".into(),
        idempotency_key: Some(format!("fpline1:{}:fc:C001060:{}:receipt:g0", cos_rpc_common::world(), registration.id)),
        args: BTreeMap::from([
            ("registration_id".into(), JsonValue::string(&registration.id)),
            ("log_proof_hex".into(), JsonValue::string(hex(proof))),
            ("expect_anchor".into(), JsonValue::string(&rig.commit.anchor)),
        ]),
    })
}

fn source_request(registration: &Registered, cut: &str) -> BTreeMap<String, JsonValue> {
    BTreeMap::from([
        ("registration_id".into(), JsonValue::string(&registration.id)),
        ("from_source".into(), JsonValue::Bool(true)),
        ("as_of".into(), JsonValue::string(cut)),
        ("expect_anchor".into(), JsonValue::string(cut)),
    ])
}

fn resolve_source(rig: &mut Rig, registration: &Registered, args: BTreeMap<String, JsonValue>) -> ServiceReply {
    rig.set_time(30);
    rig.node.dispatch(ServiceRequest {
        credential: rig.credential.clone(), peer_uid: 501, audience: "fplined".into(),
        verb: "forecast.resolve".into(), args,
        idempotency_key: Some(format!("fpline1:{}:fc:C001060:{}:resolve:g0", cos_rpc_common::world(), registration.id)),
    })
}

fn latest_anchor(rig: &mut Rig) -> (String, Digest) {
    let observer = rig.node.sessions_mut().issue("anchor-observer",
        BTreeSet::from([ServiceRoleCap::PublicRead]), CallerSurface::Service, "fplined", 501);
    let reply = call(&mut rig.node, &observer, "anchor.show", BTreeMap::new());
    assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
    let id = reply.envelope.anchor().unwrap().to_owned();
    let bytes = std::fs::read(rig.dir.join("ops").join(format!("{id}.json"))).unwrap();
    let (_, anchor) = fpline_ledger::anchor::decode_stored_anchor_json(
        &bytes, &id, &cos_rpc_common::world().to_string(),
    ).unwrap();
    (id, anchor.digest())
}

#[test]
fn receipt_question_verifies_at_the_selected_cut_and_keeps_openings_private() {
    let (mut rig, registration) = prepare(true);
    let attached = attach_receipt(&mut rig, &registration, &registration.receipt);
    assert_eq!(attached.exit, ExitCode::Ok, "{}", attached.human);
    let cut = attached.envelope.anchor().unwrap();
    let heads = rig.node.ledger().all_heads();
    let roots = rig.node.cas().published_roots().clone();
    let roles = BTreeSet::from([ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead]);
    let reader = rig.node.sessions_mut().issue("reader", roles.clone(), CallerSurface::Service, "fplined", 501);
    let outsider = rig.node.sessions_mut().issue("outsider", roles, CallerSurface::Service, "fplined", 501);
    let request = |anchor: &str| BTreeMap::from([
        ("question_id".into(), JsonValue::string("Q-RATES-08")),
        ("registration_id".into(), JsonValue::string(&registration.id)),
        ("as_of".into(), JsonValue::string(anchor)),
    ]);
    let early = call(&mut rig.node, &reader, "question.run", request(&registration.before_source));
    assert_eq!(early.envelope.refusal().unwrap().code(), 608);
    let answer = call(&mut rig.node, &reader, "question.run", request(cut));
    assert_eq!(answer.exit, ExitCode::Ok, "{}", answer.human);
    let JsonValue::Array(steps) = &answer.envelope.data()["steps"] else { panic!("missing receipt steps") };
    assert_eq!(steps.len(), 2);
    for (step, verb) in steps.iter().zip(["forecast.show", "explain.id"]) {
        assert_eq!(step.get("verb"), Some(&JsonValue::string(verb)));
        assert_eq!(step.get("envelope").unwrap().get("anchor"), Some(&JsonValue::string(cut)));
    }
    let receipt = steps[0].get("envelope").unwrap().get("data").unwrap();
    assert_eq!(receipt.get("receipt_authentication"), Some(&JsonValue::string("timing_verified")));
    assert_eq!(receipt.get("receipt_source"), Some(&JsonValue::string("retained_commitment")));
    assert_eq!(receipt.get("commitment_digest"), Some(&JsonValue::string(registration.commitment.to_hex())));
    let details = receipt.get("registration").unwrap();
    assert_eq!(details.get("is_nowcast_at_issue"), Some(&JsonValue::Bool(false)));
    let policy = details.get("resolution_policy").unwrap();
    let seconds = |value: &JsonValue| match value {
        JsonValue::Number(s) => s.parse::<i64>().unwrap(),
        _ => panic!("timestamp must be numeric"),
    };
    assert!(seconds(receipt.get("receipt_earliest_unix_secs").unwrap())
        > seconds(policy.get("information_cutoff_unix_secs").unwrap()));
    assert!(seconds(receipt.get("receipt_latest_unix_secs").unwrap()) < registration.source.target_start_unix_secs);
    assert_eq!(receipt.get("receipt_before_target_start"), Some(&JsonValue::Bool(true)));
    assert!(receipt.get("opening").is_some());
    assert!(steps[1].get("envelope").unwrap().get("data").unwrap().get("opening").is_none());
    let hidden = call(&mut rig.node, &outsider, "question.run", request(cut));
    assert_eq!(hidden.envelope.refusal().unwrap().code(), 201);
    for reply in [early, hidden] {
        let wire = String::from_utf8(reply.envelope.encode_line().unwrap()).unwrap();
        assert!(!wire.contains(&registration.commitment.to_hex()));
        assert!(!wire.contains("\"opening\""));
    }
    assert_eq!(rig.node.ledger().all_heads(), heads);
    assert_eq!(rig.node.cas().published_roots(), &roots);
}

#[test]
fn source_resolution_derives_the_outcome_and_retains_its_cut_across_replay_and_reopen() {
    let (mut rig, registration) = prepare(true);
    let attached = attach_receipt(&mut rig, &registration, &registration.receipt);
    assert_eq!(attached.exit, ExitCode::Ok, "{}", attached.human);
    let cut = attached.envelope.anchor().unwrap().to_owned();
    let source_anchor = latest_anchor(&mut rig);
    assert_eq!(source_anchor.0, cut);
    let source_head = rig.node.ledger().head(ContextId::CellFil);
    let args = source_request(&registration, &cut);
    let reply = resolve_source(&mut rig, &registration, args.clone());
    assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
    assert_eq!(reply.envelope.data()["source_resolved"], JsonValue::Bool(true));
    assert_eq!(reply.envelope.data()["source_anchor"].as_str(), Some(cut.as_str()));
    assert_eq!(reply.envelope.data()["source_anchor_digest"], JsonValue::string(source_anchor.1.to_hex()));
    assert_ne!(reply.envelope.data().get("counted_eligible"), Some(&JsonValue::Bool(true)));
    let head = rig.node.ledger().head(ContextId::CellFcst);
    let batch = rig.node.ledger().batches_for(ContextId::CellFcst).last().unwrap();
    let resolution = batch.deltas.iter().find(|delta| delta.kind == "forecast.resolve").unwrap();
    assert!(resolution.refs.iter().any(|reference| reference.context == ContextId::CellFil
        && reference.seq == source_head.seq && reference.digest == source_head.digest));
    let record = json::parse(&resolution.payload).unwrap();
    assert_eq!(record.get("source_resolved"), Some(&JsonValue::Bool(true)));
    assert_eq!(record.get("source_anchor").and_then(JsonValue::as_str), Some(cut.as_str()));
    assert_eq!(record.get("source_anchor_digest"), Some(&JsonValue::string(source_anchor.1.to_hex())));
    let verified = verify(&mut rig, &registration, None);
    assert_eq!(verified.exit, ExitCode::Ok, "{}", verified.human);
    assert_eq!(verified.envelope.data()["counted_eligible"], JsonValue::Bool(true));

    // The original expectation is stale after our own write; a matching key
    // replays its verified outcome without publishing another anchor or record.
    let replay_cut = latest_anchor(&mut rig);
    let replay = resolve_source(&mut rig, &registration, args.clone());
    assert_eq!(replay.exit, ExitCode::Ok, "{}", replay.human);
    assert_eq!(replay.envelope.data()["already_prepared"], JsonValue::Bool(true));
    for field in ["source_resolved", "source_anchor", "source_anchor_digest", "source_context"] {
        assert_eq!(replay.envelope.data().get(field), reply.envelope.data().get(field));
    }
    assert_eq!(rig.node.ledger().head(ContextId::CellFcst), head);
    assert_eq!(latest_anchor(&mut rig), replay_cut);
    let mut rig = rig.reopen();
    configure(&mut rig, registration.source.clone());
    log(&mut rig.node);
    let reopened_cut = latest_anchor(&mut rig);
    let replay = resolve_source(&mut rig, &registration, args.clone());
    assert_eq!(replay.exit, ExitCode::Ok, "{}", replay.human);
    assert_eq!(replay.envelope.data()["already_prepared"], JsonValue::Bool(true));
    for field in ["source_resolved", "source_anchor", "source_anchor_digest", "source_context"] {
        assert_eq!(replay.envelope.data().get(field), reply.envelope.data().get(field));
    }
    assert_eq!(rig.node.ledger().head(ContextId::CellFcst), head);
    assert_eq!(latest_anchor(&mut rig), reopened_cut);

    rig.fixture.current_rights.retain(|grant| grant.source.source != rig.raw_source);
    rig.fixture.refresh_disclosure(2);
    configure(&mut rig, registration.source.clone());
    let revoked_cut = latest_anchor(&mut rig);
    refused(&resolve_source(&mut rig, &registration, args));
    assert_eq!(rig.node.ledger().head(ContextId::CellFcst), head);
    assert_eq!(latest_anchor(&mut rig), revoked_cut);
}

#[test]
fn source_resolution_requires_retained_receipt_and_rejects_caller_truth_and_stale_cuts() {
    let (mut rig, registration) = prepare(true);
    let cut = rig.commit.anchor.clone();
    let head = rig.node.ledger().head(ContextId::CellFcst);
    let missing = resolve_source(&mut rig, &registration, source_request(&registration, &cut));
    assert_eq!(missing.envelope.refusal().unwrap().title(), "ForecastReceiptRequired");
    assert_eq!(rig.node.ledger().head(ContextId::CellFcst), head);
    let attached = attach_receipt(&mut rig, &registration, &registration.receipt);
    assert_eq!(attached.exit, ExitCode::Ok, "{}", attached.human);
    let current = attached.envelope.anchor().unwrap().to_owned();
    let head = rig.node.ledger().head(ContextId::CellFcst);
    let stale = resolve_source(&mut rig, &registration, source_request(&registration, &cut));
    assert_eq!(stale.envelope.refusal().unwrap().code(), 561);
    for (field, value) in [
        ("outcome_value", JsonValue::string("99")),
        ("disclosure_unix_secs", JsonValue::Number(at(-15).unix_seconds().to_string())),
        ("observation_source_digest", JsonValue::string(hash(rig.xml.as_bytes()).to_hex())),
        ("proof_hex", JsonValue::string(hex(&registration.receipt))),
        ("correction", JsonValue::string("uncounted")),
        ("strict_receipt", JsonValue::Bool(false)),
    ] {
        let mut args = source_request(&registration, &current);
        args.insert(field.into(), value);
        let rejected = resolve_source(&mut rig, &registration, args);
        assert_eq!(rejected.envelope.refusal().unwrap().title(), "InvalidSourceResolution");
        assert_eq!(rig.node.ledger().head(ContextId::CellFcst), head);
    }
    for mode in [None, Some(JsonValue::Bool(false)), Some(JsonValue::Null)] {
        let mut args = source_request(&registration, &current);
        args.remove("from_source");
        if let Some(mode) = mode { args.insert("from_source".into(), mode); }
        let rejected = resolve_source(&mut rig, &registration, args);
        assert_eq!(rejected.envelope.refusal().unwrap().title(), "InvalidSourceResolution");
        assert_eq!(rig.node.ledger().head(ContextId::CellFcst), head);
    }
    let mut historical = source_request(&registration, &current);
    historical.insert("as_of".into(), JsonValue::string(&registration.before_source));
    refused(&resolve_source(&mut rig, &registration, historical));
    assert_eq!(rig.node.ledger().head(ContextId::CellFcst), head);
}

#[test]
fn source_resolution_refuses_unproven_publication_and_a_receipt_window_crossing_target_start() {
    let (mut rig, registration) = prepare(false);
    let attached = attach_receipt(&mut rig, &registration, &registration.receipt);
    assert_eq!(attached.exit, ExitCode::Ok, "{}", attached.human);
    let cut = attached.envelope.anchor().unwrap();
    let head = rig.node.ledger().head(ContextId::CellFcst);
    refused(&resolve_source(&mut rig, &registration, source_request(&registration, cut)));
    assert_eq!(rig.node.ledger().head(ContextId::CellFcst), head);

    let (mut rig, registration) = prepare(true);
    let start = registration.source.target_start_unix_secs;
    let crossing = signed_receipt_at(&registration.policy, registration.commitment, start - 1, start - 2, start + 1);
    let attached = attach_receipt(&mut rig, &registration, &crossing);
    assert_eq!(attached.exit, ExitCode::Ok, "{}", attached.human);
    let cut = attached.envelope.anchor().unwrap();
    let head = rig.node.ledger().head(ContextId::CellFcst);
    let timing = call(&mut rig.node, &rig.credential, "forecast.show", BTreeMap::from([
        ("registration_id".into(), JsonValue::string(&registration.id)),
        ("as_of".into(), JsonValue::string(cut)), ("verify_receipt".into(), JsonValue::Bool(true)),
    ]));
    assert_eq!(timing.exit, ExitCode::Ok, "{}", timing.human);
    assert_eq!(timing.envelope.data()["receipt_authentication"], JsonValue::string("timing_verified"));
    assert_eq!(timing.envelope.data()["receipt_before_target_start"], JsonValue::Bool(false));
    assert_eq!(timing.envelope.data()["counted_eligible"], JsonValue::Bool(false));
    let rejected = resolve_source(&mut rig, &registration, source_request(&registration, cut));
    refused(&rejected);
    assert_eq!(rejected.envelope.refusal().unwrap().code(), 608);
    assert_eq!(rig.node.ledger().head(ContextId::CellFcst), head);
}
