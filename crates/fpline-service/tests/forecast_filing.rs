//! Replay a prepublication forecast from actual admitted XBRL and a witnessed log.
//! Synthetic source/issuer handoffs exercise mechanics, not official qualification.
#![cfg(feature = "m0")]

mod cos_rpc_common;
#[path = "forecast_filing/common.rs"] mod metric_common;
#[path = "forecast_filing/metrics.rs"] mod metrics;
#[path = "forecast_filing/early.rs"] mod early;

#[path = "forecast_filing/signed.rs"] mod signed;

use std::collections::{BTreeMap, BTreeSet};

use cos_rpc_common::{Rig, at, id, registry};
use fpline_claim::DisclosureForm;
use fpline_core::{Digest, hash::hash};
use fpline_envelope::{ExitCode, JsonValue, json};
use fpline_ledger::ContextId;
use fpline_service::{
    CallerSurface, FilingForecastSource, FilingReadConfig, FilingReader, ServiceReply, ServiceRequest,
    ServiceRoleCap,
};
use signed::{
    ISSUE, LOG, QUESTION, Registered, attach_receipt, call, hex, log, prepare, prepare_with_issue_mode,
    signed_receipt, signed_receipt_at,
};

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
    call(&mut rig.node, &rig.credential, "forecast.resolve", resolution_args(registration, value, raw_digest))
}

fn resolution_args(registration: &Registered, value: &str, raw_digest: Digest) -> BTreeMap<String, JsonValue> {
    BTreeMap::from([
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
    ])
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

fn population(rig: &mut Rig, registration: &Registered, cut: &str) -> ServiceReply {
    let id = JsonValue::string(&registration.id);
    call(&mut rig.node, &rig.credential, "forecast.real_lane.evaluate", BTreeMap::from([
        ("registration_ids".into(), JsonValue::Array(vec![id.clone(), id])),
        ("as_of".into(), JsonValue::string(cut)),
    ]))
}

fn check_population(reply: &ServiceReply, registration: &Registered, state: &str, auth: &str) {
    assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
    let data = reply.envelope.data();
    assert_eq!(data["world_scope"], JsonValue::string("shadow"));
    assert_eq!(data["submitted"], JsonValue::unsigned(2));
    assert_eq!(data["unique_registrations"], JsonValue::unsigned(1));
    assert_eq!(data["authenticated"], JsonValue::unsigned(u64::from(auth != "not_verified")));
    let admissible = auth == "independently_verified" && matches!(state, "counted" | "nowcast");
    assert_eq!(data["admissible"], JsonValue::unsigned(u64::from(admissible)));
    for bucket in ["pending", "excluded", "counted", "nowcast"] {
        assert_eq!(data[bucket], JsonValue::unsigned(u64::from(bucket == state)));
        assert_eq!(data["routes"].get(QUESTION).unwrap().get(bucket), Some(&data[bucket]));
    }
    let ids = if state == "counted" { vec![JsonValue::string(&registration.id)] } else { vec![] };
    assert_eq!(data["eligible_registration_ids"], JsonValue::Array(ids));
    let JsonValue::Array(rows) = &data["registrations"] else { panic!("missing registrations") };
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].get("registration_id"), Some(&JsonValue::string(&registration.id)));
    assert_eq!(rows[0].get("state"), Some(&JsonValue::string(state)));
    assert_eq!(rows[0].get("receipt_authentication"), Some(&JsonValue::string(auth)));
    assert_eq!(rows[0].get("counted_eligible"), Some(&JsonValue::Bool(state == "counted")));
    assert_eq!(rows[0].get("admissible"), Some(&JsonValue::Bool(admissible)));
    assert_eq!(rows[0].get("exclusion_reason"), Some(&data["first_exclusion"]));
    let wire = String::from_utf8(reply.envelope.encode_line().unwrap()).unwrap();
    assert!(!wire.contains("nonce_hex") && !wire.contains("opening") && !wire.contains(&hex(&registration.receipt)));
}

