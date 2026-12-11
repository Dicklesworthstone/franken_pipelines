//! Replay a prepublication forecast from actual admitted XBRL and a witnessed log.
//! Synthetic source/issuer handoffs exercise mechanics, not official qualification.
#![cfg(feature = "m0")]

mod cos_rpc_common;

use std::collections::BTreeMap;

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
    FilingForecastSource, FilingReadConfig, FilingReader, ServiceNode, ServiceReply, ServiceRequest,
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
    let mut leaf = [0; 33];
    leaf[1..].copy_from_slice(commitment.as_bytes());
    let receipt = at(ISSUE + 10).unix_seconds();
    let mut proof = LogReceiptProof {
        commitment, root: sha256_bytes(&leaf), leaf_index: 0, tree_size: 1,
        receipt_unix_secs: receipt, earliest_unix_secs: receipt - 1, latest_unix_secs: receipt + 1,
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
