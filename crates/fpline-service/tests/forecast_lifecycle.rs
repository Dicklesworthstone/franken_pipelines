//! BD-038 private history, exclusion corrections and authoritative replay.
//! Receipt fixtures exercise calculation/storage only, never TSA authentication.
#![cfg(feature = "m0")]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use fpline_core::{DeploymentId, Digest, Opid, WorldId, hash::{Hasher, hash}};
use fpline_envelope::{ExitCode, JsonValue, json};
use fpline_ledger::{ContextHead, ContextId, DeltaRecord};
use fpline_object::CasStore;
use fpline_runtime::storage::DurabilityClass;
use fpline_service::clock::RecordClock;
use fpline_service::{
    CallerSurface, ProcessRole, ServiceNode, ServiceReply, ServiceRequest, ServiceRoleCap,
    SessionCredential,
};
use fpline_time::{Instant, TimeEvidence, TimeSource};

type Args = BTreeMap<String, JsonValue>;

fn scratch(label: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let path = std::env::temp_dir().join(format!(
        "fpline-forecast-lifecycle-{label}-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed),
    ));
    fs::create_dir(&path).expect("isolated directory");
    path
}

fn world() -> WorldId {
    WorldId::ShadowOperator {
        deployment: DeploymentId::new("fclifecycle").unwrap(),
        opid: Opid::new(1).unwrap(),
    }
}

fn open(path: &Path) -> Result<ServiceNode, String> {
    ServiceNode::open(ProcessRole::Daemon, path, world(), *hash(b"forecast-lifecycle-session").as_bytes(), None)
}

fn caller(node: &mut ServiceNode, principal: &str, admin: bool, write: bool) -> SessionCredential {
    let mut roles = BTreeSet::from([ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead]);
    if write { roles.insert(ServiceRoleCap::FilingWrite); }
    if admin { roles.insert(ServiceRoleCap::RepairAdmin); }
    node.sessions_mut().issue(principal, roles, CallerSurface::InteractiveHuman, "fplined", 501)
}

fn call(node: &mut ServiceNode, who: &SessionCredential, verb: &str, args: Args, key: Option<&str>) -> ServiceReply {
    node.dispatch(ServiceRequest {
        credential: who.clone(), peer_uid: 501, audience: "fplined".into(),
        verb: verb.into(), args, idempotency_key: key.map(str::to_owned),
    })
}

fn text(reply: &ServiceReply, name: &str) -> String {
    reply.envelope.data()[name].as_str().unwrap().to_owned()
}

fn assert_ok(reply: &ServiceReply) {
    assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
}

fn assert_refusal(reply: &ServiceReply, code: u16) {
    assert_eq!(reply.envelope.refusal().map(|refusal| refusal.code()), Some(code), "{}", reply.human);
}

fn key(id: &str, action: &str, generation: u64) -> String {
    format!("fpline1:{}:fc:C999001:{id}:{action}:g{generation}", world())
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut text = String::new();
    for byte in bytes { write!(&mut text, "{byte:02x}").unwrap(); }
    text
}

fn unhex(text: &str) -> Vec<u8> {
    assert_eq!(text.len() % 2, 0);
    (0..text.len()).step_by(2).map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap()).collect()
}

fn register(node: &mut ServiceNode, who: &SessionCredential) -> ServiceReply {
    let reply = call(node, who, "forecast.register", BTreeMap::from([
        ("question_id".into(), JsonValue::string("Q-LIFECYCLE")),
        ("respondent_id".into(), JsonValue::string("C999001")),
        ("target_start_unix_secs".into(), JsonValue::unsigned(2_000_000_000)),
        ("mean".into(), JsonValue::string("0")),
        ("std_dev".into(), JsonValue::string("1")),
    ]), None);
    assert_ok(&reply);
    reply
}

