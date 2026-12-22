//! Real service, parser, CAS, source permissions, ledger and signed-log verifier
//! over explicitly invented fixture observations and independently keyed test
//! signatures. This is mechanical coverage, never prospective field evidence.

use super::*;
use std::collections::BTreeMap;
use fpline_core::hash::sha256_bytes;
use fpline_envelope::{ExitCode, JsonValue, json};
use fpline_forecast::{ed25519_pubkey_from_seed, sign_ed25519,
    transparency::{LogReceiptProof, PinnedLog}};
use fpline_service::{FilingReadConfig, FilingReader, ServiceReply, ServiceRequest,
    forecast_log::ForecastLogPolicies,
    forecast_wngsr::{WngsrForecastSource, WngsrOriginalPublication, WNGSR_FORECAST_QUANTITY, WNGSR_FORECAST_UNIT}};

const QUESTION: &str = "RQ-EIA-synthetic";
const LOG: &str = "synthetic-independent-wngsr-log";
const CAPTURE: i64 = 21 * 86_400;
const PUBLICATION: i64 = 20 * 86_400;

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut value = String::new();
    for byte in bytes { write!(&mut value, "{byte:02x}").unwrap(); } value
}
fn source(scope: FilingDecisionScope) -> WngsrForecastSource {
    WngsrForecastSource { scope, question_id: QUESTION.into(), source_locator: "synthetic:wngsr:east:2026-12-18".into(),
        region: WngsrRegion::East, previous_week_ending: CivilDate::new(2026, 12, 11).unwrap(),
        week_ending: CivilDate::new(2026, 12, 18).unwrap(), target_start_unix_secs: at(8 * 86_400).unix_seconds(),
        target_end_unix_secs: at(15 * 86_400).unix_seconds(), parser: fpline_harvest::eia::parser_fingerprint(),
        calendar_policy: hash(b"synthetic frozen weekly calendar"), disclosure_policy: hash(b"synthetic frozen public-channel search") }
}
fn report(with_proof: bool) -> Report {
    let mut rows = eia_common::report();
    rows[2][0] = "Released: December 24, 2026 at 10:30 a.m. (eastern time) for the Week Ending December 18, 2026".into();
    rows[3][0] = "Next Release: December 31, 2026".into();
    rows[5][13] = "Year Ago (12/18/25)".into();
    rows[6][1] = "18-Dec-26".into(); rows[6][4] = "11-Dec-26".into();
    // Deliberately make printed stock difference, implied flow and published
    // net change all different: only the exact publisher change may resolve.
    rows[7][1] = "1,000".into(); rows[7][4] = "900".into(); rows[7][7] = "34.25".into(); rows[7][10] = "30".into();
    let mut report = Report::new(eia_common::csv(&rows), "future synthetic report");
    if with_proof {
        let source = source(FilingDecisionScope { world: world(), context: id("CELL-FIL"), principal: id("reader"),
            observation_policy: hash(b"frozen synthetic WNGSR observation policy") });
        report.publication = WngsrOriginalPublication { source_sha256: eia_common::sha(&report.bytes),
            previous_week_ending: source.previous_week_ending, week_ending: source.week_ending,
            calendar_policy: source.calendar_policy, disclosure_policy: source.disclosure_policy,
            first_public_at: SupportedTime::at(at(PUBLICATION)), channel_locator: "synthetic:original-channel-search".into(),
            evidence: b"Synthetic independently retained channel/search witness; no real disclosure is claimed".to_vec() }
            .encode().unwrap();
    }
    report
}
fn configure(rig: &mut Rig, source: WngsrForecastSource) {
    let config = FilingReadConfig::new(fpline_units::Registry::new(vec![], vec![]).unwrap(),
        rig.fixture.disclosure.clone(), BTreeMap::from([(id("reader"), FilingReader {
            scope: source.scope.clone(), purpose: id("analysis"), usage: rig.fixture.usage.clone(),
        })])).unwrap().with_forecast_wngsr_sources(vec![source]).unwrap();
    rig.node.configure_filing_reads(config).unwrap();
}
fn log(node: &mut ServiceNode) -> PinnedLog {
    let log_key = ed25519_pubkey_from_seed(&[31; 32]); let witness_key = ed25519_pubkey_from_seed(&[47; 32]);
    let pinned_at = at(-100).unix_seconds(); let pinned_root = sha256_bytes(b"");
    let policy = PinnedLog::new(LOG, log_key, witness_key, 0, pinned_root, pinned_at).unwrap();
    let row = JsonValue::Object(BTreeMap::from([
        ("question_id".into(), JsonValue::string(QUESTION)), ("log_id".into(), JsonValue::string(LOG)),
        ("log_key".into(), JsonValue::string(hex(&log_key))), ("witness_key".into(), JsonValue::string(hex(&witness_key))),
        ("pinned_size".into(), JsonValue::unsigned(0)), ("pinned_root".into(), JsonValue::string(hex(&pinned_root))),
        ("pinned_at_unix_secs".into(), JsonValue::Number(pinned_at.to_string())),
    ]));
    let bytes = json::encode(&JsonValue::Object(BTreeMap::from([
        ("schema".into(), JsonValue::string("fpline.forecast-log-policies/1")), ("logs".into(), JsonValue::Array(vec![row])),
    ]))).unwrap();
    node.install_forecast_log_policies(ForecastLogPolicies::parse(&bytes).unwrap()).unwrap(); policy
}
fn call(rig: &mut Rig, verb: &str, args: BTreeMap<String, JsonValue>, key: Option<String>) -> ServiceReply {
    rig.node.dispatch(ServiceRequest { credential: rig.credential.clone(), peer_uid: 501,
        audience: "fplined".into(), verb: verb.into(), args, idempotency_key: key })
}
struct Registered { id: String, source: WngsrForecastSource, source_cut: String }
fn prepare(report: &Report, receipt: bool) -> (Rig, Registered) {
    let mut rig = Rig::new(&[report]); let source = source(rig.scope.clone());
    configure(&mut rig, source.clone()); let policy = log(&mut rig.node);
    rig.clock.seconds.store(10, Ordering::SeqCst); rig.set_time(10);
    let rule = source.resolution_rule(at(0).unix_seconds(), policy.policy_digest());
    let resolution_policy = JsonValue::Object(BTreeMap::from([
        ("source_locator".into(), JsonValue::string(&rule.target.source_locator)),
        ("target_end_unix_secs".into(), JsonValue::Number(rule.target.target_end_exclusive.to_string())),
        ("vintage".into(), JsonValue::string("first_published")),
        ("first_disclosure_search".into(), JsonValue::string(&rule.first_disclosure_search)),
        ("information_cutoff_unix_secs".into(), JsonValue::Number(rule.information_cutoff_unix_secs.to_string())),
        ("source_policy".into(), JsonValue::string(rule.source_policy.to_hex())),
        ("time_policy".into(), JsonValue::string(rule.time_policy.to_hex())),
    ]));
    let registered = call(&mut rig, "forecast.register", BTreeMap::from([
        ("question_id".into(), JsonValue::string(QUESTION)), ("respondent_id".into(), JsonValue::string(source.respondent_id())),
        ("target_start_unix_secs".into(), JsonValue::Number(source.target_start_unix_secs.to_string())),
        ("law_kind".into(), JsonValue::string("gaussian")), ("mean".into(), JsonValue::string("35")),
        ("std_dev".into(), JsonValue::string("5")), ("quantity".into(), JsonValue::string(WNGSR_FORECAST_QUANTITY)),
        ("unit".into(), JsonValue::string(WNGSR_FORECAST_UNIT)), ("resolution_policy".into(), resolution_policy),
    ]), None);
    assert_eq!(registered.exit, ExitCode::Ok, "{}", registered.human);
    let id = registered.envelope.data()["registration_id"].as_str().unwrap().to_owned();
    let commitment = Digest::parse_hex(registered.envelope.data()["commitment_digest"].as_str().unwrap()).unwrap();
    if receipt {
        let mut leaf = [0; 33]; leaf[1..].copy_from_slice(commitment.as_bytes());
        let mut proof = LogReceiptProof { commitment, root: sha256_bytes(&leaf), leaf_index: 0, tree_size: 1,
            receipt_unix_secs: at(20).unix_seconds(), earliest_unix_secs: at(19).unix_seconds(), latest_unix_secs: at(21).unix_seconds(),
            log_signature: [0; 64], witness_signature: [0; 64], inclusion_path: vec![], consistency_path: vec![] };
        proof.log_signature = sign_ed25519(&[31; 32], &proof.checkpoint_signing_bytes(&policy)).1;
        proof.witness_signature = sign_ed25519(&[47; 32], &proof.witness_signing_bytes(&policy)).1;
        rig.clock.seconds.store(30, Ordering::SeqCst); rig.set_time(30);
        let attached = call(&mut rig, "forecast.receipt.record", BTreeMap::from([
            ("registration_id".into(), JsonValue::string(&id)), ("log_proof_hex".into(), JsonValue::string(hex(&proof.encode().unwrap()))),
        ]), Some(format!("fpline1:{}:fc:{}:{id}:receipt:g0", world(), source.respondent_id())));
        assert_eq!(attached.exit, ExitCode::Ok, "{}", attached.human);
    }
    let inputs = rig.inputs(report, CAPTURE, 0);
    let admitted = rig.admit(&inputs, "forecast-report", 1, CAPTURE + 300,
        AvailabilityTime::at(at(PUBLICATION)), AvailabilityTime::at(at(CAPTURE + 250)));
    configure(&mut rig, source.clone());
    (rig, Registered { id, source, source_cut: admitted.anchor })
}
fn resolve(rig: &mut Rig, registration: &Registered) -> ServiceReply {
    rig.clock.seconds.store(CAPTURE + 400, Ordering::SeqCst); rig.set_time(CAPTURE + 400);
    call(rig, "forecast.resolve", BTreeMap::from([
        ("registration_id".into(), JsonValue::string(&registration.id)), ("from_source".into(), JsonValue::Bool(true)),
        ("as_of".into(), JsonValue::string(&registration.source_cut)),
        ("expect_anchor".into(), JsonValue::string(&registration.source_cut)),
    ]), Some(format!("fpline1:{}:fc:{}:{}:resolve:g0", world(), registration.source.respondent_id(), registration.id)))
}
fn verify(rig: &mut Rig, registration: &Registered) -> ServiceReply {
    call(rig, "forecast.show", BTreeMap::from([
        ("registration_id".into(), JsonValue::string(&registration.id)), ("verify".into(), JsonValue::Bool(true)),
    ]), None)
}
fn refused(reply: ServiceReply) {
    assert_ne!(reply.exit, ExitCode::Ok, "{}", reply.human);
    for field in ["opening", "counted_eligible", "observation_source_digest", "disclosure_proof_digest"] {
        assert!(!reply.envelope.data().contains_key(field));
    }
}

