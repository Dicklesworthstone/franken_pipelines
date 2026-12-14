//! Shared synthetic filing fixture and independent log and witness signatures.

use std::collections::BTreeMap;

use crate::cos_rpc_common::{self, Rig, at, id, registry};
use fpline_claim::SourceSha256;
use fpline_core::{Digest, hash::sha256_bytes};
use fpline_envelope::{ExitCode, JsonValue, json};
use fpline_filing::mapping::MemberRole;
use fpline_forecast::{
    ed25519_pubkey_from_seed, sign_ed25519,
    transparency::{LogReceiptProof, PinnedLog},
};
use fpline_service::{
    FilingForecastSource, FilingReadConfig, FilingReader, ServiceNode, ServiceReply, ServiceRequest,
    SessionCredential, forecast_log::ForecastLogPolicies,
};
use fpline_time::SupportedTime;

pub(super) const ISSUE: i64 = -80_000_000;
pub(super) const QUESTION: &str = "Q-FILING-P700";
pub(super) const LOG: &str = "synthetic-independent-page700-log";

pub(super) fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut result = String::new();
    for byte in bytes { write!(&mut result, "{byte:02x}").unwrap(); }
    result
}

pub(super) fn log(node: &mut ServiceNode) -> PinnedLog {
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

pub(super) fn signed_receipt(policy: &PinnedLog, commitment: Digest) -> Vec<u8> {
    let receipt = at(ISSUE + 10).unix_seconds();
    signed_receipt_at(policy, commitment, receipt, receipt - 1, receipt + 1)
}

pub(super) fn signed_receipt_at(policy: &PinnedLog, commitment: Digest, receipt: i64, earliest: i64, latest: i64) -> Vec<u8> {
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

pub(super) fn call(node: &mut ServiceNode, credential: &SessionCredential, verb: &str,
    args: BTreeMap<String, JsonValue>) -> ServiceReply {
    node.dispatch(ServiceRequest { credential: credential.clone(), peer_uid: 501,
        audience: "fplined".into(), verb: verb.into(), args, idempotency_key: None })
}

pub(super) struct Registered {
    pub(super) id: String,
    pub(super) commitment: Digest,
    pub(super) source: FilingForecastSource,
    pub(super) receipt: Vec<u8>,
    pub(super) policy: PinnedLog,
    pub(super) before_source: String,
}

pub(super) fn prepare(publication: bool) -> (Rig, Registered) {
    prepare_with_issue_mode(publication, false)
}

pub(super) fn prepare_with_issue_mode(publication: bool, nowcast: bool) -> (Rig, Registered) {
    prepare_period(publication, nowcast, 2025, 1_735_689_600, 1_767_225_600, false)
}

pub(super) fn prepare_period(publication: bool, nowcast: bool, year: u16, start: i64, end: i64,
    scheduled: bool) -> (Rig, Registered) {
    let mut registered = None;
    let rig = Rig::with_forecast_setup(false, 0, ISSUE,
        publication.then_some(SupportedTime::at(at(-15))),
        |node, credential, fixture, scope, fact, mapping| {
            let mut source = FilingForecastSource {
                scope: scope.clone(), question_id: QUESTION.into(),
                source_locator: format!("ferc:ecollection:C001060:form6:page700:line9:{year}"),
                respondent_id: id("C001060"), target_start_unix_secs: start,
                target_end_unix_secs: end, parser: fact.extraction().clone(),
                mapping_sha256: SourceSha256::parse_hex(&mapping.to_hex()).unwrap(),
                column: "current".into(), member_role: MemberRole::Reported,
                observation: None, target: None,
            };
            let policy = log(node);
            if scheduled {
                use fpline_service::{CallerSurface, FilingForecastMeasure, FilingForecastObservation,
                    FilingForecastTarget, FilingSupport, ServiceRoleCap};
                let observer = node.sessions_mut().issue("anchor-observer", [ServiceRoleCap::PublicRead].into(),
                    CallerSurface::Service, "fplined", 501);
                let cut = call(node, &observer, "anchor.show", BTreeMap::new());
                source.observation = Some(FilingForecastObservation {
                    measure: FilingForecastMeasure::Page700Cos, basis: None, dimensions: BTreeMap::new(),
                });
                source.target = Some(FilingForecastTarget {
                    concept: fpline_claim::FilingQName { namespace: "urn:synthetic:page700".into(), local_name: "FiledTotal".into() },
                    page: "700".into(), line: "9".into(), support: FilingSupport::Annual,
                    schedule_digest: cos_rpc_common::digest("synthetic annual Page 700 schedule"),
                    input_anchor: cut.envelope.anchor().unwrap().into(),
                    information_cutoff_unix_secs: at(ISSUE).unix_seconds(),
                    time_policy: policy.policy_digest(), law: fpline_service::FilingForecastLaw::Gaussian,
                });
            }
            let config = FilingReadConfig::new(registry(), fixture.disclosure.clone(), BTreeMap::from([
                (id("reader"), FilingReader { scope: scope.clone(), purpose: id("analysis"), usage: fixture.usage.clone() }),
            ])).unwrap().with_forecast_filing_sources(vec![source.clone()]).unwrap();
            node.configure_filing_reads(config).unwrap();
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
                ("nowcast".into(), JsonValue::Bool(nowcast)),
                ("question_id".into(), JsonValue::string(QUESTION)),
                ("respondent_id".into(), JsonValue::string("C001060")),
                ("target_start_unix_secs".into(), JsonValue::Number(source.target_start_unix_secs.to_string())),
                ("law_kind".into(), JsonValue::string("gaussian")),
                ("mean".into(), JsonValue::string("60")), ("std_dev".into(), JsonValue::string("5")),
                ("quantity".into(), JsonValue::string("page700_cos")), ("unit".into(), JsonValue::string("USD")),
                ("resolution_policy".into(), resolution_policy),
            ]));
            assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
            assert_eq!(reply.envelope.data()["receipt_authentication"], JsonValue::string("not_verified"));
            assert_eq!(reply.envelope.data()["counted_eligible"], JsonValue::Bool(false));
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

pub(super) fn attach_receipt(rig: &mut Rig, registration: &Registered, proof: &[u8]) -> ServiceReply {
    attach_receipt_at(rig, registration, proof, 20)
}

pub(super) fn attach_receipt_at(rig: &mut Rig, registration: &Registered, proof: &[u8], seconds: i64) -> ServiceReply {
    let anchor = rig.commit.anchor.clone();
    attach_at_head(rig, registration, proof, seconds, &anchor)
}

pub(super) fn attach_at_head(rig: &mut Rig, registration: &Registered, proof: &[u8], seconds: i64,
    expected: &str) -> ServiceReply {
    rig.set_time(seconds);
    rig.node.dispatch(ServiceRequest {
        credential: rig.credential.clone(), peer_uid: 501, audience: "fplined".into(),
        verb: "forecast.receipt.record".into(),
        idempotency_key: Some(format!("fpline1:{}:fc:C001060:{}:receipt:g0", cos_rpc_common::world(), registration.id)),
        args: BTreeMap::from([
            ("registration_id".into(), JsonValue::string(&registration.id)),
            ("log_proof_hex".into(), JsonValue::string(hex(proof))),
            ("expect_anchor".into(), JsonValue::string(expected)),
        ]),
    })
}