fn resolution_args(id: &str, commitment: &str) -> Args {
    let proof = format!("synthetic-storage-fixture:{commitment}").into_bytes();
    BTreeMap::from([
        ("registration_id".into(), JsonValue::string(id)),
        ("receipt_unix_secs".into(), JsonValue::unsigned(1_900_000_000)),
        ("disclosure_unix_secs".into(), JsonValue::unsigned(2_100_000_000)),
        ("trust_anchor_digest".into(), JsonValue::string(hash(b"synthetic-pin").to_hex())),
        ("receipt_token_digest".into(), JsonValue::string(hash(&proof).to_hex())),
        ("proof_hex".into(), JsonValue::string(hex(&proof))),
        ("observation_source_digest".into(), JsonValue::string(hash(b"synthetic-observation").to_hex())),
        ("disclosure_locator".into(), JsonValue::string("fixture:original-observation")),
        ("outcome_value".into(), JsonValue::string("0.10000000000000002")),
    ])
}

fn show(node: &mut ServiceNode, who: &SessionCredential, id: &str, anchor: Option<&str>) -> ServiceReply {
    let mut args = BTreeMap::from([("registration_id".into(), JsonValue::string(id))]);
    if let Some(anchor) = anchor { args.insert("as_of".into(), JsonValue::string(anchor)); }
    call(node, who, "forecast.show", args, None)
}

fn correction_args(id: &str, predecessor: &str, disposition: &str) -> Args {
    BTreeMap::from([
        ("registration_id".into(), JsonValue::string(id)),
        ("correction".into(), JsonValue::string(disposition)),
        ("reason".into(), JsonValue::string("operator supplied earlier disclosure evidence")),
        ("evidence_locator".into(), JsonValue::string("fixture:earlier-disclosure")),
        ("evidence_hex".into(), JsonValue::string(hex(b"retained correction source bytes"))),
        ("expect_predecessor".into(), JsonValue::string(predecessor)),
    ])
}

fn write_state(node: &ServiceNode) -> (ContextHead, BTreeSet<Digest>, usize) {
    (node.ledger().head(ContextId::CellFcst), node.cas().published_roots().clone(), node.cas().obligations().len())
}