#[test]
fn native_wngsr_resolution_reads_published_change_and_reverifies_after_restart() {
    let report = report(true); let (mut rig, registration) = prepare(&report, true);
    let resolved = resolve(&mut rig, &registration);
    assert_eq!(resolved.exit, ExitCode::Ok, "{}", resolved.human);
    assert_eq!(resolved.envelope.data()["source_resolved"], JsonValue::Bool(true));
    // Durable structural replay alone has never authenticated a receipt.
    assert_ne!(resolved.envelope.data().get("counted_eligible"), Some(&JsonValue::Bool(true)));
    let head = rig.node.ledger().head(ContextId::CellFcst);
    let row = rig.node.ledger().batches_for(ContextId::CellFcst).last().unwrap().deltas.iter()
        .find(|row| row.kind == "forecast.resolve").unwrap();
    assert!(row.refs.iter().any(|reference| reference.context == ContextId::CellFil));
    let record = json::parse(&row.payload).unwrap();
    let expected_bits = 34.25_f64.to_bits().to_string();
    assert_eq!(record.get("outcome").and_then(|value| value.get("value_bits")).and_then(JsonValue::as_str),
        Some(expected_bits.as_str()));
    let verified = verify(&mut rig, &registration);
    assert_eq!(verified.exit, ExitCode::Ok, "{}", verified.human);
    assert_eq!(verified.envelope.data()["receipt_authentication"].as_str(), Some("independently_verified"));
    assert_eq!(verified.envelope.data()["observation_source_digest"], JsonValue::string(hash(&report.bytes).to_hex()));
    assert_eq!(verified.envelope.data()["disclosure_proof_digest"], JsonValue::string(hash(&report.publication).to_hex()));
    assert_eq!(resolve(&mut rig, &registration).envelope.data()["already_prepared"], JsonValue::Bool(true));
    assert_eq!(rig.node.ledger().head(ContextId::CellFcst), head);
    let mut rig = rig.reopen();
    refused(verify(&mut rig, &registration));
    configure(&mut rig, registration.source.clone()); log(&mut rig.node);
    let reopened = verify(&mut rig, &registration);
    assert_eq!(reopened.exit, ExitCode::Ok, "{}", reopened.human);
    assert_eq!(reopened.envelope.data(), verified.envelope.data());
    let raw = Digest::from_bytes(*eia_common::sha(&report.bytes).as_bytes());
    rig.fixture.current_rights.retain(|grant| grant.source.source != raw);
    rig.fixture.refresh_disclosure(rig.fixture.spec.epoch + 1);
    configure(&mut rig, registration.source.clone());
    refused(verify(&mut rig, &registration)); refused(resolve(&mut rig, &registration));
    assert_eq!(rig.node.ledger().head(ContextId::CellFcst), head);
}

