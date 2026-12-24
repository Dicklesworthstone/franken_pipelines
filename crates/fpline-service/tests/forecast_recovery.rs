//! BD-038: durable forecast openings and replay of the exact committed resolution.
//! Synthetic receipt bytes exercise storage/replay, not external timestamp authentication.
#![cfg(feature = "m0")]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use fpline_core::{DeploymentId, Digest, Opid, WorldId, hash::hash};
use fpline_envelope::{ExitCode, JsonValue, json};
use fpline_ledger::{ContextId, DeltaRecord};
use fpline_object::CasStore;
use fpline_runtime::storage::DurabilityClass;
use fpline_service::{
    CallerSurface, ProcessRole, ServiceNode, ServiceReply, ServiceRequest, ServiceRoleCap,
    SessionCredential,
};
use fpline_time::{Instant, TimeEvidence, TimeSource};

fn scratch(label: &str) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let dir = std::env::temp_dir().join(format!(
        "fpline-forecast-recovery-{label}-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed),
    ));
    fs::create_dir(&dir).expect("new isolated test directory");
    dir
}

fn world() -> WorldId {
    WorldId::ShadowOperator {
        deployment: DeploymentId::new("fcrecovery").unwrap(),
        opid: Opid::new(1).unwrap(),
    }
}

fn open(dir: &Path) -> Result<ServiceNode, String> {
    ServiceNode::open(ProcessRole::Daemon, dir, world(), *hash(b"forecast-recovery-session").as_bytes(), None)
}

fn owner(node: &mut ServiceNode) -> SessionCredential {
    node.sessions_mut().issue(
        "forecast-owner",
        BTreeSet::from([ServiceRoleCap::PublicRead, ServiceRoleCap::OperatorRead, ServiceRoleCap::FilingWrite]),
        CallerSurface::InteractiveHuman, "fplined", 501,
    )
}

fn call(node: &mut ServiceNode, who: &SessionCredential, verb: &str, args: BTreeMap<String, JsonValue>) -> ServiceReply {
    node.dispatch(ServiceRequest {
        credential: who.clone(), peer_uid: 501, audience: "fplined".into(), verb: verb.into(), args,
        idempotency_key: None,
    })
}