#[test]
fn private_history_and_chained_exclusions_preserve_opening_scores_and_historical_cuts() {
    let dir = scratch("history");
    let mut node = open(&dir).unwrap();
    let who = caller(&mut node, "alice", false, true);
    let before = call(&mut node, &who, "anchor.show", BTreeMap::new(), None).envelope.anchor().unwrap().to_owned();
    let registration = register(&mut node, &who);
    let id = text(&registration, "registration_id");
    let commitment = text(&registration, "commitment_digest");
    let registered_anchor = registration.envelope.anchor().unwrap().to_owned();
    let absent = show(&mut node, &who, &id, Some(&before));
    assert_refusal(&absent, 201);
    assert_eq!(absent.envelope.anchor(), Some(before.as_str()));
    assert!(absent.envelope.data().get("opening").is_none());

    let registered = show(&mut node, &who, &id, Some(&registered_anchor));
    assert_ok(&registered);
    assert_eq!(registered.envelope.data()["resolved"], JsonValue::Bool(false));
    assert_eq!(registered.envelope.data()["proof_digest"], JsonValue::Null);
    let opening = registered.envelope.data()["opening"].clone();
    let mut verifier = Hasher::new();
    verifier.update(b"fpline.fc.v1");
    verifier.update(&unhex(opening.get("nonce_hex").unwrap().as_str().unwrap()));
    verifier.update(&unhex(opening.get("canonical_record_hex").unwrap().as_str().unwrap()));
    assert_eq!(verifier.finalize().to_hex(), commitment, "reviewer can independently open the commitment");

    let resolve_args = resolution_args(&id, &commitment);
    let resolve_key = key(&id, "resolve", 0);
    let resolved = call(&mut node, &who, "forecast.resolve", resolve_args.clone(), Some(&resolve_key));
    assert_ok(&resolved);
    let original_digest = text(&resolved, "resolution_digest");
    let resolved_anchor = resolved.envelope.anchor().unwrap().to_owned();
    let original = show(&mut node, &who, &id, Some(&resolved_anchor)).envelope.data()["original_resolution"].clone();
    assert_eq!(original.get("disposition").and_then(JsonValue::as_str), Some("counted"));

    let first_args = correction_args(&id, &original_digest, "withheld");
    let first_key = key(&id, "correction", 0);
    let first = call(&mut node, &who, "forecast.resolve", first_args.clone(), Some(&first_key));
    assert_ok(&first);
    let first_digest = text(&first, "correction_digest");
    let first_anchor = first.envelope.anchor().unwrap().to_owned();
    assert_eq!(text(&first, "prior_proof_digest"), original_digest);
    assert_eq!(text(&first, "evidence_cas_blake3"), text(&first, "cas_blake3"));
    let second_args = correction_args(&id, &first_digest, "uncounted");
    let second = call(&mut node, &who, "forecast.resolve", second_args, Some(&key(&id, "correction", 1)));
    assert_ok(&second);
    let second_digest = text(&second, "correction_digest");
    let final_anchor = second.envelope.anchor().unwrap().to_owned();
    assert_eq!(text(&second, "prior_proof_digest"), first_digest);

    for (anchor, disposition, proof) in [
        (&resolved_anchor, "counted", &original_digest),
        (&first_anchor, "withheld", &first_digest),
        (&final_anchor, "uncounted", &second_digest),
    ] {
        let history = show(&mut node, &who, &id, Some(anchor));
        assert_ok(&history);
        assert_eq!(history.envelope.anchor(), Some(anchor.as_str()));
        assert_eq!(text(&history, "disposition"), disposition);
        assert_eq!(text(&history, "proof_digest"), *proof);
        assert_eq!(history.envelope.data()["opening"], opening);
        assert_eq!(history.envelope.data()["original_resolution"], original);
        assert_eq!(text(&history, "receipt_authentication"), "not_verified");
        assert_eq!(history.envelope.data()["counted_eligible"], JsonValue::Bool(false));
    }
    let current = show(&mut node, &who, &id, Some(&final_anchor));
    let Some(JsonValue::Array(corrections)) = current.envelope.data().get("corrections") else { panic!("history") };
    assert_eq!(corrections.len(), 2);
    assert_eq!(corrections[0].get("evidence").unwrap().get("content_hex"), first_args.get("evidence_hex"));
    assert!(corrections[0].get("_idem_key").is_none());
    let explanation = call(&mut node, &who, "explain.id",
        BTreeMap::from([("id".into(), JsonValue::string(&id))]), None);
    assert_ok(&explanation);
    assert_eq!(text(&explanation, "proof_digest"), second_digest);
    assert_eq!(text(&explanation, "resolution_digest"), original_digest);
    assert_eq!(text(&explanation, "effective_disposition"), "uncounted");
    assert!(!explanation.envelope.data().contains_key("opening"));

    let state = write_state(&node);
    let replay = call(&mut node, &who, "forecast.resolve", first_args.clone(), Some(&first_key));
    assert_ok(&replay);
    assert_eq!(replay.envelope.data()["already_prepared"], JsonValue::Bool(true));
    assert_eq!(text(&replay, "correction_digest"), first_digest);
    assert_eq!(text(&replay, "proof_digest"), second_digest);
    assert_eq!(text(&replay, "effective_disposition"), "uncounted");
    assert_eq!(text(&replay, "cas_blake3"), text(&first, "cas_blake3"));
    let resolution_replay = call(&mut node, &who, "forecast.resolve", resolve_args.clone(), Some(&resolve_key));
    assert_ok(&resolution_replay);
    assert_eq!(text(&resolution_replay, "proof_digest"), second_digest);
    assert_eq!(text(&resolution_replay, "original_disposition"), "counted");
    assert_eq!(resolution_replay.envelope.data()["primary_loss"], resolved.envelope.data()["primary_loss"]);
    let mut changed = first_args.clone();
    changed.insert("reason".into(), JsonValue::string("different body under the same key"));
    assert_refusal(&call(&mut node, &who, "forecast.resolve", changed, Some(&first_key)), 560);
    assert_eq!(write_state(&node), state);

    let frozen_history = current.envelope.data().clone();
    drop(node);
    fs::write(dir.join("idempotency/idempotency.json"), b"[]").unwrap();
    let mut node = open(&dir).expect("recover original scores and correction chain without the sidecar");
    let who = caller(&mut node, "alice", false, true);
    let restored = show(&mut node, &who, &id, Some(&final_anchor));
    assert_ok(&restored);
    assert_eq!(restored.envelope.data(), &frozen_history);
    let head = node.ledger().head(ContextId::CellFcst);
    let replay = call(&mut node, &who, "forecast.resolve", first_args, Some(&first_key));
    assert_ok(&replay);
    assert_eq!(text(&replay, "correction_digest"), first_digest);
    assert_eq!(text(&replay, "proof_digest"), second_digest);
    assert_eq!(node.ledger().head(ContextId::CellFcst), head);
}