#[test]
fn repeated_nonmatching_disclosures_cannot_change_the_selected_population() {
    let (mut rig, registration) = prepare(true);
    let raw = hash(rig.xml.as_bytes());
    let head = rig.node.ledger().head(ContextId::CellFcst);
    let cut = latest_anchor(&mut rig).0;
    let pending = population(&mut rig, &registration, &cut);
    check_population(&pending, &registration, "pending", "not_verified");
    rig.set_time(30);
    let mut other_question = resolution_args(&registration, "66", raw);
    other_question.insert("question_id".into(), JsonValue::string("Q-OTHER"));
    other_question.insert("disclosure_unix_secs".into(), JsonValue::Number(at(ISSUE + 9).unix_seconds().to_string()));
    let mut other_filer = resolution_args(&registration, "66", raw);
    other_filer.insert("respondent_id".into(), JsonValue::string("C000702"));
    for release in [&other_question, &other_filer, &other_filer, &other_question] {
        let response = call(&mut rig.node, &rig.credential, "forecast.resolve", release.clone());
        assert_eq!(response.envelope.refusal().unwrap().code(), 617);
        assert_eq!(rig.node.ledger().head(ContextId::CellFcst), head);
        let current = latest_anchor(&mut rig).0;
        assert_eq!(current, cut);
        assert_eq!(population(&mut rig, &registration, &current).envelope.data(), pending.envelope.data());
    }
    let resolved = resolve(&mut rig, &registration, "66", raw);
    assert_eq!(resolved.exit, ExitCode::Ok, "{}", resolved.human);
    check_population(&population(&mut rig, &registration, resolved.envelope.anchor().unwrap()),
        &registration, "counted", "independently_verified");
}

#[test]
fn signed_nowcast_is_authenticated_but_never_prospective() {
    let (mut rig, registration) = prepare_with_issue_mode(true, true);
    let raw = hash(rig.xml.as_bytes());
    let resolved = resolve(&mut rig, &registration, "66", raw);
    assert_eq!(resolved.exit, ExitCode::Ok, "{}", resolved.human);
    let cut = resolved.envelope.anchor().unwrap();
    let verified = verify(&mut rig, &registration, Some(cut));
    assert_eq!(verified.exit, ExitCode::Ok, "{}", verified.human);
    assert_eq!(verified.envelope.data()["effective_disposition"], JsonValue::string("nowcast"));
    assert_eq!(verified.envelope.data()["counted_eligible"], JsonValue::Bool(false));
    check_population(&population(&mut rig, &registration, cut), &registration, "nowcast", "independently_verified");
}