fn registration_args(kind: &str) -> BTreeMap<String, JsonValue> {
    let mut args = BTreeMap::from([
        ("question_id".into(), JsonValue::string("Q-REPLAY")),
        ("respondent_id".into(), JsonValue::string("C999001")),
        ("target_start_unix_secs".into(), JsonValue::unsigned(2_000_000_000)),
        ("law_kind".into(), JsonValue::string(kind)),
    ]);
    match kind {
        "gaussian" => {
            args.insert("mean".into(), JsonValue::string("0"));
            args.insert("std_dev".into(), JsonValue::string("1"));
        }
        "interval" => {
            args.insert("lower".into(), JsonValue::string("-1"));
            args.insert("upper".into(), JsonValue::string("1"));
            args.insert("alpha".into(), JsonValue::string("0.2"));
        }
        "bernoulli" => {
            args.insert("event".into(), JsonValue::string("event.replay"));
            args.insert("probability".into(), JsonValue::string("0.25"));
        }
        "discrete" => {
            args.insert("law_points".into(), json::parse(br#"[["0","1"],["2","3"]]"#).unwrap());
        }
        "quantiles" => {
            args.insert("law_points".into(), json::parse(br#"[["0.25","0","1"],["0.75","2","3"]]"#).unwrap());
        }
        _ => panic!("unexpected test law"),
    }
    args
}

fn register(node: &mut ServiceNode, who: &SessionCredential, kind: &str) -> (String, String) {
    let reply = call(node, who, "forecast.register", registration_args(kind));
    assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
    (
        reply.envelope.data()["registration_id"].as_str().unwrap().to_owned(),
        reply.envelope.data()["commitment_digest"].as_str().unwrap().to_owned(),
    )
}

fn resolution_args(id: &str, commitment: &str, log: bool) -> BTreeMap<String, JsonValue> {
    use std::fmt::Write;
    let proof = format!("synthetic-replay-imprint:{commitment}").into_bytes();
    let mut proof_hex = String::new();
    for byte in &proof { write!(&mut proof_hex, "{byte:02x}").unwrap(); }
    let mut args = BTreeMap::from([
        ("registration_id".into(), JsonValue::string(id)),
        ("receipt_unix_secs".into(), JsonValue::unsigned(1_900_000_000)),
        ("disclosure_unix_secs".into(), JsonValue::unsigned(2_100_000_000)),
        ("trust_anchor_digest".into(), JsonValue::string(hash(b"synthetic-trust-pin").to_hex())),
        ("receipt_token_digest".into(), JsonValue::string(hash(&proof).to_hex())),
        ("proof_hex".into(), JsonValue::string(proof_hex)),
        ("observation_source_digest".into(), JsonValue::string(hash(b"synthetic-observation").to_hex())),
        ("disclosure_locator".into(), JsonValue::string("fixture:forecast-recovery")),
    ]);
    if log {
        args.insert("receipt_kind".into(), JsonValue::string("transparency_log"));
        args.insert("log_id".into(), JsonValue::string("synthetic.log"));
        args.insert("checkpoint_index".into(), JsonValue::unsigned(42));
    } else {
        args.insert("receipt_kind".into(), JsonValue::string("rfc3161_tsa"));
        args.insert("tsa_authority".into(), JsonValue::string("synthetic.tsa"));
    }
    args
}

fn explain(node: &mut ServiceNode, who: &SessionCredential, id: &str) -> ServiceReply {
    call(node, who, "explain.id", BTreeMap::from([("id".into(), JsonValue::string(id))]))
}

fn edit_vault(dir: &Path, edit: impl FnOnce(&mut Vec<JsonValue>)) {
    let path = dir.join("ops/forecast_vault.json");
    let mut doc = json::parse(&fs::read(&path).unwrap()).unwrap();
    let JsonValue::Object(root) = &mut doc else { panic!("vault object") };
    let JsonValue::Array(entries) = root.get_mut("entries").unwrap() else { panic!("vault entries") };
    edit(entries);
    fs::write(path, json::encode(&doc).unwrap()).unwrap();
}

#[test]
fn exact_outcomes_receipt_variants_and_voids_survive_reopen() {
    let dir = scratch("all-laws");
    let mut node = open(&dir).unwrap();
    let who = owner(&mut node);
    let mut expected = Vec::new();
    for (kind, log, is_void) in [
        ("gaussian", false, false), ("interval", true, false),
        ("bernoulli", false, false), ("gaussian", true, true),
        ("discrete", false, false), ("quantiles", true, false),
    ] {
        let (id, commitment) = register(&mut node, &who, kind);
        let mut args = resolution_args(&id, &commitment, log);
        if is_void {
            args.insert("void_reason".into(), JsonValue::string("source withdrawn under frozen rule"));
        } else if kind == "bernoulli" {
            args.insert("outcome_occurred".into(), JsonValue::Bool(false));
        } else {
            args.insert("outcome_value".into(), JsonValue::string("0.10000000000000002"));
        }
        let reply = call(&mut node, &who, "forecast.resolve", args);
        assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
        expected.push((id.clone(), reply.envelope.data()["resolution_digest"].clone()));
        let batch = node.ledger().batches_for(ContextId::CellFcst).last().unwrap();
        let delta = &batch.deltas[0];
        let (_, bytes) = node.cas().get_verified(delta.cas_root.unwrap()).unwrap();
        assert_eq!(bytes, delta.payload);
        let record = json::parse(&bytes).unwrap();
        assert_eq!(record.get("schema").and_then(JsonValue::as_str), Some("fpline.forecast_resolution/2"));
        assert_eq!(record.get("receipt_kind").and_then(JsonValue::as_str), Some(if log { "transparency_log" } else { "rfc3161_tsa" }));
        if log { assert_eq!(record.get("checkpoint_index"), Some(&JsonValue::unsigned(42))); }
        if is_void {
            assert_eq!(record.get("outcome"), Some(&JsonValue::Null));
            assert_eq!(record.get("void_reason").and_then(JsonValue::as_str), Some("source withdrawn under frozen rule"));
            assert!(record.get("primary_loss").is_none());
        } else if kind == "bernoulli" {
            assert_eq!(record.get("outcome").and_then(|v| v.get("occurred")), Some(&JsonValue::Bool(false)));
        } else {
            assert_eq!(record.get("outcome").and_then(|v| v.get("value_bits")), Some(&JsonValue::string(0.10000000000000002_f64.to_bits().to_string())));
        }
    }
    drop(node);
    let mut node = open(&dir).expect("replay every stored resolution");
    let who = owner(&mut node);
    for (id, digest) in expected {
        let reply = explain(&mut node, &who, &id);
        assert_eq!(reply.exit, ExitCode::Ok);
        assert_eq!(reply.envelope.data()["resolved"], JsonValue::Bool(true));
        assert_eq!(reply.envelope.data()["resolution_digest"], digest);
    }
}

#[test]
fn vault_cache_cannot_create_or_replace_a_committed_resolution() {
    let dir = scratch("cache");
    let mut node = open(&dir).unwrap();
    let who = owner(&mut node);
    let (id, commitment) = register(&mut node, &who, "gaussian");
    drop(node);
    edit_vault(&dir, |entries| {
        let JsonValue::Object(entry) = &mut entries[0] else { panic!("entry") };
        entry.insert("resolved".into(), JsonValue::Bool(true));
        entry.insert("resolution_digest".into(), JsonValue::string(hash(b"fabricated-resolution").to_hex()));
    });
    let mut node = open(&dir).unwrap();
    let who = owner(&mut node);
    assert_eq!(explain(&mut node, &who, &id).envelope.data()["resolved"], JsonValue::Bool(false));
    let mut args = resolution_args(&id, &commitment, false);
    args.insert("outcome_value".into(), JsonValue::string("0.5"));
    let resolved = call(&mut node, &who, "forecast.resolve", args);
    assert_eq!(resolved.exit, ExitCode::Ok);
    let expected = resolved.envelope.data()["resolution_digest"].clone();
    drop(node);
    edit_vault(&dir, |entries| {
        let JsonValue::Object(entry) = &mut entries[0] else { panic!("entry") };
        entry.insert("resolved".into(), JsonValue::Bool(false));
        entry.insert("resolution_digest".into(), JsonValue::string(hash(b"wrong-cache").to_hex()));
    });
    let mut node = open(&dir).unwrap();
    let who = owner(&mut node);
    let reply = explain(&mut node, &who, &id);
    assert_eq!(reply.envelope.data()["resolved"], JsonValue::Bool(true));
    assert_eq!(reply.envelope.data()["resolution_digest"], expected);
}

#[test]
fn every_committed_forecast_requires_one_verified_private_opening() {
    for fault in ["missing-file", "missing-entry", "duplicate-entry", "altered-opening"] {
        let dir = scratch(fault);
        let mut node = open(&dir).unwrap();
        let who = owner(&mut node);
        register(&mut node, &who, "gaussian");
        drop(node);
        if fault == "missing-file" {
            fs::rename(dir.join("ops/forecast_vault.json"), dir.join("ops/forecast_vault.retained.json")).unwrap();
        } else {
            edit_vault(&dir, |entries| match fault {
                "missing-entry" => entries.clear(),
                "duplicate-entry" => entries.push(entries[0].clone()),
                "altered-opening" => {
                    let JsonValue::Object(entry) = &mut entries[0] else { panic!("entry") };
                    entry.insert("question_id".into(), JsonValue::string("Q-OTHER"));
                }
                _ => unreachable!(),
            });
        }
        assert!(open(&dir).is_err(), "{fault} must not silently drop committed forecasts");
    }
}

fn append_record(node: &mut ServiceNode, dir: &Path, mut delta: DeltaRecord, matching_cas: bool) {
    if matching_cas {
        let mut cas = CasStore::open(dir.join("cas")).unwrap();
        delta.cas_root = Some(cas.put_bytes(&delta.payload).unwrap().0.root);
    }
    let head = node.ledger().head(ContextId::CellFcst);
    let timestamp = Instant::from_unix_seconds(1_751_328_000);
    node.ledger_mut().append_batch(
        ContextId::CellFcst, format!("seeded-{}", head.seq + 1), "fplined-CELL-FCST",
        "forecast-recovery-test", hash(b"test-stack"), DurabilityClass::Durable,
        vec![delta], vec![], Some(TimeEvidence::new(TimeSource::Filing, timestamp, Some(1)).unwrap()),
    ).unwrap();
}

#[test]
fn resolution_replay_rejects_altered_evidence_and_incomplete_legacy_records() {
    // Obtain real writer records, then seed independent damaged stores. Do not edit
    // an authoritative history in place or regenerate expected resolution digests.
    let source = scratch("source");
    let mut node = open(&source).unwrap();
    let who = owner(&mut node);
    let (id, commitment) = register(&mut node, &who, "gaussian");
    let opening = fs::read(source.join("ops/forecast_vault.json")).unwrap();
    let commit_delta = node.ledger().batches_for(ContextId::CellFcst)[0].deltas[0].clone();
    let mut args = resolution_args(&id, &commitment, true);
    args.insert("outcome_value".into(), JsonValue::string("0.5"));
    assert_eq!(call(&mut node, &who, "forecast.resolve", args).exit, ExitCode::Ok);
    let resolution_delta = node.ledger().batches_for(ContextId::CellFcst)[1].deltas[0].clone();
    for fault in ["unchanged", "outcome", "checkpoint", "legacy", "duplicate", "cas-mismatch", "commitment"] {
        let dir = scratch(fault);
        let mut seeded = open(&dir).unwrap();
        fs::write(dir.join("ops/forecast_vault.json"), &opening).unwrap();
        let mut commit = commit_delta.clone();
        if fault == "commitment" {
            let JsonValue::Object(mut record) = json::parse(&commit.payload).unwrap() else { panic!("commit") };
            record.insert("commitment_digest".into(), JsonValue::string(hash(b"different-commitment").to_hex()));
            commit.payload = json::encode(&JsonValue::Object(record)).unwrap();
        }
        append_record(&mut seeded, &dir, commit.clone(), true);
        if fault == "duplicate" {
            append_record(&mut seeded, &dir, commit, true);
        } else {
            let mut resolution = resolution_delta.clone();
            let JsonValue::Object(mut record) = json::parse(&resolution.payload).unwrap() else { panic!("resolution") };
            match fault {
                "outcome" | "cas-mismatch" => {
                    let JsonValue::Object(value) = record.get_mut("outcome").unwrap() else { panic!("outcome") };
                    value.insert("value_bits".into(), JsonValue::string(0.75_f64.to_bits().to_string()));
                }
                "checkpoint" => { record.insert("checkpoint_index".into(), JsonValue::unsigned(43)); }
                "legacy" => { record.remove("schema"); record.remove("outcome"); }
                _ => {}
            }
            resolution.payload = json::encode(&JsonValue::Object(record)).unwrap();
            if fault == "cas-mismatch" {
                // The intact CAS object disagrees with the separately corrupted ledger payload.
                let mut cas = CasStore::open(dir.join("cas")).unwrap();
                resolution.cas_root = Some(cas.put_bytes(&resolution_delta.payload).unwrap().0.root);
            }
            append_record(&mut seeded, &dir, resolution, fault != "cas-mismatch");
        }
        drop(seeded);
        let reopened = open(&dir);
        if fault == "unchanged" {
            assert!(reopened.is_ok(), "valid seeded records must replay");
        } else {
            assert!(reopened.is_err(), "{fault} must fail replay");
        }
    }
}

#[test]
fn indeterminate_append_retains_the_reveal_and_blocks_fresh_retries() {
    let dir = scratch("indeterminate");
    let mut node = open(&dir).unwrap();
    let who = owner(&mut node);
    // Real OS rename fails with EISDIR. The persistence API conservatively marks
    // the outcome indeterminate at every publication fault boundary.
    let destination = node.ledger().active_segment_path(ContextId::CellFcst);
    fs::create_dir_all(&destination).unwrap();
    let reply = call(&mut node, &who, "forecast.register", registration_args("gaussian"));
    assert_eq!(reply.exit, ExitCode::Indeterminate, "{}", reply.human);
    assert_eq!(reply.envelope.refusal().unwrap().code(), 505);
    let vault_path = dir.join("ops/forecast_vault.json");
    let retained = fs::read(&vault_path).unwrap();
    let vault = json::parse(&retained).unwrap();
    let Some(JsonValue::Array(entries)) = vault.get("entries") else { panic!("entries") };
    assert_eq!(entries.len(), 1);
    let pending_id = entries[0].get("registration_id").and_then(JsonValue::as_str).unwrap();
    assert_eq!(explain(&mut node, &who, pending_id).exit, ExitCode::DomainLaw);
    let retry = call(&mut node, &who, "forecast.register", registration_args("gaussian"));
    assert_eq!(retry.exit, ExitCode::Degraded);
    assert_eq!(fs::read(&vault_path).unwrap(), retained, "retry must not rotate or discard the pending opening");
    assert_eq!(node.ledger().head(ContextId::CellFcst).seq, 0);
    // Preserve the obstacle and let authoritative recovery discard only the
    // proven-uncommitted private draft; its old vault bytes remain on disk.
    drop(node);
    fs::rename(&destination, dir.join("retained-segment-obstacle")).unwrap();
    let mut reopened = open(&dir).unwrap();
    let who = owner(&mut reopened);
    assert_eq!(explain(&mut reopened, &who, pending_id).exit, ExitCode::DomainLaw);
}

#[test]
fn registration_freezes_verified_respondent_facts_at_the_requested_cut() {
    let dir = scratch("filing-sources");
    let mut node = open(&dir).unwrap();
    let who = owner(&mut node);
    let ingest = |node: &mut ServiceNode, id, cid, value| {
        let reply = call(node, &who, "filing.ingest", BTreeMap::from([
            ("fact_id".into(), JsonValue::string(id)),
            ("company_id".into(), JsonValue::string(cid)),
            ("amount_mantissa".into(), JsonValue::string(value)),
        ]));
        assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
        (reply.envelope.anchor().unwrap().to_owned(),
         reply.envelope.data()["cas_blake3"].as_str().unwrap().to_owned())
    };
    let (_, root_b) = ingest(&mut node, "ff_input_b", "C999001", "10");
    let (before, root_a) = ingest(&mut node, "ff_input_a", "C999001", "20");
    let pinned_head = node.ledger().head(ContextId::CellFil);
    let (_, revised) = ingest(&mut node, "ff_input_a", "C999001", "30");
    ingest(&mut node, "ff_foreign", "C999002", "40");
    let inputs = |ids: &[&str]| JsonValue::Array(ids.iter().map(|id| JsonValue::string(*id)).collect());
    let mut args = registration_args("gaussian");
    args.insert("as_of".into(), JsonValue::string(&before));
    args.insert("filing_facts".into(), inputs(&["ff_input_b", "ff_input_a"]));
    let key = Some("freeze-source-cut".to_owned());
    let send = |node: &mut ServiceNode, who: &SessionCredential, args, key: Option<String>| {
        node.dispatch(ServiceRequest { credential: who.clone(), peer_uid: 501,
            audience: "fplined".into(), verb: "forecast.register".into(), args, idempotency_key: key })
    };
    let reply = send(&mut node, &who, args.clone(), key.clone());
    assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
    assert_eq!(reply.envelope.data()["input_anchor"].as_str(), Some(before.as_str()));
    assert_ne!(reply.envelope.anchor(), Some(before.as_str()));
    let id = reply.envelope.data()["registration_id"].as_str().unwrap().to_owned();
    let committed = node.ledger().batches_for(ContextId::CellFcst).last().unwrap();
    let delta = &committed.deltas[0];
    assert_eq!(delta.refs, vec![fpline_ledger::ContextRef {
        context: ContextId::CellFil, seq: pinned_head.seq, digest: pinned_head.digest,
    }]);
    let public = String::from_utf8(delta.payload.clone()).unwrap();
    for secret in [root_b.as_str(), root_a.as_str(), "ff_input_a", "ff_input_b"] {
        assert!(!public.contains(secret));
    }

    let writer = node.sessions_mut().issue(
        "forecast-owner", BTreeSet::from([ServiceRoleCap::FilingWrite]),
        CallerSurface::InteractiveHuman, "fplined", 501,
    );
    let denied = send(&mut node, &writer, args.clone(), key.clone());
    assert_eq!(denied.exit, ExitCode::Authorization);
    let head = node.ledger().head(ContextId::CellFcst);
    let vault = dir.join("ops/forecast_vault.json");
    let original = fs::read(&vault).unwrap();
    for (field, invalid) in [
        ("as_of", JsonValue::string("anc_unavailable")),
        ("filing_facts", inputs(&["ff_missing"])),
        ("filing_facts", inputs(&["ff_input_a", "ff_input_a"])),
        ("filing_facts", inputs(&["ff_input_a", " "])),
        ("filing_facts", inputs(&[])),
        ("filing_facts", inputs(&["ff_input_a"; 129])),
        ("filing_facts", JsonValue::string("ff_input_a")),
    ] {
        let mut rejected = args.clone();
        rejected.insert(field.into(), invalid);
        assert_ne!(send(&mut node, &who, rejected, None).exit, ExitCode::Ok);
    }
    let mut other = args.clone();
    other.remove("as_of");
    other.insert("filing_facts".into(), inputs(&["ff_foreign"]));
    let foreign = send(&mut node, &who, other, None);
    assert_eq!(foreign.envelope.refusal().unwrap().title(), "NoClaimInDomain");
    assert!(foreign.envelope.refusal().unwrap().why().starts_with("FactNotFound: "), "{}", foreign.human);
    assert_eq!(node.ledger().head(ContextId::CellFcst), head);
    assert_eq!(fs::read(&vault).unwrap(), original);

    drop(node);
    let mut recovered = open(&dir).unwrap();
    let who = owner(&mut recovered);
    let shown = call(&mut recovered, &who, "forecast.show", BTreeMap::from([
        ("registration_id".into(), JsonValue::string(&id)),
    ]));
    assert_eq!(shown.exit, ExitCode::Ok, "{}", shown.human);
    let opening = &shown.envelope.data()["registration"];
    assert_eq!(opening.get("anchor_id").and_then(JsonValue::as_str), Some(before.as_str()));
    let mut roots = vec![root_a, root_b];
    roots.sort();
    assert_eq!(opening.get("source_digests"), Some(&inputs(&[&roots[0], &roots[1]])));
    assert!(!roots.contains(&revised));
    let replay = send(&mut recovered, &who, args.clone(), key.clone());
    assert_eq!(replay.exit, ExitCode::Ok);
    assert_eq!(replay.envelope.data()["input_anchor"].as_str(), Some(before.as_str()));
    assert_eq!(replay.envelope.data()["already_prepared"], JsonValue::Bool(true));
    assert_eq!(replay.envelope.data()["counted_eligible"], JsonValue::Bool(false));
    assert_eq!(replay.envelope.data()["receipt_authentication"], JsonValue::string("not_verified"));
    for field in ["registration_id", "commitment_digest", "input_anchor", "cas_blake3",
        "cell_fcst_seq", "is_nowcast_at_issue"] {
        assert_eq!(replay.envelope.data()[field], reply.envelope.data()[field], "{field}");
    }
    assert_eq!(recovered.ledger().head(ContextId::CellFcst), head);

    // Remove access to the committed opening evidence while keeping the cache intact.
    let root = Digest::parse_hex(reply.envelope.data()["cas_blake3"].as_str().unwrap()).unwrap();
    let manifest = recovered.cas().get_verified(root).unwrap().0;
    let chunk = recovered.cas().chunk_path(manifest.chunks[0].digest);
    let retained = chunk.with_extension("retained");
    fs::rename(&chunk, &retained).unwrap();
    let missing = send(&mut recovered, &who, args, key);
    fs::rename(&retained, &chunk).unwrap();
    assert_eq!(missing.envelope.refusal().unwrap().code(), 542);
    assert!(!missing.envelope.data().contains_key("outcome_json"));
    assert_eq!(recovered.ledger().head(ContextId::CellFcst), head);

    // Historical-anchor-only registration is valid for an ordinary writer.
    let mut anchored = registration_args("gaussian");
    anchored.insert("as_of".into(), JsonValue::string(&before));
    let writer = recovered.sessions_mut().issue(
        "forecast-writer", BTreeSet::from([ServiceRoleCap::FilingWrite]),
        CallerSurface::InteractiveHuman, "fplined", 501,
    );
    let anchored = send(&mut recovered, &writer, anchored, None);
    assert_eq!(anchored.exit, ExitCode::Ok, "{}", anchored.human);
    assert_eq!(anchored.envelope.data()["input_anchor"].as_str(), Some(before.as_str()));
    assert!(recovered.ledger().batches_for(ContextId::CellFcst).last().unwrap().deltas[0].refs.is_empty());
}

#[test]
fn tabulated_forecasts_score_the_frozen_representation_and_reject_malformed_rows() {
    let dir = scratch("tabulated");
    let mut node = open(&dir).unwrap();
    let who = owner(&mut node);
    for (kind, rule, expected, log) in [
        ("discrete", "Crps", "0.625000000000", Some("+inf")),
        ("quantiles", "FiniteQuantile", "0.250000000000", None),
    ] {
        let (id, commitment) = register(&mut node, &who, kind);
        let mut args = resolution_args(&id, &commitment, false);
        args.insert("outcome_value".into(), JsonValue::string("1"));
        let resolved = call(&mut node, &who, "forecast.resolve", args);
        assert_eq!(resolved.exit, ExitCode::Ok, "{}", resolved.human);
        let data = resolved.envelope.data();
        assert_eq!(data["rule"].as_str(), Some(rule));
        assert_eq!(data["primary_loss"].as_str(), Some(expected));
        assert_eq!(data.get("log_loss").and_then(JsonValue::as_str), log);
    }
    let before = node.ledger().batches_for(ContextId::CellFcst).len();
    for (kind, rows) in [
        ("discrete", r#"[["0","1"],["0","2"]]"#),
        ("discrete", r#"[["0","0"]]"#),
        ("quantiles", r#"[["0.25","2","1"],["0.75","1","1"]]"#),
        ("quantiles", r#"[["0.25","2"]]"#),
        ("gaussian", r#"[["0","1"]]"#),
    ] {
        let mut args = registration_args(kind);
        args.insert("law_points".into(), json::parse(rows.as_bytes()).unwrap());
        let reply = call(&mut node, &who, "forecast.register", args);
        assert_ne!(reply.exit, ExitCode::Ok, "{kind} accepted {rows}");
    }
    assert_eq!(node.ledger().batches_for(ContextId::CellFcst).len(), before);
}

#[test]
fn an_observation_cannot_resolve_a_causal_estimand_or_be_erased_by_a_void() {
    let dir = scratch("causal");
    let mut node = open(&dir).unwrap();
    let who = owner(&mut node);
    for estimand in ["interventional", "counterfactual"] {
        let mut args = registration_args("gaussian");
        args.insert("estimand".into(), JsonValue::string(estimand));
        let registered = call(&mut node, &who, "forecast.register", args);
        assert_eq!(registered.exit, ExitCode::Ok, "{}", registered.human);
        let id = registered.envelope.data()["registration_id"].as_str().unwrap();
        let commitment = registered.envelope.data()["commitment_digest"].as_str().unwrap();
        let mut args = resolution_args(id, commitment, false);
        let before = node.ledger().batches_for(ContextId::CellFcst).len();
        args.insert("outcome_value".into(), JsonValue::string("1"));
        let refused = call(&mut node, &who, "forecast.resolve", args.clone());
        assert_eq!(refused.envelope.refusal().unwrap().code(), 223);
        assert_eq!(refused.exit, ExitCode::DomainLaw);
        args.insert("void_reason".into(), JsonValue::string("unavailable"));
        let contradictory = call(&mut node, &who, "forecast.resolve", args.clone());
        assert_eq!(contradictory.envelope.refusal().unwrap().code(), 617);
        assert_eq!(node.ledger().batches_for(ContextId::CellFcst).len(), before);

        args.remove("outcome_value");
        let void = call(&mut node, &who, "forecast.resolve", args);
        assert_eq!(void.exit, ExitCode::Ok, "{}", void.human);
        assert_eq!(void.envelope.data()["disposition"].as_str(), Some("void"));
        assert!(!void.envelope.data().contains_key("primary_loss"));
    }
    drop(node);
    assert!(open(&dir).is_ok());
}

fn fixture_resolution_policy() -> BTreeMap<String, JsonValue> {
    BTreeMap::from([
        ("source_locator".into(), JsonValue::string("fixture:ferc/p700/row9")),
        ("target_end_unix_secs".into(), JsonValue::unsigned(4_110_000_000)),
        ("vintage".into(), JsonValue::string("first_published")),
        ("first_disclosure_search".into(), JsonValue::string("scan original releases and mirrors")),
        ("information_cutoff_unix_secs".into(), JsonValue::unsigned(4_000_000_000)),
        ("source_policy".into(), JsonValue::string(hash(b"admitted fixture source reader").to_hex())),
        ("time_policy".into(), JsonValue::string(hash(b"admitted fixture receipt verifier").to_hex())),
    ])
}

#[test]
fn typed_resolution_policy_survives_restart_in_its_private_opening() {
    use fpline_forecast::resolved_score::ForecastResolutionRule;

    let dir = scratch("typed-policy");
    let mut node = open(&dir).unwrap();
    let who = owner(&mut node);
    let mut cases = Vec::new();
    for vintage in [JsonValue::string("first_published"), JsonValue::Object(BTreeMap::from([
        ("named".into(), JsonValue::string("provider revision 1")),
    ]))] {
        let mut fields = fixture_resolution_policy();
        fields.insert("vintage".into(), vintage);
        let policy = JsonValue::Object(fields);
        let mut args = registration_args("gaussian");
        args.insert("target_start_unix_secs".into(), JsonValue::unsigned(4_100_000_000));
        args.insert("resolution_policy".into(), policy.clone());
        let registered = call(&mut node, &who, "forecast.register", args);
        assert_eq!(registered.exit, ExitCode::Ok, "{}", registered.human);
        let id = registered.envelope.data()["registration_id"].as_str().unwrap().to_owned();
        let delta = &node.ledger().batches_for(ContextId::CellFcst).last().unwrap().deltas[0];
        let public_commit = json::parse(&delta.payload).unwrap();
        assert!(public_commit.get("resolution_policy").is_none());
        assert!(public_commit.get("disclosure_search_rule").is_none());

        let query = BTreeMap::from([("registration_id".into(), JsonValue::string(&id))]);
        let show = call(&mut node, &who, "forecast.show", query.clone());
        assert_eq!(show.exit, ExitCode::Ok, "{}", show.human);
        let reg = &show.envelope.data()["registration"];
        assert_eq!(reg.get("resolution_policy"), Some(&policy));
        let recovered = ForecastResolutionRule::from_registration_binding(
            reg.get("disclosure_search_rule").and_then(JsonValue::as_str).unwrap(),
        ).unwrap();
        assert_eq!(recovered.target.world, world());
        assert_eq!(recovered.target.question, "Q-REPLAY");
        assert_eq!(recovered.target.respondent, "C999001");
        assert_eq!(recovered.target.target_start, 4_100_000_000);
        assert_eq!(reg.get("source_digests"), Some(&JsonValue::Array(vec![])));
        assert_eq!(show.envelope.data()["counted_eligible"], JsonValue::Bool(false));
        cases.push((query, reg.clone(), show.envelope.data()["opening"].clone()));
    }
    drop(node);
    let mut recovered = open(&dir).unwrap();
    let who = owner(&mut recovered);
    for (query, registration, opening) in cases {
        let show = call(&mut recovered, &who, "forecast.show", query);
        assert_eq!(show.exit, ExitCode::Ok, "{}", show.human);
        assert_eq!(show.envelope.data()["registration"], registration);
        assert_eq!(show.envelope.data()["opening"], opening);
    }
}

#[test]
fn unbound_foreign_ambiguous_and_late_policy_inputs_refuse_before_write() {
    use fpline_forecast::resolved_score::RESOLUTION_RULE_PREFIX;

    let dir = scratch("typed-policy-refusal");
    let mut node = open(&dir).unwrap();
    let who = owner(&mut node);
    // Create a real retained input anchor, also exercising the legacy free-form route.
    let (legacy_id, _) = register(&mut node, &who, "gaussian");
    let show = call(&mut node, &who, "forecast.show", BTreeMap::from([
        ("registration_id".into(), JsonValue::string(legacy_id)),
    ]));
    assert_eq!(show.exit, ExitCode::Ok, "{}", show.human);
    assert!(show.envelope.data()["registration"].get("resolution_policy").is_none());
    let before = node.ledger().head(ContextId::CellFcst);
    let old_vault = fs::read(dir.join("ops/forecast_vault.json")).unwrap();

    let policy_args = |policy: BTreeMap<String, JsonValue>| {
        let mut args = registration_args("gaussian");
        args.insert("target_start_unix_secs".into(), JsonValue::unsigned(4_100_000_000));
        args.insert("resolution_policy".into(), JsonValue::Object(policy));
        args
    };
    for (field, value) in [
        ("world", JsonValue::string("shp.another-world")),
        ("source_policy", JsonValue::string("00".repeat(32))),
        ("time_policy", JsonValue::string("invalid")),
        ("source_locator", JsonValue::string(" ")),
        ("target_end_unix_secs", JsonValue::unsigned(4_100_000_000)),
        ("vintage", JsonValue::string("latest")),
        ("vintage", JsonValue::Object(BTreeMap::from([("named".into(), JsonValue::string(" "))]))),
        ("information_cutoff_unix_secs", JsonValue::unsigned(4_100_000_000)),
        ("information_cutoff_unix_secs", JsonValue::unsigned(1)),
    ] {
        let mut policy = fixture_resolution_policy();
        policy.insert(field.into(), value);
        let reply = call(&mut node, &who, "forecast.register", policy_args(policy));
        assert_ne!(reply.exit, ExitCode::Ok, "accepted invalid {field}");
    }
    let mut missing = fixture_resolution_policy();
    missing.remove("vintage");
    assert_ne!(call(&mut node, &who, "forecast.register", policy_args(missing)).exit, ExitCode::Ok);
    let mut simultaneous = policy_args(fixture_resolution_policy());
    simultaneous.insert("disclosure_search_rule".into(), JsonValue::string("later source"));
    assert_ne!(call(&mut node, &who, "forecast.register", simultaneous).exit, ExitCode::Ok);
    let mut spoof = registration_args("gaussian");
    spoof.insert("disclosure_search_rule".into(), JsonValue::string(format!("{RESOLUTION_RULE_PREFIX}0102")));
    assert_ne!(call(&mut node, &who, "forecast.register", spoof).exit, ExitCode::Ok);
    let mut causal = policy_args(fixture_resolution_policy());
    causal.insert("estimand".into(), JsonValue::string("interventional"));
    let refused = call(&mut node, &who, "forecast.register", causal);
    assert_eq!(refused.envelope.refusal().unwrap().code(), 223);
    assert_eq!(node.ledger().head(ContextId::CellFcst), before);
    assert_eq!(fs::read(dir.join("ops/forecast_vault.json")).unwrap(), old_vault);
}

#[path = "forecast_recovery/verified_show.rs"]
mod verified_show;

#[path = "forecast_recovery/mixture.rs"]
mod mixture;

#[path = "forecast_recovery/witnessed_log.rs"]
mod witnessed_log;