#[test]
fn invalid_corrections_and_unauthorized_replays_never_stage_or_append() {
    let dir = scratch("admission");
    let mut node = open(&dir).unwrap();
    let alice = caller(&mut node, "alice", false, true);
    let bob = caller(&mut node, "bob", false, true);
    let reader = caller(&mut node, "alice", false, false);
    let registration = register(&mut node, &alice);
    let id = text(&registration, "registration_id");
    let unresolved_state = write_state(&node);
    let unresolved = correction_args(&id, &hash(b"no-resolution").to_hex(), "withheld");
    assert_refusal(&call(&mut node, &alice, "forecast.resolve", unresolved, Some(&key(&id, "correction", 0))), 201);
    assert_eq!(write_state(&node), unresolved_state);
    let resolved = call(&mut node, &alice, "forecast.resolve",
        resolution_args(&id, &text(&registration, "commitment_digest")), None);
    assert_ok(&resolved);
    let base_args = correction_args(&id, &text(&resolved, "resolution_digest"), "uncounted");
    let canonical_key = key(&id, "correction", 0);
    let initial = write_state(&node);
    for case in ["missing-key", "malformed-key", "wrong-family", "wrong-world", "counted-upgrade",
        "missing-reason", "blank-reason", "empty-evidence", "oversized-evidence", "mixed-outcome",
        "stale-predecessor", "stale-anchor", "noncanonical-predecessor"]
    {
        let mut args = base_args.clone();
        let mut request_key = Some(canonical_key.clone());
        let expected = match case {
            "missing-key" => { request_key = None; 201 }
            "malformed-key" => { request_key = Some("fc:correction".into()); 201 }
            "wrong-family" => { request_key = Some(canonical_key.replacen(":fc:", ":pkt:", 1)); 201 }
            "wrong-world" => { request_key = Some(canonical_key.replacen("fclifecycle", "another", 1)); 305 }
            "counted-upgrade" => { args.insert("correction".into(), JsonValue::string("counted")); 201 }
            "missing-reason" => { args.remove("reason"); 201 }
            "blank-reason" => { args.insert("reason".into(), JsonValue::string("  ")); 201 }
            "empty-evidence" => { args.insert("evidence_hex".into(), JsonValue::string("")); 201 }
            "oversized-evidence" => { args.insert("evidence_hex".into(), JsonValue::string("00".repeat(65_537))); 201 }
            "mixed-outcome" => { args.insert("outcome_value".into(), JsonValue::string("999")); 201 }
            "stale-predecessor" => { args.insert("expect_predecessor".into(), JsonValue::string(hash(b"stale").to_hex())); 561 }
            "stale-anchor" => { args.insert("expect_anchor".into(), JsonValue::string(registration.envelope.anchor().unwrap())); 561 }
            "noncanonical-predecessor" => {
                args.insert("expect_predecessor".into(), JsonValue::string(text(&resolved, "resolution_digest").to_uppercase())); 201
            }
            _ => unreachable!(),
        };
        let refused = call(&mut node, &alice, "forecast.resolve", args, request_key.as_deref());
        assert_refusal(&refused, expected);
        assert_eq!(write_state(&node), initial, "{case} must not mutate CAS or authority");
    }
    assert_refusal(&call(&mut node, &reader, "forecast.resolve", base_args.clone(), Some(&canonical_key)), 306);
    assert_refusal(&call(&mut node, &bob, "forecast.resolve", base_args.clone(), Some(&canonical_key)), 201);
    let hidden = show(&mut node, &bob, &id, None);
    let absent = show(&mut node, &bob, "fc_missing", None);
    assert_refusal(&hidden, 201);
    assert_eq!(hidden.human, absent.human);
    assert!(!hidden.envelope.data().contains_key("opening"));
    assert_eq!(write_state(&node), initial);

    // Reviewer privileges are checked again before dedup, including the ordinary
    // resolution path which historically replayed before checking record ownership.
    let admin = caller(&mut node, "reviewer", true, true);
    assert_ok(&show(&mut node, &admin, &id, None));
    let another = register(&mut node, &alice);
    let another_id = text(&another, "registration_id");
    let resolve_args = resolution_args(&another_id, &text(&another, "commitment_digest"));
    let resolve_key = key(&another_id, "resolve", 0);
    let admin_resolution = call(&mut node, &admin, "forecast.resolve", resolve_args.clone(), Some(&resolve_key));
    assert_ok(&admin_resolution);
    let admin_args = correction_args(&another_id, &text(&admin_resolution, "resolution_digest"), "withheld");
    let admin_key = key(&another_id, "correction", 0);
    assert_ok(&call(&mut node, &admin, "forecast.resolve", admin_args.clone(), Some(&admin_key)));
    let demoted = caller(&mut node, "reviewer", false, true);
    let after_admin = write_state(&node);
    assert_refusal(&call(&mut node, &demoted, "forecast.resolve", resolve_args, Some(&resolve_key)), 201);
    assert_refusal(&call(&mut node, &demoted, "forecast.resolve", admin_args, Some(&admin_key)), 201);
    assert_refusal(&show(&mut node, &demoted, &another_id, None), 201);
    assert_eq!(write_state(&node), after_admin);
}