#[test]
fn shipped_verifier_replays_real_page700_source_and_signed_log_after_reopen() {
    let (mut rig, registration) = prepare(true);
    let raw = hash(rig.xml.as_bytes());
    let resolved = resolve(&mut rig, &registration, "66", raw);
    assert_eq!(resolved.exit, ExitCode::Ok, "{}", resolved.human);
    let cut = resolved.envelope.anchor().unwrap().to_owned();
    let before = rig.node.ledger().head(ContextId::CellFcst);
    let original = population(&mut rig, &registration, &cut);
    check_population(&original, &registration, "counted", "independently_verified");
    check_population(&population(&mut rig, &registration, &registration.before_source),
        &registration, "pending", "not_verified");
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
    let unconfigured = population(&mut rig, &registration, &cut);
    check_population(&unconfigured, &registration, "excluded", "not_verified");
    assert_eq!(unconfigured.envelope.data()["first_exclusion"], JsonValue::string("verification_unavailable"));
    configure(&mut rig, registration.source.clone());
    log(&mut rig.node);
    let reopened = verify(&mut rig, &registration, Some(&cut));
    assert_eq!(reopened.exit, ExitCode::Ok, "{}", reopened.human);
    assert_eq!(reopened.envelope.data(), verified.envelope.data());
    let restored = population(&mut rig, &registration, &cut);
    assert_eq!(restored.exit, ExitCode::Ok);
    assert_eq!(restored.envelope.data(), original.envelope.data());

    // Historical-cut verification still observes a current source revocation.
    rig.fixture.current_rights.retain(|grant| grant.source.source != rig.raw_source);
    rig.fixture.refresh_disclosure(2);
    configure(&mut rig, registration.source.clone());
    refused(&verify(&mut rig, &registration, Some(&cut)));
    let revoked = population(&mut rig, &registration, &cut);
    assert_eq!(revoked.envelope.refusal().unwrap().code(), 201);
    assert!(!revoked.envelope.data().contains_key("registrations"));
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
        let result = population(&mut rig, &registration, resolved.envelope.anchor().unwrap());
        check_population(&result, &registration, "excluded", "timing_verified");
        assert_eq!(result.envelope.data()["first_exclusion"], JsonValue::string("verification_failed"));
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
fn witnessed_proof_cannot_move_between_forecasts_or_straddle_the_information_cutoff() {
    let (mut rig, registration) = prepare(true);
    let cutoff = at(ISSUE).unix_seconds();
    let head = rig.node.ledger().head(ContextId::CellFcst);
    for proof in [
        signed_receipt(&registration.policy, hash(b"a different commitment")),
        signed_receipt_at(&registration.policy, registration.commitment, cutoff + 1, cutoff, cutoff + 2),
    ] {
        let refused = attach_receipt(&mut rig, &registration, &proof);
        assert_eq!(refused.envelope.refusal().unwrap().code(), 608);
        assert_eq!(refused.envelope.refusal().unwrap().title(), "ForecastAfterResolution");
        assert!(refused.envelope.refusal().unwrap().why().starts_with("ForecastVerificationFailed: "), "{}", refused.human);
        assert_eq!(rig.node.ledger().head(ContextId::CellFcst), head);
    }
    let recorded = attach_receipt(&mut rig, &registration, &registration.receipt);
    assert_eq!(recorded.exit, ExitCode::Ok, "{}", recorded.human);
    let cut = recorded.envelope.anchor().unwrap();
    check_population(&population(&mut rig, &registration, cut), &registration, "pending", "timing_verified");
    let head = rig.node.ledger().head(ContextId::CellFcst);
    let _ = rig.node.sessions_mut().bump_policy_epoch();
    let expired = population(&mut rig, &registration, cut);
    assert_eq!(expired.envelope.refusal().unwrap().code(), 305);
    assert!(!expired.envelope.data().contains_key("registrations"));
    assert_eq!(rig.node.ledger().head(ContextId::CellFcst), head);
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
    check_population(&population(&mut rig, &registration, cut), &registration, "pending", "timing_verified");
    let mut ids = BTreeMap::from([
        ("registration_ids".into(), JsonValue::Array(vec![JsonValue::string(&registration.id)])),
    ]);
    let hidden = call(&mut rig.node, &outsider, "forecast.real_lane.evaluate", ids.clone());
    assert_eq!(hidden.envelope.refusal().unwrap().code(), 201);
    assert!(hidden.envelope.data().is_empty());
    ids.insert("schedules".into(), JsonValue::Array(vec![]));
    let mixed = call(&mut rig.node, &reader, "forecast.real_lane.evaluate", ids);
    assert_eq!(mixed.exit, ExitCode::Usage);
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
    assert_eq!(replay.envelope.data()["counted_eligible"], JsonValue::Bool(false));
    assert_eq!(replay.envelope.data()["receipt_authentication"], JsonValue::string("independently_verified"));
    let original = json::parse(replay.envelope.data()["outcome_json"].as_str().unwrap().as_bytes()).unwrap();
    assert_eq!(original.get("counted_eligible"), Some(&JsonValue::Bool(false)));
    assert_eq!(original.get("source_anchor"), Some(&JsonValue::string(&cut)));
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
    assert_eq!(missing.envelope.refusal().unwrap().title(), "ForecastAfterResolution");
    assert!(missing.envelope.refusal().unwrap().why().starts_with("ForecastReceiptRequired: "), "{}", missing.human);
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
    check_population(&population(&mut rig, &registration, cut), &registration, "excluded", "timing_verified");
    assert_eq!(timing.envelope.data()["counted_eligible"], JsonValue::Bool(false));
    let rejected = resolve_source(&mut rig, &registration, source_request(&registration, cut));
    refused(&rejected);
    assert_eq!(rejected.envelope.refusal().unwrap().code(), 608);
    assert_eq!(rig.node.ledger().head(ContextId::CellFcst), head);
}