#[test]
fn first_retained_capture_and_missing_receipt_never_become_original_disclosure() {
    for (proof, receipt) in [(false, true), (true, false)] {
        let report = report(proof); let (mut rig, registration) = prepare(&report, receipt);
        let head = rig.node.ledger().head(ContextId::CellFcst);
        refused(resolve(&mut rig, &registration));
        assert_eq!(rig.node.ledger().head(ContextId::CellFcst), head);
    }
}

#[test]
fn substituted_publication_binding_and_missing_reported_change_refuse_without_writes() {
    for fault in ["source", "calendar", "search", "week", "publication", "missing", "annotation"] {
        let mut report = report(true);
        if matches!(fault, "missing" | "annotation") {
            let mut text = String::from_utf8(report.bytes.clone()).unwrap();
            text = text.replacen("East,\"1,000\",,,900,,,34.25,,,30", if fault == "missing" {
                "East,\"1,000\",,,900,,,NA,,,30"
            } else { "East,\"1,000\",,,900,,,34.25,r,,30" }, 1);
            assert_ne!(text.as_bytes(), report.bytes.as_slice()); report.bytes = text.into_bytes();
        }
        let mut proof = WngsrOriginalPublication::parse(&report.publication).unwrap();
        proof.source_sha256 = eia_common::sha(&report.bytes);
        match fault {
            "source" => proof.source_sha256 = eia_common::sha(b"other report"),
            "calendar" => proof.calendar_policy = hash(b"changed calendar"),
            "search" => proof.disclosure_policy = hash(b"changed search"),
            "week" => { proof.week_ending = proof.week_ending.checked_add_days(7).unwrap();
                proof.previous_week_ending = proof.previous_week_ending.checked_add_days(7).unwrap(); },
            "publication" => proof.first_public_at = SupportedTime::at(at(PUBLICATION + 1)),
            _ => {},
        }
        report.publication = proof.encode().unwrap();
        let (mut rig, registration) = prepare(&report, true); let head = rig.node.ledger().head(ContextId::CellFcst);
        refused(resolve(&mut rig, &registration));
        assert_eq!(rig.node.ledger().head(ContextId::CellFcst), head);
    }
}