fn append_record(node: &mut ServiceNode, dir: &Path, mut delta: DeltaRecord, source_bytes: Option<&[u8]>) {
    let mut cas = CasStore::open(dir.join("cas")).unwrap();
    delta.cas_root = Some(cas.put_bytes(source_bytes.unwrap_or(&delta.payload)).unwrap().0.root);
    let head = node.ledger().head(ContextId::CellFcst);
    node.ledger_mut().append_batch(
        ContextId::CellFcst, format!("seeded-{}", head.seq + 1), "fplined-CELL-FCST",
        "forecast-lifecycle-fixture", hash(b"fixture-stack"), DurabilityClass::Durable,
        vec![delta], vec![],
        Some(TimeEvidence::new(TimeSource::Manual, Instant::from_unix_seconds(1_900_000_000), None).unwrap()),
    ).unwrap();
}

/// Recovery must use a clock consistent with the fixture's retained history,
/// independent of the host date. Invalid chains still fail their own checks.
struct RecoveryClock;

impl RecordClock for RecoveryClock {
    fn observe(&self) -> Result<TimeEvidence, String> {
        TimeEvidence::new(TimeSource::Manual, Instant::from_unix_seconds(1_900_000_000), None)
            .map_err(|error| error.to_string())
    }
}

#[test]
fn recovery_rejects_forks_missing_predecessors_changed_evidence_and_duplicate_keys_across_forecasts() {
    let source = scratch("source");
    let mut node = open(&source).unwrap();
    let who = caller(&mut node, "alice", false, true);
    let registration = register(&mut node, &who);
    let id = text(&registration, "registration_id");
    let resolution = call(&mut node, &who, "forecast.resolve",
        resolution_args(&id, &text(&registration, "commitment_digest")), None);
    assert_ok(&resolution);
    let first = call(&mut node, &who, "forecast.resolve",
        correction_args(&id, &text(&resolution, "resolution_digest"), "withheld"), Some(&key(&id, "correction", 0)));
    assert_ok(&first);
    let second = call(&mut node, &who, "forecast.resolve",
        correction_args(&id, &text(&first, "correction_digest"), "uncounted"), Some(&key(&id, "correction", 1)));
    assert_ok(&second);
    let second_registration = register(&mut node, &who);
    let second_id = text(&second_registration, "registration_id");
    let second_resolution = call(&mut node, &who, "forecast.resolve",
        resolution_args(&second_id, &text(&second_registration, "commitment_digest")), None);
    assert_ok(&second_resolution);
    assert_ok(&call(&mut node, &who, "forecast.resolve",
        correction_args(&second_id, &text(&second_resolution, "resolution_digest"), "uncounted"),
        Some(&key(&second_id, "correction", 0))));
    let opening = fs::read(source.join("ops/forecast_vault.json")).unwrap();
    let deltas: Vec<_> = node.ledger().batches_for(ContextId::CellFcst).iter()
        .flat_map(|batch| batch.deltas.iter().cloned()).collect();
    assert_eq!(deltas.len(), 7);

    for fault in ["valid", "orphan", "duplicate", "fork", "evidence", "outcome-rewrite", "counted",
        "wrong-author", "wrong-original", "cas-mismatch", "duplicate-across-forecasts"]
    {
        let dir = scratch(fault);
        let mut seeded = open(&dir).unwrap();
        fs::write(dir.join("ops/forecast_vault.json"), &opening).unwrap();
        append_record(&mut seeded, &dir, deltas[0].clone(), None);
        if fault == "orphan" {
            append_record(&mut seeded, &dir, deltas[2].clone(), None);
        } else {
            append_record(&mut seeded, &dir, deltas[1].clone(), None);
            let mut first = deltas[2].clone();
            let JsonValue::Object(mut record) = json::parse(&first.payload).unwrap() else { panic!("correction") };
            match fault {
                "evidence" | "cas-mismatch" => {
                    let JsonValue::Object(evidence) = record.get_mut("evidence").unwrap() else { panic!("evidence") };
                    evidence.insert("content_hex".into(), JsonValue::string(hex(b"changed source bytes")));
                }
                "outcome-rewrite" => { record.insert("outcome_value".into(), JsonValue::string("999")); }
                "counted" => { record.insert("disposition".into(), JsonValue::string("counted")); }
                "wrong-author" => { record.insert("author_principal".into(), JsonValue::string("mallory")); }
                "wrong-original" => { record.insert("original_resolution_digest".into(), JsonValue::string(hash(b"wrong-original").to_hex())); }
                _ => {}
            }
            first.payload = json::encode(&JsonValue::Object(record)).unwrap();
            append_record(&mut seeded, &dir, first.clone(),
                if fault == "cas-mismatch" { Some(&deltas[2].payload) } else { None });
            if fault == "duplicate" {
                append_record(&mut seeded, &dir, first, None);
            } else {
                let mut second = deltas[3].clone();
                if fault == "fork" {
                    let JsonValue::Object(mut record) = json::parse(&second.payload).unwrap() else { panic!("correction") };
                    record.insert("prior_proof_digest".into(), JsonValue::string(text(&resolution, "resolution_digest")));
                    second.payload = json::encode(&JsonValue::Object(record)).unwrap();
                }
                append_record(&mut seeded, &dir, second, None);
            }
            if fault == "duplicate-across-forecasts" {
                for delta in &deltas[4..6] { append_record(&mut seeded, &dir, delta.clone(), None); }
                let first = json::parse(&deltas[2].payload).unwrap();
                let mut last = deltas[6].clone();
                let JsonValue::Object(mut record) = json::parse(&last.payload).unwrap() else { panic!("correction") };
                for field in ["_idem_raw_key", "_idem_key", "_idem_req_digest"] {
                    record.insert(field.into(), first.get(field).unwrap().clone());
                }
                last.payload = json::encode(&JsonValue::Object(record)).unwrap();
                append_record(&mut seeded, &dir, last, None);
            }
        }
        drop(seeded);
        match ServiceNode::open_with_clock(
            ProcessRole::Daemon, &dir, world(), *hash(b"forecast-lifecycle-session").as_bytes(),
            None, Box::new(RecoveryClock),
        ) {
            Ok(mut restored) if fault == "valid" => {
                let who = caller(&mut restored, "alice", false, true);
                let result = show(&mut restored, &who, &id, None);
                assert_ok(&result);
                assert_eq!(text(&result, "proof_digest"), text(&second, "correction_digest"));
            }
            Err(_) if fault != "valid" => {}
            Ok(_) => panic!("{fault} must fail authoritative recovery"),
            Err(error) => panic!("valid correction chain must recover: {error}"),
        }
    }
}

#[test]
fn missing_later_correction_bytes_do_not_poison_an_earlier_forecast_cut() {
    let dir = scratch("missing-cas");
    let mut node = open(&dir).unwrap();
    let who = caller(&mut node, "alice", false, true);
    let registration = register(&mut node, &who);
    let id = text(&registration, "registration_id");
    let resolved = call(&mut node, &who, "forecast.resolve",
        resolution_args(&id, &text(&registration, "commitment_digest")), None);
    assert_ok(&resolved);
    let original_anchor = resolved.envelope.anchor().unwrap().to_owned();
    let corrected = call(&mut node, &who, "forecast.resolve",
        correction_args(&id, &text(&resolved, "resolution_digest"), "uncounted"), Some(&key(&id, "correction", 0)));
    assert_ok(&corrected);
    let root = Digest::parse_hex(&text(&corrected, "cas_blake3")).unwrap();
    let manifest = node.cas().get_verified(root).unwrap().0;
    let chunk = node.cas().chunk_path(manifest.chunks[0].digest);
    fs::rename(&chunk, chunk.with_extension("retained")).unwrap();
    assert_refusal(&show(&mut node, &who, &id, None), 542);
    let historical = show(&mut node, &who, &id, Some(&original_anchor));
    assert_ok(&historical);
    assert_eq!(historical.envelope.anchor(), Some(original_anchor.as_str()));
    assert_eq!(text(&historical, "proof_digest"), text(&resolved, "resolution_digest"));
    assert_eq!(text(&historical, "disposition"), "counted");
    drop(node);
    assert!(open(&dir).is_err(), "restart must not discard an unreadable committed correction");
}

#[test]
fn indeterminate_correction_append_blocks_retries_until_authoritative_recovery() {
    let dir = scratch("indeterminate");
    let mut node = open(&dir).unwrap();
    let who = caller(&mut node, "alice", false, true);
    let registration = register(&mut node, &who);
    let id = text(&registration, "registration_id");
    let resolved = call(&mut node, &who, "forecast.resolve",
        resolution_args(&id, &text(&registration, "commitment_digest")), None);
    assert_ok(&resolved);
    let head = node.ledger().head(ContextId::CellFcst);
    let vault = fs::read(dir.join("ops/forecast_vault.json")).unwrap();
    let path = node.ledger().active_segment_path(ContextId::CellFcst);
    let retained = dir.join("retained-good-segment");
    fs::rename(&path, &retained).unwrap();
    fs::create_dir(&path).unwrap();
    let args = correction_args(&id, &text(&resolved, "resolution_digest"), "uncounted");
    let request_key = key(&id, "correction", 0);
    let failed = call(&mut node, &who, "forecast.resolve", args.clone(), Some(&request_key));
    assert_refusal(&failed, 505);
    assert_eq!(failed.exit, ExitCode::Indeterminate);
    assert_eq!(node.ledger().head(ContextId::CellFcst), head);
    assert_refusal(&call(&mut node, &who, "forecast.resolve", args.clone(), Some(&request_key)), 542);
    assert_eq!(fs::read(dir.join("ops/forecast_vault.json")).unwrap(), vault);
    drop(node);
    fs::rename(&path, dir.join("retained-directory-obstacle")).unwrap();
    fs::rename(retained, &path).unwrap();
    let mut node = open(&dir).unwrap();
    let who = caller(&mut node, "alice", false, true);
    assert_eq!(text(&show(&mut node, &who, &id, None), "proof_digest"), text(&resolved, "resolution_digest"));
    let retry = call(&mut node, &who, "forecast.resolve", args, Some(&request_key));
    assert_ok(&retry);
    assert_eq!(node.ledger().head(ContextId::CellFcst).seq, head.seq + 1);
}
